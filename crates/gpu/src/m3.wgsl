// Model 3: the polygons of `model3::draw::List`, filled as the software
// picture fills them (crates/model3/src/draw.rs), and the 2D layers.

struct Frame {
    // The picture's size in points, and how many pixels a point is.
    size: vec2<f32>,
    scale: f32,
    more: f32,
    // The Comic look's bands of light (`gpu::look::toon_params`): how
    // many (0: none), the darkest band's level and where the bands start;
    // w: the 2D layer behind is left out of the picture's alpha (for the
    // ink pass, `m3_layer.wgsl`).
    toon: vec4<f32>,
    // Halftone in the darkest band: dot coverage (0: none), pitch in
    // pixels, angle in radians, growth with the darkness.
    half: vec4<f32>,
    // The dots' colour (0 to 1), and the bands' contrast.
    ink: vec4<f32>,
}
@group(0) @binding(0) var<uniform> frame: Frame;
// The two sheets, one under the other: a point a texel. Each smaller
// size of them is the next size down of the texture.
@group(0) @binding(1) var sheets: texture_2d<u32>;
// The picture as it was before the polygon being drawn: what a polygon
// that is not solid is mixed with (`fs_mixed`).
@group(0) @binding(2) var behind: texture_2d<f32>;

struct Corner {
    // Across, down (points) and one over the depth.
    @location(0) at: vec3<f32>,
    // Place in the texture, share of colour and glint, each over the
    // depth.
    @location(1) tex: vec4<f32>,
    // The polygon's colour and how solid it is (of 32).
    @location(2) colour: vec4<f32>,
    // The texture: sheet, x, y, flags; width, height, unit; and the
    // share of its colour the polygon shows where that is the same at
    // every corner, as a float's bits (0: it is not, see `tex`).
    @location(3) t0: vec4<u32>,
    @location(4) t1: vec4<u32>,
    // How much it shines, 0 to 1.
    @location(5) shine: f32,
    // The view's haze: its colour (red, green and blue a byte each of
    // one number), the share of it at no depth, how much more for each
    // unit of depth, and the most there can be.
    @location(6) haze: vec4<f32>,
}

struct Filled {
    @builtin(position) at: vec4<f32>,
    @location(0) tex: vec4<f32>,
    @location(1) @interpolate(flat) colour: vec4<f32>,
    @location(2) @interpolate(flat) t0: vec4<u32>,
    @location(3) @interpolate(flat) t1: vec4<u32>,
    @location(4) @interpolate(flat) shine: f32,
    @location(5) @interpolate(flat) haze: vec4<f32>,
}

// The power a glint is raised to (`model3::draw::SHINE_POWER`).
const SHINE_POWER: f32 = 16.0;

// A texture on the slant is drawn with a size no more than two bigger
// than its long way gives: 2 to that (`model3::draw::SLANT_SIZES`).
const SLANT: f32 = 4.0;

// How many sizes of the sheets there are (`model3::pci13::LEVELS`).
const LEVELS: u32 = 8u;

// The nearest anything is drawn is 1/1024 away: one over that.
const NEAREST: f32 = 1024.0;

@vertex
fn vs(c: Corner) -> Filled {
    let near = c.at.z;
    let w = 1.0 / near;
    let x = c.at.x / frame.size.x * 2.0 - 1.0;
    let y = 1.0 - c.at.y / frame.size.y * 2.0;
    var o: Filled;
    o.at = vec4<f32>(x * w, y * w, near / NEAREST * w, w);
    o.tex = c.tex / near;
    o.colour = c.colour;
    o.t0 = c.t0;
    o.t1 = c.t1;
    o.shine = c.shine;
    o.haze = c.haze;
    return o;
}

// Where in a texture `size` across the place `at` is: it repeats, and
// with `mirror` every other repeat is turned round.
fn within(at: i32, size: i32, mirror: bool) -> i32 {
    let r = ((at % size) + size) % size;
    let repeat = (at - r) / size;
    if mirror && (repeat & 1) != 0 {
        return size - 1 - r;
    }
    return r;
}

