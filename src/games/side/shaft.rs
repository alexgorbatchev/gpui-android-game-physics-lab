//! Crusher shaft (a15): tall vertical side-view scrap chute with angled steel baffles,
//! Plinko pins, spinning paddles, explosive kegs, a rain of cars, an overhead 20 t anvil,
//! and an upward floor blast.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use bevy::math::{Quat, Vec2, Vec3, vec2, vec3};

use super::{
    Keg, SideCam,
    car::{Kind, Loadout, SideCar},
    step_kegs,
};
use crate::{
    camera::Orbit,
    games::{Field, Game, Hud, Key, Reach, Sight, Verdict},
    scene::{
        BRASS, Body, GLOW, HULL, PALE, RED, RUBBER, RUBBLE, Recipe, STEEL, STONE, Shape, Trim,
        UNSEEN,
    },
};

pub const NAMES: [&str; 3] = ["Plinko chute", "Zigzag drop", "Compact pit"];

const FLEET: usize = 0;
const DROP: usize = 1;
const ANVIL: usize = 2;
const BLAST: usize = 3;
const SLOW: usize = 4;
const RESET: usize = 5;
const COUNT: usize = 10;

const COUNTS: [(&str, usize); 3] = [("4 Cars", 4), ("6 Cars", 6), ("8 Cars", 8)];
const FLEETS: [&str; 3] = ["Mixed", "Compacts", "Trucks"];

const DEPTH: f32 = 2.2;
const SHAFT_HALF_W: f32 = 6.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Setup,
    Falling,
    Done,
}

#[derive(Clone, Copy)]
struct Spinner {
    body: usize,
    at: Vec2,
    rate: f32,
    angle: f32,
}

struct Layout {
    anvil: usize,
    anvil_y: f32,
    spinners: Vec<Spinner>,
    overview: (Vec2, f32),
}

fn solid(recipe: &mut Recipe, at: Vec2, half: Vec2, angle: f32, color: u8) {
    recipe.bodies.push(Body {
        color,
        grip: 0.55,
        bounce: Some(0.14),
        turn: Quat::from_rotation_z(angle),
        ..Body::wall(
            Shape::Cuboid(vec3(half.x, half.y, DEPTH)),
            vec3(at.x, at.y, 0.0),
        )
    });
}

/// Adds a cylindrical steel Plinko pin spanning the shaft depth.
fn add_pin(recipe: &mut Recipe, at: Vec2, radius: f32, color: u8) {
    let body = recipe.bodies.len();
    recipe.bodies.push(Body {
        color,
        grip: 0.35,
        bounce: Some(0.26),
        turn: Quat::from_rotation_y(-FRAC_PI_2),
        ..Body::wall(Shape::Wheel(1.9, radius), vec3(at.x, at.y, 0.0))
    });
    // Yellow cap on front end of each steel pin so pins pop visually.
    recipe.trims.push(Trim {
        round: true,
        ..Trim::new(
            body,
            vec3(1.92, 0.0, 0.0),
            vec3(0.08, radius * 0.58, radius * 0.58),
            BRASS,
        )
    });
}

/// Adds a rotating steel paddle bar in the shaft.
fn add_spinner(
    recipe: &mut Recipe,
    spinners: &mut Vec<Spinner>,
    at: Vec2,
    half_len: f32,
    rate: f32,
) {
    let body = recipe.bodies.len();
    recipe.bodies.push(Body {
        color: STEEL,
        guided: true,
        planar: true,
        grip: 0.5,
        bounce: Some(0.16),
        ..Body::new(
            Shape::Cuboid(vec3(half_len, 0.28, 1.75)),
            vec3(at.x, at.y, 0.0),
        )
    });
    recipe
        .trims
        .push(Trim::new(body, Vec3::ZERO, vec3(0.45, 0.45, 1.85), BRASS));
    spinners.push(Spinner {
        body,
        at,
        rate,
        angle: 0.0,
    });
}

