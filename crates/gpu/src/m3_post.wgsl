// Model 3: the picture styles' last pass (m3.rs, `Renderer::finish`). The
// picture drawn `k` times as large each way (edge smoothing) is brought
// down to its size, a box of k by k points averaged into each, and the
// glow (bloom, gpu/src/bloom.rs) added over it, as the Model 2 compose
// pass adds it (compose.wgsl).

struct Params {
    // Points a pixel each way, the glow's strength (0: none), and the
    // picture's size in pixels.
    k: f32,
    bloom: f32,
    size: vec2<f32>,
}

@group(0) @binding(0) var<uniform> pr: Params;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var glow: texture_2d<f32>;
@group(0) @binding(3) var glow_sampler: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let k = i32(pr.k);
    let first = vec2<i32>(floor(at.xy)) * k;
    var sum = vec3<f32>(0.0);
    for (var y = 0; y < k; y++) {
        for (var x = 0; x < k; x++) {
            sum += textureLoad(picture, first + vec2<i32>(x, y), 0).rgb;
        }
    }
    var c = sum / f32(k * k);
    if pr.bloom > 0.0 {
        c += pr.bloom * textureSampleLevel(glow, glow_sampler, at.xy / pr.size, 0.0).rgb;
    }
    return vec4<f32>(c, 1.0);
}
