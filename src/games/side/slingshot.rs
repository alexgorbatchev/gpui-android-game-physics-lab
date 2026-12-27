//! Car slingshot (a13): giant side-view launcher vs. destructible multi-story towers of
//! girders, containers, fuel kegs, and perched cars, with drag-to-aim trajectory preview
//! and a 3-car salvo (Van, Sedan, Bomb compact).

use bevy::math::{Vec2, Vec3, vec2, vec3};

use super::{
    Keg, SideCam, backdrop,
    car::{Kind, Loadout, SideCar},
    step_kegs,
};
use crate::{
    camera::Orbit,
    games::{Field, Game, Hud, Key, Reach, Sight, Verdict},
    scene::{BRASS, Body, GRASS, PALE, RED, ROCK, RUBBLE, Recipe, STEEL, STONE, Shape, Trim, WOOD},
};

pub const NAMES: [&str; 3] = ["Container stack", "Twin towers", "Scrap fortress"];

const FIRE: usize = 0;
const NEXT_SHOT: usize = 1;
const SLOW: usize = 2;
const RESET: usize = 3;

const SLING: Vec2 = vec2(-9.5, 3.8);
const DEPTH: f32 = 2.3;
const SLACK: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Aiming,
    Flying,
    Done,
}

#[derive(Clone, Copy)]
struct Block {
    body: usize,
    start: Vec2,
    fell: bool,
}

