//! Turns the glTF model of a car into the compact file that the app bends and tears:
//! `cargo run --release --example bake_car -- suv ix35.glb assets/car/suv.bin`.
//!
//! The app has no use for its badges and its parked wheels. Coarse panels are rounded off and
//! get triangles small enough to show a dent, the doors of the SUV get the windows that its model
//! lacks, and what nobody looks at closely loses most of its triangles.

use std::{
    collections::{HashMap, HashSet},
    f32::consts::TAU,
};

use bevy::math::{IVec3, Mat3, Mat4, Vec2, Vec3, vec3};
use gpui_android_game_physics_lab::crumple::{
    make::Make,
    shell::{Finish, Owner, Piece, write},
};
use rapier3d::{
    parry::{
        query::{Ray, RayCast},
        shape::TriMesh,
    },
    prelude::{Pose, Vector},
};

/// No edge of a panel is longer than this, in meters. The van is large.
fn fine(make: Make) -> f32 {
    match make {
        Make::Van => 0.075,
        _ => 0.055,
    }
}
/// Of glass, which breaks into small pieces.
const PANE: f32 = 0.045;
/// Two faces that meet at a sharper angle than this keep their edge: its cosine.
const EDGE: f32 = 0.8;

#[derive(Clone, Default)]
struct Raw {
    points: Vec<Vec3>,
    normals: Vec<Vec3>,
    indices: Vec<u32>,
}

/// The units of a model in meters.
fn scale(make: Make) -> f32 {
    match make {
        Make::Suv => 0.179,
        Make::Sedan => 0.184,
        Make::Van => 0.0239,
    }
}

/// From the units of a model to meters, with the ground at y = 0, the middle between the axles
/// at z = 0, and the front at positive z.
fn turn(make: Make, at: Vec3) -> Vec3 {
    let at = match make {
        Make::Suv => vec3(at.z - 0.08, at.y, 7.478 - at.x),
        Make::Sedan => vec3(at.x - 5.69, at.y - 0.01, at.z - 0.51),
        Make::Van => vec3(at.x, at.y + 0.4, at.z - 7.305),
    };
    at * scale(make)
}

/// A part of the model.
struct Part<'a> {
    name: &'a str,
    material: &'a str,
    low: Vec3,
    high: Vec3,
}

impl Part<'_> {
    fn middle(&self) -> Vec3 {
        (self.low + self.high) / 2.0
    }

    /// Whether it is one of those with these numbers.
    fn any(&self, all: &[u32]) -> bool {
        let number = self.name.strip_prefix("Object_");
        number.is_some_and(|number| all.iter().any(|one| number.parse() == Ok(*one)))
    }

    /// Whether it is on the left or on the right.
    fn side(&self, middle: f32, left: Owner, right: Owner) -> Owner {
        if self.middle().x > middle {
            left
        } else {
            right
        }
    }
}

/// All wheels of a model are alike, so the front left one is drawn four times.
enum Round {
    /// It is not on a wheel.
    No,
    /// It is on another wheel, or a badge on this one.
    Other,
    /// It is on the front left one, whose middle is at `hub`.
    Own(Owner, Finish, Vec3),
}

fn round(make: Make, part: &Part) -> Round {
    let (low, high, middle, material) = (part.low, part.high, part.middle(), part.material);
    match make {
        Make::Suv => {
            // So are the discs and nuts within them, which the model has on the car itself.
            let within = middle.y < 2.6
                && middle.z.abs() > 4.5
                && (middle.x.abs() < 0.7 || (middle.x - 14.75).abs() < 0.9)
                && high.x - low.x < 2.0;
            if !within && !(high.y < 4.0 && low.y < 0.6 && high.x - low.x < 4.0) {
                return Round::No;
            }
            if high.x > 3.0 || low.z < 3.0 || low.z > 5.1 {
                return Round::Other;
            }
            let finish = if material.starts_with("gum") {
                Finish::Rubber
            } else if material.starts_with("M_0131") || material.starts_with("Chrome") {
                Finish::Rim
            } else {
                Finish::Disc
            };
            Round::Own(Owner::Wheel, finish, vec3(0.005, 1.97, 4.61))
        }
        Make::Sedan => {
            let near = |z: f32| low.z > z - 1.8 && high.z < z + 1.8;
            let aside = (middle.x - 5.69).abs() > 3.5;
            if !aside || high.y > 3.5 || !(near(8.1) || near(-7.09)) {
                return Round::No;
            }
            if middle.x < 5.69 || middle.z < 0.0 || material == "FrontColor.002" {
                return Round::Other;
            }
            let hub = vec3(9.97, 1.725, 8.075);
            if part.any(&[74]) {
                return Round::Own(Owner::Caliper, Finish::Caliper, hub);
            }
            let finish = match material {
                "gum.003" => Finish::Rubber,
                "Color_B06_3.002" | "Color_A08_5.002" => Finish::Rim,
                _ => Finish::Disc,
            };
            Round::Own(Owner::Wheel, finish, hub)
        }
        Make::Van => {
            let near = |z: f32| low.z > z - 15.5 && high.z < z + 15.5;
            if middle.x.abs() < 29.0 || high.y > 30.1 || !(near(84.04) || near(-69.43)) {
                return Round::No;
            }
            if low.y > 22.0 || low.y > 12.0 && high.z - low.z < 3.0 {
                // A strip above the wheel, and the star.
                return if low.y > 22.0 {
                    Round::No
                } else {
                    Round::Other
                };
            }
            if high.x - low.x > 11.0 {
                return Round::No;
            }
            if middle.x < 0.0 || middle.z < 0.0 {
                return Round::Other;
            }
            let finish = match material {
                "Color_B02" => Finish::Rubber,
                "FrontColor" => Finish::Disc,
                _ => Finish::Rim,
            };
            Round::Own(Owner::Wheel, finish, vec3(34.8, 14.845, 84.04))
        }
    }
}

