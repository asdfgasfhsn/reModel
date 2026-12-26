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
    // 1: the printed ground of a look, in the inks below.
    ink: f32,
    // Behind a printed page: 0 the whole scene, 1 the quiet one, 2 bare paper.
    quiet: f32,
    paper: vec4f,
    navy: vec4f,
    red: vec4f,
    yellow: vec4f,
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

// How much of this pixel a halftone screen inks: `tone` 0..1, the screen at
// `angle` (radians) with `pitch` in units of a 720 high window. Its dots are
// set in whole pixels; too fine to print (under 5), it is the flat mix.
fn halftone(at: vec2f, tone: f32, angle: f32, pitch: f32) -> f32 {
    let step_ = round(pitch * pr.scale);
    if step_ < 5.0 {
        return tone;
    }
    let turn = mat2x2f(cos(angle), -sin(angle), sin(angle), cos(angle));
    let cell = (fract(turn * at / step_) - 0.5) * step_;
    let r = step_ * 0.5 * sqrt(clamp(tone, 0.0, 1.0)) * 1.13;
    return clamp(r - length(cell) + 0.5, 0.0, 1.0) * step(0.015, tone);
}

// The printed ground: flat rays from behind the picture, a sun with a red
// screen over it, and a side-art stripe across the page on the horizon, bare
// paper under it. Quiet: a light screen over a thinner stripe.
fn printed(at: vec2f) -> vec3f {
    let cy = pr.horizon * pr.size.y;
    let u = pr.scale;
    let out_ = at - vec2f(pr.size.x * 0.5, cy);
    var c = pr.paper.rgb;
    let above = at.y < cy;
    // (Screens are computed for every pixel, then picked.)
    let far = length(out_);
    let r = 330.0 * u;
    let sun = halftone(at, 0.1 + 0.75 * pow(min(far / r, 1.0), 2.2), 1.309, 9.0);
    // The quiet screen starts under the headings and thickens to the stripe.
    let top = cy - 190.0 * u;
    let sky = halftone(at, 0.22 * clamp((at.y - top) / max(cy - top, 1.0), 0.0, 1.0), 0.7854, 7.0);
    if pr.quiet > 1.5 {
        return c;
    }
    if above && pr.quiet < 0.5 {
        // Twenty-six sectors over the half turn, every other one yellow.
        let turn = atan2(-out_.y, -out_.x) / 3.14159265 * 26.0;
        let edge = abs(fract(turn * 0.5) - 0.25) - 0.25;
        let soft = clamp(0.5 - edge * 2.0 * 3.14159265 / 26.0 * far, 0.0, 1.0);
        c = mix(c, pr.yellow.rgb, soft);
        c = mix(c, pr.paper.rgb, clamp(r + 10.0 * u - far + 0.5, 0.0, 1.0));
        let disc = clamp(r - far + 0.5, 0.0, 1.0);
        c = mix(c, mix(pr.yellow.rgb, pr.red.rgb, sun), disc);
    } else if above {
        c = mix(c, pr.navy.rgb, sky * step(top, at.y));
    }
    let thin = step(0.5, pr.quiet);
    let below = (at.y - cy) / u;
    let red = mix(20.0, 8.0, thin);
    let yellow = mix(8.0, 4.0, thin);
    if below >= 0.0 && below < 7.0 + red + yellow {
        c = pr.navy.rgb;
        if below >= 5.0 {
            c = pr.red.rgb;
        }
        if below >= 5.0 + red {
            c = pr.yellow.rgb;
        }
        if below >= 5.0 + red + yellow {
            c = pr.navy.rgb;
        }
    }
    return c;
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
    // The horizon line itself.
    c += pr.tint * 0.5 * gain * exp(-abs(p.y) * h / (1.5 * pr.scale));

    // Vignette towards the corners.
    let q = frag.xy / pr.size - 0.5;
    c *= 1.0 - dot(q, q) * 1.1;
    c *= pr.level;
    c += GROUND * pr.marquee * (1.0 - c);
    if pr.ink > 0.5 {
        c = printed(frag.xy);
    }
    // The white of a start grows out of the vanishing point.
    let reach = max(1.0 - length(p) / (0.05 + 1.6 * pr.flash), 0.0);
    c = mix(c, vec3f(0.92, 0.99, 1.0), pr.flash * max(reach, pr.flash * pr.flash));
    return vec4f(clamp(c, vec3f(0.0), vec3f(1.0)), 1.0);
}
