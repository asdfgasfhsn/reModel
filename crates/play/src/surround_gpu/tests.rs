use super::*;
use crate::bezel_frame::{Place, TexFormat, FRAME_F32};
use crate::surround::{Lamp, Layer};
use std::sync::Arc;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// A device for a test, or None (said on stderr) where there is no GPU or
/// `REMODEL_GPU_TESTS=0`.
pub(crate) fn gpu(timestamps: bool) -> Option<(wgpu::Device, wgpu::Queue)> {
    if std::env::var("REMODEL_GPU_TESTS").is_ok_and(|v| v == "0") {
        eprintln!("GPU tests off (REMODEL_GPU_TESTS=0): skipped");
        return None;
    }
    // One for all tests, never dropped: they run side by side, and the Vulkan
    // loader crashed when several instances came and went at once.
    static ADAPTER: std::sync::LazyLock<Option<wgpu::Adapter>> = std::sync::LazyLock::new(|| {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .ok()
    });
    let Some(adapter) = &*ADAPTER else {
        eprintln!("no GPU adapter: skipped");
        return None;
    };
    let want = if timestamps { crate::gputime::features() } else { wgpu::Features::empty() };
    let features = adapter.features() & want;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("surround test"),
        required_features: features,
        ..Default::default()
    }))
    .ok()?;
    Some((device, queue))
}

pub(super) fn target(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    w: u32,
    h: u32,
    f: impl Fn(u32, u32) -> [u8; 4],
) -> wgpu::Texture {
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT
        | wgpu::TextureUsages::COPY_SRC
        | wgpu::TextureUsages::COPY_DST
        | wgpu::TextureUsages::TEXTURE_BINDING;
    let t = texture(device, "test target", [w, h], FORMAT, usage);
    let f = &f;
    let px: Vec<u8> = (0..h).flat_map(|y| (0..w).flat_map(move |x| f(x, y))).collect();
    queue.write_texture(
        t.as_image_copy(),
        &px,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None },
        t.size(),
    );
    t
}

pub(super) fn read(device: &wgpu::Device, queue: &wgpu::Queue, t: &wgpu::Texture) -> Vec<u8> {
    let (w, h) = (t.width(), t.height());
    let row = (w * 4).div_ceil(256) * 256;
    let buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("test readback"),
        size: (row * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        t.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
        },
        t.size(),
    );
    queue.submit([enc.finish()]);
    buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    let _ = device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
    let data = buf.slice(..).get_mapped_range().expect("mapped");
    (0..h as usize).flat_map(|y| data[y * row as usize..y * row as usize + (w * 4) as usize].to_vec()).collect()
}

fn at(px: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * w + x) * 4) as usize;
    [px[i], px[i + 1], px[i + 2], px[i + 3]]
}

/// 320 x 240 with the picture in the middle 160 columns: blue sky over a
/// grey road, black round it.
fn scene(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::Texture {
    target(device, queue, 320, 240, |x, y| {
        if (80..240).contains(&x) {
            if y < 120 {
                [0, 0, 255, 255]
            } else {
                [128, 128, 128, 255]
            }
        } else {
            [0, 0, 0, 255]
        }
    })
}

pub(super) fn job(mode: Mode) -> Job {
    Job {
        mode,
        rows: true,
        tube: (0.0, 0.0),
        pic: [80, 0, 160, 240],
        spec: Arc::new(Spec::default()),
        game: "test",
        frame: None,
        lamps: Vec::new(),
        signals: Signals::default(),
        light: Lighting::Off,
        strip: None,
        snap: true,
        dt: None,
        paused: false,
        wall: 0.0,
    }
}

/// Streaks alone draw no spill (so no backdrop is left to it, and no copy is
/// asked for the spill); with the rows turned on (Edge glow On, or the
/// `wide = spill` boost) the spill is rows.
#[test]
fn a_streaks_only_job_draws_no_spill() {
    let mut j = job(Mode::Both);
    j.spec = Arc::new(Spec { layers: vec![Layer::Streaks], ..Spec::default() });
    j.rows = false;
    assert!(j.spill_style().is_none() && j.streaks());
    j.rows = true;
    assert_eq!(j.spill_style(), Some(crate::surround::SpillStyle::Rows));
    let off = job(Mode::Art);
    assert!(off.spill_style().is_none() && !off.streaks());
}

/// A frame (`Draw`) that puts `img` (the window's size, premultiplied) on the
/// window pixel for pixel: one slice mapped one to one, no feather, nothing
/// else. `gloss`: a mask the same way (its red is its luma times alpha).
pub(super) fn draw_of(img: &Image, gloss: Option<&Image>) -> Draw {
    static IDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1_000_000);
    let [w, h] = img.pixels.size;
    let bytes = |i: &Image| i.pixels.as_raw().to_vec();
    let gloss_tex = gloss.map(|g| {
        let rg: Vec<u8> = g.pixels.pixels.iter().flat_map(|c| [c.r(), c.a()]).collect();
        crate::bezel_frame::Tex::chain([w, h], TexFormat::Rg, rg)
    });
    let sources = crate::bezel_frame::Sources {
        id: IDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        art: Some(crate::bezel_frame::Tex::chain([w, h], TexFormat::Rgba, bytes(img))),
        gloss: gloss_tex,
        wings: [None, None],
        marquee: None,
        images: None,
        sidecar: String::new(),
        depth: 0.0,
    };
    let (wf, hf) = (w as f32, h as f32);
    let mut p = [0.0f32; FRAME_F32];
    p[0] = 1.0;
    p[3] = gloss.is_some() as u8 as f32;
    p[8..12].copy_from_slice(&[0.0, 0.0, wf, hf]);
    p[28..32].copy_from_slice(&[0.0, 0.0, hf, hf]);
    p[32..36].copy_from_slice(&[0.0, 0.0, hf, hf]);
    // One row, the whole image, its columns [0, w].
    p[64] = 1.0;
    p[crate::bezel_frame::P_ROWS..crate::bezel_frame::P_ROWS + 4].copy_from_slice(&[0.0, hf, 0.0, hf]);
    p[crate::bezel_frame::P_COUNTS] = 2.0;
    p[crate::bezel_frame::P_EDGES..crate::bezel_frame::P_EDGES + 4].copy_from_slice(&[0.0, 0.0, wf, wf]);
    Draw {
        sources: Arc::new(sources),
        params: Arc::new(p),
        middle: false,
        side: 0.0,
        gloss: gloss.is_some(),
        images: Vec::new(),
        lamp_clips: Vec::new(),
    }
}

fn frame_round(w: usize, h: usize, pic: [u32; 4]) -> Draw {
    draw_of(&frame_round_img(w, h, pic), None)
}

/// A grey opaque frame with the picture's rectangle cut out.
fn frame_round_img(w: usize, h: usize, pic: [u32; 4]) -> Image {
    let mut img = egui::ColorImage::filled([w, h], egui::Color32::from_gray(110));
    for y in pic[1] as usize..(pic[1] + pic[3]) as usize {
        for x in pic[0] as usize..(pic[0] + pic[2]) as usize {
            img.pixels[y * w + x] = egui::Color32::TRANSPARENT;
        }
    }
    Image { id: 3, pixels: Arc::new(img) }
}

fn transparent(w: usize, h: usize) -> Draw {
    draw_of(&Image { id: 1, pixels: Arc::new(egui::ColorImage::filled([w, h], egui::Color32::TRANSPARENT)) }, None)
}