/// Who holds a part up, and what it is made of. Nothing if it is left out.
fn sort(make: Make, part: &Part) -> Option<(Owner, Finish)> {
    match make {
        Make::Suv => sort_suv(part.name, part.material, part.low, part.high),
        Make::Sedan => sort_sedan(part),
        Make::Van => sort_van(part),
    }
}

fn sort_sedan(part: &Part) -> Option<(Owner, Finish)> {
    let (low, high, middle) = (part.low, part.high, part.middle());
    // Badges, and dark shells that hide how hollow the model is.
    let name = matches!(part.material, "Color_A08_4") && !part.any(&[106]);
    let letters = matches!(
        part.material,
        "Material" | "Material.001" | "Material.002" | "Material.010" | "Material.011"
    );
    if name || letters || part.any(&[246, 357, 303, 146, 325]) {
        return None;
    }
    let aside = (middle.x - 5.69).abs() > 3.0;
    let front = part.side(5.69, Owner::FrontLeft, Owner::FrontRight);
    let rear = part.side(5.69, Owner::RearLeft, Owner::RearRight);
    let mirror = high.x < 1.8 || low.x > 9.58;
    let owner = if part.any(&[365]) {
        Owner::Hood
    } else if part.any(&[462, 317, 291, 432]) {
        Owner::Hatch
    } else if part.any(&[270, 522, 260, 307, 254, 369, 470, 506, 219, 285]) {
        front
    } else if part.any(&[
        104, 448, 337, 442, 409, 450, 122, 401, 84, 177, 152, 456, 333, 363,
    ]) {
        rear
    } else if aside && mirror && low.y > 4.4 && low.z > -0.6 && high.z < 4.9 {
        // Mirrors and handles.
        front
    } else if aside && mirror && low.y > 4.6 && low.z > -6.2 && high.z < -4.7 {
        rear
    } else if low.z > 8.9 {
        Owner::Front
    } else if high.z < -8.5 && high.y < 5.0 {
        Owner::Back
    } else {
        Owner::Frame
    };
    let seats = [
        436, 217, 108, 186, 361, 112, 315, 299, 335, 289, 262, 500, 520, 389, 430, 224, 248,
    ];
    let finish = match part.material {
        _ if part.any(&seats) => Finish::Cabin,
        _ if part.any(&[526, 385]) => Finish::Mechanical,
        "Color_A08" => Finish::Paint,
        "Color_B06" if part.any(&[287]) => Finish::Windshield,
        "Color_B06" => Finish::Glass,
        "Color_B06_1" => Finish::Lens,
        "Color_C01" => Finish::Brakelight,
        "Color_A03" | "Color_A07" => Finish::Signal,
        "Color_A08_1" | "Color_A08_2" | "Color_A08_3" => Finish::Headlight,
        "Color_A08_4" | "Color_E07" => Finish::Metal,
        "FrontColor" if part.any(&[169, 438]) => Finish::Metal,
        "FrontColor" => Finish::Paint,
        "Material.004" | "Material.006" | "Material.007" | "Material.008" => Finish::Metal,
        _ => Finish::Trim,
    };
    Some((owner, finish))
}

