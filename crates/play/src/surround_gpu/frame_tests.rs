//! The frame drawn by the shader (`surround_frame.wgsl`) against the picture
//! the CPU composed before it (`bezel_frame::compose_in`), on synthetic art
//! (made in `bezel_frame::testkit`; never a real frame).

use super::tests::{gpu, job, read, target};
use super::*;
use crate::bezel_frame::{testkit, Draw, Fill, Frame, Layout, Lighting, Plan, Wide};
use bezel::layout::Row;

/// One window the frame is drawn in.
#[derive(Clone, Copy)]
struct Case {
    name: &'static str,
    art: [usize; 2],
    sidecar: &'static str,
    size: [u32; 2],
    wide: Wide,
    /// The picture's aspect: the window's, unless this says.
    aspect: Option<f32>,
    mode: Mode,
    fill: Option<Fill>,
}

const WINGS: &str = "wing = both Wing.png\nmarquee = Sign.png\n";
const KEEP: &str = "keep = top 60-130, 300-420\nkeep = bottom 150-250, 400-470\n";
const GLOSS: &str = "gloss = mask.png\n";

fn case(name: &'static str, size: [u32; 2]) -> Case {
    Case { name, art: [640, 480], sidecar: "", size, wide: Wide::AsMade, aspect: None, mode: Mode::Both, fill: None }
}

/// The matrix: nine slices (`sliced`), as made, the plain frame, kept spans, each fill at
/// 16:9, 21:9 and 32:9, a marquee, a gloss mask and art scaled down on load.
fn cases() -> Vec<Case> {
    let mut v = vec![
        Case { aspect: Some(1.316), mode: Mode::Both, ..case("made, spill", [400, 304]) },
        Case { aspect: Some(1.316), mode: Mode::Art, ..case("made, backdrop", [400, 304]) },
        Case { mode: Mode::Both, ..case("stretch 4:3, spill", [400, 300]) },
        Case { wide: Wide::Frame, mode: Mode::Both, ..case("frame only 16:9, spill", [480, 270]) },
        Case { wide: Wide::Frame, mode: Mode::Art, ..case("frame only 21:9, backdrop", [560, 240]) },
        Case { sidecar: KEEP, mode: Mode::Both, ..case("keep spans 21:9, spill", [560, 240]) },
        Case { sidecar: KEEP, mode: Mode::Art, ..case("keep spans 16:9, backdrop", [480, 270]) },
        Case { sidecar: GLOSS, mode: Mode::Both, ..case("gloss 21:9, spill", [560, 240]) },
        Case { art: [4200, 2100], sidecar: KEEP, mode: Mode::Both, ..case("art over 4096, 21:9", [560, 240]) },
        Case { art: [4200, 2100], mode: Mode::Art, ..case("art over 4096, 16:9 backdrop", [480, 270]) },
    ];
    for (aspect, size) in [("16:9", [480, 270]), ("21:9", [560, 240]), ("32:9", [640, 180])] {
        for (fill, name) in [(Fill::Dark, "dark"), (Fill::Spill, "spill"), (Fill::Wings, "wings")] {
            let sidecar = if fill == Fill::Wings { WINGS } else { "" };
            let n: &'static str = Box::leak(format!("{name} {aspect}").into_boxed_str());
            let mode = if fill == Fill::Wings && aspect != "32:9" { Mode::Art } else { Mode::Both };
            v.push(Case { sidecar, fill: Some(fill), mode, ..case(n, size) });
            if fill == Fill::Dark {
                let n: &'static str = Box::leak(format!("{name} {aspect}, backdrop").into_boxed_str());
                v.push(Case { fill: Some(fill), mode: Mode::Art, ..case(n, size) });
            }
        }
    }
    v
}

fn built(c: &Case) -> (Frame, Plan, [u32; 2], bool) {
    let f = testkit::frame(c.art, c.sidecar);
    let [w, h] = c.size;
    let pa = c.aspect.unwrap_or(w as f32 / h as f32);
    let plan = f.plan_fill(c.wide, pa, c.mode, c.fill).expect("a plan");
    (f, plan, c.size, !c.mode.spill())
}

