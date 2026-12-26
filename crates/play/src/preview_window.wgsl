// The launcher's preview window while the preview is on its way: one pass over
// the window's rectangle, from the poster (without and with its title) and the
// preview's picture. The clocks are Rust's (`preview_window.rs`); here each
// look has one function that draws from them. Colours are display values.

struct Params {
    // The window in pixels.
    size: vec2f,
    // Pixels per design pixel (the launcher window 720 high).
    scale: f32,
    // Seconds of loading, the ripple's strength and how far the picture is in.
    t: f32,
    amp: f32,
    arrival: f32,
    // Which look's function draws: 0 the mesh, 1 the rings.
    look: f32,
    // 1: the title stands over it all.
    titled: f32,
    // The picture's part of its texture (x, y, width, height).
    part: vec4f,
    ground: vec4f,
    ink: vec4f,
    over_poster: vec4f,
    crest: vec4f,
}

@group(0) @binding(0) var<uniform> pr: Params;
@group(0) @binding(1) var smooth_: sampler;
@group(0) @binding(2) var poster: texture_2d<f32>;
@group(0) @binding(3) var lettered: texture_2d<f32>;
@group(0) @binding(4) var picture: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32((i << 1u) & 2u) * 2.0 - 1.0, 1.0 - f32(i & 2u) * 2.0, 0.0, 1.0);
}

// The poster stands whole in the middle, 2:3 at the window's height.
fn poster_left() -> f32 {
    return floor((pr.size.x - pr.size.y * 2.0 / 3.0) * 0.5);
}

fn on_poster(x: f32) -> bool {
    return x >= poster_left() && x < poster_left() + pr.size.y * 2.0 / 3.0;
}

fn poster_uv(at: vec2f) -> vec2f {
    return vec2f((at.x - poster_left()) / (pr.size.y * 2.0 / 3.0), at.y / pr.size.y);
}

fn live(at: vec2f) -> vec3f {
    return textureSampleLevel(picture, smooth_, pr.part.xy + at / pr.size * pr.part.zw, 0.0).rgb;
}

fn under(at: vec2f, dim: f32) -> vec3f {
    if on_poster(at.x) {
        return textureSampleLevel(poster, smooth_, poster_uv(at), 0.0).rgb * dim;
    }
    return pr.ground.rgb;
}

fn eased(e: f32) -> f32 {
    return e * e * (3.0 - 2.0 * e);
}

// How far the arrival has come at `far` (0 the middle, 1 a corner): the
// middle first, the edge up to 0.4 later.
fn come(far: f32) -> f32 {
    return clamp(pr.arrival * 1.4 - far * 0.4, 0.0, 1.0);
}

// The rings that pass outwards: 96 px apart, 0.625 a second.
fn ring(from_middle: f32) -> f32 {
    return sin(6.2831853 * (from_middle / 96.0 - pr.t * 0.625));
}

// Print: a 45 degree screen of dots fixed to the window, swelling in rings;
// each dot then opens onto the picture until the holes join.
fn rings(at: vec2f) -> vec3f {
    let step_ = max(5.0, round(8.0 * pr.scale));
    let turn = mat2x2f(0.70710678, 0.70710678, -0.70710678, 0.70710678);
    let g = turn * at / step_;
    let id = floor(g) + 0.5;
    let centre = transpose(turn) * (id * step_);
    let d = length((g - id) * step_);
    let q = (centre - pr.size * 0.5) / pr.scale;
    let m = ring(length(q));
    let over = on_poster(centre.x);
    var tone = select(0.16, 0.20, over) + pr.amp * 0.13 * m;
    var ink = pr.over_poster.rgb;
    if !over {
        // (The second ink comes in with the ripple, so a quick preview
        // shows no coloured rings.)
        ink = mix(pr.ink.rgb, pr.crest.rgb, smoothstep(0.35, 0.9, m) * clamp(pr.amp * 16.0, 0.0, 1.0));
    }
    let e = come(length(q) / (0.5 * length(pr.size) / pr.scale));
    ink = mix(ink, live(at), smoothstep(0.0, 0.3, e));
    tone = mix(tone, 1.7, eased(e));
    let r = step_ * 0.5 * sqrt(clamp(tone, 0.0, 2.0)) * 1.13;
    return mix(under(at, 1.0), ink, clamp(r - d + 0.5, 0.0, 1.0) * step(0.02, tone));
}

// Neon: a wire mesh in the game's colour, the rings passing through it as
// light; each square then opens from its centre onto the picture.
fn mesh(at: vec2f) -> vec3f {
    let pitch = max(8.0, floor(24.0 * pr.scale + 0.5));
    let width = 1.2 * pr.scale;
    let g = (at - pr.size * 0.5) / pitch;
    let id = floor(g) + 0.5;
    let f = abs(g - id);
    let across = max(f.x, f.y);
    let line = 1.0 - clamp((0.5 - across) * pitch - width * 0.5 + 0.5, 0.0, 1.0);
    let m = 0.5 + 0.5 * ring(length(at - pr.size * 0.5) / pr.scale);
    var c = under(at, 0.5) + pr.ink.rgb * line * (0.30 + 0.45 * pr.amp * m);
    let open = eased(come(length(id * pitch / pr.scale) / (0.5 * length(pr.size) / pr.scale)));
    if open > 0.001 {
        let inside = (0.5 * open - across) * pitch;
        var hole = clamp(inside + 0.5, 0.0, 1.0);
        if open >= 1.0 {
            hole = 1.0;
        }
        let rim = 1.0 - clamp(abs(inside) - width * 0.5 + 0.5, 0.0, 1.0);
        c = mix(c, live(at), hole) + pr.ink.rgb * rim * (1.0 - open) * 0.8;
    }
    return c;
}

@fragment
fn fs(@builtin(position) frag: vec4f) -> @location(0) vec4f {
    let at = frag.xy;
    var c: vec3f;
    if pr.look > 0.5 {
        c = rings(at);
    } else {
        c = mesh(at);
    }
    // The title over it all, clean: what the lettered poster adds to the
    // poster.
    if pr.titled > 0.5 && on_poster(at.x) {
        let uv = poster_uv(at);
        let titled = textureSampleLevel(lettered, smooth_, uv, 0.0).rgb;
        let without = textureSampleLevel(poster, smooth_, uv, 0.0).rgb;
        let diff = abs(titled - without);
        c = mix(c, titled, smoothstep(0.02, 0.12, max(diff.r, max(diff.g, diff.b))));
    }
    return vec4f(clamp(c, vec3f(0.0), vec3f(1.0)), 1.0);
}
