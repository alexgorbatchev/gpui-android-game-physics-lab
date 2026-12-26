//! Turns the glTF model of a car into the compact file that the app bends and tears:
//! `cargo run --release --example bake_car -- CarConcept.glb assets/car/car.bin`.
//!
//! The app has no use for its textures, its logos and its parked wheels. Panels get triangles
//! small enough to show a dent, and what nobody looks at closely loses most of its own.

use std::collections::HashMap;

use bevy::math::{Mat3, Mat4, Vec2, Vec3};
use gpui_android_game_physics_lab::crumple::shell::{Finish, Owner, Piece, write};

/// No edge of a panel is longer than this, in meters.
const FINE: f32 = 0.055;

struct Raw {
    points: Vec<Vec3>,
    normals: Vec<Vec3>,
    shade: Vec<f32>,
    indices: Vec<u32>,
}

/// Who holds a part up, by its name, and whether it is left out.
fn owner(name: &str) -> Option<Owner> {
    let skip = [
        "License",
        "Emblem",
        "Engine",
        "Axles",
        "InteriorRearHatchLogo",
    ];
    if skip.iter().any(|part| name.contains(part)) {
        return None;
    }
    Some(match name {
        _ if name.contains("DoorL") => Owner::DoorLeft,
        _ if name.contains("DoorR") => Owner::DoorRight,
        _ if name.contains("Hood") || name.contains("Headlight") => Owner::Nose,
        _ if name.contains("Rear") || name.contains("Tail") => Owner::Tail,
        _ => Owner::Frame,
    })
}

fn finish(material: &str, name: &str) -> Finish {
    match material {
        "Glass" if name.contains("Windshield") => Finish::Windshield,
        "Glass" => Finish::Glass,
        _ if material.starts_with("Paint 1") => Finish::Paint,
        _ if material.starts_with("Paint 2") => Finish::Trim,
        _ if material.starts_with("Interior 3") => Finish::Leather,
        _ if material.starts_with("Interior") || material == "Panel Sides" => Finish::Cabin,
        "Floormat" | "Dashboard" => Finish::Cabin,
        "Mechanical" => Finish::Mechanical,
        "Hardware" | "Mirror" => Finish::Metal,
        "Signallight" => Finish::Signal,
        "Brakelight" => Finish::Brakelight,
        "Headlight" => Finish::Headlight,
        "Brake" => Finish::Caliper,
        "Disc" => Finish::Disc,
        "Tireside" | "Tiretread" => Finish::Rubber,
        "Rim2" => Finish::Metal,
        "Rim1" => Finish::Rim,
        _ => Finish::Plastic,
    }
}

/// Joins corners that are in one place and look the same way.
fn weld(raw: &mut Raw) {
    let mut seen: HashMap<([i32; 3], [i32; 3]), u32> = HashMap::new();
    let mut map = Vec::new();
    let (mut points, mut normals, mut shade) = (Vec::new(), Vec::new(), Vec::new());
    for k in 0..raw.points.len() {
        let key = (
            (raw.points[k] * 5_000.0).round().as_ivec3().to_array(),
            (raw.normals[k] * 12.0).round().as_ivec3().to_array(),
        );
        map.push(*seen.entry(key).or_insert_with(|| {
            points.push(raw.points[k]);
            normals.push(raw.normals[k]);
            shade.push(raw.shade[k]);
            points.len() as u32 - 1
        }));
    }
    let indices = raw.indices.as_chunks::<3>().0.iter().filter_map(|t| {
        let [a, b, c] = [0, 1, 2].map(|k| map[t[k] as usize]);
        (a != b && b != c && a != c).then_some([a, b, c])
    });
    raw.indices = indices.flatten().collect();
    (raw.points, raw.normals, raw.shade) = (points, normals, shade);
}