/// The layout the reference pictures were composed with: nine slices, the edges stretched to
/// the picture, `keep` spans at their size, and the picture held to 4/3 (and a hair) of the
/// art's window. The player has no such layout any more; the pictures are still the only ones
/// of the fills, wings, marquee and gloss not made by the shader itself. With it, the picture
/// and the marquee's height. None where the frame is as made or plain.
fn sliced(c: &Case, f: &Frame, plan: &mut Plan) -> Option<(Layout, [u32; 4], f32)> {
    let art = f.art_for_test();
    let win = art.win;
    let [w, h] = c.size.map(|v| v as f32);
    let asked = c.aspect.unwrap_or(w / h);
    if c.wide != Wide::AsMade || (asked / win.aspect() - 1.0).abs() < 0.04 {
        return None;
    }
    let pa = asked.min(win.aspect() * (4.0 / 3.0 + 0.01));
    (plan.aspect, plan.capped) = (pa, pa < asked - 1e-3);
    let [aw, ah] = art.size.map(|v| v as f32);
    let k = aw / c.art[0] as f32;
    let keep = f.sidecar_for_test().keep.clone().map(|b| b.into_iter().map(|s| s.map(|v| v * k)).collect::<Vec<_>>());
    let lay = |h: f32| {
        let (bw, bh) = (aw - win.x1 + win.x0, ah - win.y1 + win.y0);
        let mut s = (w / aw).min(h / ah);
        let (full, mut shrink) = (s, 1.0);
        while shrink > 0.5 && (h - bh * full * shrink).min((w - bw * full * shrink) / pa) < 0.72 * h {
            shrink -= 0.02;
        }
        s *= shrink;
        let art_r = win.r.min((win.x1 - win.x0).min(win.y1 - win.y0) / 2.0);
        let r = art_r * s;
        let ph = (h - bh * s).min((w - bw * s) / pa);
        let pw = ph * pa;
        let fr = [(w - pw - bw * s) / 2.0, (h - ph - bh * s) / 2.0, pw + bw * s, ph + bh * s];
        let pic = [fr[0] + win.x0 * s, fr[1] + win.y0 * s, pw, ph];
        let x = [fr[0], pic[0] + r, pic[0] + pw - r, fr[0] + fr[2]];
        let y = [fr[1], pic[1] + r, pic[1] + ph - r, fr[1] + fr[3]];
        let u = [0.0, (win.x0 + art_r) / aw, (win.x1 - art_r) / aw, 1.0];
        let v = [0.0, (win.y0 + art_r) / ah, (win.y1 - art_r) / ah, 1.0];
        let row = |j: usize| {
            let spans: &[[f32; 2]] = [&keep[0][..], &[], &keep[1][..]][j];
            let inner = keep_edges(spans, u[1] * aw, u[2] * aw, x[1], x[2], s, aw);
            let edges = |a: [f32; 4], i: usize| {
                [a[0], a[1]].into_iter().chain(inner.iter().map(|e| e[i])).chain([a[2], a[3]]).collect::<Vec<_>>()
            };
            Row { y: [y[j], y[j + 1]], v: [v[j], v[j + 1]], x: edges(x, 0), u: edges(u, 1) }
        };
        Layout { pic, fr, x, y, u, v, rad: r, follow: (0..3).map(row).collect() }
    };
    // The marquee's band: with wings on a held picture, 12% of the height at most.
    let whole = lay(h);
    let mut top = 0.0;
    if c.sidecar.contains("marquee") && plan.fill == Fill::Wings && (plan.capped || whole.fr[0] >= w * 0.2) {
        top = (h * 0.12).min(whole.fr[2] * 0.6 / (600.0 / 50.0)).floor();
    }
    let mut l = lay(h - top);
    l.pic[1] += top;
    l.fr[1] += top;
    l.y.iter_mut().for_each(|y| *y += top);
    l.follow.iter_mut().for_each(|r| r.y.iter_mut().for_each(|y| *y += top));
    // Wings need room beside the frame, or a held picture.
    if plan.fill == Fill::Wings && !plan.capped && whole.fr[0] < w * 0.05 {
        plan.fill = plan.base;
    }
    let ph = l.pic[3].round().max(1.0);
    let pw = (ph * pa).round();
    let left = (l.pic[0] + l.pic[2] / 2.0 - pw / 2.0).round().max(0.0);
    let pic = [left, l.pic[1].round(), pw, ph].map(|v| v as u32);
    Some((l, pic, top))
}

