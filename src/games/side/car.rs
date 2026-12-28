//! Break-apart 2.5D side-view car built from planar rigid bodies, welded panels, and hinged wheels.

use std::f32::consts::{FRAC_PI_3, TAU};

use bevy::math::{Quat, Vec2, Vec3, vec3};

use super::super::Field;
use crate::scene::{
    BRASS, Body, GLASS, GLOW, Joint, KEG, PALE, RED, RUBBER, Recipe, STEEL, Shape, Trim, UNSEEN,
    Weld,
};

/// Vehicle silhouettes with distinct side profiles, masses, and wheel sizes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    Compact,
    #[default]
    Sedan,
    Van,
    Truck,
}

impl Kind {
    pub const ALL: [Self; 4] = [Self::Compact, Self::Sedan, Self::Van, Self::Truck];

    pub fn name(self) -> &'static str {
        match self {
            Self::Compact => "Compact",
            Self::Sedan => "Sedan",
            Self::Van => "Van",
            Self::Truck => "Truck",
        }
    }

    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }

    fn spec(self) -> Spec {
        match self {
            Self::Compact => Spec {
                chassis_half: vec3(1.42, 0.22, 0.74),
                wheelbase: 0.96,
                wheel_r: 0.34,
                chassis_density: 1.6,
                color: 0, // blue
                hood: (vec3(1.06, 0.36, 0.0), vec3(0.46, 0.14, 0.72)),
                cabin: (vec3(-0.08, 0.64, 0.0), vec3(0.64, 0.34, 0.68)),
                trunk: (vec3(-1.14, 0.38, 0.0), vec3(0.32, 0.18, 0.72)),
            },
            Self::Sedan => Spec {
                chassis_half: vec3(1.86, 0.22, 0.78),
                wheelbase: 1.24,
                wheel_r: 0.36,
                chassis_density: 1.9,
                color: 1, // crimson/orange-red
                hood: (vec3(1.36, 0.36, 0.0), vec3(0.54, 0.14, 0.76)),
                cabin: (vec3(0.05, 0.64, 0.0), vec3(0.70, 0.34, 0.72)),
                trunk: (vec3(-1.32, 0.38, 0.0), vec3(0.54, 0.16, 0.76)),
            },
            Self::Van => Spec {
                chassis_half: vec3(2.05, 0.24, 0.84),
                wheelbase: 1.38,
                wheel_r: 0.40,
                chassis_density: 2.3,
                color: PALE,
                hood: (vec3(1.74, 0.44, 0.0), vec3(0.34, 0.22, 0.82)),
                cabin: (vec3(0.42, 0.80, 0.0), vec3(0.92, 0.50, 0.80)),
                trunk: (vec3(-1.30, 0.76, 0.0), vec3(0.74, 0.46, 0.80)),
            },
            Self::Truck => Spec {
                chassis_half: vec3(2.10, 0.25, 0.86),
                wheelbase: 1.40,
                wheel_r: 0.48,
                chassis_density: 2.5,
                color: 2, // amber/yellow
                hood: (vec3(1.48, 0.44, 0.0), vec3(0.62, 0.20, 0.82)),
                cabin: (vec3(0.24, 0.78, 0.0), vec3(0.58, 0.44, 0.80)),
                trunk: (vec3(-1.26, 0.46, 0.0), vec3(0.84, 0.20, 0.84)),
            },
        }
    }
}

/// Optional pre-run bolt-on gizmos shared across side-scroller games.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Loadout {
    pub plow: bool,
    pub thruster: bool,
    pub monster: bool,
    pub bomb: bool,
}

#[derive(Clone, Copy)]
struct Spec {
    chassis_half: Vec3,
    wheelbase: f32,
    wheel_r: f32,
    chassis_density: f32,
    color: u8,
    hood: (Vec3, Vec3),
    cabin: (Vec3, Vec3),
    trunk: (Vec3, Vec3),
}

