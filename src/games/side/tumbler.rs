//! Tumbler (a9): shove a break-apart 2.5D car down towering stairs, cliffs, and parking decks.

use std::f32::consts::PI;

use bevy::math::{Quat, Vec2, Vec3, vec2, vec3};

use super::{
    Keg, SideCam, backdrop,
    car::{Kind, Loadout, SideCar},
    step_kegs,
};
use crate::{
    camera::Orbit,
    games::{Field, Game, Hud, Key, Reach, Sight, Verdict},
    scene::{
        Body, GLASS, GRASS, PALE, ROCK, RUBBER, RUBBLE, Recipe, STEEL, STONE, Shape, Trim, WOOD,
    },
};

pub const NAMES: [&str; 3] = ["Concrete stairs", "Quarry ledges", "Parking ramp"];

const VEHICLE: usize = 0;
const TILT: usize = 1;
const PUSH: usize = 2;
const SLOW: usize = 3;
const RESET: usize = 4;
const POWER: usize = 10;

const TILTS: [(&str, f32, f32); 4] = [
    ("Flat", 0.0, 0.0),
    ("Nose", -0.55, -2.2),
    ("Roof", PI - 0.15, -1.6),
    ("Flip", -0.35, -5.8),
];
const POWERS: [(&str, f32, f32); 3] = [
    ("Nudge", 5.5, 0.4),
    ("Shove", 10.5, 1.4),
    ("Launch", 16.5, 3.2),
];

const DEPTH: f32 = 2.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Setup,
    Launching,
    Tumbling,
    Done,
}

struct Layout {
    launch: Vec2,
    overview: (Vec2, f32),
    floor_y: f32,
}

fn solid(recipe: &mut Recipe, at: Vec2, half: Vec2, angle: f32, color: u8) {
    recipe.bodies.push(Body {
        color,
        grip: 0.75,
        bounce: Some(0.12),
        turn: Quat::from_rotation_z(angle),
        ..Body::wall(
            Shape::Cuboid(vec3(half.x, half.y, DEPTH)),
            vec3(at.x, at.y, 0.0),
        )
    });
}

fn crate_box(recipe: &mut Recipe, at: Vec2) {
    let h = 0.44;
    recipe.bodies.push(Body {
        color: WOOD,
        density: 0.9,
        drag: 0.45,
        planar: true,
        bounce: Some(0.08),
        ..Body::new(Shape::Cuboid(vec3(h, h, h)), vec3(at.x, at.y + h, 0.0))
    });
}