struct Layout {
    blocks: Vec<Block>,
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

fn block(
    recipe: &mut Recipe,
    blocks: &mut Vec<Block>,
    at: Vec2,
    half: Vec2,
    density: f32,
    color: u8,
) {
    let body = recipe.bodies.len();
    recipe.bodies.push(Body {
        color,
        density,
        grip: 0.72,
        drag: 0.22,
        planar: true,
        bounce: Some(0.06),
        ..Body::new(
            Shape::Cuboid(vec3(half.x, half.y, 1.45)),
            vec3(at.x, at.y, 0.0),
        )
    });
    blocks.push(Block {
        body,
        start: at,
        fell: false,
    });
}

/// Adds one destructible bay (two vertical pillars + horizontal girder slab on top) and returns
/// the top y of the girder.
fn bay(
    recipe: &mut Recipe,
    blocks: &mut Vec<Block>,
    cx: f32,
    base_y: f32,
    span: f32,
    height: f32,
    colors: [u8; 2],
) -> f32 {
    let [pillar_col, beam_col] = colors;
    let ph = height * 0.5;
    let pw = 0.28;
    let dx = span * 0.5 - pw - 0.12;
    block(
        recipe,
        blocks,
        vec2(cx - dx, base_y + ph),
        vec2(pw, ph),
        1.4,
        pillar_col,
    );
    block(
        recipe,
        blocks,
        vec2(cx + dx, base_y + ph),
        vec2(pw, ph),
        1.4,
        pillar_col,
    );
    let bh = 0.26;
    let top_y = base_y + height + bh * 2.0;
    block(
        recipe,
        blocks,
        vec2(cx, base_y + height + bh + 0.01),
        vec2(span * 0.52, bh),
        1.2,
        beam_col,
    );
    top_y + 0.02
}

/// Decorative giant wooden & steel slingshot fork behind/beside the cradle.
fn slingshot_rig(recipe: &mut Recipe) {
    // Low narrow wooden cradle pad holding the loaded car at SLING.y - 0.82.
    let cradle = recipe.bodies.len();
    recipe.bodies.push(Body {
        color: WOOD,
        grip: 0.85,
        bounce: Some(0.04),
        ..Body::wall(
            Shape::Cuboid(vec3(2.2, 0.22, 1.8)),
            vec3(SLING.x, SLING.y - 1.12, 0.0),
        )
    });
    // Support post down to ground (starts cleanly at y = 0, ends at cradle bottom).
    recipe.bodies.push(Body {
        color: WOOD,
        grip: 0.7,
        ..Body::wall(
            Shape::Cuboid(vec3(0.45, (SLING.y - 1.34) * 0.5, 1.1)),
            vec3(SLING.x, (SLING.y - 1.34) * 0.5, 0.0),
        )
    });
    // Giant Y-fork posts behind the play plane so the car launches right between them.
    for &z in &[-2.15_f32, -1.75] {
        recipe.trims.push(Trim::new(
            cradle,
            vec3(0.65, 2.2, z),
            vec3(0.24, 2.4, 0.22),
            WOOD,
        ));
    }
    recipe.trims.push(Trim::new(
        cradle,
        vec3(0.65, 4.15, -1.95),
        vec3(0.32, 0.32, 0.45),
        RED,
    ));
}

fn build_level(level: usize) -> (Recipe, Vec<SideCar>, Vec<SideCar>, Vec<Keg>, Layout) {
    let mut recipe = Recipe::default();
    let mut blocks = Vec::new();
    let mut targets = Vec::new();
    let mut kegs = Vec::new();
    let mut salvo = Vec::new();

    backdrop(&mut recipe, -36.0, 48.0, |_| 0.0);
    // Deep ground floor + far right catch wall (starts cleanly at y = 0, zero z-fighting).
    solid(&mut recipe, vec2(6.0, -6.0), vec2(48.0, 6.0), GRASS);
    solid(&mut recipe, vec2(44.0, 14.0), vec2(1.4, 14.0), ROCK);
    slingshot_rig(&mut recipe);

    // 3-car salvo: Shot 0 (Van) loaded in cradle; Shot 1 (Sedan) and Shot 2 (Bomb Compact)
    // staged cleanly on the grass behind the slingshot.
    salvo.push(SideCar::spawn(
        &mut recipe,
        Kind::Van,
        vec2(SLING.x, SLING.y - 0.88),
        0.0,
        Loadout::default(),
        Some(PALE),
        false,
    ));
    salvo.push(SideCar::spawn(
        &mut recipe,
        Kind::Sedan,
        vec2(-17.5, 0.02),
        0.0,
        Loadout::default(),
        Some(1),
        false,
    ));
    salvo.push(SideCar::spawn(
        &mut recipe,
        Kind::Compact,
        vec2(-23.5, 0.02),
        0.0,
        Loadout {
            bomb: true,
            ..Loadout::default()
        },
        Some(2),
        false,
    ));

    let overview = match level % NAMES.len() {
        // Level 0: Container stack (3-story steel tower with parked cars & fuel kegs)
        0 => {
            let y1 = bay(&mut recipe, &mut blocks, 8.5, 0.0, 6.8, 2.9, [STEEL, STONE]);
            let y2 = bay(&mut recipe, &mut blocks, 8.5, y1, 6.2, 2.7, [WOOD, STEEL]);
            let y3 = bay(&mut recipe, &mut blocks, 8.5, y2, 5.2, 2.5, [STEEL, BRASS]);
            // Shipping container blocks alongside the tower
            block(
                &mut recipe,
                &mut blocks,
                vec2(15.2, 1.3),
                vec2(2.0, 1.28),
                1.1,
                RED,
            );
            block(
                &mut recipe,
                &mut blocks,
                vec2(15.2, 3.9),
                vec2(1.8, 1.28),
                1.0,
                0,
            );
            // Perched target cars + fuel kegs
            targets.push(SideCar::spawn(
                &mut recipe,
                Kind::Compact,
                vec2(8.5, 0.02),
                0.0,
                Loadout::default(),
                Some(3),
                false,
            ));
            targets.push(SideCar::spawn(
                &mut recipe,
                Kind::Sedan,
                vec2(8.5, y1 + 0.02),
                0.0,
                Loadout::default(),
                Some(4),
                false,
            ));
            targets.push(SideCar::spawn(
                &mut recipe,
                Kind::Compact,
                vec2(8.5, y3 + 0.02),
                0.0,
                Loadout::default(),
                Some(5),
                false,
            ));
            kegs.push(Keg::spawn(&mut recipe, vec2(7.1, y2 + 0.02)));
            kegs.push(Keg::spawn(&mut recipe, vec2(9.9, y2 + 0.02)));
            kegs.push(Keg::spawn(&mut recipe, vec2(15.2, 5.22)));
            (vec2(-0.2, 5.2), 54.0)
        }
        // Level 1: Twin towers connected by a steel skybridge
        1 => {
            let a1 = bay(&mut recipe, &mut blocks, 6.0, 0.0, 5.4, 2.9, [STONE, STEEL]);
            let a2 = bay(&mut recipe, &mut blocks, 6.0, a1, 4.8, 2.7, [WOOD, STONE]);
            let b1 = bay(
                &mut recipe,
                &mut blocks,
                16.0,
                0.0,
                5.4,
                2.9,
                [STONE, STEEL],
            );
            let b2 = bay(&mut recipe, &mut blocks, 16.0, b1, 4.8, 2.7, [WOOD, STONE]);
            // Connecting bridge girder across the two towers
            block(
                &mut recipe,
                &mut blocks,
                vec2(11.0, a2 + 0.30),
                vec2(4.8, 0.28),
                1.3,
                STEEL,
            );
            targets.push(SideCar::spawn(
                &mut recipe,
                Kind::Compact,
                vec2(6.0, a1 + 0.02),
                0.0,
                Loadout::default(),
                Some(3),
                false,
            ));
            targets.push(SideCar::spawn(
                &mut recipe,
                Kind::Sedan,
                vec2(11.0, a2 + 0.62),
                0.0,
                Loadout::default(),
                Some(4),
                false,
            ));
            targets.push(SideCar::spawn(
                &mut recipe,
                Kind::Compact,
                vec2(16.0, b1 + 0.02),
                0.0,
                Loadout::default(),
                Some(0),
                false,
            ));
            kegs.push(Keg::spawn(&mut recipe, vec2(6.0, 0.02)));
            kegs.push(Keg::spawn(&mut recipe, vec2(11.0, 0.02)));
            kegs.push(Keg::spawn(&mut recipe, vec2(16.0, 0.02)));
            kegs.push(Keg::spawn(&mut recipe, vec2(16.0, b2 + 0.02)));
            (vec2(1.5, 5.4), 56.0)
        }
        // Level 2: Scrap fortress (4-story shipyard citadel)
        _ => {
            let l1 = bay(&mut recipe, &mut blocks, 7.5, 0.0, 5.8, 2.9, [STONE, STEEL]);
            let r1 = bay(
                &mut recipe,
                &mut blocks,
                15.0,
                0.0,
                5.8,
                2.9,
                [STONE, STEEL],
            );
            let m2 = bay(
                &mut recipe,
                &mut blocks,
                11.2,
                l1.max(r1),
                7.2,
                2.9,
                [STEEL, BRASS],
            );
            let m3 = bay(&mut recipe, &mut blocks, 11.2, m2, 5.4, 2.7, [WOOD, RED]);
            // Front barricade wall of containers
            block(
                &mut recipe,
                &mut blocks,
                vec2(2.2, 1.3),
                vec2(1.0, 1.28),
                1.5,
                RUBBLE,
            );
            block(
                &mut recipe,
                &mut blocks,
                vec2(2.2, 3.9),
                vec2(0.9, 1.28),
                1.3,
                STONE,
            );
            targets.push(SideCar::spawn(
                &mut recipe,
                Kind::Compact,
                vec2(7.5, 0.02),
                0.0,
                Loadout::default(),
                Some(3),
                false,
            ));
            targets.push(SideCar::spawn(
                &mut recipe,
                Kind::Van,
                vec2(15.0, 0.02),
                0.0,
                Loadout::default(),
                Some(PALE),
                false,
            ));
            targets.push(SideCar::spawn(
                &mut recipe,
                Kind::Sedan,
                vec2(11.2, l1 + 0.02),
                0.0,
                Loadout::default(),
                Some(4),
                false,
            ));
            targets.push(SideCar::spawn(
                &mut recipe,
                Kind::Compact,
                vec2(11.2, m3 + 0.02),
                0.0,
                Loadout::default(),
                Some(0),
                false,
            ));
            for &(kx, ky) in &[
                (4.6, 0.02),
                (11.2, 0.02),
                (9.2, m2 + 0.02),
                (13.2, m2 + 0.02),
            ] {
                kegs.push(Keg::spawn(&mut recipe, vec2(kx, ky)));
            }
            (vec2(1.0, 5.8), 56.0)
        }
    };

    let joint_count = recipe.joints.len();
    for car in &mut salvo {
        car.bind(joint_count);
    }
    for car in &mut targets {
        car.bind(joint_count);
    }

    let layout = Layout { blocks, overview };
    (recipe, salvo, targets, kegs, layout)
}

pub struct Slingshot {
    level: usize,
    phase: Phase,
    salvo: Vec<SideCar>,
    targets: Vec<SideCar>,
    kegs: Vec<Keg>,
    layout: Layout,
    cam: SideCam,
    shot_idx: usize,
    aim_vel: Vec2,
    from_vel: Vec2,
    pulled: bool,
    slow: bool,
    blasts: u32,
    shot_time: f32,
    calm: f32,
    fresh: bool,
    verdict: Option<Verdict>,
}

pub fn build(level: usize) -> (Recipe, Box<dyn Game>) {
    let level = level % NAMES.len();
    let (recipe, salvo, targets, kegs, layout) = build_level(level);
    let cam = SideCam::new(layout.overview.0, layout.overview.1);
    let game = Slingshot {
        level,
        phase: Phase::Aiming,
        salvo,
        targets,
        kegs,
        layout,
        cam,
        shot_idx: 0,
        aim_vel: vec2(17.2, 10.6),
        from_vel: vec2(17.2, 10.6),
        pulled: false,
        slow: false,
        blasts: 0,
        shot_time: 0.0,
        calm: 0.0,
        fresh: false,
        verdict: None,
    };
    (recipe, Box::new(game))
}

impl Slingshot {
    fn fell_blocks(&self) -> u32 {
        self.layout.blocks.iter().filter(|b| b.fell).count() as u32
    }