#[derive(Clone, Debug)]
pub struct CarPart {
    pub body: usize,
    /// Offset into `recipe.welds` before `bind`, then world joint ID after `bind`.
    pub weld_idx: usize,
    pub world_joint: usize,
    pub force_limit: f32,
    pub dv_limit: f32,
    pub integrity: f32,
    pub load_ema: f32,
    pub prev_vel: Vec3,
    pub detached: bool,
    pub points: u32,
}

#[derive(Clone, Debug)]
pub struct WheelPart {
    pub body: usize,
    pub joint: usize,
    pub side: f32,
    pub radius: f32,
    pub pull_limit: f32,
    pub dv_limit: f32,
    pub integrity: f32,
    pub pull_ema: f32,
    pub prev_vel: Vec3,
    pub detached: bool,
}

/// What happened to a car during one physics step.
#[derive(Clone, Copy, Debug, Default)]
pub struct CarStep {
    pub damage_added: f32,
    pub parts_broken: u32,
    pub flips_added: u32,
    pub bomb_at: Option<Vec3>,
}

/// A 2.5D side-view car whose hood, roof, trunk, and wheels shear off on hard impacts.
#[derive(Clone, Debug)]
pub struct SideCar {
    pub kind: Kind,
    pub loadout: Loadout,
    pub chassis: usize,
    pub parts: Vec<CarPart>,
    pub wheels: Vec<WheelPart>,
    pub prev_vel: Vec3,
    pub prev_angle: f32,
    pub spin_accum: f32,
    pub flips: u32,
    pub damage: f32,
    pub parts_lost: u32,
    pub grace: f32,
    pub break_cooldown: f32,
    pub bomb_body: Option<usize>,
    pub bomb_fired: bool,
}

