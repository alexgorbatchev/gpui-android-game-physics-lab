//! Scrapyard plow (a16): bumpy downhill side-view scrapyard track packed with stacked junker
//! cars, destructible wooden shacks, dirt jumps, and explosive kegs, with pre-run bolt-on
//! upgrades (wedge plow, roof rocket, monster tires, hood bomb).

use bevy::math::{Quat, Vec2, Vec3, vec2, vec3};

use super::{
    Keg, SideCam, backdrop,
    car::{Kind, Loadout, SideCar},
    step_kegs,
};
use crate::{
    camera::Orbit,
    games::{Field, Game, Hud, Key, Reach, Sight, Verdict},
    scene::{BRASS, Body, PALE, RED, ROCK, RUBBER, Recipe, STEEL, STONE, Shape, Trim, WOOD},
};

pub const NAMES: [&str; 3] = ["Junkyard run", "Shack alley", "Mega gauntlet"];

const PLOW: usize = 0;
const ROCKET: usize = 1;
const MONSTER: usize = 2;
const BOMB: usize = 3;
const VEHICLE: usize = 4;
const GO: usize = 5;
const BOOST: usize = 6;
const DETONATE: usize = 7;
const SLOW: usize = 8;
const RESET: usize = 9;

const DEPTH: f32 = 2.3;
const MAX_BOLTS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Setup,
    Launching,
    Running,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bolt {
    Plow,
    Rocket,
    Monster,
    Bomb,
}

impl Bolt {
    fn from_key(key: usize) -> Option<Self> {
        match key {
            PLOW => Some(Self::Plow),
            ROCKET => Some(Self::Rocket),
            MONSTER => Some(Self::Monster),
            BOMB => Some(Self::Bomb),
            _ => None,
        }
    }
}

struct Layout {
    start_x: f32,
    end_x: f32,
    end_y: f32,
    start_vel: Vec2,
    overview: (Vec2, f32),
}

/// Smooth bumpy downhill scrapyard terrain height at horizontal coordinate `x`.
fn ground_y(level: usize, x: f32) -> f32 {
    match level % NAMES.len() {
        // Level 0: Junkyard run — gentle downhill + two kickers + rolling moguls.
        0 => {
            let slope = if x <= 0.0 {
                12.5
            } else {
                (12.5 - x * 0.135).max(0.0)
            };
            let moguls = if x > 4.0 && x < 86.0 {
                0.35 * ((x - 4.0) * 0.36).sin()
            } else {
                0.0
            };
            let bump1 = 1.15 * (-((x - 24.0) / 3.4).powi(2)).exp();
            let bump2 = 1.35 * (-((x - 56.0) / 3.6).powi(2)).exp();
            slope + moguls + bump1 + bump2
        }
        // Level 1: Shack alley — brisk downhill past 3 shacks with a mid-track double kicker.
        1 => {
            let slope = if x <= 0.0 {
                15.0
            } else {
                (15.0 - x * 0.15).max(0.0)
            };
            let moguls = if x > 4.0 && x < 94.0 {
                0.4 * ((x - 4.0) * 0.32).sin()
            } else {
                0.0
            };
            let bump1 = 1.25 * (-((x - 36.0) / 3.3).powi(2)).exp();
            let bump2 = 1.45 * (-((x - 70.0) / 3.6).powi(2)).exp();
            slope + moguls + bump1 + bump2
        }
        // Level 2: Mega gauntlet — steep downhill with big jumps and heavy scrap stacks.
        _ => {
            let slope = if x <= 0.0 {
                18.0
            } else {
                (18.0 - x * 0.165).max(0.0)
            };
            let moguls = if x > 4.0 && x < 104.0 {
                0.45 * ((x - 4.0) * 0.34).sin()
            } else {
                0.0
            };
            let bump1 = 1.45 * (-((x - 28.0) / 3.5).powi(2)).exp();
            let bump2 = 1.55 * (-((x - 62.0) / 3.8).powi(2)).exp();
            let bump3 = 1.35 * (-((x - 90.0) / 3.4).powi(2)).exp();
            slope + moguls + bump1 + bump2 + bump3
        }
    }
}

