//! Scrap factory (a10): side-view conveyor gauntlet with stomp presses, crush rollers,
//! swinging pendulums, explosive kegs, and a deep scrap pit.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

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
        BRASS, Body, GLOW, HULL, PALE, RUBBER, RUBBLE, Recipe, STEEL, STONE, Shape, Trim, UNSEEN,
    },
};

pub const NAMES: [&str; 3] = ["Stomp line", "Pendulum gauntlet", "Full shredder"];

const VEHICLE: usize = 0;
const MODE: usize = 1;
const START: usize = 2;
const SLOW: usize = 3;
const RESET: usize = 4;
const SPEED: usize = 10;

const SPEEDS: [(&str, f32); 3] = [("Normal", 1.0), ("Fast", 1.45), ("Overdrive", 1.95)];

const DEPTH: f32 = 2.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Setup,
    Running,
    Done,
}

#[derive(Clone, Copy)]
struct Belt {
    x0: f32,
    x1: f32,
    top: f32,
    speed: f32,
}

#[derive(Clone, Copy)]
struct Press {
    body: usize,
    x: f32,
    low_y: f32,
    high_y: f32,
    freq: f32,
    phase: f32,
}

#[derive(Clone, Copy)]
struct Roller {
    body: usize,
    at: Vec2,
    rate: f32,
    angle: f32,
}

#[derive(Clone, Copy)]
struct Pendulum {
    body: usize,
    pivot: Vec2,
    length: f32,
    amp: f32,
    freq: f32,
    phase: f32,
}

struct Layout {
    belts: Vec<Belt>,
    presses: Vec<Press>,
    rollers: Vec<Roller>,
    pendulums: Vec<Pendulum>,
    pit_x: f32,
    pit_y: f32,
    overview: (Vec2, f32),
}

fn solid(recipe: &mut Recipe, at: Vec2, half: Vec2, angle: f32, color: u8) {
    recipe.bodies.push(Body {
        color,
        grip: 0.72,
        bounce: Some(0.08),
        turn: Quat::from_rotation_z(angle),
        ..Body::wall(
            Shape::Cuboid(vec3(half.x, half.y, DEPTH)),
            vec3(at.x, at.y, 0.0),
        )
    });
}

/// Industrial factory backdrop: continuous dark wall, steel columns, roof trusses, and lamps.
fn factory_backdrop(recipe: &mut Recipe, x_from: f32, x_to: f32, floor_y: f32, ceil_y: f32) {
    let anchor = recipe.bodies.len();
    recipe.bodies.push(Body {
        color: UNSEEN,
        layer: crate::scene::Layer::Ghost,
        ..Body::wall(Shape::Cuboid(Vec3::splat(0.1)), Vec3::ZERO)
    });
    let mid_x = (x_from + x_to) * 0.5;
    let span_x = (x_to - x_from) * 0.5 + 4.0;
    let mid_y = (floor_y + ceil_y) * 0.5;
    let span_y = (ceil_y - floor_y) * 0.5 + 4.0;
    // Solid back wall behind the line.
    recipe.trims.push(Trim::new(
        anchor,
        vec3(mid_x, mid_y, -7.8),
        vec3(span_x, span_y, 0.5),
        HULL,
    ));
    // Overhead steel gantry beam + hazard rail.
    recipe.trims.push(Trim::new(
        anchor,
        vec3(mid_x, ceil_y, -3.4),
        vec3(span_x, 0.48, 0.8),
        STEEL,
    ));
    recipe.trims.push(Trim::new(
        anchor,
        vec3(mid_x, ceil_y - 0.52, -2.8),
        vec3(span_x, 0.10, 0.14),
        BRASS,
    ));
    // Vertical steel columns and warm overhead factory lamps every 8 m.
    let mut x = x_from;
    while x <= x_to {
        recipe.trims.push(Trim::new(
            anchor,
            vec3(x, mid_y, -5.6),
            vec3(0.32, span_y, 0.45),
            STEEL,
        ));
        recipe.trims.push(Trim::new(
            anchor,
            vec3(x + 4.0, ceil_y - 0.82, -2.5),
            vec3(0.55, 0.12, 0.25),
            GLOW,
        ));
        x += 8.0;
    }
}

