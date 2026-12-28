//! A Model 2 board's frame as the renderer reads it: borrowed from a bus
//! ([`BoardRef`]), or held apart from the machine ([`BoardFrame`]) so it
//! can be drawn on another thread while the machine runs its next frame.

use model2::raster::Sources;
use model2::Model2Bus;
use std::sync::Arc;

/// The memory a frame is drawn from, and its versions
/// (`Model2Bus::video_ram_versions`) and 3D screen offsets.
#[derive(Clone, Copy)]
pub(crate) struct BoardRef<'a> {
    pub texture_rom: &'a [u16],
    pub render_ram: &'a [u8],
    pub palette: &'a [u8],
    pub tiles: &'a [u8],
    /// `Model2Bus::sky_ram`.
    pub sky: &'a [u8],
    pub sync: (f32, f32),
    pub versions: (u64, u64),
    /// `Model2Bus::black_level`.
    pub black: f32,
    /// The game's frame count (`Model2Bus::frames`), for the pack
    /// diagnostic's blocks.
    pub frame: u64,
}

impl<'a> BoardRef<'a> {
    /// `b`'s frame, with `tiles` from [`Model2Bus::shown_tiles`].
    pub fn of(b: &'a Model2Bus, tiles: &'a [u8]) -> Self {
        BoardRef {
            texture_rom: &b.texture_rom,
            render_ram: b.render_ram(),
            palette: b.palette_ram(),
            tiles,
            sky: b.sky_ram(),
            sync: b.sync_offsets(),
            versions: b.video_ram_versions(),
            black: b.black_level(),
            frame: b.frames,
        }
    }

    /// The rasteriser's sources with texture point RAM `points`, and the
    /// stream's `z_low` ([`Sources::z_low`]).
    pub fn sources(&self, points: &'a [u16], z_low: &'a [u8]) -> Sources<'a> {
        Sources {
            z_low,
            texture_rom: self.texture_rom,
            texture_point_ram: points,
            render_ram: self.render_ram,
            palette: self.palette,
            xoff: self.sync.0,
            yoff: self.sync.1,
        }
    }
}

/// One frame of a board, copied out of its bus by [`BoardFrame::capture`]
/// so the machine can run on while it is drawn
/// ([`crate::Renderer::present_board`]): what the `present_bus*` calls
/// read from the bus and its geometrizer. The texture ROM is shared, render
/// and palette RAM are copied only when their versions changed since the
/// last capture (render RAM is 7 MB; most frames don't touch it), tile RAM
/// (1 MB), a sky kept in work RAM and the raster stream every time. Kept and reused from frame to
/// frame, so it allocates once.
#[derive(Default)]
pub struct BoardFrame {
    texture_rom: Option<Arc<[u16]>>,
    render_ram: Vec<u8>,
    palette: Vec<u8>,
    tiles: Vec<u8>,
    sky: Vec<u8>,
    /// Versions of render and palette RAM as copied (None: not yet, or
    /// forgotten).
    copied: Option<(u64, u64)>,
    sync: (f32, f32),
    versions: (u64, u64),
    black: f32,
    frame: u64,
    /// The geometrizer's output drawn: its raster stream and texture point
    /// RAM, and its smooth motion frame and lighting side channel if it
    /// recorded them.
    stream: Vec<u32>,
    z_low: Vec<u8>,
    points: Vec<u16>,
    smooth: Option<Arc<model2::smooth::Frame>>,
    light: Option<Arc<model2::light::Frame>>,
    late: bool,
    /// Bytes the last capture copied (diagnostics).
    pub bytes: usize,
}

impl BoardFrame {
    /// An empty board's memories at full size (nothing drawn), for tests
    /// that need a frame without a game.
    #[cfg(test)]
    pub(crate) fn blank() -> Self {
        BoardFrame {
            render_ram: vec![0; 0x70_0000],
            palette: vec![0; 0x2_0000],
            tiles: vec![0; 0x20_0000],
            texture_rom: Some(vec![0u16; 0x1000].into()),
            ..Default::default()
        }
    }

    /// [`BoardFrame::blank`] as game frame `frame`, with this tile RAM and
    /// palette RAM.
    #[cfg(test)]
    pub(crate) fn with_tiles(frame: u64, tiles: Vec<u8>, palette: Vec<u8>) -> Self {
        BoardFrame { frame, tiles, palette, ..Self::blank() }
    }

    /// This frame with `sky` as its panorama (`Model2Bus::sky_ram`).
    #[cfg(test)]
    pub(crate) fn with_sky(self, sky: Vec<u8>) -> Self {
        BoardFrame { sky, ..self }
    }

