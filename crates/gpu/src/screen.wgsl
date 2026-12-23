// The screen filters (docs/enhancements.md, "Screen filters"): the finished
// picture (the 3D layer, the 2D layers and the game's own HUD: not the
// player's bezel or menu, which are drawn after) as a screen shows it.
//
// The CRT filters are three passes:
//
//   fs_lines  one row for each of the game's lines, the output's width: the
//             line's colour, averaged across it and (softly) along it
//   fs_bright, fs_half
//             smaller copies of the picture in linear light, for the glow
//   fs_crt    the picture: a curve, one beam for each of the game's lines
//             (a gaussian across it, wider for bright ones, so bright lines
//             merge), the phosphor mask, glow and darker corners
//
// Under about 3 output rows a game line the lines can't be drawn evenly, so
// every other row is darker instead; that and the mask fade out under about
// 2: they would only beat against the pixel grid.
//
// Game pixels is fs_pixels: the game's own pixel grid, each pixel a block of
// one colour, taken from the finished picture at the block's middle.
//
// Written from how a tube works.

struct Params {
    // The picture's size in output pixels.
    size: vec2f,
    // Top-left of the picture in the target.
    origin: vec2f,
    // Output pixels to a game pixel, and the game pixels a wide view adds at
    // each side (`model2::video::View`).
    scale: vec2f,
    pad: f32,
    scan: f32,
    width: f32,
    soften: f32,
    curve: f32,
    corner: f32,
    vignette: f32,
    glow: f32,
    mask_strength: f32,
    // 0 none, 1 slot, 2 grille, 3 dots.
    mask: u32,
}

@group(0) @binding(0) var<uniform> pr: Params;
// The picture (fs_copy: the picture to copy; fs_half: the level above).
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
@group(0) @binding(3) var lines: texture_2d<f32>;
// The picture at an eighth and a thirty-second, linear light.
@group(0) @binding(4) var small: texture_2d<f32>;
@group(0) @binding(5) var tiny: texture_2d<f32>;