fn sort_van(part: &Part) -> Option<(Owner, Finish)> {
    let (low, high, middle) = (part.low, part.high, part.middle());
    // The badges with what is behind them, and the grille's wires, which are too thin to draw.
    let badge = part.material == "Color_A07" || part.any(&[156, 543, 688]);
    if badge || part.material == "Color_A11" {
        return None;
    }
    let front = part.side(0.0, Owner::FrontLeft, Owner::FrontRight);
    let rear = part.side(0.0, Owner::RearLeft, Owner::RearRight);
    let doors = [
        197, 350, 60, 527, 386, 332, 296, 700, 441, 283, 44, 213, 201, 344, 334, 144, 308, 656,
        420, 636, 646, 678, 722, 549, 591, 279, 112, 174, 406, 599,
    ];
    let owner = if part.any(&[340]) {
        Owner::Hood
    } else if part.any(&doors) {
        front
    } else if part.any(&[642, 267, 469, 247, 183, 158, 694, 605, 535]) {
        rear
    } else if part.any(&[644, 418, 422, 30, 658]) {
        Owner::Back
    } else if low.z > 93.0 && high.y < 46.0 {
        Owner::Front
    } else {
        Owner::Frame
    };
    let aft = middle.z < 0.0;
    let finish = match part.material {
        "Color_A01_1" => Finish::Paint,
        "Material" => Finish::Windshield,
        "Material.001" | "Material.002" | "Material.003" | "Material.004" => Finish::Glass,
        "Translucent_Glass_Gray_1" => Finish::Glass,
        "Translucent_Glass_Gray" | "Translucent_Glass_Gray_2" => Finish::Lens,
        "Color_C12" | "Color_A23" => Finish::Brakelight,
        "Color_004" => Finish::Signal,
        "material" | "Color_007" | "Color_000" | "Color_002" | "Color_F19" | "Color_A01" => {
            Finish::Headlight
        }
        "Color_A13" | "Color_A18" => Finish::Cabin,
        "FrontColor" => Finish::Cabin,
        "Color_B04" => Finish::Metal,
        _ if part.any(&[58]) => Finish::Mechanical,
        _ if !aft && low.y > 40.0 && middle.x.abs() < 33.0 && high.z < 91.0 => Finish::Cabin,
        _ => Finish::Trim,
    };
    Some((owner, finish))
}

fn sort_suv(name: &str, material: &str, low: Vec3, high: Vec3) -> Option<(Owner, Finish)> {
    let middle = (low + high) / 2.0;
    // Stray lines, the badges at both ends, and the plate's lamp.
    let badge = material.starts_with("Chrome") && middle.z.abs() < 0.3 && high.z - low.z < 1.2;
    if badge || high.x - low.x + high.y - low.y + high.z - low.z < 0.25 {
        return None;
    }
    let aside = low.z.abs().min(high.z.abs()) > 3.2 && low.z * high.z > 0.0;
    let left = middle.z > 0.0;
    let owner = if aside && low.x > 2.6 && high.x < 9.3 && middle.x < 8.0 {
        if left {
            Owner::FrontLeft
        } else {
            Owner::FrontRight
        }
    } else if aside && low.x > 8.7 && high.x < 15.0 && middle.x > 9.8 {
        if left {
            Owner::RearLeft
        } else {
            Owner::RearRight
        }
    } else if high.x < -0.6 {
        Owner::Front
    } else if name == "Object_807" {
        Owner::Hood
    } else if low.x > 16.0 && high.y < 5.75 && middle.y < 5.0 {
        Owner::Back
    } else if low.x > 15.6 && middle.y > 5.5 && high.z - low.z > 1.0 || low.x > 18.4 {
        Owner::Hatch
    } else {
        Owner::Frame
    };
    let finish = match material {
        "Body_Color" => Finish::Paint,
        "Material.003" => Finish::Windshield,
        "Translucent_Glass_Gray" if high.x > 0.0 => Finish::Glass,
        "Material.009" | "Material.010" | "Translucent_Glass_Gray" => Finish::Lens,
        "Taillight_Glass" => Finish::Brakelight,
        "Headlights_1" | "Turn_Signals" | "Turn_Signal_Reflector" => Finish::Signal,
        "M_0129_WhiteSmoke" | "M_0130_Gainsboro" => Finish::Headlight,
        "M_0093_AliceBlue" => Finish::Metal,
        _ if material.starts_with("Leather") => Finish::Leather,
        _ if material.starts_with("Interior") || material == "Carpet" => Finish::Cabin,
        _ if material.starts_with("Chrome") || material.starts_with("M_0131") => Finish::Metal,
        _ if material.starts_with("M_0132") => Finish::Headlight,
        _ if name == "Object_761" => Finish::Mechanical,
        _ if middle.y > 3.0 && low.x > 1.5 && middle.x < 6.0 && !aside && high.z - low.z < 8.0 => {
            Finish::Cabin
        }
        _ => Finish::Trim,
    };
    Some((owner, finish))
}

/// Joins corners in one place, and gives faces that meet smoothly a common normal. With `flat`
/// that leans to the larger ones, or the narrow bevels around flat sides would shade
/// all of them.
fn smooth(raw: &mut Raw, flat: bool) {
    let key = |at: Vec3| (at * 2_000.0).round().as_ivec3();
    let mut faces: HashMap<IVec3, Vec<(Vec3, usize)>> = HashMap::new();
    let mut seen = HashSet::new();
    let triangles: Vec<[Vec3; 3]> = raw
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| t.map(|k| raw.points[k as usize]))
        .filter(|&[a, b, c]| {
            // Some faces are there twice, once for each side.
            let mut all = [key(a), key(b), key(c)].map(|at| at.to_array());
            all.sort_unstable();
            all[0] != all[1] && all[1] != all[2] && seen.insert(all)
        })
        .collect();
    let normals: Vec<Vec3> = triangles
        .iter()
        .map(|[a, b, c]| (b - a).cross(c - a))
        .collect();
    for (k, t) in triangles.iter().enumerate() {
        for j in 0..3 {
            let (one, two) = (t[(j + 1) % 3] - t[j], t[(j + 2) % 3] - t[j]);
            let angle = one.angle_between(two);
            let angle = if angle.is_finite() { angle } else { 0.0 };
            let normal = if flat {
                normals[k] * 1.0e4
            } else {
                normals[k].normalize_or_zero()
            };
            let weight = normal * angle;
            faces.entry(key(t[j])).or_default().push((weight, k));
        }
    }
    let mut out = Raw::default();
    let mut index: HashMap<(IVec3, IVec3), u32> = HashMap::new();
    for (k, t) in triangles.iter().enumerate() {
        let own = normals[k].normalize_or(Vec3::Y);
        for &at in t {
            let near = &faces[&key(at)];
            let sum: Vec3 = near
                .iter()
                .filter(|(_, other)| normals[*other].normalize_or(own).dot(own) > EDGE)
                .map(|(weight, _)| weight)
                .sum();
            let normal = sum.normalize_or(own);
            let spot = (key(at), (normal * 24.0).round().as_ivec3());
            let k = *index.entry(spot).or_insert_with(|| {
                out.points.push(at);
                out.normals.push(normal);
                out.points.len() as u32 - 1
            });
            out.indices.push(k);
        }
    }
    *raw = out;
}