fn add_belt(
    recipe: &mut Recipe,
    belts: &mut Vec<Belt>,
    x0: f32,
    x1: f32,
    top: f32,
    thickness: f32,
    speed: f32,
) {
    let half_w = (x1 - x0) * 0.5;
    let cx = (x0 + x1) * 0.5;
    let body = recipe.bodies.len();
    recipe.bodies.push(Body {
        color: RUBBER,
        grip: 0.9,
        bounce: Some(0.05),
        ..Body::wall(
            Shape::Cuboid(vec3(half_w, thickness * 0.5, DEPTH)),
            vec3(cx, top - thickness * 0.5, 0.0),
        )
    });
    // Steel side rail + yellow belt rollers along the front face.
    recipe.trims.push(Trim::new(
        body,
        vec3(0.0, thickness * 0.5 - 0.12, DEPTH + 0.03),
        vec3(half_w, 0.12, 0.05),
        STEEL,
    ));
    let mut rx = -half_w + 0.8;
    while rx < half_w - 0.5 {
        recipe.trims.push(Trim {
            round: true,
            ..Trim::new(
                body,
                vec3(rx, thickness * 0.5 - 0.34, DEPTH + 0.04),
                vec3(0.18, 0.18, 0.06),
                BRASS,
            )
        });
        rx += 1.6;
    }
    belts.push(Belt { x0, x1, top, speed });
}

fn add_press(
    recipe: &mut Recipe,
    presses: &mut Vec<Press>,
    x: f32,
    deck_y: f32,
    freq: f32,
    phase: f32,
) {
    let high_y = deck_y + 4.35;
    let low_y = deck_y + 0.72;
    let body = recipe.bodies.len();
    let half = vec3(1.45, 0.55, 1.85);
    recipe.bodies.push(Body {
        color: 2, // amber-yellow industrial press head
        guided: true,
        planar: true,
        grip: 0.7,
        bounce: Some(0.06),
        ..Body::new(Shape::Cuboid(half), vec3(x, high_y, 0.0))
    });
    // Steel bottom impact plate + tall hydraulic piston shaft extending upward.
    recipe.trims.push(Trim::new(
        body,
        vec3(0.0, -half.y - 0.05, 0.0),
        vec3(half.x * 0.96, 0.07, half.z * 0.96),
        STEEL,
    ));
    recipe.trims.push(Trim::new(
        body,
        vec3(0.0, half.y + 4.2, 0.0),
        vec3(0.32, 4.2, 0.32),
        STEEL,
    ));
    presses.push(Press {
        body,
        x,
        low_y,
        high_y,
        freq,
        phase,
    });
}

fn add_roller_pair(recipe: &mut Recipe, rollers: &mut Vec<Roller>, x: f32, deck_y: f32, dir: f32) {
    let r = 0.78;
    let wide = 1.65;
    for &(y, sign) in &[(deck_y + 2.02, 1.0), (deck_y - 0.25, -1.0)] {
        let body = recipe.bodies.len();
        recipe.bodies.push(Body {
            color: STEEL,
            guided: true,
            planar: true,
            grip: 2.8,
            bounce: Some(0.05),
            turn: Quat::from_rotation_y(-FRAC_PI_2),
            ..Body::new(Shape::Wheel(wide, r), vec3(x, y, 0.0))
        });
        // Industrial crusher teeth bars around the drum.
        for k in 0..4 {
            recipe.trims.push(Trim {
                turn: Quat::from_rotation_x(k as f32 * FRAC_PI_4),
                ..Trim::new(
                    body,
                    Vec3::ZERO,
                    vec3(wide * 0.98, r + 0.14, 0.14),
                    if k % 2 == 0 { BRASS } else { RUBBLE },
                )
            });
        }
        rollers.push(Roller {
            body,
            at: vec2(x, y),
            // Top roller turns CCW (+z) when moving cars +x, bottom turns CW (-z).
            rate: dir * sign * 5.2,
            angle: 0.0,
        });
    }
}

