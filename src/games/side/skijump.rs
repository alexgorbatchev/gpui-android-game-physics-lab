//! Ski jump (a11): towering side-view alpine ramp + adjustable kicker lip over a valley of
//! distance markers, stacked junker cars, destructible barns, and explosive kegs.

use bevy::math::{Quat, Vec2, Vec3, vec2, vec3};

use super::{
    Keg, SideCam, backdrop,
    car::{Kind, Loadout, SideCar},
    step_kegs,
};
use crate::{
    camera::Orbit,
    games::{Field, Game, Hud, Key, Reach, Sight, Verdict},
    scene::{BRASS, Body, GRASS, PALE, RED, ROCK, RUBBER, Recipe, STEEL, STONE, Shape, Trim, WOOD},
};

pub const NAMES: [&str; 3] = ["Junker valley", "Barn buster", "Mega jump"];

const VEHICLE: usize = 0;
const ROCKET: usize = 1;
const GO: usize = 2;
const BOOST: usize = 3;
const SLOW: usize = 4;
const RESET: usize = 5;
const LIP: usize = 10;

const LIPS: [(&str, f32); 3] = [("Low", 0.24), ("Medium", 0.38), ("Steep", 0.52)];

const DEPTH: f32 = 2.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Setup,
    Launching,
    Flying,
    Done,
}

struct Layout {
    lip_x: f32,
    floor_y: f32,
    start_vel: Vec2,
    overview: (Vec2, f32),
}

fn solid(recipe: &mut Recipe, at: Vec2, half: Vec2, angle: f32, color: u8, grip: f32) {
    recipe.bodies.push(Body {
        color,
        grip,
        bounce: Some(0.05),
        turn: Quat::from_rotation_z(angle),
        ..Body::wall(
            Shape::Cuboid(vec3(half.x, half.y, DEPTH)),
            vec3(at.x, at.y, 0.0),
        )
    });
}

/// Builds a smooth curved ski-jump ramp from `(x0, y0)` down through a gentle circular valley
/// transition and up to `(lip_x, lip_y)` with exit angle `lip_ang`, so cars glide cleanly at high
/// speed without snagging or breaking apart on the kicker.
fn smooth_ramp(
    recipe: &mut Recipe,
    x0: f32,
    y0: f32,
    lip_x: f32,
    lip_y: f32,
    lip_ang: f32,
    color: u8,
) {
    let segs = 18usize;
    let span = lip_x - x0;
    let m0 = -0.66 * span;
    let m1 = lip_ang.tan() * span;
    let mut pts = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let t = i as f32 / segs as f32;
        let t2 = t * t;
        let t3 = t2 * t;
        let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
        let h10 = t3 - 2.0 * t2 + t;
        let h01 = -2.0 * t3 + 3.0 * t2;
        let h11 = t3 - t2;
        let x = x0 + span * t;
        let y = (h00 * y0 + h10 * m0 + h01 * lip_y + h11 * m1).max(1.3);
        pts.push(vec2(x, y));
    }
    for (i, w) in pts.windows(2).enumerate() {
        let a = w[0];
        let b = w[1];
        let delta = b - a;
        let len = delta.length();
        let ang = delta.y.atan2(delta.x);
        let mid = (a + b) * 0.5;
        let normal = vec2(-delta.y, delta.x) / len.max(1e-4);
        let thick = 0.55;
        let center = mid - normal * thick;
        let z_depth = DEPTH - if i % 2 == 1 { 0.03 } else { 0.0 };
        recipe.bodies.push(Body {
            color,
            grip: 0.02,
            bounce: Some(0.01),
            turn: Quat::from_rotation_z(ang),
            ..Body::wall(
                Shape::Cuboid(vec3(len * 0.5 + 0.08, thick, z_depth)),
                vec3(center.x, center.y, 0.0),
            )
        });
        if i.is_multiple_of(3) && center.y > 1.0 {
            let h = center.y * 0.5;
            recipe.trims.push(Trim::new(
                0,
                vec3(center.x, h, -1.8),
                vec3(0.45, h, 0.45),
                STEEL,
            ));
        }
    }
}

