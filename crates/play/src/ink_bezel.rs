//! The Three inks look's bezels: side art printed on vinyl, drawn here rather
//! than painted, one for each kind of cabinet. Each is a paper ground with
//! flat shapes in the look's inks and one halftone screen, drawn outwards from
//! the picture's edge and mirrored, so what is nearest the picture is the same
//! at every width and a wider screen only shows more of it.
//!
//! [`paint`] gives the art (a 4:3 window in 16:10) and the side panel that
//! carries it on to wider screens; `bezel_frame` makes its frame of them.
//! Lengths here are in units of a 720 high screen, `u` outwards from the
//! window's edge and `v` down from the top.

use romset::Kind;

/// Art pixels to a unit: the art is 1080 high.
const K: f32 = 1.5;
/// The art's height, its window's width and each side of it (16:10 in all,
/// so that shape and every wider one are filled), in pixels.
const HEIGHT: usize = 1080;
const WINDOW: usize = 1440;
const SIDE: usize = 144;
/// The side panel's width: with the art's own side, past 21:9.
const WING: usize = 480;
/// Samples each way in a pixel.
const SAMPLES: usize = 2;

type Rgb = [u8; 3];

/// The look's inks.
#[derive(Clone, Copy)]
pub struct Inks {
    pub paper: Rgb,
    pub navy: Rgb,
    pub red: Rgb,
    pub yellow: Rgb,
}

/// The painted pictures, straight RGBA.
pub struct Painted {
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
    /// The see-through window: x, y, width, height in `rgba`'s pixels.
    pub window: [f32; 4],
    pub wing_size: [usize; 2],
    pub wing: Vec<u8>,
}

/// The bezel for a `kind` of game.
pub fn paint(kind: Kind, inks: Inks) -> Painted {
    // A side and its panel, as one picture running outwards.
    let run = side(kind, inks, SIDE + WING);
    let width = SIDE * 2 + WINDOW;
    let mut rgba = vec![0; width * HEIGHT * 4];
    let mut wing = vec![0; WING * HEIGHT * 4];
    for y in 0..HEIGHT {
        let row = &run[y * (SIDE + WING)..][..SIDE + WING];
        for (x, ink) in row.iter().enumerate() {
            let px = [ink[0], ink[1], ink[2], 255];
            if x < SIDE {
                for at in [SIDE - 1 - x, SIDE + WINDOW + x] {
                    rgba[(y * width + at) * 4..][..4].copy_from_slice(&px);
                }
            } else {
                wing[(y * WING + x - SIDE) * 4..][..4].copy_from_slice(&px);
            }
        }
    }
    Painted {
        size: [width, HEIGHT],
        rgba,
        window: [SIDE as f32, 0.0, WINDOW as f32, HEIGHT as f32],
        wing_size: [WING, HEIGHT],
        wing,
    }
}

/// `width` columns of the art outwards from the window's edge.
fn side(kind: Kind, inks: Inks, width: usize) -> Vec<Rgb> {
    let mut out = Vec::with_capacity(width * HEIGHT);
    let step = 1.0 / (SAMPLES as f32 * K);
    for y in 0..HEIGHT {
        for x in 0..width {
            let mut sum = [0u32; 3];
            for j in 0..SAMPLES {
                for i in 0..SAMPLES {
                    let u = (x * SAMPLES + i) as f32 * step + step / 2.0;
                    let v = (y * SAMPLES + j) as f32 * step + step / 2.0;
                    let ink = at(kind, inks, u, v);
                    for (s, c) in sum.iter_mut().zip(ink) {
                        *s += u32::from(c);
                    }
                }
            }
            let n = (SAMPLES * SAMPLES) as u32;
            out.push(sum.map(|s| ((s + n / 2) / n) as u8));
        }
    }
    out
}

/// Whether a halftone screen of `tone` (0 to 1), at `angle` degrees with
/// `pitch`, has a dot here.
fn dot(u: f32, v: f32, tone: f32, angle: f32, pitch: f32) -> bool {
    let (sin, cos) = angle.to_radians().sin_cos();
    let cell = |a: f32| (a / pitch).rem_euclid(1.0) * pitch - pitch / 2.0;
    let (a, b) = (cell(u * cos + v * sin), cell(v * cos - u * sin));
    tone > 0.015 && a.hypot(b) < pitch / 2.0 * tone.min(1.0).sqrt() * 1.13
}

