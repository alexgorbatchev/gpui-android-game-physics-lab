//! Doom bridge (a12): multi-span collapsing canyon bridge with a 6-car convoy and
//! timed or manual pier demolition charges (Sabotage & Outrun modes).

use bevy::math::{Vec2, Vec3, vec2, vec3};

use super::{
    Keg, SideCam,
    car::{Kind, Loadout, SideCar},
    step_kegs,
};
use crate::{
    camera::Orbit,
    games::{Field, Game, Hud, Key, Reach, Sight, Verdict},
    scene::{
        BRASS, Body, GLOW, GRASS, HULL, PALE, RED, ROCK, RUBBER, RUBBLE, Recipe, STEEL, STONE,
        Shape, Trim, UNSEEN,
    },
};

pub const NAMES: [&str; 3] = ["Canyon viaduct", "Twin trestle", "Gorge span"];

const MODE: usize = 0;
const TIMING: usize = 1;
const GO: usize = 2;
const BLOW: usize = 3;
const SLOW: usize = 4;
const RESET: usize = 5;
const PACE: usize = 10;

const PACES: [(&str, f32); 3] = [("Cruise", 13.0), ("Fast", 18.0), ("Convoy rush", 23.0)];
const TIMINGS: [(&str, Option<f32>); 3] =
    [("Auto", Some(2.6)), ("Early", Some(1.6)), ("Manual", None)];

const DEPTH: f32 = 2.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Sabotage,
    Outrun,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Setup,
    Running,
    Done,
}

#[derive(Clone, Copy)]
struct Pier {
    body: usize,
    charge_at: Vec3,
    blown: bool,
    auto_at: f32,
}