/// Spawns a destructible wooden barn (side posts, crossbeam, pitched roof planks, and crates).
fn barn(recipe: &mut Recipe, x: f32, y: f32) {
    let plank = |recipe: &mut Recipe, at: Vec2, half: Vec2, ang: f32, color: u8| {
        recipe.bodies.push(Body {
            color,
            density: 0.75,
            grip: 0.7,
            drag: 0.25,
            planar: true,
            bounce: Some(0.06),
            turn: Quat::from_rotation_z(ang),
            ..Body::new(
                Shape::Cuboid(vec3(half.x, half.y, 1.35)),
                vec3(at.x, at.y, 0.0),
            )
        });
    };
    // Left and right barn walls
    plank(recipe, vec2(x - 2.3, y + 1.85), vec2(0.22, 1.82), 0.0, RED);
    plank(recipe, vec2(x + 2.3, y + 1.85), vec2(0.22, 1.82), 0.0, RED);
    // Cross tie beam
    plank(recipe, vec2(x, y + 3.92), vec2(2.7, 0.22), 0.0, WOOD);
    // Pitched roof slopes
    plank(
        recipe,
        vec2(x - 1.3, y + 4.82),
        vec2(1.55, 0.18),
        0.42,
        PALE,
    );
    plank(
        recipe,
        vec2(x + 1.3, y + 4.82),
        vec2(1.55, 0.18),
        -0.42,
        PALE,
    );
    // Hay/crate stack inside the barn
    for row in 0..2 {
        plank(
            recipe,
            vec2(x - 0.65 + row as f32 * 0.2, y + 0.48 + row as f32 * 0.94),
            vec2(0.46, 0.46),
            0.0,
            BRASS,
        );
    }
}

/// Adds decorative roadside distance marker posts behind the play plane every 15 m past `lip_x`.
fn distance_markers(recipe: &mut Recipe, lip_x: f32, floor_y: f32, max_dist: f32) {
    let mut d = 15.0;
    let mut idx = 0usize;
    while d <= max_dist {
        let x = lip_x + d;
        // Red/white flagpole marker behind the road + stripe on the valley deck.
        recipe.trims.push(Trim::new(
            0,
            vec3(x, floor_y + 1.6, -2.55),
            vec3(0.10, 1.6, 0.10),
            PALE,
        ));
        recipe.trims.push(Trim::new(
            0,
            vec3(x + 0.42, floor_y + 2.8, -2.55),
            vec3(0.42, 0.32, 0.08),
            if idx.is_multiple_of(2) { RED } else { BRASS },
        ));
        recipe.trims.push(Trim::new(
            0,
            vec3(x, floor_y + 0.02, 0.0),
            vec3(0.14, 0.02, 1.9),
            PALE,
        ));
        d += 15.0;
        idx += 1;
    }
}