    fn wrecked_targets(&self) -> u32 {
        self.targets
            .iter()
            .filter(|c| c.parts_lost >= 2 || c.damage > 300.0)
            .count() as u32
    }

    fn score(&self) -> u32 {
        let tgt_dmg: f32 = self.targets.iter().map(|c| c.damage).sum();
        let salvo_dmg: f32 = self.salvo.iter().map(|c| c.damage).sum();
        let block_pts = self.fell_blocks() as f32 * 240.0;
        let spare = if self.phase == Phase::Done {
            (self.salvo.len().saturating_sub(self.shot_idx + 1)) as f32 * 500.0
        } else {
            0.0
        };
        (tgt_dmg * 0.75 + salvo_dmg * 0.35 + block_pts + self.blasts as f32 * 450.0 + spare).round()
            as u32
    }

    fn fire_active(&mut self, field: &mut Field) {
        if self.phase != Phase::Aiming || self.shot_idx >= self.salvo.len() {
            return;
        }
        let vel = self.aim_vel;
        self.salvo[self.shot_idx].launch(field, vel, -1.6);
        self.phase = Phase::Flying;
        self.shot_time = 0.0;
        self.calm = 0.0;
        field.thump(0.5);
    }

    fn load_next_or_finish(&mut self, field: &mut Field) {
        let all_wrecked = self.wrecked_targets() as usize >= self.targets.len()
            && self.fell_blocks() as usize * 3 >= self.layout.blocks.len() * 2;
        if all_wrecked || self.shot_idx + 1 >= self.salvo.len() {
            self.finish();
            return;
        }
        self.shot_idx += 1;
        let next = &mut self.salvo[self.shot_idx];
        next.relocate(field, vec3(SLING.x, SLING.y - 0.12, 0.0));
        self.phase = Phase::Aiming;
        self.pulled = false;
        self.shot_time = 0.0;
        self.calm = 0.0;
    }