impl SideCar {
    /// Spawns a side-view car facing +x with its wheel bottoms resting at `ground_at`
    /// (then rotated about z by `pitch`). Call `bind(recipe.joints.len())` once all joints are
    /// added to the recipe so welds resolve to world joint indices.
    pub fn spawn(
        recipe: &mut Recipe,
        kind: Kind,
        ground_at: Vec2,
        pitch: f32,
        loadout: Loadout,
        color_override: Option<u8>,
        frozen: bool,
    ) -> Self {
        let spec = kind.spec();
        let color = color_override.unwrap_or(spec.color);
        let wheel_r = if loadout.monster {
            spec.wheel_r * 1.42
        } else {
            spec.wheel_r
        };
        let wheel_wide = if loadout.monster { 0.18 } else { 0.14 };
        // Keep ALL vehicles on a shared Z lane layout: every body/panel stays inside |z| <= 0.56
        // and every wheel sits outside |z| >= 0.62 (track 0.80). That guarantees a wheel from any
        // car can never overlap another car's chassis/panel in Z, which otherwise creates pure-Z
        // contacts between Z-locked planar bodies and blows up Rapier's solver.
        let wheel_track = 0.80_f32;
        let chassis_half = vec3(
            spec.chassis_half.x,
            spec.chassis_half.y,
            spec.chassis_half.z.min(0.56),
        );
        let lift = if loadout.monster { 0.16 } else { 0.04 };
        let axle_y = -(chassis_half.y + lift);
        let rot = Quat::from_rotation_z(pitch);
        // Compute lowest vertical point of the rotated car so pitched cars rest cleanly above ground.
        let mut lowest = f32::INFINITY;
        let mut track_box = |center: Vec3, half: Vec3| {
            for sx in [-1.0, 1.0] {
                for sy in [-1.0, 1.0] {
                    let p = rot * (center + vec3(sx * half.x, sy * half.y, 0.0));
                    lowest = lowest.min(p.y);
                }
            }
        };
        track_box(Vec3::ZERO, chassis_half);
        track_box(spec.hood.0, spec.hood.1);
        track_box(spec.cabin.0, spec.cabin.1);
        track_box(spec.trunk.0, spec.trunk.1);
        for ax in [spec.wheelbase, -spec.wheelbase] {
            let p = rot * vec3(ax, axle_y, 0.0);
            lowest = lowest.min(p.y - wheel_r);
        }
        let pivot = vec3(ground_at.x, ground_at.y - lowest + 0.03, 0.0);
        let place = |local: Vec3| pivot + rot * local;

        // 1. Core chassis body.
        let chassis = recipe.bodies.len();
        recipe.bodies.push(Body {
            color,
            guided: frozen,
            density: spec.chassis_density,
            grip: 0.7,
            drag: 0.15,
            ballast: if frozen { 0.0 } else { 0.08 },
            planar: true,
            bounce: Some(0.08),
            turn: rot,
            ..Body::new(Shape::Cuboid(chassis_half), pivot)
        });
        // Bumpers & sill trims on the chassis.
        let ch = chassis_half;
        recipe.trims.push(Trim::new(
            chassis,
            vec3(ch.x + 0.05, -0.06, 0.0),
            vec3(0.06, 0.10, ch.z + 0.02),
            STEEL,
        ));
        recipe.trims.push(Trim::new(
            chassis,
            vec3(-ch.x - 0.05, -0.06, 0.0),
            vec3(0.06, 0.10, ch.z + 0.02),
            STEEL,
        ));
        recipe.trims.push(Trim::new(
            chassis,
            vec3(0.0, -ch.y + 0.03, 0.0),
            vec3(ch.x * 0.96, 0.04, ch.z * 0.9),
            RUBBER,
        ));

        let mut parts = Vec::with_capacity(5);
        let add_panel = |recipe: &mut Recipe,
                         parts: &mut Vec<CarPart>,
                         local_at: Vec3,
                         half: Vec3,
                         panel_color: u8,
                         density: f32,
                         force_limit: f32,
                         dv_limit: f32,
                         points: u32|
         -> usize {
            let body = recipe.bodies.len();
            // Slightly inset collider x/y/z so panels never overlap chassis or wheels when welds cut.
            let col_half = vec3(
                (half.x - 0.04).max(0.10),
                (half.y - 0.02).max(0.08),
                half.z.min(ch.z),
            );
            let panel_at = vec3(local_at.x, local_at.y + 0.03, local_at.z);
            recipe.bodies.push(Body {
                color: panel_color,
                guided: frozen,
                density,
                grip: 0.6,
                drag: 0.25,
                planar: true,
                bounce: Some(0.1),
                turn: rot,
                ..Body::new(Shape::Cuboid(col_half), place(panel_at))
            });
            // Visual skirt closes the 3 cm collider gap to the chassis without adding overlap.
            if panel_color != UNSEEN {
                recipe.trims.push(Trim::new(
                    body,
                    vec3(0.0, -col_half.y - 0.015, 0.0),
                    vec3(col_half.x, 0.025, col_half.z),
                    panel_color,
                ));
            }
            let weld_idx = recipe.welds.len();
            if !frozen {
                let seam = place(vec3(local_at.x, ch.y, 0.0));
                recipe.welds.push(Weld {
                    a: chassis,
                    b: body,
                    at: seam,
                });
            }
            parts.push(CarPart {
                body,
                weld_idx,
                world_joint: 0,
                force_limit,
                dv_limit,
                integrity: 1.0,
                load_ema: 0.0,
                prev_vel: Vec3::ZERO,
                detached: frozen,
                points,
            });
            body
        };

        // 2. Front hood / nose (breaks off on hard front hits).
        let (hood_at, hood_half) = spec.hood;
        let hood = add_panel(
            recipe, &mut parts, hood_at, hood_half, color, 1.15, 650.0, 14.0, 250,
        );
        // Headlights + dark grille on the hood.
        for side in [-1.0, 1.0] {
            recipe.trims.push(Trim::new(
                hood,
                vec3(hood_half.x - 0.02, 0.02, side * (hood_half.z - 0.16)),
                vec3(0.04, 0.08, 0.13),
                GLOW,
            ));
        }
        recipe.trims.push(Trim::new(
            hood,
            vec3(hood_half.x - 0.01, -0.02, 0.0),
            vec3(0.03, 0.07, hood_half.z * 0.45),
            RUBBER,
        ));

        // 3. Cabin / roof greenhouse (tears off on hard rollovers/roof slams).
        let (cab_at, cab_half) = spec.cabin;
        let cabin = add_panel(
            recipe, &mut parts, cab_at, cab_half, UNSEEN, 1.05, 950.0, 19.0, 350,
        );
        // Dark glass cabin core + painted roof cap + front/rear pillars.
        recipe.trims.push(Trim::new(
            cabin,
            Vec3::ZERO,
            vec3(cab_half.x * 0.94, cab_half.y * 0.86, cab_half.z * 0.94),
            GLASS,
        ));
        recipe.trims.push(Trim::new(
            cabin,
            vec3(0.0, cab_half.y - 0.05, 0.0),
            vec3(cab_half.x * 0.98, 0.06, cab_half.z),
            color,
        ));
        for px in [-cab_half.x * 0.86, 0.0, cab_half.x * 0.86] {
            for pz in [-cab_half.z * 0.95, cab_half.z * 0.95] {
                recipe.trims.push(Trim::new(
                    cabin,
                    vec3(px, 0.0, pz),
                    vec3(0.06, cab_half.y * 0.92, 0.04),
                    color,
                ));
            }
        }

        // 4. Rear trunk / cargo box (flies off on hard rear impacts).
        let (trunk_at, trunk_half) = spec.trunk;
        let trunk = add_panel(
            recipe, &mut parts, trunk_at, trunk_half, color, 1.15, 700.0, 15.0, 250,
        );
        for side in [-1.0, 1.0] {
            recipe.trims.push(Trim::new(
                trunk,
                vec3(-trunk_half.x + 0.02, 0.04, side * (trunk_half.z - 0.16)),
                vec3(0.04, 0.09, 0.12),
                RED,
            ));
        }

        // 5. Optional bolt-on attachments.
        if loadout.plow {
            // Angled steel bulldozer blade leaning back (+0.52 rad about z) so its lower cutting
            // edge leads forward (+x) to scoop junkers up and over the hood. Pure z-rotation keeps
            // planar constraints identical across Rapier, Box3D, and Avian.
            let plow_half = vec3(0.15, 0.42, ch.z * 0.96);
            let plow_at = vec3(ch.x + 0.56, 0.04, 0.0);
            let blade_turn = rot * Quat::from_rotation_z(0.52);
            let body = recipe.bodies.len();
            recipe.bodies.push(Body {
                color: STEEL,
                guided: frozen,
                density: 3.2,
                grip: 0.30,
                drag: 0.2,
                planar: true,
                bounce: Some(0.05),
                turn: blade_turn,
                ..Body::new(Shape::Cuboid(plow_half), place(plow_at))
            });
            // Hazard cutting-edge trim on the front face + mounting strut back to the bumper.
            recipe.trims.push(Trim::new(
                body,
                vec3(plow_half.x + 0.015, -0.04, 0.0),
                vec3(0.025, plow_half.y * 0.72, plow_half.z * 0.92),
                BRASS,
            ));
            recipe.trims.push(Trim {
                turn: Quat::from_rotation_z(-0.52),
                ..Trim::new(
                    body,
                    vec3(-0.28, -0.06, 0.0),
                    vec3(0.28, 0.11, ch.z * 0.62),
                    RUBBER,
                )
            });
            let weld_idx = recipe.welds.len();
            if !frozen {
                recipe.welds.push(Weld {
                    a: chassis,
                    b: body,
                    at: place(vec3(ch.x, 0.0, 0.0)),
                });
            }
            parts.push(CarPart {
                body,
                weld_idx,
                world_joint: 0,
                force_limit: 2_200.0,
                dv_limit: 28.0,
                integrity: 1.0,
                load_ema: 0.0,
                prev_vel: Vec3::ZERO,
                detached: frozen,
                points: 200,
            });
        }
        if loadout.thruster {
            let pod_half = vec3(0.46, 0.14, 0.24);
            let pod_at = vec3(cab_at.x - 0.1, cab_at.y + cab_half.y + 0.18, 0.0);
            let pod = add_panel(
                recipe, &mut parts, pod_at, pod_half, STEEL, 0.8, 1_200.0, 20.0, 200,
            );
            recipe.trims.push(Trim::new(
                pod,
                vec3(-pod_half.x - 0.06, 0.0, 0.0),
                vec3(0.08, 0.11, 0.18),
                BRASS,
            ));
            recipe.trims.push(Trim::new(
                pod,
                vec3(-pod_half.x - 0.16, 0.0, 0.0),
                vec3(0.10, 0.08, 0.12),
                GLOW,
            ));
        }
        let mut bomb_body = None;
        if loadout.bomb {
            let b_half = vec3(0.24, 0.22, 0.24);
            let b_at = vec3(hood_at.x + 0.12, hood_at.y + hood_half.y + 0.24, 0.0);
            let b = add_panel(recipe, &mut parts, b_at, b_half, KEG, 0.7, 500.0, 12.0, 300);
            recipe.trims.push(Trim::new(
                b,
                vec3(0.0, 0.0, 0.0),
                vec3(0.25, 0.07, 0.25),
                GLOW,
            ));
            bomb_body = Some(b);
        }

        // 6. Four hinged planar wheels (front & rear axles, left & right).
        // Use Shape::Drum (cylinder along Z on Rapier, Box3D, and Avian) so Avian never wraps
        // wheels in spheres that overlap the chassis and explode when a hinge breaks.
        let mut wheels = Vec::with_capacity(4);
        for &(ax, side) in &[
            (spec.wheelbase, 1.0_f32),
            (spec.wheelbase, -1.0_f32),
            (-spec.wheelbase, 1.0_f32),
            (-spec.wheelbase, -1.0_f32),
        ] {
            let at = place(vec3(ax, axle_y, side * wheel_track));
            let body = recipe.bodies.len();
            recipe.bodies.push(Body {
                color: RUBBER,
                guided: frozen,
                density: 1.5,
                grip: 2.2,
                drag: 0.35,
                planar: true,
                bounce: Some(0.12),
                turn: rot,
                ..Body::new(Shape::Drum(wheel_wide, wheel_r), at)
            });
            for spoke in [0.0, 1.0, 2.0] {
                recipe.trims.push(Trim {
                    turn: Quat::from_rotation_z(spoke * FRAC_PI_3),
                    ..Trim::new(
                        body,
                        Vec3::ZERO,
                        vec3(0.055, wheel_r * 0.62, wheel_wide + 0.015),
                        PALE,
                    )
                });
            }
            let joint = recipe.joints.len();
            if !frozen {
                recipe.joints.push(Joint {
                    a: chassis,
                    b: body,
                    anchor: at,
                    limits: None,
                    slide: None,
                    axis: Some(Vec3::Z),
                    hold: 0.5,
                });
            }
            wheels.push(WheelPart {
                body,
                joint,
                side,
                radius: wheel_r,
                pull_limit: if loadout.monster { 850.0 } else { 450.0 },
                dv_limit: if loadout.monster { 26.0 } else { 20.0 },
                integrity: 1.0,
                pull_ema: 0.0,
                prev_vel: Vec3::ZERO,
                detached: frozen,
            });
        }

        Self {
            kind,
            loadout,
            chassis,
            parts,
            wheels,
            prev_vel: Vec3::ZERO,
            prev_angle: pitch,
            spin_accum: 0.0,
            flips: 0,
            damage: 0.0,
            parts_lost: 0,
            grace: 0.25,
            break_cooldown: 0.0,
            bomb_body,
            bomb_fired: false,
        }
    }

