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