    fn finish(&mut self) {
        self.phase = Phase::Done;
        let score = self.score();
        let wrecked = self.wrecked_targets();
        let total = self.targets.len() as u32;
        let stars = if wrecked >= total && score >= 4_500 {
            3
        } else if wrecked >= total.saturating_sub(1).max(1) && score >= 2_400 {
            2
        } else if score >= 1_200 {
            1
        } else {
            0
        };
        self.verdict = Some(Verdict {
            title: match stars {
                3 => "Tower leveled!".to_owned(),
                2 => "Direct hit!".to_owned(),
                1 => "Partial wreck".to_owned(),
                _ => "Still standing".to_owned(),
            },
            text: format!(
                "{score} pts · {wrecked}/{total} cars wrecked · {}/{} blocks toppled",
                self.fell_blocks(),
                self.layout.blocks.len(),
            ),
            stars: Some(stars),
            score: Some(score),
        });
    }

    fn reset(&mut self) {
        self.phase = Phase::Aiming;
        self.shot_idx = 0;
        self.aim_vel = vec2(17.2, 10.6);
        self.from_vel = self.aim_vel;
        self.pulled = false;
        self.blasts = 0;
        self.shot_time = 0.0;
        self.calm = 0.0;
        self.verdict = None;
        self.fresh = true;
    }
}

impl Game for Slingshot {
    fn step(&mut self, field: &mut Field, dt: f32, _gravity: f32) {
        let scoring = self.phase != Phase::Done;

        // Track block collapse.
        for b in &mut self.layout.blocks {
            if !b.fell {
                let (at, turn) = field.world.pose(b.body);
                let moved = vec2(at.x, at.y).distance(b.start) > 0.85;
                let tilted = (turn * Vec3::Y).y < 0.72;
                if moved || tilted {
                    b.fell = true;
                }
            }
        }

        // Step salvo cars (collect bomb car detonation!).
        let mut bomb_blasts = Vec::new();
        for (idx, car) in self.salvo.iter_mut().enumerate() {
            let active = scoring
                && (idx < self.shot_idx || (idx == self.shot_idx && self.phase == Phase::Flying));
            let res = car.step(field, dt, active);
            if let Some(at) = res.bomb_at {
                bomb_blasts.push(at);
            }
        }
        for car in &mut self.targets {
            car.step(field, dt, scoring && self.phase == Phase::Flying);
        }

        // Handle bomb-car explosion (massive tower-clearing blast!).
        for center in bomb_blasts {
            let reach = 9.0;
            let power = 16.0;
            field.bangs.push((center, reach));
            field.thump(0.95);
            self.blasts += 1;
            for k in 0..field.bodies.len() {
                if field.bodies[k].fixed || field.bodies[k].guided {
                    continue;
                }
                let delta = (field.at(k) - center).with_z(0.0);
                let dist = delta.length();
                if dist < reach {
                    let f = 1.0 - dist / reach;
                    let dir = delta.normalize_or(Vec3::Y);
                    let v =
                        field.world.velocity(k) + (dir + Vec3::Y * 0.5).normalize() * (power * f);
                    field.world.push(k, v.clamp_length_max(28.0));
                }
            }
            for c in &mut self.targets {
                c.blast(field, center, reach, power);
            }
            for k in &mut self.kegs {
                if !k.gone && k.lit.is_none() && field.at(k.body).distance(center) < reach * 0.9 {
                    k.lit = Some(0.08);
                }
            }
        }

        // Step explosive kegs across both salvo & target cars.
        let split = self.salvo.len();
        let mut all_cars = Vec::with_capacity(split + self.targets.len());
        all_cars.extend(self.salvo.iter().cloned());
        all_cars.extend(self.targets.iter().cloned());
        let (blasts, _) = step_kegs(&mut self.kegs, &mut all_cars, field, dt);
        self.targets = all_cars.split_off(split);
        self.salvo = all_cars;
        if scoring {
            self.blasts += blasts;
        }

        // Camera framing: wide shot while aiming, tracks launched car into tower, frames rubble on Done.
        match self.phase {
            Phase::Aiming => {
                self.cam
                    .follow(self.layout.overview.0, self.layout.overview.1, dt);
            }
            Phase::Flying => {
                self.shot_time += dt;
                let car = &self.salvo[self.shot_idx];
                let pos = car.chassis_pos(field);
                let target = vec2(
                    (pos.x + 2.5).clamp(-10.0, 22.0),
                    (pos.y + 0.5).clamp(2.8, 14.0),
                );
                self.cam.follow(target, 32.0, dt);

                let speed = car.speed(field);
                let kegs_lit = self.kegs.iter().any(|k| !k.gone && k.lit.is_some());
                if self.shot_time > 1.8 && speed < 0.7 && !kegs_lit {
                    self.calm += dt;
                } else {
                    self.calm = 0.0;
                }
                if self.calm > 1.3 || self.shot_time > 6.5 {
                    self.load_next_or_finish(field);
                }
            }
            Phase::Done => {
                self.cam.follow(vec2(8.5, 1.2), 34.0, dt);
            }
        }
    }