struct Layout {
    piers: Vec<Pier>,
    spans: Vec<usize>,
    deck_y: f32,
    canyon_y: f32,
    far_x: f32,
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

/// Deep canyon backdrop with cliffs, river water surface, and distant pine trees.
fn canyon_backdrop(recipe: &mut Recipe, x0: f32, x1: f32, deck_y: f32, canyon_y: f32) {
    let anchor = recipe.bodies.len();
    recipe.bodies.push(Body {
        color: UNSEEN,
        layer: crate::scene::Layer::Ghost,
        ..Body::wall(Shape::Cuboid(Vec3::splat(0.1)), Vec3::ZERO)
    });
    let mid_x = (x0 + x1) * 0.5;
    let span_x = (x1 - x0) * 0.5 + 8.0;
    // Distant dark gorge ridge behind the bridge.
    recipe.trims.push(Trim::new(
        anchor,
        vec3(mid_x, canyon_y + 4.5, -10.5),
        vec3(span_x, 9.0, 1.5),
        HULL,
    ));
    // Blue canyon river surface gleaming along the canyon floor.
    recipe.trims.push(Trim::new(
        anchor,
        vec3(mid_x, canyon_y + 0.04, 0.0),
        vec3(span_x, 0.04, DEPTH * 0.95),
        0,
    ));
    // Pine trees perched along left and right canyon rims behind z = 0.
    for (i, &tx) in [-36.0_f32, -29.0, -23.0, 29.0, 35.0, 42.0]
        .iter()
        .enumerate()
    {
        let z = -4.8 - (i % 2) as f32 * 1.3;
        recipe.trims.push(Trim::new(
            anchor,
            vec3(tx, deck_y + 0.65, z),
            vec3(0.16, 0.7, 0.16),
            crate::scene::WOOD,
        ));
        for (up, r) in [(1.7, 1.0), (2.5, 0.72)] {
            recipe.trims.push(Trim {
                round: true,
                ..Trim::new(anchor, vec3(tx, deck_y + up, z), vec3(r, r * 0.9, r), GRASS)
            });
        }
    }
}

/// Adds a removable bridge pier topped with visible red/yellow demolition charges.
fn add_pier(
    recipe: &mut Recipe,
    piers: &mut Vec<Pier>,
    x: f32,
    bottom_y: f32,
    top_y: f32,
    auto_at: f32,
    color: u8,
) {
    let half_h = (top_y - bottom_y) * 0.5;
    let cy = bottom_y + half_h;
    let body = recipe.bodies.len();
    recipe.bodies.push(Body {
        color,
        grip: 0.75,
        bounce: Some(0.05),
        ..Body::wall(
            Shape::Cuboid(vec3(0.75, half_h, DEPTH - 0.12)),
            vec3(x, cy, 0.0),
        )
    });
    // Red & yellow demolition charge pack strapped near the top of the pier.
    recipe.trims.push(Trim::new(
        body,
        vec3(0.0, half_h - 0.85, DEPTH - 0.04),
        vec3(0.55, 0.24, 0.12),
        RED,
    ));
    recipe.trims.push(Trim::new(
        body,
        vec3(0.0, half_h - 0.85, DEPTH + 0.06),
        vec3(0.18, 0.16, 0.08),
        GLOW,
    ));
    piers.push(Pier {
        body,
        charge_at: vec3(x, top_y - 0.4, 0.0),
        blown: false,
        auto_at,
    });
}

/// Adds a dynamic planar bridge span resting cleanly on its supporting piers.
fn add_span(
    recipe: &mut Recipe,
    spans: &mut Vec<usize>,
    xs: [f32; 2],
    top_y: f32,
    thick: f32,
    color: u8,
    frozen: bool,
) {
    let half_w = (xs[1] - xs[0]) * 0.5 - 0.05;
    let cx = (xs[0] + xs[1]) * 0.5;
    let half_h = thick * 0.5;
    let body = recipe.bodies.len();
    recipe.bodies.push(Body {
        color,
        guided: frozen,
        density: 2.2,
        grip: 0.9,
        drag: 0.15,
        planar: true,
        bounce: Some(0.05),
        ..Body::new(
            Shape::Cuboid(vec3(half_w, half_h, DEPTH - 0.04)),
            vec3(cx, top_y - half_h, 0.0),
        )
    });
    // White dashed road line cleanly above the deck surface (no coplanar z-fighting).
    recipe.trims.push(Trim::new(
        body,
        vec3(0.0, half_h + 0.035, 0.0),
        vec3(half_w * 0.65, 0.015, 0.08),
        PALE,
    ));
    recipe.trims.push(Trim::new(
        body,
        vec3(0.0, half_h + 0.42, -(DEPTH - 0.15)),
        vec3(half_w * 0.96, 0.12, 0.08),
        STEEL,
    ));
    spans.push(body);
}

fn build_level(level: usize, mode: Mode, frozen: bool) -> (Recipe, Vec<SideCar>, Vec<Keg>, Layout) {
    let mut recipe = Recipe::default();
    let mut piers = Vec::new();
    let mut spans = Vec::new();
    let mut kegs = Vec::new();
    let mut cars = Vec::new();

    let (deck_y, canyon_y, far_x, overview) = match level % NAMES.len() {
        // Level 0: Canyon viaduct (6-span concrete bridge over deep river canyon)
        0 => {
            let deck_y = 12.0;
            let canyon_y = -2.0;
            let thick = 0.8;
            canyon_backdrop(&mut recipe, -56.0, 56.0, deck_y, canyon_y);
            // Left & right cliffs start cleanly at canyon_y = -2.0 (zero overlap with canyon floor)
            solid(&mut recipe, vec2(-38.0, 5.0), vec2(18.0, 7.0), ROCK);
            solid(&mut recipe, vec2(39.0, 5.0), vec2(17.0, 7.0), ROCK);
            // Deep river canyon floor (starts cleanly below y = -2.0, zero overlap with cliffs)
            solid(&mut recipe, vec2(1.0, -7.0), vec2(60.0, 5.0), RUBBLE);
            // Right catch barrier at far cliff end
            solid(&mut recipe, vec2(54.5, 19.0), vec2(1.5, 7.0), STONE);

            // 6 spans from x = -20 to x = +22 (7 m each), supported by 5 piers
            let span_xs = [-20.0, -13.0, -6.0, 1.0, 8.0, 15.0, 22.0];
            for w in span_xs.windows(2) {
                add_span(
                    &mut recipe,
                    &mut spans,
                    [w[0], w[1]],
                    deck_y,
                    thick,
                    STONE,
                    frozen,
                );
            }
            for (i, &px) in span_xs[1..6].iter().enumerate() {
                let auto_at = match mode {
                    Mode::Sabotage => 2.7 + i as f32 * 0.22,
                    Mode::Outrun => 0.7 + i as f32 * 0.52,
                };
                add_pier(
                    &mut recipe,
                    &mut piers,
                    px,
                    canyon_y,
                    deck_y - thick,
                    auto_at,
                    STONE,
                );
            }
            // Canyon floor kegs & boulder obstacles for extra mayhem on impact
            for &kx in &[-10.0, 0.5, 11.0] {
                kegs.push(Keg::spawn(&mut recipe, vec2(kx, canyon_y + 0.02)));
            }
            // 6-car convoy lined up on the left approach
            let kinds = [
                Kind::Sedan,
                Kind::Van,
                Kind::Compact,
                Kind::Truck,
                Kind::Sedan,
                Kind::Compact,
            ];
            for (i, &k) in kinds.iter().enumerate() {
                let x = -16.5 - i as f32 * 5.1;
                let col = if i == 0 {
                    None
                } else {
                    Some((i as u8 + 2) % 6)
                };
                cars.push(SideCar::spawn(
                    &mut recipe,
                    k,
                    vec2(x, deck_y + 0.02),
                    0.0,
                    Loadout::default(),
                    col,
                    frozen,
                ));
            }
            (deck_y, canyon_y, 24.0, (vec2(-14.0, 10.2), 34.0))
        }
        // Level 1: Twin trestle (double-deck bridge!)
        1 => {
            let upper_y = 14.5;
            let lower_y = 7.0;
            let canyon_y = -2.0;
            let thick = 0.75;
            canyon_backdrop(&mut recipe, -56.0, 56.0, upper_y, canyon_y);
            // Left and right cliffs start cleanly at canyon_y = -2.0
            solid(&mut recipe, vec2(-38.0, 6.25), vec2(18.0, 8.25), ROCK);
            solid(&mut recipe, vec2(39.0, 6.25), vec2(17.0, 8.25), ROCK);
            solid(&mut recipe, vec2(1.0, -7.0), vec2(60.0, 5.0), RUBBLE);
            solid(&mut recipe, vec2(54.5, 21.5), vec2(1.5, 7.0), STONE);

            let span_xs = [-20.0, -11.5, -3.0, 5.5, 14.0, 22.0];
            for w in span_xs.windows(2) {
                add_span(
                    &mut recipe,
                    &mut spans,
                    [w[0], w[1]],
                    upper_y,
                    thick,
                    STEEL,
                    frozen,
                );
                add_span(
                    &mut recipe,
                    &mut spans,
                    [w[0], w[1]],
                    lower_y,
                    thick,
                    STONE,
                    frozen,
                );
            }
            for (i, &px) in span_xs[1..5].iter().enumerate() {
                let auto_at = match mode {
                    Mode::Sabotage => 2.1 + i as f32 * 0.30,
                    Mode::Outrun => 0.65 + i as f32 * 0.55,
                };
                add_pier(
                    &mut recipe,
                    &mut piers,
                    px,
                    lower_y,
                    upper_y - thick,
                    auto_at,
                    STEEL,
                );
                add_pier(
                    &mut recipe,
                    &mut piers,
                    px,
                    canyon_y,
                    lower_y - thick,
                    auto_at + 0.35,
                    STONE,
                );
            }
            // Parked cars + kegs on the lower deck to get crushed from above!
            for &(x, k, col) in &[
                (-8.0, Kind::Van, PALE),
                (1.5, Kind::Sedan, 3),
                (11.0, Kind::Truck, 2),
            ] {
                cars.push(SideCar::spawn(
                    &mut recipe,
                    k,
                    vec2(x, lower_y + 0.02),
                    0.0,
                    Loadout::default(),
                    Some(col),
                    frozen,
                ));
            }
            for &kx in &[-3.0, 6.5, 0.0] {
                kegs.push(Keg::spawn(&mut recipe, vec2(kx, lower_y + 0.02)));
            }
            kegs.push(Keg::spawn(&mut recipe, vec2(1.0, canyon_y + 0.02)));
            // Upper convoy (4 cars)
            for (i, &k) in [Kind::Sedan, Kind::Truck, Kind::Compact, Kind::Van]
                .iter()
                .enumerate()
            {
                let x = -16.5 - i as f32 * 5.2;
                let col = if i == 0 {
                    None
                } else {
                    Some((i as u8 + 4) % 6)
                };
                cars.push(SideCar::spawn(
                    &mut recipe,
                    k,
                    vec2(x, upper_y + 0.02),
                    0.0,
                    Loadout::default(),
                    col,
                    frozen,
                ));
            }
            (upper_y, canyon_y, 24.0, (vec2(-13.5, 11.2), 34.5))
        }
        // Level 2: Gorge span (7-span high bridge over deep wide gorge with heavy trucks)
        _ => {
            let deck_y = 15.0;
            let canyon_y = -2.0;
            let thick = 0.85;
            canyon_backdrop(&mut recipe, -60.0, 62.0, deck_y, canyon_y);
            solid(&mut recipe, vec2(-42.0, 6.5), vec2(18.0, 8.5), ROCK);
            solid(&mut recipe, vec2(44.0, 6.5), vec2(18.0, 8.5), ROCK);
            solid(&mut recipe, vec2(1.0, -7.0), vec2(65.0, 5.0), RUBBLE);
            solid(&mut recipe, vec2(60.5, 22.0), vec2(1.5, 7.0), STEEL);

            let span_xs = [-24.0, -16.0, -8.0, 0.0, 8.0, 16.0, 26.0];
            for w in span_xs.windows(2) {
                add_span(
                    &mut recipe,
                    &mut spans,
                    [w[0], w[1]],
                    deck_y,
                    thick,
                    RUBBER,
                    frozen,
                );
            }
            for (i, &px) in span_xs[1..6].iter().enumerate() {
                let auto_at = match mode {
                    Mode::Sabotage => 2.3 + i as f32 * 0.25,
                    Mode::Outrun => 0.6 + i as f32 * 0.48,
                };
                add_pier(
                    &mut recipe,
                    &mut piers,
                    px,
                    canyon_y,
                    deck_y - thick,
                    auto_at,
                    STEEL,
                );
            }
            // Overhead decorative steel arch hint behind the bridge
            for &kx in &[-12.0, 0.0, 12.0] {
                kegs.push(Keg::spawn(&mut recipe, vec2(kx, canyon_y + 0.02)));
            }
            // Heavy 6-car convoy
            let kinds = [
                Kind::Truck,
                Kind::Van,
                Kind::Sedan,
                Kind::Truck,
                Kind::Compact,
                Kind::Van,
            ];
            for (i, &k) in kinds.iter().enumerate() {
                let x = -20.5 - i as f32 * 5.3;
                let col = if i == 0 {
                    None
                } else {
                    Some((i as u8 + 1) % 6)
                };
                cars.push(SideCar::spawn(
                    &mut recipe,
                    k,
                    vec2(x, deck_y + 0.02),
                    0.0,
                    Loadout::default(),
                    col,
                    frozen,
                ));
            }
            (deck_y, canyon_y, 28.0, (vec2(-16.5, 12.6), 35.0))
        }
    };

    // Subtle yellow stripe along the left approach road.
    recipe.trims.push(Trim::new(
        0,
        vec3(-34.0, deck_y + 0.02, 0.0),
        vec3(11.0, 0.02, 0.10),
        BRASS,
    ));

    let joint_count = recipe.joints.len();
    for car in &mut cars {
        car.bind(joint_count);
    }

    let layout = Layout {
        piers,
        spans,
        deck_y,
        canyon_y,
        far_x,
        overview,
    };
    (recipe, cars, kegs, layout)
}

pub struct DoomBridge {
    level: usize,
    mode: Mode,
    timing: usize,
    pace: usize,
    slow: bool,
    phase: Phase,
    cars: Vec<SideCar>,
    kegs: Vec<Keg>,
    layout: Layout,
    cam: SideCam,
    dropped: Vec<bool>,
    escaped: Vec<bool>,
    blasts: u32,
    elapsed: f32,
    calm: f32,
    fresh: bool,
    verdict: Option<Verdict>,
}

pub fn build(level: usize) -> (Recipe, Box<dyn Game>) {
    let level = level % NAMES.len();
    let mode = Mode::Sabotage;
    let (recipe, cars, kegs, layout) = build_level(level, mode, true);
    let cam = SideCam::new(layout.overview.0, layout.overview.1);
    let n = cars.len();
    let game = DoomBridge {
        level,
        mode,
        timing: 0,
        pace: 1,
        slow: false,
        phase: Phase::Setup,
        cars,
        kegs,
        layout,
        cam,
        dropped: vec![false; n],
        escaped: vec![false; n],
        blasts: 0,
        elapsed: 0.0,
        calm: 0.0,
        fresh: false,
        verdict: None,
    };
    (recipe, Box::new(game))
}

impl DoomBridge {
    fn dropped_count(&self) -> u32 {
        self.dropped.iter().filter(|&&b| b).count() as u32
    }

