//! Everybody in the building, made afresh as one mesh: joints from how far they walked, clothes
//! from who they are, and fewer corners the farther away they are.

use bevy::math::{Quat, Vec3, vec3};

use super::kit::Skin;
use crate::games::elevators::{Cargo, Doing, Look, Person, Pose, Role};

const SKIN: [u32; 5] = [0xf2c9a8, 0xe0ac82, 0xc68a5e, 0x8d5a3a, 0x5c3a28];
const HAIR: [u32; 6] = [0x2a201c, 0x4a3222, 0x8a5a30, 0xd8b06a, 0x9a9a9a, 0x7a301e];
const TOPS: [u32; 24] = [
    0x2f3a4f, 0xf0f0ee, 0x6a7a8f, 0x3a3f48, 0xc84a3a, 0x3f7fa8, 0xe0a03a, 0x4f8a5a, 0x8a4f7a,
    0xf4d85a, 0xe87a5a, 0x5aa8a0, 0x9ab8d8, 0xd890a8, 0x6a5a9a, 0xf0e4cc, 0xa03a4a, 0x3a5a3f,
    0xe8b890, 0x2a7a7a, 0x3a9ab8, 0x1e2a44, 0xe87a1e, 0x5a2a34,
];
const LEGS: [u32; 7] = [
    0x222630, 0x3a4a6a, 0x5a5e66, 0xb8a482, 0x2a3a5a, 0x6a4a3a, 0xd8d4c8,
];
const SHOES: [u32; 3] = [0x1c1a1a, 0x6a4028, 0xf0f0f0];
const DARK: u32 = 0x2a2d33;

/// How somebody is shown.
pub struct Figure<'a> {
    pub one: &'a Person,
    pub feet: Vec3,
    pub pose: Pose,
    /// How much light of the lamps falls on them.
    pub light: f32,
    /// How round the limbs are: 4 far away, and up to 8 or so.
    pub sides: usize,
    /// Seconds, for those who move on the spot.
    pub time: f32,
    pub who: usize,
    /// Whether the engine moves the suitcase.
    pub empty: bool,
}

/// A limb from joint to joint.
fn limb(skin: &mut Skin, joints: &[(Vec3, f32)], sides: usize, color: u32, light: f32) {
    let rings: Vec<_> = (0..joints.len())
        .map(|k| {
            let a = joints[k.saturating_sub(1)].0;
            let b = joints[(k + 1).min(joints.len() - 1)].0;
            let axis = (b - a).normalize_or(Vec3::Y);
            let (u, v) = axis.any_orthonormal_pair();
            let (at, wide) = joints[k];
            (at, u * wide, v * wide)
        })
        .collect();
    skin.loft(&rings, sides, color, light);
}

