//! The parts of the building games: beams of planks, blocks of masonry, riveted steel and
//! tires. Each is one mesh that is painted point by point, and those of a size share it.

use bevy::{
    asset::{Assets, Handle, RenderAssetUsages},
    color::{ColorToComponents, LinearRgba},
    ecs::world::World,
    math::{Vec2, Vec3},
    mesh::{Mesh, PrimitiveTopology},
    pbr::StandardMaterial,
};

use super::rgb;
use crate::scene::{Dice, ROCK, RUBBLE, STEEL, STONE, Scene, Shape, WOOD};

/// How far joints between planks and stones are sunk, and how wide they are.
const SUNK: f32 = 0.014;
const SEAM: f32 = 0.012;

/// What a part is painted as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Wood,
    Stone,
    Steel,
    Tire,
    Boulder,
}

pub struct Kit {
    meshes: Vec<(Shape, u8, Handle<Mesh>)>,
    dull: Handle<StandardMaterial>,
    metal: Handle<StandardMaterial>,
}

/// Which bodies it knows how to dress.
fn look(scene: Scene, shape: Shape, color: u8) -> Option<Look> {
    if !matches!(scene, Scene::Construction | Scene::Workshop) {
        return None;
    }
    match (shape, color) {
        (Shape::Drum(..), _) => Some(Look::Tire),
        (Shape::Ball(_), ROCK | RUBBLE) => Some(Look::Boulder),
        (Shape::Cuboid(_) | Shape::Wedge(_), WOOD) => Some(Look::Wood),
        (Shape::Cuboid(_) | Shape::Wedge(_), STONE) => Some(Look::Stone),
        (Shape::Cuboid(_) | Shape::Wedge(_), STEEL) => Some(Look::Steel),
        _ => None,
    }
}

impl Kit {
    pub fn new(world: &mut World) -> Self {
        let mut paints = world.resource_mut::<Assets<StandardMaterial>>();
        let dull = paints.add(StandardMaterial {
            perceptual_roughness: 0.82,
            ..Default::default()
        });
        let metal = paints.add(StandardMaterial {
            perceptual_roughness: 0.42,
            metallic: 0.25,
            ..Default::default()
        });
        Self {
            meshes: Vec::new(),
            dull,
            metal,
        }
    }

    /// The mesh for a body in this scene, if it has one.
    pub fn mesh(
        &mut self,
        world: &mut World,
        scene: Scene,
        shape: Shape,
        color: u8,
    ) -> Option<Handle<Mesh>> {
        let look = look(scene, shape, color)?;
        let mut known = self.meshes.iter();
        if let Some((.., mesh)) = known.find(|(size, paint, _)| (*size, *paint) == (shape, color)) {
            return Some(mesh.clone());
        }
        let mut skin = Skin::default();
        match shape {
            Shape::Drum(half, r) => skin.tire(half, r),
            Shape::Ball(r) => skin.boulder(r, color),
            Shape::Wedge(half) => skin.wedge(half, look),
            _ => skin.cuboid(shape.half_extents(), look),
        }
        let mesh = world.resource_mut::<Assets<Mesh>>().add(skin.mesh());
        self.meshes.push((shape, color, mesh.clone()));
        Some(mesh)
    }

    pub fn finish(
        &self,
        scene: Scene,
        shape: Shape,
        color: u8,
    ) -> Option<Handle<StandardMaterial>> {
        look(scene, shape, color).map(|look| match look {
            Look::Steel => self.metal.clone(),
            _ => self.dull.clone(),
        })
    }
}

struct Skin {
    points: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    dice: Dice,
}

impl Default for Skin {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            normals: Vec::new(),
            colors: Vec::new(),
            dice: Dice(0x5EED),
        }
    }
}

/// One side of a part: its middle, half its two edges, and the way it faces.
#[derive(Clone, Copy)]
struct Side {
    at: Vec3,
    u: Vec3,
    v: Vec3,
    out: Vec3,
}