/// Turns faces outward that look into the car: `middle` is within it.
fn face(raw: &mut Raw, middle: Vec3) {
    let mut votes = 0.0;
    for t in raw.indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|k| raw.points[k as usize]);
        votes += (b - a).cross(c - a).dot((a + b + c) / 3.0 - middle);
    }
    if votes < 0.0 {
        for t in raw.indices.as_chunks_mut::<3>().0 {
            t.swap(1, 2);
        }
        for normal in &mut raw.normals {
            *normal = -*normal;
        }
    }
}

/// Splits every edge longer than `most`, the same way on both sides of it. Where a panel is
/// smooth, new corners are lifted onto the curve that its normals describe.
fn refine(raw: &mut Raw, most: f32) {
    let key = |at: Vec3| (at * 2_000.0).round().as_ivec3();
    for _ in 0..7 {
        // Corners on an edge or a crease, which stay on their straight line.
        let mut uses: HashMap<(IVec3, IVec3), u32> = HashMap::new();
        let mut same: HashMap<IVec3, HashSet<u32>> = HashMap::new();
        for t in raw.indices.as_chunks::<3>().0 {
            for j in 0..3 {
                let [a, b] = [t[j], t[(j + 1) % 3]].map(|k| key(raw.points[k as usize]));
                let edge = if a.to_array() < b.to_array() {
                    (a, b)
                } else {
                    (b, a)
                };
                *uses.entry(edge).or_default() += 1;
                same.entry(a).or_default().insert(t[j]);
            }
        }
        let mut hard: HashSet<IVec3> = same
            .iter()
            .filter(|(_, all)| all.len() > 1)
            .map(|(&at, _)| at)
            .collect();
        for (&(a, b), &count) in &uses {
            if count != 2 {
                hard.extend([a, b]);
            }
        }
        let mut middles: HashMap<(u32, u32), u32> = HashMap::new();
        let mut out = Vec::with_capacity(raw.indices.len() * 2);
        let mut any = false;
        for k in 0..raw.indices.len() / 3 {
            let t = [0, 1, 2].map(|j| raw.indices[k * 3 + j]);
            let split = [0, 1, 2].map(|j| {
                let (a, b) = (t[j], t[(j + 1) % 3]);
                let far = raw.points[a as usize].distance(raw.points[b as usize]);
                (far > most).then(|| {
                    any = true;
                    *middles.entry((a.min(b), a.max(b))).or_insert_with(|| {
                        let (a, b) = (a.min(b) as usize, a.max(b) as usize);
                        let (p, q) = (raw.points[a], raw.points[b]);
                        let (n, m) = (raw.normals[a], raw.normals[b]);
                        let mut middle = (p + q) / 2.0;
                        if !(hard.contains(&key(p)) && hard.contains(&key(q))) {
                            // As far as the planes through both ends say.
                            let lift = n * (p - middle).dot(n) + m * (q - middle).dot(m);
                            middle += (lift * 0.25).clamp_length_max(far * 0.06);
                        }
                        raw.points.push(middle);
                        raw.normals.push((n + m).normalize_or(n));
                        raw.points.len() as u32 - 1
                    })
                })
            });
            let [a, b, c] = t;
            match split {
                [None, None, None] => out.extend(t),
                [Some(p), Some(q), Some(r)] => {
                    out.extend([a, p, r, p, b, q, r, q, c, p, q, r]);
                }
                _ => {
                    // Turned so that the first edge is split and the last one is not.
                    let turn = (0..3)
                        .find(|&j| split[j].is_some() && split[(j + 2) % 3].is_none())
                        .expect("one edge is split and one is not");
                    let [a, b, c] = [0, 1, 2].map(|j| t[(turn + j) % 3]);
                    let p = split[turn].expect("just found");
                    match split[(turn + 1) % 3] {
                        Some(q) => out.extend([a, p, c, p, b, q, p, q, c]),
                        None => out.extend([a, p, c, p, b, c]),
                    }
                }
            }
        }
        raw.indices = out;
        if !any {
            break;
        }
    }
}

