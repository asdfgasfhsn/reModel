use super::*;
use crate::surround::{Lamp, Layer};
use std::sync::Arc;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// A device for a test, or None (said on stderr) where there is no GPU or
/// `REMODEL_GPU_TESTS=0`.
fn gpu(timestamps: bool) -> Option<(wgpu::Device, wgpu::Queue)> {
    if std::env::var("REMODEL_GPU_TESTS").is_ok_and(|v| v == "0") {
        eprintln!("GPU tests off (REMODEL_GPU_TESTS=0): skipped");
        return None;
    }
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .ok();
    let Some(adapter) = adapter else {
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

fn target(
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

fn read(device: &wgpu::Device, queue: &wgpu::Queue, t: &wgpu::Texture) -> Vec<u8> {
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

fn job(mode: Mode) -> Job {
    Job {
        mode,
        pic: [80, 0, 160, 240],
        spec: Arc::new(Spec::default()),
        game: "test",
        frame: None,
        lamps: Vec::new(),
        signals: Signals::default(),
        light: Lighting::Off,
        strip: None,
        gloss: None,
        snap: true,
        dt: None,
    }
}

/// A grey opaque frame with the picture's rectangle cut out.
fn frame_round(w: usize, h: usize, pic: [u32; 4]) -> Image {
    let mut img = egui::ColorImage::filled([w, h], egui::Color32::from_gray(110));
    for y in pic[1] as usize..(pic[1] + pic[3]) as usize {
        for x in pic[0] as usize..(pic[0] + pic[2]) as usize {
            img.pixels[y * w + x] = egui::Color32::TRANSPARENT;
        }
    }
    Image { id: 3, pixels: Arc::new(img) }
}

fn transparent(w: usize, h: usize) -> Image {
    Image { id: 1, pixels: Arc::new(egui::ColorImage::filled([w, h], egui::Color32::TRANSPARENT)) }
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
    let frame = Image { id: 2, pixels: Arc::new(img) };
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
    Arc::make_mut(&mut j.spec).lamps = vec![Lamp { name: "go".into(), rect: [0.0; 4], color: [1.0, 0.5, 0.0] }];
    Arc::make_mut(&mut j.spec).add("bind", "go input.start").unwrap();
    s.draw(&device, &queue, &t, &j);
    assert_eq!(read(&device, &queue, &t), before, "unlit, the lamp is nothing");
    let mut s = Surround::new(&device, FORMAT);
    j.signals.start = 1.0;
    s.draw(&device, &queue, &t, &j);
    let px = read(&device, &queue, &t);
    let on = at(&px, 320, 22, 22);
    assert!(on[0] > 100 && on[1] > 40 && on[1] < on[0] && on[2] < 30, "{on:?}");
    let glow = at(&px, 320, 40, 22);
    assert!(glow[0] > 0 && glow[0] < on[0], "glow {glow:?}");
    assert_eq!(at(&px, 320, 300, 200), [0, 0, 0, 255]);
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
        ] {
            let opaque = name.starts_with("opaque");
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
            if art {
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
                        });
                    }
                    j.signals.start = 1.0;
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

/// The lighting (docs/play.md, "Bezel lighting"): Off draws nothing more; the
/// frame takes the picture's edge colour and brightness; the glass is shaded
/// at its edge and, from Cabinet, has a glare; the gloss mask decides where
/// the reflection shows; the strips the pass draws are lit too.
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
    let glare_spot = |px: &[u8]| {
        (20..220).flat_map(|y| (100..220).map(move |x| (x, y))).map(|(x, y)| at(px, 320, x, y)[0] as u32).sum::<u32>()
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
    assert!(at(&bright, 320, 10, 100)[0] > at(&dark, 320, 10, 100)[0] + 20, "room light");
    assert!(at(&dark, 320, 10, 100)[0] < 110, "a dark room dims the frame");
    // Gloss: a mask of black takes the reflection away, white gives it the lot.
    let mask = |v: u8| {
        let mut img = egui::ColorImage::filled([320, 240], egui::Color32::from_gray(v));
        for y in 0..240 {
            for x in 80..240 {
                img.pixels[y * 320 + x] = egui::Color32::TRANSPARENT;
            }
        }
        Image { id: 10 + v as u64, pixels: Arc::new(img) }
    };
    let none = run(&mut s, Lighting::Cabinet, &|j| j.gloss = Some(mask(0)));
    let all = run(&mut s, Lighting::Cabinet, &|j| j.gloss = Some(mask(255)));
    let default_band = run(&mut s, Lighting::Cabinet, &|_| {});
    // Far from the window (x = 8) a mask of white reflects where the default band does not reach.
    assert!(at(&all, 320, 8, 40)[2] > at(&default_band, 320, 8, 40)[2], "the mask decides");
    assert!(at(&none, 320, 76, 200)[0] < at(&default_band, 320, 76, 200)[0], "a black mask: no reflection");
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

/// The flash limit holds on the lit frame (docs/play.md, "Bezel lighting"): a
/// picture flashing white and black every frame moves a mid-grey frame's pixel by
/// at most `MAX_SWING * dt` of a range a frame, at the strongest level (the
/// glow's and room light's gains together would be well over 1 without the
/// pass scaling them down).
#[test]
fn the_lit_frame_follows_the_flash_limit() {
    let Some((device, queue)) = gpu(false) else { return };
    let mut s = Surround::new(&device, FORMAT);
    let pic = [80u32, 0, 160, 240];
    let mut frame = egui::ColorImage::filled([320, 240], egui::Color32::from_gray(140));
    for y in 0..240 {
        for x in 80..240 {
            frame.pixels[y * 320 + x] = egui::Color32::TRANSPARENT;
        }
    }
    let frame = Image { id: 5, pixels: Arc::new(frame) };
    let mut last: Option<(Instant, f32)> = None;
    let mut moved = 0.0f32;
    for i in 0..12 {
        let white = i % 2 == 0;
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
        let now = Instant::now();
        s.draw(&device, &queue, &t, &j);
        let px = at(&read(&device, &queue, &t), 320, 60, 100);
        // Every channel of the pixel.
        let v = px[0].max(px[1]).max(px[2]) as f32 / 255.0;
        if let Some((then, prev)) = last {
            let dt = now.duration_since(then).as_secs_f32().min(0.25);
            let cap = crate::surround::MAX_SWING * dt;
            moved = moved.max((v - prev).abs());
            assert!(
                (v - prev).abs() <= cap * 1.05 + 3.0 / 255.0,
                "frame {i}: the pixel moved {:.3} in {dt:.3} s (the limit is {cap:.3})",
                (v - prev).abs()
            );
        }
        last = Some((now, v));
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    assert!(moved > 0.1, "the frame does follow the picture ({moved:.3})");
}
