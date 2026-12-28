// Added for gpui-android-game-physics-lab; not part of the upstream crate.
@group(0) @binding(0) var<uniform> globals: GlobalParams;
@group(0) @binding(1) var<uniform> gamma_params: GammaParams;

fn global_viewport_size() -> vec2<f32> {
    return globals.viewport_size;
}

fn global_premultiplied_alpha() -> u32 {
    return globals.premultiplied_alpha;
}

fn gamma_ratios() -> vec4<f32> {
    return gamma_params.gamma_ratios;
}

fn gamma_grayscale_enhanced_contrast() -> f32 {
    return gamma_params.grayscale_enhanced_contrast;
}