impl Figure<'_> {
    pub fn draw(&self, skin: &mut Skin) {
        let one = self.one;
        let Look { height, build, .. } = one.look;
        let light = self.light;
        let turn = Quat::from_rotation_y(one.face);
        let (ahead, right) = (turn * Vec3::Z, turn * Vec3::X);
        let top = TOPS[usize::from(one.look.top) % TOPS.len()];
        let legs = LEGS[usize::from(one.look.legs) % LEGS.len()];
        let shoes = SHOES[usize::from(one.look.shoes) % SHOES.len()];
        let tint = SKIN[usize::from(one.look.skin) % SKIN.len()];
        let h = height;
        let near = self.sides > 5;
        if self.pose == Pose::Lie {
            // Under a cover, with the head on the pillow.
            let head = self.feet + vec3(0.0, 0.6, -0.72);
            skin.blob(head, vec3(0.09, 0.09, 0.12), 4, self.sides, tint, light);
            skin.blob(
                head - Vec3::Z * 0.05,
                vec3(0.1, 0.1, 0.11),
                4,
                self.sides,
                HAIR[usize::from(one.look.hair) % HAIR.len()],
                light,
            );
            skin.blob(
                self.feet + vec3(0.0, 0.5, 0.05),
                vec3(0.24 * build, 0.17, 0.78),
                4,
                self.sides,
                0x5a7f9a,
                light,
            );
            return;
        }
        let run = self.pose == Pose::Run;
        let phase = if run {
            self.time * 8.6 + self.who as f32
        } else {
            one.steps / (0.43 * h) * std::f32::consts::PI
        };
        let swing = if run {
            1.25
        } else {
            (one.going / 1.25).min(1.15)
        };
        let sits = self.pose == Pose::Sit;
        let breath = (self.time * 1.3 + self.who as f32 * 1.7).sin();
        let mut hip = self.feet + Vec3::Y * (h * 0.515 - 0.02 * swing * (phase.sin().abs()));
        if sits {
            hip = self.feet + Vec3::Y * 0.52 - ahead * 0.08;
        } else if swing < 0.1 {
            // Weight goes from one foot to the other now and then.
            hip += right * 0.018 * (self.time * 0.35 + self.who as f32 * 2.3).sin();
        }
        let lean = ahead * (0.05 * swing + if run { 0.1 } else { 0.0 });
        let (thigh, shin) = (h * 0.245, h * 0.25);
        let wide = 0.075 * build * h / 1.7;
        let skirt = one.look.skirt;
        for side in [-1.0_f32, 1.0] {
            let at = hip + right * side * wide * 1.15;
            let step = phase
                + if side > 0.0 {
                    std::f32::consts::PI
                } else {
                    0.0
                };
            let (reach, bend) = if sits {
                (1.45, 1.45)
            } else {
                (
                    step.sin() * 0.46 * swing,
                    (0.08 + 0.95 * (step.cos().max(0.0)).powi(2)) * swing,
                )
            };
            let down = |angle: f32| ahead * angle.sin() - Vec3::Y * angle.cos();
            let knee = at + down(reach) * thigh;
            let ankle = knee + down(reach - bend) * shin;
            let bare = skirt && !sits;
            let color = if bare { tint } else { legs };
            let round = |size: f32| size * build * h / 1.7;
            limb(
                skin,
                &[
                    (at, round(0.085)),
                    (knee, round(0.058)),
                    (ankle, round(0.042)),
                ],
                self.sides,
                color,
                light,
            );
            // Feet tip with the shin.
            let tip = (reach - bend) * 0.6;
            let toe = ahead * tip.cos() + Vec3::Y * tip.sin();
            let foot = ankle + toe * 0.07 - Vec3::Y * 0.035;
            skin.brick(
                foot,
                [
                    right * 0.042,
                    toe.cross(right).normalize_or(Vec3::Y) * 0.035,
                    toe * 0.125,
                ],
                shoes,
                Some(light),
            );
        }
        let long = h * 0.3;
        let neck = hip + Vec3::Y * long + lean * 1.4;
        let deep = 0.115 * build;
        let chest = 0.185 * build * h / 1.7;
        let puff = 1.0 + 0.012 * breath;
        let ring = |share: f32, x: f32, z: f32| {
            (hip.lerp(neck, share), right * x * puff, -ahead * z * puff)
        };
        if skirt && !sits {
            let hem = hip - Vec3::Y * h * 0.2;
            let rings = [
                (hem, right * chest * 1.12, -ahead * deep * 1.55),
                (hip + Vec3::Y * 0.05, right * chest * 0.82, -ahead * deep),
            ];
            skin.loft(&rings, self.sides.max(6), legs, light);
        }
        let torso = [
            ring(-0.08, chest * 0.84, deep * 0.95),
            ring(0.25, chest * 0.8, deep * 0.9),
            ring(0.72, chest * 1.02, deep),
            ring(0.96, chest * 0.8, deep * 0.72),
            ring(1.06, 0.055, 0.055),
        ];
        skin.loft(
            &torso,
            self.sides.max(5) + usize::from(near) * 2,
            top,
            light,
        );
        self.head(skin, neck + lean * 0.4, [ahead, right], tint);
        // Arms swing against the legs. Many look at their phone while they wait.
        let phone = one.doing == Doing::Wait && self.who.is_multiple_of(3)
            || sits && self.who.is_multiple_of(4);
        let desk = sits && !phone;
        for side in [-1.0_f32, 1.0] {
            let shoulder = neck + right * side * (chest * 0.98) - Vec3::Y * 0.045;
            let step = phase
                + if side > 0.0 {
                    0.0
                } else {
                    std::f32::consts::PI
                };
            let holds = self.holds(side);
            let (reach, bend, inward) = match () {
                () if phone && side > 0.0 => (0.45, 1.9, 0.5),
                () if desk => (0.55, 1.05, 0.25),
                () if holds => (0.06, 0.05, 0.0),
                () if matches!(one.cargo, Cargo::Trolley | Cargo::Furniture(_)) => (0.75, 0.5, 0.0),
                () if run => (step.sin() * 0.7, 1.5, 0.1),
                () => (step.sin() * 0.42 * swing, 0.14 + 0.25 * swing, 0.0),
            };
            let down = |angle: f32| ahead * angle.sin() - Vec3::Y * angle.cos();
            let elbow = shoulder + down(reach) * h * 0.17 + right * side * 0.025;
            let hand = elbow + down(reach + bend) * h * 0.155 - right * side * inward * 0.14;
            let round = |size: f32| size * build * h / 1.7;
            limb(
                skin,
                &[
                    (shoulder, round(0.056)),
                    (elbow, round(0.043)),
                    (hand, round(0.033)),
                ],
                self.sides.min(6),
                top,
                light,
            );
            if near {
                skin.blob(hand, Vec3::splat(0.043), 3, 5, tint, light);
                if phone && side > 0.0 {
                    skin.brick(
                        hand + Vec3::Y * 0.04 + ahead * 0.02,
                        [right * 0.03, Vec3::Y * 0.06, ahead * 0.006],
                        0x9cd4ff,
                        Some(0.9),
                    );
                }
            }
            if holds {
                skin.brick(
                    hand - Vec3::Y * 0.2,
                    [right * 0.045, Vec3::Y * 0.14, ahead * 0.19],
                    [0x6a4028, 0x2a2d33, 0x8a3f3a][self.who % 3],
                    Some(light),
                );
            }
        }
        self.cargo(skin, [ahead, right]);
    }

    fn holds(&self, side: f32) -> bool {
        self.one.cargo == Cargo::Bag && side < 0.0 && self.pose == Pose::Stand
    }

    fn head(&self, skin: &mut Skin, neck: Vec3, [ahead, right]: [Vec3; 2], tint: u32) {
        let one = self.one;
        let h = one.look.height;
        let at = neck + Vec3::Y * h * 0.095 + ahead * 0.012;
        let size = vec3(0.078, 0.112, 0.092) * (0.7 + 0.3 * h / 1.7);
        let hair = HAIR[usize::from(one.look.hair) % HAIR.len()];
        let rows = if self.sides > 5 { 6 } else { 3 };
        let ball = |skin: &mut Skin, at: Vec3, size: Vec3, color: u32| {
            let rings: Vec<_> = (0..=rows)
                .map(|k| {
                    let up = k as f32 / rows as f32 * std::f32::consts::PI;
                    let wide = up.sin().max(0.15);
                    let middle = at - Vec3::Y * up.cos() * size.y;
                    (middle, right * size.x * wide, -ahead * size.z * wide)
                })
                .collect();
            skin.loft(&rings, self.sides.max(5), color, self.light);
        };
        ball(skin, at, size, tint);
        // Hair covers the top and the back.
        let up = at + Vec3::Y * 0.028 - ahead * 0.018;
        ball(skin, up, size * vec3(1.1, 0.96, 1.02), hair);
        if one.look.long_hair {
            ball(
                skin,
                at - ahead * 0.055 - Vec3::Y * 0.07,
                size * vec3(1.02, 1.1, 0.6),
                hair,
            );
        }
        if one.look.hat {
            let color = match one.role {
                Role::Mover => 0xe87a1e,
                Role::Guard => 0x1e2a44,
                _ => TOPS[(usize::from(one.look.top) + 5) % TOPS.len()],
            };
            let brim = at + Vec3::Y * size.y * 0.5;
            let rings = [
                (brim, right * 0.092, -ahead * 0.105),
                (brim + Vec3::Y * 0.075, right * 0.078, -ahead * 0.088),
            ];
            skin.loft(&rings, self.sides.max(6), color, self.light);
            skin.brick(
                brim + ahead * 0.13 + Vec3::Y * 0.008,
                [right * 0.065, Vec3::Y * 0.007, ahead * 0.055],
                color,
                Some(self.light),
            );
        }
        if self.sides > 5 {
            // Eyes, which tell from nearby which way somebody looks.
            for side in [-1.0, 1.0] {
                let eye = at + ahead * size.z * 0.93 + right * side * 0.03 + Vec3::Y * 0.012;
                skin.brick(
                    eye,
                    [right * 0.009, Vec3::Y * 0.011, ahead * 0.006],
                    0x201c1c,
                    Some(self.light),
                );
            }
        }
    }

    fn cargo(&self, skin: &mut Skin, [ahead, right]: [Vec3; 2]) {
        let light = Some(self.light);
        let up = Vec3::Y;
        let at = self.feet;
        match self.one.cargo {
            Cargo::Nothing | Cargo::Bag => {}
            Cargo::Suitcase if self.empty => {}
            Cargo::Suitcase => {
                // Pulled along behind.
                let place = at - ahead * 0.36 + right * 0.24;
                let tilt = Quat::from_axis_angle(right, -0.32 * self.one.going.min(1.0));
                suitcase(
                    skin,
                    place + up * 0.36,
                    [tilt * right, tilt * up, tilt * ahead],
                    self.who,
                    light,
                );
            }
            Cargo::Trolley => {
                let place = at + ahead * 0.62;
                skin.brick(
                    place + up * 0.55,
                    [right * 0.24, up * 0.35, ahead * 0.36],
                    0xf0f0ee,
                    light,
                );
                skin.brick(
                    place + up * 0.14,
                    [right * 0.26, up * 0.03, ahead * 0.4],
                    DARK,
                    light,
                );
                skin.brick(
                    place + up * 1.0 + ahead * 0.2,
                    [right * 0.18, up * 0.13, ahead * 0.13],
                    0xf4d85a,
                    light,
                );
                for k in 0..3 {
                    let foot = place + right * (k as f32 * 0.12 - 0.12) - ahead * 0.2;
                    let color = [0x3a9ab8, 0xe87a5a, 0x4f8a5a][k];
                    skin.brick(
                        foot + up * 1.0,
                        [right * 0.035, up * 0.11, ahead * 0.035],
                        color,
                        light,
                    );
                }
                wheels(skin, place, [ahead, right], light);
            }
            Cargo::Furniture(kind) => {
                let place = at + ahead * 0.8;
                skin.brick(
                    place + up * 0.16,
                    [right * 0.36, up * 0.03, ahead * 0.42],
                    0xb88a5a,
                    light,
                );
                wheels(skin, place, [ahead, right], light);
                let mut piece = |at: Vec3, half: Vec3, color: u32| {
                    skin.brick(
                        place + right * at.x + up * at.y + ahead * at.z,
                        [right * half.x, up * half.y, ahead * half.z],
                        color,
                        light,
                    );
                };
                match kind % 4 {
                    0 => {
                        // An armchair.
                        piece(vec3(0.0, 0.42, 0.0), vec3(0.36, 0.2, 0.36), 0xc86b4a);
                        piece(vec3(0.0, 0.8, 0.28), vec3(0.36, 0.36, 0.1), 0xc86b4a);
                        for side in [-0.34, 0.34] {
                            piece(vec3(side, 0.62, 0.0), vec3(0.07, 0.2, 0.36), 0xa85338);
                        }
                    }
                    1 => {
                        for (k, y) in [0.42, 0.9, 1.3].into_iter().enumerate() {
                            let half = [0.32, 0.27, 0.2][k];
                            let turned = vec3(half, 0.22 - k as f32 * 0.02, half);
                            piece(vec3(0.02 * k as f32, y, 0.0), turned, 0xc89a62);
                            piece(
                                vec3(0.02 * k as f32, y, 0.0),
                                vec3(half * 0.2, turned.y + 0.004, half + 0.004),
                                0xe8d8b0,
                            );
                        }
                    }
                    2 => {
                        // A chest of drawers.
                        piece(vec3(0.0, 0.72, 0.0), vec3(0.4, 0.52, 0.24), 0x6e4a32);
                        for y in [0.42, 0.76, 1.08] {
                            piece(vec3(0.0, y, -0.25), vec3(0.35, 0.14, 0.012), 0x8a5f40);
                            piece(vec3(0.0, y, -0.27), vec3(0.06, 0.012, 0.012), 0xe0c070);
                        }
                    }
                    _ => {
                        piece(vec3(0.0, 0.36, 0.0), vec3(0.18, 0.17, 0.18), 0xc97b4e);
                        skin.blob(
                            place + up * 1.05,
                            vec3(0.36, 0.55, 0.36),
                            6,
                            8,
                            0x4f8a4a,
                            self.light,
                        );
                    }
                }
            }
        }
    }
}