/// Industrial vertical shaft backdrop with steel ribs and overhead lights.
fn shaft_backdrop(recipe: &mut Recipe) {
    let anchor = recipe.bodies.len();
    recipe.bodies.push(Body {
        color: UNSEEN,
        layer: crate::scene::Layer::Ghost,
        ..Body::wall(Shape::Cuboid(Vec3::splat(0.1)), Vec3::ZERO)
    });
    recipe.trims.push(Trim::new(
        anchor,
        vec3(0.0, 14.0, -5.2),
        vec3(SHAFT_HALF_W + 4.0, 22.0, 0.5),
        HULL,
    ));
    for row in 0..7 {
        let y = 2.0 + row as f32 * 4.2;
        recipe.trims.push(Trim::new(
            anchor,
            vec3(0.0, y, -4.4),
            vec3(SHAFT_HALF_W + 0.5, 0.18, 0.25),
            STEEL,
        ));
    }
    // Red hazard floor blast plate inset cleanly above floor surface.
    recipe.trims.push(Trim::new(
        anchor,
        vec3(0.0, 0.03, 0.0),
        vec3(4.2, 0.02, 1.4),
        RED,
    ));
    recipe.trims.push(Trim::new(
        anchor,
        vec3(0.0, 0.055, 0.0),
        vec3(2.8, 0.015, 0.8),
        GLOW,
    ));
}

