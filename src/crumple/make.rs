//! What tells the cars apart: how large they are, what they weigh, what drives them and where
//! their doors hang. All of them share one structure, which is that of the SUV, stretched.

use std::sync::OnceLock;

use bevy::math::{IVec3, Vec3, vec3};

use super::shell::Owner;

/// Which car it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Make {
    #[default]
    Suv,
    Sedan,
    Van,
}

/// Where the hinges and the latch of a panel are.
pub struct Hang {
    pub owner: Owner,
    pub pins: [Vec3; 2],
    pub latch: Vec3,
    /// Which way it turns about the line from one pin to the other to open, how far at most, in
    /// radians, and how far from that line the strap holds it, in meters.
    pub way: f32,
    pub most: f32,
    pub arm: f32,
}

/// An engine with its gears and brakes.
pub struct Power {
    /// Torque at full throttle, in newton meters, by turns a minute.
    pub torque: &'static [(f32, f32)],
    pub idle: f32,
    pub gears: [f32; 6],
    pub reverse: f32,
    pub last: f32,
    /// When it shifts up and down, in turns a minute: with a light foot and with a heavy one.
    pub up: [f32; 2],
    pub down: [f32; 2],
    /// It does not shift down if that would take the engine past this.
    pub limit: f32,
    /// How fast the engine turns against wheels that stand, in rad/s for the root of its torque.
    pub stall: f32,
    /// How much of the torque goes to the rear: at least, and at most as the front slips.
    pub rear: [f32; 2],
    /// The most that the brakes hold a front and a rear wheel, in newton meters.
    pub brakes: [f32; 2],
}

pub struct Figures {
    /// Where wheels are, front left, front right, rear left and rear right.
    pub hubs: [Vec3; 4],
    pub tire: f32,
    /// Half the width of a tire.
    pub tread: f32,
    /// How large a tire is without air.
    pub flat: f32,
    /// In kilograms: all of it, the motor, and each end of an upright with half of the wheel.
    pub mass: f32,
    pub motor: f32,
    pub upright: f32,
    /// How strong all but the motor is, to fold as far as cars do in crash tests: about 0.5 m at
    /// 56 km/h into a wall, with the cabin whole and 40 g on its seats.
    pub strength: f32,
    /// How much stronger than its nose what folds at its other end is. The hold of the van does
    /// not fold like a trunk.
    pub tail: f32,
    /// How much better than that of the SUV its frame keeps a door from being pushed in. Fewer
    /// nodes of these meet the frame, or stand less far behind it.
    pub frame: f32,
    /// How large its cells are next to those of the SUV.
    pub coarse: f32,
    /// Springs, in newtons a meter, dampers, in newton seconds a meter, and the bars that keep
    /// the car level in turns, front and rear.
    pub spring: [f32; 2],
    pub damper: f32,
    pub level: [f32; 2],
    /// Of a tire on its rim, in newtons a meter, how well it holds, and its usual load.
    pub bouncy: f32,
    pub grip: f32,
    pub usual: f32,
    /// How much the air holds it back, in newtons for each m²/s².
    pub air: f32,
    pub power: Power,
    /// Half its width, its height and half its length.
    pub size: Vec3,
    pub hangs: &'static [Hang],
    /// Where along its sills clamps hold it.
    clamps: [f32; 2],
    /// Where on this car the places of the SUV are, along each axis. Between them it is
    /// stretched evenly.
    stretch: [&'static [(f32, f32)]; 3],
}

impl Figures {
    /// Between the axles, and between the wheels of one, in meters.
    pub fn long(&self) -> f32 {
        self.hubs[0].z - self.hubs[2].z
    }

    pub fn wide(&self) -> f32 {
        self.hubs[0].x - self.hubs[1].x
    }

    /// Where clamps hold it.
    pub fn sills(&self) -> [Vec3; 4] {
        [(1.0, 0), (-1.0, 0), (1.0, 1), (-1.0, 1)].map(|(side, k)| {
            let at = self.grow(vec3(0.78 * side, 0.24, 0.0));
            at.with_z(self.clamps[k])
        })
    }

