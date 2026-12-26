//! What everything in the building is made of: meshes whose corners point into two small
//! pictures. Across is the color, and down is how much light of the lamps falls on it, which
//! only the second picture shows. A material adds that light when its lamps are on.

use bevy::{
    asset::RenderAssetUsages,
    image::{Image, ImageSampler},
    math::{Vec2, Vec3},
    mesh::{Indices, Mesh, PrimitiveTopology},
    render::render_resource::{Extent3d, TextureFormat},
};

use super::super::light::picture;

/// How many colors there may be, and how many steps of light.
const WIDE: usize = 256;
const STEPS: usize = 64;

/// The colors in use, as 0xRRGGBB, by their place in the pictures.
#[derive(Default)]
pub struct Paints(Vec<u32>);

impl Paints {
    fn slot(&mut self, color: u32) -> f32 {
        let at = self.0.iter().position(|&other| other == color);
        let at = at.unwrap_or_else(|| {
            assert!(self.0.len() < WIDE, "too many colors for the picture");
            self.0.push(color);
            self.0.len() - 1
        });
        (at as f32 + 0.5) / WIDE as f32
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// The picture of the colors, and the one of the light that comes back from them.
    pub fn pictures(&self) -> [Image; 2] {
        let paint = |lit: bool| {
            let mut data = Vec::with_capacity(WIDE * STEPS * 4);
            for step in 0..STEPS {
                let light = step as f32 / (STEPS - 1) as f32;
                for at in 0..WIDE {
                    let color = self.0.get(at).copied().unwrap_or(0xff00ff);
                    let [_, r, g, b] = color.to_be_bytes();
                    for part in [r, g, b] {
                        let part = f32::from(part) / 255.0;
                        let part = if lit {
                            // As the screen encodes it.
                            (part.powf(2.2) * light).powf(1.0 / 2.2)
                        } else {
                            part
                        };
                        data.push((part * 255.0).round() as u8);
                    }
                    data.push(255);
                }
            }
            let size = Extent3d {
                width: WIDE as u32,
                height: STEPS as u32,
                depth_or_array_layers: 1,
            };
            let mut image = picture(data, size, TextureFormat::Rgba8UnormSrgb, 1);
            // Corners point at the middle of a color, and a blend would let in the ones beside it.
            image.sampler = ImageSampler::nearest();
            image
        };
        [paint(false), paint(true)]
    }
}

/// A mesh in the making.
pub struct Skin<'a> {
    paints: &'a mut Paints,
    points: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    spots: Vec<[f32; 2]>,
    indices: Vec<u32>,
    /// Where lamps hang, and how strong they are. `glow` is the light that is everywhere.
    pub lamps: Vec<(Vec3, f32)>,
    pub glow: f32,
    /// Everything is mirrored, for a room on the left.
    pub mirror: bool,
    /// Added to all that is drawn.
    pub at: Vec3,
}

impl<'a> Skin<'a> {
    pub fn new(paints: &'a mut Paints) -> Self {
        Self {
            paints,
            points: Vec::new(),
            normals: Vec::new(),
            spots: Vec::new(),
            indices: Vec::new(),
            lamps: Vec::new(),
            glow: 0.0,
            mirror: false,
            at: Vec3::ZERO,
        }
    }

