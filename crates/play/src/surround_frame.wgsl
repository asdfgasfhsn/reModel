// The frame's art, drawn from its source pictures (bezel_frame.rs, `Draw`;
// docs/gpu.md, "The surround pass"). Concatenated after surround.wgsl (which
// has the Params block, the bindings and `over`-able premultiplied colours),
// used by its fs_main and by the lighting's glass and gloss.
//
// Nothing is composed on the CPU: for each baked pixel the shader finds which slice
// of the art (a nine-slice, its top and bottom bands cut again at the sidecar's
// `keep` spans) the pixel is in, and which texel of the art that is, from the
// slice edges the host lays out for this window size (FrameP). The art is
// uploaded once, premultiplied, at the size it was loaded at; a
// slice is filtered inside its own texels (no bleeding from the next slice).
// The whole bezel is worked out once for each window size into a cache the
// pass reads (`fs_bake`, `bezel_at`).
// Under the frame: the dark backdrop, or the side columns of it, and the
// wings (one panel a side, faded into the dark wall); over it, the marquee.
// The frame's outer edges feather into the spill behind.
//
// Everything is premultiplied, as the surround's blend is.

struct FrameP {
    // 1 art or 2 plain frame (0 none), the backdrop (bit 0 left columns, bit 1
    // right, bit 2 all over), the wings drawn (bit 0 left, bit 1 right), flags
    // (bit 0 gloss, 1 marquee, 2 feather, 3 feather the sides too).
    kind: vec4f,
    // The picture (whole pixels), the frame's outer rectangle, and the side
    // columns: left, right edge of the frame, the wings' seams.
    pic: vec4f,
    fr: vec4f,
    side: vec4f,
    // The backdrop's tint and the plain frame's corner radius; the plain
    // frame's colour and its outer radius; the plain frame's rounded
    // rectangle (x, y, width, height).
    tint: vec4f,
    plain: vec4f,
    po: vec4f,
    // The slices' rows: window y and art y of each edge.
    ys: vec4f,
    vs: vec4f,
    // The feather: its widths (x, y), then which edges fade.
    fe: vec4f,
    fb: vec4f,
    // Each wing: its size, its scale across (texels a pixel), whether its
    // left edge is at the frame; the shadow width and the columns each
    // draws; each panel's width at the window's height; the marquee's rectangle.
    wl: vec4f,
    wr: vec4f,
    wm: vec4f,
    ww: vec4f,
    mq: vec4f,
    // How many rows of the art there are (x).
    cnt: vec4f,
    // Each row: its window y0 and y1, its art y0 and y1; how many column edges it has.
    rows: array<vec4f, 12>,
    cnts: array<vec4f, 3>,
    // Each row's column edges, 64 a row: x in the window and x in the art (which may run
    // backwards: a folded span).
    edges: array<vec2f, 768>,
}

fn over4(s: vec4f, o: vec4f) -> vec4f {
    return s + o * (1.0 - s.a);
}

// One axis of a filter, by index `k` from its first texel: the texel and its
// weight. A pixel covering `g` texels of 1 or less is read linearly (a tent
// a texel either side of its centre), else as the exact area average of its
// box `c - g/2 .. c + g/2` (what each source texel contributes by how much of
// it the box covers), kept inside the slice `lo .. hi`: nothing bleeds in.
fn ax_n(g: f32) -> u32 {
    return select(2u, min(u32(ceil(g)) + 1u, 130u), g > 1.0);
}

fn ax_at(k: u32, c: f32, lo: f32, hi: f32, g: f32) -> vec2f {
    if (g > 1.0) {
        let a = max(c - 0.5 * g, lo);
        let b = max(min(c + 0.5 * g, hi), a + 0.0001);
        let i = floor(a) + f32(k);
        return vec2f(i, max(min(i + 1.0, b) - max(i, a), 0.0) / (b - a));
    }
    let cc = clamp(c, lo + 0.5, max(hi - 0.5, lo + 0.5));
    let i = floor(cc - 0.5) + f32(k);
    return vec2f(i, max(1.0 - abs(i + 0.5 - cc), 0.0));
}