fn add_pendulum(
    recipe: &mut Recipe,
    pendulums: &mut Vec<Pendulum>,
    pivot: Vec2,
    length: f32,
    amp: f32,
    freq: f32,
    phase: f32,
) {
    let start_ang = amp * phase.sin();
    let bob = pivot + vec2(start_ang.sin() * length, -start_ang.cos() * length);
    let body = recipe.bodies.len();
    let half = vec3(0.82, 0.82, 1.65);
    recipe.bodies.push(Body {
        color: STEEL,
        guided: true,
        planar: true,
        grip: 0.5,
        bounce: Some(0.18),
        turn: Quat::from_rotation_z(start_ang),
        ..Body::new(Shape::Cuboid(half), vec3(bob.x, bob.y, 0.0))
    });
    // Hazard stripes on the head + rigid arm up to the overhead pivot.
    recipe.trims.push(Trim::new(
        body,
        vec3(0.0, 0.0, 0.0),
        vec3(half.x + 0.04, 0.22, half.z + 0.04),
        BRASS,
    ));
    recipe.trims.push(Trim::new(
        body,
        vec3(0.0, length * 0.5 + half.y * 0.4, 0.0),
        vec3(0.16, length * 0.5, 0.18),
        RUBBLE,
    ));
    pendulums.push(Pendulum {
        body,
        pivot,
        length,
        amp,
        freq,
        phase,
    });
}

fn build_level(
    level: usize,
    kind: Kind,
    wave: bool,
    frozen_cars: bool,
) -> (Recipe, Vec<SideCar>, Vec<Keg>, Layout) {
    let mut recipe = Recipe::default();
    let mut belts = Vec::new();
    let mut presses = Vec::new();
    let mut rollers = Vec::new();
    let mut pendulums = Vec::new();
    let mut kegs = Vec::new();
    let mut cars = Vec::new();

    let count = if wave { 5 } else { 1 };
    let spawn_line =
        |recipe: &mut Recipe, cars: &mut Vec<SideCar>, lead_x: f32, deck_y: f32, spacing: f32| {
            for i in 0..count {
                let k = if i == 0 {
                    kind
                } else {
                    Kind::ALL[(kind as usize + i) % Kind::ALL.len()]
                };
                let color = if i == 0 {
                    None
                } else {
                    Some((i as u8 + 2) % 6)
                };
                let x = lead_x - i as f32 * spacing;
                cars.push(SideCar::spawn(
                    recipe,
                    k,
                    vec2(x, deck_y + 0.02),
                    0.0,
                    Loadout::default(),
                    color,
                    frozen_cars,
                ));
            }
        };

    let (pit_x, pit_y, overview) = match level % NAMES.len() {
        // Level 0: Stomp line
        0 => {
            factory_backdrop(&mut recipe, -46.0, 32.0, -7.0, 12.0);
            // Main conveyor line feeding right into the scrap pit.
            add_belt(&mut recipe, &mut belts, -44.0, 14.5, 4.0, 1.4, 7.6);
            // Solid under-structure beneath belt (non-overlapping below y = 2.6).
            solid(
                &mut recipe,
                vec2(-14.75, -1.7),
                vec2(29.25, 4.3),
                0.0,
                STONE,
            );
            // Deep scrap pit floor + right catch wall (starts cleanly at pit floor top).
            solid(&mut recipe, vec2(21.5, -9.0), vec2(12.0, 3.0), 0.0, RUBBER);
            solid(&mut recipe, vec2(30.0, 6.0), vec2(1.2, 12.0), 0.0, STEEL);
            // Industrial hazards along the line.
            add_press(&mut recipe, &mut presses, -7.5, 4.0, 3.0, 0.0);
            add_press(&mut recipe, &mut presses, 1.5, 4.0, 3.4, PI * 0.85);
            add_roller_pair(&mut recipe, &mut rollers, 9.8, 4.0, 1.0);
            kegs.push(Keg::spawn(&mut recipe, vec2(-3.0, 4.02)));
            kegs.push(Keg::spawn(&mut recipe, vec2(19.5, -5.98)));
            kegs.push(Keg::spawn(&mut recipe, vec2(23.5, -5.98)));
            spawn_line(&mut recipe, &mut cars, -15.5, 4.0, 5.8);
            (15.0, -6.0, (vec2(-12.8, 5.4), 29.0))
        }
        // Level 1: Pendulum gauntlet
        1 => {
            factory_backdrop(&mut recipe, -46.0, 34.0, -7.0, 14.0);
            add_belt(&mut recipe, &mut belts, -44.0, 16.0, 4.0, 1.4, 8.2);
            solid(&mut recipe, vec2(-14.0, -1.7), vec2(30.0, 4.3), 0.0, STONE);
            // Pit floor + far wall
            solid(&mut recipe, vec2(23.0, -9.0), vec2(12.0, 3.0), 0.0, RUBBER);
            solid(&mut recipe, vec2(31.5, 6.5), vec2(1.2, 12.5), 0.0, STEEL);
            // Twin wrecking pendulums + finishing stomp press
            add_pendulum(
                &mut recipe,
                &mut pendulums,
                vec2(-6.5, 11.6),
                6.2,
                0.78,
                2.5,
                0.2,
            );
            add_pendulum(
                &mut recipe,
                &mut pendulums,
                vec2(3.5, 11.6),
                6.2,
                0.82,
                2.8,
                2.6,
            );
            add_press(&mut recipe, &mut presses, 11.8, 4.0, 3.6, 1.2);
            kegs.push(Keg::spawn(&mut recipe, vec2(-1.5, 4.02)));
            kegs.push(Keg::spawn(&mut recipe, vec2(8.0, 4.02)));
            kegs.push(Keg::spawn(&mut recipe, vec2(21.5, -5.98)));
            spawn_line(&mut recipe, &mut cars, -15.5, 4.0, 5.8);
            (16.5, -6.0, (vec2(-12.5, 5.8), 29.5))
        }
        // Level 2: Full shredder (two-tier factory!)
        _ => {
            factory_backdrop(&mut recipe, -46.0, 34.0, -7.0, 16.0);
            // Upper feed deck
            add_belt(&mut recipe, &mut belts, -44.0, 3.5, 9.5, 1.2, 8.0);
            // Mid drop ramp & lower shredder deck + solid lower base
            add_belt(&mut recipe, &mut belts, 0.5, 20.0, 2.5, 1.2, 8.6);
            solid(
                &mut recipe,
                vec2(-20.25, 2.65),
                vec2(23.75, 5.65),
                0.0,
                STONE,
            );
            solid(
                &mut recipe,
                vec2(10.25, -4.35),
                vec2(9.75, 5.65),
                0.0,
                STONE,
            );
            // Lower pit floor + right catch wall
            solid(&mut recipe, vec2(26.0, -9.0), vec2(10.0, 3.0), 0.0, RUBBER);
            solid(&mut recipe, vec2(32.5, 6.5), vec2(1.2, 12.5), 0.0, STEEL);
            // Upper press + roller; lower pendulum + press
            add_press(&mut recipe, &mut presses, -7.0, 9.5, 3.2, 0.0);
            add_roller_pair(&mut recipe, &mut rollers, 0.2, 9.5, 1.0);
            add_pendulum(
                &mut recipe,
                &mut pendulums,
                vec2(9.2, 10.0),
                6.0,
                0.76,
                2.6,
                0.8,
            );
            add_press(&mut recipe, &mut presses, 16.2, 2.5, 3.5, 1.7);
            kegs.push(Keg::spawn(&mut recipe, vec2(5.2, 2.52)));
            kegs.push(Keg::spawn(&mut recipe, vec2(24.5, -5.98)));
            spawn_line(&mut recipe, &mut cars, -14.5, 9.5, 5.8);
            (20.5, -6.0, (vec2(-11.8, 10.0), 29.5))
        }
    };

    // Subtle yellow stripe along the pit floor.
    recipe.trims.push(Trim::new(
        0,
        vec3(pit_x + 5.5, pit_y + 0.03, 0.0),
        vec3(4.5, 0.02, 0.12),
        PALE,
    ));

    let joint_count = recipe.joints.len();
    for car in &mut cars {
        car.bind(joint_count);
    }

    let layout = Layout {
        belts,
        presses,
        rollers,
        pendulums,
        pit_x,
        pit_y,
        overview,
    };
    (recipe, cars, kegs, layout)
}