/// Spill carries the picture's own rows outwards: sky stays sky, road stays
/// road, fading with distance; the picture itself is not touched.
#[test]
fn spill_carries_the_rows_outwards() {
    let Some((device, queue)) = gpu(false) else { return };
    let mut s = Surround::new(&device, FORMAT);
    let t = scene(&device, &queue);
    s.draw(&device, &queue, &t, &job(Mode::Spill));
    let px = read(&device, &queue, &t);
    let sky = at(&px, 320, 70, 40);
    let road = at(&px, 320, 70, 200);
    assert!(sky[2] > 100 && sky[0] < 60, "sky stays sky: {sky:?}");
    assert!(road[0] > 40 && road[0].abs_diff(road[2]) < 25, "road stays road: {road:?}");
    let far = at(&px, 320, 2, 40);
    assert!(far[2] < sky[2], "dimmer with distance: {far:?} vs {sky:?}");
    assert!(far[2] > 0, "but not gone");
    // Right side too, and the picture is as it was.
    assert!(at(&px, 320, 250, 40)[2] > 100);
    assert_eq!(at(&px, 320, 160, 40), [0, 0, 255, 255]);
    assert_eq!(at(&px, 320, 160, 200), [128, 128, 128, 255]);
    // Ambient makes light too.
    let mut s = Surround::new(&device, FORMAT);
    let t = scene(&device, &queue);
    let mut j = job(Mode::Spill);
    Arc::make_mut(&mut j.spec).layers.push(Layer::Spill(SpillStyle::Ambient));
    s.draw(&device, &queue, &t, &j);
    let px = read(&device, &queue, &t);
    assert!(at(&px, 320, 70, 40)[2] > 40);
}

/// Art alone leaves a picture and a see-through frame as they were; an
/// opaque patch of the frame replaces what is under it; Both draws it over
/// the spill.
#[test]
fn the_frame_is_drawn_over_the_picture_and_the_spill() {
    let Some((device, queue)) = gpu(false) else { return };
    let mut s = Surround::new(&device, FORMAT);
    let before = read(&device, &queue, &scene(&device, &queue));
    let t = scene(&device, &queue);
    let mut j = job(Mode::Art);
    j.frame = Some(transparent(320, 240));
    s.draw(&device, &queue, &t, &j);
    assert_eq!(read(&device, &queue, &t), before, "a see-through frame changes nothing");
    // Red over the left 40 columns and a strip of the picture (premultiplied).
    let mut img = egui::ColorImage::filled([320, 240], egui::Color32::TRANSPARENT);
    for y in 0..240 {
        for x in (0..40).chain(80..90) {
            img.pixels[y * 320 + x] = egui::Color32::from_rgb(200, 0, 0);
        }
    }
    let frame = draw_of(&Image { id: 2, pixels: Arc::new(img) }, None);
    let t = scene(&device, &queue);
    let mut j = job(Mode::Art);
    j.frame = Some(frame.clone());
    s.draw(&device, &queue, &t, &j);
    let px = read(&device, &queue, &t);
    assert_eq!(at(&px, 320, 10, 100), [200, 0, 0, 255]);
    assert_eq!(at(&px, 320, 85, 40), [200, 0, 0, 255], "over the picture too");
    assert_eq!(at(&px, 320, 60, 100), [0, 0, 0, 255], "Art has no spill");
    // Both: spill beside the frame, the frame over it.
    let t = scene(&device, &queue);
    let mut j = job(Mode::Both);
    j.frame = Some(frame);
    s.draw(&device, &queue, &t, &j);
    let px = read(&device, &queue, &t);
    assert_eq!(at(&px, 320, 10, 100)[..3], [200, 0, 0]);
    assert!(at(&px, 320, 60, 40)[2] > 100, "spill shows beside it");
}

/// A lamp follows its bound signal, lights its own place and its glow, and
/// leaves the rest of the frame alone.
#[test]
fn a_lamp_lights_where_it_is_put() {
    let Some((device, queue)) = gpu(false) else { return };
    let mut s = Surround::new(&device, FORMAT);
    let t = scene(&device, &queue);
    let before = read(&device, &queue, &t);
    let mut j = job(Mode::Art);
    j.frame = Some(transparent(320, 240));
    j.lamps = vec![[10.0, 10.0, 24.0, 24.0]];
    Arc::make_mut(&mut j.spec).lamps =
        vec![Lamp { name: "go".into(), rect: [0.0; 4], color: [1.0, 0.5, 0.0], wing: None }];
    Arc::make_mut(&mut j.spec).add("bind", "go input.start").unwrap();
    s.draw(&device, &queue, &t, &j);
    assert_eq!(read(&device, &queue, &t), before, "unlit, the lamp is nothing");
    let mut s = Surround::new(&device, FORMAT);
    j.signals = j.signals.with("input.start", Some(1.0));
    s.draw(&device, &queue, &t, &j);
    let px = read(&device, &queue, &t);
    let on = at(&px, 320, 22, 22);
    assert!(on[0] > 100 && on[1] > 40 && on[1] < on[0] && on[2] < 30, "{on:?}");
    let glow = at(&px, 320, 40, 22);
    assert!(glow[0] > 0 && glow[0] < on[0], "glow {glow:?}");
    assert_eq!(at(&px, 320, 300, 200), [0, 0, 0, 255]);
}

/// A frame (transparent, the window's size) with two images in the left border:
/// `a` (red left, blue right, opaque) in a box, and `b` (green) over its right
/// part, whose opacity is bound to `input.start` (0 to 0.5) when `bound`.
fn images_job(bound: bool) -> Job {
    let px = |c: [u8; 4], n: usize| c.repeat(n);
    let a: Vec<u8> = (0..2).flat_map(|_| [px([255, 0, 0, 255], 2), px([0, 0, 255, 255], 2)].concat()).collect();
    let pics = [
        Some(bezel::art::Picture { size: [4, 2], rgba: a }),
        Some(bezel::art::Picture { size: [2, 2], rgba: px([0, 255, 0, 255], 4) }),
    ];
    let mut d = transparent(320, 240);
    Arc::get_mut(&mut d.sources).expect("sole owner").images =
        crate::bezel_frame::Atlas::pack(vec!["a".into(), "b".into()], &pics);
    d.images = [[10.0, 20.0, 60.0, 40.0], [40.0, 30.0, 20.0, 20.0]].map(Place::on_art).to_vec();
    let mut j = job(Mode::Art);
    j.frame = Some(d);
    let spec = Arc::make_mut(&mut j.spec);
    spec.add("image", "a f.png 0,0,1,1").unwrap();
    spec.add("image", "b g.png 0,0,1,1").unwrap();
    if bound {
        spec.add("bind", "b input.start 0 1 0 0.5").unwrap();
    }
    j
}

/// An image draws at its box, scaled to it, in file order, at the opacity its
/// bind gives (1 unbound) and not outside the box.
#[test]
fn an_image_is_drawn_at_its_box_with_its_opacity() {
    let Some((device, queue)) = gpu(false) else { return };
    let draw = |j: &Job| {
        let mut s = Surround::new(&device, FORMAT);
        let t = scene(&device, &queue);
        s.draw(&device, &queue, &t, j);
        read(&device, &queue, &t)
    };
    // Unbound: both opaque, `b` over `a`.
    let px = draw(&images_job(false));
    assert_eq!(at(&px, 320, 15, 40)[..3], [255, 0, 0], "a's left half");
    assert_eq!(at(&px, 320, 66, 25)[..3], [0, 0, 255], "a's right half, above b");
    assert_eq!(at(&px, 320, 50, 40)[..3], [0, 255, 0], "b over a");
    // The box is exact: its first and last pixels are in, the ones next to them out.
    assert_eq!(at(&px, 320, 10, 20)[..3], [255, 0, 0]);
    assert_eq!(at(&px, 320, 69, 59)[..3], [0, 0, 255]);
    for (x, y) in [(9, 40), (70, 40), (30, 19), (30, 60)] {
        assert_eq!(at(&px, 320, x, y), [0, 0, 0, 255], "{x},{y} is outside the box");
    }
    // Bound, the input off: b is gone and a shows through its box.
    let mut off = images_job(true);
    off.signals = off.signals.with("input.start", Some(0.0));
    let px = draw(&off);
    assert_eq!(at(&px, 320, 50, 40)[..3], [0, 0, 255], "b at opacity 0: a under it");
    // On: half green over a's blue.
    let mut on = images_job(true);
    on.signals = on.signals.with("input.start", Some(1.0));
    let px = draw(&on);
    let m = at(&px, 320, 50, 40);
    assert!(m[1].abs_diff(128) <= 2 && m[2].abs_diff(127) <= 2 && m[0] == 0, "half of b over a: {m:?}");
    assert_eq!(at(&px, 320, 15, 40)[..3], [255, 0, 0], "a is as it was");
}