    /// Resolves weld indices to world joint IDs after all `recipe.joints` are populated.
    pub fn bind(&mut self, joint_count: usize) {
        for part in &mut self.parts {
            part.world_joint = joint_count + part.weld_idx;
        }
    }

    pub fn total_parts(&self) -> u32 {
        (self.parts.len() + self.wheels.len()) as u32
    }

    /// Shifts the entire intact car coherently to a new chassis position with zero velocity.
    pub fn relocate(&mut self, field: &mut Field, target_chassis: Vec3) {
        let cur = field.at(self.chassis);
        let delta = target_chassis - cur;
        let move_body = |field: &mut Field, body: usize| {
            let (p, r) = field.world.pose(body);
            field.world.place(body, p + delta, r);
        };
        move_body(field, self.chassis);
        self.prev_vel = Vec3::ZERO;
        for part in &mut self.parts {
            if !part.detached {
                move_body(field, part.body);
                part.prev_vel = Vec3::ZERO;
            }
        }
        for wheel in &mut self.wheels {
            if !wheel.detached {
                move_body(field, wheel.body);
                wheel.prev_vel = Vec3::ZERO;
            }
        }
        self.grace = 0.35;
    }

    /// Launches the entire car coherently (linear velocity + angular spin about z).
    pub fn launch(&mut self, field: &mut Field, vel: Vec2, ang_vel: f32) {
        let pivot = field.at(self.chassis);
        let lin = vec3(vel.x, vel.y, 0.0);
        let omega = Vec3::Z * ang_vel;
        let apply = |field: &mut Field, body: usize| {
            let off = (field.at(body) - pivot).with_z(0.0);
            let v = lin + omega.cross(off);
            field.world.push(body, v);
            field.world.spin(body, omega);
        };
        apply(field, self.chassis);
        self.prev_vel = lin;
        for part in &mut self.parts {
            if !part.detached {
                apply(field, part.body);
                part.prev_vel = field.world.velocity(part.body);
            }
        }
        for wheel in &mut self.wheels {
            if !wheel.detached {
                apply(field, wheel.body);
                wheel.prev_vel = field.world.velocity(wheel.body);
            }
        }
        self.grace = 0.12;
    }