    fn escaped_count(&self) -> u32 {
        self.escaped.iter().filter(|&&b| b).count() as u32
    }

    fn score(&self) -> u32 {
        let car_dmg: f32 = self.cars.iter().map(|c| c.damage).sum();
        let bonus = match self.mode {
            Mode::Sabotage => self.dropped_count() as f32 * 650.0,
            Mode::Outrun => self.escaped_count() as f32 * 1_200.0,
        };
        (car_dmg * 0.55 + bonus + self.blasts as f32 * 350.0).round() as u32
    }

    fn detonate_pier(&mut self, idx: usize, field: &mut Field) {
        let pier = &mut self.layout.piers[idx];
        if pier.blown {
            return;
        }
        pier.blown = true;
        let center = pier.charge_at;
        field.world.remove(pier.body);
        field.bangs.push((center, 7.5));
        field.thump(0.8);
        self.blasts += 1;

        // Kick nearby spans and vehicles with a planar blast wave.
        let reach = 8.5;
        let power = 11.5;
        for &span in &self.layout.spans {
            let at = field.at(span);
            let delta = (at - center).with_z(0.0);
            let dist = delta.length();
            if dist < reach {
                let f = 1.0 - dist / reach;
                let dir = delta.normalize_or(Vec3::Y);
                let v =
                    field.world.velocity(span) + (dir + Vec3::Y * 0.65).normalize() * (power * f);
                field.world.push(span, v.clamp_length_max(18.0));
                field
                    .world
                    .spin(span, Vec3::Z * (dir.x.signum() * -2.2 * f));
            }
        }
        for car in &mut self.cars {
            car.blast(field, center, reach * 0.85, power);
        }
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
        let stars = match self.mode {
            Mode::Sabotage => {
                let d = self.dropped_count();
                if d >= 4 {
                    3
                } else if d >= 2 {
                    2
                } else if d >= 1 {
                    1
                } else {
                    0
                }
            }
            Mode::Outrun => {
                let e = self.escaped_count();
                if e >= 3 {
                    3
                } else if e >= 2 {
                    2
                } else if e >= 1 {
                    1
                } else {
                    0
                }
            }
        };
        let n = self.cars.len();
        let summary = match self.mode {
            Mode::Sabotage => format!(
                "{score} pts · {}/{n} cars dropped · {} blasts",
                self.dropped_count(),
                self.blasts
            ),
            Mode::Outrun => format!(
                "{score} pts · {}/{n} crossed · {} dropped",
                self.escaped_count(),
                self.dropped_count()
            ),
        };
        self.verdict = Some(Verdict {
            title: match (self.mode, stars) {
                (Mode::Sabotage, 3) => "Bridge demolished!".to_owned(),
                (Mode::Outrun, 3) => "Escaped the collapse!".to_owned(),
                (_, 2) => "Major collapse!".to_owned(),
                (_, 1) => "Partial drop".to_owned(),
                _ => "Still standing".to_owned(),
            },
            text: summary,
            stars: Some(stars),
            score: Some(score),
        });
    }
}

impl Game for DoomBridge {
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

