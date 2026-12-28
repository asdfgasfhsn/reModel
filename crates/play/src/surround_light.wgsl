// The surround's lighting (docs/bezels-reference.md, "Bezel lighting"): the cabinet's
// frame lit by the game's picture. Concatenated after surround.wgsl (which
// has the Params block, `small` and `blur`), used by its fs_main.
//
// Everything here reads the eased, change-capped small copy of the picture
// (fs_down), or nothing at all, so no effect can change faster than the
// spill's own limit. The strengths are pr.lit / pr.lit2, set by the level
// (Subtle, Cabinet, Showroom; bezel_light.rs).
//
//   glow         the picture's nearest edge colour on the frame, tinted by the
//                frame's own colour, falling off with distance from the window;
//   own glow     the parts the frame's light mask has white taking the colour
//                and brightness of their side of the picture;
//   reflection   a blurred, mirrored picture on the lip round the window;
//   room light   the frame's brightness following the picture's mean, a little;
//   shadow       the frame's lip darkening the picture's edge;
//   glare        a static soft highlight along the glass's rim (the thin band
//                inside the window; the picture's middle is never touched);
//   wall glow    on a dark fill beside the frame (a wide display): the
//                picture's edge colour falling on the wall, fading with
//                distance from the frame, in place of the room light.

const LUMA: vec3f = vec3f(0.299, 0.587, 0.114);

// The signed distance from the picture's rectangle, pixels (positive outside).
fn pic_dist(p: vec2f) -> f32 {
    let hs = pr.pic.zw * 0.5;
    let q = abs(p - (pr.pic.xy + hs)) - hs;
    return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0);
}

// The picture's mean colour from the small copy: a 4 x 4 grid of taps (the
// vertex stage takes it once and passes it on, flat).
fn picture_mean() -> vec3f {
    var sum = vec3f(0.0);
    for (var j = 0; j < 4; j++) {
        for (var i = 0; i < 4; i++) {
            sum += small((vec2f(f32(i), f32(j)) + 0.5) / 4.0);
        }
    }
    return sum / 16.0;
}

// A point beside the picture in the window, as the art has it: each panel is moved
// out by pr.strip2.x, so a picture wider than 4:3 has the panels at its edges.
fn strip_at(p: vec2f) -> vec2f {
    let s = pr.strip2.x;
    return vec2f(select(p.x - s, p.x + s, p.x < pr.pic.x + 0.5 * pr.pic.z), p.y);
}

// The built-in strips' art at `p` (beside the picture only; premultiplied, as egui draws it): the art
// is as tall as the picture and centred on it (bezel.rs).
fn strip_art(w: vec2f, inside: bool) -> vec4f {
    let p = strip_at(w);
    let r = pr.strip;
    if (inside || p.x < r.x || p.x >= r.x + r.z || p.y < r.y || p.y >= r.y + r.w) {
        return vec4f(0.0);
    }
    let c = textureSampleLevel(tex_b, smp, (p - r.xy) / max(r.zw, vec2f(1.0)), 0.0);
    return c;
}

// How far `p` is from the frame's outer edge on the dark fill (pixels), or
// -1 where it is not on the fill: the wall (pr.lit2.y is the fill's width at
// each side).
fn wall_dist(p: vec2f) -> f32 {
    let s = pr.lit2.y;
    if (s <= 2.0 || pr.lit2.z <= 0.0) { return -1.0; }
    // A wing is part of the frame's art, lit as the frame is (room light and all): the
    // wall's light is only on the bare backdrop beyond it.
    let bits = u32(fp.kind.z);
    let x = floor(p.x);
    if ((bits & 1u) != 0u && x < fp.side.z && fp.side.z - 1.0 - x < fp.wm.y) { return -1.0; }
    if ((bits & 2u) != 0u && x >= fp.side.w && x - fp.side.w < fp.wm.z) { return -1.0; }
    if (p.x < s) { return s - p.x; }
    let right = pr.size.x - s;
    if (p.x >= right) { return p.x - right + 1.0; }
    return -1.0;
}