fn build_level(
    level: usize,
    kind: Kind,
    lip_idx: usize,
    rocket: bool,
    frozen_hero: bool,
) -> (Recipe, SideCar, Vec<SideCar>, Vec<Keg>, Layout) {
    let mut recipe = Recipe::default();
    let mut targets = Vec::new();
    let mut kegs = Vec::new();
    let lip_ang = LIPS[lip_idx].1;
    let lip_y = 3.8 + lip_ang * 2.2;

    let (hero_pos, hero_pitch, start_vel, lip_x, overview) = match level % NAMES.len() {
        // Level 0: Junker valley
        0 => {
            backdrop(&mut recipe, -42.0, 100.0, |x| {
                if x < -14.0 {
                    ((x + 42.0) / 28.0).clamp(0.0, 1.0) * -14.0 + 21.0
                } else {
                    0.0
                }
            });
            let lip_x = 0.0;
            smooth_ramp(&mut recipe, -38.0, 21.0, lip_x, lip_y, lip_ang, STONE);
            // Deep valley floor + right backstop starting cleanly at y = 0
            solid(
                &mut recipe,
                vec2(45.0, -6.0),
                vec2(58.0, 6.0),
                0.0,
                GRASS,
                0.72,
            );
            solid(
                &mut recipe,
                vec2(96.0, 14.0),
                vec2(1.4, 14.0),
                0.0,
                ROCK,
                0.7,
            );
            distance_markers(&mut recipe, lip_x, 0.0, 85.0);
            // Stacked junker cars & explosive kegs across the landing zone
            for &(x, k, col) in &[
                (26.0, Kind::Compact, 3),
                (31.5, Kind::Sedan, 4),
                (44.0, Kind::Van, PALE),
                (56.0, Kind::Truck, 2),
                (70.0, Kind::Sedan, 0),
            ] {
                targets.push(SideCar::spawn(
                    &mut recipe,
                    k,
                    vec2(x, 0.02),
                    0.0,
                    Loadout::default(),
                    Some(col),
                    false,
                ));
            }
            // Second-story stacked car on top of the van at x = 44
            targets.push(SideCar::spawn(
                &mut recipe,
                Kind::Compact,
                vec2(44.0, 1.95),
                0.0,
                Loadout::default(),
                Some(5),
                false,
            ));
            for &kx in &[22.0, 38.0, 50.0, 63.0] {
                kegs.push(Keg::spawn(&mut recipe, vec2(kx, 0.02)));
            }
            (
                vec2(-35.2, 19.3),
                -0.58,
                vec2(7.0, -4.5),
                lip_x,
                (vec2(-33.8, 18.2), 28.0),
            )
        }
        // Level 1: Barn buster
        1 => {
            backdrop(&mut recipe, -46.0, 104.0, |x| {
                if x < -14.0 {
                    ((x + 46.0) / 32.0).clamp(0.0, 1.0) * -18.0 + 25.0
                } else {
                    0.0
                }
            });
            let lip_x = 0.0;
            smooth_ramp(&mut recipe, -42.0, 25.5, lip_x, lip_y, lip_ang, STONE);
            solid(
                &mut recipe,
                vec2(48.0, -6.0),
                vec2(60.0, 6.0),
                0.0,
                GRASS,
                0.72,
            );
            solid(
                &mut recipe,
                vec2(102.0, 15.0),
                vec2(1.4, 15.0),
                0.0,
                ROCK,
                0.7,
            );
            distance_markers(&mut recipe, lip_x, 0.0, 95.0);
            barn(&mut recipe, 32.0, 0.0);
            barn(&mut recipe, 54.0, 0.0);
            barn(&mut recipe, 76.0, 0.0);
            for &kx in &[32.8, 43.0, 54.8, 65.0, 76.8] {
                kegs.push(Keg::spawn(&mut recipe, vec2(kx, 0.02)));
            }
            for &(x, k, col) in &[
                (40.0, Kind::Truck, 2),
                (62.0, Kind::Van, 3),
                (84.0, Kind::Sedan, 4),
            ] {
                targets.push(SideCar::spawn(
                    &mut recipe,
                    k,
                    vec2(x, 0.02),
                    0.0,
                    Loadout::default(),
                    Some(col),
                    false,
                ));
            }
            (
                vec2(-39.0, 23.6),
                -0.60,
                vec2(7.5, -5.0),
                lip_x,
                (vec2(-37.5, 22.4), 28.5),
            )
        }
        // Level 2: Mega jump
        _ => {
            backdrop(&mut recipe, -52.0, 118.0, |x| {
                if x < -12.0 {
                    ((x + 52.0) / 40.0).clamp(0.0, 1.0) * -24.0 + 31.0
                } else {
                    0.0
                }
            });
            let lip_x = 0.0;
            smooth_ramp(&mut recipe, -48.0, 31.0, lip_x, lip_y, lip_ang, RUBBER);
            solid(
                &mut recipe,
                vec2(56.0, -6.0),
                vec2(68.0, 6.0),
                0.0,
                RUBBER,
                0.72,
            );
            solid(
                &mut recipe,
                vec2(118.0, 16.0),
                vec2(1.4, 16.0),
                0.0,
                STEEL,
                0.7,
            );
            distance_markers(&mut recipe, lip_x, 0.0, 110.0);
            barn(&mut recipe, 46.0, 0.0);
            barn(&mut recipe, 80.0, 0.0);
            for &(x, k, col) in &[
                (30.0, Kind::Compact, 0),
                (36.0, Kind::Sedan, 3),
                (58.0, Kind::Van, PALE),
                (64.5, Kind::Truck, 2),
                (90.0, Kind::Sedan, 4),
            ] {
                targets.push(SideCar::spawn(
                    &mut recipe,
                    k,
                    vec2(x, 0.02),
                    0.0,
                    Loadout::default(),
                    Some(col),
                    false,
                ));
            }
            targets.push(SideCar::spawn(
                &mut recipe,
                Kind::Compact,
                vec2(58.0, 1.95),
                0.0,
                Loadout::default(),
                Some(5),
                false,
            ));
            for &kx in &[26.0, 46.8, 53.0, 70.0, 80.8, 96.0] {
                kegs.push(Keg::spawn(&mut recipe, vec2(kx, 0.02)));
            }
            (
                vec2(-45.0, 29.0),
                -0.60,
                vec2(8.0, -5.5),
                lip_x,
                (vec2(-43.5, 27.6), 29.0),
            )
        }
    };

    let loadout = Loadout {
        thruster: rocket,
        ..Loadout::default()
    };
    let mut hero = SideCar::spawn(
        &mut recipe,
        kind,
        hero_pos,
        hero_pitch,
        loadout,
        None,
        frozen_hero,
    );
    let joint_count = recipe.joints.len();
    hero.bind(joint_count);
    for car in &mut targets {
        car.bind(joint_count);
    }

    let layout = Layout {
        lip_x,
        floor_y: 0.0,
        start_vel,
        overview,
    };
    (recipe, hero, targets, kegs, layout)
}