    fn remake(&mut self) -> Option<Recipe> {
        if !std::mem::take(&mut self.fresh) {
            return None;
        }
        let (recipe, salvo, targets, kegs, layout) = build_level(self.level);
        self.salvo = salvo;
        self.targets = targets;
        self.kegs = kegs;
        self.layout = layout;
        self.cam = SideCam::new(self.layout.overview.0, self.layout.overview.1);
        Some(recipe)
    }

    fn reach(&self) -> Reach {
        if self.phase == Phase::Aiming && self.verdict.is_none() {
            Reach::Anywhere
        } else {
            Reach::Nowhere
        }
    }

    fn press(&mut self) {
        self.from_vel = self.aim_vel;
        self.pulled = false;
    }

    fn aim(&mut self, by: Vec2, _yaw: f32) {
        self.pulled = by.length() > SLACK;
        if self.pulled {
            // Pull back (left/down) to launch up and right, like a slingshot.
            let vx = (self.from_vel.x - by.x * 0.14).clamp(11.0, 34.0);
            let vy = (self.from_vel.y + by.y * 0.14).clamp(3.0, 22.0);
            self.aim_vel = vec2(vx, vy);
        }
    }

    fn release(&mut self, field: &mut Field) {
        if std::mem::take(&mut self.pulled) {
            self.fire_active(field);
        }
    }