// `t` at texel position `c`, one pixel covering `g` texels, inside the texels
// `lo`..`hi`: linear going up, the area average going down (so the frame is
// the same as one scaled on the CPU). Done once for a window size, into the
// cache the pass draws from (`fs_bake`), so the taps cost nothing a frame.
fn tex_box(t: texture_2d<f32>, c: vec2f, lo: vec2f, hi: vec2f, g: vec2f) -> vec4f {
    let nx = ax_n(g.x);
    let ny = ax_n(g.y);
    var sum = vec4f(0.0);
    for (var j = 0u; j < ny; j++) {
        let wy = ax_at(j, c.y, lo.y, hi.y, g.y);
        if (wy.y <= 0.0) { continue; }
        for (var i = 0u; i < nx; i++) {
            let wx = ax_at(i, c.x, lo.x, hi.x, g.x);
            if (wx.y <= 0.0) { continue; }
            let at = vec2i(i32(clamp(wx.x, lo.x, hi.x - 1.0)), i32(clamp(wy.x, lo.y, hi.y - 1.0)));
            sum += textureLoad(t, at, 0) * (wx.y * wy.y);
        }
    }
    return sum;
}

// Where in the art `p` falls: the texel position, the slice's texel box and
// how many texels a pixel covers.
struct Hit {
    ok: bool,
    c: vec2f,
    lo: vec2f,
    hi: vec2f,
    g: vec2f,
}

fn slice_hit(p: vec2f) -> Hit {
    var h: Hit;
    h.ok = false;
    let py = floor(p.y);
    let nr = min(u32(fp.cnt.x), 12u);
    var row = 12u;
    for (var j = 0u; j < nr; j++) {
        if (py >= fp.rows[j].x && py < fp.rows[j].y) {
            row = j;
            break;
        }
    }
    if (row == 12u) { return h; }
    let rw = fp.rows[row];
    let v0 = rw.z;
    let v1 = rw.w;
    if (v1 <= v0) { return h; }
    let y0 = rw.x;
    let gy = (v1 - v0) / (rw.y - y0);
    let px = floor(p.x);
    let n = min(u32(fp.cnts[row / 4u][row % 4u]), 64u);
    let base = row * 64u;
    for (var i = 0u; i + 1u < n; i++) {
        let a = fp.edges[base + i];
        let b = fp.edges[base + i + 1u];
        if (px >= a.x && px < b.x) {
            // A piece may run backwards (a folded span): its texel step is negative.
            if (b.y == a.y) { return h; }
            let gx = (b.y - a.y) / (b.x - a.x);
            h.ok = true;
            h.c = vec2f(a.y + (p.x - a.x) * gx, v0 + (p.y - y0) * gy);
            h.lo = vec2f(min(a.y, b.y), v0);
            h.hi = vec2f(max(a.y, b.y), v1);
            h.g = vec2f(abs(gx), gy);
            return h;
        }
    }
    return h;
}

// ---- the plain frame ("Frame only") ---------------------------------------

fn sd_round(q: vec2f, c: vec2f, hs: vec2f, r: f32) -> f32 {
    let d = abs(q - c) - hs + vec2f(r);
    return length(max(d, vec2f(0.0))) + min(max(d.x, d.y), 0.0) - r;
}

fn plain_at(p: vec2f) -> vec4f {
    let q = p - fp.po.xy;
    let sz = fp.po.zw;
    if (q.x < 0.0 || q.y < 0.0 || q.x >= sz.x || q.y >= sz.y) { return vec4f(0.0); }
    let pic = fp.pic;
    let hole = vec2f(pic.x - fp.fr.x + pic.z * 0.5, pic.y - fp.fr.y + pic.w * 0.5);
    let d_in = sd_round(q, hole, pic.zw * 0.5, fp.tint.w);
    let d_out = sd_round(q, sz * 0.5, sz * 0.5, fp.plain.w);
    let a = clamp(0.5 + d_in, 0.0, 1.0) * clamp(0.5 - d_out, 0.0, 1.0);
    // A soft top-to-bottom shade, a lit line at the opening and a dark rim outside.
    let shade = 1.15 - 0.3 * (q.y / sz.y);
    let lit = clamp(1.0 - abs(d_in / 3.0), 0.0, 1.0) * 0.5;
    let rim = (1.0 - clamp(-d_out / 2.5, 0.0, 1.0)) * 0.6;
    let c = clamp((fp.plain.rgb * shade + vec3f(255.0 * lit * 0.35)) * (1.0 - rim) + vec3f(6.0), vec3f(0.0), vec3f(255.0));
    let a8 = floor(a * 255.0) / 255.0;
    return vec4f(floor(c) / 255.0 * a8, a8);
}