/// A box that overlaps the game's picture draws only outside it: the picture
/// (and the glass's band inside its edge) is as it was.
#[test]
fn an_image_over_the_picture_leaves_the_picture_untouched() {
    let Some((device, queue)) = gpu(false) else { return };
    let run = |j: &Job| {
        let mut s = Surround::new(&device, FORMAT);
        let t = scene(&device, &queue);
        s.draw(&device, &queue, &t, j);
        read(&device, &queue, &t)
    };
    let mut j = images_job(false);
    j.frame.as_mut().unwrap().images = [[60.0, 100.0, 60.0, 40.0], [0.0; 4]].map(Place::on_art).to_vec();
    let with = run(&j);
    let mut none = images_job(false);
    none.frame.as_mut().unwrap().images = [[0.0; 4]; 2].map(Place::on_art).to_vec();
    let without = run(&none);
    assert_eq!(at(&with, 320, 70, 120)[..3], [255, 0, 0], "outside the picture it draws");
    for y in 100..140 {
        for x in 80..120 {
            assert_eq!(at(&with, 320, x, y), at(&without, 320, x, y), "{x},{y} is in the picture");
        }
    }
}

/// An image on a wing: drawn flipped where the wing is, faded where the wing
/// fades into the wall (its outer part), full strength near the frame.
#[test]
fn a_wing_image_is_flipped_and_fades_with_the_wing() {
    let Some((device, queue)) = gpu(false) else { return };
    let mut j = images_job(false);
    let d = j.frame.as_mut().unwrap();
    // The left wing is 60 pixels, against the picture's edge at 80 (`FrameP`: side.z, wm.y, ww.x).
    let p = Arc::make_mut(&mut d.params);
    p[14] = 80.0;
    p[53] = 60.0;
    p[56] = 60.0;
    let wing = Place {
        rect: [20.0, 20.0, 60.0, 40.0],
        full: [20.0, 20.0, 60.0, 40.0],
        flip: true,
        on_wing: 1,
        clip: [20.0, 80.0],
    };
    d.images = vec![wing, Place::on_art([0.0; 4])];
    let mut s = Surround::new(&device, FORMAT);
    let t = scene(&device, &queue);
    s.draw(&device, &queue, &t, &j);
    let px = read(&device, &queue, &t);
    // `a` is red then blue across; flipped, the blue is at the left (the outer part), the red by the frame.
    assert_eq!(at(&px, 320, 70, 40)[..3], [255, 0, 0], "by the frame: full strength");
    let outer = at(&px, 320, 25, 40);
    assert!(outer[0] == 0 && (30..90).contains(&outer[2]), "outer part, flipped and faded: {outer:?}");
    assert!(at(&px, 320, 21, 40)[2] < 20, "faded out at the very edge");
    assert_eq!(at(&px, 320, 10, 40), [0, 0, 0, 255], "nothing past the wing");
}

/// A lamp on a wing lights only the wing's columns, its glow included.
#[test]
fn a_wing_lamp_glows_only_over_its_wing() {
    let Some((device, queue)) = gpu(false) else { return };
    let glow_at = |clip: Option<[f32; 2]>| {
        let mut j = job(Mode::Art);
        let mut d = transparent(320, 240);
        d.lamp_clips = vec![clip.unwrap_or([-1.0e9, 1.0e9])];
        j.frame = Some(d);
        j.lamps = vec![[40.0, 50.0, 26.0, 20.0]];
        Arc::make_mut(&mut j.spec).lamps =
            vec![Lamp { name: "go".into(), rect: [0.0; 4], color: [1.0, 0.5, 0.0], wing: Some(0) }];
        Arc::make_mut(&mut j.spec).add("bind", "go input.start").unwrap();
        j.signals = j.signals.with("input.start", Some(1.0));
        let mut s = Surround::new(&device, FORMAT);
        let t = scene(&device, &queue);
        s.draw(&device, &queue, &t, &j);
        let px = read(&device, &queue, &t);
        (at(&px, 320, 50, 60)[0], at(&px, 320, 70, 60)[0])
    };
    let free = glow_at(None);
    let clipped = glow_at(Some([20.0, 66.0]));
    assert!(free.0 > 100 && free.1 > 0, "unclipped it lights beyond its box: {free:?}");
    assert_eq!(clipped.0, free.0, "inside the clip it is as it was");
    assert_eq!(clipped.1, 0, "its glow stops at the wing's edge");
}

/// Images, atlas and spec of different loads (other names) are not paired up:
/// nothing is drawn rather than the wrong picture.
#[test]
fn images_of_another_load_are_not_drawn() {
    let Some((device, queue)) = gpu(false) else { return };
    let mut j = images_job(false);
    let spec = Arc::make_mut(&mut j.spec);
    spec.images[0].name = "other".into();
    let mut s = Surround::new(&device, FORMAT);
    let t = scene(&device, &queue);
    let before = read(&device, &queue, &t);
    s.draw(&device, &queue, &t, &j);
    assert_eq!(read(&device, &queue, &t), before);
}

#[test]
fn the_image_bake_holds_only_what_is_outside_the_picture() {
    // A box over the picture's edge: its strips are the parts outside it.
    let pic = [100, 40, 200, 120];
    let st = image_strips([50.5, 20.0, 300.0, 200.0], pic, [400, 240]);
    assert_eq!(st[0], [50.0, 20.0, 301.0, 20.0], "above the picture");
    assert_eq!(st[1], [50.0, 160.0, 301.0, 60.0], "below it");
    assert_eq!(st[2], [50.0, 40.0, 50.0, 120.0], "left of it, in its rows");
    assert_eq!(st[3], [300.0, 40.0, 51.0, 120.0], "right of it");
    // Wholly inside the picture: nothing.
    assert!(image_strips([120.0, 60.0, 50.0, 50.0], pic, [400, 240]).iter().all(|s| s[2] == 0.0));
    // Packed within the limit, none overlapping.
    let (lay, size, left_out) =
        image_layout(&[[50.5, 20.0, 300.0, 200.0], [0.0, 0.0, 400.0, 240.0]], pic, [400, 240], 4096);
    assert!(left_out.is_empty());
    let all: Vec<_> = lay.iter().flatten().filter(|b| b[2] > 0.0).collect();
    for (i, a) in all.iter().enumerate() {
        assert!(a[0] + a[2] <= size[0] as f32 && a[1] + a[3] <= size[1] as f32);
        for b in &all[i + 1..] {
            assert!(a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0] || a[1] + a[3] <= b[1] || b[1] + b[3] <= a[1]);
        }
    }
}

/// Two overlay images over the whole of a 4K window (a lit and an unlit frame swapped by a
/// bind) both fit: only what is outside the game's picture is baked, up to the device's own
/// texture size. One that cannot fit even so is reported, not half drawn.
#[test]
fn two_full_window_images_fit_the_bake_at_4k() {
    let full = [0.0, 0.0, 3840.0, 2160.0];
    let pic = [480, 270, 2880, 1620];
    let (lay, size, left_out) = image_layout(&[full, full], pic, [3840, 2160], 8192);
    assert!(left_out.is_empty(), "{left_out:?}");
    assert!(size[0] <= 8192 && size[1] <= 8192, "{size:?}");
    // Each has its four strips: above and below the picture, left and right of it.
    for l in &lay {
        assert!(l[0][2] == 3840.0 && l[1][2] == 3840.0 && l[2][2] == 480.0 && l[3][3] == 1620.0, "{l:?}");
    }
    // (Whole, two of them were 4320 rows, over the old 4096 cap.) On a device whose textures are
    // 2048 a side a strip 3840 wide cannot fit, and is said to be left out.
    let (lay, _, left_out) = image_layout(&[full, [10.0, 10.0, 100.0, 100.0]], pic, [3840, 2160], 2048);
    assert_eq!(left_out, [0]);
    assert!(lay[0].iter().all(|b| b[2] == 0.0), "an image is left out whole");
    assert!(lay[1][0][2] > 0.0, "the next one still fits");
}