// How much of the wall's light a pixel in a wing's columns takes: a seamless wing has the
// frame's rows only (`wing_at`), so above and below it is the bare wall, which goes from the
// wall's light at the wing's outer edge (1) to the frame's at the frame (0), with no step at
// either. 0 anywhere else.
fn over_wing(p: vec2f) -> f32 {
    if (p.y >= fp.fr.y && p.y < fp.fr.y + fp.fr.w) { return 0.0; }
    let bits = u32(fp.kind.z) & u32(fp.ww.z);
    let x = floor(p.x);
    let l = fp.side.z - 1.0 - x;
    if ((bits & 1u) != 0u && l >= 0.0 && l < fp.wm.y) { return smoothstep(0.0, 1.0, l / fp.wm.y); }
    let r = x - fp.side.w;
    if ((bits & 2u) != 0u && r >= 0.0 && r < fp.wm.z) { return smoothstep(0.0, 1.0, r / fp.wm.z); }
    return 0.0;
}

// The wall's light on `f` at `p`, `wd` from the frame.
fn lit_wall(p: vec2f, f: vec4f, wd: f32) -> vec4f {
    let c = clamp(p, pr.pic.xy, pr.pic.xy + pr.pic.zw);
    let uv = (c - pr.pic.xy) / max(pr.pic.zw, vec2f(1.0));
    // One term, its gain at most the level's strength (under 1): follows the flash limit.
    let g_wall = f.a * pr.lit2.z * exp(-wd / (0.2 * max(pr.size.y, 1.0)));
    return vec4f(f.rgb + blur(uv, 0.10) * g_wall, f.a);
}

// A soft shoulder for the lit frame: as it was below the knee, then
// approaching white without reaching it, so a pale frame beside a white
// picture keeps its detail instead of clipping flat.
fn soft_clip(x: vec3f) -> vec3f {
    let knee = 0.65;
    let h = 1.0 - knee;
    let u = max(x - vec3f(knee), vec3f(0.0));
    return min(x, vec3f(knee)) + h * u / (u + vec3f(h));
}

// How much of the screen's light the frame takes at `p`: its light mask, else (no mask) the
// lip round the window (`lip`, 1 at it) and a little of the rest.
fn takes_light(p: vec2f, lip: f32, masked: bool) -> f32 {
    if (masked) {
        // Where the mask is the art (not on a fill): baked with the art's own layout.
        return textureLoad(t_cgloss, vec2i(floor(p)), 0).r;
    }
    return 0.15 + 0.85 * lip;
}

// The frame (premultiplied) at `p`, lit (over the picture too, where its
// feathered edge overlaps it).
//
// Flash limit: the small copy changes at most MAX_SWING a second a channel
// (surround.rs). Each term below follows it with a gain; the gains are summed
// and, past 1, all scaled down together, so the pixel never changes faster
// than the copy itself, whatever the level (the room light's and the glow's
// static parts are unscaled).
fn lit_frame(p: vec2f, f: vec4f, flags: u32, mean_rgb: vec3f) -> vec4f {
    let a = f.a;
    if (a <= 0.0) { return f; }
    // The dark fill beside the frame: the screen's light on the wall, no room light.
    let wd = wall_dist(p);
    if (wd >= 0.0) { return lit_wall(p, f, wd); }
    let d = max(pic_dist(p), 0.0);
    let dn = d / max(pr.pic.w, 1.0);
    let c = clamp(p, pr.pic.xy, pr.pic.xy + pr.pic.zw);
    let uv = (c - pr.pic.xy) / max(pr.pic.zw, vec2f(1.0));
    let lip = 1.0 - smoothstep(0.0, 0.10, dn);
    let masked = (flags & 64u) != 0u;
    let take = takes_light(p, lip, masked);
    // A part the mask has white, away from the lip, glows with the picture beside it.
    let own = select(0.0, smoothstep(0.75, 0.95, take) * (1.0 - lip), masked);
    // Room light: the parts that take light follow the picture's mean (the copy is eased), the
    // shell hardly does.
    let mean = dot(mean_rgb, LUMA);
    let room = pr.lit.w * mix(0.2, 0.7, take);
    let g_room = 0.75 * room * max(f.r, max(f.g, f.b));
    // Glow: the nearest edge's light on the surface's own colour (black stays black), and at the
    // lip a sheen that no paint tints. It reaches further over a part the mask names.
    let glow_col = blur(uv, 0.04 + 0.16 * dn);
    let reach = take * pr.lit.x * exp(-dn * select(9.0, 3.0, masked));
    let tint = f.rgb * 1.5 + vec3f(0.30 * a * lip * lip);
    let g_glow = reach * max(tint.r, max(tint.g, tint.b));
    // Own glow: the colour of the picture's side, from a wide patch inside the nearest edge.
    var side = vec3f(0.0);
    var own_tint = vec3f(0.0);
    if (own > 0.0) {
        side = blur(mix(uv, vec2f(0.5), 0.24), 0.22);
        own_tint = own * pr.lit.x * (0.9 * f.rgb + vec3f(0.25 * a));
    }
    let g_own = max(own_tint.r, max(own_tint.g, own_tint.b));
    // Reflection: the picture mirrored about the window's edge, blurred, on the lip.
    var refl = vec3f(0.0);
    var g_refl = 0.0;
    if (pr.lit.y > 0.0 && d > 0.5) {
        let mirror = (2.0 * c - p - pr.pic.xy) / max(pr.pic.zw, vec2f(1.0));
        refl = blur(mirror, 0.03 + 0.10 * dn);
        g_refl = a * pr.lit.y * take * (1.0 - smoothstep(0.0, 0.07, dn));
    }
    let k = min(1.0, 1.0 / max(g_room + g_glow + g_own + g_refl, 1e-4));
    let rgb = f.rgb * (1.0 - 0.30 * room) * (1.0 - 0.35 * own * min(pr.lit.x, 1.0))
        + k * (f.rgb * (0.75 * room * mean) + glow_col * tint * reach + side * own_tint + refl * g_refl);
    let lit = vec4f(soft_clip(rgb / a) * a, a);
    let over = over_wing(p);
    if (over <= 0.0 || pr.lit2.y <= 2.0 || pr.lit2.z <= 0.0) { return lit; }
    // (A blend of the two changes no faster than the faster of them.)
    let s = pr.lit2.y;
    return mix(lit, lit_wall(p, f, max(s - p.x, p.x - (pr.size.x - s) + 1.0)), over);
}

