// The launcher's backdrop, in the logo's style: a neon wireframe grid floor
// scrolling slowly towards the viewer under a horizon of low-poly wireframe
// mountains, on the window's ground colour, tinted by the kind of game, slid
// sideways and flashed (`horizon.rs`). One full-screen triangle; colours are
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
    // 1: the printed ground of a look, in the inks below.
    ink: f32,
    // The sun's side step on a change of game, units.
    shift: f32,
    spare: f32,
    spare_2: f32,
    // The printed ground's colours, by what they print.
    ground: vec4f,
    ground_2: vec4f,
    land: vec4f,
    ridge_ink: vec4f,
    far_ink: vec4f,
    sun_ink: vec4f,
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
    return ridge_at(x, x);
}

// The same, `side` saying how far from the picture this stands.
fn ridge_at(x: f32, off: f32) -> f32 {
    let h = tri(x * 0.9 + 0.13) * 0.55 + tri(x * 2.3 + 0.41) * 0.3 + tri(x * 5.1 + 0.7) * 0.15;
    // Lower in the middle, where the picture is.
    let side = smoothstep(0.15, 1.1, abs(off));
    return 0.035 + h * mix(0.025, 0.11, side);
}

// A halftone screen fixed to the paper: the dots stay put and only their
// size changes, each taking its tone at its own cell's centre, so that a
// moving tone swells and shrinks dots and never slides them. `screen_cell`
// finds the cell a pixel is in and `screen_dot` how much of the pixel its dot
// covers; neither knows what is being drawn, so the same two serve any
// rectangle. Below a 5 px pitch there is no dot to see: the flat mix.
struct Cell {
    // Where to take the tone: the cell's centre (the pixel, when flat).
    at: vec2f,
    // The pixel's distance from the centre, and the pitch in pixels (0: flat).
    from_centre: f32,
    pitch: f32,
}

fn screen_cell(at: vec2f, angle: f32, pitch: f32) -> Cell {
    let step_ = round(pitch * pr.scale);
    if step_ < 5.0 {
        return Cell(at, 0.0, 0.0);
    }
    let ca = cos(angle);
    let sa = sin(angle);
    let turn = mat2x2f(ca, sa, -sa, ca);
    let g = turn * at / step_;
    let id = floor(g) + 0.5;
    return Cell(transpose(turn) * (id * step_), length((g - id) * step_), step_);
}

fn screen_dot(tone: f32, cell: Cell) -> f32 {
    if cell.pitch == 0.0 {
        return clamp(tone, 0.0, 1.0);
    }
    let r = cell.pitch * 0.5 * sqrt(clamp(tone, 0.0, 1.0)) * 1.13;
    return clamp(r - cell.from_centre + 0.5, 0.0, 1.0) * step(0.02, tone);
}

// A pixel's place in units of the height, from the middle of the horizon.
fn from_horizon(at: vec2f) -> vec2f {
    return vec2f((at.x - pr.size.x * 0.5) / pr.size.y, (at.y - pr.horizon * pr.size.y) / pr.size.y);
}

// The printed floor's tone: land rolling towards the viewer (`phase`, which
// repeats each whole) and sliding with the game (`offset`).
fn roll(p: vec2f) -> f32 {
    let z = 0.35 / max(p.y, 1e-4);
    let wx = p.x * z * 2.2 + pr.offset;
    let wz = z + pr.phase;
    let along = 0.5 + 0.5 * sin(6.2831853 * wz + 1.5 * sin(wx * 0.8));
    let across = 0.5 + 0.5 * cos(3.14159265 * wx * 0.6);
    let far = exp(-z * 0.13) * smoothstep(0.0, 0.04, p.y);
    let tone = mix(0.05, 0.80, smoothstep(0.12, 0.88, along * (0.5 + 0.5 * across)));
    return mix(0.34, tone, far);
}

// The size of a dot of the printed horizon: just short of its cell's side,
// so that each stays a dot.
const EDGE_TONE: f32 = 0.8;

// The printed ground, "dot land": one 45 degree screen carries the floor,
// both ridges and a flat sun; along the horizon two rows of the screen's own
// dots print full, so the edge is made of dots.
fn printed(at: vec2f) -> vec3f {
    let p = from_horizon(at);
    let cell = screen_cell(at, 0.78539816, 9.0);
    let pc = from_horizon(cell.at);
    var tone = 0.0;
    var ink = pr.land.rgb;
    if pc.y > 0.0 {
        tone = roll(pc);
    } else {
        let up = -pc.y;
        let near = ridge_at(pc.x + pr.drift, pc.x);
        let far = ridge_at(pc.x * 0.7 + pr.drift * 0.5 + 7.3, pc.x) * 1.7 + 0.025;
        let sun = length(pc - vec2f(pr.shift * pr.scale / pr.size.y, 0.0)) / 0.8;
        if up < near {
            tone = 0.86 - 0.4 * up / near;
            ink = pr.ridge_ink.rgb;
        } else if up < far {
            tone = 0.36;
            ink = pr.far_ink.rgb;
        } else if sun < 1.0 {
            tone = 0.7 - 0.58 * sun;
            ink = pr.sun_ink.rgb;
        }
    }
    var c = mix(pr.ground.rgb, ink, screen_dot(tone, cell));
    // The horizon: the screen's first two rows of dots under it print full,
    // one in each ink. A row of a 45 degree screen lies level, and the rows
    // are counted, so the edge stays put while the land moves. (A screen too
    // fine for dots: bands of the same two inks.)
    let row = select(3.0 * pr.scale, cell.pitch * 0.70710678, cell.pitch > 0.0);
    let nth = round(cell.at.y / row) - ceil(pr.horizon * pr.size.y / row);
    if nth == 0.0 || nth == 1.0 {
        let edge = select(pr.sun_ink.rgb, pr.far_ink.rgb, nth == 0.0);
        c = mix(c, edge, screen_dot(EDGE_TONE, cell));
    }
    // (Horizon off: the bare ground.)
    return mix(pr.ground.rgb, c, pr.level);
}

@fragment
fn fs(@builtin(position) frag: vec4f) -> @location(0) vec4f {
    let h = pr.size.y;
    let p = vec2f((frag.x - pr.size.x * 0.5) / h, (frag.y - pr.horizon * h) / h);
    let gain = 1.8;
    let width = 1.5 * pr.scale;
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
    // The horizon line itself.
    c += pr.tint * 0.5 * gain * exp(-abs(p.y) * h / (1.5 * pr.scale));

    // Vignette towards the corners.
    let q = frag.xy / pr.size - 0.5;
    c *= 1.0 - dot(q, q) * 1.1;
    c *= pr.level;
    c += GROUND * (1.0 - c);
    if pr.ink > 0.5 {
        c = printed(frag.xy);
    }
    // The white of a start grows out of the vanishing point.
    let reach = max(1.0 - length(p) / (0.05 + 1.6 * pr.flash), 0.0);
    c = mix(c, vec3f(0.92, 0.99, 1.0), pr.flash * max(reach, pr.flash * pr.flash));
    return vec4f(clamp(c, vec3f(0.0), vec3f(1.0)), 1.0);
}