/// A flat part from `at` along two of its edges.
fn plate(at: Vec3, long: Vec3, wide: Vec3) -> Raw {
    let mut raw = Raw {
        points: vec![at, at + long, at + long + wide, at + wide],
        normals: vec![long.cross(wide).normalize(); 4],
        indices: vec![0, 1, 2, 0, 2, 3],
    };
    refine(&mut raw, 0.14);
    raw
}

/// The floor, the wall behind the engine and the steps under the doors, which the models lack.
fn floor(make: Make) -> Vec<Raw> {
    // Half its width, its height, where it ends, where it begins, and how high the wall goes.
    let (x, y, back, front, top) = match make {
        Make::Suv => return Vec::new(),
        Make::Sedan => (0.79, 0.22, -1.05, 1.0, 0.8),
        Make::Van => (0.87, 0.5, 0.3, 1.44, 1.2),
    };
    let (long, wide) = (Vec3::Z * (front - back), Vec3::X * x * 2.0);
    let mut all = vec![
        plate(vec3(-x, y, back), long, wide),
        plate(vec3(-x, y, front), Vec3::Y * (top - y), wide),
    ];
    if make == Make::Van {
        let step = Vec3::Y * 0.2;
        all.push(plate(vec3(x, 0.3, back), step, long));
        all.push(plate(vec3(-x, 0.3, back), long, step));
    }
    all
}

/// The inner side of a door that has only an outer one.
fn lining(door: &Raw, side: f32) -> Raw {
    let mut raw = door.clone();
    let kept = door.indices.as_chunks::<3>().0.iter().filter(|t| {
        let all = t.map(|k| k as usize);
        let out = |&k: &usize| door.normals[k].x * side > 0.5;
        all.iter().all(out)
    });
    raw.indices = kept.flat_map(|&[a, b, c]| [a, c, b]).collect();
    for (at, normal) in raw.points.iter_mut().zip(&mut raw.normals) {
        at.x -= side * 0.07;
        *normal = -*normal;
    }
    thin(&mut raw, 0.3);
    pack(&mut raw);
    raw
}

/// Cuts the sides out of a van's linings where its doors are, and keeps the rest of them clear of
/// its walls, or they would show through dents.
fn open(raw: &mut Raw) {
    let points = &raw.points;
    let kept = raw.indices.as_chunks::<3>().0.iter().filter(|t| {
        let all = t.map(|k| points[k as usize]);
        let door = |at: &Vec3| at.x.abs() > 0.84 && at.z > 0.4 && at.y < 2.12;
        let back = |at: &Vec3| at.z < -2.8;
        !all.iter().all(door) && !all.iter().all(back)
    });
    raw.indices = kept.flatten().copied().collect();
    for at in &mut raw.points {
        if at.x.abs() > 0.8 {
            at.x -= 0.05 * at.x.signum();
        }
        if at.y > 2.3 {
            at.y -= 0.05;
        }
    }
}

/// Leaves about `share` of the triangles.
fn thin(raw: &mut Raw, share: f32) {
    let points: Vec<[f32; 3]> = raw.points.iter().map(|at| at.to_array()).collect();
    let bytes: &[u8] = meshopt::typed_to_bytes(&points);
    let view = meshopt::VertexDataAdapter::new(bytes, 12, 0).expect("points are 12 bytes each");
    let count = (raw.indices.len() as f32 * share) as usize / 3 * 3;
    let options = meshopt::SimplifyOptions::None;
    raw.indices = meshopt::simplify(&raw.indices, &view, count, 0.02, options, None);
    if raw.indices.len() > count * 3 / 2 {
        raw.indices = meshopt::simplify_sloppy(&raw.indices, &view, count, 0.03, None);
    }
}

/// Drops corners that no triangle uses.
fn pack(raw: &mut Raw) {
    let mut map = vec![u32::MAX; raw.points.len()];
    let mut out = Raw::default();
    for &index in &raw.indices {
        let old = index as usize;
        if map[old] == u32::MAX {
            map[old] = out.points.len() as u32;
            out.points.push(raw.points[old]);
            out.normals.push(raw.normals[old]);
        }
        out.indices.push(map[old]);
    }
    *raw = out;
}

/// Parts of a mesh that do not touch.
fn islands(raw: &Raw) -> Vec<Raw> {
    let key = |at: Vec3| (at * 1_000.0).round().as_ivec3();
    let mut root: Vec<usize> = Vec::new();
    let mut index: HashMap<IVec3, usize> = HashMap::new();
    fn find(root: &mut [usize], mut k: usize) -> usize {
        while root[k] != k {
            root[k] = root[root[k]];
            k = root[k];
        }
        k
    }
    let triangles = raw.indices.as_chunks::<3>().0;
    for t in triangles {
        let all = t.map(|k| {
            *index.entry(key(raw.points[k as usize])).or_insert_with(|| {
                root.push(root.len());
                root.len() - 1
            })
        });
        let to = find(&mut root, all[0]);
        for k in all {
            let k = find(&mut root, k);
            root[k] = to;
        }
    }
    let mut parts: HashMap<usize, Raw> = HashMap::new();
    for t in triangles {
        let whose = find(&mut root, index[&key(raw.points[t[0] as usize])]);
        let part = parts.entry(whose).or_insert_with(|| Raw {
            indices: Vec::new(),
            ..raw.clone()
        });
        part.indices.extend(t);
    }
    let mut parts: Vec<Raw> = parts.into_values().collect();
    parts.iter_mut().for_each(pack);
    parts
}