fn build_level(
    level: usize,
    kind: Kind,
    tilt_idx: usize,
    fixed_hero: bool,
) -> (Recipe, SideCar, Vec<SideCar>, Vec<Keg>, Layout) {
    let mut recipe = Recipe::default();
    let mut kegs = Vec::new();
    let mut parked = Vec::new();
    let (_, pitch, _) = TILTS[tilt_idx];

    let layout = match level % NAMES.len() {
        // Level 0: Concrete stairs
        0 => {
            backdrop(&mut recipe, -30.0, 34.0, |x| {
                let t = ((x + 18.0) / 28.0).clamp(0.0, 1.0);
                18.0 * (1.0 - t)
            });
            // Top launch terrace
            solid(&mut recipe, vec2(-22.0, 9.0), vec2(4.0, 9.0), 0.0, STONE);
            let steps = 14;
            let step_w = 1.95;
            let step_h = 18.0 / steps as f32;
            for i in 0..steps {
                let x = -18.0 + (i as f32 + 0.5) * step_w;
                let top = 18.0 - (i as f32 + 1.0) * step_h;
                let h = (top + 2.0) * 0.5;
                let col = if i % 2 == 0 { STONE } else { RUBBLE };
                solid(
                    &mut recipe,
                    vec2(x, top - h),
                    vec2(step_w * 0.52, h),
                    0.0,
                    col,
                );
                if i == 4 || i == 9 {
                    kegs.push(Keg::spawn(&mut recipe, vec2(x, top)));
                }
                if i == 7 {
                    crate_box(&mut recipe, vec2(x - 0.2, top));
                    crate_box(&mut recipe, vec2(x + 0.3, top + 0.88));
                }
            }
            // Bottom landing + tall catch wall (starts cleanly at y = 0 to avoid z-fighting)
            solid(&mut recipe, vec2(17.5, -6.0), vec2(24.0, 6.0), 0.0, RUBBER);
            solid(&mut recipe, vec2(28.5, 14.0), vec2(1.0, 14.0), 0.0, STONE);
            // Road stripe trim on bottom pit
            recipe.trims.push(Trim::new(
                0,
                vec3(17.5, 0.02, 0.0),
                vec3(9.0, 0.02, 0.08),
                PALE,
            ));
            parked.push(SideCar::spawn(
                &mut recipe,
                Kind::Sedan,
                vec2(14.5, 0.02),
                0.0,
                Loadout::default(),
                Some(3),
                false,
            ));
            parked.push(SideCar::spawn(
                &mut recipe,
                Kind::Van,
                vec2(21.0, 0.02),
                0.0,
                Loadout::default(),
                Some(PALE),
                false,
            ));
            Layout {
                launch: vec2(-20.2, 18.02),
                overview: (vec2(-18.8, 17.4), 27.0),
                floor_y: 0.0,
            }
        }
        // Level 1: Quarry ledges
        1 => {
            backdrop(&mut recipe, -30.0, 36.0, |x| {
                let t = ((x + 16.0) / 30.0).clamp(0.0, 1.0);
                22.0 * (1.0 - t)
            });
            // High quarry rim
            solid(&mut recipe, vec2(-22.0, 11.0), vec2(4.2, 11.0), 0.0, ROCK);
            // Staggered rocky bounce shelves
            let ledges = [
                (vec2(-14.2, 16.2), vec2(3.0, 0.7), -0.22, ROCK),
                (vec2(-7.5, 11.6), vec2(3.2, 0.7), -0.18, RUBBLE),
                (vec2(-1.0, 7.2), vec2(3.1, 0.7), -0.26, ROCK),
                (vec2(6.0, 3.4), vec2(3.3, 0.65), -0.14, RUBBLE),
            ];
            for (i, &(at, half, ang, col)) in ledges.iter().enumerate() {
                solid(&mut recipe, at, half, ang, col);
                if i == 0 || i == 2 {
                    kegs.push(Keg::spawn(&mut recipe, vec2(at.x + 0.8, at.y + 0.9)));
                }
                if i == 1 {
                    crate_box(&mut recipe, vec2(at.x, at.y + 0.9));
                    crate_box(&mut recipe, vec2(at.x + 0.95, at.y + 0.9));
                }
            }
            // Quarry floor + right cliff face
            solid(&mut recipe, vec2(17.0, -6.0), vec2(24.0, 6.0), 0.0, GRASS);
            solid(&mut recipe, vec2(30.5, 14.5), vec2(1.2, 14.5), 0.0, ROCK);
            kegs.push(Keg::spawn(&mut recipe, vec2(12.2, 0.02)));
            parked.push(SideCar::spawn(
                &mut recipe,
                Kind::Compact,
                vec2(16.5, 0.02),
                0.0,
                Loadout::default(),
                Some(4),
                false,
            ));
            parked.push(SideCar::spawn(
                &mut recipe,
                Kind::Truck,
                vec2(23.2, 0.02),
                0.0,
                Loadout::default(),
                Some(5),
                false,
            ));
            Layout {
                launch: vec2(-20.2, 22.02),
                overview: (vec2(-18.8, 21.4), 27.5),
                floor_y: 0.0,
            }
        }
        // Level 2: Multi-tier parking ramp
        _ => {
            backdrop(&mut recipe, -30.0, 36.0, |_| 0.0);
            // Back column tower
            solid(&mut recipe, vec2(-24.0, 10.0), vec2(1.0, 10.5), 0.0, STEEL);
            // 3 tiered cantilevered parking decks with kicker curbs
            let decks = [
                (vec2(-18.0, 17.4), vec2(5.2, 0.45), -0.10),
                (vec2(-7.5, 11.5), vec2(5.8, 0.45), -0.14),
                (vec2(3.5, 5.8), vec2(5.8, 0.45), -0.12),
            ];
            for (i, &(at, half, ang)) in decks.iter().enumerate() {
                solid(&mut recipe, at, half, ang, STONE);
                // Guard curb at lip
                let lip_x = at.x + half.x - 0.6;
                let lip_y = at.y - half.x * ang.sin() + 0.55;
                solid(
                    &mut recipe,
                    vec2(lip_x, lip_y),
                    vec2(0.35, 0.22),
                    0.0,
                    GLASS,
                );
                if i > 0 {
                    kegs.push(Keg::spawn(&mut recipe, vec2(at.x - 0.5, at.y + 0.65)));
                }
            }
            // Ground deck + tall end barrier
            solid(&mut recipe, vec2(16.5, -6.0), vec2(26.0, 6.0), 0.0, RUBBER);
            solid(&mut recipe, vec2(31.5, 14.0), vec2(1.0, 14.0), 0.0, STEEL);
            for (k, x) in [13.0, 19.0, 25.0].into_iter().enumerate() {
                parked.push(SideCar::spawn(
                    &mut recipe,
                    Kind::ALL[k % 3],
                    vec2(x, 0.02),
                    0.0,
                    Loadout::default(),
                    Some((k as u8 + 2) % 6),
                    false,
                ));
            }
            Layout {
                launch: vec2(-20.4, 18.18),
                overview: (vec2(-18.8, 17.4), 27.5),
                floor_y: 0.0,
            }
        }
    };

    let mut hero = SideCar::spawn(
        &mut recipe,
        kind,
        layout.launch,
        pitch,
        Loadout::default(),
        None,
        fixed_hero,
    );
    let joint_count = recipe.joints.len();
    hero.bind(joint_count);
    for car in &mut parked {
        car.bind(joint_count);
    }
    (recipe, hero, parked, kegs, layout)
}

