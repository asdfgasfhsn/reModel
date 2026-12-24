// The surround pass (surround.rs, surround_gpu.rs): what is drawn round the
// game's picture, after the picture is composed and before the menu.
//
// Two passes over a small copy of the picture:
//   fs_down  averages the picture's copy into 64 x 48 cells and eases them
//            towards it from the frame before, change-capped (the flash
//            limit: the spill never strobes, whatever the game draws);
//   fs_main  draws outside the picture's rectangle (and a thin band just
//            inside it, for the glass): the spill (each edge row carried
//            outwards, or the whole picture as ambient light), speed streaks
//            (procedural, from the time and one rate), then the frame's art
//            (surround_frame.wgsl: drawn here from its sources) over it all, then the sidecar's images over the art (lit with it), then the lamps as light. The host scissors the
//            draw to those borders (surround_gpu.rs), so the picture's
//            middle never runs it.
// Colours are display values (the surface isn't sRGB), blended premultiplied.

const MAX_LAMPS: u32 = 32u;

struct Params {
    // Target size in pixels.
    size: vec2f,
    // The picture's rectangle: x, y, width, height in pixels.
    pic: vec4f,
    // The streaks' phase (seconds, each at its draw's rate), streaks' rate, the spill's brightness, flags (bit 0
    // rows, bit 1 ambient, bit 2 streaks, bit 3 a frame, bit 4 the
    // built-in strips' art (instead, in tex_b), bit 5 lighting on, bit 6 a
    // gloss mask).
    misc: vec4f,
    // Easing, per-channel cap, snap (1: take the picture at once), lamps.
    ease: vec4f,
    // Each lamp's rectangle in pixels, and its colour with its value.
    lamp_rect: array<vec4f, 32>,
    lamp_col: array<vec4f, 32>,
    // Lighting (surround_light.wgsl): glow, reflection, glare and room light
    // strengths; the screen shadow's, the width of the dark fill on each
    // side of the frame (0: none) and the wall glow's strength; the built-in
    // strips' rectangle.
    lit: vec4f,
    lit2: vec4f,
    strip: vec4f,
    // x: how far each panel of the strips' art moves out from the 4:3 place
    // (bezel::shift; 0 for a 4:3 picture); y: how many images.
    strip2: vec4f,
    // The sidecar's images (surround_frame.wgsl): each one's rectangle in
    // pixels, where it is in the atlas (texels), and its opacity.
    img_rect: array<vec4f, 16>,
    img_src: array<vec4f, 16>,
    img_val: array<vec4f, 4>,
    // Each image's window pixel -> atlas texel map (x: a + b * pixel; y likewise), which wing
    // it is on (0 art, 1 left, 2 right: its outer part fades), and each lamp's columns.
    img_map: array<vec4f, 16>,
    img_side: array<vec4f, 4>,
    lamp_clip: array<vec4f, 32>,
    // Where each image's four strips are in the bake (surround_frame.wgsl, `strip_org`).
    img_bake: array<vec4f, 64>,
    // The screen filter's tube (curve.wgsl): curve, corner; curve 0: flat.
    tube: vec4f,
}

@group(0) @binding(0) var<uniform> pr: Params;
@group(0) @binding(1) var smp: sampler;
// The picture's copy (full size) for fs_down; the small copy for fs_main.
@group(0) @binding(2) var tex_a: texture_2d<f32>;
// The small copy before, for fs_down; the built-in strips' art for fs_main.
@group(0) @binding(3) var tex_b: texture_2d<f32>;
// The player's frame (surround_frame.wgsl): the art, its gloss mask (red: the
// mask's luma times the art's alpha, green: that alpha), the two wings and the
// marquee, as loaded; the layout for this window; and what is baked from them
// for this window's size (the bezel, premultiplied, and the gloss).
@group(0) @binding(5) var t_art: texture_2d<f32>;
@group(0) @binding(6) var t_gloss: texture_2d<f32>;
@group(0) @binding(7) var t_wl: texture_2d<f32>;
@group(0) @binding(8) var t_wr: texture_2d<f32>;
@group(0) @binding(9) var t_mq: texture_2d<f32>;
@group(0) @binding(10) var<storage, read> fp: FrameP;
@group(0) @binding(11) var t_cache: texture_2d<f32>;
@group(0) @binding(12) var t_cgloss: texture_2d<f32>;
// The sidecar's images, packed (surround_frame.wgsl, `images_over`).
@group(0) @binding(13) var t_img: texture_2d<f32>;
// The images at their window sizes, baked from t_img (`fs_bake_images`).
@group(0) @binding(14) var t_ibake: texture_2d<f32>;

const CELLS: vec2f = vec2f(64.0, 48.0);