/// The inner edges of a band's middle column that keep `spans` (art pixels) at scale `s` and
/// stretch the rest (`sliced`).
fn keep_edges(spans: &[[f32; 2]], a: f32, b: f32, x1: f32, x2: f32, s: f32, aw: f32) -> Vec<[f32; 2]> {
    let mut sp: Vec<[f32; 2]> = spans.iter().map(|p| [p[0].max(a), p[1].min(b)]).filter(|p| p[1] > p[0]).collect();
    sp.sort_by(|p, q| p[0].total_cmp(&q[0]));
    let mut merged: Vec<[f32; 2]> = Vec::new();
    for p in sp {
        match merged.last_mut() {
            Some(m) if p[0] <= m[1] => m[1] = m[1].max(p[1]),
            _ => merged.push(p),
        }
    }
    let kept: f32 = merged.iter().map(|p| p[1] - p[0]).sum();
    let gaps = (b - a) - kept;
    if merged.is_empty() || gaps < 1.0 {
        return Vec::new();
    }
    let g = (x2 - x1 - kept * s) / gaps;
    if g < 0.2 * s {
        return Vec::new();
    }
    let (mut x, mut at) = (x1, a);
    let mut out = Vec::new();
    for p in merged {
        x += (p[0] - at) * g;
        out.push([x, p[0] / aw]);
        x += (p[1] - p[0]) * s;
        out.push([x, p[1] / aw]);
        at = p[1];
    }
    out
}

/// The shader's picture of `draw`: premultiplied RGBA, and the gloss mask's
/// two channels (RGBA with red and green only) when there is one.
fn render(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    f: &Frame,
    plan: Plan,
    size: [u32; 2],
    backdrop: bool,
) -> Rendered {
    let draw = f.draw(plan, size[0], size[1], backdrop).expect("a frame for this size");
    render_draw(device, queue, draw, f.picture(plan, size[0], size[1]), size)
}

fn render_draw(device: &wgpu::Device, queue: &wgpu::Queue, mut draw: Draw, pic: [u32; 4], size: [u32; 2]) -> Rendered {
    let [w, h] = size;
    let mut s = Surround::new(device, wgpu::TextureFormat::Rgba8Unorm);
    let t = target(device, queue, w, h, |_, _| [0; 4]);
    let mut j = job(Mode::Art);
    j.pic = pic;
    // The whole window is drawn, not just the borders.
    draw.middle = true;
    let seams = draw.seams();
    let has_gloss = draw.gloss;
    j.frame = Some(draw);
    s.draw(device, queue, &t, &j);
    let rgba = read(device, queue, &t);
    let gloss = has_gloss.then(|| render_gloss(device, queue, &s, size));
    Rendered { rgba, gloss, seams }
}

struct Rendered {
    rgba: Vec<u8>,
    gloss: Option<Vec<u8>>,
    seams: [Vec<f32>; 2],
}

/// The mask's value at each pixel as the shader reads it (the lighting's
/// `gloss_at` texel), through a pipeline of the test's own on the pass's
/// bindings.
fn render_gloss(device: &wgpu::Device, queue: &wgpu::Queue, s: &Surround, size: [u32; 2]) -> Vec<u8> {
    let source = [
        include_str!("../surround.wgsl"),
        include_str!("../surround_frame.wgsl"),
        include_str!("../surround_light.wgsl"),
        include_str!("../../../gpu/src/curve.wgsl"),
        "@fragment fn fs_gloss(in: MainIn) -> @location(0) vec4f {
            let h = slice_hit(in.pos.xy);
            if (!h.ok) { return vec4f(0.0); }
            let m = tex_box(t_gloss, h.c, h.lo, h.hi, h.g);
            return vec4f(m.r, m.g, 0.0, 1.0);
        }",
    ]
    .concat();
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("gloss test"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&s.layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("gloss test"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_gloss"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8Unorm,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    let out = target(device, queue, size[0], size[1], |_, _| [0; 4]);
    let out_view = view(&out);
    let mut enc = device.create_command_encoder(&Default::default());
    {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &out_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &s.main_binds[s.cur].as_ref().expect("drawn").1, &[]);
        pass.draw(0..3, 0..1);
    }
    queue.submit([enc.finish()]);
    read(device, queue, &out)
}

/// How far two pictures are apart (premultiplied channels, 0 to 255).
#[derive(Debug, Default)]
struct Diff {
    /// The largest difference anywhere, and the largest away from seams.
    max_all: u32,
    max: u32,
    /// Where the largest (away from seams) is, and its two pixels.
    at: (u32, u32),
    pair: ([u8; 4], [u8; 4]),
    mean: f64,
    /// Pixels away from seams differing by more than `TOL`.
    over: usize,
    total: usize,
}

