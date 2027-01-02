// Model 3: one of the 2D device's layers over the whole picture.

struct Frame {
    size: vec2<f32>,
    scale: f32,
    // How many points the picture goes on beyond the layer, each side.
    more: f32,
    // w: the layer is behind and the picture's alpha leaves it out (the
    // Comic look's ink pass, `m3.wgsl`).
    toon: vec4<f32>,
}
@group(0) @binding(0) var<uniform> frame: Frame;
// A 2D layer over the whole picture: a triangle that covers it.
@group(0) @binding(1) var layer: texture_2d<f32>;

@vertex
fn vs_layer(@builtin(vertex_index) n: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(i32(n & 1u) * 4 - 1), f32(i32(n >> 1u) * 4 - 1), 0.0, 1.0);
}

@fragment
fn fs_layer(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(at.xy / frame.scale)) - vec2<i32>(i32(frame.more), 0);
    let size = vec2<i32>(textureDimensions(layer));
    if p.x < 0 || p.x >= size.x || p.y >= size.y {
        discard;
    }
    let c = textureLoad(layer, p, 0);
    if c.a == 0.0 {
        discard;
    }
    // In front, the alpha is how much of the point covers what is under
    // it (`model3::tiles`' writing sliding across, faded out at the
    // screen's sides; else 1): the pipeline in front mixes by it.
    return vec4<f32>(c.rgb, select(c.a, 0.0, frame.toon.w > 0.0));
}