pub struct Factory {
    level: usize,
    kind: Kind,
    wave: bool,
    speed_idx: usize,
    slow: bool,
    phase: Phase,
    cars: Vec<SideCar>,
    kegs: Vec<Keg>,
    layout: Layout,
    cam: SideCam,
    blasts: u32,
    pitted: u32,
    pit_counted: Vec<bool>,
    elapsed: f32,
    calm: f32,
    fresh: bool,
    verdict: Option<Verdict>,
}

pub fn build(level: usize) -> (Recipe, Box<dyn Game>) {
    let level = level % NAMES.len();
    let kind = Kind::Sedan;
    let wave = false;
    let (recipe, cars, kegs, layout) = build_level(level, kind, wave, true);
    let cam = SideCam::new(layout.overview.0, layout.overview.1);
    let n = cars.len();
    let game = Factory {
        level,
        kind,
        wave,
        speed_idx: 1,
        slow: false,
        phase: Phase::Setup,
        cars,
        kegs,
        layout,
        cam,
        blasts: 0,
        pitted: 0,
        pit_counted: vec![false; n],
        elapsed: 0.0,
        calm: 0.0,
        fresh: false,
        verdict: None,
    };
    (recipe, Box::new(game))
}

impl Factory {
    fn score(&self) -> u32 {
        let car_dmg: f32 = self.cars.iter().map(|c| c.damage).sum();
        (car_dmg + self.blasts as f32 * 450.0 + self.pitted as f32 * 500.0).round() as u32
    }