    /// Where a place of the SUV is on this car.
    pub fn grow(&self, at: Vec3) -> Vec3 {
        let [x, y, z] = self.stretch;
        vec3(
            along(x, at.x.abs(), false).copysign(at.x),
            along(y, at.y, false),
            along(z, at.z, false),
        )
    }

    /// Where on the SUV a place of this car would be.
    pub fn shrink(&self, at: Vec3) -> Vec3 {
        let [x, y, z] = self.stretch;
        vec3(
            along(x, at.x.abs(), true).copysign(at.x),
            along(y, at.y, true),
            along(z, at.z, true),
        )
    }
}

/// Goes from one end of each pair to the other, or back, and on beyond the first and the last.
fn along(pairs: &[(f32, f32)], at: f32, back: bool) -> f32 {
    let turned = |(a, b): (f32, f32)| if back { (b, a) } else { (a, b) };
    let next = pairs.partition_point(|&pair| turned(pair).0 <= at);
    let next = next.clamp(1, pairs.len() - 1);
    let ((a, low), (b, high)) = (turned(pairs[next - 1]), turned(pairs[next]));
    low + (high - low) * (at - a) / (b - a)
}

/// Where the planes of the grid are, along each axis, as places of the SUV.
pub struct Lines([Vec<f32>; 3]);

impl Lines {
    pub fn count(&self) -> IVec3 {
        IVec3::from_array([0, 1, 2].map(|k| self.0[k].len() as i32))
    }

    pub fn at(&self, spot: IVec3) -> Vec3 {
        Vec3::from_array([0, 1, 2].map(|k| self.0[k][spot[k] as usize]))
    }

    /// The last planes before `at`, or the first ones.
    pub fn before(&self, at: Vec3) -> IVec3 {
        let before = |k: usize| self.0[k].partition_point(|&line| line <= at[k]) as i32 - 1;
        IVec3::from_array([0, 1, 2].map(before))
    }