/// A window in the opening that a door's seals leave, as a grid cut along their edge.
fn pane(seals: &[Vec3]) -> Raw {
    // The opening is seen from the side, and the seals say how far out the glass is: a curve.
    let mut hull: Vec<Vec2> = seals.iter().map(|at| Vec2::new(at.z, at.y)).collect();
    hull.sort_by(|a, b| (a.x, a.y).partial_cmp(&(b.x, b.y)).expect("finite"));
    let turn = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);
    let half = |points: &mut dyn Iterator<Item = Vec2>| {
        let mut line: Vec<Vec2> = Vec::new();
        for at in points {
            while line.len() > 1 && turn(line[line.len() - 2], line[line.len() - 1], at) <= 0.0 {
                line.pop();
            }
            line.push(at);
        }
        line.pop();
        line
    };
    let mut ring = half(&mut hull.iter().copied());
    ring.extend(half(&mut hull.iter().rev().copied()));
    let middle = ring.iter().sum::<Vec2>() / ring.len() as f32;
    // x = a + b y, by least squares, a little within the seal.
    let count = seals.len() as f32;
    let (sx, sy) = seals
        .iter()
        .fold((0.0, 0.0), |(x, y), at| (x + at.x, y + at.y));
    let (mx, my) = (sx / count, sy / count);
    let (mut top, mut down) = (0.0, 0.0);
    for at in seals {
        top += (at.x - mx) * (at.y - my);
        down += (at.y - my).powi(2);
    }
    let slope = top / down;
    let bow = |at: Vec2| {
        let side = mx.signum();
        vec3(mx + slope * (at.y - my) - side * 0.004, at.y, at.x)
    };
    let mut raw = Raw::default();
    let count = ring.len();
    raw.points.push(bow(middle));
    raw.points.extend(ring.iter().map(|&at| bow(at)));
    for k in 0..count {
        raw.indices
            .extend([0, 1 + k as u32, 1 + ((k + 1) % count) as u32]);
    }
    raw.normals = vec![vec3(mx.signum(), 0.0, 0.0); raw.points.len()];
    raw
}

