//! The light-gun border (`gun_border`, docs/play.md, "Gun border"): guns such
//! as the Sinden find the screen with a camera that looks for a white
//! rectangle with black outside it. The picture shrinks to make room, the
//! border touches it, a black band is left round the border, and nothing else
//! is drawn there.

/// The black left outside the border, in percent of the window's height.
const BAND: u32 = 3;

/// The border's widths offered, percent of the window's height.
pub const WIDTHS: std::ops::RangeInclusive<u8> = 1..=5;

/// The border's brightnesses offered, percent of white.
pub const LIGHTS: std::ops::RangeInclusive<u8> = 20..=100;

/// The border's width in pixels in a window `h` pixels high.
fn width_px(h: u32, percent: u8) -> u32 {
    ((h * u32::from(percent) + 50) / 100).max(1)
}

/// The most room a picture has in a `w` x `h` window inside a border of
/// `percent`: the widest and highest it may be.
pub fn room(w: u32, h: u32, percent: u8) -> (u32, u32) {
    let inset = width_px(h, percent) + (h * BAND).div_ceil(100);
    (w.saturating_sub(2 * inset).max(1), h.saturating_sub(2 * inset).max(1))
}

/// Where the picture goes in a `w` x `h` window inside a border of `percent`:
/// the view of `aspect` that `view` makes at the greatest height there is
/// room for, in the middle, and its top left corner.
pub fn fit(
    (w, h): (u32, u32),
    aspect: f32,
    percent: u8,
    view: impl Fn(usize) -> model2::video::View,
) -> (model2::video::View, (u32, u32)) {
    let (most_w, most_h) = room(w, h, percent);
    let mut height = most_h.min((most_w as f32 / aspect) as u32).max(1);
    let mut picture = view(height as usize);
    // (A view's width is rounded to whole pixels: never past the room.)
    while picture.width as u32 > most_w && height > 1 {
        height -= 1;
        picture = view(height as usize);
    }
    let origin = (w.saturating_sub(picture.width as u32) / 2, h.saturating_sub(picture.height as u32) / 2);
    (picture, origin)
}

/// [`fit`] for a picture that is stretched to its place and has no view: its
/// left, top, width and height.
pub fn place((w, h): (u32, u32), aspect: f32, percent: u8) -> [u32; 4] {
    let (most_w, most_h) = room(w, h, percent);
    let high = most_h.min((most_w as f32 / aspect) as u32).max(1);
    let wide = ((high as f32 * aspect).round() as u32).clamp(1, most_w);
    [(w - wide.min(w)) / 2, (h - high.min(h)) / 2, wide, high]
}

/// The border of one frame: the four strips round the picture, each x, y,
/// width and height in window pixels, and their grey.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Border {
    pub strips: [[u32; 4]; 4],
    pub level: u8,
}

impl Border {
    /// The border of `percent` round the picture at `origin`, `size` pixels,
    /// in a window `window_height` high, at `light` percent of white.
    pub fn around(origin: (u32, u32), size: (u32, u32), window_height: u32, percent: u8, light: u8) -> Border {
        let b = width_px(window_height, percent);
        let ((x, y), (w, h)) = (origin, size);
        let (left, top) = (x.saturating_sub(b), y.saturating_sub(b));
        let across = w + 2 * b;
        Border {
            strips: [[left, top, across, b], [left, y + h, across, b], [left, y, b, h], [x + w, y, b, h]],
            level: ((u32::from(light.min(100)) * 255 + 50) / 100) as u8,
        }
    }

    /// The border's outside: x, y, width and height.
    pub fn outer(&self) -> [u32; 4] {
        let [top, bottom, ..] = self.strips;
        [top[0], top[1], top[2], bottom[1] + bottom[3] - top[1]]
    }
}

/// Fills the strips: a pipeline that writes the blend constant.
pub struct Fill {
    format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
}

const SHADER: &str = "
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
@fragment fn fs() -> @location(0) vec4<f32> {
    return vec4<f32>(1.0);
}
";