pub struct SkiJump {
    level: usize,
    kind: Kind,
    lip_idx: usize,
    rocket: bool,
    slow: bool,
    phase: Phase,
    hero: SideCar,
    targets: Vec<SideCar>,
    kegs: Vec<Keg>,
    layout: Layout,
    cam: SideCam,
    boost_fuel: f32,
    boosting: bool,
    max_dist: f32,
    blasts: u32,
    elapsed: f32,
    calm: f32,
    fresh: bool,
    verdict: Option<Verdict>,
}

pub fn build(level: usize) -> (Recipe, Box<dyn Game>) {
    let level = level % NAMES.len();
    let kind = Kind::Sedan;
    let lip_idx = 1;
    let rocket = true;
    let (recipe, hero, targets, kegs, layout) = build_level(level, kind, lip_idx, rocket, true);
    let cam = SideCam::new(layout.overview.0, layout.overview.1);
    let game = SkiJump {
        level,
        kind,
        lip_idx,
        rocket,
        slow: false,
        phase: Phase::Setup,
        hero,
        targets,
        kegs,
        layout,
        cam,
        boost_fuel: 2.0,
        boosting: false,
        max_dist: 0.0,
        blasts: 0,
        elapsed: 0.0,
        calm: 0.0,
        fresh: false,
        verdict: None,
    };
    (recipe, Box::new(game))
}

impl SkiJump {
    fn score(&self) -> u32 {
        let target_dmg: f32 = self.targets.iter().map(|c| c.damage).sum();
        let dist_pts = self.max_dist * 45.0;
        (dist_pts + self.hero.damage * 0.8 + target_dmg * 0.9 + self.blasts as f32 * 450.0).round()
            as u32
    }

    fn reset(&mut self, launch: bool) {
        self.phase = if launch {
            Phase::Launching
        } else {
            Phase::Setup
        };
        self.boost_fuel = if self.rocket { 2.0 } else { 0.0 };
        self.boosting = false;
        self.max_dist = 0.0;
        self.blasts = 0;
        self.elapsed = 0.0;
        self.calm = 0.0;
        self.verdict = None;
        self.fresh = true;
    }