fn wheels(skin: &mut Skin, at: Vec3, [ahead, right]: [Vec3; 2], light: Option<f32>) {
    for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let at = at + right * 0.22 * a + ahead * 0.3 * b + Vec3::Y * 0.06;
        skin.brick(
            at,
            [right * 0.02, Vec3::Y * 0.06, ahead * 0.06],
            DARK,
            light,
        );
    }
}

pub fn suitcase(
    skin: &mut Skin,
    at: Vec3,
    [right, up, ahead]: [Vec3; 3],
    who: usize,
    light: Option<f32>,
) {
    let color = [0xc84a3a, 0x3f7fa8, 0x2a2d33, 0xe0a03a, 0x4f8a5a][who % 5];
    skin.brick(at, [right * 0.2, up * 0.28, ahead * 0.12], color, light);
    for x in [-0.1, 0.0, 0.1] {
        skin.brick(
            at + right * x,
            [right * 0.012, up * 0.285, ahead * 0.126],
            DARK,
            light,
        );
    }
    skin.brick(
        at + up * 0.42,
        [right * 0.1, up * 0.012, ahead * 0.012],
        DARK,
        light,
    );
    for x in [-0.09, 0.09] {
        skin.brick(
            at + right * x + up * 0.35,
            [right * 0.01, up * 0.07, ahead * 0.01],
            DARK,
            light,
        );
    }
}