// ---- under and over the frame ---------------------------------------------

// The dark, soft backdrop (tinted by the art), the picture cut out.
fn backdrop_at(p: vec2f) -> vec4f {
    let pic = fp.pic;
    if (p.x > pic.x && p.x < pic.x + pic.z && p.y > pic.y && p.y < pic.y + pic.w) { return vec4f(0.0); }
    let d = (p - pr.size * 0.5) / (pr.size * 0.5);
    let k = clamp(1.0 - 0.55 * (d.x * d.x * 0.6 + d.y * d.y * 0.9), 0.25, 1.0);
    return vec4f(floor(fp.tint.rgb * k * 1.6) / 255.0, 1.0);
}

// How much of a wing is kept `t` (0 at the frame, 1 at its outer edge) of the
// way out: all of it up to 0.65, then a smooth ramp to none.
fn wing_fade(t: f32) -> f32 {
    let u = clamp((t - 0.65) / 0.35, 0.0, 1.0);
    return 1.0 - u * u * (3.0 - 2.0 * u);
}

// The side panels: one copy of the picture scaled to the window's height, its
// inner edge against the frame, a soft shadow where the frame meets it, its
// outer part faded into the wall under it. A seamless wing (it continues the
// frame's art) is scaled to the frame's height and rows, with no shadow.
fn wing_at(p: vec2f) -> vec4f {
    let bits = u32(fp.kind.z);
    if (bits == 0u) { return vec4f(0.0); }
    let x = floor(p.x);
    var left = false;
    var j = -1.0;
    if ((bits & 1u) != 0u && x < fp.side.z && fp.side.z - 1.0 - x < fp.wm.y) {
        left = true;
        j = fp.side.z - 1.0 - x;
    } else if ((bits & 2u) != 0u && x >= fp.side.w && x - fp.side.w < fp.wm.z) {
        j = x - fp.side.w;
    }
    if (j < 0.0) { return vec4f(0.0); }
    let w = select(fp.wr, fp.wl, left);
    let ww = select(fp.ww.y, fp.ww.x, left);
    let need = select(fp.wm.z, fp.wm.y, left);
    let off = (j + 0.5) * w.z;
    // A seamless wing continues the frame's art: its rows are the frame's (the frame's top and
    // height, not the window's), so the join does not shift; it has no join shadow.
    let seamless = ((u32(fp.ww.z) >> select(1u, 0u, left)) & 1u) != 0u;
    // Its rows are only the frame's: above and below (a marquee's band) its edge rows
    // would otherwise be carried on.
    if (seamless && (p.y < fp.fr.y || p.y >= fp.fr.y + fp.fr.w)) { return vec4f(0.0); }
    let span = select(vec2f(0.0, pr.size.y), vec2f(fp.fr.y, max(fp.fr.w, 1.0)), seamless);
    let c = vec2f(select(w.x - off, off, w.w > 0.5), (p.y - span.x) * w.y / span.y);
    let g = vec2f(w.z, w.y / span.y);
    var s: vec4f;
    if (left) {
        s = tex_box(t_wl, c, vec2f(0.0), w.xy, g);
    } else {
        s = tex_box(t_wr, c, vec2f(0.0), w.xy, g);
    }
    let t = clamp(1.0 - j / fp.wm.x, 0.0, 1.0);
    // The fade is for a whole panel; a cropped one ends at the window.
    let f = select(wing_fade(j / ww), 1.0, need < ww);
    let k = select(1.0 - 0.6 * t * t, 1.0, seamless) * f;
    return vec4f(s.rgb * k, s.a * f);
}