/// What is allowed: the shader's exact area average and the CPU's, both
/// rounded to 8 bits, differ by at most this many 255ths a channel
/// (premultiplied) anywhere, slice seams included (measured: 1). The gloss
/// mask goes through a division by the feathered alpha and is allowed more.
const TOL: u32 = 2;
const GLOSS_TOL: u32 = 4;

fn compare(gpu: &[u8], cpu: &[u8], w: u32, seams: &[Vec<f32>; 2], tol: u32) -> Diff {
    let mut d = Diff::default();
    let near = |v: f32, list: &[f32]| list.iter().any(|e| (v - e).abs() <= 1.0);
    let mut sum = 0u64;
    for (i, (g, c)) in gpu.as_chunks::<4>().0.iter().zip(cpu.as_chunks::<4>().0).enumerate() {
        let (x, y) = (i as u32 % w, i as u32 / w);
        // Over a picture (alpha 0) the pass shows no colour: only what the alpha covers.
        let c = [c[0].min(c[3]), c[1].min(c[3]), c[2].min(c[3]), c[3]];
        let diff = (0..4).map(|k| (g[k] as i32 - c[k] as i32).unsigned_abs()).max().expect("channels");
        let seam = near(x as f32 + 0.5, &seams[0]) || near(y as f32 + 0.5, &seams[1]);
        d.max_all = d.max_all.max(diff);
        d.total += 1;
        if seam {
            continue;
        }
        sum += diff as u64;
        if diff > d.max {
            d.max = diff;
            d.at = (x, y);
            d.pair = (*g, c);
        }
        if diff > tol {
            d.over += 1;
        }
    }
    d.mean = sum as f64 / d.total as f64;
    d
}

fn report(name: &str, what: &str, d: &Diff) {
    eprintln!(
        "{name:34} {what:6} max {:3} (anywhere {:3}) mean {:.3} over tolerance: {} of {} at {:?} {:?}",
        d.max, d.max_all, d.mean, d.over, d.total, d.at, d.pair
    );
}

/// What the CPU composition drew for a case (premultiplied RGBA), and the
/// gloss mask's value where the mask is there (red: its value; green: 255
/// where the composed mask's alpha reaches half, else 0).
struct Want {
    frame: Vec<u8>,
    gloss: Option<Vec<u8>>,
}

/// The mask's value where there is art, as the lighting reads it (red over
/// alpha). The composed mask is feathered with the frame, which scales both
/// and leaves the ratio; where its alpha is under half the ratio is noise.
fn ratio(r: u8, a: u8) -> u8 {
    (r as f32 / a.max(1) as f32 * 255.0).round().min(255.0) as u8
}

fn reference_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/surround_gpu/frame_refs")
}

fn slug(name: &str) -> String {
    name.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect()
}

/// The shader's picture of a case against `want`: the frame, and its gloss
/// mask where it has one.
fn check(device: &wgpu::Device, queue: &wgpu::Queue, c: &Case, want: &Want, worst: &mut Diff) {
    let (f, mut plan, size, backdrop) = built(c);
    let got = match sliced(c, &f, &mut plan) {
        Some((l, pic, top)) => {
            let draw = f.draw_laid(plan, size[0], size[1], backdrop, (l, pic, top)).expect("a frame for this size");
            render_draw(device, queue, draw, pic, size)
        }
        None => render(device, queue, &f, plan, size, backdrop),
    };
    let d = compare(&got.rgba, &want.frame, size[0], &got.seams, TOL);
    report(c.name, "frame", &d);
    dump(c.name, size[0], size[1], &got.rgba, &want.frame);
    if let (Some(g), Some(m)) = (&got.gloss, &want.gloss) {
        let (mut have, mut want) = (Vec::new(), Vec::new());
        for (p, w) in g.as_chunks::<4>().0.iter().zip(m.as_chunks::<4>().0) {
            let on = w[1] != 0;
            have.extend_from_slice(&[if on { ratio(p[0], p[1]) } else { 0 }, 0, 0, 255]);
            want.extend_from_slice(&[w[0], 0, 0, 255]);
        }
        let gd = compare(&have, &want, size[0], &got.seams, GLOSS_TOL);
        report(c.name, "gloss", &gd);
        dump(&format!("{} gloss", c.name), size[0], size[1], &have, &want);
        assert!(gd.over == 0 && gd.max_all <= GLOSS_TOL, "{}: the gloss mask differs: {gd:?}", c.name);
    }
    assert!(d.over == 0 && d.max_all <= TOL, "{}: {d:?}", c.name);
    worst.max = worst.max.max(d.max);
    worst.max_all = worst.max_all.max(d.max_all);
}