pub struct Tumbler {
    level: usize,
    kind: Kind,
    tilt: usize,
    power: usize,
    slow: bool,
    phase: Phase,
    hero: SideCar,
    parked: Vec<SideCar>,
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
    let kind = Kind::Sedan;
    let tilt = 1; // Nose-first default for instant dramatic tumbles
    let (recipe, hero, parked, kegs, layout) = build_level(level, kind, tilt, true);
    let cam = SideCam::new(layout.overview.0, layout.overview.1);
    let game = Tumbler {
        level,
        kind,
        tilt,
        power: 1,
        slow: false,
        phase: Phase::Setup,
        hero,
        parked,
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

impl Tumbler {
    fn score(&self) -> u32 {
        let parked_dmg: f32 = self.parked.iter().map(|c| c.damage).sum();
        (self.hero.damage + parked_dmg * 0.8 + self.blasts as f32 * 450.0).round() as u32
    }

    fn reset(&mut self, launch: bool) {
        self.phase = if launch {
            Phase::Launching
        } else {
            Phase::Setup
        };
        self.blasts = 0;
        self.elapsed = 0.0;
        self.calm = 0.0;
        self.verdict = None;
        self.fresh = true;
    }

    fn finish(&mut self) {
        self.phase = Phase::Done;
        let score = self.score();
        let stars = if score >= 3_800 {
            3
        } else if score >= 2_200 {
            2
        } else if score >= 1_000 {
            1
        } else {
            0
        };
        let hero_lost = self.hero.parts_lost;
        let traffic_lost: u32 = self.parked.iter().map(|c| c.parts_lost).sum();
        let extra = if traffic_lost > 0 {
            format!(" · +{traffic_lost} traffic parts")
        } else {
            String::new()
        };
        self.verdict = Some(Verdict {
            title: match stars {
                3 => "Totaled!".to_owned(),
                2 => "Wrecked!".to_owned(),
                1 => "Battered".to_owned(),
                _ => "Scratched".to_owned(),
            },
            text: format!(
                "{score} pts · {} flip{} · {hero_lost}/{} parts{extra}",
                self.hero.flips,
                if self.hero.flips == 1 { "" } else { "s" },
                self.hero.total_parts(),
            ),
            stars: Some(stars),
            score: Some(score),
        });
    }
}

impl Game for Tumbler {
    fn step(&mut self, field: &mut Field, dt: f32, _gravity: f32) {
        match self.phase {
            Phase::Setup => {
                self.hero.step(field, dt, false);
                for car in &mut self.parked {
                    car.step(field, dt, false);
                }
                self.cam
                    .follow(self.layout.overview.0, self.layout.overview.1, dt);
                return;
            }
            Phase::Launching => {
                let (_, vx, vy) = POWERS[self.power];
                let (_, _, spin) = TILTS[self.tilt];
                self.hero.launch(field, vec2(vx, vy), spin);
                self.phase = Phase::Tumbling;
                return;
            }
            Phase::Tumbling | Phase::Done => {}
        }

        let scoring = self.phase == Phase::Tumbling;
        self.elapsed += dt;
        self.hero.step(field, dt, scoring);
        for car in &mut self.parked {
            car.step(field, dt, scoring);
        }
        // Step explosive kegs against both hero and parked cars.
        let mut all_cars = Vec::with_capacity(1 + self.parked.len());
        all_cars.push(self.hero.clone());
        all_cars.extend(self.parked.iter().cloned());
        let (blasts, _) = step_kegs(&mut self.kegs, &mut all_cars, field, dt);
        self.hero = all_cars.remove(0);
        self.parked = all_cars;
        if scoring {
            self.blasts += blasts;
        }

        // Track the hero car smoothly, keeping the wreck well above the bottom buttons/card.
        let pos = self.hero.chassis_pos(field);
        let vel = field.world.velocity(self.hero.chassis);
        let lead = vec2(vel.x * 0.25, vel.y * 0.12).clamp_length_max(4.5);
        let floor_bias = if self.phase == Phase::Done { -1.2 } else { 0.8 };
        let target = vec2(
            (pos.x + lead.x).clamp(-20.0, 25.0),
            (pos.y + lead.y - 1.0).clamp(self.layout.floor_y + floor_bias, 25.0),
        );
        let speed = vel.length();
        let dist = (24.0 + speed * 0.30).clamp(23.5, 32.0);
        self.cam.follow(target, dist, dt);

        if self.phase == Phase::Tumbling {
            let max_speed = self
                .parked
                .iter()
                .fold(self.hero.speed(field), |m, c| m.max(c.speed(field)));
            let kegs_lit = self.kegs.iter().any(|k| !k.gone && k.lit.is_some());
            if self.elapsed > 1.2 && max_speed < 0.45 && !kegs_lit {
                self.calm += dt;
            } else {
                self.calm = 0.0;
            }
            if self.calm > 1.4 || self.elapsed > 11.0 || pos.y < self.layout.floor_y - 8.0 {
                self.finish();
            }
        }
    }

    fn remake(&mut self) -> Option<Recipe> {
        if !std::mem::take(&mut self.fresh) {
            return None;
        }
        let fixed_hero = self.phase == Phase::Setup;
        let (recipe, hero, parked, kegs, layout) =
            build_level(self.level, self.kind, self.tilt, fixed_hero);
        self.hero = hero;
        self.parked = parked;
        self.kegs = kegs;
        self.layout = layout;
        if fixed_hero {
            self.cam = SideCam::new(self.layout.overview.0, self.layout.overview.1);
        }
        Some(recipe)
    }

    fn keys(&self) -> Vec<Vec<Key>> {
        let setup = self.phase == Phase::Setup;
        if setup {
            let powers = POWERS
                .iter()
                .enumerate()
                .map(|(k, &(label, _, _))| {
                    let mut key = Key::new(POWER + k, label);
                    key.on = self.power == k;
                    key
                })
                .collect();
            let mut go = Key::new(PUSH, "Push!");
            go.main = true;
            go.apart = true;
            let main_row = vec![
                Key::new(VEHICLE, format!("{} ›", self.kind.name())),
                Key::new(TILT, format!("{} ›", TILTS[self.tilt].0)),
                go,
            ];
            vec![powers, main_row]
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
            TILT if self.phase == Phase::Setup => {
                self.tilt = (self.tilt + 1) % TILTS.len();
                self.reset(false);
            }
            PUSH if self.phase == Phase::Setup => {
                self.reset(true);
            }
            SLOW => {
                self.slow = !self.slow;
            }
            RESET => {
                self.reset(false);
            }
            k if k >= POWER && k < POWER + POWERS.len() && self.phase == Phase::Setup => {
                self.power = k - POWER;
            }
            _ => {}
        }
    }

    fn slow(&self) -> f32 {
        if self.slow && self.phase == Phase::Tumbling {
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
        let facts = vec![
            ("Score", self.score().to_string()),
            (
                "Parts",
                format!("{}/{}", self.hero.parts_lost, self.hero.total_parts()),
            ),
        ];
        Hud {
            facts,
            hint: (self.phase == Phase::Setup).then(|| {
                "Pick a car, tilt, and push force, then shove it off the edge.".to_owned()
            }),
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}