    fn total_parts(&self) -> (u32, u32) {
        let lost: u32 = self.cars.iter().map(|c| c.parts_lost).sum();
        let total: u32 = self.cars.iter().map(|c| c.total_parts()).sum();
        (lost, total)
    }

    fn reset(&mut self, run: bool) {
        self.phase = if run { Phase::Running } else { Phase::Setup };
        self.blasts = 0;
        self.pitted = 0;
        self.elapsed = 0.0;
        self.calm = 0.0;
        self.verdict = None;
        self.fresh = true;
    }

    fn finish(&mut self) {
        self.phase = Phase::Done;
        let score = self.score();
        let target = if self.wave { 9_000 } else { 2_800 };
        let stars = if score >= target {
            3
        } else if score >= (target * 3) / 5 {
            2
        } else if score >= target / 3 {
            1
        } else {
            0
        };
        let (lost, total) = self.total_parts();
        self.verdict = Some(Verdict {
            title: match stars {
                3 => "Shredded!".to_owned(),
                2 => "Crushed!".to_owned(),
                1 => "Scrapped".to_owned(),
                _ => "Survived".to_owned(),
            },
            text: format!(
                "{score} pts · {lost}/{total} parts torn off · {}/{} in pit",
                self.pitted,
                self.cars.len(),
            ),
            stars: Some(stars),
            score: Some(score),
        });
    }
}

impl Game for Factory {
    fn step(&mut self, field: &mut Field, dt: f32, _gravity: f32) {
        let speed_mul = SPEEDS[self.speed_idx].1;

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
        let t = self.elapsed * speed_mul;

        // 1. Move kinematic hydraulic presses (fast stomp down, smooth lift up).
        for press in &self.layout.presses {
            let cyc = (t * press.freq + press.phase).rem_euclid(std::f32::consts::TAU);
            let frac = cyc / std::f32::consts::TAU;
            // 0..0.22 fast stomp down, 0.22..0.38 hold bottom, 0.38..0.75 lift, 0.75..1.0 pause top.
            let down = if frac < 0.22 {
                let s = frac / 0.22;
                s * s
            } else if frac < 0.38 {
                1.0
            } else if frac < 0.75 {
                1.0 - (frac - 0.38) / 0.37
            } else {
                0.0
            };
            let y = press.high_y + (press.low_y - press.high_y) * down;
            field
                .world
                .swing(press.body, vec3(press.x, y, 0.0), Quat::IDENTITY, dt);
        }

        // 2. Spin counter-rotating crush rollers.
        for roller in &mut self.layout.rollers {
            roller.angle += roller.rate * speed_mul * dt;
            let turn = Quat::from_rotation_z(roller.angle) * Quat::from_rotation_y(-FRAC_PI_2);
            field
                .world
                .swing(roller.body, vec3(roller.at.x, roller.at.y, 0.0), turn, dt);
        }

        // 3. Swing overhead wrecking pendulums.
        for pend in &self.layout.pendulums {
            let ang = pend.amp * (t * pend.freq + pend.phase).sin();
            let bob = pend.pivot + vec2(ang.sin() * pend.length, -ang.cos() * pend.length);
            field.world.swing(
                pend.body,
                vec3(bob.x, bob.y, 0.0),
                Quat::from_rotation_z(ang),
                dt,
            );
        }

        // 4. Conveyor belts push dynamic car parts & chassis along the line.
        for car in &self.cars {
            let mut body_ids = Vec::with_capacity(1 + car.parts.len() + car.wheels.len());
            body_ids.push(car.chassis);
            for p in &car.parts {
                body_ids.push(p.body);
            }
            for w in &car.wheels {
                body_ids.push(w.body);
            }
            for &b in &body_ids {
                let pos = field.at(b);
                for belt in &self.layout.belts {
                    if pos.x >= belt.x0 - 0.5
                        && pos.x <= belt.x1 + 0.5
                        && pos.y >= belt.top - 0.1
                        && pos.y <= belt.top + 1.35
                    {
                        let target_vx = belt.speed * speed_mul;
                        let vel = field.world.velocity(b);
                        let accel = ((target_vx - vel.x) * 4.5).clamp(-18.0, 22.0);
                        field.world.push(b, vec3(vel.x + accel * dt, vel.y, 0.0));
                        break;
                    }
                }
            }
        }

        // 5. Step cars + kegs + scrap pit counter.
        for (idx, car) in self.cars.iter_mut().enumerate() {
            car.step(field, dt, scoring);
            if scoring && !self.pit_counted[idx] {
                let p = car.chassis_pos(field);
                if p.x > self.layout.pit_x && p.y < self.layout.pit_y + 3.2 {
                    self.pit_counted[idx] = true;
                    self.pitted += 1;
                    field.thump(0.45);
                }
            }
        }
        let (blasts, _) = step_kegs(&mut self.kegs, &mut self.cars, field, dt);
        if scoring {
            self.blasts += blasts;
        }

        // 6. Camera follows the most active car on the line (or frames the pit once done).
        let focus = self
            .cars
            .iter()
            .filter(|c| c.chassis_pos(field).x < self.layout.pit_x + 3.5)
            .map(|c| c.chassis_pos(field))
            .max_by(|a, b| a.x.total_cmp(&b.x))
            .unwrap_or_else(|| {
                self.cars
                    .first()
                    .map(|c| c.chassis_pos(field))
                    .unwrap_or(self.layout.overview.0)
            });
        let floor_bias = if self.phase == Phase::Done { -1.6 } else { 0.8 };
        let target = vec2(
            (focus.x + 2.5).clamp(-20.0, self.layout.pit_x + 7.0),
            (focus.y + floor_bias).clamp(self.layout.pit_y - 1.2, 12.5),
        );
        let dist = if self.wave { 29.0 } else { 25.5 };
        self.cam.follow(target, dist, dt);

        if self.phase == Phase::Running {
            let all_pitted = self.pit_counted.iter().all(|&b| b);
            let max_speed = self.cars.iter().fold(0.0_f32, |m, c| m.max(c.speed(field)));
            let kegs_lit = self.kegs.iter().any(|k| !k.gone && k.lit.is_some());
            if (all_pitted && max_speed < 0.8 && !kegs_lit)
                || (self.elapsed > 3.0 && max_speed < 0.35)
            {
                self.calm += dt;
            } else {
                self.calm = 0.0;
            }
            let limit = if self.wave { 18.0 } else { 11.5 };
            if self.calm > 1.3 || self.elapsed > limit {
                self.finish();
            }
        }
    }