    /// This frame with one polygon, a quad in the middle of the screen, so
    /// that it counts as one with 3D.
    #[cfg(test)]
    pub(crate) fn with_quad(self) -> Self {
        let xy = |x: u32, y: u32| x << 12 | y;
        let mut stream = vec![0xff00_0003, xy(0, 0), xy(495, 383)];
        stream.extend([xy(248, 192); 4]);
        let point = |x: f32, y: f32| [x, y, 10.0].map(|v| v.to_bits() >> 8);
        stream.extend([0xff00_0001, 0, 0]);
        stream.extend([point(300.0, -200.0), point(-300.0, -200.0)].concat());
        stream.extend([1 | 1 << 8 | 1 << 10 | 1 << 17, 0, 0]);
        stream.extend([point(300.0, 200.0), point(-300.0, 200.0)].concat());
        stream.push(0xff00_000f);
        BoardFrame { stream, ..self }
    }

    /// Copy `bus`'s current frame: the geometrizer's frame just finished
    /// (as `present_bus` draws), or with `late` the one before it (as
    /// `present_bus_last` draws, while the newest is still being worked
    /// out). Waits for the geometrizer unless `late`.
    pub fn capture(&mut self, bus: &mut Model2Bus, late: bool) {
        if !late {
            bus.geo.sync();
        }
        let tiles = bus.shown_tiles();
        let b = BoardRef::of(bus, &tiles);
        if self.texture_rom.as_ref().is_none_or(|t| !Arc::ptr_eq(t, &bus.texture_rom)) {
            self.texture_rom = Some(bus.texture_rom.clone());
        }
        let mut bytes = 0;
        let (old_render, old_palette) = self.copied.map_or((None, None), |(r, p)| (Some(r), Some(p)));
        if old_render != Some(b.versions.0) || self.render_ram.len() != b.render_ram.len() {
            copy(&mut self.render_ram, b.render_ram);
            bytes += b.render_ram.len();
        }
        if old_palette != Some(b.versions.1) || self.palette.len() != b.palette.len() {
            copy(&mut self.palette, b.palette);
            bytes += b.palette.len();
        }
        copy(&mut self.tiles, b.tiles);
        copy(&mut self.sky, b.sky);
        bytes += b.tiles.len() + b.sky.len();
        self.copied = Some(b.versions);
        self.sync = b.sync;
        self.versions = b.versions;
        self.black = b.black;
        self.frame = b.frame;
        let geo = &bus.geo;
        let ((stream, points), z_low, smooth, light) = if late {
            (geo.last_frame(), geo.last_z_low(), geo.last_smooth().cloned(), geo.last_light().cloned())
        } else {
            let e = geo.engine();
            ((&e.stream[..], &e.texture_point_ram[..]), &e.z_low[..], e.smooth_frame(), e.light_frame())
        };
        copy(&mut self.stream, stream);
        copy(&mut self.points, points);
        copy(&mut self.z_low, z_low);
        bytes += stream.len() * 4 + points.len() * 2 + z_low.len();
        (self.smooth, self.light, self.late) = (smooth, light, late);
        self.bytes = bytes;
    }

    /// A frame from a capture (`model2::capture::Frame`, with its texture
    /// ROM) and the smooth motion frame read back from its scene, if any:
    /// what `capture` would have copied from a machine at that frame (the
    /// black level is 0). For tools that draw saved frames as the player
    /// does.
    pub fn from_capture(
        f: &model2::capture::Frame,
        texture_rom: Arc<[u16]>,
        smooth: Option<Arc<model2::smooth::Frame>>,
    ) -> Self {
        BoardFrame {
            texture_rom: Some(texture_rom),
            render_ram: f.render_ram.clone(),
            palette: f.palette.clone(),
            tiles: f.tiles.clone(),
            sky: Vec::new(),
            copied: None,
            sync: (f.xoff, f.yoff),
            versions: (f.frame + 1, f.frame + 1),
            black: 0.0,
            frame: f.frame,
            stream: f.stream.clone(),
            z_low: f.z_low.clone(),
            points: f.texture_point_ram.clone(),
            smooth,
            light: f.light_frame().map(Arc::new),
            late: false,
            bytes: 0,
        }
    }

    /// Forget what was copied, so the next capture copies everything: for
    /// another machine (run-ahead's, a new game) or a loaded state, whose
    /// RAM versions say nothing about what this holds.
    pub fn forget(&mut self) {
        self.copied = None;
    }

    /// Whether this frame holds the geometrizer's previous frame's
    /// polygons (captured `late`).
    pub fn late(&self) -> bool {
        self.late
    }

    /// The smooth motion frame recorded with the polygons drawn, if any:
    /// its in-betweens and motion data.
    pub fn smooth(&self) -> Option<&Arc<model2::smooth::Frame>> {
        self.smooth.as_ref()
    }

    /// The raster stream drawn (the game frame's own polygons).
    pub fn stream(&self) -> &[u32] {
        &self.stream
    }