/// Splits every edge longer than `most`, the same way on both sides of it.
fn refine(raw: &mut Raw, most: f32) {
    for _ in 0..6 {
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
                        let (a, b) = (a as usize, b as usize);
                        raw.points.push((raw.points[a] + raw.points[b]) / 2.0);
                        let normal = raw.normals[a] + raw.normals[b];
                        raw.normals.push(normal.normalize_or(raw.normals[a]));
                        raw.shade.push((raw.shade[a] + raw.shade[b]) / 2.0);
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
    let (mut points, mut normals, mut shade) = (Vec::new(), Vec::new(), Vec::new());
    for index in &mut raw.indices {
        let old = *index as usize;
        if map[old] == u32::MAX {
            map[old] = points.len() as u32;
            points.push(raw.points[old]);
            normals.push(raw.normals[old]);
            shade.push(raw.shade[old]);
        }
        *index = map[old];
    }
    (raw.points, raw.normals, raw.shade) = (points, normals, shade);
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let (Some(from), Some(to)) = (args.next(), args.next()) else {
        anyhow::bail!("usage: bake_car MODEL.glb OUT.bin");
    };
    let (document, buffers, images) = gltf::import(from)?;
    let mut pieces: HashMap<(u8, u8), Raw> = HashMap::new();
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
        // All wheels are alike. The front left one is drawn four times.
        let wheel = name.starts_with("Wheel");
        if wheel && !name.starts_with("WheelFrontL") {
            continue;
        }
        let Some(owner) = (if wheel {
            Some(match name.contains("BrakePad") {
                true => Owner::Caliper,
                false => Owner::Wheel,
            })
        } else {
            owner(&name)
        }) else {
            continue;
        };
        // Wheels stay around their own middle, without how they are turned.
        let place = if wheel {
            let (_, _, at) = above.to_scale_rotation_translation();
            let hub = if node.name().is_some_and(|name| name == "WheelFrontL") {
                at
            } else {
                Vec3::ZERO
            };
            let _ = hub;
            Mat4::from_mat3(Mat3::from_cols(Vec3::X, Vec3::NEG_Z, Vec3::Y))
                * Mat4::from_cols_array_2d(&node.transform().matrix())
        } else {
            place
        };
        for part in mesh.primitives() {
            let material = part.material();
            let reader = part.reader(|buffer| Some(&buffers[buffer.index()]));
            let Some(points) = reader.read_positions() else {
                continue;
            };
            let points: Vec<Vec3> = points.map(|at| place.transform_point3(at.into())).collect();
            let turn = Mat3::from_mat4(place).inverse().transpose();
            let normals: Vec<Vec3> = reader
                .read_normals()
                .expect("the model has normals")
                .map(|n| (turn * Vec3::from(n)).normalize_or(Vec3::Y))
                .collect();
            let shade = material
                .occlusion_texture()
                .and_then(|map| {
                    let image = &images[map.texture().source().index()];
                    let spots = reader.read_tex_coords(map.tex_coord())?.into_f32();
                    let wide = image.pixels.len() / (image.width * image.height) as usize;
                    Some(
                        spots
                            .map(|at| {
                                let at = Vec2::from(at).fract().abs();
                                let x = (at.x * image.width as f32) as usize;
                                let y = (at.y * image.height as f32) as usize;
                                let x = x.min(image.width as usize - 1);
                                let y = y.min(image.height as usize - 1);
                                let at = (y * image.width as usize + x) * wide;
                                f32::from(image.pixels[at]) / 255.0
                            })
                            .collect::<Vec<f32>>(),
                    )
                })
                .unwrap_or_else(|| vec![1.0; points.len()]);
            let indices: Vec<u32> = reader
                .read_indices()
                .expect("the model has indices")
                .into_u32()
                .collect();
            let look = finish(material.name().unwrap_or(""), &name);
            let mut raw = Raw {
                points,
                normals,
                shade,
                indices,
            };
            weld(&mut raw);
            let share = match look {
                Finish::Rim => 0.35,
                Finish::Caliper => 0.12,
                Finish::Disc => 0.6,
                _ if name.contains("Wipers") => 0.05,
                Finish::Metal | Finish::Plastic | Finish::Cabin | Finish::Leather => 0.45,
                _ => 1.0,
            };
            if share < 1.0 {
                thin(&mut raw, share);
            }
            let skin = matches!(
                look,
                Finish::Paint
                    | Finish::Trim
                    | Finish::Windshield
                    | Finish::Glass
                    | Finish::Mechanical
            );
            if skin && !wheel {
                refine(&mut raw, FINE);
            } else if !wheel {
                refine(&mut raw, 0.16);
            }
            pack(&mut raw);
            // The dark band all around the car goes with the panel that it is under.
            let split = name == "BodyPanelsColor2" || name == "BodyUnderside";
            let ends = [
                (Owner::Nose, 1.72..9.0),
                (Owner::Tail, -9.0..-1.62),
                (owner, -1.62..1.72),
            ];
            let count = if split { 3 } else { 1 };
            for (who, reach) in ends.into_iter().rev().take(count) {
                let chosen: Vec<u32> = raw
                    .indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .filter(|t| {
                        let z: f32 = t.iter().map(|&k| raw.points[k as usize].z).sum();
                        !split || reach.contains(&(z / 3.0))
                    })
                    .flatten()
                    .copied()
                    .collect();
                let mut own = Raw {
                    points: raw.points.clone(),
                    normals: raw.normals.clone(),
                    shade: raw.shade.clone(),
                    indices: chosen,
                };
                pack(&mut own);
                let all = pieces.entry((who as u8, look as u8)).or_insert(Raw {
                    points: Vec::new(),
                    normals: Vec::new(),
                    shade: Vec::new(),
                    indices: Vec::new(),
                });
                let base = all.points.len() as u32;
                all.points.extend(own.points);
                all.normals.extend(own.normals);
                all.shade.extend(own.shade);
                all.indices.extend(own.indices.iter().map(|k| k + base));
            }
        }
    }
    let mut all: Vec<Piece> = pieces
        .into_iter()
        .filter(|(_, raw)| !raw.indices.is_empty())
        .map(|((owner, finish), raw)| Piece {
            owner: Owner::ALL[owner as usize],
            finish: Finish::ALL[finish as usize],
            points: raw.points,
            normals: raw.normals,
            shade: raw.shade,
            indices: raw.indices,
        })
        .collect();
    all.sort_by_key(|piece| (piece.owner as u8, piece.finish as u8));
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