/// The small copy eases rather than jumping: with the picture changing
/// colour between draws, the spill moves towards it by at most the flash cap.
#[test]
fn the_spill_does_not_jump_with_the_picture() {
    let Some((device, queue)) = gpu(false) else { return };
    let mut s = Surround::new(&device, FORMAT);
    let mut j = job(Mode::Spill);
    // First draw takes the black picture at once; the next, a white one.
    let black = target(&device, &queue, 320, 240, |_, _| [0, 0, 0, 255]);
    s.draw(&device, &queue, &black, &j);
    // (The small copy is made every second draw: one more black, then the white is taken.)
    j.snap = false;
    s.draw(&device, &queue, &black, &j);
    let white =
        target(&device, &queue, 320, 240, |x, _| if (80..240).contains(&x) { [255; 4] } else { [0, 0, 0, 255] });
    j.snap = false;
    std::thread::sleep(std::time::Duration::from_millis(20));
    s.draw(&device, &queue, &white, &j);
    let px = read(&device, &queue, &white);
    let v = at(&px, 320, 70, 120)[0];
    let cap = (surround::MAX_SWING * 0.25 * 255.0) as u8 + 12;
    assert!(v < cap, "one frame later the spill is {v}, not white (cap {cap})");
}

/// What the pass costs on this GPU (`cargo test -p remodel-play --release --
/// --ignored --nocapture surround_pass_cost`; docs/gpu.md): GPU time of the
/// pass alone, by timestamps, at 1080p and 4K.
#[test]
#[ignore = "a measurement"]
fn surround_pass_cost() {
    let Some((device, queue)) = gpu(true) else { return };
    if !device.features().contains(crate::gputime::features()) {
        eprintln!("no timestamp queries on this GPU");
        return;
    }
    let period = queue.get_timestamp_period() as f64;
    let qs = device.create_query_set(&wgpu::QuerySetDescriptor {
        label: Some("cost"),
        ty: wgpu::QueryType::Timestamp,
        count: 2,
    });
    let resolve = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("cost"),
        size: 16,
        usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let read_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("cost"),
        size: 16,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    for (w, h) in [(1920u32, 1080u32), (3840, 2160)] {
        for (name, mode, art, streaks, light) in [
            ("spill rows", Mode::Spill, false, false, Lighting::Off),
            ("spill rows + streaks", Mode::Spill, false, true, Lighting::Off),
            ("art only", Mode::Art, true, false, Lighting::Off),
            ("both + streaks + 5 lamps", Mode::Both, true, true, Lighting::Off),
            ("opaque frame, lighting off", Mode::Art, true, false, Lighting::Off),
            ("opaque frame, subtle", Mode::Art, true, false, Lighting::Subtle),
            ("opaque frame, cabinet", Mode::Art, true, false, Lighting::Cabinet),
            ("opaque frame, showroom", Mode::Art, true, false, Lighting::Showroom),
            ("drawn frame, subtle", Mode::Art, true, false, Lighting::Subtle),
            ("drawn frame, showroom", Mode::Art, true, false, Lighting::Showroom),
            ("drawn wings 32:9, subtle", Mode::Art, true, false, Lighting::Subtle),
            ("strips, subtle", Mode::Art, false, false, Lighting::Subtle),
            ("strips, showroom", Mode::Art, false, false, Lighting::Showroom),
        ] {
            let opaque = name.starts_with("opaque");
            let drawn = name.starts_with("drawn");
            let wings = name.starts_with("drawn wings");
            // The wings row is a 32:9 window of this height.
            let w = if wings { h * 32 / 9 } else { w };
            let t = target(&device, &queue, w, h, |x, y| [(x / 8) as u8, (y / 8) as u8, 90, 255]);
            let mut s = Surround::new(&device, FORMAT);
            let pic_h = h * 9 / 10;
            let mut j = job(mode);
            j.pic = [(w - pic_h * 4 / 3) / 2, (h - pic_h) / 2, pic_h * 4 / 3, pic_h];
            j.snap = false;
            j.light = light;
            if streaks {
                Arc::make_mut(&mut j.spec).layers.push(Layer::Streaks);
            }
            if name.starts_with("strips") {
                let img = Image::fresh(Arc::new(egui::ColorImage::filled([160, 120], egui::Color32::from_gray(100))));
                j.strip = Some((img, [0.0, 0.0, w as f32, h as f32]));
            }
            if drawn {
                // The real thing: the layout of a frame the shader draws from its art.
                let sidecar = if wings { "wing = both Wing.png\nmarquee = Sign.png\n" } else { "" };
                let f = crate::bezel_frame::testkit::frame([1920, 1080], sidecar);
                let fill = if wings { Some(crate::bezel_frame::Fill::Wings) } else { None };
                let plan = f.plan_fill(crate::bezel_frame::Wide::AsMade, w as f32 / h as f32, mode, fill).unwrap();
                j.pic = f.picture(plan, w, h);
                j.frame = Some(f.draw(plan, w, h, true).unwrap());
            } else if art {
                j.frame = Some(if opaque {
                    frame_round(w as usize, h as usize, j.pic)
                } else {
                    transparent(w as usize, h as usize)
                });
                if streaks {
                    for i in 0..5 {
                        j.lamps.push([100.0 + 150.0 * i as f32, h as f32 - 200.0, 120.0, 120.0]);
                        Arc::make_mut(&mut j.spec).lamps.push(Lamp {
                            name: format!("l{i}"),
                            rect: [0.0; 4],
                            color: [1.0, 0.8, 0.3],
                            wing: None,
                        });
                    }
                    j.signals = j.signals.with("input.start", Some(1.0));
                    Arc::make_mut(&mut j.spec).add("bind", "l0 input.start").unwrap();
                }
            }
            let mut ms = Vec::new();
            for i in 0..160 {
                let mut enc = device.create_command_encoder(&Default::default());
                enc.write_timestamp(&qs, 0);
                s.encode(&device, &queue, &mut enc, &t, &j);
                enc.write_timestamp(&qs, 1);
                enc.resolve_query_set(&qs, 0..2, &resolve, 0);
                enc.copy_buffer_to_buffer(&resolve, 0, &read_buf, 0, 16);
                queue.submit([enc.finish()]);
                read_buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
                let _ = device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
                {
                    let v = read_buf.slice(..).get_mapped_range().expect("mapped");
                    let a = u64::from_le_bytes(v[0..8].try_into().unwrap());
                    let b = u64::from_le_bytes(v[8..16].try_into().unwrap());
                    if i >= 20 {
                        ms.push(b.saturating_sub(a) as f64 * period / 1e6);
                    }
                }
                read_buf.unmap();
            }
            ms.sort_by(|a, b| a.total_cmp(b));
            let mean = ms.iter().sum::<f64>() / ms.len() as f64;
            println!(
                "surround {w}x{h} {name:26} mean {mean:.3} ms, median {:.3} ms, p95 {:.3} ms",
                ms[ms.len() / 2],
                ms[ms.len() * 95 / 100]
            );
        }
    }
}