    /// Drives all still-attached wheels toward `speed` m/s.
    pub fn drive(&self, field: &mut Field, speed: f32, torque: f32) {
        for wheel in &self.wheels {
            if !wheel.detached {
                // Positive x motion turns a wheel clockwise (negative z rotation).
                let rate = -speed / wheel.radius;
                field.world.crank(wheel.joint, rate, torque);
            }
        }
    }

    /// Applies rocket thrust coherently across the chassis and all still-attached parts/wheels.
    pub fn thrust(&self, field: &mut Field, accel: f32, dt: f32) {
        let (_, turn) = field.world.pose(self.chassis);
        let fwd = (turn * Vec3::X).with_z(0.0).normalize_or(Vec3::X);
        let dv = fwd * (accel * dt);
        let push = |field: &mut Field, body: usize| {
            let vel = field.world.velocity(body) + dv;
            field.world.push(body, vel.clamp_length_max(46.0));
        };
        push(field, self.chassis);
        for part in &self.parts {
            if !part.detached {
                push(field, part.body);
            }
        }
        for wheel in &self.wheels {
            if !wheel.detached {
                push(field, wheel.body);
            }
        }
    }

    /// Tracks impacts, flips, and break-apart parts for one step.
    pub fn step(&mut self, field: &mut Field, dt: f32, active: bool) -> CarStep {
        let mut out = CarStep::default();
        let dt = dt.max(1e-4);
        let (_, turn) = field.world.pose(self.chassis);
        let vel = field.world.velocity(self.chassis);
        let angle = 2.0 * turn.z.atan2(turn.w);

        if !active {
            self.prev_vel = vel;
            self.prev_angle = angle;
            for part in &mut self.parts {
                part.prev_vel = field.world.velocity(part.body);
            }
            for wheel in &mut self.wheels {
                wheel.prev_vel = field.world.velocity(wheel.body);
            }
            return out;
        }

        if self.grace > 0.0 {
            self.grace = (self.grace - dt).max(0.0);
        }
        if self.break_cooldown > 0.0 {
            self.break_cooldown = (self.break_cooldown - dt).max(0.0);
        }

        // Track full flips.
        let mut da = angle - self.prev_angle;
        if da > std::f32::consts::PI {
            da -= TAU;
        } else if da < -std::f32::consts::PI {
            da += TAU;
        }
        self.prev_angle = angle;
        self.spin_accum += da;
        while self.spin_accum.abs() >= TAU {
            self.spin_accum -= TAU.copysign(self.spin_accum);
            self.flips += 1;
            out.flips_added += 1;
            out.damage_added += 150.0;
        }

        // Chassis impact damage (timestep-independent velocity shock in m/s, minus gravity).
        let grav = Vec3::NEG_Y * (9.81 * dt);
        let dv = if vel.is_finite() {
            (vel - self.prev_vel - grav).length().min(45.0)
        } else {
            0.0
        };
        if vel.is_finite() {
            self.prev_vel = vel;
        }
        if self.grace <= 0.0 && dv > 2.4 {
            let hit = (dv - 2.0) * 38.0;
            out.damage_added += hit;
            if dv > 5.5 {
                field.thump(((dv - 4.5) / 14.0).clamp(0.15, 0.85));
            }
        }

        // Progressive break-apart: cap per-hit wear and parts lost per impact so collisions
        // shed 1-2 panels or wheels across successive slams instead of exploding on first contact.
        let max_breaks: u32 = if dv > 22.0 { 2 } else { 1 };
        let mut broken_now: u32 = 0;
        let can_wear = self.grace <= 0.0 && self.break_cooldown <= 0.0;

        // Welded panel break checks (timestep-independent dv shock + capped wear + EMA joint load).
        for part in &mut self.parts {
            let pv = field.world.velocity(part.body);
            let pdv = if pv.is_finite() {
                (pv - part.prev_vel - grav).length().min(45.0)
            } else {
                0.0
            };
            if pv.is_finite() {
                part.prev_vel = pv;
            }
            if part.detached || self.grace > 0.0 {
                continue;
            }
            let (force, torque) = field.world.strain(part.world_joint);
            let load = if force.is_finite() && torque.is_finite() {
                force.length() + torque.length() * 1.4
            } else {
                0.0
            };
            part.load_ema = part.load_ema * 0.65 + load * 0.35;
            let wear_floor = part.dv_limit * 0.58;
            let hit_now = pdv > wear_floor || part.load_ema > part.force_limit;
            if can_wear && pdv > wear_floor {
                let frac = ((pdv - wear_floor) / (part.dv_limit - wear_floor)).clamp(0.0, 2.0);
                // Cap per-hit wear so one bounce never silently zeroes every panel on the car.
                let wear = (frac.powf(1.2) * 0.52).min(0.55);
                part.integrity = (part.integrity - wear).max(0.0);
            }
            let failed = part.integrity <= 0.0
                || pdv > part.dv_limit * 1.65
                || part.load_ema > part.force_limit;
            let can_break =
                (self.break_cooldown <= 0.0 || broken_now > 0) && broken_now < max_breaks;
            if hit_now && failed && can_break {
                part.detached = true;
                field.world.cut(part.world_joint);
                self.parts_lost += 1;
                broken_now += 1;
                out.parts_broken += 1;
                out.damage_added += part.points as f32;
                field.thump(0.35);
                if self.bomb_body == Some(part.body) && !self.bomb_fired {
                    self.bomb_fired = true;
                    out.bomb_at = Some(field.at(part.body));
                }
            } else if self.bomb_body == Some(part.body) && !self.bomb_fired && pdv > 8.5 {
                self.bomb_fired = true;
                out.bomb_at = Some(field.at(part.body));
            }
        }

        // Wheel hinge snap-off checks.
        for wheel in &mut self.wheels {
            let wv = field.world.velocity(wheel.body);
            let wdv = if wv.is_finite() {
                (wv - wheel.prev_vel - grav).length().min(45.0)
            } else {
                0.0
            };
            if wv.is_finite() {
                wheel.prev_vel = wv;
            }
            if wheel.detached || self.grace > 0.0 {
                continue;
            }
            let pull = field.world.pull(wheel.joint);
            let pull = if pull.is_finite() { pull } else { 0.0 };
            wheel.pull_ema = wheel.pull_ema * 0.65 + pull * 0.35;
            let wear_floor = wheel.dv_limit * 0.62;
            let hit_now = wdv > wear_floor || wheel.pull_ema > wheel.pull_limit;
            if can_wear && wdv > wear_floor {
                let frac = ((wdv - wear_floor) / (wheel.dv_limit - wear_floor)).clamp(0.0, 2.0);
                // Wheels stay attached through moderate bumps and shed progressively on heavy slams.
                let wear = (frac.powf(1.2) * 0.42).min(0.42);
                wheel.integrity = (wheel.integrity - wear).max(0.0);
            }
            let failed = wheel.integrity <= 0.0
                || wdv > wheel.dv_limit * 1.75
                || wheel.pull_ema > wheel.pull_limit;
            let can_break =
                (self.break_cooldown <= 0.0 || broken_now > 0) && broken_now < max_breaks;
            if hit_now && failed && can_break {
                wheel.detached = true;
                field.world.cut(wheel.joint);
                self.parts_lost += 1;
                broken_now += 1;
                out.parts_broken += 1;
                out.damage_added += 220.0;
                field.thump(0.3);
            }
        }
        if broken_now > 0 || (can_wear && dv > 9.0) {
            self.break_cooldown = 0.16;
        }

        self.damage += out.damage_added;
        out
    }

