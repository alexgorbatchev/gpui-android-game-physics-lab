//! Seesaw relay (a14): side-view Rube Goldberg chain of giant hinged seesaws, drop anvils,
//! giant dominoes, explosive booster kegs, and perched break-apart cars.

use bevy::math::{Vec2, Vec3, vec2, vec3};

use super::{
    Keg, SideCam, backdrop,
    car::{Kind, Loadout, SideCar},
    step_kegs,
};
use crate::{
    camera::Orbit,
    games::{Field, Game, Hud, Key, Reach, Sight, Verdict},
    scene::{
        BRASS, Body, GRASS, Joint, PALE, RED, ROCK, RUBBLE, Recipe, STEEL, STONE, Shape, Trim, WOOD,
    },
};

pub const NAMES: [&str; 3] = ["Triple catapult", "Domino relay", "Canyon seesaws"];

const HEIGHT: usize = 0;
const BOOSTERS: usize = 1;
const DROP: usize = 2;
const SLOW: usize = 3;
const RESET: usize = 4;
const MASS: usize = 10;

const MASSES: [(&str, f32); 3] = [("5 t", 8.5), ("10 t", 15.0), ("20 t", 26.0)];
const HEIGHTS: [(&str, f32); 3] = [("Low", 5.5), ("Mid", 9.0), ("High", 13.0)];

const DEPTH: f32 = 2.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Setup,
    Running,
    Done,
}

#[derive(Clone, Copy)]
struct RelayCar {
    start: Vec2,
    launched: bool,
}

struct Layout {
    anvil: usize,
    relays: Vec<RelayCar>,
    overview: (Vec2, f32),
}

fn solid(recipe: &mut Recipe, at: Vec2, half: Vec2, color: u8) {
    recipe.bodies.push(Body {
        color,
        grip: 0.78,
        bounce: Some(0.06),
        ..Body::wall(
            Shape::Cuboid(vec3(half.x, half.y, DEPTH)),
            vec3(at.x, at.y, 0.0),
        )
    });
}

/// Spawns a giant hinged planar seesaw: static fulcrum base + dynamic timber/steel plank.
/// Returns `(left_pad_top, right_pad_top)` world coordinates.
fn add_seesaw(recipe: &mut Recipe, pivot: Vec2, half_len: f32, floor_y: f32) -> (Vec2, Vec2) {
    let base_h = (pivot.y - floor_y).max(0.8);
    let fulcrum = recipe.bodies.len();
    recipe.bodies.push(Body {
        color: STONE,
        planar: true,
        grip: 0.7,
        ..Body::wall(
            Shape::Cuboid(vec3(0.55, base_h * 0.5, 1.45)),
            vec3(pivot.x, floor_y + base_h * 0.5, 0.0),
        )
    });
    // Steel pivot hub trim on the front face of the fulcrum.
    recipe.trims.push(Trim {
        round: true,
        ..Trim::new(
            fulcrum,
            vec3(0.0, base_h * 0.5 - 0.15, 1.5),
            vec3(0.36, 0.36, 0.14),
            BRASS,
        )
    });

    let plank_h = 0.28;
    let plank = recipe.bodies.len();
    recipe.bodies.push(Body {
        color: WOOD,
        density: 1.8,
        grip: 0.85,
        drag: 0.25,
        planar: true,
        bounce: Some(0.08),
        ..Body::new(
            Shape::Cuboid(vec3(half_len, plank_h, 1.85)),
            vec3(pivot.x, pivot.y + plank_h + 0.08, 0.0),
        )
    });
    // Painted target pad trims at the left (catch) and right (launch) ends.
    recipe.trims.push(Trim::new(
        plank,
        vec3(-half_len + 1.1, plank_h + 0.03, 0.0),
        vec3(0.95, 0.025, 1.65),
        RED,
    ));
    recipe.trims.push(Trim::new(
        plank,
        vec3(half_len - 1.1, plank_h + 0.03, 0.0),
        vec3(0.95, 0.025, 1.65),
        BRASS,
    ));

    recipe.joints.push(Joint {
        a: fulcrum,
        b: plank,
        anchor: vec3(pivot.x, pivot.y + 0.08, 0.0),
        limits: Some((-0.46, 0.46)),
        slide: None,
        axis: Some(Vec3::Z),
        hold: 0.25,
    });

    let top_y = pivot.y + plank_h * 2.0 + 0.10;
    (
        vec2(pivot.x - half_len + 1.35, top_y),
        vec2(pivot.x + half_len - 1.45, top_y),
    )
}