    pub fn nearest(&self, at: Vec3) -> IVec3 {
        let nearest = |k: usize| {
            let far = |i: &usize| (self.0[k][*i] - at[k]).abs();
            let best = (0..self.0[k].len()).min_by(|a, b| far(a).total_cmp(&far(b)));
            best.unwrap_or(0) as i32
        };
        IVec3::from_array([0, 1, 2].map(nearest))
    }
}

const fn door(owner: Owner, side: f32, [x, low, high]: [f32; 3], [front, back]: [f32; 2]) -> Hang {
    Hang {
        owner,
        pins: [vec3(x * side, low, front), vec3(x * side, high, front)],
        latch: vec3((x + 0.02) * side, high - 0.05, back),
        way: -side,
        most: 1.15,
        arm: 0.4,
    }
}

/// One of the two doors at the back of the van.
const fn barn(owner: Owner, side: f32) -> Hang {
    Hang {
        owner,
        pins: [vec3(0.8 * side, 0.75, -2.9), vec3(0.8 * side, 1.9, -2.9)],
        latch: vec3(0.06 * side, 1.15, -3.03),
        way: -side,
        most: 1.7,
        arm: 0.4,
    }
}

const fn hood(x: f32, y: f32, z: f32, latch: Vec3) -> Hang {
    Hang {
        owner: Owner::Hood,
        pins: [vec3(-x, y, z), vec3(x, y, z)],
        latch,
        way: -1.0,
        most: 1.75,
        arm: 0.45,
    }
}

const fn hatch(x: f32, y: f32, z: f32, latch: Vec3) -> Hang {
    Hang {
        owner: Owner::Hatch,
        pins: [vec3(-x, y, z), vec3(x, y, z)],
        latch,
        way: 1.0,
        most: 1.4,
        arm: 0.45,
    }
}

const fn hubs(x: f32, y: f32, z: f32) -> [Vec3; 4] {
    [
        vec3(x, y, z),
        vec3(-x, y, z),
        vec3(x, y, -z),
        vec3(-x, y, -z),
    ]
}

const SUV: Figures = Figures {
    hubs: hubs(0.812, 0.3526, 1.3375),
    tire: 0.349,
    tread: 0.113,
    flat: 0.28,
    mass: 1620.0,
    motor: 240.0,
    upright: 19.0,
    strength: 0.25,
    frame: 1.0,
    tail: 1.0,
    coarse: 1.0,
    spring: [31_000.0, 32_000.0],
    damper: 2_900.0,
    level: [13_000.0, 8_000.0],
    bouncy: 2.4e5,
    grip: 1.02,
    usual: 4_000.0,
    air: 0.52,
    // 2.5 liters, a torque converter, and drive on all four wheels when the front ones slip.
    power: Power {
        torque: &[
            (0.0, 90.0),
            (1_000.0, 160.0),
            (2_000.0, 200.0),
            (3_000.0, 220.0),
            (4_100.0, 233.0),
            (5_000.0, 228.0),
            (6_000.0, 209.0),
            (6_500.0, 180.0),
            (6_900.0, 0.0),
        ],
        idle: 720.0,
        gears: [3.30, 1.90, 1.42, 1.0, 0.713, 0.608],
        reverse: 3.7,
        last: 4.07,
        up: [2_000.0, 6_100.0],
        down: [1_050.0, 3_000.0],
        limit: 5_800.0,
        stall: 17.0,
        rear: [0.0, 0.5],
        brakes: [2_500.0, 1_250.0],
    },
    size: vec3(0.93, 1.7, 2.2),
    hangs: &[
        door(Owner::FrontLeft, 1.0, [0.82, 0.55, 0.97], [0.78, -0.24]),
        door(Owner::FrontRight, -1.0, [0.82, 0.55, 0.97], [0.78, -0.24]),
        door(Owner::RearLeft, 1.0, [0.82, 0.55, 0.97], [-0.28, -1.15]),
        door(Owner::RearRight, -1.0, [0.82, 0.55, 0.97], [-0.28, -1.15]),
        hood(0.62, 1.15, 1.08, vec3(0.0, 0.95, 2.03)),
        hatch(0.5, 1.58, -1.55, vec3(0.0, 0.76, -2.16)),
    ],
    clamps: [0.8, -0.85],
    stretch: [&[(0.0, 0.0), (1.0, 1.0)]; 3],
};

const SEDAN: Figures = Figures {
    hubs: hubs(0.7875, 0.3156, 1.395),
    tire: 0.312,
    tread: 0.107,
    flat: 0.255,
    mass: 1510.0,
    motor: 215.0,
    upright: 17.0,
    strength: 0.24,
    frame: 2.2,
    tail: 1.0,
    coarse: 1.05,
    spring: [27_000.0, 25_000.0],
    damper: 2_600.0,
    level: [15_000.0, 9_000.0],
    bouncy: 2.4e5,
    grip: 1.05,
    usual: 3_700.0,
    air: 0.4,
    // 2.4 liters and drive on the front wheels.
    power: Power {
        torque: &[
            (0.0, 90.0),
            (1_000.0, 170.0),
            (2_000.0, 215.0),
            (3_000.0, 235.0),
            (4_250.0, 250.0),
            (5_000.0, 240.0),
            (6_300.0, 222.0),
            (6_600.0, 180.0),
            (6_900.0, 0.0),
        ],
        idle: 700.0,
        gears: [4.212, 2.637, 1.8, 1.386, 1.0, 0.772],
        reverse: 3.385,
        last: 2.885,
        up: [1_900.0, 6_300.0],
        down: [1_050.0, 3_000.0],
        limit: 6_000.0,
        stall: 17.0,
        rear: [0.0, 0.0],
        brakes: [2_300.0, 1_050.0],
    },
    size: vec3(0.92, 1.43, 2.42),
    hangs: &[
        door(Owner::FrontLeft, 1.0, [0.86, 0.42, 0.85], [0.84, -0.24]),
        door(Owner::FrontRight, -1.0, [0.86, 0.42, 0.85], [0.84, -0.24]),
        door(Owner::RearLeft, 1.0, [0.86, 0.42, 0.85], [-0.27, -1.12]),
        door(Owner::RearRight, -1.0, [0.86, 0.42, 0.85], [-0.27, -1.12]),
        hood(0.6, 0.97, 1.03, vec3(0.0, 0.75, 2.2)),
        hatch(0.5, 1.07, -1.85, vec3(0.0, 0.62, -2.36)),
    ],
    clamps: [0.8, -0.85],
    stretch: [
        &[(0.0, 0.0), (0.93, 0.915)],
        &[(0.24, 0.17), (0.3526, 0.3156), (1.05, 0.92), (1.67, 1.4)],
        &[
            (-2.2, -2.47),
            (-1.3375, -1.395),
            (-1.0, -1.0),
            (0.95, 0.95),
            (1.3375, 1.395),
            (2.2, 2.35),
        ],
    ],
};

const VAN: Figures = Figures {
    hubs: hubs(0.832, 0.3643, 1.834),
    tire: 0.36,
    tread: 0.12,
    flat: 0.28,
    mass: 2450.0,
    motor: 300.0,
    upright: 26.0,
    strength: 0.34,
    frame: 2.2,
    tail: 5.0,
    coarse: 1.3,
    spring: [46_000.0, 52_000.0],
    damper: 4_300.0,
    level: [24_000.0, 14_000.0],
    bouncy: 3.4e5,
    grip: 0.92,
    usual: 6_000.0,
    air: 0.95,
    // A diesel of 2.1 liters and drive on the rear wheels.
    power: Power {
        torque: &[
            (0.0, 110.0),
            (1_000.0, 210.0),
            (1_800.0, 330.0),
            (2_400.0, 330.0),
            (3_000.0, 312.0),
            (3_800.0, 277.0),
            (4_300.0, 200.0),
            (4_700.0, 0.0),
        ],
        idle: 760.0,
        gears: [5.014, 2.831, 1.789, 1.256, 1.0, 0.828],
        reverse: 4.569,
        last: 3.92,
        up: [1_600.0, 4_000.0],
        down: [1_000.0, 2_100.0],
        limit: 3_900.0,
        stall: 12.0,
        rear: [1.0, 1.0],
        brakes: [3_300.0, 2_100.0],
    },
    size: vec3(1.0, 2.57, 2.95),
    hangs: &[
        door(Owner::FrontLeft, 1.0, [0.95, 0.55, 1.2], [1.53, 0.55]),
        door(Owner::FrontRight, -1.0, [0.95, 0.55, 1.2], [1.53, 0.55]),
        barn(Owner::RearLeft, 1.0),
        barn(Owner::RearRight, -1.0),
        hood(0.6, 1.37, 1.9, vec3(0.0, 0.98, 2.72)),
    ],
    clamps: [1.2, -1.2],
    stretch: [
        &[(0.0, 0.0), (0.93, 0.985)],
        &[(0.24, 0.3), (0.3526, 0.3643), (1.05, 1.3), (1.67, 2.52)],
        &[
            (-2.21, -3.05),
            (-1.3375, -1.834),
            (-1.069, -1.45),
            (-0.254, 0.47),
            (0.78, 1.55),
            (0.95, 1.66),
            (1.3375, 1.834),
            (2.2, 2.83),
        ],
    ],
};

impl Make {
    pub const ALL: [Self; 3] = [Self::Suv, Self::Sedan, Self::Van];

