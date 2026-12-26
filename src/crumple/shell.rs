//! What cars look like before anything hits them: their panels, by who holds them up and what
//! they are made of. `examples/bake_car.rs` writes the files this reads.
//!
//! The cars are made from models by savelliy07, under CC BY 4.0. See `assets/car/README.md`.

use std::sync::OnceLock;

use bevy::math::Vec3;

use super::make::Make;

/// What a part of the shell hangs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Owner {
    Frame,
    /// The bumper with the grille and the headlights.
    Front,
    Hood,
    /// Doors by side and row. The rear ones of a van are both at its back.
    FrontLeft,
    FrontRight,
    RearLeft,
    RearRight,
    Hatch,
    /// The rear bumper.
    Back,
    Wheel,
    Caliper,
}

impl Owner {
    pub const ALL: [Self; 11] = [
        Self::Frame,
        Self::Front,
        Self::Hood,
        Self::FrontLeft,
        Self::FrontRight,
        Self::RearLeft,
        Self::RearRight,
        Self::Hatch,
        Self::Back,
        Self::Wheel,
        Self::Caliper,
    ];

    pub fn door(self) -> bool {
        matches!(
            self,
            Self::FrontLeft | Self::FrontRight | Self::RearLeft | Self::RearRight
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Finish {
    Paint,
    Trim,
    Plastic,
    Mechanical,
    Metal,
    Windshield,
    Glass,
    Cabin,
    Leather,
    Headlight,
    /// Clear plastic in front of a lamp.
    Lens,
    Brakelight,
    Signal,
    Rubber,
    Rim,
    Disc,
    Caliper,
    /// Behind the grille. It bends with what is around it and bears nothing.
    Radiator,
}

impl Finish {
    pub const ALL: [Self; 18] = [
        Self::Paint,
        Self::Trim,
        Self::Plastic,
        Self::Mechanical,
        Self::Metal,
        Self::Windshield,
        Self::Glass,
        Self::Cabin,
        Self::Leather,
        Self::Headlight,
        Self::Lens,
        Self::Brakelight,
        Self::Signal,
        Self::Rubber,
        Self::Rim,
        Self::Disc,
        Self::Caliper,
        Self::Radiator,
    ];
}

/// All triangles that share an owner and a finish, or one pane of glass. In meters, facing positive z, with the
/// ground at y = 0. Wheels are around their own middle, with the outside at positive x.
#[derive(Clone, Debug)]
pub struct Piece {
    pub owner: Owner,
    pub finish: Finish,
    pub points: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    /// How much of the sky each corner sees.
    pub shade: Vec<f32>,
    pub indices: Vec<u32>,
}

/// Points are kept in steps of this many meters.
const STEP: f32 = 1.0 / 10_000.0;

pub fn write(pieces: &[Piece]) -> Vec<u8> {
    let mut out = (pieces.len() as u32).to_le_bytes().to_vec();
    for piece in pieces {
        out.extend([piece.owner as u8, piece.finish as u8]);
        out.extend((piece.points.len() as u32).to_le_bytes());
        out.extend((piece.indices.len() as u32).to_le_bytes());
        for at in &piece.points {
            for part in at.to_array() {
                out.extend(((part / STEP).round() as i16).to_le_bytes());
            }
        }
        for normal in &piece.normals {
            out.extend(
                normal
                    .to_array()
                    .map(|part| (part * 127.0).round() as i8 as u8),
            );
        }
        out.extend(piece.shade.iter().map(|shade| (shade * 255.0) as u8));
        for index in &piece.indices {
            out.extend(&index.to_le_bytes()[..3]);
        }
    }
    out
}

fn read(bytes: &[u8]) -> Vec<Piece> {
    let mut rest = bytes;
    let mut take = |count: usize| {
        let (now, later) = rest.split_at(count);
        rest = later;
        now
    };
    let long = |bytes: &[u8]| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let count = long(take(4));
    (0..count)
        .map(|_| {
            let kind = take(2);
            let (owner, finish) = (
                Owner::ALL[usize::from(kind[0])],
                Finish::ALL[usize::from(kind[1])],
            );
            let corners = long(take(4)) as usize;
            let indices = long(take(4)) as usize;
            let points = take(corners * 6).as_chunks::<6>().0.iter().map(|at| {
                let part = |k: usize| f32::from(i16::from_le_bytes([at[k], at[k + 1]])) * STEP;
                Vec3::new(part(0), part(2), part(4))
            });
            let points = points.collect();
            let normals = take(corners * 3).as_chunks::<3>().0.iter().map(|n| {
                let part = |k: usize| f32::from(n[k] as i8);
                Vec3::new(part(0), part(1), part(2)).normalize_or(Vec3::Y)
            });
            let normals = normals.collect();
            let shade = take(corners).iter().map(|&s| f32::from(s) / 255.0);
            let shade = shade.collect();
            let indices = take(indices * 3)
                .as_chunks::<3>()
                .0
                .iter()
                .map(|k| u32::from_le_bytes([k[0], k[1], k[2], 0]))
                .collect();
            Piece {
                owner,
                finish,
                points,
                normals,
                shade,
                indices,
            }
        })
        .collect()
}

/// The car as it left the factory.
pub fn shell(make: Make) -> &'static [Piece] {
    static SHELLS: [OnceLock<Vec<Piece>>; 3] = [const { OnceLock::new() }; 3];
    SHELLS[make as usize].get_or_init(|| {
        let bytes: &[u8] = match make {
            Make::Suv => include_bytes!("../../assets/car/suv.bin"),
            Make::Sedan => include_bytes!("../../assets/car/sedan.bin"),
            Make::Van => include_bytes!("../../assets/car/van.bin"),
        };
        let mut all = read(bytes);
        all.push(radiator(make));
        all
    })
}

/// A thin box of fins between two tanks, fine enough to bend.
fn radiator(make: Make) -> Piece {
    let middle = match make {
        Make::Suv => Vec3::new(0.0, 0.55, 1.83),
        Make::Sedan => Vec3::new(0.0, 0.5, 2.03),
        Make::Van => Vec3::new(0.0, 0.72, 2.55),
    };
    const HALF: Vec3 = Vec3::new(0.35, 0.2, 0.018);
    const ACROSS: usize = 20;
    const UP: usize = 24;
    let mut piece = Piece {
        owner: Owner::Frame,
        finish: Finish::Radiator,
        points: Vec::new(),
        normals: Vec::new(),
        shade: Vec::new(),
        indices: Vec::new(),
    };
    for side in [1.0, -1.0] {
        let first = piece.points.len() as u32;
        for i in 0..=UP {
            for k in 0..=ACROSS {
                let x = k as f32 / ACROSS as f32 * 2.0 - 1.0;
                let y = i as f32 / UP as f32 * 2.0 - 1.0;
                piece.points.push(middle + Vec3::new(x, y, side) * HALF);
                piece.normals.push(Vec3::Z * side);
                let tank = x.abs() > 0.89 || y.abs() > 0.95;
                piece.shade.push(match (tank, i % 2) {
                    (true, _) => 0.12,
                    (_, 0) => 1.0,
                    _ => 0.3,
                });
            }
        }
        let row = ACROSS as u32 + 1;
        for i in 0..UP as u32 {
            for k in 0..ACROSS as u32 {
                let a = first + i * row + k;
                piece
                    .indices
                    .extend([a, a + 1, a + row + 1, a, a + row + 1, a + row]);
            }
        }
    }
    piece
}

impl Piece {
    /// Whether it is on a wheel, and not on the car itself.
    pub fn rolls(&self) -> bool {
        matches!(self.owner, Owner::Wheel | Owner::Caliper)
    }

    pub fn glass(&self) -> bool {
        matches!(self.finish, Finish::Windshield | Finish::Glass)
    }

    /// Whether it is the clear or colored plastic of a lamp.
    pub fn lamp(&self) -> bool {
        matches!(
            self.finish,
            Finish::Lens | Finish::Brakelight | Finish::Signal
        )
    }
}

/// The triangles of each piece that are left for a car far away, by the corners of `shell`.
pub fn write_far(pieces: &[Vec<u32>]) -> Vec<u8> {
    let mut out = Vec::new();
    for indices in pieces {
        out.extend((indices.len() as u32).to_le_bytes());
        for index in indices {
            out.extend(&index.to_le_bytes()[..3]);
        }
    }
    out
}

/// A piece with fewer triangles, and which corner of the whole one each of its corners is.
pub struct Far {
    pub piece: Piece,
    pub corners: Vec<u32>,
}

/// The car as it left the factory, from far away.
pub fn far(make: Make) -> &'static [Far] {
    static FAR: [OnceLock<Vec<Far>>; 3] = [const { OnceLock::new() }; 3];
    FAR[make as usize].get_or_init(|| {
        let mut rest: &[u8] = match make {
            Make::Suv => include_bytes!("../../assets/car/suv-far.bin"),
            Make::Sedan => include_bytes!("../../assets/car/sedan-far.bin"),
            Make::Van => include_bytes!("../../assets/car/van-far.bin"),
        };
        let thin = |whole: &Piece| {
            let (count, later) = rest.split_at(4);
            let count = u32::from_le_bytes([count[0], count[1], count[2], count[3]]) as usize;
            let (indices, later) = later.split_at(count * 3);
            rest = later;
            let mut known = vec![u32::MAX; whole.points.len()];
            let mut corners = Vec::new();
            let indices = indices.as_chunks::<3>().0.iter().map(|k| {
                let k = u32::from_le_bytes([k[0], k[1], k[2], 0]);
                let own = &mut known[k as usize];
                if *own == u32::MAX {
                    *own = corners.len() as u32;
                    corners.push(k);
                }
                *own
            });
            let indices = indices.collect();
            let piece = Piece {
                owner: whole.owner,
                finish: whole.finish,
                points: corners.iter().map(|&k| whole.points[k as usize]).collect(),
                normals: corners.iter().map(|&k| whole.normals[k as usize]).collect(),
                shade: corners.iter().map(|&k| whole.shade[k as usize]).collect(),
                indices,
            };
            Far { piece, corners }
        };
        shell(make).iter().map(thin).collect()
    })
}