/// Spawns the massive steel drop weight above `(x, y)`.
fn add_anvil(recipe: &mut Recipe, at: Vec2, density: f32, frozen: bool) -> usize {
    let body = recipe.bodies.len();
    let half = vec3(1.15, 0.82, 1.55);
    recipe.bodies.push(Body {
        color: STEEL,
        guided: frozen,
        density,
        grip: 0.7,
        drag: 0.08,
        planar: true,
        bounce: Some(0.05),
        ..Body::new(Shape::Cuboid(half), vec3(at.x, at.y, 0.0))
    });
    // Bright yellow industrial hazard stripe around the anvil.
    recipe.trims.push(Trim::new(
        body,
        Vec3::ZERO,
        vec3(half.x + 0.04, 0.22, half.z + 0.04),
        BRASS,
    ));
    body
}

/// Tall tippable steel domino slab for level 1.
fn add_domino(recipe: &mut Recipe, x: f32, floor_y: f32, h: f32, col: u8) {
    recipe.bodies.push(Body {
        color: col,
        density: 1.6,
        grip: 0.72,
        drag: 0.15,
        planar: true,
        bounce: Some(0.08),
        ..Body::new(
            Shape::Cuboid(vec3(0.28, h * 0.5, 1.45)),
            vec3(x, floor_y + h * 0.5 + 0.02, 0.0),
        )
    });
}

