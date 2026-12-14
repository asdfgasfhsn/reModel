//! PROTOTYPE (hidden `--bezel-frame`, `--bezel-fit`, `--bezel-shape`): a
//! full frame with a see-through window, drawn around the game picture at
//! any picture shape. The window is found from the art's alpha. Drawn with
//! egui under the menu, like the side bezel; emulation, HUD and the guns
//! only see the picture rectangle `fit` gives the player.

use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fit {
    /// The art as authored, round a picture contained in its window.
    Made,
    /// Nine slices: corners at their size, edges stretched to the picture.
    Stretch,
    /// A plain generated frame.
    Procedural,
    /// Today's behaviour.
    Hide,
}

impl Fit {
    pub fn parse(s: &str) -> Option<Fit> {
        Some(match s {
            "made" => Fit::Made,
            "stretch" => Fit::Stretch,
            "procedural" => Fit::Procedural,
            "hide" => Fit::Hide,
            _ => return None,
        })
    }
}

/// The see-through window of a frame, in art pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    /// Corner radius.
    pub r: f32,
}

pub struct Art {
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
    pub win: Window,
    /// Average colour of the opaque pixels.
    pub avg: [f32; 3],
}

/// The largest see-through rectangle: the bounding box of the biggest
/// connected area with alpha under 50%, searched at half size.
pub fn find_window(w: usize, h: usize, rgba: &[u8]) -> Option<Window> {
    let (sw, sh) = (w / 2, h / 2);
    let clear = |x: usize, y: usize| rgba[((y * 2) * w + x * 2) * 4 + 3] < 128;
    let mut seen = vec![false; sw * sh];
    let mut best: Option<(usize, [usize; 4])> = None;
    let mut stack = Vec::new();
    for sy in 0..sh {
        for sx in 0..sw {
            if seen[sy * sw + sx] || !clear(sx, sy) {
                continue;
            }
            let (mut n, mut bb) = (0, [sx, sy, sx, sy]);
            seen[sy * sw + sx] = true;
            stack.push((sx, sy));
            while let Some((x, y)) = stack.pop() {
                n += 1;
                bb = [bb[0].min(x), bb[1].min(y), bb[2].max(x), bb[3].max(y)];
                for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                    if nx < sw && ny < sh && !seen[ny * sw + nx] && clear(nx, ny) {
                        seen[ny * sw + nx] = true;
                        stack.push((nx, ny));
                    }
                }
            }
            if best.is_none_or(|b| n > b.0) {
                best = Some((n, bb));
            }
        }
    }
    let (_, [x0, y0, x1, y1]) = best?;
    // The corner radius: how far along the top row the window is closed.
    let mut r = 0;
    while x0 + r < x1 && !clear(x0 + r, y0 + 1) {
        r += 1;
    }
    Some(Window {
        x0: (x0 * 2) as f32,
        y0: (y0 * 2) as f32,
        x1: ((x1 + 1) * 2) as f32,
        y1: ((y1 + 1) * 2) as f32,
        r: ((r + 1) * 2) as f32,
    })
}

impl Art {
    pub fn load(path: &Path) -> Result<Art, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let (size, rgba) = if bytes.starts_with(b"\x89PNG") {
            let i = png::decode(&bytes)?;
            ([i.width, i.height], i.rgba)
        } else {
            let c = crate::art::decode(&bytes).ok_or("not a PNG or WebP image")?;
            let rgba = c.pixels.iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
            (c.size, rgba)
        };
        let win = find_window(size[0], size[1], &rgba).ok_or("the frame has no see-through window")?;
        let (mut sum, mut n) = ([0.0f64; 3], 0.0f64);
        for p in rgba.chunks_exact(4).filter(|p| p[3] > 200) {
            (0..3).for_each(|i| sum[i] += p[i] as f64);
            n += 1.0;
        }
        let avg = [0, 1, 2].map(|i| (sum[i] / n.max(1.0)) as f32);
        Ok(Art { size, rgba, win, avg })
    }
}

/// Where things go in a window of `w` x `h` pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// The game picture: x, y, width, height.
    pub pic: [f32; 4],
    /// The frame's outer rectangle: x, y, width, height.
    pub fr: [f32; 4],
    /// Slice edges (art mode): x and y in the window, u and v in the art.
    pub x: [f32; 4],
    pub y: [f32; 4],
    pub u: [f32; 4],
    pub v: [f32; 4],
    /// Corner radius of the picture opening, in window pixels.
    pub rad: f32,
}