fn tri(i: u32) -> vec4f {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4f(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return tri(i);
}

// The main pass's vertex stage also reads what is the same all over the
// target, once: the picture's mean colour (surround_light.wgsl).
struct MainIn {
    @builtin(position) pos: vec4f,
    @location(0) @interpolate(flat) mean: vec3f,
}

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> MainIn {
    var o: MainIn;
    o.pos = tri(i);
    o.mean = vec3f(0.0);
    if ((u32(pr.misc.w) & 32u) != 0u) {
        o.mean = picture_mean();
    }
    return o;
}

// ---- the small copy ------------------------------------------------------

@fragment
fn fs_down(@builtin(position) fp: vec4f) -> @location(0) vec4f {
    let cell = vec2i(fp.xy);
    var sum = vec3f(0.0);
    // 6 x 6 bilinear taps over the cell: the cell's average, wide enough
    // that a fine picture does not shimmer through.
    for (var j = 0; j < 6; j++) {
        for (var i = 0; i < 6; i++) {
            var uv = (vec2f(cell) + (vec2f(f32(i), f32(j)) + 0.5) / 6.0) / CELLS;
            // Past the curved picture is the filter's black: the light is
            // from the picture beside it.
            if (pr.tube.x > 0.0) {
                uv = crt_nearest(uv, pr.pic.zw, pr.tube.x, pr.tube.y);
            }
            sum += textureSampleLevel(tex_a, smp, uv, 0.0).rgb;
        }
    }
    let target_c = sum / 36.0;
    let prev = textureLoad(tex_b, cell, 0).rgb;
    let step_c = clamp((target_c - prev) * pr.ease.x, vec3f(-pr.ease.y), vec3f(pr.ease.y));
    let eased = select(prev + step_c, target_c, pr.ease.z > 0.5);
    return vec4f(eased, 1.0);
}

// ---- the spill -----------------------------------------------------------

fn small(uv: vec2f) -> vec3f {
    // Keep to the cell centres: no wrap, no black edge.
    let e = 0.5 / CELLS;
    return textureSampleLevel(tex_a, smp, clamp(uv, e, vec2f(1.0) - e), 0.0).rgb;
}

// A disc of taps round `uv` (picture units), radius `r` of the picture's height.
fn blur(uv: vec2f, r: f32) -> vec3f {
    let aspect = pr.pic.z / max(pr.pic.w, 1.0);
    var sum = small(uv) * 1.5;
    var wsum = 1.5;
    for (var k = 0; k < 11; k++) {
        let a = f32(k) * 2.399963;
        let d = sqrt((f32(k) + 0.5) / 11.0) * r;
        let o = vec2f(cos(a) / aspect, sin(a)) * d;
        sum += small(uv + o);
        wsum += 1.0;
    }
    return sum / wsum;
}

fn hash(n: f32) -> f32 {
    return fract(sin(n * 12.9898) * 43758.5453);
}

fn spill(p: vec2f, flags: u32) -> vec3f {
    let lo = pr.pic.xy;
    let hi = pr.pic.xy + pr.pic.zw;
    let c = clamp(p, lo, hi);
    let dist = length(p - c) / max(pr.pic.w, 1.0);          // picture heights from the edge
    let uv = (c - lo) / max(pr.pic.zw, vec2f(1.0));
    var col = vec3f(0.0);
    if ((flags & 1u) != 0u) {
        // Rows: the edge carried outwards; the blur widens and the light falls with distance.
        let r = 0.012 + 0.22 * dist;
        col = max(col, blur(uv, r) * (1.0 * exp(-dist * 1.8)));
    }
    if ((flags & 2u) != 0u) {
        // Ambient: the picture as light on a wall.
        let local = blur(uv, 0.30);
        let mean = (small(vec2f(0.2, 0.3)) + small(vec2f(0.8, 0.3)) + small(vec2f(0.5, 0.5))
                  + small(vec2f(0.2, 0.75)) + small(vec2f(0.8, 0.75))) / 5.0;
        let lit = mix(local, mean, 0.35);
        col = max(col, lit * (0.8 / (1.0 + pow(dist / 0.5, 2.0))));
    }
    return col * pr.misc.z;
}

// ---- speed streaks -------------------------------------------------------

fn streaks(p: vec2f, rate: f32, t: f32) -> vec3f {
    let centre = pr.pic.xy + pr.pic.zw * 0.5;
    let v = p - centre;
    let rho = length(v) / (max(pr.pic.w, 1.0) * 0.5);      // half-picture heights from the middle
    let n = 64.0;
    let a = (atan2(v.y, v.x) / 6.2831853 + 0.5) * n;
    var lit = 0.0;
    for (var k = 0; k < 2; k++) {
        let aa = a + f32(k) * 0.5;
        let id = floor(aa);
        let f = fract(aa) - 0.5;
        let h = hash(id * 1.37 + f32(k) * 17.0);
        let h2 = hash(id * 2.11 + 3.0 + f32(k));
        let h3 = hash(id * 0.73 + 9.0);
        // Where along the ray this streak's head is, and how long it trails.
        let s = fract(h + t * (0.25 + 0.75 * h2));
        let head = 0.9 + 3.6 * pow(s, 1.7);
        let len = (0.12 + 0.9 * rate) * (0.4 + 0.35 * head);
        let along = head - rho;
        let width = (0.8 + 0.001 * rho * pr.pic.w) / (6.2831853 * max(rho, 0.2) * max(pr.pic.w, 1.0) * 0.5 / n);
        let lateral = 1.0 - smoothstep(0.0, width, abs(f));
        let trail = pow(clamp(1.0 - along / len, 0.0, 1.0), 1.4) * step(0.0, along);
        lit = max(lit, lateral * trail * step(0.55, h3) * smoothstep(0.95, 1.5, rho));
    }
    return vec3f(lit * 0.8 * clamp(rate * 1.4, 0.0, 1.0));
}

// ---- lamps ---------------------------------------------------------------

// A lamp on a wing lights only the wing's columns, fading over 4 pixels at each edge so a glow
// there does not step (a whole-window clip is 1).
fn lamp_clip_k(i: u32, x: f32) -> f32 {
    let c = pr.lamp_clip[i];
    if (c.y - c.x > 1.0e8) { return 1.0; }
    return smoothstep(c.x, c.x + 4.0, x) * (1.0 - smoothstep(c.y - 4.0, c.y, x));
}

fn lamp_light(p: vec2f) -> vec3f {
    var add = vec3f(0.0);
    let n = u32(pr.ease.w);
    for (var i = 0u; i < n; i++) {
        let r = pr.lamp_rect[i];
        let v = pr.lamp_col[i].w;
        let kc = lamp_clip_k(i, p.x);
        if (v <= 0.002 || kc <= 0.0) { continue; }
        let hs = r.zw * 0.5;
        let q = abs(p - (r.xy + hs)) - hs + vec2f(min(hs.x, hs.y));
        let d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - min(hs.x, hs.y);
        let col = pr.lamp_col[i].rgb;
        // The body lit, and its glow on what is round it.
        let body = (1.0 - smoothstep(-2.0, 1.0, d)) * 0.5;
        let glow = max(exp(-max(d, 0.0) / (0.5 * max(min(r.z, r.w), 1.0))) - 0.05, 0.0) * 0.34;
        add += col * (body + glow) * v * kc;
    }
    return add;
}

@fragment
fn fs_main(in: MainIn) -> @location(0) vec4f {
    let p = in.pos.xy;
    let flags = u32(pr.misc.w);
    let inside = p.x >= pr.pic.x && p.x < pr.pic.x + pr.pic.z && p.y >= pr.pic.y && p.y < pr.pic.y + pr.pic.w;
    // Premultiplied; what the surround is made of outside the picture.
    var base = vec4f(0.0);
    var streak = vec3f(0.0);
    if (!inside) {
        if ((flags & 3u) != 0u) {
            base = vec4f(vec3f(0.012) * pr.misc.z + spill(p, flags), 1.0);
        }
        if ((flags & 4u) != 0u) {
            let uv = (clamp(p, pr.pic.xy, pr.pic.xy + pr.pic.zw) - pr.pic.xy) / max(pr.pic.zw, vec2f(1.0));
            let tint = clamp(small(uv) * 1.6 + vec3f(0.22), vec3f(0.0), vec3f(1.0));
            streak = streaks(p, pr.misc.y, pr.misc.x) * tint;
        }
    }
    var frame = vec4f(0.0);
    if ((flags & 8u) != 0u) {
        frame = bezel_at(p);
        if (!inside) {
            frame = images_over(p, frame);
        }
    }
    if ((flags & 16u) != 0u) {
        frame = strip_art(p, inside);
    }
    if (inside) {
        // Over the picture the art is only what it covers: premultiplied
        // colour never exceeds its alpha. (The window's cut-out can hold a
        // little colour at alpha 0, which as light would brighten the
        // picture over the glass's band and stop at its edge: a step.)
        frame = vec4f(min(frame.rgb, vec3f(frame.a)), frame.a);
    }
    if ((flags & 32u) != 0u) {
        frame = lit_frame(p, frame, flags, in.mean);
        if (inside) {
            // The glass (only its thin band is drawn): the frame's lip shades the
            // picture's edge, a glare lies along it.
            base = glass(p, flags);
        }
    }
    var res = frame + base * (1.0 - frame.a);
    // Streaks are over the spill and under the art.
    let under = vec4f(streak, 0.0);
    res = vec4f(res.rgb + under.rgb * (1.0 - frame.a), res.a);
    // A lamp's glow does not reach into the picture.
    let glow = select(lamp_light(p), vec3f(0.0), inside);
    res = vec4f(res.rgb + glow, res.a);
    if (res.a <= 0.0 && max(res.r, max(res.g, res.b)) <= 0.0) { discard; }
    return res;
}