fn ground_pitch(level: usize, x: f32) -> f32 {
    let dy = ground_y(level, x + 0.5) - ground_y(level, x - 0.5);
    dy.atan2(1.0)
}

fn solid(recipe: &mut Recipe, at: Vec2, half: Vec2, angle: f32, color: u8, grip: f32, z_off: f32) {
    recipe.bodies.push(Body {
        color,
        grip,
        bounce: Some(0.04),
        turn: Quat::from_rotation_z(angle),
        ..Body::wall(
            Shape::Cuboid(vec3(half.x, half.y, DEPTH - z_off)),
            vec3(at.x, at.y, 0.0),
        )
    });
}

/// Builds a smooth, non-z-fighting bumpy downhill scrapyard road from `x0` to `x1`.
fn build_track(recipe: &mut Recipe, level: usize, x0: f32, x1: f32, color: u8) {
    let step = 3.2;
    let count = ((x1 - x0) / step).ceil() as usize;
    let mut pts = Vec::with_capacity(count + 1);
    for i in 0..=count {
        let x = x0 + (x1 - x0) * (i as f32 / count as f32);
        pts.push(vec2(x, ground_y(level, x)));
    }
    for (i, w) in pts.windows(2).enumerate() {
        let a = w[0];
        let b = w[1];
        let delta = b - a;
        let len = delta.length();
        let ang = delta.y.atan2(delta.x);
        let mid = (a + b) * 0.5;
        let normal = vec2(-delta.y, delta.x) / len.max(1e-4);
        let thick = 0.34;
        let center = mid - normal * thick;
        let z_off = if i % 2 == 1 { 0.02 } else { 0.0 };
        solid(
            recipe,
            center,
            vec2(len * 0.5 + 0.04, thick),
            ang,
            color,
            0.72,
            z_off,
        );
        // Smooth sloped bedrock fill right beneath the thin road deck so valleys never crack
        // and no deep overhang shadow bands appear.
        let fill_h = 10.0;
        let fill_center = mid - normal * (thick * 2.0 + fill_h * 0.5 - 0.06);
        recipe.trims.push(Trim {
            turn: Quat::from_rotation_z(ang),
            ..Trim::new(
                0,
                vec3(fill_center.x, fill_center.y, -0.04 - z_off),
                vec3(len * 0.62, fill_h * 0.5, DEPTH - 0.08 - z_off),
                ROCK,
            )
        });
    }
    // Distance marker posts every 20 m behind the track.
    let mut d = 20.0;
    let mut idx = 0usize;
    while d < x1 - 6.0 {
        let y = ground_y(level, d);
        recipe.trims.push(Trim::new(
            0,
            vec3(d, y + 1.5, -2.55),
            vec3(0.10, 1.5, 0.10),
            PALE,
        ));
        recipe.trims.push(Trim::new(
            0,
            vec3(d + 0.42, y + 2.65, -2.55),
            vec3(0.42, 0.30, 0.08),
            if idx.is_multiple_of(2) { RED } else { BRASS },
        ));
        d += 20.0;
        idx += 1;
    }
    // Low roadside scrap curb piles tucked cleanly between background tree positions.
    let mut sx = x0 + 2.7;
    let mut k = 0usize;
    while sx < x1 - 4.0 {
        let sy = ground_y(level, sx);
        let h = 0.32 + (k % 2) as f32 * 0.14;
        recipe.trims.push(Trim::new(
            0,
            vec3(sx, sy + h, -2.95),
            vec3(0.85, h, 0.55),
            if k.is_multiple_of(2) { STEEL } else { RUBBER },
        ));
        sx += 10.8;
        k += 1;
    }
}