// Whether a frame or strip is beside the picture's edge at `q` (just outside it).
fn frame_beside(q: vec2f, flags: u32) -> f32 {
    if ((flags & 8u) != 0u) {
        return bezel_at(clamp(q, vec2f(0.5), pr.size - 0.5)).a;
    }
    if ((flags & 16u) != 0u) {
        let r = pr.strip;
        let q = strip_at(q);
        let inside_rect = q.x >= r.x && q.x < r.x + r.z && q.y >= r.y && q.y < r.y + r.w;
        return select(0.0, 1.0, inside_rect);
    }
    return 0.0;
}

// The glass inside the window, over the picture: premultiplied, the shadow
// as alpha on black, the glare as light (alpha 0 adds). The shadow is cast
// only by an edge with a frame (or strip) beside it.
fn glass(p: vec2f, flags: u32) -> vec4f {
    let uv = (p - pr.pic.xy) / max(pr.pic.zw, vec2f(1.0));
    let w = 0.035 * pr.pic.w;
    let lo = pr.pic.xy;
    let hi = pr.pic.xy + pr.pic.zw;
    // How far inside the nearest edge: the glass is only the band w wide.
    let depth = min(min(p.x - lo.x, hi.x - p.x), min(p.y - lo.y, hi.y - p.y));
    if (depth >= w) { return vec4f(0.0); }
    // Each edge: its distance inside, whether art is just outside it.
    let e_l = (1.0 - smoothstep(0.0, w, p.x - lo.x)) * frame_beside(vec2f(lo.x - 3.0, p.y), flags);
    let e_r = (1.0 - smoothstep(0.0, w, hi.x - p.x)) * frame_beside(vec2f(hi.x + 3.0, p.y), flags);
    let e_t = (1.0 - smoothstep(0.0, w, p.y - lo.y)) * frame_beside(vec2f(p.x, lo.y - 3.0), flags);
    let e_b = (1.0 - smoothstep(0.0, w, hi.y - p.y)) * frame_beside(vec2f(p.x, hi.y + 3.0), flags);
    // Deeper at the top (the lip, light from above), lighter at the sides and the bottom.
    let edge = max(max(e_t, 0.55 * max(e_l, e_r)), 0.4 * e_b);
    let shade = pr.lit2.x * edge * edge * 1.3;
    // Glare: a soft band lying across the glass from the top left, no input;
    // only its end at the rim shows (the glass's band), never the picture's middle.
    let t = dot(uv, normalize(vec2f(0.8, 0.6)));
    let x = (t - 0.42) / 0.17;
    let rim = 1.0 - smoothstep(0.0, w, depth);
    let glare = pr.lit.z * 1.5 * exp(-x * x) * (1.0 - 0.6 * uv.y) * rim;
    return vec4f(vec3f(glare), clamp(shade, 0.0, 0.9));
}