impl Skin {
    fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
    }

    /// `out` is any way out of the part. The normal is worked out.
    fn triangle(&mut self, [a, b, c]: [Vec3; 3], out: Vec3, color: LinearRgba) {
        let normal = (b - a).cross(c - a).normalize_or_zero();
        let (corners, normal) = if normal.dot(out) < 0.0 {
            ([a, c, b], -normal)
        } else {
            ([a, b, c], normal)
        };
        self.points.extend(corners.map(|at| at.to_array()));
        self.normals.extend([normal.to_array(); 3]);
        self.colors.extend([color.to_f32_array(); 3]);
    }

    fn quad(&mut self, [a, b, c, d]: [Vec3; 4], out: Vec3, color: LinearRgba) {
        self.triangle([a, b, c], out, color);
        self.triangle([a, c, d], out, color);
    }

    /// A color a little lighter or darker than the last.
    fn shade(&mut self, color: u32, by: f32) -> LinearRgba {
        let shade = 1.0 + self.dice.spread(by);
        let color = rgb(color).to_linear();
        LinearRgba::rgb(color.red * shade, color.green * shade, color.blue * shade)
    }

    /// A raised piece of a side, with beveled edges.
    fn tile(&mut self, side: Side, low: Vec2, high: Vec2, bevel: f32, color: LinearRgba) {
        let at = |x: f32, y: f32, deep: f32| {
            side.at + side.u.normalize() * x + side.v.normalize() * y - side.out * deep
        };
        let around = |by: f32, deep: f32| {
            [
                at(low.x + by, low.y + by, deep),
                at(high.x - by, low.y + by, deep),
                at(high.x - by, high.y - by, deep),
                at(low.x + by, high.y - by, deep),
            ]
        };
        let (top, foot) = (around(bevel, 0.0), around(0.0, bevel.max(SUNK)));
        self.quad(top, side.out, color);
        let middle = side.at
            + side.u.normalize() * (low.x + high.x) / 2.0
            + side.v.normalize() * (low.y + high.y) / 2.0
            - side.out;
        for k in 0..4 {
            let next = (k + 1) % 4;
            let edge = [top[k], top[next], foot[next], foot[k]];
            self.quad(edge, (top[k] + top[next]) / 2.0 - middle, color);
        }
    }

    fn side(&mut self, side: Side, look: Look, along: Vec3) {
        let half = Vec2::new(side.u.length(), side.v.length());
        let back = Side {
            at: side.at - side.out * SUNK,
            ..side
        };
        let base = match look {
            Look::Wood => 0x4a3018,
            Look::Stone => 0x5c6470,
            _ => 0x4d5a6a,
        };
        let base = rgb(base).to_linear();
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        self.quad(
            corners.map(|(x, y)| back.at + back.u * x + back.v * y),
            side.out,
            base,
        );
        match look {
            Look::Wood => {
                // Boards run along the part, and their ends show at both ends of it.
                let lengthwise = side.u.dot(along).abs() > side.v.dot(along).abs();
                let end = side.out.dot(along).abs() > 0.9;
                let across = if lengthwise { half.y } else { half.x };
                let count = (across * 2.0 / 0.26).round().max(1.0) as usize;
                for k in 0..count {
                    let edge = |k: usize| (k as f32 / count as f32 * 2.0 - 1.0) * across;
                    let (from, to) = (edge(k) + SEAM / 2.0, edge(k + 1) - SEAM / 2.0);
                    let (low, high) = if lengthwise {
                        (Vec2::new(-half.x, from), Vec2::new(half.x, to))
                    } else {
                        (Vec2::new(from, -half.y), Vec2::new(to, half.y))
                    };
                    let color = self.shade(if end { 0xd2a66e } else { 0xb98a55 }, 0.16);
                    self.tile(side, low, high, 0.014, color);
                }
            }
            Look::Stone => {
                // Two courses to a grid step of the kit, each half a stone further on.
                let upright = side.out.y.abs() < 0.9;
                let rows = (half.y * 2.0 / 0.26).round().max(1.0) as usize;
                for row in 0..rows {
                    let y = |k: usize| (k as f32 / rows as f32 * 2.0 - 1.0) * half.y;
                    let long = 0.5;
                    let mut x = -half.x;
                    if upright && row % 2 == 1 {
                        x -= long / 2.0;
                    }
                    while x < half.x - 0.02 {
                        let (from, to) = (x.max(-half.x), (x + long).min(half.x));
                        // A sliver at the end belongs to the last stone.
                        let to = if half.x - to < 0.12 { half.x } else { to };
                        let low = Vec2::new(from + SEAM / 2.0, y(row) + SEAM / 2.0);
                        let high = Vec2::new(to - SEAM / 2.0, y(row + 1) - SEAM / 2.0);
                        let color = self.shade(0x97a0ad, 0.2);
                        self.tile(side, low, high, 0.018, color);
                        x = if to >= half.x { half.x } else { x + long };
                    }
                }
            }
            _ => {
                // A sunk plate in a frame with rivets.
                let rim = 0.075_f32.min(half.min_element() * 0.4);
                let color = self.shade(0xc4703a, 0.05);
                let (x, y) = (half.x, half.y);
                for (low, high) in [
                    (Vec2::new(-x, -y), Vec2::new(x, -y + rim)),
                    (Vec2::new(-x, y - rim), Vec2::new(x, y)),
                    (Vec2::new(-x, -y + rim), Vec2::new(-x + rim, y - rim)),
                    (Vec2::new(x - rim, -y + rim), Vec2::new(x, y - rim)),
                ] {
                    self.tile(side, low, high, 0.006, color);
                }
                let bolt = rgb(0xe9b08a).to_linear();
                let gap = |half: f32| ((half * 2.0 / 0.5).round().max(1.0)) as usize;
                let (across, up) = (gap(x), gap(y));
                let (ux, uy) = (x - rim / 2.0, y - rim / 2.0);
                for i in 0..=across {
                    for j in 0..=up {
                        if i > 0 && i < across && j > 0 && j < up {
                            continue;
                        }
                        let at = Vec2::new(
                            (i as f32 / across as f32 * 2.0 - 1.0) * ux,
                            (j as f32 / up as f32 * 2.0 - 1.0) * uy,
                        );
                        let raised = Side {
                            at: side.at + side.out * 0.008,
                            ..side
                        };
                        let r = Vec2::splat(rim * 0.24);
                        self.tile(raised, at - r, at + r, 0.004, bolt);
                    }
                }
            }
        }
    }

    fn cuboid(&mut self, half: Vec3, look: Look) {
        let along = longest(half);
        for (out, u, v) in [
            (Vec3::X, Vec3::Z, Vec3::Y),
            (Vec3::Y, Vec3::X, Vec3::Z),
            (Vec3::Z, Vec3::X, Vec3::Y),
        ] {
            for out in [out, -out] {
                let side = Side {
                    at: out * half,
                    u: u * half,
                    v: v * half,
                    out,
                };
                self.side(side, look, along);
            }
        }
    }

    /// Solid below and behind a cut that rises toward the back.
    fn wedge(&mut self, half: Vec3, look: Look) {
        let along = Vec3::X;
        for (out, v) in [(Vec3::NEG_Y, Vec3::Z), (Vec3::NEG_Z, Vec3::Y)] {
            let side = Side {
                at: out * half,
                u: Vec3::X * half.x,
                v: v * half,
                out,
            };
            self.side(side, look, along);
        }
        let slope = Vec3::new(0.0, half.y, -half.z);
        let side = Side {
            at: Vec3::ZERO,
            u: Vec3::X * half.x,
            v: slope,
            out: Vec3::new(0.0, half.z, half.y).normalize(),
        };
        self.side(side, look, along);
        for x in [-1.0, 1.0] {
            let corner = |y: f32, z: f32| Vec3::new(x, y, z) * half;
            let color = match look {
                Look::Wood => 0xc89a62,
                Look::Stone => 0x8b94a1,
                _ => 0xb8662f,
            };
            let color = self.shade(color, 0.05);
            let out = Vec3::X * x;
            self.triangle(
                [corner(-1.0, -1.0), corner(-1.0, 1.0), corner(1.0, -1.0)],
                out,
                color,
            );
        }
    }

    /// A ball with flats all over, each in a shade of its own.
    fn boulder(&mut self, r: f32, color: u8) {
        const ROUND: usize = 11;
        const RINGS: usize = 7;
        let mut points = Vec::new();
        for ring in 0..=RINGS {
            let (y, across) = {
                let turn = ring as f32 / RINGS as f32 * std::f32::consts::PI;
                (turn.cos(), turn.sin())
            };
            for k in 0..ROUND {
                let wide = 0.32 / ROUND as f32;
                let (off, deep) = if across < 0.01 {
                    (0.0, 1.0)
                } else {
                    (self.dice.spread(wide), 1.0 + self.dice.spread(0.05))
                };
                let turn = (k as f32 + 0.5 * (ring % 2) as f32) / ROUND as f32 + off;
                let flat = Vec2::from_angle(turn * std::f32::consts::TAU) * across;
                points.push(Vec3::new(flat.x, y, flat.y) * r * deep);
            }
        }
        let base = if color == ROCK { 0x8a8290 } else { 0x6a6472 };
        for ring in 0..RINGS {
            for k in 0..ROUND {
                let next = (k + 1) % ROUND;
                let at = |ring: usize, k: usize| points[ring * ROUND + k];
                let [a, b, c, d] = [
                    at(ring, k),
                    at(ring, next),
                    at(ring + 1, next),
                    at(ring + 1, k),
                ];
                // Each other ring is half a flat further on.
                let halves = if ring % 2 == 0 {
                    [[a, b, d], [b, c, d]]
                } else {
                    [[a, b, c], [a, c, d]]
                };
                for corners in halves {
                    let color = self.shade(base, 0.14);
                    let out = corners[0] + corners[1] + corners[2];
                    self.triangle(corners, out, color);
                }
            }
        }
    }

    fn tire(&mut self, half: f32, r: f32) {
        const SIDES: usize = 32;
        let at = |k: usize, r: f32, z: f32| {
            let turn = k as f32 / SIDES as f32 * std::f32::consts::TAU;
            (Vec2::from_angle(turn) * r).extend(z)
        };
        let (tread, groove) = (rgb(0x39404c).to_linear(), rgb(0x1c2027).to_linear());
        let wall = rgb(0x2a303a).to_linear();
        for k in 0..SIDES {
            let color = if k % 2 == 0 { tread } else { groove };
            let out = at(k, 1.0, 0.0) + at(k + 1, 1.0, 0.0);
            let edge = half * 0.8;
            self.quad(
                [
                    at(k, r, -edge),
                    at(k + 1, r, -edge),
                    at(k + 1, r, edge),
                    at(k, r, edge),
                ],
                out,
                color,
            );
            for side in [-1.0, 1.0] {
                let rings = [
                    (r, edge),
                    (r * 0.93, half),
                    (r * 0.72, half),
                    (r * 0.7, half * 0.7),
                ];
                for pair in rings.windows(2) {
                    let ((a, y), (b, z)) = (pair[0], pair[1]);
                    let (y, z) = (y * side, z * side);
                    self.quad(
                        [at(k, a, y), at(k + 1, a, y), at(k + 1, b, z), at(k, b, z)],
                        Vec3::Z * side,
                        wall,
                    );
                }
                let (hub, z) = (r * 0.7, half * 0.7 * side);
                self.triangle(
                    [at(k, hub, z), at(k + 1, hub, z), Vec3::Z * z],
                    Vec3::Z * side,
                    rgb(0x8a97a8).to_linear(),
                );
            }
        }
    }
}

fn longest(half: Vec3) -> Vec3 {
    if half.x >= half.y && half.x >= half.z {
        Vec3::X
    } else if half.y >= half.z {
        Vec3::Y
    } else {
        Vec3::Z
    }
}