/// Spawns a destructible wooden scrapyard shack (walls, crossbeam, pitched roof, interior crates).
fn shack(recipe: &mut Recipe, props: &mut Vec<usize>, level: usize, x: f32) {
    let y = ground_y(level, x) + 0.05;
    let mut plank = |at: Vec2, half: Vec2, ang: f32, color: u8, density: f32| {
        let id = recipe.bodies.len();
        recipe.bodies.push(Body {
            color,
            density,
            grip: 0.7,
            drag: 0.25,
            planar: true,
            bounce: Some(0.05),
            turn: Quat::from_rotation_z(ang),
            ..Body::new(
                Shape::Cuboid(vec3(half.x, half.y, 1.25)),
                vec3(at.x, at.y, 0.0),
            )
        });
        props.push(id);
    };
    let left_y = ground_y(level, x - 2.1) + 0.05;
    let right_y = ground_y(level, x + 2.1) + 0.05;
    let top_y = left_y.max(right_y) + 3.45;
    // Left and right timber posts
    plank(
        vec2(x - 2.1, left_y + 1.65),
        vec2(0.20, 1.65),
        0.0,
        WOOD,
        0.7,
    );
    plank(
        vec2(x + 2.1, right_y + 1.65),
        vec2(0.20, 1.65),
        0.0,
        WOOD,
        0.7,
    );
    // Cross tie beam
    plank(vec2(x, top_y), vec2(2.45, 0.20), 0.0, RED, 0.65);
    // Pitched tin/wood roof planks
    plank(
        vec2(x - 1.15, top_y + 0.78),
        vec2(1.40, 0.16),
        0.38,
        STEEL,
        0.65,
    );
    plank(
        vec2(x + 1.15, top_y + 0.78),
        vec2(1.40, 0.16),
        -0.38,
        STEEL,
        0.65,
    );
    // Wooden crates stacked inside
    for row in 0..2 {
        plank(
            vec2(x - 0.55 + row as f32 * 0.18, y + 0.44 + row as f32 * 0.88),
            vec2(0.42, 0.42),
            0.0,
            BRASS,
            0.6,
        );
    }
}

/// Spawns a neat stack of smashable scrapyard crates aligned flush to the hillside slope.
fn crate_stack(recipe: &mut Recipe, props: &mut Vec<usize>, level: usize, x: f32, rows: usize) {
    let base = vec2(x, ground_y(level, x) + 0.03);
    let ang = ground_pitch(level, x);
    let up = vec2(-ang.sin(), ang.cos());
    let along = vec2(ang.cos(), ang.sin());
    for r in 0..rows {
        let id = recipe.bodies.len();
        let at = base + up * (0.48 + r as f32 * 0.94) + along * ((r % 2) as f32 * 0.06);
        recipe.bodies.push(Body {
            color: if r.is_multiple_of(2) { WOOD } else { BRASS },
            density: 0.65,
            grip: 0.65,
            drag: 0.25,
            planar: true,
            bounce: Some(0.06),
            turn: Quat::from_rotation_z(ang),
            ..Body::new(Shape::Cuboid(vec3(0.46, 0.46, 1.05)), vec3(at.x, at.y, 0.0))
        });
        props.push(id);
    }
}

fn spawn_junker(
    recipe: &mut Recipe,
    targets: &mut Vec<SideCar>,
    level: usize,
    x: f32,
    lift: f32,
    kind: Kind,
    color: u8,
) {
    let y = ground_y(level, x) + 0.04 + lift;
    let pitch = if lift > 0.1 {
        0.0
    } else {
        ground_pitch(level, x)
    };
    targets.push(SideCar::spawn(
        recipe,
        kind,
        vec2(x, y),
        pitch,
        Loadout::default(),
        Some(color),
        false,
    ));
}