fn marquee_at(p: vec2f) -> vec4f {
    let r = fp.mq;
    if (p.x < r.x || p.x >= r.x + r.z || p.y < r.y || p.y >= r.y + r.w) { return vec4f(0.0); }
    let ts = vec2f(textureDimensions(t_mq));
    return tex_box(t_mq, (p - r.xy) * ts / r.zw, vec2f(0.0), ts, ts / r.zw);
}

fn edge_fade(d: f32, f: f32, on: bool) -> f32 {
    if (on && f >= 1.0) {
        let t = clamp(d / f, 0.0, 1.0);
        return t * t * (3.0 - 2.0 * t);
    }
    return 1.0;
}

// The frame's outer edges fade into what is behind it: over 3% of the
// window's width, at most 40% of the border, on each edge inside the window.
// Without the sides the left and right edges stay hard (a fill covers them).
fn feather_k(p: vec2f) -> f32 {
    let fr = fp.fr;
    let x1 = fr.x + fr.z;
    let y1 = fr.y + fr.w;
    if ((u32(fp.kind.w) & 8u) == 0u && (p.x < fr.x || p.x > x1)) { return 1.0; }
    let fy = min(edge_fade(p.y - fr.y, fp.fe.y, fp.fb.z > 0.5), edge_fade(y1 - p.y, fp.fe.y, fp.fb.w > 0.5));
    let fx = min(edge_fade(p.x - fr.x, fp.fe.x, fp.fb.x > 0.5), edge_fade(x1 - p.x, fp.fe.x, fp.fb.y > 0.5));
    return min(fx, fy);
}

// The whole window's bezel at `p`, premultiplied, worked out from the sources
// (the backdrop, the wings, the frame, its feather, the marquee over it).
fn bezel_bake(p: vec2f) -> vec4f {
    let kind = u32(fp.kind.x);
    if (kind == 0u) { return vec4f(0.0); }
    let back = u32(fp.kind.y);
    let flags = u32(fp.kind.w);
    let x = floor(p.x);
    var o = vec4f(0.0);
    if ((back & 4u) != 0u || ((back & 1u) != 0u && x < fp.side.x) || ((back & 2u) != 0u && x >= fp.side.y)) {
        o = backdrop_at(p);
    }
    o = over4(wing_at(p), o);
    var f = vec4f(0.0);
    if (kind == 1u) {
        let h = slice_hit(p);
        if (h.ok) {
            f = tex_box(t_art, h.c, h.lo, h.hi, h.g);
        }
    } else {
        f = plain_at(p);
    }
    if ((flags & 4u) != 0u) {
        f = f * feather_k(p);
    }
    o = over4(f, o);
    if ((flags & 2u) != 0u) {
        o = over4(marquee_at(p), o);
    }
    return o;
}

// The sidecar's images over the art `f` (premultiplied) at `p`, in file order,
// each at its opacity: one read of the image as `fs_bake_images` baked it at
// its window size. Called outside the game's picture only, so an image never
// draws over it. Drawn before the lighting, so the frame's lighting and gloss
// treat the images as the art.
fn images_over(p: vec2f, f: vec4f) -> vec4f {
    var o = f;
    let n = min(u32(pr.strip2.y), 16u);
    // Which strip of an image outside the picture `p` is in.
    var k = 3u;
    if (p.y < pr.pic.y) { k = 0u; } else if (p.y >= pr.pic.y + pr.pic.w) { k = 1u; } else if (p.x < pr.pic.x) { k = 2u; }
    for (var i = 0u; i < n; i++) {
        let r = pr.img_rect[i];
        let b = pr.img_bake[i * 4u + k];
        if (b.z <= 0.0 || p.x < r.x || p.y < r.y || p.x >= r.x + r.z || p.y >= r.y + r.w) { continue; }
        let v = pr.img_val[i / 4u][i % 4u];
        if (v <= 0.002) { continue; }
        let at = vec2i(floor(p - strip_org(r, k).xy)) + vec2i(b.xy);
        o = over4(textureLoad(t_ibake, at, 0) * (v * wing_k(i, p)), o);
    }
    return o;
}