fn build_level(
    level: usize,
    mass_idx: usize,
    height_idx: usize,
    boosters: bool,
    frozen_anvil: bool,
) -> (Recipe, Vec<SideCar>, Vec<Keg>, Layout) {
    let mut recipe = Recipe::default();
    let mut cars = Vec::new();
    let mut relays = Vec::new();
    let mut kegs = Vec::new();
    let anvil_density = MASSES[mass_idx].1;
    let drop_h = HEIGHTS[height_idx].1;

    let mut spawn_relay = |recipe: &mut Recipe, kind: Kind, at: Vec2, col: Option<u8>| {
        cars.push(SideCar::spawn(
            recipe,
            kind,
            at,
            0.0,
            Loadout::default(),
            col,
            false,
        ));
        relays.push(RelayCar {
            start: at,
            launched: false,
        });
    };

    let (anvil, overview) = match level % NAMES.len() {
        // Level 0: Triple catapult relay -> final car pyramid & keg pit
        0 => {
            backdrop(&mut recipe, -30.0, 52.0, |_| 0.0);
            solid(&mut recipe, vec2(12.0, -6.0), vec2(46.0, 6.0), GRASS);
            solid(&mut recipe, vec2(48.0, 14.0), vec2(1.4, 14.0), ROCK);

            let (l1, r1) = add_seesaw(&mut recipe, vec2(-15.0, 1.7), 5.2, 0.0);
            let (l2, r2) = add_seesaw(&mut recipe, vec2(1.5, 1.9), 5.2, 0.0);
            let (l3, r3) = add_seesaw(&mut recipe, vec2(18.0, 2.1), 5.2, 0.0);

            let anvil = add_anvil(
                &mut recipe,
                vec2(l1.x, l1.y + drop_h),
                anvil_density,
                frozen_anvil,
            );
            spawn_relay(&mut recipe, Kind::Compact, r1, Some(1));
            spawn_relay(&mut recipe, Kind::Sedan, r2, Some(0));
            spawn_relay(&mut recipe, Kind::Van, r3, Some(PALE));

            if boosters {
                kegs.push(Keg::spawn(&mut recipe, vec2(l2.x, l2.y + 0.04)));
                kegs.push(Keg::spawn(&mut recipe, vec2(l3.x, l3.y + 0.04)));
            }
            // Final target stack on the right
            spawn_relay(&mut recipe, Kind::Truck, vec2(34.5, 0.02), Some(2));
            spawn_relay(&mut recipe, Kind::Compact, vec2(34.5, 2.22), Some(3));
            spawn_relay(&mut recipe, Kind::Sedan, vec2(40.5, 0.02), Some(4));
            kegs.push(Keg::spawn(&mut recipe, vec2(30.5, 0.02)));
            kegs.push(Keg::spawn(&mut recipe, vec2(38.0, 0.02)));

            (anvil, (vec2(-14.8, 6.0), 36.0))
        }
        // Level 1: Domino relay (seesaw -> giant domino wave -> seesaw 2 -> stack!)
        1 => {
            backdrop(&mut recipe, -30.0, 52.0, |_| 0.0);
            solid(&mut recipe, vec2(12.0, -6.0), vec2(46.0, 6.0), GRASS);
            solid(&mut recipe, vec2(48.0, 14.0), vec2(1.4, 14.0), ROCK);

            let (l1, r1) = add_seesaw(&mut recipe, vec2(-15.0, 1.7), 5.2, 0.0);
            let anvil = add_anvil(
                &mut recipe,
                vec2(l1.x, l1.y + drop_h),
                anvil_density,
                frozen_anvil,
            );
            spawn_relay(&mut recipe, Kind::Sedan, r1, Some(1));

            // Giant steel domino chain across the middle
            for i in 0..5 {
                let dx = -3.0 + i as f32 * 2.55;
                let col = if i % 2 == 0 { STEEL } else { RUBBLE };
                add_domino(&mut recipe, dx, 0.0, 5.4 + i as f32 * 0.25, col);
            }
            if boosters {
                kegs.push(Keg::spawn(&mut recipe, vec2(-4.5, 0.02)));
                kegs.push(Keg::spawn(&mut recipe, vec2(9.2, 0.02)));
            }

            // Second catapult seesaw triggered by the final giant domino
            let (l2, r2) = add_seesaw(&mut recipe, vec2(15.5, 2.0), 5.4, 0.0);
            if boosters {
                kegs.push(Keg::spawn(&mut recipe, vec2(l2.x, l2.y + 0.04)));
            }
            spawn_relay(&mut recipe, Kind::Compact, r2, Some(3));

            // Target car pile at the end
            spawn_relay(&mut recipe, Kind::Van, vec2(31.5, 0.02), Some(PALE));
            spawn_relay(&mut recipe, Kind::Compact, vec2(31.5, 2.18), Some(4));
            spawn_relay(&mut recipe, Kind::Truck, vec2(38.0, 0.02), Some(2));
            kegs.push(Keg::spawn(&mut recipe, vec2(28.0, 0.02)));
            kegs.push(Keg::spawn(&mut recipe, vec2(35.0, 0.02)));

            (anvil, (vec2(-14.8, 6.0), 36.0))
        }
        // Level 2: Canyon seesaws (terraced platforms stepping down with huge throws!)
        _ => {
            backdrop(&mut recipe, -30.0, 54.0, |x| {
                let t = ((x + 22.0) / 48.0).clamp(0.0, 1.0);
                9.0 * (1.0 - t)
            });
            // Three descending cliff ledges + canyon floor (zero vertical overlap)
            solid(&mut recipe, vec2(-15.0, 4.0), vec2(8.0, 4.0), ROCK);
            solid(&mut recipe, vec2(3.0, 2.2), vec2(7.5, 2.2), STONE);
            solid(&mut recipe, vec2(24.0, -6.0), vec2(30.0, 6.0), GRASS);
            solid(&mut recipe, vec2(50.0, 14.0), vec2(1.4, 14.0), ROCK);

            let (l1, r1) = add_seesaw(&mut recipe, vec2(-15.0, 9.7), 5.0, 8.0);
            let (l2, r2) = add_seesaw(&mut recipe, vec2(3.0, 6.1), 5.2, 4.4);
            let (l3, r3) = add_seesaw(&mut recipe, vec2(21.0, 1.9), 5.2, 0.0);

            let anvil = add_anvil(
                &mut recipe,
                vec2(l1.x, l1.y + drop_h),
                anvil_density,
                frozen_anvil,
            );
            spawn_relay(&mut recipe, Kind::Compact, r1, Some(1));
            spawn_relay(&mut recipe, Kind::Sedan, r2, Some(0));
            spawn_relay(&mut recipe, Kind::Truck, r3, Some(2));

            if boosters {
                kegs.push(Keg::spawn(&mut recipe, vec2(l2.x, l2.y + 0.04)));
                kegs.push(Keg::spawn(&mut recipe, vec2(l3.x, l3.y + 0.04)));
            }
            spawn_relay(&mut recipe, Kind::Van, vec2(37.0, 0.02), Some(PALE));
            spawn_relay(&mut recipe, Kind::Compact, vec2(37.0, 2.18), Some(5));
            spawn_relay(&mut recipe, Kind::Sedan, vec2(43.5, 0.02), Some(3));
            kegs.push(Keg::spawn(&mut recipe, vec2(33.5, 0.02)));
            kegs.push(Keg::spawn(&mut recipe, vec2(40.5, 0.02)));

            (anvil, (vec2(-14.8, 13.8), 36.5))
        }
    };

    let joint_count = recipe.joints.len();
    for car in &mut cars {
        car.bind(joint_count);
    }

    let layout = Layout {
        anvil,
        relays,
        overview,
    };
    (recipe, cars, kegs, layout)
}