fn build_level(
    level: usize,
    kind: Kind,
    loadout: Loadout,
    frozen_hero: bool,
) -> (Recipe, SideCar, Vec<SideCar>, Vec<Keg>, Vec<usize>, Layout) {
    let mut recipe = Recipe::default();
    let mut targets = Vec::new();
    let mut kegs = Vec::new();
    let mut props = Vec::new();

    let (end_x, track_color, hero_x) = match level % NAMES.len() {
        0 => (98.0, STONE, -4.5),
        1 => (108.0, RUBBER, -4.5),
        _ => (118.0, STONE, -4.5),
    };

    backdrop(&mut recipe, -16.0, end_x + 12.0, |x| ground_y(level, x));
    build_track(&mut recipe, level, -14.0, end_x, track_color);

    // Left start stop and right end backstop starting strictly at the surface height.
    let start_floor = ground_y(level, -14.0);
    solid(
        &mut recipe,
        vec2(-14.0, start_floor + 6.0),
        vec2(0.8, 6.0),
        0.0,
        STEEL,
        0.7,
        0.02,
    );
    let end_y = ground_y(level, end_x);
    solid(
        &mut recipe,
        vec2(end_x, end_y + 10.0),
        vec2(1.2, 10.0),
        0.0,
        STEEL,
        0.7,
        0.02,
    );

    match level % NAMES.len() {
        // Level 0: Junkyard run
        0 => {
            crate_stack(&mut recipe, &mut props, level, 1.4, 2);
            kegs.push(Keg::spawn(
                &mut recipe,
                vec2(6.5, ground_y(level, 6.5) + 0.04),
            ));
            spawn_junker(
                &mut recipe,
                &mut targets,
                level,
                17.5,
                0.0,
                Kind::Compact,
                0,
            );
            spawn_junker(&mut recipe, &mut targets, level, 32.5, 0.0, Kind::Sedan, 3);
            kegs.push(Keg::spawn(
                &mut recipe,
                vec2(38.5, ground_y(level, 38.5) + 0.04),
            ));
            shack(&mut recipe, &mut props, level, 46.0);
            kegs.push(Keg::spawn(
                &mut recipe,
                vec2(47.0, ground_y(level, 47.0) + 0.04),
            ));
            spawn_junker(&mut recipe, &mut targets, level, 66.0, 0.0, Kind::Van, PALE);
            spawn_junker(
                &mut recipe,
                &mut targets,
                level,
                66.0,
                1.95,
                Kind::Compact,
                5,
            );
            crate_stack(&mut recipe, &mut props, level, 76.0, 3);
            kegs.push(Keg::spawn(
                &mut recipe,
                vec2(82.0, ground_y(level, 82.0) + 0.04),
            ));
            spawn_junker(&mut recipe, &mut targets, level, 88.0, 0.0, Kind::Truck, 4);
        }
        // Level 1: Shack alley
        1 => {
            kegs.push(Keg::spawn(
                &mut recipe,
                vec2(10.0, ground_y(level, 10.0) + 0.04),
            ));
            shack(&mut recipe, &mut props, level, 18.0);
            kegs.push(Keg::spawn(
                &mut recipe,
                vec2(18.8, ground_y(level, 18.8) + 0.04),
            ));
            spawn_junker(&mut recipe, &mut targets, level, 29.0, 0.0, Kind::Sedan, 3);
            shack(&mut recipe, &mut props, level, 47.5);
            kegs.push(Keg::spawn(
                &mut recipe,
                vec2(48.3, ground_y(level, 48.3) + 0.04),
            ));
            spawn_junker(&mut recipe, &mut targets, level, 58.0, 0.0, Kind::Van, PALE);
            spawn_junker(
                &mut recipe,
                &mut targets,
                level,
                63.0,
                0.0,
                Kind::Compact,
                0,
            );
            shack(&mut recipe, &mut props, level, 81.5);
            kegs.push(Keg::spawn(
                &mut recipe,
                vec2(82.3, ground_y(level, 82.3) + 0.04),
            ));
            spawn_junker(&mut recipe, &mut targets, level, 93.0, 0.0, Kind::Truck, 2);
            spawn_junker(
                &mut recipe,
                &mut targets,
                level,
                93.0,
                2.05,
                Kind::Compact,
                5,
            );
        }
        // Level 2: Mega gauntlet
        _ => {
            crate_stack(&mut recipe, &mut props, level, 8.0, 3);
            kegs.push(Keg::spawn(
                &mut recipe,
                vec2(13.0, ground_y(level, 13.0) + 0.04),
            ));
            spawn_junker(&mut recipe, &mut targets, level, 19.0, 0.0, Kind::Sedan, 0);
            spawn_junker(
                &mut recipe,
                &mut targets,
                level,
                19.0,
                1.75,
                Kind::Compact,
                3,
            );
            shack(&mut recipe, &mut props, level, 39.0);
            kegs.push(Keg::spawn(
                &mut recipe,
                vec2(39.8, ground_y(level, 39.8) + 0.04),
            ));
            spawn_junker(&mut recipe, &mut targets, level, 51.0, 0.0, Kind::Van, PALE);
            kegs.push(Keg::spawn(
                &mut recipe,
                vec2(56.5, ground_y(level, 56.5) + 0.04),
            ));
            spawn_junker(&mut recipe, &mut targets, level, 73.0, 0.0, Kind::Truck, 4);
            spawn_junker(
                &mut recipe,
                &mut targets,
                level,
                73.0,
                2.05,
                Kind::Compact,
                5,
            );
            shack(&mut recipe, &mut props, level, 84.5);
            kegs.push(Keg::spawn(
                &mut recipe,
                vec2(85.3, ground_y(level, 85.3) + 0.04),
            ));
            crate_stack(&mut recipe, &mut props, level, 98.0, 4);
            kegs.push(Keg::spawn(
                &mut recipe,
                vec2(102.0, ground_y(level, 102.0) + 0.04),
            ));
            spawn_junker(&mut recipe, &mut targets, level, 108.0, 0.0, Kind::Van, 3);
            spawn_junker(
                &mut recipe,
                &mut targets,
                level,
                108.0,
                1.95,
                Kind::Sedan,
                1,
            );
        }
    }

    let hero_y = ground_y(level, hero_x) + 0.03;
    let hero_pitch = ground_pitch(level, hero_x);
    let mut hero = SideCar::spawn(
        &mut recipe,
        kind,
        vec2(hero_x, hero_y),
        hero_pitch,
        loadout,
        None,
        frozen_hero,
    );
    let joint_count = recipe.joints.len();
    hero.bind(joint_count);
    // Reinforce the scrapyard plow rig slightly so it stays recognizable as it busts through cars.
    for part in &mut hero.parts {
        part.force_limit *= 1.45;
        part.jolt_limit *= 1.45;
    }
    for wheel in &mut hero.wheels {
        wheel.pull_limit *= 1.5;
        wheel.jolt_limit *= 1.5;
    }
    for car in &mut targets {
        car.bind(joint_count);
    }

    let layout = Layout {
        start_x: hero_x,
        end_x,
        end_y,
        start_vel: vec2(12.0, 0.0),
        overview: (vec2(hero_x + 1.8, hero_y + 1.0), 33.0),
    };
    (recipe, hero, targets, kegs, props, layout)
}