fn build_level(
    level: usize,
    count: usize,
    fleet_idx: usize,
    frozen_cars: bool,
) -> (Recipe, Vec<SideCar>, Vec<Keg>, Layout) {
    let mut recipe = Recipe::default();
    let mut cars = Vec::new();
    let mut kegs = Vec::new();
    let mut spinners = Vec::new();

    shaft_backdrop(&mut recipe);

    // Solid shaft floor (y = -6..0) and tall left/right walls (start cleanly at y = 0, zero z-fighting).
    solid(&mut recipe, vec2(0.0, -6.0), vec2(12.0, 6.0), 0.0, RUBBER);
    solid(
        &mut recipe,
        vec2(-(SHAFT_HALF_W + 1.0), 22.0),
        vec2(1.0, 22.0),
        0.0,
        STEEL,
    );
    solid(
        &mut recipe,
        vec2(SHAFT_HALF_W + 1.0, 22.0),
        vec2(1.0, 22.0),
        0.0,
        STEEL,
    );

    match level % NAMES.len() {
        // Level 0: Plinko chute (alternating steel pins + side baffles + kegs)
        0 => {
            // Side deflector baffles
            solid(&mut recipe, vec2(-4.8, 17.5), vec2(2.4, 0.34), -0.42, STONE);
            solid(&mut recipe, vec2(4.8, 17.5), vec2(2.4, 0.34), 0.42, STONE);
            solid(&mut recipe, vec2(-4.9, 9.2), vec2(2.2, 0.34), -0.38, STONE);
            solid(&mut recipe, vec2(4.9, 9.2), vec2(2.2, 0.34), 0.38, STONE);
            // Plinko pin matrix
            for &x in &[-2.8, 2.8] {
                add_pin(&mut recipe, vec2(x, 14.2), 0.58, STEEL);
            }
            add_pin(&mut recipe, vec2(0.0, 11.2), 0.68, STEEL);
            for &x in &[-3.0, 3.0] {
                add_pin(&mut recipe, vec2(x, 6.2), 0.58, STEEL);
            }
            // Level perches at baffle tips so kegs rest until a falling car knocks them loose.
            solid(&mut recipe, vec2(-5.4, 18.2), vec2(0.75, 0.24), 0.0, STONE);
            solid(&mut recipe, vec2(5.4, 18.2), vec2(0.75, 0.24), 0.0, STONE);
            kegs.push(Keg::spawn(&mut recipe, vec2(-5.4, 18.46)));
            kegs.push(Keg::spawn(&mut recipe, vec2(5.4, 18.46)));
            kegs.push(Keg::spawn(&mut recipe, vec2(-2.6, 0.02)));
            kegs.push(Keg::spawn(&mut recipe, vec2(2.6, 0.02)));
        }
        // Level 1: Zigzag drop (steep alternating chutes + spinning central paddles)
        1 => {
            solid(&mut recipe, vec2(-2.6, 17.6), vec2(4.0, 0.34), -0.32, STONE);
            solid(&mut recipe, vec2(2.6, 12.2), vec2(4.0, 0.34), 0.32, STONE);
            solid(&mut recipe, vec2(-2.6, 6.8), vec2(4.0, 0.34), -0.32, STONE);
            add_spinner(&mut recipe, &mut spinners, vec2(2.4, 16.0), 2.1, -3.6);
            add_spinner(&mut recipe, &mut spinners, vec2(-2.4, 10.6), 2.1, 3.8);
            solid(&mut recipe, vec2(-5.2, 18.5), vec2(0.75, 0.24), 0.0, STONE);
            solid(&mut recipe, vec2(5.2, 13.1), vec2(0.75, 0.24), 0.0, STONE);
            kegs.push(Keg::spawn(&mut recipe, vec2(-5.2, 18.76)));
            kegs.push(Keg::spawn(&mut recipe, vec2(5.2, 13.36)));
            kegs.push(Keg::spawn(&mut recipe, vec2(0.0, 0.02)));
        }
        // Level 2: Compact pit (narrow funnel with twin opposing spinners + keg cluster)
        _ => {
            solid(
                &mut recipe,
                vec2(-4.6, 18.2),
                vec2(2.6, 0.36),
                -0.52,
                RUBBLE,
            );
            solid(&mut recipe, vec2(4.6, 18.2), vec2(2.6, 0.36), 0.52, RUBBLE);
            add_spinner(&mut recipe, &mut spinners, vec2(-2.6, 12.6), 2.2, 4.2);
            add_spinner(&mut recipe, &mut spinners, vec2(2.6, 12.6), 2.2, -4.2);
            for &x in &[-3.2, 0.0, 3.2] {
                add_pin(&mut recipe, vec2(x, 7.2), 0.62, STEEL);
            }
            for &kx in &[-3.2, 0.0, 3.2] {
                kegs.push(Keg::spawn(&mut recipe, vec2(kx, 0.02)));
            }
        }
    }

    // Rain of cars staged cleanly above the top mouth of the shaft.
    let base_y = 23.2;
    for i in 0..count {
        let kind = match fleet_idx {
            1 => Kind::Compact,
            2 => Kind::Truck,
            _ => Kind::ALL[i % Kind::ALL.len()],
        };
        let col = Some(match i % 6 {
            0 => 1,
            1 => 0,
            2 => 3,
            3 => 2,
            4 => PALE,
            _ => 4,
        });
        let x = if i.is_multiple_of(2) { -2.1 } else { 2.1 };
        let y = base_y + i as f32 * 2.55;
        let tilt = if i.is_multiple_of(2) { -0.22 } else { 0.22 };
        cars.push(SideCar::spawn(
            &mut recipe,
            kind,
            vec2(x, y),
            tilt,
            Loadout::default(),
            col,
            frozen_cars,
        ));
    }

    // Massive 20 t overhead crusher anvil (kinematic so it plunges cleanly through the shaft on command).
    let anvil_y = base_y + count as f32 * 2.55 + 3.8;
    let anvil = recipe.bodies.len();
    let a_half = vec3(SHAFT_HALF_W - 0.45, 0.95, 1.9);
    recipe.bodies.push(Body {
        color: STEEL,
        guided: true,
        planar: true,
        grip: 0.7,
        bounce: Some(0.04),
        ..Body::new(Shape::Cuboid(a_half), vec3(0.0, anvil_y, 0.0))
    });
    recipe.trims.push(Trim::new(
        anvil,
        Vec3::ZERO,
        vec3(a_half.x + 0.04, 0.24, a_half.z + 0.04),
        BRASS,
    ));
    for sx in [-2.6, 2.6] {
        recipe.trims.push(Trim::new(
            anvil,
            vec3(sx, a_half.y + 4.5, -2.45),
            vec3(0.32, 4.5, 0.32),
            RUBBLE,
        ));
    }

    let joint_count = recipe.joints.len();
    for car in &mut cars {
        car.bind(joint_count);
    }

    let layout = Layout {
        anvil,
        anvil_y,
        spinners,
        overview: (vec2(0.0, 12.2), 36.5),
    };
    (recipe, cars, kegs, layout)
}

pub struct Shaft {
    level: usize,
    count_idx: usize,
    fleet_idx: usize,
    slow: bool,
    phase: Phase,
    cars: Vec<SideCar>,
    kegs: Vec<Keg>,
    layout: Layout,
    cam: SideCam,
    anvil_dropping: bool,
    anvil_done: bool,
    anvil_cur_y: f32,
    floor_blasts_left: u32,
    blasts: u32,
    elapsed: f32,
    calm: f32,
    fresh: bool,
    verdict: Option<Verdict>,
}

