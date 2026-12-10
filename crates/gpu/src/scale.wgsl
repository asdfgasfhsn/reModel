// The 3D layer drawn smaller than the output, scaled up to it
// (`Quality::render`): smoothly (bilinear) for a share of the screen, or
// "sharp bilinear" for the board's own lines. Sharp bilinear is what
// enlarging each pixel by the whole number `k` and then scaling that down
// smoothly would give: a pixel is flat across its middle and blends with
// its neighbour only across a band 1/k of a pixel wide at its edge, so
// pixels look square and sharp, with only a thin soft edge where they do
// not fit the screen's grid.

struct Params {
    // The drawn picture's size, and the output's.
    src: vec2f,
    out: vec2f,
    // The whole-number enlargement (0: plain bilinear).
    k: f32,
    pad0: f32,
    pad1: vec2f,
}

@group(0) @binding(0) var<uniform> pr: Params;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4f(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) frag: vec4f) -> @location(0) vec4f {
    var t = frag.xy / pr.out * pr.src;
    if pr.k >= 1.0 {
        let c = fract(t) - 0.5;
        let r = vec2f(0.5 - 0.5 / pr.k);
        t = floor(t) + (c - clamp(c, -r, r)) * pr.k + 0.5;
    }
    return textureSampleLevel(src, smp, t / pr.src, 0.0);
}