        // 1. Drive convoy cars smoothly rightward while they remain on the upper deck.
        let target_speed = PACES[self.pace].1;
        for (idx, car) in self.cars.iter().enumerate() {
            let pos = car.chassis_pos(field);
            if pos.y > self.layout.deck_y - 1.5 && pos.x < self.layout.far_x + 14.0 {
                let speed = if self.mode == Mode::Outrun && idx == 0 {
                    target_speed * 1.22
                } else {
                    target_speed
                };
                car.drive(field, speed, 24.0);
                let v = field.world.velocity(car.chassis);
                if v.x < speed {
                    let accel = ((speed - v.x) * 3.5).clamp(0.0, 14.0);
                    let dv = vec3(accel * dt, 0.0, 0.0);
                    field.world.push(car.chassis, v + dv);
                    for p in &car.parts {
                        if !p.detached {
                            let pv = field.world.velocity(p.body);
                            field.world.push(p.body, pv + dv);
                        }
                    }
                    for w in &car.wheels {
                        if !w.detached {
                            let wv = field.world.velocity(w.body);
                            field.world.push(w.body, wv + dv);
                        }
                    }
                }
            }
        }

        // 2. Fire timed demolition charges according to mode & timing preset.
        if scoring && let Some(base_t) = TIMINGS[self.timing].1 {
            let shift = base_t - 2.2;
            for i in 0..self.layout.piers.len() {
                if !self.layout.piers[i].blown
                    && self.elapsed >= (self.layout.piers[i].auto_at + shift).max(0.45)
                {
                    self.detonate_pier(i, field);
                }
            }
        }