/// How much of the sky each corner sees.
fn shade(points: &[Vec3], normals: &[Vec3], all: &TriMesh, reach: f32) -> Vec<f32> {
    const RAYS: usize = 40;
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    let part = points.len().div_ceil(threads).max(1);
    let one = |(at, normal): (&Vec3, &Vec3)| {
        let side = normal.any_orthonormal_vector();
        let up = normal.cross(side);
        let mut open = 0.0;
        for k in 0..RAYS {
            let u = (k as f32 + 0.5) / RAYS as f32;
            let (y, x) = (k as f32 * 0.618_034 * TAU).sin_cos();
            let flat = u.sqrt();
            let way = side * x * flat + up * y * flat + *normal * (1.0 - u).sqrt();
            let from = *at + *normal * 0.006;
            let ray = Ray::new(
                Vector::new(from.x, from.y, from.z),
                Vector::new(way.x, way.y, way.z),
            );
            open += match all.cast_ray(&Pose::IDENTITY, &ray, reach, false) {
                None => 1.0,
                Some(far) => (far / reach).powi(2) * 0.6,
            };
        }
        0.12 + 0.88 * open / RAYS as f32
    };
    std::thread::scope(|scope| {
        let jobs: Vec<_> = points
            .chunks(part)
            .zip(normals.chunks(part))
            .map(|(points, normals)| {
                scope.spawn(move || points.iter().zip(normals).map(one).collect::<Vec<f32>>())
            })
            .collect();
        jobs.into_iter()
            .flat_map(|job| job.join().expect("a shading thread ended well"))
            .collect()
    })
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let (Some(make), Some(from), Some(to)) = (args.next(), args.next(), args.next()) else {
        anyhow::bail!("usage: bake_car suv|sedan|van MODEL.glb OUT.bin");
    };
    let make = match make.as_str() {
        "suv" => Make::Suv,
        "sedan" => Make::Sedan,
        "van" => Make::Van,
        _ => anyhow::bail!("{make} is not a suv, a sedan or a van"),
    };
    let (document, buffers, _) = gltf::import(from)?;
    // By owner, finish, and pane if it is glass.
    let mut pieces: HashMap<(u8, u8, u8), Raw> = HashMap::new();
    let mut seals: HashMap<u8, Vec<Vec3>> = HashMap::new();
    let mut panes = 0;
    let scene = document.scenes().next().expect("the model has a scene");
    let mut stack: Vec<_> = scene
        .nodes()
        .map(|node| (node, Mat4::IDENTITY, String::new()))
        .collect();
    while let Some((node, above, parent)) = stack.pop() {
        let place = above * Mat4::from_cols_array_2d(&node.transform().matrix());
        let name = node.name().unwrap_or(&parent).to_owned();
        stack.extend(node.children().map(|child| (child, place, name.clone())));
        let Some(mesh) = node.mesh() else { continue };
        for part in mesh.primitives() {
            if part.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let reader = part.reader(|buffer| Some(&buffers[buffer.index()]));
            let Some(points) = reader.read_positions() else {
                continue;
            };
            let points: Vec<Vec3> = points.map(|at| place.transform_point3(at.into())).collect();
            let low = points.iter().copied().fold(Vec3::MAX, Vec3::min);
            let high = points.iter().copied().fold(Vec3::MIN, Vec3::max);
            let material = part.material().name().unwrap_or("").to_owned();
            let indices: Vec<u32> = match reader.read_indices() {
                Some(all) => all.into_u32().collect(),
                None => (0..points.len() as u32).collect(),
            };
            let mut raw = Raw {
                normals: vec![Vec3::Y; points.len()],
                points,
                indices,
            };
            let suv = make == Make::Suv;
            if suv && low.x < 18.5 && high.x > 18.9 && material != "Body_Color" {
                // The badge at the back is part of a longer trim.
                let points = &raw.points;
                let kept = raw.indices.as_chunks::<3>().0.iter().filter(|t| {
                    let at = t.iter().map(|&k| points[k as usize]).sum::<Vec3>() / 3.0;
                    let badge = (at.z - 0.08).abs() < 0.6 && (5.8..6.55).contains(&at.y);
                    !badge || at.x < 18.8
                });
                raw.indices = kept.flatten().copied().collect();
            }
            let part = Part {
                name: &name,
                material: &material,
                low,
                high,
            };
            let round = round(make, &part);
            if let Round::Other = round {
                continue;
            }
            if let Round::Own(owner, finish, hub) = round {
                // The outside of the wheel is at positive x.
                let from = if suv {
                    Mat3::from_cols(Vec3::NEG_Z, Vec3::Y, Vec3::X)
                } else {
                    Mat3::IDENTITY
                };
                for at in &mut raw.points {
                    *at = from * (*at - hub) * scale(make);
                }
                smooth(&mut raw, make != Make::Suv);
                if finish == Finish::Rubber {
                    let share = 3_400.0 / (raw.indices.len() / 3) as f32;
                    thin(&mut raw, share.min(1.0));
                } else if raw.indices.len() > 3_000 {
                    thin(&mut raw, 0.7);
                }
                smooth(&mut raw, make != Make::Suv);
                add(&mut pieces, (owner, finish, 0), raw);
                continue;
            }
            let Some((owner, finish)) = sort(make, &part) else {
                continue;
            };
            for at in &mut raw.points {
                *at = turn(make, *at);
            }
            // The seals around the windows of the doors. The glass goes on down into the door.
            if suv && owner.door() && material == "Matte__FF1" && high.y > 8.5 {
                let all = seals.entry(owner as u8).or_default();
                all.extend(raw.points.iter().copied());
                let low = raw.points.iter().map(|at| at.y).fold(f32::MAX, f32::min);
                let sill = raw.points.iter().filter(|at| at.y < low + 0.2);
                all.extend(sill.map(|at| at.with_y(low - 0.04)));
            }
            if finish == Finish::Glass || finish == Finish::Windshield {
                smooth(&mut raw, make != Make::Suv);
                for mut one in islands(&raw) {
                    face(&mut one, vec3(0.0, 0.9, 0.0));
                    refine(&mut one, PANE);
                    pack(&mut one);
                    panes += 1;
                    add(&mut pieces, (owner, finish, panes), one);
                }
                continue;
            }
            smooth(&mut raw, make != Make::Suv);
            let inner = matches!(finish, Finish::Cabin | Finish::Leather);
            if inner && raw.indices.len() > 600 {
                thin(&mut raw, 0.6);
                smooth(&mut raw, make != Make::Suv);
            }
            let skin = matches!(finish, Finish::Paint | Finish::Trim | Finish::Mechanical);
            let most = match finish {
                _ if name == "Object_492" => 0.09,
                Finish::Mechanical => 0.1,
                _ if skin => fine(make),
                _ => 0.14,
            };
            refine(&mut raw, most);
            if make == Make::Van && finish == Finish::Cabin {
                // The cabin and the hold are closed boxes, and doors open.
                open(&mut raw);
            }
            pack(&mut raw);
            // Some parts reach from one end of the car to the other.
            let long = suv && owner == Owner::Frame && low.x < 0.0 && high.x > 16.0;
            if long && !matches!(finish, Finish::Paint | Finish::Mechanical) {
                let chosen = |front: bool| {
                    let mut own = raw.clone();
                    let all = own.indices.as_chunks::<3>().0.iter();
                    let all = all.filter(|t| {
                        let z: f32 = t.iter().map(|&k| own.points[k as usize].z).sum();
                        (z / 3.0 > 1.5) == front
                    });
                    own.indices = all.flatten().copied().collect();
                    pack(&mut own);
                    own
                };
                add(&mut pieces, (Owner::Front, finish, 0), chosen(true));
                add(&mut pieces, (Owner::Frame, finish, 0), chosen(false));
            } else {
                add(&mut pieces, (owner, finish, 0), raw);
            }
        }
    }
    for (owner, all) in seals {
        let mut one = pane(&all);
        face(&mut one, vec3(0.0, 1.3, 0.0));
        refine(&mut one, PANE);
        panes += 1;
        add(
            &mut pieces,
            (Owner::ALL[owner as usize], Finish::Glass, panes),
            one,
        );
    }

    for raw in floor(make) {
        add(&mut pieces, (Owner::Frame, Finish::Cabin, 0), raw);
    }
    let doors: &[Owner] = match make {
        Make::Suv => &[],
        Make::Sedan => &[
            Owner::FrontLeft,
            Owner::FrontRight,
            Owner::RearLeft,
            Owner::RearRight,
        ],
        Make::Van => &[Owner::FrontLeft, Owner::FrontRight],
    };
    for &door in doors {
        let left = matches!(door, Owner::FrontLeft | Owner::RearLeft);
        let own = &pieces[&(door as u8, Finish::Paint as u8, 0)];
        let raw = lining(own, if left { 1.0 } else { -1.0 });
        add(&mut pieces, (door, Finish::Cabin, 0), raw);
    }

    // What stands in the light: all of it but glass and wheels.
    let (mut points, mut triangles) = (Vec::new(), Vec::new());
    for (&(owner, finish, _), raw) in &pieces {
        let clear = [Finish::Glass, Finish::Windshield, Finish::Lens]
            .iter()
            .any(|&glass| glass as u8 == finish);
        if clear || owner == Owner::Wheel as u8 || owner == Owner::Caliper as u8 {
            continue;
        }
        let base = points.len() as u32;
        points.extend(raw.points.iter().map(|at| Vector::new(at.x, at.y, at.z)));
        triangles.extend(
            raw.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|k| k + base)),
        );
    }
    let world = TriMesh::new(points, triangles)?;
    let mut all: Vec<Piece> = pieces
        .into_iter()
        .filter(|(_, raw)| !raw.indices.is_empty())
        .map(|((owner, finish, _), mut raw)| {
            // The seat of the badge that is gone from the hatch is as smooth as the rest of it.
            let seat = |at: Vec3| {
                let plain = make == Make::Suv
                    && owner == Owner::Hatch as u8
                    && finish == Finish::Paint as u8;
                let off = Vec2::new(at.x / 0.095, (at.y - 1.122) / 0.045);
                plain && at.z < -2.0 && off.length() < 1.0
            };
            for (at, normal) in raw.points.iter().zip(&mut raw.normals) {
                if seat(*at) {
                    *normal = vec3(at.x * 0.3, 0.12, -1.0).normalize();
                }
            }
            let rolls = [Owner::Wheel as u8, Owner::Caliper as u8].contains(&owner);
            let shade = if rolls {
                // Deep within the rim it is dark.
                let deep = |at: &Vec3| 0.35 + 0.65 * ((at.x + 0.1) / 0.18).clamp(0.0, 1.0);
                raw.points.iter().map(deep).collect()
            } else {
                let mut all = shade(&raw.points, &raw.normals, &world, 0.7);
                for (shade, at) in all.iter_mut().zip(&raw.points) {
                    if seat(*at) {
                        *shade = 0.8;
                    }
                }
                all
            };
            Piece {
                owner: Owner::ALL[owner as usize],
                finish: Finish::ALL[finish as usize],
                points: raw.points,
                normals: raw.normals,
                shade,
                indices: raw.indices,
            }
        })
        .collect();
    all.sort_by_key(|piece| (piece.owner as u8, piece.finish as u8, piece.points.len()));
    let (mut corners, mut triangles) = (0, 0);
    for piece in &all {
        let low = piece.points.iter().copied().fold(Vec3::MAX, Vec3::min);
        let high = piece.points.iter().copied().fold(Vec3::MIN, Vec3::max);
        println!(
            "{:?} {:?}: {} corners, {} triangles, {low:.2} to {high:.2}",
            piece.owner,
            piece.finish,
            piece.points.len(),
            piece.indices.len() / 3
        );
        corners += piece.points.len();
        triangles += piece.indices.len() / 3;
    }
    let bytes = write(&all);
    println!(
        "{corners} corners, {triangles} triangles, {} bytes",
        bytes.len()
    );
    std::fs::write(to, bytes)?;
    Ok(())
}

fn add(pieces: &mut HashMap<(u8, u8, u8), Raw>, key: (Owner, Finish, u8), raw: Raw) {
    let all = pieces.entry((key.0 as u8, key.1 as u8, key.2)).or_default();
    let base = all.points.len() as u32;
    all.points.extend(raw.points);
    all.normals.extend(raw.normals);
    all.indices.extend(raw.indices.iter().map(|k| k + base));
}