/// Every case of the matrix: the shader's picture is the reference's (the
/// CPU composition's, stored small in `frame_refs/`), within the filtering
/// tolerance.
#[test]
fn the_shader_draws_the_reference_frames() {
    let Some((device, queue)) = gpu(false) else { return };
    let mut worst = Diff::default();
    for c in cases() {
        let load = |what: &str| {
            let path = reference_dir().join(format!("{}{what}.png", slug(c.name)));
            let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            png::decode(&bytes).expect("a reference PNG").rgba
        };
        let want = Want { frame: load(""), gloss: c.sidecar.contains("gloss").then(|| load("-gloss")) };
        check(&device, &queue, &c, &want, &mut worst);
    }
    eprintln!("worst: {} away from seams, {} anywhere", worst.max, worst.max_all);
}

/// A frame that follows the picture (`extend` spans, folded): the shader reads each window
/// pixel of the top band from the column the layout's row says, including the spans that run
/// backwards, so the gradient in the art comes out as the CPU's map says, with no seam.
#[test]
fn a_following_frame_is_drawn_from_its_folded_rows() {
    let Some((device, queue)) = gpu(false) else { return };
    let f = testkit::frame([640, 480], "extend = top 200-300\nextend = bottom 200-300\n");
    let size = [560u32, 240];
    let plan = f.plan_sized(Wide::Follow, 2.3, false, (size[0], size[1]), Mode::Art, None).expect("a plan");
    assert_eq!(plan.fit, crate::bezel_frame::Fit::Follow);
    let got = render(&device, &queue, &f, plan, size, true);
    let l = f.layout_for_test(plan, size[0], size[1]);
    let row = &l.rows()[0];
    assert!(row.u.windows(2).any(|w| w[1] < w[0]), "a fold runs backwards: {:?}", row.u);
    // A row of the top band that is plain (art y 52 to 60 of 480, scaled to the window).
    let s = l.fr[3] / 480.0;
    let y = (l.fr[1] + 56.0 * s) as u32;
    let mut worst = 0i32;
    let mut x = (l.fr[0] + 40.0 * s).ceil();
    while x < l.fr[0] + l.fr[2] - 40.0 * s {
        let i = (0..row.x.len() - 1).find(|&i| x + 0.5 >= row.x[i] && x + 0.5 < row.x[i + 1]).expect("a piece");
        let k = (x + 0.5 - row.x[i]) / (row.x[i + 1] - row.x[i]);
        let u = (row.u[i] + k * (row.u[i + 1] - row.u[i])) * 640.0;
        let want = 40.0 + (220.0 - 40.0) * u / 640.0;
        let have = got.rgba[((y * size[0] + x as u32) * 4) as usize] as f32;
        worst = worst.max((have - want).abs().round() as i32);
        x += 1.0;
    }
    assert!(worst <= 8, "the drawn columns differ from the layout's by {worst}");
}

/// The shader's picture of a frame in a window of its own size, the whole window drawn.
fn picture_of(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    f: &Frame,
    plan: Plan,
    [w, h]: [u32; 2],
    backdrop: bool,
) -> Rendered {
    render(device, queue, f, plan, [w, h], backdrop)
}

/// At 32:9 a wing is drawn once, fading out toward its outer edge: with the spill
/// drawn there is no backdrop under it (the spill and the speed lines are what shows
/// through the wing's see-through parts, and beyond it), so the columns past the wing
/// are left clear for the surround.
#[test]
fn a_wing_is_drawn_once_and_fades_out_over_the_surround() {
    let Some((device, queue)) = gpu(false) else { return };
    let c = Case { sidecar: "wing = both Wing.png\n", fill: Some(Fill::Wings), ..case("wing", [3840, 1080]) };
    let (f, plan, size, backdrop) = built(&c);
    assert!(!backdrop);
    let got = picture_of(&device, &queue, &f, plan, size, backdrop);
    let draw = f.draw(plan, size[0], size[1], backdrop).expect("a frame");
    let (w, h) = (size[0], size[1]);
    let alpha = |x: u32, y: u32| got.rgba[((y * w + x) * 4 + 3) as usize];
    // The synthetic wing is 60 x 360: 180 pixels wide at this height.
    let ww = 180u32;
    let (left, right) = (draw.params[8].round() as u32, (draw.params[8] + draw.params[10]).round() as u32);
    assert!(left > ww * 2, "the side holds more than two wings at 32:9 ({left})");
    for y in [0, 200, h / 2, h - 1] {
        for x in [0, 1, left - ww - 1, left - 2 * ww, w - 1, right + ww + 1, right + 2 * ww] {
            assert_eq!(alpha(x, y), 0, "nothing under or beyond the wing at {x},{y}: the surround shows");
        }
    }
    // The wing is there against the frame and fades toward its outer edge.
    let y = h / 2;
    assert!(alpha(left - ww / 2, y) > 0, "wing body");
    assert!(alpha(left - 8, y) > alpha(left - ww + 8, y), "it fades out");
}

