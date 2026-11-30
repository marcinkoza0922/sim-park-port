// Presents an 8-bit indexed framebuffer: looks each pixel's index up in a 256-entry palette,
// with integer scaling and a letterbox border. Must match `convert::render` pixel for pixel.

struct View {
    // xy: target position of the image's top-left corner; zw: framebuffer size.
    placement: vec4<i32>,
    // x: integer scale (>= 1); yzw: unused.
    scale: vec4<i32>,
    // Border colour, RGBA in 0..1.
    border: vec4<f32>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var indices: texture_2d<u32>;
@group(0) @binding(2) var palette: texture_2d<f32>;

// One triangle covering the whole target.
@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    // Fragment positions are pixel centres (x + 0.5), so floor gives the target pixel.
    let rel = vec2<i32>(floor(pos.xy)) - view.placement.xy;
    if any(rel < vec2<i32>(0)) {
        return view.border;
    }
    let src = rel / vec2<i32>(view.scale.x);
    if any(src >= view.placement.zw) {
        return view.border;
    }
    let index = textureLoad(indices, src, 0).r;
    return textureLoad(palette, vec2<i32>(i32(index), 0), 0);
}
