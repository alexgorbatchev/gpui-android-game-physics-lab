//! Filter a lighting environment once, when a scene first needs it.

use std::f32::consts::TAU;

use bevy::{
    asset::RenderAssetUsages,
    image::{Image, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    math::{Quat, Vec2, Vec3},
    render::render_resource::{
        Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
    },
};
use half::f16;

/// How many texels a side of the sharpest reflection has.
const SIZE: usize = 64;

/// The direction of a texel. The shader turns z around, for cubes are left-handed.
fn direction(side: usize, x: usize, y: usize, size: usize) -> Vec3 {
    let share = |k: usize| (k as f32 + 0.5) / size as f32 * 2.0 - 1.0;
    let (u, v) = (share(x), share(y));
    let at = match side {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    };
    (at * Vec3::new(1.0, 1.0, -1.0)).normalize()
}

/// The `k`th of `count` points spread evenly over a unit square.
fn even(k: usize, count: usize) -> Vec2 {
    let mirrored = (k as u32).reverse_bits() as f32 / 4_294_967_296.0;
    Vec2::new((k as f32 + 0.5) / count as f32, mirrored)
}

/// The reflection from a surface of the given roughness facing `way`.
fn mirrored(way: Vec3, rough: f32, glow: fn(Vec3) -> Vec3) -> Vec3 {
    if rough == 0.0 {
        return glow(way);
    }
    const COUNT: usize = 96;
    let turn = Quat::from_rotation_arc(Vec3::Z, way);
    let wide = (rough * rough).powi(2);
    let (mut light, mut whole) = (Vec3::ZERO, 0.0);
    for k in 0..COUNT {
        let at = even(k, COUNT);
        let up = ((1.0 - at.y) / (1.0 + (wide - 1.0) * at.y)).sqrt();
        let out = Vec2::from_angle(at.x * TAU) * (1.0 - up * up).max(0.0).sqrt();
        let half = turn * out.extend(up);
        let from = half * 2.0 * way.dot(half) - way;
        let share = from.dot(way);
        if share > 0.0 {
            light += glow(from) * share;
            whole += share;
        }
    }
    light / whole.max(1e-4)
}

/// What lights a surface without shine that faces `way`.
fn spread(way: Vec3, glow: fn(Vec3) -> Vec3) -> Vec3 {
    const COUNT: usize = 512;
    let turn = Quat::from_rotation_arc(Vec3::Z, way);
    let all = (0..COUNT).map(|k| {
        let at = even(k, COUNT);
        let out = Vec2::from_angle(at.x * TAU) * at.y.sqrt();
        glow(turn * out.extend((1.0 - at.y).sqrt()))
    });
    all.sum::<Vec3>() / COUNT as f32
}

/// Two cubemaps, one for the light on dull surfaces and one for what shiny ones reflect.
pub(super) fn maps(diffuse: fn(Vec3) -> Vec3, specular: fn(Vec3) -> Vec3) -> [Image; 2] {
    let cube = |size: usize, levels: u32, light: &dyn Fn(Vec3, f32) -> Vec3| {
        let mut data = Vec::new();
        for side in 0..6 {
            for level in 0..levels {
                let size = size >> level;
                let rough = level as f32 / (levels - 1).max(1) as f32;
                for k in 0..size * size {
                    let light = light(direction(side, k % size, k / size, size), rough);
                    for part in light.extend(1.0).to_array() {
                        data.extend(f16::from_f32(part).to_le_bytes());
                    }
                }
            }
        }
        let extent = Extent3d {
            width: size as u32,
            height: size as u32,
            depth_or_array_layers: 6,
        };
        let mut image = picture(data, extent, TextureFormat::Rgba16Float, levels);
        image.texture_view_descriptor = Some(TextureViewDescriptor {
            dimension: Some(TextureViewDimension::Cube),
            ..Default::default()
        });
        image
    };
    [
        cube(8, 1, &|way, _| spread(way, diffuse)),
        cube(SIZE, SIZE.ilog2() + 1, &|way, rough| {
            mirrored(way, rough, specular)
        }),
    ]
}

/// An image with all of its smaller versions in `data`.
pub(super) fn picture(data: Vec<u8>, size: Extent3d, format: TextureFormat, levels: u32) -> Image {
    let mut image = Image::new_uninit(
        size,
        TextureDimension::D2,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 4,
        ..Default::default()
    });
    image
}