/// A seamless wing joins the frame with no shadow: its column against the frame is the
/// picture's own colour, where a panel's is the same picture darkened to 40% by the join
/// shadow.
#[test]
fn a_seamless_wing_has_no_join_shadow() {
    let Some((device, queue)) = gpu(false) else { return };
    let at_join = |sidecar: &'static str| {
        let c = Case { sidecar, fill: Some(Fill::Wings), ..case("wing", [3840, 1080]) };
        let (f, plan, size, backdrop) = built(&c);
        let got = picture_of(&device, &queue, &f, plan, size, backdrop);
        let seam = f.draw(plan, size[0], size[1], backdrop).expect("a frame").params[14] as u32;
        let i = ((size[1] / 2 * size[0] + seam - 1) * 4) as usize;
        got.rgba[i..i + 3].iter().map(|&v| v as u32).sum::<u32>()
    };
    let panel = at_join("wing = both Wing.png\n");
    let seamless = at_join("wing = both Wing.png seamless\n");
    assert!(seamless > 100, "the wing is there: {seamless}");
    assert!(panel * 100 >= seamless * 36 && panel * 100 <= seamless * 44, "panel {panel}, seamless {seamless}");
}

/// A seamless wing has the frame's rows only: above and below the frame (here under a
/// marquee's band) its edge row is not carried on.
#[test]
fn a_seamless_wing_is_clear_outside_the_frames_rows() {
    let Some((device, queue)) = gpu(false) else { return };
    let c = Case {
        sidecar: "wing = both Wing.png seamless\nmarquee = Sign.png\n",
        fill: Some(Fill::Wings),
        ..case("wing", [3840, 1080])
    };
    let (f, plan, size, backdrop) = built(&c);
    assert!(!backdrop);
    let got = picture_of(&device, &queue, &f, plan, size, backdrop);
    let draw = f.draw(plan, size[0], size[1], backdrop).expect("a frame");
    let w = size[0];
    let alpha = |x: u32, y: u32| got.rgba[((y * w + x) * 4 + 3) as usize];
    let (left, right) = (draw.params[8].round() as u32, (draw.params[8] + draw.params[10]).round() as u32);
    let top = draw.params[9].round() as u32;
    assert!(top > 4, "the marquee leaves the frame below the top: {top}");
    for x in [left - 8, right + 8] {
        assert!(alpha(x, size[1] / 2) > 0, "the wing is there at {x}");
        for y in [0, top / 2, top - 2] {
            assert_eq!(alpha(x, y), 0, "nothing of the wing above the frame at {x},{y}");
        }
    }
}

/// A wing is lit as the frame is: the room light (a dim picture dims the frame) reaches it,
/// where it used to be lit as the wall beside the frame (glow only), brighter than the
/// frame beside it.
#[test]
fn a_wing_takes_the_frames_room_light() {
    let Some((device, queue)) = gpu(false) else { return };
    let c = Case { sidecar: "wing = both Wing.png seamless\n", fill: Some(Fill::Wings), ..case("wing", [3840, 1080]) };
    let (f, plan, size, backdrop) = built(&c);
    let [w, h] = size;
    let draw = f.draw(plan, w, h, backdrop).expect("a frame");
    let (seam, side) = (draw.params[14] as u32, draw.side);
    let run = |light: Lighting| {
        let mut s = Surround::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let t = target(&device, &queue, w, h, |_, _| [0, 0, 0, 255]);
        let mut j = job(Mode::Art);
        j.pic = f.picture(plan, w, h);
        let mut d = draw.clone();
        d.middle = true;
        j.frame = Some(d);
        j.light = light;
        j.wall = side;
        s.draw(&device, &queue, &t, &j);
        let rgba = read(&device, &queue, &t);
        let lum = |x: u32| {
            let i = ((h / 2 * w + x) * 4) as usize;
            rgba[i..i + 3].iter().map(|&v| v as u32).sum::<u32>()
        };
        (lum(seam - 3), lum(seam + 3))
    };
    let (wing_off, frame_off) = run(Lighting::Off);
    let (wing_lit, frame_lit) = run(Lighting::Cabinet);
    assert!(frame_lit < frame_off, "a dark picture dims the frame: {frame_lit} < {frame_off}");
    assert!(wing_lit < wing_off, "and the wing beside it: {wing_lit} < {wing_off}");
}