    /// Whether anything was captured yet.
    pub fn is_empty(&self) -> bool {
        self.texture_rom.is_none()
    }

    pub(crate) fn board(&self) -> BoardRef<'_> {
        BoardRef {
            texture_rom: self.texture_rom.as_deref().unwrap_or(&[]),
            render_ram: &self.render_ram,
            palette: &self.palette,
            tiles: &self.tiles,
            sky: &self.sky,
            sync: self.sync,
            versions: self.versions,
            black: self.black,
            frame: self.frame,
        }
    }

    /// The bits of z the stream drops ([`Sources::z_low`]).
    pub fn z_low(&self) -> &[u8] {
        &self.z_low
    }

    /// The texture point RAM drawn with the frame's polygons.
    pub fn points(&self) -> &[u16] {
        &self.points
    }

    /// The lighting side channel recorded with the frame's polygons.
    pub fn light_frame(&self) -> Option<&Arc<model2::light::Frame>> {
        self.light.as_ref()
    }

    pub(crate) fn engine(&self) -> (&[u32], &[u16]) {
        (&self.stream, &self.points)
    }

    pub(crate) fn light(&self) -> Option<&Arc<model2::light::Frame>> {
        self.light.as_ref()
    }
}

/// `dst` = `src`, reusing `dst`'s allocation.
fn copy<T: Copy>(dst: &mut Vec<T>, src: &[T]) {
    if dst.len() == src.len() {
        dst.copy_from_slice(src);
    } else {
        dst.clear();
        dst.extend_from_slice(src);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Renderer, FORMAT};
    use i960::cpu::Bus;
    use model2::video::{Hud, View, HEIGHT, WIDTH};

    /// A light-gun game's flash left out (`Model2Bus::shown_tiles`): drawn
    /// from the bus and from a frame copied out of it, at 4:3 and wide, the
    /// frame is the one the game drew under it, its HUD included; shown, it
    /// is white; and a full mask that is no flash stays white.
    #[test]
    fn a_hidden_trigger_flash_shows_the_frame_under_it() {
        let Some(mut gpu) = Renderer::for_test() else { return };
        let game = romset::games::playable("hotd").unwrap();
        let chips = vec![Vec::new(); game.files.len()];
        let mut bus = Model2Bus::new(&romset::RomSet { game, program: vec![0; 0x1000], chips, sources: Vec::new() });
        // A red tile for the HUD, a few cells of it on plane A's first map,
        // and its second map white all over.
        for (tile, colour, entry) in [(1u32, 0x001fu16, 1u32), (0x81, 0x7fff, 0x11)] {
            (0..32).step_by(4).for_each(|o| bus.write32(0x0108_0000 + tile * 32 + o, 0x1111_1111));
            bus.write16(0x0180_0000 + entry * 2, colour);
        }
        (0..6).for_each(|x| bus.write16(0x0100_0000 + (3 * 64 + 2 + x) * 2, 0x8001));
        (0..4096).for_each(|c| bus.write16(0x0100_2000 + c * 2, 0x8081));
        let mask = |bus: &mut Model2Bus, v: u32| (0..0xc00).step_by(4).for_each(|o| bus.write32(0x0100_c000 + o, v));
        let count = |bus: &mut Model2Bus, v: u8| bus.write8(0x51_ef6c, v);
        let mut frame = BoardFrame::default();
        for view in [View::native(), View::new(HEIGHT, 21.0 / 9.0, Hud::Edges)] {
            let mut draw = |bus: &mut Model2Bus| {
                let direct = gpu.frame_bus(bus, &view);
                frame.capture(bus, false);
                let (w, h) = (view.width as u32, view.height as u32);
                let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
                let out = gpu.texture("frame", w, h, usage);
                gpu.present_board(&frame, None, None, &view, &out.create_view(&Default::default()), FORMAT, (0, 0));
                let copied = gpu.read_texture(&out, w, h);
                assert!(copied.chunks(4).zip(direct.chunks(3)).all(|(a, b)| a[..3] == *b), "the two ways agree");
                direct
            };
            let white = |rgb: &[u8]| rgb.chunks(3).filter(|p| *p == [255; 3]).count();
            bus.hide_trigger_flash = false;
            mask(&mut bus, 0);
            count(&mut bus, 0);
            let plain = draw(&mut bus);
            assert!(white(&plain) == 0 && plain.chunks(3).any(|p| p == [255, 0, 0]), "the HUD alone");
            mask(&mut bus, !0);
            count(&mut bus, 4);
            let shown = draw(&mut bus);
            assert!(white(&shown) >= WIDTH * HEIGHT, "white over the game's frame");
            bus.hide_trigger_flash = true;
            assert!(draw(&mut bus) == plain, "the frame under it");
            count(&mut bus, 0);
            assert!(draw(&mut bus) == shown, "a white card stays");
        }
    }
}