/// Blasts dynamic bodies and target cars from the hero's nose-mounted hood bomb.
fn detonate_hood_bomb(
    center: Vec3,
    hero: &mut SideCar,
    targets: &mut [SideCar],
    kegs: &mut [Keg],
    field: &mut Field,
) {
    let reach = 7.6;
    let power = 21.0;
    if let Some(b) = hero.bomb_body {
        field.remove(b);
    }
    field.bangs.push((center, reach * 0.72));
    field.thump(0.95);
    for keg in kegs.iter_mut() {
        if !keg.gone && keg.lit.is_none() && field.at(keg.body).distance(center) < reach {
            keg.lit = Some(0.06);
        }
    }
    for k in 0..field.bodies.len() {
        if field.bodies[k].fixed || k == hero.chassis || Some(k) == hero.bomb_body {
            continue;
        }
        // Keep the hero's own chassis moving forward instead of blowing it backward.
        let pos = field.at(k);
        let off = (pos - center).with_z(0.0);
        let dist = off.length();
        if dist >= reach {
            continue;
        }
        let falloff = (1.0 - dist / reach).powi(2);
        let dir = if dist > 0.05 { off / dist } else { Vec3::Y };
        let kick = (dir + Vec3::Y * 0.45).normalize() * (power * falloff);
        let vel = field.world.velocity(k) + kick;
        field.world.push(k, vel.clamp_length_max(30.0));
        field
            .world
            .spin(k, Vec3::Z * (dir.x.signum() * -8.0 * falloff));
    }
    for c in targets.iter_mut() {
        c.blast(field, center, reach, power);
    }
}

pub struct Plow {
    level: usize,
    kind: Kind,
    bolts: Vec<Bolt>,
    slow: bool,
    phase: Phase,
    hero: SideCar,
    targets: Vec<SideCar>,
    kegs: Vec<Keg>,
    props: Vec<usize>,
    prop_homes: Vec<Vec2>,
    props_smashed: u32,
    layout: Layout,
    cam: SideCam,
    boost_fuel: f32,
    boosting: bool,
    max_dist: f32,
    blasts: u32,
    final_score: Option<u32>,
    elapsed: f32,
    calm: f32,
    fresh: bool,
    verdict: Option<Verdict>,
}