/// Above and below a seamless wing is the bare wall, lit as the wall beyond the wing is, going
/// over to the frame's light: no step at the wing's outer edge or the frame's. (The player's
/// layouts leave room below only without wings, so the frame is laid out in a shorter window
/// here: a band under it as well as the marquee's above.)
#[test]
fn the_wall_above_and_below_a_seamless_wing_is_lit_as_the_wall_beside_it() {
    let Some((device, queue)) = gpu(false) else { return };
    let c = Case {
        sidecar: "wing = both Wing.png seamless\nmarquee = Sign.png\n",
        aspect: Some(16.0 / 9.0),
        fill: Some(Fill::Wings),
        mode: Mode::Art,
        ..case("wing", [3840, 1080])
    };
    let (f, plan, [w, h], backdrop) = built(&c);
    let short = h - 100;
    let l = f.layout_for_test(plan, w, short);
    let (top, bottom) = (l.fr[1].round() as u32, (l.fr[1] + l.fr[3]).round() as u32);
    let (left, right) = (l.fr[0].round() as u32, (l.fr[0] + l.fr[2]).round() as u32);
    assert!(top > 8 && bottom + 8 < h, "a band above ({top}) and below ({bottom})");
    let pic = f.picture(plan, w, short);
    let draw = f.draw_laid(plan, w, h, backdrop, (l, pic, top as f32)).expect("a frame");
    let mut s = Surround::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let t = target(&device, &queue, w, h, |_, _| [230, 230, 230, 255]);
    let mut j = job(Mode::Art);
    j.pic = pic;
    j.wall = draw.side;
    j.frame = Some(draw);
    j.light = Lighting::Showroom;
    s.draw(&device, &queue, &t, &j);
    let rgba = read(&device, &queue, &t);
    let lum = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        rgba[i..i + 3].iter().map(|&v| v as i32).sum::<i32>()
    };
    let worst = |y: u32| {
        let step = |x: u32| ((lum(x, y) - lum(x - 1, y)).abs(), x);
        (2..left + 12).chain(right - 12..w - 2).map(step).max().expect("columns")
    };
    let steps = [("above", worst(top / 2)), ("below", worst((bottom + h) / 2))];
    assert!(steps.iter().all(|s| s.1 .0 <= 6), "the largest step and its x: {steps:?}");
}

/// A wide window's "As made" frame through the player's own layout: the art is drawn as the
/// reference of its own shape has it, pixel for pixel, moved to the window's middle. (Inside
/// the frame's feathered edges, which differ with what is beside them.)
#[test]
fn a_frame_as_made_in_a_wide_window_is_the_reference_moved_to_the_middle() {
    let Some((device, queue)) = gpu(false) else { return };
    let bytes = std::fs::read(reference_dir().join("made--spill.png")).expect("the reference");
    let want = png::decode(&bytes).expect("a reference PNG").rgba;
    // The reference is 400x304, a window taller than 16:9: the 640x480 art at 5/8, standing on
    // its bottom edge, 4 px down.
    let (f, plan, size, backdrop) = built(&case("as made, wide", [640, 300]));
    assert_eq!(plan.fit, crate::bezel_frame::Fit::Made);
    let l = f.layout_for_test(plan, size[0], size[1]);
    assert_eq!(l.fr, [120.0, 0.0, 400.0, 300.0]);
    let got = render(&device, &queue, &f, plan, size, backdrop).rgba;
    let (mut worst, mut art) = (0, 0);
    for (x, y) in (24..276).flat_map(|y| (24..376).map(move |x| (x, y))) {
        let (g, r) = (((y * 640 + x + 120) * 4) as usize, (((y + 4) * 400 + x) * 4) as usize);
        art += (want[r + 3] == 255) as u32;
        for k in 0..4 {
            worst = worst.max(got[g + k].abs_diff(want[r + k].min(want[r + 3])) as u32);
        }
    }
    assert!(art > 10_000, "there is art to compare: {art}");
    assert!(worst <= TOL, "{worst}");
}