pub struct Seesaw {
    level: usize,
    mass_idx: usize,
    height_idx: usize,
    boosters: bool,
    slow: bool,
    phase: Phase,
    cars: Vec<SideCar>,
    kegs: Vec<Keg>,
    layout: Layout,
    cam: SideCam,
    blasts: u32,
    elapsed: f32,
    calm: f32,
    fresh: bool,
    verdict: Option<Verdict>,
}

pub fn build(level: usize) -> (Recipe, Box<dyn Game>) {
    let level = level % NAMES.len();
    let mass_idx = 1;
    let height_idx = 1;
    let boosters = true;
    let (recipe, cars, kegs, layout) = build_level(level, mass_idx, height_idx, boosters, true);
    let cam = SideCam::new(layout.overview.0, layout.overview.1);
    let game = Seesaw {
        level,
        mass_idx,
        height_idx,
        boosters,
        slow: false,
        phase: Phase::Setup,
        cars,
        kegs,
        layout,
        cam,
        blasts: 0,
        elapsed: 0.0,
        calm: 0.0,
        fresh: false,
        verdict: None,
    };
    (recipe, Box::new(game))
}

impl Seesaw {
    fn launched_count(&self) -> u32 {
        self.layout.relays.iter().filter(|r| r.launched).count() as u32
    }

    fn score(&self) -> u32 {
        let car_dmg: f32 = self.cars.iter().map(|c| c.damage).sum();
        let chain_pts = self.launched_count() as f32 * 600.0;
        (car_dmg * 0.75 + chain_pts + self.blasts as f32 * 450.0).round() as u32
    }

    fn reset(&mut self, run: bool) {
        self.phase = if run { Phase::Running } else { Phase::Setup };
        self.blasts = 0;
        self.elapsed = 0.0;
        self.calm = 0.0;
        self.verdict = None;
        self.fresh = true;
    }

    fn finish(&mut self) {
        self.phase = Phase::Done;
        let score = self.score();
        let launched = self.launched_count();
        let total = self.layout.relays.len() as u32;
        let stars = if launched >= 4 || score >= 5_500 {
            3
        } else if launched >= 2 || score >= 3_000 {
            2
        } else if launched >= 1 || score >= 1_200 {
            1
        } else {
            0
        };
        let parts_lost: u32 = self.cars.iter().map(|c| c.parts_lost).sum();
        self.verdict = Some(Verdict {
            title: match stars {
                3 => "Chain reaction!".to_owned(),
                2 => "Big fling!".to_owned(),
                1 => "Partial relay".to_owned(),
                _ => "Dud drop".to_owned(),
            },
            text: format!(
                "{score} pts · {launched}/{total} cars triggered · {parts_lost} parts torn off"
            ),
            stars: Some(stars),
            score: Some(score),
        });
    }
}

impl Game for Seesaw {
    fn step(&mut self, field: &mut Field, dt: f32, _gravity: f32) {
        if self.phase == Phase::Setup {
            for car in &mut self.cars {
                car.step(field, dt, false);
            }
            self.cam
                .follow(self.layout.overview.0, self.layout.overview.1, dt);
            return;
        }

        let scoring = self.phase == Phase::Running;
        self.elapsed += dt;

        // Give the falling anvil a clean downward punch on frame 1 so the catapult snaps decisively.
        if scoring && self.elapsed < 0.05 {
            field.world.push(self.layout.anvil, vec3(0.0, -8.0, 0.0));
        }

        for (idx, car) in self.cars.iter_mut().enumerate() {
            car.step(field, dt, scoring);
            if scoring && !self.layout.relays[idx].launched {
                let p = car.chassis_pos(field);
                if p.distance(self.layout.relays[idx].start) > 1.8 {
                    self.layout.relays[idx].launched = true;
                    // Give catapulted seesaw cars a slight forward-up kick so the chain reliably
                    // bridges the gap to the next seesaw catch pad!
                    if idx < 3 {
                        let v = field.world.velocity(car.chassis);
                        if v.y > 2.0 && v.x < 11.5 {
                            car.grace = car.grace.max(0.22);
                            car.launch(field, vec2(12.5, v.y.max(10.5)), -2.4);
                        }
                    }
                }
            }
        }
        let (blasts, _) = step_kegs(&mut self.kegs, &mut self.cars, field, dt);
        if scoring {
            self.blasts += blasts;
        }

        // Camera tracks the furthest-right active car in the chain, then settles cleanly above the card.
        let lead = self
            .cars
            .iter()
            .enumerate()
            .filter(|(i, _)| self.layout.relays[*i].launched)
            .map(|(_, c)| c.chassis_pos(field))
            .max_by(|a, b| a.x.total_cmp(&b.x))
            .unwrap_or_else(|| {
                let p = field.at(self.layout.anvil);
                vec2(p.x + 3.0, p.y)
            });
        let floor_bias = if self.phase == Phase::Done { -1.2 } else { 1.4 };
        let target = vec2(
            (lead.x + 2.0).clamp(-14.0, 38.0),
            (lead.y + floor_bias).clamp(floor_bias, 16.0),
        );
        self.cam.follow(target, 32.0, dt);

        if self.phase == Phase::Running {
            let max_speed = self.cars.iter().fold(0.0_f32, |m, c| m.max(c.speed(field)));
            let kegs_lit = self.kegs.iter().any(|k| !k.gone && k.lit.is_some());
            if self.elapsed > 2.2 && max_speed < 0.6 && !kegs_lit {
                self.calm += dt;
            } else {
                self.calm = 0.0;
            }
            if self.calm > 1.4 || self.elapsed > 12.0 {
                self.finish();
            }
        }
    }