/// The lighting (docs/bezels-reference.md, "Bezel lighting"): Off draws nothing more; the
/// frame takes the picture's edge colour and brightness; the glass is shaded
/// at its edge and, from Cabinet, has a glare; the light mask decides which
/// parts take the light; the strips the pass draws are lit too.
#[test]
fn the_frame_is_lit_by_the_picture() {
    let Some((device, queue)) = gpu(false) else { return };
    let mut s = Surround::new(&device, FORMAT);
    let pic = [80, 0, 160, 240];
    let run = |s: &mut Surround, light: Lighting, tweak: &dyn Fn(&mut Job)| {
        let t = scene(&device, &queue);
        let mut j = job(Mode::Art);
        j.frame = Some(frame_round(320, 240, pic));
        j.light = light;
        tweak(&mut j);
        s.draw(&device, &queue, &t, &j);
        read(&device, &queue, &t)
    };
    let off = run(&mut s, Lighting::Off, &|_| {});
    assert_eq!(at(&off, 320, 70, 40), [110, 110, 110, 255], "Off: the frame as it was");
    assert_eq!(at(&off, 320, 82, 100), [0, 0, 255, 255], "Off: the picture as it was");
    let sub = run(&mut s, Lighting::Subtle, &|_| {});
    // The frame beside the sky takes its blue; beside the grey road it does not.
    let (sky, road, far) = (at(&sub, 320, 76, 40), at(&sub, 320, 76, 200), at(&sub, 320, 2, 40));
    assert!(sky[2] as i32 - sky[0] as i32 > 25, "blue on the frame by the sky: {sky:?}");
    assert!(road[2].abs_diff(road[0]) < 12, "grey by the road: {road:?}");
    assert!(sky[2] > far[2], "less with distance: {sky:?} {far:?}");
    // The lip's shadow darkens the picture's edge, not its middle; Subtle has no glare.
    let edge = at(&sub, 320, 82, 100);
    assert!(edge[2] < 255 - 15, "shadow at the edge: {edge:?}");
    assert_eq!(at(&sub, 320, 160, 60)[..3], [0, 0, 255], "the middle is untouched");
    // The glare is only at the glass's rim (the sky's top edge, red on blue), never in the middle.
    let glare_spot = |px: &[u8]| {
        (0..9).flat_map(|y| (100..230).map(move |x| (x, y))).map(|(x, y)| at(px, 320, x, y)[0] as u32).sum::<u32>()
    };
    assert_eq!(glare_spot(&sub), glare_spot(&off), "no glare in Subtle");
    let cab = run(&mut s, Lighting::Cabinet, &|_| {});
    assert!(glare_spot(&cab) > glare_spot(&off), "a glare in Cabinet (red on a blue sky)");
    let show = run(&mut s, Lighting::Showroom, &|_| {});
    assert!(at(&show, 320, 76, 40)[2] as i32 - at(&show, 320, 76, 40)[0] as i32 >= sky[2] as i32 - sky[0] as i32);
    // The frame's brightness follows the picture's mean: a white picture lights it more than a black one.
    let bright = {
        let t = target(
            &device,
            &queue,
            320,
            240,
            |x, _| if (80..240).contains(&x) { [255, 255, 255, 255] } else { [0; 4] },
        );
        let mut j = job(Mode::Art);
        j.frame = Some(frame_round(320, 240, pic));
        j.light = Lighting::Cabinet;
        s.draw(&device, &queue, &t, &j);
        read(&device, &queue, &t)
    };
    let dark = {
        let t = target(&device, &queue, 320, 240, |_, _| [0, 0, 0, 255]);
        let mut j = job(Mode::Art);
        j.frame = Some(frame_round(320, 240, pic));
        j.light = Lighting::Cabinet;
        s.draw(&device, &queue, &t, &j);
        read(&device, &queue, &t)
    };
    // The lip follows it, the shell away from it hardly does: it is a solid thing in a lit room.
    assert!(at(&bright, 320, 76, 100)[0] > at(&dark, 320, 76, 100)[0] + 20, "room light on the lip");
    let shell = (at(&bright, 320, 10, 100)[0], at(&dark, 320, 10, 100)[0]);
    assert!(shell.0 > shell.1 && shell.0 - shell.1 < 25, "the shell stays about as it is: {shell:?}");
    assert!((95..=110).contains(&shell.1), "{shell:?}");
    // The light mask: black stays as it is, white takes the lot.
    let mask = |v: u8| {
        let mut img = egui::ColorImage::filled([320, 240], egui::Color32::from_gray(v));
        for y in 0..240 {
            for x in 80..240 {
                img.pixels[y * 320 + x] = egui::Color32::TRANSPARENT;
            }
        }
        Image { id: 10 + v as u64, pixels: Arc::new(img) }
    };
    let masked = |v: u8| draw_of(&frame_round_img(320, 240, pic), Some(&mask(v)));
    let none = run(&mut s, Lighting::Cabinet, &|j| j.frame = Some(masked(0)));
    let all = run(&mut s, Lighting::Cabinet, &|j| j.frame = Some(masked(255)));
    let no_mask = run(&mut s, Lighting::Cabinet, &|_| {});
    // Far from the window (x = 8) white glows with its side of the picture, blue by the sky.
    let (own, plain) = (at(&all, 320, 8, 40), at(&no_mask, 320, 8, 40));
    assert!(own[2] > plain[2] + 20 && own[2] > own[0] + 40, "white glows with the sky: {own:?} {plain:?}");
    // Black by the same sky takes no colour, even at the lip.
    let solid = at(&none, 320, 76, 40);
    assert!(solid[2].abs_diff(solid[0]) <= 1, "black stays solid: {solid:?}");
    assert!(at(&none, 320, 76, 200)[0] < at(&no_mask, 320, 76, 200)[0], "and has no reflection");
}

/// The CRT filters' curved corners are black outside: the light is taken from
/// the picture beside them, so a bright even picture lights the frame's
/// corners about as it does with the curve flat.
#[test]
fn curved_corners_do_not_darken_the_frames_light() {
    let Some((device, queue)) = gpu(false) else { return };
    let mut s = Surround::new(&device, FORMAT);
    let pic = [60, 30, 200, 180];
    for filter in [gpu::Filter::ArcadeCrt, gpu::Filter::StudioCrt] {
        let mut corners = |curve| {
            let f = gpu::ScreenFilter {
                curve,
                scanlines: 0,
                mask: gpu::Mask::None,
                glow: 0,
                ..gpu::ScreenFilter::of(filter)
            };
            let t = scene(&device, &queue);
            gpu::filtered_flat(&device, &queue, &t, (60, 30), (200, 180), [0.9; 3], f);
            // The picture alone, then the frame round it.
            let mut j = job(Mode::Art);
            j.pic = pic;
            j.tube = f.curve_and_corner();
            j.frame = Some(frame_round(320, 240, pic));
            j.light = Lighting::Showroom;
            s.release();
            s.draw(&device, &queue, &t, &j);
            let px = read(&device, &queue, &t);
            [(57, 27), (262, 27), (57, 212), (262, 212)].map(|(x, y)| at(&px, 320, x, y)[0] as i32)
        };
        let flat = corners(0);
        for curve in [gpu::ScreenFilter::of(filter).curve, 100] {
            let curved = corners(curve);
            for (c, f) in curved.iter().zip(flat) {
                assert!(c.abs_diff(f) <= 4, "{filter:?} curve {curve}: {curved:?} against flat {flat:?}");
            }
        }
    }
}

/// The strips the pass draws (the built-in art, in place of egui) are lit like a frame.
#[test]
fn the_strips_are_drawn_and_lit_by_the_pass() {
    let Some((device, queue)) = gpu(false) else { return };
    let mut s = Surround::new(&device, FORMAT);
    let strip = Image { id: 77, pixels: Arc::new(egui::ColorImage::filled([160, 120], egui::Color32::from_gray(100))) };
    let mut run = |light| {
        let t = scene(&device, &queue);
        let mut j = job(Mode::Art);
        j.strip = Some((strip.clone(), [0.0, 0.0, 320.0, 240.0]));
        j.light = light;
        s.draw(&device, &queue, &t, &j);
        read(&device, &queue, &t)
    };
    let off = run(Lighting::Off);
    assert_eq!(at(&off, 320, 20, 100)[..3], [100, 100, 100], "drawn at their rectangle, outside the picture");
    assert_eq!(at(&off, 320, 160, 200), [128, 128, 128, 255], "the picture is not covered");
    let cab = run(Lighting::Cabinet);
    let near = at(&cab, 320, 76, 40);
    assert!(near[2] > near[0] + 15, "lit by the sky beside them: {near:?}");
}

