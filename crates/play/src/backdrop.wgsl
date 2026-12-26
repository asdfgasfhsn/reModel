// The launcher's backdrop, in the logo's style: a neon wireframe grid floor
// scrolling slowly towards the viewer under a horizon of low-poly wireframe
// mountains, on black. Cyan in Classic; Channels and the Wall tint it by the
// kind of game, slide it sideways and flash it (`horizon.rs`). One full-screen triangle; colours are
// display values (the surface isn't sRGB).

struct Params {
    // Target size in pixels.
    size: vec2f,
    // Where the horizon is, as a fraction of the height from the top.
    horizon: f32,
    // Pixels per point times the launcher's scale: line widths follow it.
    scale: f32,
    // The floor's scroll, 0..1 (one grid square), and the mountains' drift.
    phase: f32,
    drift: f32,
    // Overall brightness, 0..1.
    level: f32,
    // The floor's sideways place, in grid squares.
    offset: f32,
    // The lines' colour, and the white of a start (0..1).
    tint: vec3f,
    flash: f32,
    // 1 under Channels and the Wall: stronger, on the window's ground colour.
    marquee: f32,
    // 1: the flat, printed horizon of a look, in the colours below.
    ink: f32,
    sky: vec4f,
    floor_ink: vec4f,
    band_ink: vec4f,
    lane_ink: vec4f,
    edge_ink: vec4f,
    dot_ink: vec4f,
}

@group(0) @binding(0) var<uniform> pr: Params;

const BLUE: vec3f = vec3f(0.141, 0.467, 1.0);
// The window's ground (`theme::BG`).
const GROUND: vec3f = vec3f(0.016, 0.024, 0.043);

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4f(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

// Coverage of a line at every integer of `v`, `width` pixels wide.
fn grid_line(v: f32, width: f32) -> f32 {
    let d = abs(fract(v - 0.5) - 0.5) / max(fwidth(v), 1e-5);
    return 1.0 - clamp(d - width * 0.5 + 0.5, 0.0, 1.0);
}

// 0..1 triangle wave: straight slopes, sharp peaks, as low-poly hills.
fn tri(x: f32) -> f32 {
    return 1.0 - abs(fract(x) * 2.0 - 1.0);
}

// Height of the mountains above the horizon at `x` (units of the height).
fn ridge(x: f32) -> f32 {
    let h = tri(x * 0.9 + 0.13) * 0.55 + tri(x * 2.3 + 0.41) * 0.3 + tri(x * 5.1 + 0.7) * 0.15;
    // Lower in the middle, where the picture is.
    let side = smoothstep(0.15, 1.1, abs(x));
    return 0.035 + h * mix(0.025, 0.11, side);
}

// Nine rows of dots over the printed horizon, thinning upward, every other
// row half a step along; they drift with the walk along the games.
fn dots(at: vec2f) -> f32 {
    let step_ = 13.0 * pr.scale;
    let foot = pr.horizon * pr.size.y - 10.0 * pr.scale;
    let row = clamp(round((foot - at.y) / step_), 0.0, 8.0);
    let along = (at.x + pr.offset * 40.0 * pr.scale) / step_ - 0.5 * (row % 2.0);
    let off = vec2f((along - round(along)) * step_, at.y - (foot - row * step_));
    return clamp(4.6 * pr.scale * (1.0 - row / 9.0) - length(off) + 0.5, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) frag: vec4f) -> @location(0) vec4f {
    let h = pr.size.y;
    let p = vec2f((frag.x - pr.size.x * 0.5) / h, (frag.y - pr.horizon * h) / h);
    let gain = 1.0 + 0.8 * pr.marquee;
    let width = 1.2 * pr.scale * (1.0 + 0.25 * pr.marquee);
    var c = vec3f(0.0);

    // Sky: black, a faint blue band down to the horizon.
    let above = max(-p.y, 0.0);
    c += BLUE * 0.10 * gain * exp(-above * 9.0);

    // Derivatives (in `grid_line`) need uniform control flow: compute the
    // floor and the mountains everywhere, then pick.
    // The floor: depth from the height below the horizon.
    let z = 0.35 / max(p.y, 1e-4);
    let wx = p.x * z * 2.2 + pr.offset;
    let wz = z + pr.phase;
    let line = max(grid_line(wx, width), grid_line(wz, width));
    // Fade into the distance (lines crowd and shimmer there).
    let far = exp(-z * 0.12) * smoothstep(0.0, 0.06, p.y);
    let floor = pr.tint * ((line * far * 0.55 + 0.06 * exp(-p.y * 14.0)) * gain);

    // Mountains: a ridge line, faint vertical wire under each slope, and
    // their body a shade darker than the sky.
    let x = p.x + pr.drift;
    let r = ridge(x);
    let edge = 1.0 - clamp(abs(above - r) * h / width - 0.5, 0.0, 1.0);
    let wire = grid_line(x * 14.0, width * 0.8) * clamp(above / r, 0.0, 1.0);
    let inside = select(1.0, 0.35, above < r);
    let hills = c * inside + pr.tint * ((edge * 0.55 + wire * 0.10 * f32(above < r)) * gain);

    c = select(hills, c + floor, p.y > 0.0);
    // The printed horizon: flat shapes, no gradients, no glow. (Its lanes
    // are where the grid's are, and its bands at the grid's cross lines.)
    let lane = grid_line(wx, 2.0 * pr.scale);
    let band = step(0.5, fract(wz * 0.5)) * step(z, 17.0);
    var flat = pr.sky.rgb;
    flat = mix(flat, pr.dot_ink.rgb, dots(frag.xy));
    flat = mix(flat, pr.floor_ink.rgb, f32(p.y <= 0.0 && above < r));
    var ground = mix(pr.floor_ink.rgb, pr.band_ink.rgb, band);
    ground = mix(ground, pr.lane_ink.rgb, lane * step(z, 24.0));
    flat = select(flat, ground, p.y > 0.0);
    flat = mix(flat, pr.edge_ink.rgb, clamp(1.25 * pr.scale - abs(p.y) * h + 0.5, 0.0, 1.0));
    // The horizon line itself.
    c += pr.tint * 0.5 * gain * exp(-abs(p.y) * h / (1.5 * pr.scale));

    // Vignette towards the corners.
    let q = frag.xy / pr.size - 0.5;
    c *= 1.0 - dot(q, q) * 1.1;
    c *= pr.level;
    c += GROUND * pr.marquee * (1.0 - c);
    if pr.ink > 0.5 {
        c = flat;
    }
    // The white of a start grows out of the vanishing point.
    let reach = max(1.0 - length(p) / (0.05 + 1.6 * pr.flash), 0.0);
    c = mix(c, vec3f(0.92, 0.99, 1.0), pr.flash * max(reach, pr.flash * pr.flash));
    return vec4f(clamp(c, vec3f(0.0), vec3f(1.0)), 1.0);
}