pub fn build(level: usize) -> (Recipe, Box<dyn Game>) {
    let level = level % NAMES.len();
    let count_idx = 1; // 6 Cars default
    let fleet_idx = 0;
    let (recipe, cars, kegs, layout) = build_level(level, COUNTS[count_idx].1, fleet_idx, true);
    let cam = SideCam::new(layout.overview.0, layout.overview.1);
    let anvil_cur_y = layout.anvil_y;
    let game = Shaft {
        level,
        count_idx,
        fleet_idx,
        slow: false,
        phase: Phase::Setup,
        cars,
        kegs,
        layout,
        cam,
        anvil_dropping: false,
        anvil_done: false,
        anvil_cur_y,
        floor_blasts_left: 2,
        blasts: 0,
        elapsed: 0.0,
        calm: 0.0,
        fresh: false,
        verdict: None,
    };
    (recipe, Box::new(game))
}

impl Shaft {
    fn total_parts(&self) -> (u32, u32) {
        let lost: u32 = self.cars.iter().map(|c| c.parts_lost).sum();
        let total: u32 = self.cars.iter().map(|c| c.total_parts()).sum();
        (lost, total)
    }

    fn score(&self) -> u32 {
        let car_dmg: f32 = self.cars.iter().map(|c| c.damage).sum();
        (car_dmg * 0.65 + self.blasts as f32 * 450.0).round() as u32
    }

    fn fire_floor_blast(&mut self, field: &mut Field) {
        if self.floor_blasts_left == 0 || self.phase != Phase::Falling {
            return;
        }
        self.floor_blasts_left -= 1;
        self.blasts += 1;
        let center = vec3(0.0, 0.6, 0.0);
        let reach = 10.5;
        let power = 19.5;
        field.bangs.push((center, reach));
        field.thump(0.95);
        for k in 0..field.bodies.len() {
            if field.bodies[k].fixed || field.bodies[k].guided {
                continue;
            }
            let at = field.at(k);
            let dist = at.distance(center);
            if dist < reach {
                let f = 1.0 - dist / reach;
                let dir =
                    ((at - center).with_z(0.0).normalize_or(Vec3::Y) + Vec3::Y * 1.4).normalize();
                let v = field.world.velocity(k) + dir * (power * f);
                field.world.push(k, v.clamp_length_max(28.0));
            }
        }
        for c in &mut self.cars {
            c.blast(field, center, reach, power);
        }
    }

    fn reset(&mut self, run: bool) {
        self.phase = if run { Phase::Falling } else { Phase::Setup };
        self.anvil_dropping = false;
        self.anvil_done = false;
        self.floor_blasts_left = 2;
        self.blasts = 0;
        self.elapsed = 0.0;
        self.calm = 0.0;
        self.verdict = None;
        self.fresh = true;
    }

    fn finish(&mut self) {
        self.phase = Phase::Done;
        let score = self.score();
        let (lost, total) = self.total_parts();
        let ratio = lost as f32 / total.max(1) as f32;
        let stars = if ratio >= 0.75 && score >= 6_000 {
            3
        } else if ratio >= 0.45 && score >= 3_200 {
            2
        } else if score >= 1_500 {
            1
        } else {
            0
        };
        self.verdict = Some(Verdict {
            title: match stars {
                3 => "Compacted!".to_owned(),
                2 => "Crushed!".to_owned(),
                1 => "Dented heap".to_owned(),
                _ => "Jam".to_owned(),
            },
            text: format!(
                "{score} pts · {lost}/{total} parts torn off · {} blasts",
                self.blasts
            ),
            stars: Some(stars),
            score: Some(score),
        });
    }
}