/// The flash limit (docs/bezels-reference.md, "Bezel lighting") holds on the lit frame: a
/// picture flashing white and black every frame moves a mid-grey frame's pixel
/// by at most `MAX_SWING * dt` of a range, at the strongest level (the glow's
/// and room light's gains together would be well over 1 without the pass
/// scaling them down). The small copy is made every second draw and eases over
/// the time of both, so the pixel is compared two draws apart. `wall`: the
/// pixel is on a dark fill's wall glow (the left 40 px) rather than on the
/// frame. `masked`: on a part of the frame its light mask has white, away from the window.
fn flash_limit(wall: bool, masked: bool) {
    let Some((device, queue)) = gpu(false) else { return };
    let mut s = Surround::new(&device, FORMAT);
    let pic = [80u32, 0, 160, 240];
    let mut frame = egui::ColorImage::filled([320, 240], egui::Color32::from_gray(140));
    for y in 0..240 {
        for x in 80..240 {
            frame.pixels[y * 320 + x] = egui::Color32::TRANSPARENT;
        }
    }
    let mask = Image { id: 6, pixels: Arc::new(egui::ColorImage::filled([320, 240], egui::Color32::WHITE)) };
    let frame = draw_of(&Image { id: 5, pixels: Arc::new(frame) }, masked.then_some(&mask));
    let spot = if wall {
        (30, 100)
    } else if masked {
        (20, 100)
    } else {
        (70, 100)
    };
    let mut seen: Vec<(Instant, f32)> = Vec::new();
    let mut moved = 0.0f32;
    for i in 0..14 {
        // (Two draws a state: the copy is made every second draw, so a flash a draw would alias.)
        let white = (i / 2) % 2 == 0;
        let t = target(&device, &queue, 320, 240, |x, _| {
            if (80..240).contains(&x) && white {
                [128, 128, 128, 255]
            } else {
                [0, 0, 0, 255]
            }
        });
        let mut j = job(Mode::Art);
        j.pic = pic;
        j.frame = Some(frame.clone());
        j.light = Lighting::Showroom;
        j.snap = false;
        j.wall = if wall { 40.0 } else { 0.0 };
        let now = Instant::now();
        s.draw(&device, &queue, &t, &j);
        let px = at(&read(&device, &queue, &t), 320, spot.0, spot.1);
        // Every channel of the pixel.
        let v = px[0].max(px[1]).max(px[2]) as f32 / 255.0;
        if i >= 2 {
            let (then, prev) = seen[i - 2];
            let dt = now.duration_since(then).as_secs_f32().min(0.25);
            let cap = crate::surround::MAX_SWING * dt;
            moved = moved.max((v - prev).abs());
            assert!(
                (v - prev).abs() <= cap * 1.05 + 3.0 / 255.0,
                "draw {i}: the pixel moved {:.3} in {dt:.3} s (the limit is {cap:.3})",
                (v - prev).abs()
            );
        }
        seen.push((now, v));
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    assert!(moved > 0.05, "the frame does follow the picture ({moved:.3})");
}

#[test]
fn the_lit_frame_follows_the_flash_limit() {
    flash_limit(false, false);
}

#[test]
fn a_part_that_glows_with_the_picture_follows_the_flash_limit() {
    flash_limit(false, true);
}

#[test]
fn the_wall_glow_follows_the_flash_limit() {
    flash_limit(true, false);
}

/// With the game's own time (`--shot-frames`) the small copy is made every
/// draw, the ease stepping each time.
#[test]
fn the_small_copy_is_made_every_draw_with_the_games_time() {
    let Some((device, queue)) = gpu(false) else { return };
    let mut s = Surround::new(&device, FORMAT);
    let mut j = job(Mode::Spill);
    j.dt = Some(0.05);
    let black = target(&device, &queue, 320, 240, |_, _| [0, 0, 0, 255]);
    let white =
        target(&device, &queue, 320, 240, |x, _| if (80..240).contains(&x) { [255; 4] } else { [0, 0, 0, 255] });
    let mut v = Vec::new();
    for i in 0..5 {
        j.snap = i == 0;
        let t = if i == 0 { &black } else { &white };
        s.draw(&device, &queue, t, &j);
        v.push(at(&read(&device, &queue, t), 320, 70, 120)[0]);
    }
    assert!(v[0] < 6, "the first draw takes the black picture: {v:?}");
    // `--shot-frames` (a game time given) copies every draw, so each shows the ease.
    assert!(v.windows(2).all(|p| p[1] > p[0] + 20), "every draw takes the copy: {v:?}");
}

/// Only the borders are drawn: the picture's middle is the game's, at every
/// level, with a frame round it or none, and with the glare on.
#[test]
fn the_picture_middle_is_untouched() {
    let Some((device, queue)) = gpu(false) else { return };
    let mut s = Surround::new(&device, FORMAT);
    let pic = [80, 0, 160, 240];
    let before = read(&device, &queue, &scene(&device, &queue));
    let mut run_art = |light, frame: Option<Draw>, middle: bool| {
        let t = scene(&device, &queue);
        let mut j = job(Mode::Both);
        j.frame = frame.map(|mut d| {
            d.middle = middle;
            d
        });
        j.light = light;
        s.draw(&device, &queue, &t, &j);
        read(&device, &queue, &t)
    };
    let mut run = |light, frame: Option<Draw>| run_art(light, frame, false);
    // The middle: 14 px in from the picture's edge (the band is 11).
    let middle = |px: &[u8]| -> Vec<[u8; 4]> {
        (14..226).flat_map(|y| (94..226).map(move |x| (x, y))).map(|(x, y)| at(px, 320, x, y)).collect()
    };
    let was = middle(&before);
    for level in [Lighting::Off, Lighting::Subtle, Lighting::Cabinet, Lighting::Showroom] {
        let out = run(level, Some(frame_round(320, 240, pic)));
        assert!(middle(&out) == was, "{level:?}: the picture's middle changed");
        // (Something is drawn at the edge, as before.)
        if level != Lighting::Off {
            assert_ne!(at(&out, 320, 82, 100), at(&before, 320, 82, 100), "{level:?}: the glass's shadow");
        }
    }
    // Showroom and Off give the same middle.
    let off = run(Lighting::Off, Some(frame_round(320, 240, pic)));
    let show = run(Lighting::Showroom, Some(frame_round(320, 240, pic)));
    assert!(middle(&off) == middle(&show));
    // Art that does have something over the middle is drawn there.
    let mut img = egui::ColorImage::filled([320, 240], egui::Color32::TRANSPARENT);
    for y in 100..120 {
        for x in 150..170 {
            img.pixels[y * 320 + x] = egui::Color32::from_rgb(0, 200, 0);
        }
    }
    let out = run_art(Lighting::Off, Some(draw_of(&Image { id: 44, pixels: Arc::new(img) }, None)), true);
    assert_eq!(at(&out, 320, 160, 110)[..3], [0, 200, 0]);
}

/// The border rectangles cover the target but for the picture's middle.
#[test]
fn the_border_rectangles_leave_the_middle() {
    let covered = |rs: &[[u32; 4]], x: u32, y: u32| {
        rs.iter().filter(|r| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3]).count()
    };
    let rs = regions([320, 240], [80, 0, 160, 240], 11, false);
    for (x, y) in [(0, 0), (319, 239), (70, 100), (85, 100), (160, 5), (160, 235), (235, 100), (319, 100)] {
        assert_eq!(covered(&rs, x, y), 1, "({x}, {y}) is drawn once");
    }
    for (x, y) in [(95, 100), (160, 120), (228, 12), (160, 228)] {
        assert_eq!(covered(&rs, x, y), 0, "({x}, {y}) is the middle");
    }
    // Art over the picture's middle, or a picture too small for one: all of it.
    assert_eq!(regions([320, 240], [80, 0, 160, 240], 11, true), vec![[0, 0, 320, 240]]);
    assert_eq!(regions([320, 240], [80, 0, 20, 20], 11, false), vec![[0, 0, 320, 240]]);
    // A picture past the target is kept within it.
    for r in regions([320, 240], [0, 0, 400, 300], 11, false) {
        assert!(r[0] + r[2] <= 320 && r[1] + r[3] <= 240);
    }
}