        // 3. Step cars, kegs, and canyon-drop / escape counters.
        for (idx, car) in self.cars.iter_mut().enumerate() {
            car.step(field, dt, scoring);
            if scoring {
                let p = car.chassis_pos(field);
                if !self.dropped[idx] && p.y < self.layout.deck_y - 5.0 {
                    self.dropped[idx] = true;
                }
                if !self.escaped[idx] && p.x > self.layout.far_x && p.y > self.layout.deck_y - 2.5 {
                    self.escaped[idx] = true;
                }
            }
        }
        let (blasts, _) = step_kegs(&mut self.kegs, &mut self.cars, field, dt);
        if scoring {
            self.blasts += blasts;
        }

        // 4. Camera follows the convoy across the bridge, then drops down to frame the river
        // gorge carnage cleanly above the bottom controls / verdict card.
        let any_blown = self.layout.piers.iter().any(|p| p.blown);
        let target = if self.mode == Mode::Outrun {
            let lead = self
                .cars
                .first()
                .map(|c| c.chassis_pos(field))
                .unwrap_or(self.layout.overview.0);
            vec2(
                lead.x.clamp(-18.0, 28.0),
                lead.y
                    .clamp(self.layout.canyon_y + 1.5, self.layout.deck_y + 1.0),
            )
        } else if self.phase == Phase::Done || (any_blown && self.elapsed > 3.6) {
            let mut sum = Vec2::ZERO;
            let mut cnt = 0.0_f32;
            for (idx, car) in self.cars.iter().enumerate() {
                if self.dropped[idx] {
                    sum += car.chassis_pos(field);
                    cnt += 1.0;
                }
            }
            let cx = if cnt > 0.0 {
                (sum.x / cnt).clamp(-14.0, 18.0)
            } else {
                1.0
            };
            let cy = if self.phase == Phase::Done {
                self.layout.canyon_y - 0.5
            } else {
                self.layout.canyon_y + 2.2
            };
            vec2(cx, cy)
        } else {
            let lead = self
                .cars
                .first()
                .map(|c| c.chassis_pos(field))
                .unwrap_or(self.layout.overview.0);
            vec2(
                (lead.x - 2.0).clamp(-14.0, 14.0),
                (self.layout.deck_y - 2.2).max(self.layout.canyon_y + 3.0),
            )
        };
        self.cam.follow(target, 35.0, dt);