impl Game for Shaft {
    fn step(&mut self, field: &mut Field, dt: f32, _gravity: f32) {
        if self.phase == Phase::Setup {
            for car in &mut self.cars {
                car.step(field, dt, false);
            }
            self.cam
                .follow(self.layout.overview.0, self.layout.overview.1, dt);
            return;
        }

        let scoring = self.phase == Phase::Falling;
        self.elapsed += dt;

        // 1. Spin central shaft paddles.
        for sp in &mut self.layout.spinners {
            sp.angle += sp.rate * dt;
            field.world.swing(
                sp.body,
                vec3(sp.at.x, sp.at.y, 0.0),
                Quat::from_rotation_z(sp.angle + FRAC_PI_4),
                dt,
            );
        }

        // 2. Auto-drop the 20 t overhead anvil once the car rain piles up (or whenever the player taps it).
        if scoring && !self.anvil_dropping && !self.anvil_done && self.elapsed > 5.2 {
            self.anvil_dropping = true;
        }
        if self.anvil_dropping && !self.anvil_done {
            let floor_stop = 2.65;
            self.anvil_cur_y = (self.anvil_cur_y - 11.5 * dt).max(floor_stop);
            field.world.swing(
                self.layout.anvil,
                vec3(0.0, self.anvil_cur_y, 0.0),
                Quat::IDENTITY,
                dt,
            );
            if self.anvil_cur_y <= floor_stop + 0.01 {
                self.anvil_done = true;
                field.thump(0.9);
            }
        }

        // 3. Step cars & kegs.
        for car in &mut self.cars {
            car.step(field, dt, scoring);
        }
        let (blasts, _) = step_kegs(&mut self.kegs, &mut self.cars, field, dt);
        if scoring {
            self.blasts += blasts;
        }

        // 4. Camera keeps the full shaft cleanly framed, dropping down to showcase the compacted heap on Done.
        let (target_y, dist) = if self.phase == Phase::Done {
            (4.8, 28.0)
        } else if self.anvil_dropping {
            (8.6, 33.5)
        } else {
            (11.6, 36.5)
        };
        self.cam.follow(vec2(0.0, target_y), dist, dt);

        if self.phase == Phase::Falling {
            let max_speed = self.cars.iter().fold(0.0_f32, |m, c| m.max(c.speed(field)));
            let kegs_lit = self.kegs.iter().any(|k| !k.gone && k.lit.is_some());
            if self.anvil_done && max_speed < 0.7 && !kegs_lit {
                self.calm += dt;
            } else {
                self.calm = 0.0;
            }
            if self.calm > 1.3 || self.elapsed > 12.5 {
                self.finish();
            }
        }
    }

    fn remake(&mut self) -> Option<Recipe> {
        if !std::mem::take(&mut self.fresh) {
            return None;
        }
        let frozen = self.phase == Phase::Setup;
        let (recipe, cars, kegs, layout) =
            build_level(self.level, COUNTS[self.count_idx].1, self.fleet_idx, frozen);
        self.anvil_cur_y = layout.anvil_y;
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
            let counts = COUNTS
                .iter()
                .enumerate()
                .map(|(k, &(label, _))| {
                    let mut key = Key::new(COUNT + k, label);
                    key.on = self.count_idx == k;
                    key
                })
                .collect();
            let mut go = Key::new(DROP, "Drop cars!");
            go.main = true;
            go.apart = true;
            let main_row = vec![Key::new(FLEET, format!("{} ›", FLEETS[self.fleet_idx])), go];
            vec![counts, main_row]
        } else {
            let mut row = Vec::new();
            if self.phase == Phase::Falling {
                let mut anvil = Key::new(ANVIL, "Drop 20 t");
                anvil.live = !self.anvil_dropping;
                anvil.main = !self.anvil_dropping;
                row.push(anvil);
                let mut blast = Key::new(BLAST, "Floor blast");
                blast.live = self.floor_blasts_left > 0;
                row.push(blast);
            }
            let mut slow = Key::new(SLOW, "Slow");
            slow.on = self.slow;
            row.push(slow);
            let mut reset = Key::new(RESET, "Reset");
            reset.main = self.phase == Phase::Done;
            row.push(reset);
            vec![row]
        }
    }

    fn strike(&mut self, key: usize, field: &mut Field) {
        match key {
            FLEET if self.phase == Phase::Setup => {
                self.fleet_idx = (self.fleet_idx + 1) % FLEETS.len();
                self.reset(false);
            }
            DROP if self.phase == Phase::Setup => {
                self.reset(true);
            }
            ANVIL if self.phase == Phase::Falling && !self.anvil_dropping => {
                self.anvil_dropping = true;
            }
            BLAST if self.phase == Phase::Falling => {
                self.fire_floor_blast(field);
            }
            SLOW => {
                self.slow = !self.slow;
            }
            RESET => {
                self.reset(false);
            }
            k if k >= COUNT && k < COUNT + COUNTS.len() && self.phase == Phase::Setup => {
                self.count_idx = k - COUNT;
                self.reset(false);
            }
            _ => {}
        }
    }

    fn slow(&self) -> f32 {
        if self.slow && self.phase == Phase::Falling {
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
        let (lost, total) = self.total_parts();
        Hud {
            facts: vec![
                ("Score", self.score().to_string()),
                ("Parts", format!("{lost}/{total}")),
            ],
            hint: (self.phase == Phase::Setup).then(|| {
                "Pick wave size and fleet, then drop the cars into the crusher shaft.".to_owned()
            }),
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}
