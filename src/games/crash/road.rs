//! A street with a crossing, and everything along it that a car knocks over without harm to
//! anybody: signs, mailboxes, bins, barrels, a hydrant, and somebody's bagels.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::math::{Quat, Vec3, vec3};

use super::plan::{Plan, Prop, Thing};
use crate::scene::Shape;

/// How far the road, the sidewalk and the front yards reach from the middle.
pub const ROAD: f32 = 4.2;
pub const WALK: f32 = 6.4;
pub const YARD: f32 = 17.0;
/// Where another street crosses, and half its width.
pub const CROSSING: f32 = 62.0;
pub const CROSS: f32 = 4.2;
/// Where houses stand along it.
pub const HOMES: [f32; 6] = [8.0, 26.0, 44.0, 82.0, 100.0, 118.0];

impl Thing {
    /// In kilograms a cubic meter, all of its box taken for solid.
    pub fn density(self) -> f32 {
        match self {
            Self::Post => 700.0,
            Self::Stop | Self::Limit | Self::Plate => 550.0,
            Self::MailPost => 600.0,
            Self::Mailbox => 110.0,
            Self::Bin => 26.0,
            Self::Drum => 42.0,
            Self::Cone => 45.0,
            Self::Barricade => 60.0,
            Self::Hydrant => 1_300.0,
            Self::LampPost => 480.0,
            Self::Lamp => 160.0,
            Self::Fence => 180.0,
            Self::Cart => 65.0,
            Self::Bagel => 300.0,
            Self::News => 90.0,
            Self::Bench => 110.0,
            Self::Sapling => 500.0,
            Self::Gnome => 400.0,
            Self::Pumpkin => 330.0,
            Self::House => 1_000.0,
        }
    }

    /// Whether it scatters as splinters of wood when it breaks off.
    pub fn wooden(self) -> bool {
        matches!(
            self,
            Self::Fence | Self::MailPost | Self::Sapling | Self::Barricade
        )
    }
}

fn upright() -> Quat {
    Quat::from_rotation_z(FRAC_PI_2)
}

impl Plan {
    /// A sign on a post, which faces `yaw`.
    fn sign(&mut self, thing: Thing, x: f32, z: f32, yaw: f32) {
        let turn = Quat::from_rotation_y(yaw);
        let post = Shape::Cuboid(vec3(0.045, 1.25, 0.045));
        let post = self.plant(Thing::Post, post, vec3(x, 1.25, z), turn, 9_000.0);
        let (half, high) = match thing {
            Thing::Stop => (vec3(0.38, 0.38, 0.012), 2.1),
            _ => (vec3(0.3, 0.38, 0.012), 2.1),
        };
        let at = vec3(x, high, z) + turn * Vec3::Z * 0.065;
        self.mount(thing, Shape::Cuboid(half), at, turn, post);
    }

    fn mailbox(&mut self, x: f32, z: f32, yaw: f32) {
        let turn = Quat::from_rotation_y(yaw);
        let post = Shape::Cuboid(vec3(0.05, 0.5, 0.05));
        let post = self.plant(Thing::MailPost, post, vec3(x, 0.5, z), turn, 5_000.0);
        let shape = Shape::Cuboid(vec3(0.1, 0.13, 0.25));
        self.mount(Thing::Mailbox, shape, vec3(x, 1.14, z), turn, post);
    }

    fn lamp(&mut self, x: f32, z: f32) {
        let side = -x.signum();
        let post = Shape::Cuboid(vec3(0.07, 3.0, 0.07));
        let still = Quat::IDENTITY;
        let post = self.plant(Thing::LampPost, post, vec3(x, 3.0, z), still, 26_000.0);
        let shape = Shape::Cuboid(vec3(0.62, 0.06, 0.13));
        let at = vec3(x + side * 0.5, 6.08, z);
        self.mount(Thing::Lamp, shape, at, still, post);
    }

    fn stand(&mut self, thing: Thing, shape: Shape, x: f32, z: f32, yaw: f32) -> usize {
        let high = shape.half_extents().y;
        let turn = Quat::from_rotation_y(yaw);
        self.add(Prop::Street(thing), shape, vec3(x, high, z), turn)
    }

    fn round(&mut self, thing: Thing, half: f32, r: f32, at: Vec3) {
        let shape = Shape::Wheel(half, r);
        self.add(Prop::Street(thing), shape, at + Vec3::Y * half, upright());
    }

    fn bin(&mut self, x: f32, z: f32, yaw: f32) {
        self.stand(Thing::Bin, Shape::Cuboid(vec3(0.27, 0.53, 0.34)), x, z, yaw);
    }
}