        if self.phase == Phase::Running {
            let any_blown = self.layout.piers.iter().any(|p| p.blown);
            let max_speed = self.cars.iter().fold(0.0_f32, |m, c| m.max(c.speed(field)));
            let kegs_lit = self.kegs.iter().any(|k| !k.gone && k.lit.is_some());
            if any_blown && self.elapsed > 4.0 && max_speed < 0.7 && !kegs_lit {
                self.calm += dt;
            } else {
                self.calm = 0.0;
            }
            if self.calm > 1.4 || self.elapsed > 12.5 {
                self.finish();
            }
        }
    }

    fn remake(&mut self) -> Option<Recipe> {
        if !std::mem::take(&mut self.fresh) {
            return None;
        }
        let frozen = self.phase == Phase::Setup;
        let (recipe, cars, kegs, layout) = build_level(self.level, self.mode, frozen);
        let n = cars.len();
        self.dropped = vec![false; n];
        self.escaped = vec![false; n];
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
            let paces = PACES
                .iter()
                .enumerate()
                .map(|(k, &(label, _))| {
                    let mut key = Key::new(PACE + k, label);
                    key.on = self.pace == k;
                    key
                })
                .collect();
            let mode_label = match self.mode {
                Mode::Sabotage => "Sabotage ›",
                Mode::Outrun => "Outrun ›",
            };
            let mut go = Key::new(GO, "Send convoy!");
            go.main = true;
            go.apart = true;
            let main_row = vec![
                Key::new(MODE, mode_label),
                Key::new(TIMING, format!("{} ›", TIMINGS[self.timing].0)),
                go,
            ];
            vec![paces, main_row]
        } else {
            let mut row = Vec::new();
            let remaining = self.layout.piers.iter().any(|p| !p.blown);
            if self.phase == Phase::Running {
                let mut blow = Key::new(BLOW, "Blow piers!");
                blow.live = remaining;
                blow.main = remaining;
                row.push(blow);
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
            MODE if self.phase == Phase::Setup => {
                self.mode = match self.mode {
                    Mode::Sabotage => Mode::Outrun,
                    Mode::Outrun => Mode::Sabotage,
                };
                self.reset(false);
            }
            TIMING if self.phase == Phase::Setup => {
                self.timing = (self.timing + 1) % TIMINGS.len();
            }
            GO if self.phase == Phase::Setup => {
                self.reset(true);
            }
            BLOW if self.phase == Phase::Running => {
                for i in 0..self.layout.piers.len() {
                    if !self.layout.piers[i].blown {
                        self.detonate_pier(i, field);
                    }
                }
            }
            SLOW => {
                self.slow = !self.slow;
            }
            RESET => {
                self.reset(false);
            }
            k if k >= PACE && k < PACE + PACES.len() && self.phase == Phase::Setup => {
                self.pace = k - PACE;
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
        let n = self.cars.len();
        let second = match self.mode {
            Mode::Sabotage => ("Dropped", format!("{}/{n}", self.dropped_count())),
            Mode::Outrun => ("Crossed", format!("{}/{n}", self.escaped_count())),
        };
        Hud {
            facts: vec![("Score", self.score().to_string()), second],
            hint: (self.phase == Phase::Setup).then(|| {
                "Send the convoy across the bridge and blow the piers mid-crossing.".to_owned()
            }),
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}