/// On a dark fill (a wide display) the screen lights the wall: the picture's
/// edge colour near the frame, fading with distance, more at each level,
/// nothing at Off, and no even room light on the far wall.
#[test]
fn the_dark_fill_glows_near_the_frame() {
    let Some((device, queue)) = gpu(false) else { return };
    let mut s = Surround::new(&device, FORMAT);
    let pic = [240u32, 0, 160, 240];
    let mut dark = egui::ColorImage::filled([640, 240], egui::Color32::from_gray(12));
    for y in 0..240 {
        for x in 240..400 {
            dark.pixels[y * 640 + x] = egui::Color32::TRANSPARENT;
        }
    }
    let dark = draw_of(&Image { id: 8, pixels: Arc::new(dark) }, None);
    let mut run = |light, wall: f32, bright: bool| {
        let t = target(&device, &queue, 640, 240, |x, y| {
            if (240..400).contains(&x) {
                if bright && y < 120 {
                    [60, 90, 255, 255]
                } else if bright {
                    [200, 200, 200, 255]
                } else {
                    [0, 0, 0, 255]
                }
            } else {
                [0, 0, 0, 255]
            }
        });
        let mut j = job(Mode::Art);
        j.pic = pic;
        j.frame = Some(dark.clone());
        j.light = light;
        j.wall = wall;
        s.draw(&device, &queue, &t, &j);
        read(&device, &queue, &t)
    };
    let off = run(Lighting::Off, 160.0, true);
    assert_eq!(at(&off, 640, 150, 40), [12, 12, 12, 255]);
    let mut near = Vec::new();
    for level in [Lighting::Subtle, Lighting::Cabinet, Lighting::Showroom] {
        let px = run(level, 160.0, true);
        let (n, f) = (at(&px, 640, 156, 40), at(&px, 640, 3, 40));
        assert!(n[2] > 12 + 10, "{level:?}: the sky's blue on the wall by the frame: {n:?}");
        assert!(n[2] > n[0] + 8, "{level:?}: it is the sky's colour: {n:?}");
        assert!(f[2] < 12 + 12 && f[2] < n[2] / 2, "{level:?}: dark far out: {f:?} against {n:?}");
        // The right wall too, mirrored.
        assert!(at(&px, 640, 483, 40)[2] > 12 + 10);
        near.push(n[2]);
    }
    assert!(near[0] < near[1] && near[1] < near[2], "stronger at each level: {near:?}");
    assert!(near[2] > 12 + 50, "Showroom is clearly lit: {near:?}");
    // A dark picture lights nothing (no room light on the wall either).
    let black = run(Lighting::Showroom, 160.0, false);
    assert_eq!(at(&black, 640, 156, 40)[..3], [12, 12, 12]);
    assert_eq!(at(&black, 640, 3, 40)[..3], [12, 12, 12]);
}

/// The streaks run with the clock and stand still while the game is paused.
#[test]
fn streaks_stand_still_while_paused() {
    let Some((device, queue)) = gpu(false) else { return };
    let run = |paused: bool| {
        let mut s = Surround::new(&device, FORMAT);
        let mut j = job(Mode::Spill);
        Arc::make_mut(&mut j.spec).layers.push(Layer::Streaks);
        j.snap = false;
        j.dt = Some(0.1);
        j.paused = paused;
        let mut last = Vec::new();
        let mut changed = Vec::new();
        for i in 0..5 {
            let t = scene(&device, &queue);
            s.draw(&device, &queue, &t, &j);
            let px = read(&device, &queue, &t);
            // (The first draws take the picture at once; the streaks are what changes after.)
            if i > 1 {
                changed.push(px != last);
            }
            last = px;
        }
        changed
    };
    assert!(run(false).iter().any(|c| *c), "the streaks move with the clock");
    assert!(run(true).iter().all(|c| !*c), "and stand still paused");
}

/// What the pass holds is freed, and made again by the next draw.
#[test]
fn the_pass_frees_what_it_holds() {
    let Some((device, queue)) = gpu(false) else { return };
    let mut s = Surround::new(&device, FORMAT);
    let t = scene(&device, &queue);
    let mut j = job(Mode::Both);
    j.frame = Some(frame_round(320, 240, [80, 0, 160, 240]));
    s.draw(&device, &queue, &t, &j);
    assert!(s.frame_tex.is_some() && s.copy.is_some());
    s.idle();
    assert!(s.frame_tex.is_some(), "not freed while in use");
    s.last_used = Instant::now().checked_sub(Duration::from_secs(3)).expect("an old instant");
    s.idle();
    assert!(s.frame_tex.is_none() && s.copy.is_none());
    s.draw(&device, &queue, &t, &j);
    assert!(s.frame_tex.is_some() && s.copy.is_some(), "made again");
}

#[test]
fn shot_frames_copy_every_draw_and_a_window_every_second() {
    assert!(!copy_due(true, false, false, 0));
    assert!(copy_due(true, false, false, 1));
    assert!(copy_due(true, false, true, 0), "--shot-frames copies every draw");
    assert!(copy_due(true, true, false, 0));
    assert!(!copy_due(false, true, true, 5), "nothing to copy for");
}

#[test]
fn art_over_the_middle_draws_the_whole_window() {
    let mut j = job(Mode::Both);
    assert!(!full_window(&j), "no art: borders only");
    j.frame = Some(frame_round(320, 240, j.pic));
    assert!(!full_window(&j), "art with a hole for the picture");
    j.frame.as_mut().expect("a frame").middle = true;
    assert!(full_window(&j), "art over the middle");
}

/// A flat picture stays flat: at every level, in Art and Both, with a lamp lit
/// beside the picture, nothing the pass draws steps inside the picture at the
/// glass band's inner edge, and the middle is the picture exactly.
#[test]
fn the_glass_fades_out_with_no_step_at_the_bands_edge() {
    let Some((device, queue)) = gpu(false) else { return };
    let mut s = Surround::new(&device, FORMAT);
    let (tw, th) = (640u32, 480u32);
    let pic = [120u32, 90, 400, 300];
    let in_pic = |x: u32, y: u32| x >= pic[0] && x < pic[0] + pic[2] && y >= pic[1] && y < pic[1] + pic[3];
    let depth = |x: u32, y: u32| (x - pic[0]).min(pic[0] + pic[2] - 1 - x).min(y - pic[1]).min(pic[1] + pic[3] - 1 - y);
    let band = band(pic[3]);
    for mode in [Mode::Art, Mode::Both] {
        for light in [Lighting::Off, Lighting::Subtle, Lighting::Cabinet, Lighting::Showroom] {
            for lamp_near in [false, true] {
                let t =
                    target(&device, &queue, tw, th, |x, y| if in_pic(x, y) { [128, 128, 128, 255] } else { [0; 4] });
                let mut j = job(mode);
                j.pic = pic;
                j.light = light;
                // The art's cut-out holds a little colour at alpha 0, as a real frame's does.
                let mut art = (*frame_round_img(tw as usize, th as usize, pic).pixels).clone();
                for y in pic[1]..pic[1] + pic[3] {
                    for x in pic[0]..pic[0] + pic[2] {
                        art.pixels[(y * tw + x) as usize] = egui::Color32::from_rgba_premultiplied(9, 9, 10, 0);
                    }
                }
                j.frame = Some(draw_of(&Image { id: 77, pixels: Arc::new(art) }, None));
                if lamp_near {
                    // A lit lamp on the frame just outside the picture's left edge, level with its middle.
                    j.lamps = vec![[96.0, 220.0, 20.0, 20.0]];
                    Arc::make_mut(&mut j.spec).lamps =
                        vec![Lamp { name: "go".into(), rect: [0.0; 4], color: [1.0, 1.0, 1.0], wing: None }];
                    Arc::make_mut(&mut j.spec).add("bind", "go input.start").unwrap();
                    j.signals = j.signals.with("input.start", Some(1.0));
                }
                s.draw(&device, &queue, &t, &j);
                let px = read(&device, &queue, &t);
                let what = format!("{mode:?} {light:?} lamp {lamp_near}");
                // The middle is the input, exactly.
                for y in pic[1]..pic[1] + pic[3] {
                    for x in pic[0]..pic[0] + pic[2] {
                        if depth(x, y) >= band {
                            assert_eq!(at(&px, tw, x, y), [128, 128, 128, 255], "{what}: ({x}, {y}) changed");
                        }
                    }
                }
                // No step between neighbours at the band's inner edge, along a row and a column across it.
                let (my, mx) = (pic[1] + pic[3] / 2, pic[0] + pic[2] / 2);
                let g = |x: u32, y: u32| at(&px, tw, x, y)[0] as i32;
                for d in band - 4..band + 4 {
                    let (xl, xr) = (pic[0] + d, pic[0] + pic[2] - 1 - d);
                    assert!((g(xl, my) - g(xl + 1, my)).abs() <= 2, "{what}: row step at x = {xl}");
                    assert!((g(xr, my) - g(xr - 1, my)).abs() <= 2, "{what}: row step at x = {xr}");
                    let (yt, yb) = (pic[1] + d, pic[1] + pic[3] - 1 - d);
                    assert!((g(mx, yt) - g(mx, yt + 1)).abs() <= 2, "{what}: column step at y = {yt}");
                    assert!((g(mx, yb) - g(mx, yb - 1)).abs() <= 2, "{what}: column step at y = {yb}");
                }
            }
        }
    }
}

