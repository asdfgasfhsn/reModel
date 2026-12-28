// The small copy of the Channels preview its light is made from (glow.rs):
// each cell the average of its part of the picture, eased towards it from
// the frame before and change-capped, as the surround's copy is
// (surround.wgsl fs_down), so the light never strobes.

struct Params {
    // The picture in the texture: x, y, width, height, as fractions.
    pic: vec4f,
    // Easing, per-channel cap, snap (1: take the picture at once).
    ease: vec4f,
}

@group(0) @binding(0) var<uniform> pr: Params;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var picture: texture_2d<f32>;
@group(0) @binding(3) var before: texture_2d<f32>;

const CELLS: vec2f = vec2f(16.0, 12.0);

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4f(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) fp: vec4f) -> @location(0) vec4f {
    let cell = vec2i(fp.xy);
    var sum = vec3f(0.0);
    for (var j = 0; j < 6; j++) {
        for (var i = 0; i < 6; i++) {
            // (Taken from twice the cell, so the cells run into each other: a
            // hard-edged bar at the picture's foot lights softly.)
            let spread = ((vec2f(f32(i), f32(j)) + 0.5) / 6.0 - 0.5) * 2.0;
            let at = clamp((vec2f(cell) + 0.5 + spread) / CELLS, vec2f(0.0), vec2f(1.0));
            sum += textureSampleLevel(picture, smp, pr.pic.xy + at * pr.pic.zw, 0.0).rgb;
        }
    }
    let target_c = sum / 36.0;
    let prev = textureLoad(before, cell, 0).rgb;
    let step_c = clamp((target_c - prev) * pr.ease.x, vec3f(-pr.ease.y), vec3f(pr.ease.y));
    return vec4f(select(prev + step_c, target_c, pr.ease.z > 0.5), 1.0);
}