    fn cancel(&mut self) {
        self.pulled = false;
        self.aim_vel = self.from_vel;
    }

    fn trace(&self, gravity: f32) -> Vec<Vec3> {
        if self.phase != Phase::Aiming {
            return Vec::new();
        }
        let from = vec3(SLING.x + 1.2, SLING.y, 0.0);
        let vel = vec3(self.aim_vel.x, self.aim_vel.y, 0.0);
        (1..=16)
            .map(|k| k as f32 * 0.095)
            .map(|t| from + vel * t + Vec3::NEG_Y * gravity * t * t * 0.5)
            .take_while(|at| at.y > 0.1 && at.x < 32.0)
            .collect()
    }

    fn keys(&self) -> Vec<Vec<Key>> {
        if self.phase == Phase::Aiming {
            let ammo = match self.shot_idx {
                0 => "Launch Van!",
                1 => "Launch Sedan!",
                _ => "Launch Bomb Car!",
            };
            let mut fire = Key::new(FIRE, ammo);
            fire.main = true;
            let reset = Key::new(RESET, "Reset");
            vec![vec![fire, reset]]
        } else {
            let mut row = Vec::new();
            if self.phase == Phase::Flying && self.shot_idx + 1 < self.salvo.len() {
                row.push(Key::new(NEXT_SHOT, "Next car"));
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
            FIRE if self.phase == Phase::Aiming => self.fire_active(field),
            NEXT_SHOT if self.phase == Phase::Flying => self.load_next_or_finish(field),
            SLOW => self.slow = !self.slow,
            RESET => self.reset(),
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
        let used = self.shot_idx + usize::from(self.phase != Phase::Aiming);
        let left = self.salvo.len().saturating_sub(used);
        Hud {
            facts: vec![
                ("Score", self.score().to_string()),
                ("Shots", format!("{left}/{}", self.salvo.len())),
            ],
            hint: (self.phase == Phase::Aiming && self.shot_idx == 0)
                .then(|| "Pull back anywhere to aim, or tap Launch to fire.".to_owned()),
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}