    fn remake(&mut self) -> Option<Recipe> {
        if !std::mem::take(&mut self.fresh) {
            return None;
        }
        let frozen = self.phase == Phase::Setup;
        let (recipe, cars, kegs, layout) = build_level(self.level, self.kind, self.wave, frozen);
        self.pit_counted = vec![false; cars.len()];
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
            let speeds = SPEEDS
                .iter()
                .enumerate()
                .map(|(k, &(label, _))| {
                    let mut key = Key::new(SPEED + k, label);
                    key.on = self.speed_idx == k;
                    key
                })
                .collect();
            let mut mode = Key::new(MODE, if self.wave { "5-Car Wave" } else { "1 Car" });
            mode.on = self.wave;
            let mut go = Key::new(START, "Start line!");
            go.main = true;
            go.apart = true;
            let main_row = vec![
                Key::new(VEHICLE, format!("{} ›", self.kind.name())),
                mode,
                go,
            ];
            vec![speeds, main_row]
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
            VEHICLE if self.phase == Phase::Setup => {
                self.kind = self.kind.next();
                self.reset(false);
            }
            MODE if self.phase == Phase::Setup => {
                self.wave = !self.wave;
                self.reset(false);
            }
            START if self.phase == Phase::Setup => {
                self.reset(true);
            }
            SLOW => {
                self.slow = !self.slow;
            }
            RESET => {
                self.reset(false);
            }
            k if k >= SPEED && k < SPEED + SPEEDS.len() && self.phase == Phase::Setup => {
                self.speed_idx = k - SPEED;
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
        let (lost, total) = self.total_parts();
        Hud {
            facts: vec![
                ("Score", self.score().to_string()),
                ("Parts", format!("{lost}/{total}")),
            ],
            hint: (self.phase == Phase::Setup).then(|| {
                "Choose a car, wave size, and belt speed, then start the shredder line.".to_owned()
            }),
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}