fn contain(a: f32, x0: f32, y0: f32, x1: f32, y1: f32) -> [f32; 4] {
    let (w, h) = (x1 - x0, y1 - y0);
    let ph = h.min(w / a);
    let pw = ph * a;
    [x0 + (w - pw) / 2.0, y0 + (h - ph) / 2.0, pw, ph]
}

/// The layout for `fit` (not Hide) and a picture of aspect `pa`.
pub fn layout(art: Option<&Art>, fit: Fit, w: f32, h: f32, pa: f32) -> Layout {
    let flat = [0.0, 0.0, 1.0, 1.0];
    let (Some(art), true) = (art, fit != Fit::Procedural) else {
        let m = (h * 0.055).max(8.0);
        let pic = contain(pa, m, m, w - m, h - m);
        let fr = [pic[0] - m, pic[1] - m, pic[2] + 2.0 * m, pic[3] + 2.0 * m];
        return Layout { pic, fr, x: [0.0; 4], y: [0.0; 4], u: flat, v: flat, rad: h * 0.016 };
    };
    let (aw, ah) = (art.size[0] as f32, art.size[1] as f32);
    let f = art.win;
    let mut s0 = (w / aw).min(h / ah);
    if fit == Fit::Stretch {
        // Borders may shrink, to half at most, to keep the picture 72% of the height.
        let h_of = |s: f32| (h - (ah - f.y1 + f.y0) * s).min((w - (aw - f.x1 + f.x0) * s) / pa);
        let mut k = 1.0;
        while k > 0.5 && h_of(s0 * k) < 0.72 * h {
            k -= 0.02;
        }
        s0 *= k;
    }
    let r = f.r * s0;
    let (l, rt, t, b) = (f.x0 * s0, (aw - f.x1) * s0, f.y0 * s0, (ah - f.y1) * s0);
    let u = [0.0, (f.x0 + f.r) / aw, (f.x1 - f.r) / aw, 1.0];
    let v = [0.0, (f.y0 + f.r) / ah, (f.y1 - f.r) / ah, 1.0];
    let (fr, win, pic);
    if fit == Fit::Stretch {
        let ph = (h - t - b).min((w - l - rt) / pa);
        let pw = ph * pa;
        let (ow, oh) = (pw + l + rt, ph + t + b);
        let (fx, fy) = ((w - ow) / 2.0, (h - oh) / 2.0);
        fr = [fx, fy, ow, oh];
        win = [fx + l, fy + t, fx + l + pw, fy + t + ph];
        pic = [win[0], win[1], pw, ph];
    } else {
        let (fw, fh) = (aw * s0, ah * s0);
        let (fx, fy) = ((w - fw) / 2.0, (h - fh) / 2.0);
        fr = [fx, fy, fw, fh];
        win = [fx + l, fy + t, fx + fw - rt, fy + fh - b];
        pic = contain(pa, win[0], win[1], win[2], win[3]);
    }
    let x = [fr[0], win[0] + r, win[2] - r, fr[0] + fr[2]];
    let y = [fr[1], win[1] + r, win[3] - r, fr[1] + fr[3]];
    Layout { pic, fr, x, y, u, v, rad: r }
}

/// The picture rectangle in whole pixels (x, y, width, height).
pub fn picture(art: Option<&Art>, fit: Fit, w: u32, h: u32, pa: f32) -> [u32; 4] {
    let l = layout(art, fit, w as f32, h as f32, pa);
    let ph = l.pic[3].round().max(1.0) as u32;
    let pw = (ph as f32 * pa).round() as u32;
    let cx = l.pic[0] + l.pic[2] / 2.0;
    let x = (cx - pw as f32 / 2.0).round().max(0.0) as u32;
    [x, l.pic[1].round() as u32, pw, ph]
}

/// Signed distance to a rounded rectangle (centre c, half size hs, radius r).
fn sd_round(px: f32, py: f32, c: (f32, f32), hs: (f32, f32), r: f32) -> f32 {
    let (qx, qy) = ((px - c.0).abs() - hs.0 + r, (py - c.1).abs() - hs.1 + r);
    (qx.max(0.0).hypot(qy.max(0.0))) + qx.max(qy).min(0.0) - r
}