/// What a resize costs the frame: the first draw at a new window size lays
/// the frame out (CPU) and bakes it (GPU); the time to have that draw done
/// (`cargo test -p remodel-play --release -- --ignored --nocapture
/// surround_resize_cost`; docs/gpu.md).
#[test]
#[ignore = "a measurement"]
fn surround_resize_cost() {
    use crate::bezel_frame::{testkit, Fill, Wide};
    let Some((device, queue)) = gpu(false) else { return };
    for (name, sizes, wings) in [
        ("frame, 1080p", [(1920u32, 1080u32), (1921, 1080)], false),
        ("frame, 4K", [(3840, 2160), (3841, 2160)], false),
        ("wings 32:9, 3840x1080", [(3840, 1080), (3841, 1080)], true),
        ("wings 32:9, 7680x2160", [(7680, 2160), (7681, 2160)], true),
    ] {
        let sidecar = if wings { "wing = both Wing.png\nmarquee = Sign.png\n" } else { "" };
        let f = testkit::frame([1920, 1080], sidecar);
        let mut s = Surround::new(&device, FORMAT);
        let mut ms = Vec::new();
        for i in 0..24 {
            let (w, h) = sizes[i % 2];
            let t = target(&device, &queue, w, h, |_, _| [0, 0, 0, 255]);
            let fill = wings.then_some(Fill::Wings);
            let plan = f.plan_fill(Wide::AsMade, w as f32 / h as f32, Mode::Art, fill).unwrap();
            let mut j = job(Mode::Art);
            j.pic = f.picture(plan, w, h);
            j.snap = false;
            let start = Instant::now();
            j.frame = Some(f.draw(plan, w, h, true).unwrap());
            s.draw(&device, &queue, &t, &j);
            let _ = device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
            if i >= 4 {
                ms.push(start.elapsed().as_secs_f64() * 1000.0);
            }
        }
        ms.sort_by(|a, b| a.total_cmp(b));
        println!(
            "resize {name:24} layout + bake + draw: median {:.2} ms, worst {:.2} ms",
            ms[ms.len() / 2],
            ms[ms.len() - 1]
        );
    }
}

/// The images' bake is held to twice the window's area and 8192 a side, whatever the
/// device holds: the images over that are left out whole, in order, and said.
#[test]
fn the_image_bake_is_capped_in_area() {
    let pic = [400, 400, 200, 200];
    let full = [0.0, 0.0, 1000.0, 1000.0];
    let (lay, size, left_out) = image_layout(&[full, full, full], pic, [1000, 1000], 16384);
    assert_eq!(left_out, [2], "two fit in two windows' area, the third does not");
    assert!(lay[2].iter().all(|b| b[2] == 0.0));
    assert!(lay[0][0][2] > 0.0 && lay[1][0][2] > 0.0);
    assert!(size[0] <= 8192 && size[1] <= 8192, "{size:?}");
    // A side over 8192 is never made, on a device that could.
    let (_, _, left_out) = image_layout(&[[0.0, 0.0, 9000.0, 100.0]], [0, 50, 10, 10], [9000, 9000], 16384);
    assert_eq!(left_out, [0]);
}

/// A frame with a picture over the device's texture size is not drawn (and is said once):
/// no texture is made, no validation error, and the rest of the pass is as without a frame.
#[test]
fn a_frame_over_the_device_limit_is_not_drawn() {
    let Some((device, queue)) = gpu(false) else { return };
    let mut s = Surround::new(&device, FORMAT);
    s.max_dim = 2048; // a device whose textures are 2048 a side
    let big = Image { id: 5, pixels: Arc::new(egui::ColorImage::filled([4096, 8], egui::Color32::from_gray(200))) };
    let mut with = job(Mode::Art);
    with.frame = Some(draw_of(&big, None));
    let t = scene(&device, &queue);
    s.draw(&device, &queue, &t, &with);
    let with_px = read(&device, &queue, &t);
    assert!(s.frame_tex.is_none() && s.baked.is_none(), "nothing of the frame is uploaded or baked");
    assert_eq!(s.said.len(), 1, "said once for the load");
    let t = scene(&device, &queue);
    s.draw(&device, &queue, &t, &with);
    assert_eq!(s.said.len(), 1, "not again each frame");
    let t = scene(&device, &queue);
    s.draw(&device, &queue, &t, &job(Mode::Art));
    assert_eq!(with_px, read(&device, &queue, &t), "drawn as without a frame");
    // Within the limit it is drawn.
    s.max_dim = 4096;
    let t = scene(&device, &queue);
    s.draw(&device, &queue, &t, &with);
    assert!(s.frame_tex.is_some());
}

/// A target that cannot be copied from (a surface the platform gives no `COPY_SRC`) has
/// the spill left dark and the lighting off, and the rest still draws: no copy is made, no
/// validation error.
#[test]
fn a_target_without_copy_src_draws_without_the_copy() {
    let Some((device, queue)) = gpu(false) else { return };
    let mut s = Surround::new(&device, FORMAT);
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    let t = texture(&device, "no copy_src", [320, 240], FORMAT, usage);
    let mut j = job(Mode::Both);
    j.frame = Some(frame_round(320, 240, j.pic));
    j.light = Lighting::Cabinet;
    for _ in 0..3 {
        s.draw(&device, &queue, &t, &j);
    }
    assert!(s.copy.is_none() && !s.primed, "the picture is never copied out");
    // The same job on a copyable target does copy.
    let t = scene(&device, &queue);
    s.draw(&device, &queue, &t, &j);
    assert!(s.primed);
}

/// The Rust offsets of the `Params` block and the WGSL struct agree: the struct's fields, laid out
/// as WGSL does (a vec2f, then vec4f and arrays of them, which align to 4 floats), start where
/// the constants say and end at `PARAMS_F32`. No GPU needed.
#[test]
fn params_layout_matches_wgsl() {
    let src = include_str!("../surround.wgsl");
    let body = src.split("struct Params {").nth(1).unwrap().split("\n}").next().unwrap();
    let mut at = std::collections::HashMap::new();
    let mut off = 0usize;
    for line in body.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("//")) {
        let (name, ty) = line.trim_end_matches(',').split_once(':').unwrap();
        let (name, ty) = (name.trim(), ty.trim());
        if ty != "vec2f" {
            off = off.next_multiple_of(4);
        }
        at.insert(name.to_string(), off);
        off += if ty == "vec2f" {
            2
        } else if ty == "vec4f" {
            4
        } else {
            let n: usize = ty.strip_prefix("array<vec4f, ").unwrap().trim_end_matches('>').parse().unwrap();
            n * 4
        };
    }
    assert_eq!(off, PARAMS_F32, "the struct's size in floats");
    assert_eq!(off % 4, 0);
    // `pic` follows `size` at 4 (a vec4f aligns to 16 bytes); misc and ease are written by index.
    assert_eq!((at["pic"], at["misc"], at["ease"], at["lamp_rect"]), (4, 8, 12, P_LAMP_RECT));
    assert_eq!(at["lamp_col"], P_LAMP_COL);
    assert_eq!((at["lit"], at["lit2"], at["strip"], at["strip2"]), (P_LIT, P_LIT2, P_STRIP, P_STRIP2));
    assert_eq!((at["img_rect"], at["img_src"], at["img_val"]), (P_IMG_RECT, P_IMG_SRC, P_IMG_VAL));
    assert_eq!(
        (at["img_map"], at["img_side"], at["lamp_clip"], at["img_bake"]),
        (P_IMG_MAP, P_IMG_SIDE, P_LAMP_CLIP, P_IMG_BAKE)
    );
    assert!(src.contains(&format!("MAX_LAMPS: u32 = {}u", MAX_LAMPS)));
    assert!(src.contains(&format!("lamp_rect: array<vec4f, {MAX_LAMPS}>")));
    assert!(src.contains(&format!("img_rect: array<vec4f, {MAX_IMAGES}>")));
    assert_eq!((at["img_bake"] + MAX_IMAGES * 16, at["tube"]), (P_TUBE, P_TUBE));
}
