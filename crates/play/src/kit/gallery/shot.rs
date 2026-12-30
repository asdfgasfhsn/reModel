//! Draw the gallery's scenes off screen and write them as PNGs, with a
//! contact sheet for each size. Needs a GPU, no window.

use super::{context, frame, kit, scenes, Scene, FRAMES, PICTURE, SIZES};
use egui::{pos2, vec2, Color32, Mesh, Rect, Shape, Vec2};
use std::path::Path;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

fn gpu() -> Result<Gpu, String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        .map_err(|e| format!("no graphics adapter: {e}"))?;
    let (device, queue) = pollster::block_on(
        adapter.request_device(&wgpu::DeviceDescriptor { label: Some("kit gallery"), ..Default::default() }),
    )
    .map_err(|e| format!("no graphics device: {e}"))?;
    Ok(Gpu { device, queue })
}

/// A made-up game picture: sky, hills, a road and a car.
fn picture() -> egui::ColorImage {
    let (w, h) = (640usize, 360usize);
    let mut px = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let ridge = 0.45 - 0.12 * (1.0 - ((fx * 3.0).fract() - 0.5).abs() * 2.0);
            let fy = y as f32 / h as f32;
            let road = ((fy - 0.54) * 0.95).max(0.0);
            let car = (fx - 0.5).abs() < 0.07 && (0.72..0.84).contains(&fy);
            let c = if car {
                [138, 46, 56]
            } else if fy > 0.54 && (fx - 0.5).abs() < road {
                [62, 64, 74]
            } else if fy > 0.54 {
                [47, 80, 56]
            } else if fy > ridge {
                [44, 70, 104]
            } else {
                [58, 95, 138]
            };
            px[(y * w + x) * 4..][..4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([w, h], &px)
}

/// Draw `scene` at `size` and read it back, RGBA.
fn draw(gpu: &Gpu, scene: &Scene, (w, h): (u32, u32)) -> Vec<u8> {
    let size = vec2(w as f32, h as f32);
    let ctx = context(size);
    let mut renderer = egui_wgpu::Renderer::new(&gpu.device, FORMAT, Default::default());
    let mut kit = kit(scene);
    let texture = ctx.load_texture("kit-picture", picture(), egui::TextureOptions::LINEAR);
    kit.set_picture(PICTURE, texture.id());
    let _own: Vec<egui::TextureHandle> = scene
        .art
        .iter()
        .map(|(id, image, aspect)| {
            let t = ctx.load_texture("own", (**image).clone(), egui::TextureOptions::LINEAR);
            let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            kit.set_picture_part(*id, t.id(), all, *aspect);
            t
        })
        .collect();
    // (Held while it draws.)
    let _art = scene.figure.clone().map(|f| {
        let image = f.art.and_then(crate::figure::load);
        let art = image.map(|i| ctx.load_texture("figure", i, egui::TextureOptions::LINEAR));
        let id = art.as_ref().map(|t| t.id());
        kit.set_figure(Some(Box::new(move |p, r, s| f.draw(p, r, s, id))));
        art
    });
    let under = |ui: &mut egui::Ui| {
        let r = Rect::from_min_size(egui::Pos2::ZERO, size);
        let p = ui.painter();
        p.rect_filled(r, 0.0, Color32::from_rgb(4, 6, 11));
        let mut mesh = Mesh::with_texture(texture.id());
        mesh.add_rect_with_uv(r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        p.add(Shape::mesh(mesh));
    };
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("kit gallery"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [w, h], pixels_per_point: 1.0 };
    let mut jobs = Vec::new();
    for i in 0..FRAMES {
        let mut out = frame(&ctx, &mut kit, scene, size, i, under);
        for (id, deltas) in &out.textures_delta.set {
            for delta in deltas {
                renderer.update_texture(&gpu.device, &gpu.queue, *id, delta);
            }
        }
        for id in &out.textures_delta.free {
            renderer.free_texture(id);
        }
        out.textures_delta.clear();
        jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
    }
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    let extra = renderer.update_buffers(&gpu.device, &gpu.queue, &mut enc, &jobs, &screen);
    {
        let mut pass = enc
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("kit gallery"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            })
            .forget_lifetime();
        renderer.render(&mut pass, &jobs, &screen);
    }
    let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("kit gallery"),
        size: (row * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    enc.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
        },
        target.size(),
    );
    gpu.queue.submit(extra.into_iter().chain([enc.finish()]));
    buffer.map_async(wgpu::MapMode::Read, .., |r| r.expect("map the gallery's picture"));
    gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("wait for the GPU");
    let data = buffer.get_mapped_range(..).expect("the mapped picture");
    let mut out: Vec<u8> = data.chunks(row as usize).flat_map(|r| &r[..(w * 4) as usize]).copied().collect();
    // Opaque: the alpha the blending leaves is not the picture's.
    out.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
    out
}

/// A contact sheet: the pictures, four across, box filtered down.
struct Sheet {
    cell: Vec2,
    columns: usize,
    size: (usize, usize),
    rgba: Vec<u8>,
}

impl Sheet {
    const GAP: usize = 8;

    fn new(count: usize, (w, h): (u32, u32)) -> Sheet {
        let columns = 4;
        let cell = vec2(480.0, (480.0 * h as f32 / w as f32).round());
        let lines = count.div_ceil(columns);
        let size =
            (columns * (cell.x as usize + Self::GAP) + Self::GAP, lines * (cell.y as usize + Self::GAP) + Self::GAP);
        let rgba = [90, 90, 90, 255].repeat(size.0 * size.1);
        Sheet { cell, columns, size, rgba }
    }