fn smooth(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

/// A plain frame, `fr` big, its opening `pic` (both window pixels): rounded
/// border in the art's colour, a lit inner edge.
fn plain_frame(fr: [f32; 4], pic: [f32; 4], rad: f32, avg: [f32; 3]) -> egui::ColorImage {
    let (w, h) = (fr[2].round() as usize, fr[3].round() as usize);
    let base = avg.map(|c| c * 0.55);
    let hole = (pic[0] - fr[0] + pic[2] / 2.0, pic[1] - fr[1] + pic[3] / 2.0);
    let outer_r = rad + (pic[0] - fr[0]) * 0.7;
    let mut px = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let d_in = sd_round(fx, fy, hole, (pic[2] / 2.0, pic[3] / 2.0), rad);
            let d_out = sd_round(fx, fy, (w as f32 / 2.0, h as f32 / 2.0), (w as f32 / 2.0, h as f32 / 2.0), outer_r);
            let a = smooth(-d_in) * smooth(d_out);
            // A soft top-to-bottom shade, a lit line at the opening and a dark rim outside.
            let shade = 1.15 - 0.3 * (fy / h as f32);
            let lit = (1.0 - (d_in / 3.0).abs()).clamp(0.0, 1.0) * 0.5;
            let rim = (1.0 - (-d_out / 2.5).clamp(0.0, 1.0)) * 0.6;
            let c = base.map(|b| ((b * shade + 255.0 * lit * 0.35) * (1.0 - rim) + 6.0).clamp(0.0, 255.0));
            px.extend_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, (a * 255.0) as u8]);
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([w, h], &px)
}

/// A dark, soft backdrop for the whole window with the picture rectangle cut out.
fn backdrop(w: usize, h: usize, pic: [f32; 4], avg: [f32; 3]) -> egui::ColorImage {
    let tint = avg.map(|c| 6.0 + c * 0.07);
    let mut px = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let (dx, dy) = ((fx - w as f32 / 2.0) / (w as f32 / 2.0), (fy - h as f32 / 2.0) / (h as f32 / 2.0));
            let k = (1.0 - 0.55 * (dx * dx * 0.6 + dy * dy * 0.9)).clamp(0.25, 1.0);
            let inside = fx > pic[0] && fx < pic[0] + pic[2] && fy > pic[1] && fy < pic[1] + pic[3];
            let c = tint.map(|t| (t * k * 1.6) as u8);
            px.extend_from_slice(&[c[0], c[1], c[2], if inside { 0 } else { 255 }]);
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([w, h], &px)
}

pub struct Frame {
    pub fit: Fit,
    /// `--bezel-shape`: the picture's aspect, else the window's own.
    pub shape: Option<f32>,
    pub art: Option<Art>,
    pending: Option<egui::ColorImage>,
    tex: Option<egui::TextureHandle>,
    cache: Option<(Key, egui::TextureHandle, egui::TextureHandle)>,
}

#[derive(PartialEq)]
struct Key(Fit, [i32; 4], [i32; 4], i32);

impl Frame {
    pub fn new(path: Option<&Path>, fit: Fit, shape: Option<f32>) -> Result<Frame, String> {
        let art = path.map(Art::load).transpose()?;
        let pending = art.as_ref().map(|a| egui::ColorImage::from_rgba_unmultiplied(a.size, &a.rgba));
        Ok(Frame { fit, shape, art, pending, tex: None, cache: None })
    }

    pub fn on(&self) -> bool {
        self.fit != Fit::Hide
    }

    /// The picture's aspect in a window `w` x `h`: `--bezel-shape`, else 4:3
    /// unless `wide`, in which case the window's own (clamped).
    pub fn aspect(&self, wide: bool, w: u32, h: u32, limits: (f32, f32)) -> f32 {
        self.shape.unwrap_or(if wide { (w as f32 / h.max(1) as f32).clamp(limits.0, limits.1) } else { limits.0 })
    }

    pub fn picture(&self, w: u32, h: u32, pa: f32) -> [u32; 4] {
        picture(self.art.as_ref(), self.fit, w, h, pa)
    }