    fn finish(&mut self) {
        self.phase = Phase::Done;
        let score = self.score();
        let stars = if score >= 5_500 {
            3
        } else if score >= 3_400 {
            2
        } else if score >= 1_800 {
            1
        } else {
            0
        };
        let dist = self.max_dist.round() as u32;
        self.verdict = Some(Verdict {
            title: match stars {
                3 => "Record jump!".to_owned(),
                2 => "Big air!".to_owned(),
                1 => "Rough landing".to_owned(),
                _ => "Short hop".to_owned(),
            },
            text: format!(
                "{score} pts · {dist} m · {} flip{} · {}/{} parts torn off",
                self.hero.flips,
                if self.hero.flips == 1 { "" } else { "s" },
                self.hero.parts_lost,
                self.hero.total_parts(),
            ),
            stars: Some(stars),
            score: Some(score),
        });
    }
}

impl Game for SkiJump {
    fn step(&mut self, field: &mut Field, dt: f32, _gravity: f32) {
        match self.phase {
            Phase::Setup => {
                self.hero.step(field, dt, false);
                for car in &mut self.targets {
                    car.step(field, dt, false);
                }
                self.cam
                    .follow(self.layout.overview.0, self.layout.overview.1, dt);
                return;
            }
            Phase::Launching => {
                self.hero.launch(field, self.layout.start_vel, 0.0);
                self.phase = Phase::Flying;
                return;
            }
            Phase::Flying | Phase::Done => {}
        }

        let scoring = self.phase == Phase::Flying;
        self.elapsed += dt;

        // Slide smoothly down the low-friction ski track with roof thrust and gentle wheel spin
        // (avoid high wheel torque, which wheelie-flips the chassis backwards off the ramp).
        let pos = self.hero.chassis_pos(field);
        let on_ramp = pos.x < self.layout.lip_x + 0.4;
        if scoring {
            if on_ramp {
                self.hero.grace = 0.65;
                self.hero.drive(field, 36.0, 8.0);
                // Keep thrust pushing cleanly along current velocity down/up the ski track.
                let v = field.world.velocity(self.hero.chassis);
                let tangent = v.with_z(0.0).normalize_or(vec3(1.0, -0.4, 0.0));
                let boost = if self.rocket && self.boost_fuel > 0.75 {
                    self.boost_fuel = (self.boost_fuel - dt).max(0.0);
                    22.0
                } else {
                    10.0
                };
                let dv = tangent * (boost * dt);
                let push = |field: &mut Field, body: usize| {
                    let nv = (field.world.velocity(body) + dv).clamp_length_max(38.0);
                    field.world.push(body, nv);
                };
                push(field, self.hero.chassis);
                for p in &self.hero.parts {
                    if !p.detached {
                        push(field, p.body);
                    }
                }
                for w in &self.hero.wheels {
                    if !w.detached {
                        push(field, w.body);
                    }
                }
            } else if self.boosting && self.boost_fuel > 0.0 {
                self.hero.thrust(field, 28.0, dt);
                self.boost_fuel = (self.boost_fuel - dt).max(0.0);
                if self.boost_fuel <= 0.0 {
                    self.boosting = false;
                }
            }
            if pos.x < self.layout.lip_x + 6.0 {
                self.hero.grace = self.hero.grace.max(0.25);
            }
            let d = (pos.x - self.layout.lip_x).max(0.0);
            if d > self.max_dist {
                self.max_dist = d;
            }
        }

        self.hero.step(field, dt, scoring && !on_ramp);
        for car in &mut self.targets {
            car.step(field, dt, scoring);
        }
        let mut all_cars = Vec::with_capacity(1 + self.targets.len());
        all_cars.push(self.hero.clone());
        all_cars.extend(self.targets.iter().cloned());
        let (blasts, _) = step_kegs(&mut self.kegs, &mut all_cars, field, dt);
        self.hero = all_cars.remove(0);
        self.targets = all_cars;
        if scoring {
            self.blasts += blasts;
        }

        // Smooth camera tracking with zoom-out during high flight and clear framing above end card.
        let vel = field.world.velocity(self.hero.chassis);
        let lead = vec2(vel.x * 0.24, vel.y * 0.10).clamp_length_max(6.5);
        let floor_bias = if self.phase == Phase::Done { -1.3 } else { 0.8 };
        let target = vec2(
            (pos.x + lead.x).clamp(-40.0, 110.0),
            (pos.y + lead.y - 0.8).clamp(self.layout.floor_y + floor_bias, 34.0),
        );
        let air_zoom = (pos.y - self.layout.floor_y).max(0.0) * 0.35;
        let dist = (24.0 + vel.length() * 0.22 + air_zoom).clamp(24.0, 36.0);
        self.cam.follow(target, dist, dt);

        if self.phase == Phase::Flying {
            let hero_speed = self.hero.speed(field);
            let kegs_lit = self.kegs.iter().any(|k| !k.gone && k.lit.is_some());
            if self.elapsed > 2.0 && pos.x > self.layout.lip_x && hero_speed < 0.7 && !kegs_lit {
                self.calm += dt;
            } else {
                self.calm = 0.0;
            }
            if self.calm > 1.2 || self.elapsed > 11.0 || pos.y < self.layout.floor_y - 8.0 {
                self.finish();
            }
        }
    }