    pub fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.spots)
        .with_inserted_indices(Indices::U32(self.indices))
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// How much light of the lamps a place that faces `normal` gets, up to 1.
    fn light(&self, at: Vec3, normal: Vec3) -> f32 {
        let lamps = self.lamps.iter().map(|&(lamp, power)| {
            let to = lamp - at;
            let far = to.length().max(0.05);
            let faces = (normal.dot(to) / far * 0.75 + 0.25).max(0.0);
            power * faces / (1.0 + far * far * 0.42)
        });
        (self.glow + lamps.sum::<f32>()).min(0.92)
    }

    fn corner(&mut self, at: Vec3, normal: Vec3, slot: f32, light: Option<f32>) {
        let light = light.unwrap_or_else(|| self.light(at, normal));
        let (mut at, mut normal) = (at + self.at, normal);
        if self.mirror {
            (at.x, normal.x) = (-at.x, -normal.x);
        }
        self.points.push(at.to_array());
        self.normals.push(normal.to_array());
        let down = (0.5 + light.clamp(0.0, 1.0) * (STEPS - 1) as f32) / STEPS as f32;
        self.spots.push([slot, down]);
    }

    /// A flat piece with these corners, one after the other, that faces `out`.
    pub fn face(&mut self, corners: [Vec3; 4], out: Vec3, color: u32) {
        self.lit(corners, out, color, None);
    }

    /// The same with a light of its own.
    pub fn lit(&mut self, corners: [Vec3; 4], out: Vec3, color: u32, light: Option<f32>) {
        let [a, b, c, d] = corners;
        let normal = (c - a).cross(d - b).normalize_or(out);
        let back = normal.dot(out) < 0.0;
        let normal = if back { -normal } else { normal };
        let slot = self.paints.slot(color);
        let k = self.points.len() as u32;
        for corner in corners {
            self.corner(corner, normal, slot, light);
        }
        // Mirrored, the same corners go around the other way.
        let order = if back != self.mirror {
            [0, 2, 1, 0, 3, 2]
        } else {
            [0, 1, 2, 0, 2, 3]
        };
        self.indices.extend(order.map(|i| k + i));
    }

    /// A rectangle by its middle and half edges, cut into `cuts` pieces each way so that light
    /// can fade across it.
    pub fn sheet(&mut self, at: Vec3, u: Vec3, v: Vec3, cuts: [usize; 2], color: u32) {
        let out = u.cross(v).normalize_or(Vec3::Y);
        let [m, n] = cuts;
        for i in 0..m {
            for j in 0..n {
                let share = |k: usize, count: usize| k as f32 / count as f32 * 2.0 - 1.0;
                let spot = |i: usize, j: usize| at + u * share(i, m) + v * share(j, n);
                self.face(
                    [
                        spot(i, j),
                        spot(i + 1, j),
                        spot(i + 1, j + 1),
                        spot(i, j + 1),
                    ],
                    out,
                    color,
                );
            }
        }
    }

    /// A box by its middle and half its size.
    pub fn block(&mut self, at: Vec3, half: Vec3, color: u32) {
        self.brick(
            at,
            [Vec3::X * half.x, Vec3::Y * half.y, Vec3::Z * half.z],
            color,
            None,
        );
    }

    /// One that shines.
    pub fn lamp(&mut self, at: Vec3, half: Vec3, color: u32) {
        self.brick(
            at,
            [Vec3::X * half.x, Vec3::Y * half.y, Vec3::Z * half.z],
            color,
            Some(1.0),
        );
    }

    pub fn brick(&mut self, at: Vec3, [x, y, z]: [Vec3; 3], color: u32, light: Option<f32>) {
        for (a, b, c) in [(x, y, z), (y, z, x), (z, x, y)] {
            for out in [c, -c] {
                let at = at + out;
                self.lit(
                    [at - a - b, at + a - b, at + a + b, at - a + b],
                    out,
                    color,
                    light,
                );
            }
        }
    }

    /// Rounded pieces along a line of rings, each with its middle, its two half axes and which
    /// ones are closed with a cap. `ring` gives the middle and the axes.
    pub fn loft(&mut self, rings: &[(Vec3, Vec3, Vec3)], sides: usize, color: u32, light: f32) {
        let slot = self.paints.slot(color);
        let start = self.points.len() as u32;
        let count = rings.len();
        for (k, &(at, u, v)) in rings.iter().enumerate() {
            // Which way the surface leans, from the rings before and after.
            let (a, b) = (rings[k.saturating_sub(1)], rings[(k + 1).min(count - 1)]);
            let along = b.0 - a.0;
            let grows = b.1.length() - a.1.length();
            for side in 0..sides {
                let turn = side as f32 / sides as f32 * std::f32::consts::TAU;
                let way = Vec2::from_angle(turn + std::f32::consts::FRAC_PI_4);
                let out = u * way.x + v * way.y;
                let flat = (u.normalize_or_zero() * way.x + v.normalize_or_zero() * way.y)
                    .normalize_or(Vec3::Y);
                let long = along.length().max(1e-3);
                let normal = (flat - along / long * (grows / long)).normalize_or(flat);
                self.corner(at + out, normal, slot, Some(light));
            }
        }
        let axis = rings[0]
            .1
            .cross(rings[0].2)
            .dot(rings[count - 1].0 - rings[0].0);
        let flip = axis < 0.0;
        let sides = sides as u32;
        for ring in 0..count as u32 - 1 {
            for side in 0..sides {
                let next = (side + 1) % sides;
                let [a, b] = [start + ring * sides + side, start + ring * sides + next];
                let [c, d] = [b + sides, a + sides];
                if flip {
                    self.indices.extend([a, c, b, a, d, c]);
                } else {
                    self.indices.extend([a, b, c, a, c, d]);
                }
            }
        }
        // The ends.
        let last = start + (count as u32 - 1) * sides;
        for side in 1..sides - 1 {
            if flip {
                self.indices.extend([start, start + side, start + side + 1]);
                self.indices.extend([last, last + side + 1, last + side]);
            } else {
                self.indices.extend([start, start + side + 1, start + side]);
                self.indices.extend([last, last + side, last + side + 1]);
            }
        }
    }

    /// A round bar from `a` to `b`.
    pub fn rod(&mut self, a: Vec3, b: Vec3, radius: f32, sides: usize, color: u32) {
        self.taper(a, b, [radius; 2], sides, color);
    }

    pub fn taper(&mut self, a: Vec3, b: Vec3, radii: [f32; 2], sides: usize, color: u32) {
        let axis = (b - a).normalize_or(Vec3::Y);
        let (u, v) = axis.any_orthonormal_pair();
        let light = self.light((a + b) / 2.0, Vec3::Y);
        let rings = [
            (a, u * radii[0], v * radii[0]),
            (b, u * radii[1], v * radii[1]),
        ];
        self.loft(&rings, sides, color, light);
    }

    /// Something round and soft, such as the crown of a tree or a head.
    pub fn blob(
        &mut self,
        at: Vec3,
        half: Vec3,
        rows: usize,
        sides: usize,
        color: u32,
        light: f32,
    ) {
        let rings: Vec<_> = (0..=rows)
            .map(|k| {
                let up = k as f32 / rows as f32 * std::f32::consts::PI;
                let wide = up.sin().max(0.12);
                (
                    at - Vec3::Y * up.cos() * half.y,
                    Vec3::Z * half.z * wide,
                    Vec3::X * half.x * wide,
                )
            })
            .collect();
        self.loft(&rings, sides, color, light);
    }

    /// A number or the letter of a car that shines on a wall, by its middle and height. The wall faces the viewer if
    /// `way` is 1, and away if it is -1.
    pub fn number(&mut self, text: &str, at: Vec3, high: f32, color: u32, way: f32) {
        let wide = high * 0.55;
        let step = wide * 1.75;
        let first = -(text.len() as f32 - 1.0) / 2.0 * step;
        for (k, letter) in text.chars().enumerate() {
            let middle = at + Vec3::X * (first + k as f32 * step) * way;
            let strokes = strokes(letter);
            let bar = high * 0.085;
            for (stroke, &(x, y, upright)) in SEGMENTS.iter().enumerate() {
                if strokes >> stroke & 1 == 0 {
                    continue;
                }
                let middle = middle + Vec3::new(x * wide / 2.0 * way, y * high / 2.0, 0.0);
                let half = if upright {
                    Vec2::new(bar, high / 4.0 + bar * 0.6)
                } else {
                    Vec2::new(wide / 2.0 + bar * 0.6, bar)
                };
                let (u, v) = (Vec3::X * half.x, Vec3::Y * half.y);
                self.lit(
                    [
                        middle - u - v,
                        middle + u - v,
                        middle + u + v,
                        middle - u + v,
                    ],
                    Vec3::Z * way,
                    color,
                    Some(1.0),
                );
            }
        }
    }
}

/// The strokes of a digit or a letter: the middle of each, and whether it stands upright.
const SEGMENTS: [(f32, f32, bool); 7] = [
    (0.0, 1.0, false),
    (1.0, 0.5, true),
    (1.0, -0.5, true),
    (0.0, -1.0, false),
    (-1.0, -0.5, true),
    (-1.0, 0.5, true),
    (0.0, 0.0, false),
];

fn strokes(letter: char) -> u8 {
    match letter {
        '0' => 0b011_1111,
        '1' => 0b000_0110,
        '2' => 0b101_1011,
        '3' => 0b100_1111,
        '4' => 0b110_0110,
        '5' => 0b110_1101,
        '6' => 0b111_1101,
        '7' => 0b000_0111,
        '8' => 0b111_1111,
        '9' => 0b110_1111,
        'A' => 0b111_0111,
        'B' => 0b111_1100,
        'C' => 0b011_1001,
        'D' => 0b101_1110,
        'E' => 0b111_1001,
        'F' => 0b111_0001,
        'L' => 0b011_1000,
        _ => 0,
    }
}
