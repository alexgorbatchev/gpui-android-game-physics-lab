// Added for gpui-android-game-physics-lab; not part of the upstream crate.
// Adreno 5xx Vulkan drivers can read uniform buffers as zeros in GPUI's pass;
// a 3x1 Rgba32Uint texture holds GlobalParams (texel 0) and GammaParams (texels 1..2).
@group(0) @binding(0) var t_globals: texture_2d<u32>;

fn global_viewport_size() -> vec2<f32> {
    let texel = textureLoad(t_globals, vec2<i32>(0, 0), 0);
    return vec2<f32>(bitcast<f32>(texel.x), bitcast<f32>(texel.y));
}

fn global_premultiplied_alpha() -> u32 {
    return textureLoad(t_globals, vec2<i32>(0, 0), 0).z;
}

fn gamma_ratios() -> vec4<f32> {
    let texel = textureLoad(t_globals, vec2<i32>(1, 0), 0);
    return vec4<f32>(
        bitcast<f32>(texel.x),
        bitcast<f32>(texel.y),
        bitcast<f32>(texel.z),
        bitcast<f32>(texel.w),
    );
}

fn gamma_grayscale_enhanced_contrast() -> f32 {
    return bitcast<f32>(textureLoad(t_globals, vec2<i32>(2, 0), 0).x);
}