fn loadout_from(bolts: &[Bolt]) -> Loadout {
    Loadout {
        plow: bolts.contains(&Bolt::Plow),
        thruster: bolts.contains(&Bolt::Rocket),
        monster: bolts.contains(&Bolt::Monster),
        bomb: bolts.contains(&Bolt::Bomb),
    }
}

pub fn build(level: usize) -> (Recipe, Box<dyn Game>) {
    let level = level % NAMES.len();
    let kind = Kind::Truck;
    let bolts = vec![Bolt::Plow, Bolt::Rocket];
    let loadout = loadout_from(&bolts);
    let (recipe, hero, targets, kegs, props, layout) = build_level(level, kind, loadout, true);
    let prop_homes = props
        .iter()
        .map(|&id| {
            let p = recipe.bodies[id].at;
            vec2(p.x, p.y)
        })
        .collect();
    let cam = SideCam::new(layout.overview.0, layout.overview.1);
    let game = Plow {
        level,
        kind,
        bolts,
        slow: false,
        phase: Phase::Setup,
        hero,
        targets,
        kegs,
        props,
        prop_homes,
        props_smashed: 0,
        layout,
        cam,
        boost_fuel: 2.2,
        boosting: false,
        max_dist: 0.0,
        blasts: 0,
        final_score: None,
        elapsed: 0.0,
        calm: 0.0,
        fresh: false,
        verdict: None,
    };
    (recipe, Box::new(game))
}

impl Plow {
    fn loadout(&self) -> Loadout {
        loadout_from(&self.bolts)
    }

    fn toggle_bolt(&mut self, bolt: Bolt) {
        if let Some(pos) = self.bolts.iter().position(|&b| b == bolt) {
            self.bolts.remove(pos);
        } else {
            if self.bolts.len() >= MAX_BOLTS {
                self.bolts.remove(0);
            }
            self.bolts.push(bolt);
        }
        self.reset(false);
    }

    fn wrecked_parts(&self) -> u32 {
        let target_parts: u32 = self.targets.iter().map(|c| c.parts_lost).sum();
        target_parts + self.props_smashed
    }

    fn live_score(&self) -> u32 {
        let target_dmg: f32 = self.targets.iter().map(|c| c.damage).sum();
        let dist_pts = self.max_dist * 32.0;
        let prop_pts = self.props_smashed as f32 * 140.0;
        let blast_pts = self.blasts as f32 * 450.0;
        let flip_pts = self.hero.flips as f32 * 200.0;
        (dist_pts + target_dmg * 0.9 + prop_pts + blast_pts + flip_pts + self.hero.damage * 0.25)
            .round() as u32
    }

    fn score(&self) -> u32 {
        self.final_score.unwrap_or_else(|| self.live_score())
    }

    fn reset(&mut self, launch: bool) {
        self.phase = if launch {
            Phase::Launching
        } else {
            Phase::Setup
        };
        let loadout = self.loadout();
        self.boost_fuel = if loadout.thruster { 2.2 } else { 0.0 };
        self.boosting = false;
        self.max_dist = 0.0;
        self.blasts = 0;
        self.props_smashed = 0;
        self.final_score = None;
        self.elapsed = 0.0;
        self.calm = 0.0;
        self.verdict = None;
        self.fresh = true;
    }

    fn finish(&mut self) {
        self.phase = Phase::Done;
        let score = self.live_score();
        self.final_score = Some(score);
        let stars = if score >= 6_500 {
            3
        } else if score >= 4_200 {
            2
        } else if score >= 2_200 {
            1
        } else {
            0
        };
        let dist = self.max_dist.round() as u32;
        let smashed = self.wrecked_parts();
        self.verdict = Some(Verdict {
            title: match stars {
                3 => "Yard cleared!".to_owned(),
                2 => "Scrap storm!".to_owned(),
                1 => "Banged up".to_owned(),
                _ => "Stalled out".to_owned(),
            },
            text: format!(
                "{score} pts · {dist} m · {smashed} smashed · {} blast{}",
                self.blasts,
                if self.blasts == 1 { "" } else { "s" },
            ),
            stars: Some(stars),
            score: Some(score),
        });
    }
}

