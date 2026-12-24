//! Photo mode's renderer side: a photo of an empty board frame draws and
//! reads back at both output formats (blur, depth of field and the HUD
//! on), draws again, picks a depth; and what a draw sets in the renderer
//! comes back even when it panics.

use crate::photo::{restoring, Look, Request, Shot};
use crate::{BoardFrame, Renderer};
use model2::video::{Hud, View};

fn texture(gpu: &Renderer, format: wgpu::TextureFormat, w: u32, h: u32) -> wgpu::Texture {
    gpu.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("photo test"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

#[test]
fn a_photo_draws_in_both_output_formats_and_again() {
    let Some(mut gpu) = Renderer::for_test() else { return };
    let frame = BoardFrame::blank();
    let (w, h) = (160u32, 90u32);
    let view = View::new(h as usize, w as f32 / h as f32, Hud::Center);
    let shots: Vec<Shot> = (0..4).map(|_| Shot { stream: &[], z_low: &[], points: &[], light: None }).collect();
    let look = Look { aperture: 0.02, ..Look::default() };
    let req = Request { view, shots: &shots, hud: true, hide_base: false, look, bloom_levels: 0, near: 0.0 };
    for format in [wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureFormat::Bgra8Unorm] {
        let t = texture(&gpu, format, w, h);
        let target = t.create_view(&Default::default());
        let device = gpu.device().clone();
        let r = crate::catch(&device, || gpu.photo(&frame, &req, &target, format, (0, 0), (w, h)));
        assert!(r.is_ok(), "{format:?}: {r:?}");
        // The photo's own state is back as it was.
        assert_eq!(gpu.photo_state(), ((false, false), 0, 0.0), "{format:?}");
        assert!(gpu.photo_again(&target, format, (0, 0), (w, h)), "{format:?}: nothing to draw again");
        let px = gpu.try_read_texture(&t, w, h).expect("read back");
        assert_eq!(px.len(), (w * h * 4) as usize, "{format:?}");
        let _ = gpu.photo_iz_at(w / 2, h / 2);
        assert!(gpu.photo_iz_at(w * 4, 0).is_none());
        gpu.photo_release();
    }
}

/// A pack with one image for every tile pattern.
struct AllTiles(std::sync::Arc<model2::enhance::Rgba>);

impl model2::enhance::TexturePack for AllTiles {
    fn find(&mut self, _: &model2::enhance::TexInfo) -> model2::enhance::Found {
        model2::enhance::Found::Missing
    }
    fn has_tiles(&self) -> bool {
        true
    }
    fn find_tile(&mut self, _: &model2::enhance::TileInfo) -> model2::enhance::Found {
        model2::enhance::Found::Image(self.0.clone())
    }
}

/// The game's frame is itself again after other 2D layers were drawn in
/// between: a photo without the HUD, a pack's tile images. (Its layers are
/// kept, and not uploaded again while the textures still hold them.)
#[test]
fn a_frame_comes_back_after_a_photo_and_after_a_pack() {
    let Some(mut gpu) = Renderer::for_test() else { return };
    // One HUD pattern over the whole of plane A's first map.
    let (mut tiles, mut palette) = (vec![0u8; 0x20_0000], vec![0u8; 0x2_0000]);
    tiles[0x8_0000 + 0x81 * 32..][..32].fill(0x55);
    for i in 0..0x1000 {
        tiles[i * 2..i * 2 + 2].copy_from_slice(&0x8081u16.to_le_bytes());
    }
    for c in palette[..0x2000].as_chunks_mut::<2>().0 {
        *c = 0x3ffu16.to_le_bytes();
    }
    for ch in 0..3 {
        for c in 0..32 {
            palette[0x1_0000 + ch * 0x4000 + (c * 256 + 0x40) * 2] = (c * 8) as u8;
        }
    }
    palette[..2].copy_from_slice(&0u16.to_le_bytes());
    let frame = BoardFrame::with_tiles(1, tiles, palette);
    let (w, h) = (160u32, 90u32);
    let view = View::new(h as usize, w as f32 / h as f32, Hud::Edges);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let t = texture(&gpu, format, w, h);
    let target = t.create_view(&Default::default());
    let draw = |gpu: &mut Renderer| {
        gpu.present_board(&frame, None, None, &view, &target, format, (0, 0));
        gpu.try_read_texture(&t, w, h).expect("read back")
    };
    let first = draw(&mut gpu);
    let middle = ((h / 2 * w + w / 2) * 4) as usize;
    assert_ne!(first[middle..middle + 3], [0; 3], "the HUD is drawn");

    let shots = [Shot { stream: &[], z_low: &[], points: &[], light: None }];
    let req = Request {
        view,
        shots: &shots,
        hud: false,
        hide_base: false,
        look: Look::default(),
        bloom_levels: 0,
        near: 0.0,
    };
    gpu.photo(&frame, &req, &target, format, (0, 0), (w, h));
    let photo = gpu.try_read_texture(&t, w, h).expect("read back");
    assert!(photo != first, "the photo has no HUD");
    assert!(draw(&mut gpu) == first, "after a photo");

    let red = [255u8, 0, 0, 255].repeat(64);
    let image = std::sync::Arc::new(model2::enhance::Rgba { width: 8, height: 8, data: red });
    gpu.set_pack(Some(Box::new(AllTiles(image))));
    assert!(draw(&mut gpu) != first, "the pack's image is drawn");
    gpu.set_pack(None);
    assert!(draw(&mut gpu) == first, "after a pack");
}

/// A map passing scroll zero goes on past the sides; after a state load that
/// lands on the same frame number the same picture is a page, not the old
/// state's pan.
#[test]
fn a_load_at_the_same_frame_forgets_the_pan() {
    let Some(mut gpu) = Renderer::for_test() else { return };
    let (w, h) = (160u32, 90u32);
    let view = View::new(h as usize, w as f32 / h as f32, Hud::Edges);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let target = texture(&gpu, format, w, h).create_view(&Default::default());
    let pan = |gpu: &mut Renderer, frame: u64, scroll: u8| {
        let mut tiles = vec![0u8; 0x20_0000];
        // Plane B's two maps, scrolled sideways.
        (tiles[0xa004], tiles[0xa006]) = (scroll, scroll);
        let f = BoardFrame::with_tiles(frame, tiles, vec![0; 0x2_0000]);
        gpu.present_board(&f, None, None, &view, &target, format, (0, 0));
        gpu.tile_cache.as_ref().expect("a wide view keeps the planes").pan
    };
    let still = pan(&mut gpu, 6, 0);
    pan(&mut gpu, 7, 2);
    let passing = pan(&mut gpu, 8, 0);
    assert_ne!(passing, still, "panning through zero");
    // A one-off picture goes on from the last frame.
    gpu.reset_temporal();
    assert_eq!(pan(&mut gpu, 8, 0), passing);
    gpu.reset_history();
    assert_eq!(pan(&mut gpu, 8, 0), still, "after a load");
    assert!(gpu.own_frame.is_none());
}

/// A line of the HUD that slides in, passes the middle and stops is at the
/// same place on the GPU as in the software picture, in every frame (saved
/// frames have no history, so `gpu-check` never sees one slide).
#[test]
fn a_sliding_line_is_where_the_software_draws_it() {
    let Some(mut gpu) = Renderer::for_test() else { return };
    let put = |t: &mut [u8], off: usize, v: u16| t[off..off + 2].copy_from_slice(&v.to_le_bytes());
    let (mut tiles, mut palette) = (vec![0u8; 0x20_0000], vec![0u8; 0x2_0000]);
    // Plane A one 1024-pixel surface scrolled line by line, plane B off; 63
    // cells of a red pattern on cell row 20, longer than the screen is wide,
    // so an end of it is past a side on the way.
    put(&mut tiles, 0xa000, 0x8000);
    put(&mut tiles, 0xa008, 0x4000);
    put(&mut tiles, 0xa008 + 2, 0x4000);
    put(&mut tiles, 0xa008 + 4, 0x8000);
    put(&mut tiles, 0xa008 + 6, 0x8000);
    tiles[0x80000 + 32..][..32].fill(0x11);
    (0..63).for_each(|c| put(&mut tiles, (c / 64) * 0x2000 + (20 * 64 + c % 64) * 2, 0x8001));
    put(&mut palette, 2, 0x001f);
    for ch in 0..3 {
        for c in 0..32 {
            palette[0x1_0000 + ch * 0x4000 + (c * 256 + 0x40) * 2] = (c * 8) as u8;
        }
    }
    let (w, h) = (896u32, 384u32);
    let view = View::new(h as usize, w as f32 / h as f32, Hud::Edges);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let t = texture(&gpu, format, w, h);
    let target = t.create_view(&Default::default());
    // The columns of a line through the text where `channel` alone is lit.
    let lit = |px: &[u8], size: usize, channel: usize| -> Vec<usize> {
        let line = &px[164 * w as usize * size..][..w as usize * size];
        let is = |p: &[u8]| (0..3).all(|c| (p[c] > 128) == (c == channel));
        line.chunks(size).enumerate().filter(|p| is(p.1)).map(|p| p.0).collect()
    };
    // Without a texture pack, and with one that paints the tiles green. It
    // stops with its left end off the screen, and stays there.
    let green = [0u8, 255, 0, 255].repeat(64);
    let image = std::sync::Arc::new(model2::enhance::Rgba { width: 8, height: 8, data: green });
    for channel in [0, 1] {
        if channel == 1 {
            gpu.set_pack(Some(Box::new(AllTiles(image.clone()))));
            gpu.reset_history();
        }
        let mut follow = model2::video::PanTracker::default();
        let (mut slid, mut places) = (0, std::collections::HashSet::new());
        for (n, scroll) in (0..80_i32).map(|i| (520 - 8 * i).rem_euclid(1024) as u16).chain([912; 40]).enumerate() {
            (160..168).for_each(|y| put(&mut tiles, 0x8000 + 2 * y, scroll));
            let frame = BoardFrame::with_tiles(n as u64 + 1, tiles.clone(), palette.clone()).with_quad();
            gpu.present_board(&frame, None, None, &view, &target, format, (0, 0));
            let ours = gpu.try_read_texture(&t, w, h).expect("read back");
            let slides = follow.slides(n as u64 + 1, &tiles, &palette, &view);
            slid += !slides.is_empty() as u32;
            let covered = vec![true; (w * h) as usize];
            let black = vec![0; covered.len() * 3];
            let theirs = model2::video::compose(&tiles, &palette, Some((&black, &covered)), &view.with_slides(slides));
            assert_eq!(lit(&ours, 4, channel), lit(&theirs, 3, 0), "frame {n}, scroll {scroll}");
            places.insert(lit(&ours, 4, channel).first().copied());
        }
        assert!(slid > 80 && slid < 110, "slides, then stands: {slid}");
        assert!(places.len() > 50);
    }
}

/// A sky the game keeps in its work RAM is drawn from the RAM taken with the
/// frame's tiles, as the software draws it, also when only the RAM changes.
#[test]
fn a_sky_in_ram_is_the_frames_own() {
    use model2::sky::SkySource;
    use romset::{SkyLayout, SkySpec};
    let Some(mut gpu) = Renderer::for_test() else { return };
    let put = |t: &mut [u8], off: usize, v: u16| t[off..off + 2].copy_from_slice(&v.to_le_bytes());
    let (mut tiles, mut palette) = (vec![0u8; 0x20_0000], vec![0u8; 0x2_0000]);
    // Plane A off; plane B scrolled down a line, over it columns 0-63 of a
    // panorama of 128: red, a tile of its own each.
    put(&mut tiles, 0xa008, 0x8000);
    put(&mut tiles, 0xa008 + 2, 0x8000);
    put(&mut tiles, 0xa008 + 4, 1);
    put(&mut tiles, 0xa008 + 6, 0x8000);
    let entry = |c: usize| 1 + c as u16;
    for c in 0..64 {
        tiles[0x80000 + 32 * (1 + c)..][..32].fill(0x11);
        (0..64).for_each(|r| put(&mut tiles, 2 * 0x2000 + (r * 64 + c) * 2, entry(c)));
    }
    // Two tiles for the columns beside it: green and blue.
    tiles[0x80000 + 32 * 100..][..32].fill(0x22);
    tiles[0x80000 + 32 * 101..][..32].fill(0x33);
    (1..4).for_each(|p| put(&mut palette, 2 * p, [0, 0x001f, 0x03e0, 0x7c00][p]));
    for ch in 0..3 {
        for c in 0..32 {
            palette[0x1_0000 + ch * 0x4000 + (c * 256 + 0x40) * 2] = (c * 8) as u8;
        }
    }
    let layout = SkyLayout::Ram { at: 0, column: 2, row: 256, rows: 64 };
    let spec = SkySpec { map: 2, slots: &[], sectors: 4, first_row: 0, layout };
    let sky: &'static SkySource = Box::leak(Box::new(SkySource::from_rom(&spec, &|_, _| None).unwrap()));
    let (w, h) = (896u32, 384u32);
    let view = View::new(h as usize, w as f32 / h as f32, Hud::Edges).with_sky(Some(sky));
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let t = texture(&gpu, format, w, h);
    let target = t.create_view(&Default::default());
    let black = vec![0; (w * h * 3) as usize];
    // (A pixel of 3D: without any, the sides are black.)
    let covered: Vec<bool> = (0..w * h).map(|i| i == h / 2 * w + w / 2).collect();
    let (mut sides, mut n) = (Vec::new(), 0);
    // The columns beside the map green, then blue, then no panorama: the
    // map again. Only the RAM differs.
    for beside in [Some(100), Some(101), None] {
        let ram: Vec<u8> = beside.map_or(Vec::new(), |b| {
            (0..64 * 128).flat_map(|i| (if i % 128 < 64 { entry(i % 128) } else { b }).to_le_bytes()).collect()
        });
        // (Drawn for two game frames: it has to stand for one.)
        for _ in 0..2 {
            n += 1;
            let frame = BoardFrame::with_tiles(n, tiles.clone(), palette.clone()).with_quad().with_sky(ram.clone());
            gpu.present_board(&frame, None, None, &view, &target, format, (0, 0));
        }
        let ours = gpu.try_read_texture(&t, w, h).expect("read back");
        let theirs = model2::video::compose(&tiles, &palette, Some((&black, &covered)), &view);
        let line = 10 * w as usize;
        let at = |px: &[u8], n: usize, x: usize| px[(line + x) * n..][..3].to_vec();
        for x in [4, 100, 448, 700, 890] {
            let (a, b) = (at(&ours, 4, x), at(&theirs, 3, x));
            assert!(a.iter().zip(&b).all(|(a, b)| a.abs_diff(*b) < 2), "{beside:?} at {x}: {a:?} {b:?}");
        }
        sides.push((0..3).max_by_key(|&c| at(&ours, 4, 890)[c]));
    }
    assert_eq!(sides, [Some(1), Some(2), Some(0)]);
}

#[test]
fn a_readback_over_the_buffer_limit_is_an_error() {
    let Some(gpu) = Renderer::for_test() else { return };
    let limit = gpu.device().limits().max_buffer_size;
    let side = ((limit / 4) as f64).sqrt() as u32 + 64;
    // Not made: refused first, before any texture is needed.
    let t = texture(&gpu, wgpu::TextureFormat::Rgba8Unorm, 8, 8);
    let r = gpu.try_read_texture(&t, side, side);
    assert!(r.is_err_and(|e| e.contains("MB")));
}

struct State {
    a: u32,
    b: f32,
}

#[test]
fn state_set_in_a_draw_comes_back_after_a_panic() {
    let mut s = State { a: 1, b: 2.0 };
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        restoring(
            &mut s,
            |s| (s.a, s.b),
            |s, (a, b)| (s.a, s.b) = (a, b),
            |s| {
                (s.a, s.b) = (9, 9.0);
                panic!("draw failed");
            },
        )
    }));
    assert!(r.is_err());
    assert_eq!((s.a, s.b), (1, 2.0));
    let ok = restoring(
        &mut s,
        |s| s.a,
        |s, a| s.a = a,
        |s| {
            s.a = 5;
            s.a * 2
        },
    );
    assert_eq!((ok, s.a), (10, 1));
}
