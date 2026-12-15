//! The frame drawn by the shader (`surround_frame.wgsl`) against the picture
//! the CPU composed before it (`bezel_frame::compose_in`), on synthetic art
//! (made in `bezel_frame::testkit`; never a real frame).

use super::tests::{gpu, job, read, target};
use super::*;
use crate::bezel_frame::{testkit, Fill, Frame, Plan, Wide};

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
    Case { name, art: [640, 480], sidecar: "", size, wide: Wide::Stretch, aspect: None, mode: Mode::Both, fill: None }
}

/// The matrix: stretch, as made, the plain frame, keep spans, each fill at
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
    let [w, h] = size;
    let mut s = Surround::new(device, wgpu::TextureFormat::Rgba8Unorm);
    let t = target(device, queue, w, h, |_, _| [0; 4]);
    let mut j = job(Mode::Art);
    j.pic = f.picture(plan, w, h);
    let mut draw = f.draw(plan, w, h, backdrop).expect("a frame for this size");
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

/// What is allowed: filtering differences (the shader averages a few bilinear
/// taps from a mip level; the CPU averaged exact boxes) of at most this many
/// 255ths a channel, premultiplied, except within one pixel of a slice seam,
/// the frame's edges or a picture's edge, where the two may sit half a pixel
/// apart and `SEAM_TOL` holds. Measured on this matrix: 16 and 17.
const TOL: u32 = 20;
const SEAM_TOL: u32 = 28;

fn compare(gpu: &[u8], cpu: &[u8], w: u32, seams: &[Vec<f32>; 2]) -> Diff {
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
        if diff > TOL {
            d.over += 1;
        }
    }
    d.mean = sum as f64 / d.total as f64;
    d
}

fn report(name: &str, what: &str, d: &Diff) {
    eprintln!(
        "{name:34} {what:6} max {:3} (anywhere {:3}) mean {:.3} over {TOL}: {} of {} at {:?} {:?}",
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
    let (f, plan, size, backdrop) = built(c);
    let got = render(device, queue, &f, plan, size, backdrop);
    let d = compare(&got.rgba, &want.frame, size[0], &got.seams);
    report(c.name, "frame", &d);
    dump(c.name, size[0], size[1], &got.rgba, &want.frame);
    if let (Some(g), Some(m)) = (&got.gloss, &want.gloss) {
        let (mut have, mut want) = (Vec::new(), Vec::new());
        for (p, w) in g.as_chunks::<4>().0.iter().zip(m.as_chunks::<4>().0) {
            let on = w[1] != 0;
            have.extend_from_slice(&[if on { ratio(p[0], p[1]) } else { 0 }, 0, 0, 255]);
            want.extend_from_slice(&[w[0], 0, 0, 255]);
        }
        let gd = compare(&have, &want, size[0], &got.seams);
        report(c.name, "gloss", &gd);
        dump(&format!("{} gloss", c.name), size[0], size[1], &have, &want);
        assert!(gd.over == 0 && gd.max_all <= SEAM_TOL, "{}: the gloss mask differs: {gd:?}", c.name);
    }
    assert!(d.over == 0 && d.max_all <= SEAM_TOL, "{}: {d:?}", c.name);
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

/// The CPU composition itself against the shader, on the same matrix.
#[test]
fn the_shader_draws_what_the_cpu_composed() {
    let Some((device, queue)) = gpu(false) else { return };
    let mut worst = Diff::default();
    for c in cases() {
        check(&device, &queue, &c, &cpu_want(&c), &mut worst);
    }
    eprintln!("worst: {} away from seams, {} anywhere", worst.max, worst.max_all);
}

fn cpu_want(c: &Case) -> Want {
    let (f, plan, size, backdrop) = built(c);
    let (cpu, gloss) = testkit::cpu(&f, plan, size[0], size[1], backdrop);
    let frame = cpu.pixels.iter().flat_map(|p| p.to_array()).collect();
    let gloss = gloss.map(|m| {
        m.pixels
            .iter()
            .flat_map(|p| [if p.a() >= 128 { ratio(p.r(), p.a()) } else { 0 }, (p.a() >= 128) as u8 * 255, 0, 255])
            .collect()
    });
    Want { frame, gloss }
}

/// Writes the references: `cargo test -p remodel-play --release --
/// --ignored write_references` (from the CPU composition, while it exists).
#[test]
#[ignore = "writes the stored references"]
fn write_references() {
    let dir = reference_dir();
    std::fs::create_dir_all(&dir).expect("a folder");
    for c in cases() {
        let want = cpu_want(&c);
        let [w, h] = c.size;
        std::fs::write(
            dir.join(format!("{}.png", slug(c.name))),
            png::encode_rgba(w as usize, h as usize, &want.frame),
        )
        .expect("written");
        if let Some(g) = &want.gloss {
            std::fs::write(
                dir.join(format!("{}-gloss.png", slug(c.name))),
                png::encode_rgba(w as usize, h as usize, g),
            )
            .expect("written");
        }
    }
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