// The point of a texture at `at` of its size `level`: red, green,
// blue and how solid, each 0 to 255.
fn one(f: Filled, at: vec2<i32>, level: u32) -> vec4<f32> {
    let flags = f.t0.w;
    let size = vec2<i32>(f.t1.xy >> vec2<u32>(level));
    let x = i32(f.t0.y >> level) + within(at.x, size.x, (flags & 0x200u) != 0u);
    let y = i32(f.t0.z >> level) + within(at.y, size.y, (flags & 0x400u) != 0u);
    var p = 0u;
    if x < (2048 >> level) && y < (1024 >> level) {
        p = textureLoad(sheets, vec2<i32>(x, i32(f.t0.x) * (1024 >> level) + y), i32(level)).r;
    }
    let kind = (flags >> 1u) & 3u;
    var c: vec4<u32>;
    if kind == 1u {
        c = vec4<u32>((p >> 12u) & 15u, (p >> 8u) & 15u, (p >> 4u) & 15u, p & 15u) * 17u;
        if (flags & 0x1000u) == 0u {
            // The low four bits are not how solid
            // (`model3::scene::Points::Threes`).
            c.a = 255u;
        }
    } else if kind == 2u {
        let first = (flags >> 4u) & 15u;
        let grey = ((p >> first) & 15u) * 17u;
        c = vec4<u32>(grey, grey, grey, 255u);
        if (flags & 0x1000u) != 0u {
            c.a = ((p >> ((flags >> 13u) & 15u)) & 15u) * 17u;
        } else if (flags & 0x800u) != 0u && grey == 255u {
            // Four bits that are 15, where the see-through bit counts
            // (`model3::draw::seen`).
            c.a = 0u;
        }
    } else if kind == 3u {
        let grey = (p >> ((flags >> 4u) & 15u)) & 255u;
        c = vec4<u32>(grey, grey, grey, 255u);
        if (flags & 0x800u) != 0u && grey == 255u {
            c.a = 0u;
        }
    } else {
        c = vec4<u32>(((p >> 10u) & 31u) * 255u / 31u, ((p >> 5u) & 31u) * 255u / 31u, (p & 31u) * 255u / 31u, 255u);
        if (flags & 0x800u) != 0u && (p & 0x8000u) != 0u {
            c.a = 0u;
        }
    }
    return vec4<f32>(c);
}

// The four points of a texture's size `level` round the place, mixed
// by how near each is: red, green and blue, each times how solid, and
// how solid. `whole`: every point counts as solid
// (`model3::draw::around`).
fn around(f: Filled, level: u32, whole: bool) -> vec4<f32> {
    let place = f.tex.xy / (f32(f.t1.z) * f32(1u << level)) - 0.5;
    let corner = floor(place);
    let part = place - corner;
    let at = vec2<i32>(corner);
    var sum = vec4<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let d = vec2<i32>(k & 1, k >> 1u);
        let share = mix(1.0 - part.x, part.x, f32(d.x)) * mix(1.0 - part.y, part.y, f32(d.y));
        var p = one(f, at + d, level);
        if whole {
            p.a = 255.0;
        }
        sum += vec4<f32>(p.rgb * p.a, p.a) * share;
    }
    return sum;
}

// Whether a texture is there as its size `level` sees it, by its full
// size: of the full size's points under one point of that size, at
// sixteen places four to a side, half or more are not see-through
// (`model3::draw::there`).
fn there(f: Filled, level: u32) -> bool {
    let unit = f32(f.t1.z);
    let step = unit * f32(1u << level) / 4.0;
    var solid = 0u;
    for (var k = 0; k < 16; k++) {
        let by = vec2<f32>(f32(k % 4), f32(k / 4)) - 1.5;
        let at = vec2<i32>(floor((f.tex.xy + by * step) / unit));
        if one(f, at, 0u).a != 0.0 {
            solid += 1u;
        }
    }
    return solid >= 8u;
}