    /// Paint backdrop and frame behind the menu, around the picture whose
    /// aspect is `pa`. Pixels `w` x `h`, `scale` pixels per point.
    pub fn paint(&mut self, ctx: &egui::Context, w: u32, h: u32, pa: f32, scale: f32) {
        if !self.on() {
            return;
        }
        if let Some(img) = self.pending.take() {
            self.tex = Some(ctx.load_texture("bezel-frame", img, egui::TextureOptions::LINEAR));
        }
        let l = layout(self.art.as_ref(), self.fit, w as f32, h as f32, pa);
        let pic = self.picture(w, h, pa).map(|v| v as f32);
        let avg = self.art.as_ref().map_or([60.0, 70.0, 90.0], |a| a.avg);
        let round = |a: [f32; 4]| a.map(|v| v.round() as i32);
        let key = Key(self.fit, round(pic), round(l.fr), w as i32);
        if self.cache.as_ref().is_none_or(|c| c.0 != key) {
            let back = ctx.load_texture(
                "bezel-backdrop",
                backdrop(w as usize, h as usize, pic, avg),
                egui::TextureOptions::LINEAR,
            );
            let plain = if self.fit == Fit::Procedural {
                plain_frame(l.fr, pic, l.rad, avg)
            } else {
                egui::ColorImage::new([1, 1], vec![egui::Color32::TRANSPARENT])
            };
            let plain = ctx.load_texture("bezel-plain", plain, egui::TextureOptions::LINEAR);
            self.cache = Some((key, back, plain));
        }
        let painter = ctx.layer_painter(egui::LayerId::background());
        let pt = |x: f32, y: f32| egui::pos2(x / scale, y / scale);
        let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        let Some((_, back, plain)) = &self.cache else { return };
        painter.image(
            back.id(),
            egui::Rect::from_min_max(pt(0.0, 0.0), pt(w as f32, h as f32)),
            whole,
            egui::Color32::WHITE,
        );
        if self.fit == Fit::Procedural {
            let r = egui::Rect::from_min_max(pt(l.fr[0], l.fr[1]), pt(l.fr[0] + l.fr[2], l.fr[1] + l.fr[3]));
            painter.image(plain.id(), r, whole, egui::Color32::WHITE);
        } else if let Some(tex) = &self.tex {
            for j in 0..3 {
                for i in 0..3 {
                    let r = egui::Rect::from_min_max(
                        pt(l.x[i].round(), l.y[j].round()),
                        pt(l.x[i + 1].round(), l.y[j + 1].round()),
                    );
                    let uv = egui::Rect::from_min_max(egui::pos2(l.u[i], l.v[j]), egui::pos2(l.u[i + 1], l.v[j + 1]));
                    painter.image(tex.id(), r, uv, egui::Color32::WHITE);
                }
            }
        }
    }
}

/// Parse `--bezel-shape`: `4:3`, `16:9`, `21:9`, or a number.
pub fn parse_shape(s: &str) -> Option<f32> {
    let v = match s.split_once(':') {
        Some((a, b)) => a.parse::<f32>().ok()? / b.parse::<f32>().ok()?,
        None => s.parse().ok()?,
    };
    (1.0..=4.0).contains(&v).then_some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(w: usize, h: usize, win: (usize, usize, usize, usize)) -> Vec<u8> {
        let mut px = vec![255u8; w * h * 4];
        for y in win.1..win.3 {
            for x in win.0..win.2 {
                px[(y * w + x) * 4 + 3] = 0;
            }
        }
        px
    }

    #[test]
    fn finds_the_largest_window() {
        let mut px = frame(400, 200, (60, 40, 340, 160));
        // A small see-through speck elsewhere is ignored.
        for y in 10..16 {
            for x in 10..16 {
                px[(y * 400 + x) * 4 + 3] = 0;
            }
        }
        let w = find_window(400, 200, &px).unwrap();
        assert_eq!((w.x0, w.y0, w.x1, w.y1), (60.0, 40.0, 340.0, 160.0));
        assert!(find_window(8, 8, &[255; 8 * 8 * 4]).is_none());
    }

    #[test]
    fn stretch_fits_every_shape() {
        let px = frame(1600, 900, (200, 100, 1400, 800));
        let win = find_window(1600, 900, &px).unwrap();
        let art = Art { size: [1600, 900], rgba: px, win, avg: [50.0; 3] };
        for (w, h, pa) in [(1920.0, 1080.0, 4.0 / 3.0), (1920.0, 1080.0, 16.0 / 9.0), (2560.0, 1080.0, 21.0 / 9.0)] {
            let l = layout(Some(&art), Fit::Stretch, w, h, pa);
            assert!((l.pic[2] / l.pic[3] - pa).abs() < 0.01, "shape {pa}");
            assert!(l.fr[0] >= -0.5 && l.fr[0] + l.fr[2] <= w + 0.5 && l.fr[1] + l.fr[3] <= h + 0.5);
        }
    }
}