pub fn lay(plan: &mut Plan) {
    // Houses, a yard away from the road, and a fence along some of the yards.
    for (k, z) in HOMES.into_iter().enumerate() {
        for side in [-1.0, 1.0] {
            let half = vec3(4.4, 1.55, 5.4 + (k % 3) as f32 * 0.4);
            let yaw = 0.0;
            plan.block(
                Prop::Street(Thing::House),
                side * (YARD + half.x),
                z,
                half,
                yaw,
            );
            plan.mailbox(side * (ROAD + 0.55), z + 5.2, -side * FRAC_PI_2);
            if (k + usize::from(side > 0.0)).is_multiple_of(2) {
                for j in 0..7 {
                    let z = z - 7.4 + j as f32 * 1.62;
                    let shape = Shape::Cuboid(vec3(0.79, 0.45, 0.035));
                    let turn = Quat::from_rotation_y(FRAC_PI_2);
                    let at = vec3(side * (WALK + 0.35), 0.47, z);
                    plan.plant(Thing::Fence, shape, at, turn, 2_200.0);
                }
            }
        }
    }
    // Bins out for the morning.
    for (x, z) in [
        (4.9, 15.0),
        (4.95, 15.8),
        (-4.9, 33.5),
        (4.9, 90.6),
        (-4.9, 107.2),
    ] {
        plan.bin(x, z, if x > 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 });
    }
    // The crossing, with a stop sign on each corner that has to wait.
    plan.sign(Thing::Stop, -ROAD - 0.6, CROSSING - CROSS - 1.0, PI);
    plan.sign(Thing::Stop, ROAD + 0.6, CROSSING + CROSS + 1.0, 0.0);
    plan.sign(
        Thing::Stop,
        ROAD + 1.4,
        CROSSING - CROSS - 0.6,
        -FRAC_PI_2 + PI,
    );
    plan.sign(Thing::Stop, -ROAD - 1.4, CROSSING + CROSS + 0.6, -FRAC_PI_2);
    plan.sign(Thing::Limit, -ROAD - 0.6, 17.0, PI);
    plan.sign(Thing::Limit, ROAD + 0.6, 112.0, 0.0);
    for (x, z) in [
        (-5.0, 6.0),
        (5.0, 36.0),
        (-5.0, 54.0),
        (5.0, 71.0),
        (-5.0, 94.0),
        (5.0, 124.0),
    ] {
        plan.lamp(x, z);
    }
    // A hydrant for each side.
    for (x, z) in [(-4.85, 24.0), (4.85, 77.5)] {
        let shape = Shape::Wheel(0.36, 0.13);
        plan.plant(Thing::Hydrant, shape, vec3(x, 0.36, z), upright(), 22_000.0);
    }
    // The bagel stand, on its corner.
    let (x, z) = (-5.5, 47.6);
    plan.stand(Thing::Cart, Shape::Cuboid(vec3(0.42, 0.5, 0.8)), x, z, 0.0);
    for k in 0..30 {
        let at = vec3(
            x - 0.26 + (k % 3) as f32 * 0.26,
            1.0 + (k / 15) as f32 * 0.052,
            z - 0.5 + (k / 3 % 5) as f32 * 0.25,
        );
        plan.round(Thing::Bagel, 0.024, 0.085, at);
    }
    plan.stand(
        Thing::News,
        Shape::Cuboid(vec3(0.24, 0.55, 0.22)),
        -5.6,
        50.4,
        FRAC_PI_2,
    );
    for (x, z) in [(5.7, 50.0), (-5.7, 73.0)] {
        plan.stand(
            Thing::Bench,
            Shape::Cuboid(vec3(0.8, 0.4, 0.26)),
            x,
            z,
            if x > 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 },
        );
    }
    // Somebody digs up the right lane: cones, barrels and boards.
    for k in 0..6 {
        let t = k as f32;
        let at = vec3(-3.6 + t * 0.62, 0.0, 84.0 + t * 1.5);
        plan.round(Thing::Cone, 0.35, 0.14, at);
    }
    for k in 0..6 {
        let at = vec3(-0.35, 0.0, 94.0 + k as f32 * 2.1);
        plan.round(Thing::Drum, 0.5, 0.27, at);
    }
    for x in [-3.2, -1.5] {
        plan.stand(
            Thing::Barricade,
            Shape::Cuboid(vec3(0.75, 0.5, 0.16)),
            x,
            92.6,
            0.0,
        );
    }
    // What people put in their front yards.
    for (k, (x, z)) in [
        (9.0, 24.6),
        (9.8, 25.4),
        (-9.4, 46.2),
        (8.6, 83.0),
        (-8.8, 101.0),
    ]
    .into_iter()
    .enumerate()
    {
        plan.round(Thing::Gnome, 0.27, 0.13, vec3(x, 0.0, z + k as f32 * 0.01));
    }
    for (x, z) in [
        (-8.0, 9.0),
        (-8.5, 9.5),
        (-7.9, 9.9),
        (10.0, 44.6),
        (9.4, 45.2),
        (-9.2, 82.4),
    ] {
        plan.round(Thing::Pumpkin, 0.17, 0.21, vec3(x, 0.0, z));
    }
    for (x, z) in [
        (8.2, 14.0),
        (-8.2, 38.0),
        (8.2, 56.0),
        (-8.2, 70.0),
        (8.4, 92.0),
        (-8.4, 113.0),
    ] {
        let shape = Shape::Wheel(1.3, 0.055);
        plan.plant(Thing::Sapling, shape, vec3(x, 1.3, z), upright(), 7_000.0);
    }
    // Two neighbors park at the curb.
    plan.car(2.95, 0.0, 41.0, PI);
    plan.car(-2.95, 0.0, 76.0, 0.0);
}