    fn put(&mut self, i: usize, rgba: &[u8], (w, h): (u32, u32)) {
        let (cw, ch) = (self.cell.x as usize, self.cell.y as usize);
        let left = Self::GAP + (i % self.columns) * (cw + Self::GAP);
        let top = Self::GAP + (i / self.columns) * (ch + Self::GAP);
        let (w, h) = (w as usize, h as usize);
        for y in 0..ch {
            let (y0, y1) = (y * h / ch, ((y + 1) * h / ch).max(y * h / ch + 1));
            for x in 0..cw {
                let (x0, x1) = (x * w / cw, ((x + 1) * w / cw).max(x * w / cw + 1));
                let mut sum = [0u32; 3];
                for sy in y0..y1 {
                    for sx in x0..x1 {
                        for c in 0..3 {
                            sum[c] += rgba[(sy * w + sx) * 4 + c] as u32;
                        }
                    }
                }
                let n = ((y1 - y0) * (x1 - x0)) as u32;
                let at = ((top + y) * self.size.0 + left + x) * 4;
                for (out, sum) in self.rgba[at..at + 3].iter_mut().zip(sum) {
                    *out = (sum / n) as u8;
                }
            }
        }
    }
}

fn write(path: &Path, w: usize, h: usize, rgba: &[u8]) -> Result<(), String> {
    std::fs::write(path, png::encode_rgba(w, h, rgba)).map_err(|e| format!("{}: {e}", path.display()))
}

fn render(dir: &Path, only: Option<&str>) -> Result<usize, String> {
    let gpu = gpu()?;
    // The samples, then the settings screen's own pages.
    let real = || {
        crate::pages::gallery_screens().into_iter().map(|(name, screen)| Scene {
            name,
            screen,
            focus: None,
            source: crate::kit::Source::Keys,
            armed: None,
            typing: None,
            board: None,
            open: None,
            toasts: Vec::new(),
            pad: None,
            figure: None,
            front: None,
            art: Vec::new(),
        })
    };
    let scenes = &move || -> Vec<Scene> {
        let covers = crate::launcher::cover_samples().into_iter().chain(crate::launcher::cover_tab_samples()).map(
            |(name, screen, art)| Scene {
                toasts: if name.ends_with("new-controller") {
                    vec![super::sample::new_controller()]
                } else {
                    Vec::new()
                },
                focus: in_use(&screen),
                name,
                screen,
                source: crate::kit::Source::Pad,
                armed: None,
                typing: None,
                board: None,
                open: None,
                pad: None,
                figure: None,
                front: None,
                art,
            },
        );
        scenes().into_iter().chain(covers).chain(real()).filter(|s| only.is_none_or(|o| s.name.contains(o))).collect()
    };
    if scenes().is_empty() {
        return Err("no scene matches".into());
    }
    // A thread a size: the tests' build of this code is not optimised.
    let gpu = &gpu;
    std::thread::scope(|threads| {
        // (KIT_SIZES=900x1600,1280x960 draws at those instead.)
        let asked: Vec<(u32, u32)> = std::env::var("KIT_SIZES")
            .ok()
            .map(|v| {
                v.split(',')
                    .filter_map(|s| s.split_once('x'))
                    .filter_map(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
                    .collect()
            })
            .filter(|v: &Vec<_>| !v.is_empty())
            .unwrap_or_else(|| SIZES.to_vec());
        let sizes: Vec<_> =
            asked.into_iter().map(|size| threads.spawn(move || one_size(gpu, scenes, dir, size))).collect();
        sizes.into_iter().try_fold(0, |n, t| Ok(n + t.join().map_err(|_| "a size failed to draw".to_string())??))
    })
}

/// The card of the game page's shelf that says it is in use.
fn in_use(screen: &crate::kit::Screen) -> Option<egui::Id> {
    let crate::kit::Layout::Game(g) = &screen.layout else { return None };
    g.shelf.entries.iter().find_map(|e| match e {
        crate::kit::spec::Entry::Slot(s) if s.saved.as_ref().is_some_and(|l| l[0] == "In use") => {
            Some(crate::kit::parts::slot_id(&s.id))
        }
        _ => None,
    })
}

/// Every scene at one size, and their sheet.
fn one_size(
    gpu: &Gpu,
    scenes: &(dyn Fn() -> Vec<Scene> + Sync),
    dir: &Path,
    size: (u32, u32),
) -> Result<usize, String> {
    // (A look is the drawing thread's own.)
    crate::look::apply(crate::look::chosen());
    let folder = dir.join(format!("{}x{}", size.0, size.1));
    std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let scenes = scenes();
    let mut sheet = Sheet::new(scenes.len(), size);
    for (i, scene) in scenes.iter().enumerate() {
        let rgba = draw(gpu, scene, size);
        write(&folder.join(format!("{}.png", scene.name)), size.0 as usize, size.1 as usize, &rgba)?;
        sheet.put(i, &rgba, size);
    }
    write(&dir.join(format!("sheet-{}x{}.png", size.0, size.1)), sheet.size.0, sheet.size.1, &sheet.rgba)?;
    Ok(scenes.len())
}

/// `make kit-gallery`: write the gallery into KIT_OUT (only the scenes
/// whose name holds KIT_SCENE, if set).
#[test]
#[ignore = "draws pictures: make kit-gallery"]
fn write_gallery() {
    let dir = std::env::var("KIT_OUT").expect("KIT_OUT: the folder to write to");
    let only = std::env::var("KIT_SCENE").ok().filter(|n| !n.is_empty());
    // (The other look, when asked: KIT_LOOK=three-inks.)
    if std::env::var("KIT_LOOK").is_ok_and(|v| v == "three-inks") {
        crate::look::choose(crate::look::Look::ThreeInks);
    }
    let n = render(Path::new(&dir), only.as_deref()).expect("the gallery");
    println!("kit gallery: {n} pictures and a sheet per size in {dir}");
}