// The darkest band's halftone (the Model 2 look's, `raster.wgsl`
// `toon_ink`): a rotated grid of ink dots in screen space, a dot's area
// the coverage asked for, growing with how `dark` the point is.
fn halftone(lit: vec3<f32>, dark: f32, at: vec2<f32>) -> vec3<f32> {
    let c = cos(frame.half.z);
    let s = sin(frame.half.z);
    let r = vec2<f32>(at.x * c + at.y * s, -at.x * s + at.y * c) / frame.half.y;
    let d = length(fract(r) - 0.5);
    let cover = clamp(frame.half.x * mix(1.0, 0.25 + 1.5 * dark, frame.half.w), 0.0, 0.78);
    let radius = sqrt(cover / 3.14159265);
    let aa = 0.75 / frame.half.y;
    return floor(mix(lit, frame.ink.xyz * 255.0, smoothstep(radius + aa, radius - aa, d)));
}

// Red, green, blue and how solid, each 0 to 255.
fn paint(f: Filled) -> vec4<f32> {
    var c = vec4<u32>(255u, 255u, 255u, 255u);
    let flags = f.t0.w;
    // How far the texture goes in a pixel: the short way of the patch
    // a pixel covers, or its long way over 4 if that is more
    // (`model3::draw::reach`; a picture drawn bigger gets the bigger
    // sizes).
    let across = dpdx(f.tex.xy);
    let down = dpdy(f.tex.xy);
    let sum = dot(across, across) + dot(down, down);
    let area = abs(across.x * down.y - across.y * down.x);
    var by = 0.0;
    if sum > 0.0 {
        let part = min(2.0 * area / sum, 1.0);
        let long = sqrt(sum * 0.5 * (1.0 + sqrt(1.0 - part * part)));
        by = max(area / long, long / SLANT);
    }
    if (flags & 1u) != 0u {
        let unit = f32(f.t1.z);
        // Which of its sizes (`scene::Texture::level`).
        let smallest = min(firstLeadingBit(max(min(f.t1.x, f.t1.y), 2u)) - 1u, LEVELS - 1u);
        var level = 0u;
        if by / unit > 1.0 {
            level = min(u32(log2(by / unit) + 0.5), smallest);
        }
        var sum = around(f, level, false);
        // Where the see-through bit counts, a smaller size gives the
        // colour and the full size says whether the point is there
        // (`model3::draw::texel`, `there`).
        if (flags & 0x806u) == 0x800u && level > 0u {
            if !there(f, level) {
                sum = vec4<f32>(0.0);
            } else {
                if sum.a <= 0.0 {
                    sum = around(f, level, true);
                }
                sum = vec4<f32>(sum.rgb / sum.a * 255.0, 255.0);
            }
        }
        if sum.a <= 0.0 {
            c = vec4<u32>(0u);
        } else {
            var solid = sum.a;
            let kind = (flags >> 1u) & 3u;
            if kind == 0u || kind == 3u || (flags & 0x1000u) == 0u {
                solid = select(0.0, 255.0, solid >= 127.5);
            }
            c = vec4<u32>(vec4<f32>(sum.rgb / sum.a, solid) + 0.5);
        }
    }
    let solid = c.a * u32(f.colour.a) / 32u;
    // The highlight is white, over the colour.
    var white = 0.0;
    if f.shine > 0.0 {
        white = 255.0 * f.shine * pow(clamp(f.tex.w, 0.0, 1.0), SHINE_POWER);
    }
    // The share of the colour: the polygon's one share as it is, where
    // the software picture has exactly that (`m3::one_share`).
    var share = f.tex.z;
    if f.t1.w != 0u {
        share = bitcast<f32>(f.t1.w);
    }
    // The Comic look's bands (`toon`), and how deep into the darkest.
    var dark = 0.0;
    if frame.toon.x >= 2.0 {
        let n = frame.toon.x;
        var t = (share - frame.toon.z) / (1.0 - frame.toon.z);
        t = clamp(0.85 + (t - 0.85) * max(frame.ink.w, 0.5), 0.0, 0.9999);
        let k = floor(t * n);
        share = frame.toon.y + (1.0 - frame.toon.y) * k / (n - 1.0);
        if k == 0.0 {
            dark = max(1.0 - t * n, 0.001);
        }
    }
    var lit = min(floor(vec3<f32>(c.rgb) * f.colour.rgb * share + white), vec3<f32>(255.0));
    // The view's haze over it.
    if f.haze.w > 0.0 {
        // `f.at.w` is one over the depth.
        let haze = clamp(f.haze.y + f.haze.z / f.at.w, 0.0, f.haze.w);
        let packed = u32(f.haze.x);
        let to = vec3<f32>(f32(packed >> 16u), f32((packed >> 8u) & 255u), f32(packed & 255u));
        if haze > 0.0 {
            lit = floor(mix(lit, to, haze));
        }
    }
    if dark > 0.0 && frame.half.x > 0.0 {
        lit = halftone(lit, dark, f.at.xy);
    }
    return vec4<f32>(lit, f32(solid));
}

