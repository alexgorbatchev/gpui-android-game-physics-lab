//! What a car looks like before anything hits it: its panels, by who holds them up and what
//! they are made of. `examples/bake_car.rs` writes the file this reads.
//!
//! The car is "Car Concept" by Eric Chadwick of Darmstadt Graphics Group GmbH, after a model by
//! Unity Fan, under CC BY 4.0. See `assets/car/README.md`.

use std::sync::OnceLock;

use bevy::math::Vec3;

/// What a part of the shell hangs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Owner {
    Frame,
    Nose,
    Tail,
    DoorLeft,
    DoorRight,
    Wheel,
    Caliper,
}

impl Owner {
    pub const ALL: [Self; 7] = [
        Self::Frame,
        Self::Nose,
        Self::Tail,
        Self::DoorLeft,
        Self::DoorRight,
        Self::Wheel,
        Self::Caliper,
    ];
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
    Brakelight,
    Signal,
    Rubber,
    Rim,
    Disc,
    Caliper,
}

impl Finish {
    pub const ALL: [Self; 16] = [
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
        Self::Brakelight,
        Self::Signal,
        Self::Rubber,
        Self::Rim,
        Self::Disc,
        Self::Caliper,
    ];
}

/// All triangles that share an owner and a finish. In meters, facing positive z, with the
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
pub fn shell() -> &'static [Piece] {
    static SHELL: OnceLock<Vec<Piece>> = OnceLock::new();
    SHELL.get_or_init(|| read(include_bytes!("../../assets/car/car.bin")))
}

impl Piece {
    /// Whether it is on a wheel, and not on the car itself.
    pub fn rolls(&self) -> bool {
        matches!(self.owner, Owner::Wheel | Owner::Caliper)
    }
}