    /// Blasts off nearby panels/wheels when caught inside an explosion.
    pub fn blast(&mut self, field: &mut Field, center: Vec3, reach: f32, power: f32) {
        let dist = field.at(self.chassis).distance(center);
        if dist >= reach {
            return;
        }
        let intensity = 1.0 - dist / reach;
        self.damage += 300.0 * intensity;
        for part in &mut self.parts {
            if part.detached {
                continue;
            }
            let pdist = field.at(part.body).distance(center);
            let p_int = (1.0 - pdist / reach).max(0.0);
            if p_int > 0.25 {
                part.integrity = (part.integrity - p_int * 1.15).max(0.0);
            }
            if p_int > 0.45 && part.integrity <= 0.0 {
                part.detached = true;
                field.world.cut(part.world_joint);
                self.parts_lost += 1;
                let off = (field.at(part.body) - center)
                    .with_z(0.0)
                    .normalize_or(Vec3::Y);
                field.world.push(
                    part.body,
                    (off + Vec3::Y * 0.5).normalize() * (power * p_int),
                );
            }
        }
        for wheel in &mut self.wheels {
            if wheel.detached {
                continue;
            }
            let wdist = field.at(wheel.body).distance(center);
            let w_int = (1.0 - wdist / reach).max(0.0);
            if w_int > 0.30 {
                wheel.integrity = (wheel.integrity - w_int * 1.05).max(0.0);
            }
            if w_int > 0.52 && wheel.integrity <= 0.0 {
                wheel.detached = true;
                field.world.cut(wheel.joint);
                self.parts_lost += 1;
            }
        }
    }

    pub fn chassis_pos(&self, field: &Field) -> Vec2 {
        let p = field.at(self.chassis);
        Vec2::new(p.x, p.y)
    }

    /// Max speed of the chassis (used to detect when the wreck has come to rest).
    pub fn speed(&self, field: &Field) -> f32 {
        field.speed(self.chassis)
    }
}