// The points a polygon covers wholly: they hide what is behind.
@fragment
fn fs_solid(f: Filled) -> @location(0) vec4<f32> {
    let p = paint(f);
    if p.a != 255.0 {
        discard;
    }
    return vec4<f32>(p.rgb / 255.0, 1.0);
}

// The points it covers in part: mixed with what is behind.
@fragment
fn fs_mixed(f: Filled) -> @location(0) vec4<f32> {
    let p = paint(f);
    if p.a == 0.0 || p.a == 255.0 {
        discard;
    }
    // The software picture's mix is in whole numbers, and what is over
    // a level is dropped (`model3::draw`'s `Canvas::triangle`). A GPU's
    // own mixing rounds, and to its own rule, so it is done here, with
    // what is behind read from a copy of the picture. (The half is for
    // a division that comes out a hair under a whole number.)
    let under = floor(textureLoad(behind, vec2<i32>(f.at.xy), 0).rgb * 255.0 + 0.5);
    let mixed = floor((p.rgb * p.a + under * (255.0 - p.a) + 0.5) / 255.0);
    return vec4<f32>(mixed / 255.0, 1.0);
}

// The same, mixed by the GPU (`m3::TURNS`): the colour comes times how
// solid it is, less the half a level that makes the GPU's rounding the
// whole numbers' above, but for a hair.
@fragment
fn fs_blended(f: Filled) -> @location(0) vec4<f32> {
    let p = paint(f);
    if p.a == 0.0 || p.a == 255.0 {
        discard;
    }
    return vec4<f32>((p.rgb * p.a / 255.0 - 0.498) / 255.0, p.a / 255.0);
}

// The Comic look's ID pass (`gpu::look`'s ink pass reads it): where a
// point is wholly covered, which texture or colour covers it (a number,
// 0 for none) with a full line weight, and its 1/z.
struct Ids {
    @location(0) id: vec2<u32>,
    @location(1) iz: f32,
}

@fragment
fn fs_id(f: Filled) -> Ids {
    let p = paint(f);
    if p.a != 255.0 {
        discard;
    }
    var id: u32;
    if (f.t0.w & 1u) != 0u {
        // The texture's place (sheet, x, y) and its kind, as a number.
        let h = (f.t0.x * 0x9E3779B1u) ^ (f.t0.y * 0x85EBCA77u) ^ (f.t0.z * 0xC2B2AE3Du) ^ ((f.t0.w & 0xff6u) * 0x27D4EB2Fu);
        id = 2u + h % 0x7ffffeu;
    } else {
        // A colour: five bits of each, as the Model 2 look's flat IDs.
        let c = vec3<u32>(clamp(f.colour.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 31.0 + 0.5);
        id = 0x800000u | (c.r << 10u) | (c.g << 5u) | c.b;
    }
    return Ids(vec2<u32>(id, 16u), f.at.w);
}