impl Fill {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Fill {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("gun border"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let take = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Constant,
            dst_factor: wgpu::BlendFactor::Zero,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("gun border"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState { color: take, alpha: take }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Fill { format, pipeline }
    }

    /// Draw `border` over `target` (`size` pixels), keeping what is there
    /// but under the strips; `kept` holds the pipeline between frames.
    pub fn draw(
        kept: &mut Option<Fill>,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        size: (u32, u32),
        border: Border,
    ) {
        if kept.as_ref().is_none_or(|f| f.format != format) {
            *kept = Some(Fill::new(device, format));
        }
        let Some(fill) = kept else { return };
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("gun border"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let v = f64::from(border.level) / 255.0;
            pass.set_pipeline(&fill.pipeline);
            pass.set_blend_constant(wgpu::Color { r: v, g: v, b: v, a: 1.0 });
            for [x, y, w, h] in border.strips {
                // (A window too small for it: what is inside.)
                let (w, h) = (w.min(size.0.saturating_sub(x)), h.min(size.1.saturating_sub(y)));
                if w > 0 && h > 0 {
                    pass.set_scissor_rect(x, y, w, h);
                    pass.draw(0..3, 0..1);
                }
            }
        }
        queue.submit([encoder.finish()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use model2::video::{Hud, View, HEIGHT, WIDTH};

    const WINDOWS: [(u32, u32); 7] =
        [(1920, 1080), (3440, 1440), (1512, 982), (2560, 1600), (1024, 768), (1080, 1920), (320, 240)];

    /// At every window shape, for 4:3 and wide pictures: the picture inside
    /// the border inside a black band of at least 3% on every side, the
    /// strips whole, even and touching it.
    #[test]
    fn the_picture_stands_inside_the_border_and_the_band() {
        for (w, h) in WINDOWS {
            for aspect in [4.0 / 3.0, 16.0 / 9.0, (w as f32 / h as f32).clamp(4.0 / 3.0, 32.0 / 9.0)] {
                for percent in WIDTHS {
                    let (v, (x, y)) = fit((w, h), aspect, percent, |vh| View::new(vh, aspect, Hud::Edges));
                    let (vw, vh) = (v.width as u32, v.height as u32);
                    let at = format!("{w}x{h} {aspect} {percent}%: {x},{y} {vw}x{vh}");
                    let b = width_px(h, percent);
                    let band = (h * 3).div_ceil(100);
                    assert!(x >= b + band && y >= b + band, "{at}");
                    assert!(w - (x + vw) >= b + band && h - (y + vh) >= b + band, "{at}");
                    // As large as there is room for, one way or the other.
                    let (most_w, most_h) = room(w, h, percent);
                    assert!(vw <= most_w && vh <= most_h, "{at}");
                    assert!(most_h - vh < 1 || most_w - vw <= 2, "{at}");
                    let [px, py, pw, ph] = place((w, h), aspect, percent);
                    assert!(px >= b + band && py >= b + band && pw <= most_w && ph <= most_h, "{at}");
                    assert!(pw.abs_diff(vw) <= 2 && ph.abs_diff(vh) <= 2, "{at}: {pw}x{ph}");
                    let border = Border::around((x, y), (vw, vh), h, percent, 100);
                    let [top, bottom, left, right] = border.strips;
                    assert_eq!(top, [x - b, y - b, vw + 2 * b, b], "{at}");
                    assert_eq!(bottom, [x - b, y + vh, vw + 2 * b, b], "{at}");
                    assert_eq!(left, [x - b, y, b, vh], "{at}");
                    assert_eq!(right, [x + vw, y, b, vh], "{at}");
                }
            }
        }
    }

    #[test]
    fn the_width_and_brightness_are_of_the_window_and_of_white() {
        assert_eq!((width_px(1080, 2), width_px(1440, 2), width_px(982, 2), width_px(40, 1)), (22, 29, 20, 1));
        let level = |light| Border::around((100, 100), (10, 10), 1080, 2, light).level;
        assert_eq!((level(100), level(60), level(20)), (255, 153, 51));
    }

    /// The aim follows the smaller picture: its corners are the screen's, the
    /// border and all outside it are off the screen. A wide picture's sides
    /// beyond the game's 4:3 are off it as ever.
    #[test]
    fn the_aim_follows_the_smaller_picture() {
        for (w, h) in WINDOWS {
            let aspect = 4.0 / 3.0;
            let (v, (x, y)) = fit((w, h), aspect, 2, |vh| View::new(vh, aspect, Hud::Edges));
            let at = |px: f32, py: f32| v.to_view_fraction(px - x as f32, py - y as f32);
            let (vw, vh) = (v.width as f32, v.height as f32);
            // (A 4:3 view's width is rounded to whole pixels, as ever.)
            let (left, top) = v.to_output(0.0, 0.0);
            let (right, bottom) = v.to_output(WIDTH as f32, HEIGHT as f32);
            assert!(left.abs() < 0.5 && top == 0.0 && (right - vw).abs() < 0.5 && (bottom - vh).abs() < 0.01);
            let first = at(x as f32 + left + 0.001, y as f32 + 0.001).unwrap();
            assert!(first.0 < 0.001 && first.1 < 0.001, "{w}x{h}: {first:?}");
            let last = at(x as f32 + right - 0.01, y as f32 + bottom - 0.01).unwrap();
            assert!(last.0 > 0.999 && last.1 > 0.999, "{w}x{h}: {last:?}");
            for (px, py) in [(-1.0, 1.0), (1.0, -1.0), (vw + 1.0, 1.0), (1.0, vh + 1.0)] {
                assert_eq!(at(x as f32 + px, y as f32 + py), None, "{w}x{h}: {px} {py}");
            }
        }
    }
}
