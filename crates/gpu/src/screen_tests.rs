//! Tests of the screen filters and the wipe (`super`), on the GPU.

use super::Grid;
use crate::{Filter, Mask, Renderer, ScreenFilter, Sources, FORMAT};
use model2::video::{Hud, Layers2d, View, HEIGHT, WIDTH};

/// A test picture of `w` x `h`: a grey ramp across the top half, white and
/// red bars below, a black box at the left.
fn pattern(w: u32, h: u32) -> Vec<u8> {
    let mut px = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let v = if y < h / 2 {
                let g = (x * 255 / (w - 1)) as u8;
                [g, g, g]
            } else if x < w / 4 {
                [0, 0, 0]
            } else if (x / 16) % 2 == 0 {
                [255, 255, 255]
            } else {
                [200, 30, 30]
            };
            px.extend([v[0], v[1], v[2], 255]);
        }
    }
    px
}

/// The pixels `px` (`w` x `h`) through `filter`, a game pixel `w / 496` by
/// `h / 384` output pixels unless `grid` says otherwise.
fn filtered(gpu: &mut Renderer, px: &[u8], w: u32, h: u32, filter: ScreenFilter, grid: Option<Grid>) -> Vec<u8> {
    gpu.screen.input(&gpu.device, w, h, FORMAT);
    let texture = gpu.screen.input.as_ref().unwrap().texture.clone();
    gpu.queue.write_texture(
        texture.as_image_copy(),
        px,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    let out = gpu.texture("filter out", w, h, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    let target = out.create_view(&Default::default());
    let grid = grid.unwrap_or(Grid { sx: w as f32 / 496.0, sy: h as f32 / 384.0, pad: 0.0 });
    gpu.screen.encode(&gpu.device, &mut enc, &target, FORMAT, (0, 0), (w, h), filter, grid);
    gpu.queue.submit([enc.finish()]);
    gpu.read_texture(&out, w, h)
}

/// With `REMODEL_FILTER_DUMP=dir`, the picture as a PPM there (for a look).
fn dump(name: &str, w: u32, h: u32, rgba: &[u8]) {
    let Ok(dir) = std::env::var("REMODEL_FILTER_DUMP") else { return };
    let mut f = format!("P6\n{w} {h}\n255\n").into_bytes();
    f.extend(rgba.chunks(4).flat_map(|p| [p[0], p[1], p[2]]));
    let _ = std::fs::create_dir_all(&dir);
    std::fs::write(format!("{dir}/{name}.ppm"), f).unwrap();
}

fn luma(rgba: &[u8], w: u32, x: u32, y: u32) -> f32 {
    let i = ((y * w + x) * 4) as usize;
    0.299 * rgba[i] as f32 + 0.587 * rgba[i + 1] as f32 + 0.114 * rgba[i + 2] as f32
}

const CRTS: [Filter; 3] = [Filter::ArcadeCrt, Filter::StudioCrt, Filter::Lines];

/// A CRT filter with its curve flat, so places in the picture stay put.
fn flat(filter: Filter) -> ScreenFilter {
    ScreenFilter { curve: 0, ..ScreenFilter::of(filter) }
}

/// The values the design chose.
#[test]
fn each_filter_has_its_values() {
    let of = |f| {
        let s = ScreenFilter::of(f);
        (s.scanlines, s.mask, s.curve, s.glow)
    };
    assert_eq!(of(Filter::ArcadeCrt), (80, Mask::Slot, 40, 30));
    assert_eq!(of(Filter::StudioCrt), (85, Mask::Grille, 0, 10));
    assert_eq!(of(Filter::Lines), (50, Mask::None, 0, 0));
    assert_eq!(of(Filter::Pixels), (0, Mask::None, 0, 0));
    for f in Filter::ALL {
        assert_eq!(Filter::parse(f.name()), Some(f));
    }
}

/// The scanlines follow the game's 384 lines: a line's centre is brighter
/// than its edges, on every line alike, and black stays black.
#[test]
fn scanlines_follow_the_games_lines() {
    let Some(mut gpu) = Renderer::for_test() else { return };
    let (w, h) = (640, 1152);
    for f in CRTS {
        let on = filtered(&mut gpu, &pattern(w, h), w, h, flat(f), None);
        dump(f.name(), w, h, &on);
        // Three output pixels a game line, on the red bars, away from the
        // edges. Three columns: a mask's stripes even out over them.
        let at = |l: u32, k: u32| (0..3).map(|x| luma(&on, w, w * 5 / 8 + 8 + x, l * 3 + k)).sum::<f32>() / 3.0;
        let (centre, border) = (at(300, 1), (at(300, 0) + at(300, 2)) / 2.0);
        // (Lines only is at half strength.)
        let over = if f == Filter::Lines { 1.05 } else { 1.1 };
        assert!(centre > border * over, "{f:?}: centre {centre} border {border}");
        for y in [h * 5 / 8, h * 3 / 4] {
            assert!(luma(&on, w, w / 16, y) < 3.0, "{f:?}: {}", luma(&on, w, w / 16, y));
        }
    }
}

/// A CRT filter keeps the picture's brightness: a mid grey averaged over a
/// few lines in the middle stays near itself.
#[test]
fn the_brightness_is_kept() {
    let Some(mut gpu) = Renderer::for_test() else { return };
    let (w, h) = (640, 1152);
    let plain = pattern(w, h);
    // Linear light over 4 game lines and 12 columns.
    let mean = |px: &[u8]| {
        let (x, y) = (w / 2 - 6, h * 3 / 8);
        let all = (0..12).flat_map(|dy| (0..12).map(move |dx| (x + dx, y + dy)));
        all.map(|(x, y)| (0..3).map(|c| (px[((y * w + x) * 4 + c) as usize] as f32 / 255.0).powf(2.2)).sum::<f32>())
            .sum::<f32>()
            / 432.0
    };
    for f in CRTS {
        let on = filtered(&mut gpu, &plain, w, h, ScreenFilter { glow: 0, ..flat(f) }, None);
        let ratio = mean(&on) / mean(&plain);
        assert!((0.8..1.15).contains(&ratio), "{f:?}: {ratio}");
    }
}

/// The same picture and filter give the same bytes, and under about 1.5
/// pixels a line there are no scanlines or mask to beat against the grid.
#[test]
fn deterministic_and_plain_at_low_density() {
    let Some(mut gpu) = Renderer::for_test() else { return };
    for f in CRTS {
        let px = pattern(320, 576);
        let a = filtered(&mut gpu, &px, 320, 576, ScreenFilter::of(f), None);
        assert!(a == filtered(&mut gpu, &px, 320, 576, ScreenFilter::of(f), None), "{f:?}");
        let low = filtered(&mut gpu, &pattern(320, 384), 320, 384, flat(f), None);
        let d = (luma(&low, 320, 200, 300) - luma(&low, 320, 200, 301)).abs();
        assert!(d < 12.0, "{f:?}: {d}");
    }
}

/// Each control changes the picture it should: a curve blanks the corners,
/// glow lights the black beside white, each mask differs.
#[test]
fn the_controls() {
    let Some(mut gpu) = Renderer::for_test() else { return };
    let (w, h) = (640, 1152);
    let white = vec![255u8; (w * h * 4) as usize];
    let f = flat(Filter::ArcadeCrt);
    let curved = filtered(&mut gpu, &white, w, h, ScreenFilter { curve: 100, ..f }, None);
    assert!(luma(&curved, w, 1, 1) < 1.0 && luma(&curved, w, w / 2, h / 2) > 100.0);
    let square = filtered(&mut gpu, &white, w, h, ScreenFilter { curve: 0, ..f }, None);
    assert!(luma(&square, w, 1, 1) > 20.0, "{}", luma(&square, w, 1, 1));
    // White on the right half only.
    let mut half = vec![0u8; (w * h * 4) as usize];
    for (i, p) in half.chunks_mut(4).enumerate() {
        p.copy_from_slice(if i as u32 % w >= w / 2 { &[255; 4] } else { &[0, 0, 0, 255] });
    }
    let dark = |px: &[u8]| (0..9).map(|k| luma(px, w, w / 2 - 12 + k, h / 2)).sum::<f32>();
    let with = filtered(&mut gpu, &half, w, h, ScreenFilter { glow: 100, ..f }, None);
    let without = filtered(&mut gpu, &half, w, h, ScreenFilter { glow: 0, ..f }, None);
    assert!(dark(&with) > dark(&without) + 30.0, "{} {}", dark(&with), dark(&without));
    let grey = vec![128u8; (w * h * 4) as usize];
    let masks = Mask::ALL.map(|mask| filtered(&mut gpu, &grey, w, h, ScreenFilter { mask, ..f }, None));
    for (i, a) in masks.iter().enumerate() {
        assert!(masks[i + 1..].iter().all(|b| a != b), "{i}");
    }
    let lines = filtered(&mut gpu, &grey, w, h, ScreenFilter { scanlines: 0, mask: Mask::None, ..f }, None);
    let at = |y| luma(&lines, w, w / 2, y);
    assert!((at(h / 2) - at(h / 2 + 1)).abs() < 2.0, "no lines at 0%");
}

/// A colour of its own for each game pixel.
fn game_colour(x: i64, y: i64) -> [u8; 4] {
    let v = |k: i64| (((x * 7 + y * 13 + k * 5).rem_euclid(11)) * 23) as u8;
    [v(0), v(1), v(2), 255]
}

/// Game pixels: at whole and at uneven scales, a picture drawn in the game's
/// pixels comes out as those pixels, every output pixel inside one exactly
/// its colour and one on a border between the colours beside it: sharp, not
/// blurred.
#[test]
fn game_pixels_are_clean_blocks() {
    let Some(mut gpu) = Renderer::for_test() else { return };
    // 3x; 1080p's 4:3 (2.903 x 2.8125); under 2x; a wide view's odd pad.
    let cases = [(1488, 1152, 0.0f32), (1440, 1080, 0.0), (900, 720, 0.0), (1920, 1080, 93.35)];
    for (w, h, pad) in cases {
        let sy = h as f32 / 384.0;
        let sx = w as f32 / (496.0 + 2.0 * pad);
        // As the compose pass draws the 2D layers: each output pixel the
        // game pixel its middle is in.
        let cell =
            |x: u32, y: u32| (((x as f32 + 0.5) / sx - pad).floor() as i64, ((y as f32 + 0.5) / sy).floor() as i64);
        let px: Vec<u8> = (0..h)
            .flat_map(|y| {
                (0..w).flat_map(move |x| {
                    let c = cell(x, y);
                    game_colour(c.0, c.1)
                })
            })
            .collect();
        let grid = Some(Grid { sx, sy, pad });
        let got = filtered(&mut gpu, &px, w, h, ScreenFilter::of(Filter::Pixels), grid);
        dump(&format!("pixels-{w}x{h}"), w, h, &got);
        let (mut inside, mut borders) = (0, 0);
        for y in 0..h {
            for x in 0..w {
                let at = ((y * w + x) * 4) as usize;
                // The game pixels this output pixel lies on.
                let lo = (x as f32 / sx - pad + 1e-3, y as f32 / sy + 1e-3);
                let hi = ((x + 1) as f32 / sx - pad - 1e-3, (y + 1) as f32 / sy - 1e-3);
                let (a, b) = ((lo.0.floor() as i64, lo.1.floor() as i64), (hi.0.floor() as i64, hi.1.floor() as i64));
                // (A partial column at a wide view's side has its middle off the picture.)
                if a.0 < -(pad as i64) || b.0 > 495 + pad as i64 {
                    continue;
                }
                let colours = [(a.0, a.1), (b.0, a.1), (a.0, b.1), (b.0, b.1)].map(|c| game_colour(c.0, c.1));
                for k in 0..3 {
                    let lo = colours.iter().map(|c| c[k]).min().unwrap() as i32;
                    let hi = colours.iter().map(|c| c[k]).max().unwrap() as i32;
                    let v = got[at + k] as i32;
                    assert!((lo - 2..=hi + 2).contains(&v), "{w}x{h} at {x},{y}: {v} not in {lo}..{hi}");
                }
                if a == b {
                    inside += 1;
                    // (Within a level: the GPU's rounding.)
                    let near = (0..3).all(|k| got[at + k].abs_diff(colours[0][k]) <= 1);
                    assert!(near, "{w}x{h} at {x},{y}: {:?} {:?}", &got[at..at + 3], colours[0]);
                } else {
                    borders += 1;
                }
            }
        }
        // At a whole scale there are no borders at all.
        assert!(inside > (w * h) / 5 && (w != 1488 || borders == 0), "{inside} {borders}");
    }
}

/// With the filter Off a frame is drawn as ever, whatever the other values
/// say, also after a filtered frame.
#[test]
fn off_is_the_frame_as_it_was() {
    let Some(mut gpu) = Renderer::for_test() else { return };
    let view = View::new(768, 4.0 / 3.0, Hud::Center);
    let base = (0..WIDTH * HEIGHT).flat_map(|i| game_colour((i % WIDTH) as i64, (i / WIDTH) as i64)).collect();
    let layers =
        Layers2d { base, side: 0, hud: vec![0; WIDTH * HEIGHT * 4], ext_w: WIDTH, backdrop: [0, 0, 0], tiles: None };
    let (render, palette) = (vec![0u8; 0x48_0000], vec![0u8; 0x2_0000]);
    let src = Sources {
        z_low: &[],
        texture_rom: &[],
        texture_point_ram: &[],
        render_ram: &render,
        palette: &palette,
        xoff: 0.0,
        yoff: 0.0,
    };
    let draw = |gpu: &mut Renderer, filter: ScreenFilter| {
        gpu.set_quality(crate::Quality { filter, ..Default::default() });
        gpu.frame(&[], &[], &src, &view, &layers)
    };
    let before = draw(&mut gpu, ScreenFilter::OFF);
    let filtered = draw(&mut gpu, ScreenFilter::of(Filter::ArcadeCrt));
    assert!(filtered != before);
    let off = ScreenFilter { filter: Filter::Off, ..ScreenFilter::of(Filter::ArcadeCrt) };
    assert!(draw(&mut gpu, off) == before);
}

/// The filter's time is measured where the device can.
#[test]
fn the_filters_time() {
    let Some(mut gpu) = Renderer::for_test() else { return };
    let timed = gpu.device.features().contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);
    let px = pattern(320, 576);
    let mut times = Vec::new();
    for _ in 0..8 {
        filtered(&mut gpu, &px, 320, 576, ScreenFilter::of(Filter::ArcadeCrt), None);
        times.extend(gpu.take_filter_times());
    }
    assert_eq!(times.is_empty(), !timed, "{times:?}");
    assert!(times.iter().all(|t| *t > 0.0 && *t < 1000.0), "{times:?}");
}

/// The wipe copies a rectangle of the kept picture and nothing else.
#[test]
fn wipe_copies_the_rectangle_only() {
    let Some(mut gpu) = Renderer::for_test() else { return };
    let (w, h) = (64, 32);
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
    let paint = |gpu: &mut Renderer, t: &wgpu::Texture, v: u8| {
        let view = t.create_view(&Default::default());
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        let c = v as f64 / 255.0;
        drop(enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color { r: c, g: c, b: c, a: 1.0 }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        }));
        gpu.queue.submit([enc.finish()]);
    };
    let target = gpu.texture("wipe target", w, h, usage);
    paint(&mut gpu, &target, 200);
    gpu.wipe_source(w, h, FORMAT);
    let before = gpu.screen.before.as_ref().unwrap().texture.clone();
    paint(&mut gpu, &before, 50);
    gpu.wipe(&target.create_view(&Default::default()), FORMAT, (8, 4, 20, 10));
    let got = gpu.read_texture(&target, w, h);
    let at = |x: u32, y: u32| got[((y * w + x) * 4) as usize];
    assert_eq!((at(8, 4), at(27, 13)), (50, 50), "inside");
    assert_eq!((at(7, 4), at(28, 13), at(8, 3), at(27, 14)), (200, 200, 200, 200), "outside");
}