impl Game for Plow {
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
                self.phase = Phase::Running;
                return;
            }
            Phase::Running | Phase::Done => {}
        }

        let scoring = self.phase == Phase::Running;
        self.elapsed += dt;

        let pos = self.hero.chassis_pos(field);
        let (_, turn) = field.world.pose(self.hero.chassis);
        let upright = (turn * Vec3::Y).y > 0.25;
        let attached_wheels = self.hero.wheels.iter().filter(|w| !w.detached).count();
        let loadout = self.loadout();

        if scoring {
            // Keep rolling forward with gentle wheel torque + coherent downhill plow push while
            // upright with wheels on, so the plow car smashes through junkers without backflipping.
            let near_ground = pos.y < ground_y(self.level, pos.x) + 2.4;
            if attached_wheels > 0 && upright {
                let target_speed = if loadout.monster { 22.0 } else { 19.0 };
                let wheel_torque = if loadout.monster { 16.0 } else { 12.0 };
                self.hero.drive(field, target_speed, wheel_torque);
                if near_ground && pos.x < self.layout.end_x - 10.0 {
                    let slope_ang = ground_pitch(self.level, pos.x);
                    let fwd = vec3(slope_ang.cos(), slope_ang.sin(), 0.0);
                    let cur_spd = field.world.velocity(self.hero.chassis).dot(fwd);
                    let cap = if loadout.plow { 21.0 } else { 18.0 };
                    if cur_spd < cap {
                        let accel = if loadout.plow { 11.5 } else { 9.5 };
                        let dv = fwd * (accel * dt);
                        let push = |field: &mut Field, body: usize| {
                            let nv = (field.world.velocity(body) + dv).clamp_length_max(28.0);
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
                    }
                }
            }
            // Rocket thrust capped to a punchy scrapyard charge (never orbits off the track).
            if loadout.thruster && self.boosting && self.boost_fuel > 0.0 {
                let spd = field.world.velocity(self.hero.chassis).length();
                if spd < 27.0 {
                    self.hero.thrust(field, 18.0, dt);
                }
                self.boost_fuel = (self.boost_fuel - dt).max(0.0);
                if self.boost_fuel <= 0.0 {
                    self.boosting = false;
                }
            }
            let d = (pos.x - self.layout.start_x).max(0.0);
            if d > self.max_dist {
                self.max_dist = d;
            }
        }

        let hero_step = self.hero.step(field, dt, scoring);
        if scoring && let Some(bomb_at) = hero_step.bomb_at {
            detonate_hood_bomb(
                bomb_at,
                &mut self.hero,
                &mut self.targets,
                &mut self.kegs,
                field,
            );
            self.blasts += 1;
        }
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
            let mut smashed = 0u32;
            for (&id, &home) in self.props.iter().zip(&self.prop_homes) {
                let p = field.at(id);
                if vec2(p.x, p.y).distance(home) > 1.25 {
                    smashed += 1;
                }
            }
            self.props_smashed = self.props_smashed.max(smashed);
        }

        // Camera leads down the track, keeping the truck and scrapyard centered vertically.
        let vel = field.world.velocity(self.hero.chassis);
        let lead = vec2(vel.x * 0.22 + 2.0, vel.y * 0.06).clamp_length_max(6.0);
        let floor_here = ground_y(self.level, pos.x.clamp(-6.0, self.layout.end_x - 5.0));
        let y_target = if self.phase == Phase::Done {
            (pos.y - 1.0).clamp(floor_here - 1.0, floor_here + 2.6)
        } else {
            (pos.y + lead.y + 0.2).clamp(floor_here - 0.8, floor_here + 4.2)
        };
        let target = vec2(
            (pos.x + lead.x).clamp(-6.0, self.layout.end_x - 5.0),
            y_target,
        );
        let dist = (26.5 + vel.length() * 0.16).clamp(26.5, 32.5);
        self.cam.follow(target, dist, dt);

        if self.phase == Phase::Running {
            let speed = self.hero.speed(field);
            let kegs_lit = self.kegs.iter().any(|k| !k.gone && k.lit.is_some());
            if self.elapsed > 2.5 && speed < 0.8 && !kegs_lit {
                self.calm += dt;
            } else {
                self.calm = 0.0;
            }
            if self.calm > 1.2 || self.elapsed > 11.5 || pos.y < self.layout.end_y - 8.0 {
                self.finish();
            }
        }
    }

    fn remake(&mut self) -> Option<Recipe> {
        if !std::mem::take(&mut self.fresh) {
            return None;
        }
        let frozen = self.phase == Phase::Setup;
        let (recipe, hero, targets, kegs, props, layout) =
            build_level(self.level, self.kind, self.loadout(), frozen);
        self.prop_homes = props
            .iter()
            .map(|&id| {
                let p = recipe.bodies[id].at;
                vec2(p.x, p.y)
            })
            .collect();
        self.hero = hero;
        self.targets = targets;
        self.kegs = kegs;
        self.props = props;
        self.layout = layout;
        if frozen {
            self.cam = SideCam::new(self.layout.overview.0, self.layout.overview.1);
        }
        Some(recipe)
    }

    fn keys(&self) -> Vec<Vec<Key>> {
        let loadout = self.loadout();
        if self.phase == Phase::Setup {
            let mut plow = Key::new(PLOW, "Plow");
            plow.on = loadout.plow;
            let mut rocket = Key::new(ROCKET, "Rocket");
            rocket.on = loadout.thruster;
            let mut monster = Key::new(MONSTER, "Monster");
            monster.on = loadout.monster;
            let mut bomb = Key::new(BOMB, "Bomb");
            bomb.on = loadout.bomb;

            let mut go = Key::new(GO, "Full send!");
            go.main = true;
            go.apart = true;
            let main_row = vec![Key::new(VEHICLE, format!("{} ›", self.kind.name())), go];
            vec![vec![plow, rocket, monster, bomb], main_row]
        } else {
            let mut row = Vec::new();
            if loadout.thruster && self.phase == Phase::Running {
                let mut boost = Key::new(BOOST, "Boost!");
                boost.on = self.boosting;
                boost.live = self.boost_fuel > 0.05;
                boost.main = !self.boosting && self.boost_fuel > 0.05;
                row.push(boost);
            }
            if loadout.bomb && self.phase == Phase::Running {
                let mut det = Key::new(DETONATE, "Detonate!");
                det.live = !self.hero.bomb_fired;
                det.main = !loadout.thruster && !self.hero.bomb_fired;
                row.push(det);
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
        if self.phase == Phase::Setup
            && let Some(bolt) = Bolt::from_key(key)
        {
            self.toggle_bolt(bolt);
            return;
        }
        match key {
            VEHICLE if self.phase == Phase::Setup => {
                self.kind = self.kind.next();
                self.reset(false);
            }
            GO if self.phase == Phase::Setup => {
                self.reset(true);
            }
            BOOST if self.phase == Phase::Running && self.boost_fuel > 0.05 => {
                self.boosting = !self.boosting;
            }
            DETONATE
                if self.phase == Phase::Running && self.loadout().bomb && !self.hero.bomb_fired =>
            {
                self.hero.bomb_fired = true;
                let center = self
                    .hero
                    .bomb_body
                    .map(|b| field.at(b))
                    .unwrap_or_else(|| field.at(self.hero.chassis));
                detonate_hood_bomb(
                    center,
                    &mut self.hero,
                    &mut self.targets,
                    &mut self.kegs,
                    field,
                );
                self.blasts += 1;
            }
            SLOW => {
                self.slow = !self.slow;
            }
            RESET => {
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
        let bolt_count = self.bolts.len();
        Hud {
            facts: vec![
                ("Dist", format!("{} m", self.max_dist.round() as u32)),
                ("Score", self.score().to_string()),
            ],
            hint: (self.phase == Phase::Setup).then(|| {
                format!("Pick up to {MAX_BOLTS} bolt-ons ({bolt_count}/{MAX_BOLTS}) and smash through the scrapyard.")
            }),
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}