/// The ink at `(u, v)`.
fn at(kind: Kind, inks: Inks, u: f32, v: f32) -> Rgb {
    let Inks { paper, navy, red, yellow } = inks;
    // The screen's surround, the same on every kind: a keyline pair.
    if u < 12.0 {
        return navy;
    }
    if (14.0..17.0).contains(&u) {
        return red;
    }
    let foot = 720.0 - v;
    let mut c = paper;
    match kind {
        // Speed stripes climbing away from the screen, a screened fade from
        // the top, chequers at the sill.
        Kind::Racing => {
            if v < 150.0 || (v < 330.0 && dot(u, v, 1.0 - (v - 150.0) / 170.0, 45.0, 7.0)) {
                c = navy;
            }
            let up = v + u * 0.55;
            for (top, thick, ink) in
                [(470.0, 70.0, red), (548.0, 24.0, yellow), (580.0, 10.0, navy), (330.0, 14.0, red)]
            {
                if (top..top + thick).contains(&up) {
                    c = ink;
                }
            }
            if foot <= 64.0 && u >= 12.0 {
                let square = ((u - 12.0) / 32.0) as i32 + i32::from(foot <= 32.0);
                if square % 2 == 0 {
                    c = navy;
                }
            }
            if (66.0..=70.0).contains(&foot) {
                c = navy;
            }
        }
        // A burst from the foot of the screen, a slash across it, an impact
        // disc.
        Kind::Fighting => {
            let turn = foot.atan2(u) + 0.02;
            let ray = (turn / (std::f32::consts::PI / 17.1)) as usize;
            if ray < 9 {
                c = if ray % 2 == 1 { yellow } else { red };
            }
            let slash = v + u * 0.32;
            if (250.0..340.0).contains(&slash) {
                c = navy;
            } else if (340.0..352.0).contains(&slash) {
                c = yellow;
            }
            let (x, y, r) = (58.0, 150.0, 46.0);
            let far = (u - x).hypot(v - y);
            if far < r + 8.0 {
                c = paper;
            }
            if far < r {
                c = if dot(u, v, 0.15 + 0.8 * ((v - y + r) / (2.0 * r)), 75.0, 8.0) { red } else { yellow };
            }
            if (far - r).abs() < 2.0 {
                c = navy;
            }
        }
        // Target rings cut by the screen, a screened night above, hazard
        // stripes at the sill.
        Kind::Shooting => {
            if v < 430.0 && dot(u, v, 0.75 - v / 420.0 * 0.7, 45.0, 7.0) {
                c = navy;
            }
            let ring = ((u - 20.0).hypot(v - 300.0) - 26.0) / 34.0;
            if ring <= 6.0 {
                c = match ring.ceil().max(0.0) as i32 {
                    0 => red,
                    n if n % 2 == 1 => navy,
                    _ => paper,
                };
            }
            if (v - 300.0).abs() < 1.5 {
                c = navy;
            }
            if foot <= 96.0 {
                c = if (u - foot * 0.8).rem_euclid(56.0) < 28.0 { navy } else { yellow };
            } else if foot <= 102.0 {
                c = navy;
            }
        }
        // The bend of a track: lanes in three inks, a ball, a screened sky.
        Kind::Sports => {
            if v < 300.0 && dot(u, v, 0.5 - v / 300.0 * 0.5, 45.0, 7.0) {
                c = navy;
            }
            let bend = (u + 260.0).hypot(v - 1240.0);
            let lanes = [
                (980.0, 16.0, navy),
                (940.0, 62.0, red),
                (868.0, 8.0, paper),
                (850.0, 30.0, yellow),
                (812.0, 8.0, paper),
                (796.0, 90.0, navy),
                (690.0, 8.0, paper),
                (674.0, 22.0, red),
            ];
            for (out, wide, ink) in lanes {
                if bend <= out && bend > out - wide {
                    c = ink;
                }
            }
            let (x, y, r) = (54.0, 190.0, 38.0);
            let far = (u - x).hypot(v - y);
            if far < r {
                c = red;
            }
            // Its keyline and its seam.
            let from = x - r * 0.9;
            let seam = ((u - from).hypot(v - y) - r * 1.1).abs() < 1.0 && (v - y).atan2(u - from).abs() < 0.9;
            if (far - r).abs() < 2.0 || (far < r && seam) {
                c = navy;
            }
            if foot <= 260.0 && bend < 640.0 && dot(u, v, 0.3, 75.0, 8.0) {
                c = red;
            }
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    const INKS: Inks = Inks { paper: [234, 223, 194], navy: [16, 26, 58], red: [226, 48, 28], yellow: [241, 180, 36] };

    #[test]
    fn each_kind_has_its_own_mirrored_art_round_an_open_window() {
        let all = [Kind::Racing, Kind::Fighting, Kind::Shooting, Kind::Sports].map(|k| paint(k, INKS));
        for (n, p) in all.iter().enumerate() {
            let [w, h] = p.size;
            assert_eq!((w, h, p.wing_size), (1728, 1080, [480, 1080]));
            assert_eq!(p.window, [144.0, 0.0, 1440.0, 1080.0]);
            let px = |x: usize, y: usize| &p.rgba[(y * w + x) * 4..][..4];
            assert_eq!(px(864, 540)[3], 0, "the window is open");
            // The keyline against the picture, on both sides.
            assert_eq!(px(143, 500), [16, 26, 58, 255]);
            assert_eq!(px(1584, 500), [16, 26, 58, 255]);
            for y in [10, 300, 700, 1050] {
                for x in 0..SIDE {
                    assert_eq!(px(x, y), px(w - 1 - x, y));
                }
            }
            assert!(all.iter().skip(n + 1).all(|o| o.rgba != p.rgba), "kinds differ");
        }
    }
}