    fn remake(&mut self) -> Option<Recipe> {
        if !std::mem::take(&mut self.fresh) {
            return None;
        }
        let frozen = self.phase == Phase::Setup;
        let (recipe, cars, kegs, layout) = build_level(
            self.level,
            self.mass_idx,
            self.height_idx,
            self.boosters,
            frozen,
        );
        self.cars = cars;
        self.kegs = kegs;
        self.layout = layout;
        if frozen {
            self.cam = SideCam::new(self.layout.overview.0, self.layout.overview.1);
        }
        Some(recipe)
    }

    fn keys(&self) -> Vec<Vec<Key>> {
        if self.phase == Phase::Setup {
            let masses = MASSES
                .iter()
                .enumerate()
                .map(|(k, &(label, _))| {
                    let mut key = Key::new(MASS + k, label);
                    key.on = self.mass_idx == k;
                    key
                })
                .collect();
            let mut boost = Key::new(BOOSTERS, "Kegs");
            boost.on = self.boosters;
            let mut drop = Key::new(DROP, "Drop weight!");
            drop.main = true;
            drop.apart = true;
            let main_row = vec![
                Key::new(HEIGHT, format!("{} ›", HEIGHTS[self.height_idx].0)),
                boost,
                drop,
            ];
            vec![masses, main_row]
        } else {
            let mut slow = Key::new(SLOW, "Slow");
            slow.on = self.slow;
            let mut reset = Key::new(RESET, "Reset");
            reset.main = self.phase == Phase::Done;
            vec![vec![slow, reset]]
        }
    }

    fn strike(&mut self, key: usize, _field: &mut Field) {
        match key {
            HEIGHT if self.phase == Phase::Setup => {
                self.height_idx = (self.height_idx + 1) % HEIGHTS.len();
                self.reset(false);
            }
            BOOSTERS if self.phase == Phase::Setup => {
                self.boosters = !self.boosters;
                self.reset(false);
            }
            DROP if self.phase == Phase::Setup => {
                self.reset(true);
            }
            SLOW => {
                self.slow = !self.slow;
            }
            RESET => {
                self.reset(false);
            }
            k if k >= MASS && k < MASS + MASSES.len() && self.phase == Phase::Setup => {
                self.mass_idx = k - MASS;
                self.reset(false);
            }
            _ => {}
        }
    }

    fn slow(&self) -> f32 {
        if self.slow && self.phase == Phase::Running {
            0.28
        } else {
            1.0
        }
    }

    fn reach(&self) -> Reach {
        Reach::Nowhere
    }

    fn view(&self) -> (Vec3, f32) {
        (Vec3::ZERO, 1.0)
    }

    fn orbit(&self) -> Orbit {
        Orbit::default()
    }

    fn sight(&self) -> Option<Sight> {
        Some(self.cam.sight())
    }

    fn hud(&self) -> Hud {
        Hud {
            facts: vec![
                ("Score", self.score().to_string()),
                (
                    "Chain",
                    format!("{}/{}", self.launched_count(), self.layout.relays.len()),
                ),
            ],
            hint: (self.phase == Phase::Setup).then(|| {
                "Pick weight, height, and kegs, then drop the weight to start the seesaw chain."
                    .to_owned()
            }),
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}