    pub fn name(self) -> &'static str {
        match self {
            Self::Suv => "SUV",
            Self::Sedan => "Sedan",
            Self::Van => "Van",
        }
    }

    pub fn figures(self) -> &'static Figures {
        static ALL: [Figures; 3] = [SUV, SEDAN, VAN];
        &ALL[self as usize]
    }

    /// The grid that nodes stand on. That of the van has more planes along its hold and up its
    /// walls, and fewer where its nose is shorter.
    pub fn lines(self) -> &'static Lines {
        static ALL: [OnceLock<Lines>; 3] = [const { OnceLock::new() }; 3];
        ALL[self as usize].get_or_init(|| {
            let even = |from: f32, step: f32, count: usize| {
                let all = (0..count).map(|k| from + k as f32 * step);
                all.collect::<Vec<f32>>()
            };
            let mut all = [
                even(-0.93, 0.155, 13),
                even(0.24, 0.143, 11),
                even(-2.21, 0.163, 28),
            ];
            if self == Self::Van {
                let [_, up, long] = &mut all;
                up.truncate(6);
                up.extend(even(1.05, 0.62 / 6.0, 7));
                long.remove(21);
                let halves: Vec<f32> = (7..12).map(|k| (long[k] + long[k + 1]) / 2.0).collect();
                long.extend(halves);
                long.sort_by(f32::total_cmp);
            }
            Lines(all)
        })
    }
}