    fn remake(&mut self) -> Option<Recipe> {
        if !std::mem::take(&mut self.fresh) {
            return None;
        }
        let frozen = self.phase == Phase::Setup;
        let (recipe, hero, targets, kegs, layout) =
            build_level(self.level, self.kind, self.lip_idx, self.rocket, frozen);
        self.hero = hero;
        self.targets = targets;
        self.kegs = kegs;
        self.layout = layout;
        if frozen {
            self.cam = SideCam::new(self.layout.overview.0, self.layout.overview.1);
        }
        Some(recipe)
    }

    fn keys(&self) -> Vec<Vec<Key>> {
        if self.phase == Phase::Setup {
            let lips = LIPS
                .iter()
                .enumerate()
                .map(|(k, &(label, _))| {
                    let mut key = Key::new(LIP + k, label);
                    key.on = self.lip_idx == k;
                    key
                })
                .collect();
            let mut rocket = Key::new(ROCKET, "Rocket");
            rocket.on = self.rocket;
            let mut go = Key::new(GO, "Drop in!");
            go.main = true;
            go.apart = true;
            let main_row = vec![
                Key::new(VEHICLE, format!("{} ›", self.kind.name())),
                rocket,
                go,
            ];
            vec![lips, main_row]
        } else {
            let mut row = Vec::new();
            if self.rocket && self.phase == Phase::Flying {
                let mut boost = Key::new(BOOST, "Boost!");
                boost.on = self.boosting;
                boost.live = self.boost_fuel > 0.05;
                boost.main = !self.boosting && self.boost_fuel > 0.05;
                row.push(boost);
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

    fn strike(&mut self, key: usize, _field: &mut Field) {
        match key {
            VEHICLE if self.phase == Phase::Setup => {
                self.kind = self.kind.next();
                self.reset(false);
            }
            ROCKET if self.phase == Phase::Setup => {
                self.rocket = !self.rocket;
                self.reset(false);
            }
            GO if self.phase == Phase::Setup => {
                self.reset(true);
            }
            BOOST if self.phase == Phase::Flying && self.boost_fuel > 0.05 => {
                self.boosting = !self.boosting;
            }
            SLOW => {
                self.slow = !self.slow;
            }
            RESET => {
                self.reset(false);
            }
            k if k >= LIP && k < LIP + LIPS.len() && self.phase == Phase::Setup => {
                self.lip_idx = k - LIP;
                self.reset(false);
            }
            _ => {}
        }
    }

    fn slow(&self) -> f32 {
        if self.slow && self.phase == Phase::Flying {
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
                ("Dist", format!("{} m", self.max_dist.round() as u32)),
                ("Score", self.score().to_string()),
            ],
            hint: (self.phase == Phase::Setup).then(|| {
                "Set the kicker lip, toggle the roof rocket, and drop into the jump.".to_owned()
            }),
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}