// The game's lines.
const LINES: f32 = 384.0;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4f(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn tap(uv: vec2f) -> vec3f {
    return textureSampleLevel(src, smp, uv, 0.0).rgb;
}

fn to_linear(c: vec3f) -> vec3f {
    return pow(max(c, vec3f(0.0)), vec3f(2.2));
}

@fragment
fn fs_lines(@builtin(position) frag: vec4f) -> @location(0) vec4f {
    let u = frag.x / pr.size.x;
    let v = frag.y / LINES;
    // Game columns across the picture, and the blur's half width.
    let hx = 0.5 * pr.soften * pr.scale.x / pr.size.x;
    let vy = 0.25 / LINES;
    let c = tap(vec2f(u - hx, v - vy)) + tap(vec2f(u + hx, v - vy)) + tap(vec2f(u - hx, v + vy))
        + tap(vec2f(u + hx, v + vy));
    return vec4f(0.25 * c, 1.0);
}

// A quarter of the picture, linear: four taps, each the middle of 2 x 2.
@fragment
fn fs_bright(@builtin(position) frag: vec4f) -> @location(0) vec4f {
    let dims = vec2f(textureDimensions(src));
    let uv = frag.xy * 4.0 / dims;
    let d = 1.0 / dims;
    let c = to_linear(tap(uv + vec2f(-d.x, -d.y))) + to_linear(tap(uv + vec2f(d.x, -d.y)))
        + to_linear(tap(uv + vec2f(-d.x, d.y))) + to_linear(tap(uv + vec2f(d.x, d.y)));
    return vec4f(0.25 * c, 1.0);
}

// Half of the level above: the middle of 2 x 2.
@fragment
fn fs_half(@builtin(position) frag: vec4f) -> @location(0) vec4f {
    return vec4f(tap(frag.xy * 2.0 / vec2f(textureDimensions(src))), 1.0);
}

fn line_colour(u: f32, n: f32) -> vec3f {
    return to_linear(textureSampleLevel(lines, smp, vec2f(u, (n + 0.5) / LINES), 0.0).rgb);
}

fn mask_at(px: vec2f, strength: f32, lit_value: vec3f) -> vec3f {
    let yi = u32(px.y);
    var xi = u32(px.x);
    if pr.mask == 3u {
        xi += ((yi / 2u) % 2u) * 2u;
    }
    let lit = xi % 3u;
    var mask = vec3f(
        select(1.0 - strength, 1.0, lit == 0u),
        select(1.0 - strength, 1.0, lit == 1u),
        select(1.0 - strength, 1.0, lit == 2u),
    );
    var mean = 1.0 - strength * 2.0 / 3.0;
    if pr.mask == 1u {
        // The slots: gaps down each triad, staggered from one to the next.
        let tri = xi / 3u;
        let gap = (yi + (tri % 2u) * 2u) % 4u == 0u;
        let g = 0.5 * strength;
        mask *= select(1.0, 1.0 - g, gap);
        mean *= 1.0 - g / 4.0;
    }
    mask /= mean;
    // A bright spot floods its neighbours: the mask shows less there.
    return mask + (1.0 - mask) * clamp(lit_value, vec3f(0.0), vec3f(1.0)) * 0.5;
}

@fragment
fn fs_crt(@builtin(position) frag: vec4f) -> @location(0) vec4f {
    let px = frag.xy - pr.origin;
    let d0 = px / pr.size - 0.5;

    // The curve: further out towards the corners, scaled so the middles of
    // all four edges stay where they are.
    let k = 0.25 * pr.curve;
    let q = d0 * vec2f(1.0, 0.75);
    let uv = 0.5 + d0 * (1.0 + k * dot(q, q)) / (1.0 + k * vec2f(0.25, 0.140625));

    // Rounded corners, a pixel of soft edge.
    let r = pr.corner * pr.size.y;
    let e = abs(uv - 0.5) * pr.size - (pr.size * 0.5 - r);
    let dist = length(max(e, vec2f(0.0))) + min(max(e.x, e.y), 0.0) - r;
    let inside = clamp(0.5 - dist, 0.0, 1.0);

    // The beam: a scanline for each game line, in linear light. Under about
    // 2.8 output rows a line it can't be drawn evenly (the rows fall on a
    // different place in each line), so a steady pattern of two rows a
    // line takes its place.
    let dens = smoothstep(1.4, 2.8, pr.scale.y);
    let true_lines = smoothstep(2.83, 2.99, pr.scale.y);
    let ly = uv.y * LINES;
    let n = floor(ly);
    let f = ly - n - 0.5;
    let s_dark = 0.5 - 0.32 * pr.scan;
    let s_bright = s_dark + (0.5 - s_dark) * pr.width;
    var out = vec3f(0.0);
    for (var j = -1; j <= 1; j++) {
        let c = line_colour(uv.x, n + f32(j));
        let sigma = s_dark + (s_bright - s_dark) * c * c;
        let d = vec3f(f - f32(j));
        out += c * exp(-d * d / (2.0 * sigma * sigma)) / (sigma * 2.5066283);
    }
    let plain = to_linear(tap(uv));
    if true_lines < 1.0 {
        // By the output row, not the curved place in the picture: every
        // other row darker, the same down the whole screen, the mean kept.
        // Bright rows spread into the gap, as the beam's do.
        let row = select(-1.0, 1.0, u32(px.y) % 2u == 0u);
        let depth = 0.45 * pr.scan * (1.0 - 0.5 * plain);
        out = mix(plain * (1.0 + row * depth), out, true_lines);
    }
    let a = smoothstep(0.0, 0.15, pr.scan) * smoothstep(1.4, 1.9, pr.scale.y);
    if a < 1.0 {
        out = mix(plain, out, a);
    }

    // The mask, in output pixels.
    let strength = pr.mask_strength * dens;
    if pr.mask != 0u && strength > 0.0 {
        out *= mask_at(px, strength, out);
    }

    // Glow: light spread in the glass, from the two smaller copies.
    if pr.glow > 0.0 {
        let halo = 0.6 * textureSampleLevel(small, smp, uv, 0.0).rgb + 0.4 * textureSampleLevel(tiny, smp, uv, 0.0).rgb;
        out += pr.glow * 0.35 * halo * (1.0 - clamp(out, vec3f(0.0), vec3f(1.0)));
    }

    // Darker corners.
    let rr = length(d0 * 2.0 * vec2f(1.0, 0.85));
    out *= 1.0 - 0.5 * pr.vignette * smoothstep(0.55, 1.35, rr);

    return vec4f(pow(clamp(out, vec3f(0.0), vec3f(1.0)), vec3f(1.0 / 2.2)) * inside, 1.0);
}

// The colour of the game pixel `cell`: up to four picture pixels about its
// middle. The 2D layers give a picture pixel to the game pixel its centre is
// in (the grid moved `pad` along), the 3D layer's checkerboard to the one
// its top-left corner is in (the grid from the picture's edge: raster.wgsl):
// the taps are taken from the picture pixels both give to this game pixel,
// so that neither is averaged with its neighbours. (What is drawn finer is
// averaged.)
fn cell_colour(cell: vec2f) -> vec3f {
    let pad = vec2f(pr.pad, 0.0);
    let flat_cell = cell + floor(pad + 0.5);
    // As picture pixel centres. (One whose corner is on a border exactly is
    // either cell's to the GPU's division: left out.)
    let low = max((cell + pad) * pr.scale, flat_cell * pr.scale + 0.5);
    let high = min((cell + pad + 1.0) * pr.scale, (flat_cell + 1.0) * pr.scale + 0.5);
    let first = ceil(low - 0.49);
    let last = ceil(high - 0.51) - 1.0;
    let middle = select(floor((cell + pad + 0.5) * pr.scale), 0.5 * (first + last), last >= first);
    let off = max(min(0.5 * (last - first), 0.25 * pr.scale), vec2f(0.0));
    let end = vec2i(textureDimensions(src)) - 1;
    var c = vec3f(0.0);
    for (var i = 0; i < 4; i++) {
        let side = vec2f(f32(i & 1), f32(i >> 1u)) * 2.0 - 1.0;
        let at = vec2i(floor(middle + side * off + 0.5 * step(vec2f(0.0), last - first)));
        c += textureLoad(src, clamp(at, vec2i(0), end), 0).rgb;
    }
    return 0.25 * c;
}

// The game's own pixels as blocks. A picture pixel on the border of two
// takes of each by how much of it lies on either side, in linear light.
@fragment
fn fs_pixels(@builtin(position) frag: vec4f) -> @location(0) vec4f {
    let px = frag.xy - pr.origin;
    let low = (px - 0.5) / pr.scale - vec2f(pr.pad, 0.0);
    let high = (px + 0.5) / pr.scale - vec2f(pr.pad, 0.0);
    let a = floor(low + 1e-4);
    let b = floor(high - 1e-4);
    // The share of the pixel in the second cell, across and down.
    var w = select(vec2f(0.0), clamp((high - b) * pr.scale, vec2f(0.0), vec2f(1.0)), b > a);
    // A sliver is none: in linear light a thousandth of white beside black
    // would show.
    w = select(w, vec2f(0.0), w < vec2f(0.004));
    w = select(w, vec2f(1.0), w > vec2f(0.996));
    let first = cell_colour(a);
    if w.x == 0.0 && w.y == 0.0 {
        return vec4f(first, 1.0);
    }
    let top = mix(to_linear(first), to_linear(cell_colour(vec2f(b.x, a.y))), w.x);
    let bottom = mix(to_linear(cell_colour(vec2f(a.x, b.y))), to_linear(cell_colour(b)), w.x);
    return vec4f(pow(mix(top, bottom, w.y), vec3f(1.0 / 2.2)), 1.0);
}

// The wipe of the picture menu's Compare: a picture of the same size, copied
// as is (the draw's scissor rectangle says where).
@fragment
fn fs_copy(@builtin(position) frag: vec4f) -> @location(0) vec4f {
    return vec4f(textureLoad(src, vec2i(frag.xy), 0).rgb, 1.0);
}