/// A fill that is dark paints the side columns and a spill leaves them to
/// the surround; the picture's opening is clear either way.
#[test]
fn each_fill_leaves_the_picture_clear_and_dark_paints_the_sides() {
    let Some((device, queue)) = gpu(false) else { return };
    for (fill, mode) in [(Fill::Dark, Mode::Both), (Fill::Spill, Mode::Both)] {
        let c = Case { fill: Some(fill), mode, ..case("sides", [3840, 1080]) };
        let (f, plan, size, backdrop) = built(&c);
        let got = picture_of(&device, &queue, &f, plan, size, backdrop);
        let alpha = |x: u32, y: u32| got.rgba[((y * size[0] + x) * 4 + 3) as usize];
        let pic = f.picture(plan, size[0], size[1]);
        assert!(pic[0] > 500);
        assert_eq!(alpha(pic[0] + pic[2] / 2, pic[1] + pic[3] / 2), 0, "{fill:?}: the picture opening stays clear");
        match fill {
            Fill::Dark => assert_eq!(alpha(10, size[1] / 2), 255, "{fill:?}: the side is painted"),
            _ => assert_eq!(alpha(10, size[1] / 2), 0, "spill: the surround draws the side"),
        }
    }
}

/// With the spill behind, the frame's outer edge fades into it; with the
/// backdrop under it, the edge is whole.
#[test]
fn the_frames_outer_edge_fades_into_the_spill() {
    let Some((device, queue)) = gpu(false) else { return };
    let size = [1280u32, 360];
    let [with, without] = [Mode::Art, Mode::Both].map(|mode| {
        let c = Case { mode, ..case("edge", size) };
        let (f, plan, size, backdrop) = built(&c);
        let got = picture_of(&device, &queue, &f, plan, size, backdrop);
        let draw = f.draw(plan, size[0], size[1], backdrop).expect("a frame");
        (got, draw.params[8])
    });
    assert!(with.1 > 2.0, "the frame is narrower than the window");
    let x0 = with.1.ceil() as u32;
    let alpha = |r: &Rendered, x: u32| r.rgba[(((size[1] / 2) * size[0] + x) * 4 + 3) as usize];
    assert_eq!(alpha(&with.0, x0), 255, "with its backdrop the edge is whole");
    assert!(alpha(&without.0, x0) < 60, "the edge starts clear: {}", alpha(&without.0, x0));
    assert!(alpha(&without.0, x0 + 6) > alpha(&without.0, x0));
    assert_eq!(alpha(&without.0, x0 + 40), 255, "inside, past the fade");
}

/// With `REMODEL_FRAME_DUMP=DIR`: each case's two pictures and their
/// difference, as PNGs over a grey ground, for looking at.
fn dump(name: &str, w: u32, h: u32, gpu: &[u8], cpu: &[u8]) {
    let Ok(dir) = std::env::var("REMODEL_FRAME_DUMP") else { return };
    let ground = |c: &[u8]| -> Vec<u8> {
        c.as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| {
                let k = 255 - p[3] as u32;
                [0, 1, 2].map(|i| (p[i] as u32 + 70 * k / 255).min(255) as u8)
            })
            .collect()
    };
    let diff: Vec<u8> = gpu
        .as_chunks::<4>()
        .0
        .iter()
        .zip(cpu.as_chunks::<4>().0)
        .flat_map(|(g, c)| {
            let d = (0..4)
                .map(|k| (g[k] as i32 - c[k].min(if k < 3 { c[3] } else { 255 }) as i32).unsigned_abs())
                .max()
                .unwrap();
            let v = (d * 8).min(255) as u8;
            [v, v, v]
        })
        .collect();
    let slug: String = name.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    let _ = std::fs::create_dir_all(&dir);
    for (what, px) in [("gpu", ground(gpu)), ("cpu", ground(cpu)), ("diff", diff)] {
        let bytes = png::encode_rgb(w as usize, h as usize, &px);
        let _ = std::fs::write(format!("{dir}/{slug}-{what}.png"), bytes);
    }
}