// An image's part in strip `k` (above the picture, below it, left, right of it in its rows)
// as whole pixels: x, y, width, height (width 0: none). The same as `image_strips` in
// surround_gpu.rs.
fn strip_org(r: vec4f, k: u32) -> vec4f {
    let pic = pr.pic;
    var x0 = max(r.x, 0.0);
    var x1 = min(r.x + r.z, pr.size.x);
    var y0 = max(r.y, 0.0);
    var y1 = min(r.y + r.w, pr.size.y);
    if (k == 0u) {
        y1 = min(y1, pic.y);
    } else if (k == 1u) {
        y0 = max(y0, pic.y + pic.w);
    } else {
        y0 = max(y0, pic.y);
        y1 = min(y1, pic.y + pic.w);
        if (k == 2u) { x1 = min(x1, pic.x); } else { x0 = max(x0, pic.x + pic.z); }
    }
    if (x1 <= x0 || y1 <= y0) { return vec4f(0.0); }
    let o = vec2f(floor(x0), floor(y0));
    return vec4f(o, ceil(x1) - o.x, ceil(y1) - o.y);
}

// An image on a wing fades where the wing does (its outer third into the wall).
fn wing_k(i: u32, p: vec2f) -> f32 {
    let side = u32(pr.img_side[i / 4u][i % 4u]);
    if (side == 0u) { return 1.0; }
    let left = side == 1u;
    let x = floor(p.x);
    let j = select(x - fp.side.w, fp.side.z - 1.0 - x, left);
    let ww = select(fp.ww.y, fp.ww.x, left);
    let need = select(fp.wm.z, fp.wm.y, left);
    return select(wing_fade(j / ww), 1.0, need < ww);
}

// One image at its window size: `fs_bake_images` draws, for each pixel of the
// images' bake, the strip of the image whose place it is in (outside the picture only), filtered from the atlas as
// the art is (the exact area average inside the image's own texels). Done when
// the window or the layout changes, not each frame.
@fragment
fn fs_bake_images(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let n = min(u32(pr.strip2.y), 16u);
    for (var i = 0u; i < n; i++) {
        for (var k = 0u; k < 4u; k++) {
            let b = pr.img_bake[i * 4u + k];
            if (b.z <= 0.0 || pos.x < b.x || pos.y < b.y || pos.x >= b.x + b.z || pos.y >= b.y + b.w) { continue; }
            let r = pr.img_rect[i];
            let s = pr.img_src[i];
            let m = pr.img_map[i];
            let p = strip_org(r, k).xy + (pos.xy - b.xy);
            if (p.x < r.x || p.y < r.y || p.x >= r.x + r.z || p.y >= r.y + r.w || s.z <= 0.0) { return vec4f(0.0); }
            return tex_box(t_img, vec2f(m.x + p.x * m.z, m.y + p.y * m.w), s.xy, s.xy + s.zw, abs(m.zw));
        }
    }
    return vec4f(0.0);
}

// The window's bezel as it was baked for this size (`fs_bake`): one read a pixel.
fn bezel_at(p: vec2f) -> vec4f {
    return textureLoad(t_cache, vec2i(floor(p)), 0);
}

// ---- the bake: the frame for one window size, into the cache -----------------
// Run when the window's size or the layout changes (the target is the window's
// size, so a pixel's position is the window's).

@fragment
fn fs_bake(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    return bezel_bake(pos.xy);
}

// How glossy the art is at each pixel, where the mask is the art (else 0).
@fragment
fn fs_bake_gloss(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let h = slice_hit(pos.xy);
    if (!h.ok) { return vec4f(0.0); }
    let m = tex_box(t_gloss, h.c, h.lo, h.hi, h.g);
    return vec4f(clamp(m.r / max(m.g, 0.004), 0.0, 1.0), 0.0, 0.0, 1.0);
}
