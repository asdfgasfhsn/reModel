//! The pictures of the controls: the pad, the wheel and pedals, and
//! the light gun (original art, `assets/controls/README.md`), where each of
//! their parts is, and the keyboard drawn from its keys.
//!
//! The art's parts are measured on the 1536 x 1024 originals and kept as
//! fractions of the picture, so the pictures can be drawn at any size; the
//! page's labels sit beside the picture with a leader line to each part
//! (`place_labels`). To check the parts by eye: `parts_over_the_art`.

use crate::controls::PadStyle;
use crate::look::pal;
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Stroke};
use romset::bindings::Input;
use romset::{PadAxis, PadButton};

/// The labels' size.
const TEXT_SIZE: f32 = 16.0;

/// A picture on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Art {
    /// A gamepad with its sticks offset (an Xbox-style pad).
    PadOffset,
    /// A gamepad with its sticks side by side (a PlayStation-style pad).
    PadSide,
    Gun,
    Wheel,
    /// Two tall sticks on one base.
    Twin,
    /// An arcade stick with eight buttons.
    Arcade,
}

impl Art {
    #[cfg(test)]
    pub const ALL: [Art; 6] = [Art::PadOffset, Art::PadSide, Art::Gun, Art::Wheel, Art::Twin, Art::Arcade];

    /// The art for a pad of this style.
    pub fn pad(style: PadStyle) -> Art {
        match style {
            PadStyle::Offset => Art::PadOffset,
            PadStyle::SideBySide => Art::PadSide,
        }
    }

    /// The image file, WebP, 1024 wide.
    pub fn bytes(self) -> &'static [u8] {
        match self {
            Art::PadOffset => include_bytes!("../assets/controls/pad-1.webp"),
            Art::PadSide => include_bytes!("../assets/controls/pad-2.webp"),
            Art::Gun => include_bytes!("../assets/controls/art-G.webp"),
            Art::Wheel => include_bytes!("../assets/controls/art-W.webp"),
            Art::Twin => include_bytes!("../assets/controls/art-T.webp"),
            Art::Arcade => include_bytes!("../assets/controls/art-S.webp"),
        }
    }

    /// The same object drawn for a printed look, in cream and navy on real
    /// transparency: the same canvas, outline and part places, so the crop
    /// and the measured parts serve both.
    pub fn printed_bytes(self) -> &'static [u8] {
        match self {
            Art::PadOffset => include_bytes!("../assets/controls/three-inks/pad-1.webp"),
            Art::PadSide => include_bytes!("../assets/controls/three-inks/pad-2.webp"),
            Art::Gun => include_bytes!("../assets/controls/three-inks/art-G.webp"),
            Art::Wheel => include_bytes!("../assets/controls/three-inks/art-W.webp"),
            Art::Twin => include_bytes!("../assets/controls/three-inks/art-T.webp"),
            Art::Arcade => include_bytes!("../assets/controls/three-inks/art-S.webp"),
        }
    }

    /// The part of the image worth showing (the originals have wide black
    /// margins): left, top, right and bottom as fractions.
    pub fn crop(self) -> [f32; 4] {
        match self {
            Art::PadOffset | Art::PadSide => [0.05, 0.02, 0.95, 0.99],
            Art::Gun => [0.06, 0.05, 0.94, 0.95],
            Art::Wheel => [0.25, 0.02, 0.75, 0.97],
            Art::Twin => [0.07, 0.08, 0.93, 0.89],
            Art::Arcade => [0.06, 0.13, 0.94, 0.87],
        }
    }

    /// Width over height of the cropped picture.
    pub fn aspect(self) -> f32 {
        let c = self.crop();
        (c[2] - c[0]) * 1536.0 / ((c[3] - c[1]) * 1024.0)
    }

    /// The picture, fitted and centred in `area`.
    pub fn fit(self, area: Rect) -> Rect {
        let a = self.aspect();
        let (w, h) = if area.width() / area.height() > a {
            (area.height() * a, area.height())
        } else {
            (area.width(), area.width() / a)
        };
        Rect::from_center_size(area.center(), vec2(w, h))
    }

    /// Where a point of the image (fractions of the whole image) is, with
    /// the cropped picture drawn in `at`.
    pub fn point(self, at: Rect, x: f32, y: f32) -> Pos2 {
        let c = self.crop();
        pos2(at.left() + (x - c[0]) / (c[2] - c[0]) * at.width(), at.top() + (y - c[1]) / (c[3] - c[1]) * at.height())
    }

    /// The cropped part's texture coordinates.
    pub fn uv(self) -> Rect {
        let c = self.crop();
        Rect::from_min_max(pos2(c[0], c[1]), pos2(c[2], c[3]))
    }
}

/// The art as an image for a texture. The originals are drawn on pure
/// black: that becomes see-through (a pixel's brightness is its opacity,
/// its colour premultiplied), so the picture sits on the card, glow and
/// all. A printed look has pictures of its own, taken as they are: their
/// navy lines are dark and must stay solid.
pub fn load(art: Art) -> Option<egui::ColorImage> {
    if crate::look::printed() {
        return crate::art::decode(art.printed_bytes());
    }
    let img = crate::art::decode(art.bytes())?;
    let pixels = img
        .pixels
        .iter()
        .map(|p| {
            let a = p.r().max(p.g()).max(p.b());
            egui::Color32::from_rgba_premultiplied(p.r(), p.g(), p.b(), a)
        })
        .collect();
    Some(egui::ColorImage { size: img.size, source_size: img.source_size, pixels })
}

/// A part of a wheel and pedals.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WheelPart {
    Rim,
    Hub,
    PaddleLeft,
    PaddleRight,
    /// The four buttons on the spokes: top left, bottom left, top right,
    /// bottom right.
    Button(u8),
    Brake,
    Gas,
}

/// A part of a light gun.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GunPart {
    Trigger,
    /// The round button on top.
    Thumb,
    /// The button on the side of the grip.
    Side,
    /// Where it points.
    Muzzle,
}

/// A part of one of the twin sticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TwinPart {
    /// The whole handle.
    Stick,
    /// Under the finger, on its outer side.
    Trigger,
    /// Under the thumb.
    Top,
}

/// A part of an arcade stick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArcadePart {
    Stick,
    /// 1 to 4 are the upper row, left to right, 5 to 8 the lower.
    Button(u8),
    /// The left and the right one of the two small buttons.
    MenuLeft,
    MenuRight,
}

/// A part of a device's picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// A button, stick (its press) or trigger of the pad.
    Pad(PadButton),
    Wheel(WheelPart),
    Gun(GunPart),
    /// Of the left stick (`true`) or the right one.
    Twin(bool, TwinPart),
    Arcade(ArcadePart),
}

/// How a part is outlined.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A rounded box (a circle, if as wide as it's tall).
    Round,
    /// A ring (the wheel's rim): only its outline is lit.
    Ring,
}

/// Where a part is: its centre and size as fractions of the whole image's
/// width and height, and where its label's leader line meets it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub part: Part,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub shape: Shape,
    /// The leader line's end, if not the centre.
    pub pin: Option<(f32, f32)>,
}

impl Spot {
    /// Where the leader line meets the part.
    pub fn pin(&self) -> (f32, f32) {
        self.pin.unwrap_or((self.x, self.y))
    }
}

/// A spot from a measurement on the 1536 x 1024 original, in pixels:
/// centre and size.
fn m(part: Part, x: f32, y: f32, w: f32, h: f32) -> Spot {
    Spot { part, x: x / 1536.0, y: y / 1024.0, w: w / 1536.0, h: h / 1024.0, shape: Shape::Round, pin: None }
}

/// The parts of `art`.
pub fn spots(art: Art) -> Vec<Spot> {
    use PadButton::*;
    let pad = |b: PadButton, x, y, w, h| m(Part::Pad(b), x, y, w, h);
    match art {
        Art::PadOffset => vec![
            pad(LeftStick, 412.0, 358.0, 190.0, 190.0),
            pad(RightStick, 1015.0, 617.0, 190.0, 190.0),
            pad(DPadUp, 542.0, 530.0, 75.0, 70.0),
            pad(DPadDown, 542.0, 685.0, 75.0, 70.0),
            pad(DPadLeft, 465.0, 606.0, 70.0, 75.0),
            pad(DPadRight, 620.0, 606.0, 70.0, 75.0),
            pad(North, 1116.0, 252.0, 96.0, 96.0),
            pad(West, 1028.0, 348.0, 96.0, 96.0),
            pad(East, 1202.0, 348.0, 96.0, 96.0),
            pad(South, 1116.0, 436.0, 96.0, 96.0),
            pad(Select, 692.0, 410.0, 88.0, 44.0),
            pad(Start, 845.0, 410.0, 88.0, 44.0),
            pad(LeftShoulder, 425.0, 142.0, 230.0, 60.0),
            pad(RightShoulder, 1115.0, 142.0, 230.0, 60.0),
            pad(LeftTrigger, 402.0, 75.0, 135.0, 75.0),
            pad(RightTrigger, 1134.0, 78.0, 128.0, 75.0),
        ],
        Art::PadSide => vec![
            pad(LeftStick, 598.0, 578.0, 175.0, 175.0),
            pad(RightStick, 937.0, 578.0, 175.0, 175.0),
            pad(DPadUp, 431.0, 283.0, 75.0, 70.0),
            pad(DPadDown, 431.0, 428.0, 75.0, 70.0),
            pad(DPadLeft, 358.0, 355.0, 70.0, 75.0),
            pad(DPadRight, 505.0, 355.0, 70.0, 75.0),
            pad(North, 1103.0, 260.0, 92.0, 92.0),
            pad(West, 1021.0, 350.0, 92.0, 92.0),
            pad(East, 1183.0, 350.0, 92.0, 92.0),
            pad(South, 1103.0, 430.0, 92.0, 92.0),
            pad(Select, 700.0, 380.0, 72.0, 38.0),
            pad(Start, 834.0, 380.0, 72.0, 38.0),
            pad(LeftShoulder, 448.0, 165.0, 205.0, 50.0),
            pad(RightShoulder, 1088.0, 165.0, 205.0, 50.0),
            pad(LeftTrigger, 382.0, 100.0, 125.0, 75.0),
            pad(RightTrigger, 1150.0, 98.0, 125.0, 75.0),
        ],
        Art::Gun => {
            let g = |p, x, y, w, h| m(Part::Gun(p), x, y, w, h);
            vec![
                g(GunPart::Trigger, 610.0, 540.0, 90.0, 140.0),
                g(GunPart::Thumb, 478.0, 125.0, 150.0, 55.0),
                g(GunPart::Side, 365.0, 555.0, 115.0, 115.0),
                g(GunPart::Muzzle, 1310.0, 322.0, 180.0, 240.0),
            ]
        }
        Art::Twin => [true, false]
            .into_iter()
            .flat_map(|left| {
                // (The right one is the left one mirrored.)
                let t = |p, x: f32, y, w, h| m(Part::Twin(left, p), if left { x } else { 1536.0 - x }, y, w, h);
                let pin = (if left { 300.0 } else { 1236.0 } / 1536.0, 500.0 / 1024.0);
                let stick = Spot { pin: Some(pin), ..t(TwinPart::Stick, 337.0, 430.0, 190.0, 450.0) };
                [stick, t(TwinPart::Trigger, 216.0, 272.0, 130.0, 124.0), t(TwinPart::Top, 353.0, 143.0, 136.0, 96.0)]
            })
            .collect(),
        Art::Arcade => {
            let a = |p, x, y, w, h| m(Part::Arcade(p), x, y, w, h);
            let button = |(i, (x, y)): (usize, (f32, f32))| {
                // The lines meet them at their outer edge, clear of the others.
                let pin = Some((x / 1536.0, if i < 4 { y - 70.0 } else { y + 70.0 } / 1024.0));
                Spot { pin, ..a(ArcadePart::Button(i as u8 + 1), x, y, 146.0, 146.0) }
            };
            let at = [
                (724.0, 418.0),
                (887.0, 388.0),
                (1051.0, 389.0),
                (1214.0, 412.0),
                (704.0, 600.0),
                (871.0, 572.0),
                (1039.0, 572.0),
                (1204.0, 596.0),
            ];
            let mut out = vec![
                a(ArcadePart::Stick, 368.0, 453.0, 178.0, 178.0),
                Spot {
                    pin: Some((1161.0 / 1536.0, 238.0 / 1024.0)),
                    ..a(ArcadePart::MenuLeft, 1161.0, 218.0, 108.0, 46.0)
                },
                Spot {
                    pin: Some((1308.0 / 1536.0, 198.0 / 1024.0)),
                    ..a(ArcadePart::MenuRight, 1308.0, 218.0, 108.0, 46.0)
                },
            ];
            out.extend(at.into_iter().enumerate().map(button));
            out
        }
        Art::Wheel => {
            let w = |p, x, y, w, h| m(Part::Wheel(p), x, y, w, h);
            let rim = Spot {
                shape: Shape::Ring,
                pin: Some((497.0 / 1536.0, 250.0 / 1024.0)),
                ..w(WheelPart::Rim, 765.0, 325.0, 570.0, 570.0)
            };
            vec![
                rim,
                w(WheelPart::Hub, 765.0, 328.0, 150.0, 150.0),
                w(WheelPart::PaddleLeft, 612.0, 238.0, 75.0, 105.0),
                w(WheelPart::PaddleRight, 915.0, 235.0, 75.0, 105.0),
                w(WheelPart::Button(0), 607.0, 308.0, 52.0, 52.0),
                w(WheelPart::Button(1), 607.0, 358.0, 52.0, 52.0),
                w(WheelPart::Button(2), 912.0, 305.0, 52.0, 52.0),
                w(WheelPart::Button(3), 912.0, 358.0, 52.0, 52.0),
                w(WheelPart::Brake, 672.0, 795.0, 125.0, 150.0),
                w(WheelPart::Gas, 856.0, 790.0, 110.0, 170.0),
            ]
        }
    }
}

/// A key on the keyboard picture: its code, its left edge and row in key
/// units, and its width.
pub struct KeyCap {
    pub code: &'static str,
    pub x: f32,
    pub row: u8,
    pub w: f32,
}

/// The keys the keyboard picture draws: the main block (digits, three
/// letter rows, the spacebar row) and the arrows. Other keys a game is
/// bound to (the numeric pad's) aren't pictured.
pub fn keyboard() -> Vec<KeyCap> {
    fn run(out: &mut Vec<KeyCap>, row: u8, x0: f32, codes: &[&'static str]) {
        for (i, code) in codes.iter().enumerate() {
            out.push(KeyCap { code, x: x0 + i as f32, row, w: 1.0 });
        }
    }
    let mut k = Vec::new();
    run(
        &mut k,
        0,
        0.0,
        &["Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9", "Digit0"],
    );
    run(&mut k, 1, 0.5, &["KeyQ", "KeyW", "KeyE", "KeyR", "KeyT", "KeyY", "KeyU", "KeyI", "KeyO", "KeyP"]);
    run(&mut k, 2, 0.75, &["KeyA", "KeyS", "KeyD", "KeyF", "KeyG", "KeyH", "KeyJ", "KeyK", "KeyL", "Semicolon"]);
    k.push(KeyCap { code: "Enter", x: 10.75, row: 2, w: 1.75 });
    k.push(KeyCap { code: "ShiftLeft", x: 0.0, row: 3, w: 1.25 });
    run(&mut k, 3, 1.25, &["KeyZ", "KeyX", "KeyC", "KeyV", "KeyB", "KeyN", "KeyM", "Comma", "Period", "Slash"]);
    k.push(KeyCap { code: "ShiftRight", x: 11.25, row: 3, w: 1.5 });
    k.push(KeyCap { code: "ControlLeft", x: 0.0, row: 4, w: 1.25 });
    k.push(KeyCap { code: "AltLeft", x: 1.25, row: 4, w: 1.25 });
    k.push(KeyCap { code: "Space", x: 2.5, row: 4, w: 5.5 });
    k.push(KeyCap { code: "AltRight", x: 8.0, row: 4, w: 1.25 });
    k.push(KeyCap { code: "ControlRight", x: 9.25, row: 4, w: 1.25 });
    k.push(KeyCap { code: "ArrowUp", x: 14.0, row: 3, w: 1.0 });
    k.push(KeyCap { code: "ArrowLeft", x: 13.0, row: 4, w: 1.0 });
    k.push(KeyCap { code: "ArrowDown", x: 14.0, row: 4, w: 1.0 });
    k.push(KeyCap { code: "ArrowRight", x: 15.0, row: 4, w: 1.0 });
    k
}

/// The keyboard picture's size in key units.
pub const KEYBOARD_UNITS: (f32, f32) = (16.0, 5.0);

/// What a key's cap says.
pub fn cap_text(code: &str) -> &str {
    match code {
        "Space" => "Space",
        "Enter" => "Enter",
        "ShiftLeft" | "ShiftRight" => "Shift",
        "ControlLeft" | "ControlRight" => "Ctrl",
        "AltLeft" | "AltRight" => "Alt",
        "Semicolon" => ";",
        "Comma" => ",",
        "Period" => ".",
        "Slash" => "/",
        other => romset::controls::key_symbol(other),
    }
}

fn short_cap(text: &str) -> &str {
    if text == "Shift" {
        "\u{21e7}"
    } else {
        text
    }
}

/// A label for a part: where its leader line meets the picture, what it
/// says, and whether it's the focused action's.
#[derive(Clone, Debug)]
pub struct Tag {
    pub at: Pos2,
    pub text: String,
    pub lit: bool,
    /// Something is bound to it.
    pub set: bool,
}

/// Where a label is, seen from the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Above,
}

/// A label put in its place: its box (text hugging the side nearest the
/// picture) and the leader line's ends.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub label: Rect,
    pub from: Pos2,
    pub to: Pos2,
    pub side: Side,
    pub index: usize,
}

impl Placed {
    /// Where the leader line turns to its part.
    fn stub(&self, s: f32) -> Pos2 {
        match self.side {
            Side::Left => self.from + vec2(14.0 * s, 0.0),
            Side::Right => self.from - vec2(14.0 * s, 0.0),
            Side::Above => self.from,
        }
    }
}

/// Put `tags`' labels beside `picture` inside `card`: those whose part is left
/// of its middle on the left, the others on the right, each side top to bottom
/// in the parts' order, `pitch` apart at least and otherwise as near their
/// parts' height as they can be, within `top..bottom`.
pub fn place_labels(tags: &[Tag], card: Rect, picture: Rect, pitch: f32, top: f32, bottom: f32) -> Vec<Placed> {
    let mut out = Vec::new();
    let gap = pitch * 0.55;
    for left in [true, false] {
        let mut side: Vec<usize> = (0..tags.len()).filter(|&i| (tags[i].at.x < picture.center().x) == left).collect();
        side.sort_by(|&a, &b| tags[a].at.y.total_cmp(&tags[b].at.y));
        let mut ys = spread(side.iter().map(|&i| tags[i].at.y), pitch);
        for i in 0..ys.len() {
            let min = if i == 0 { top + pitch / 2.0 } else { ys[i - 1] + pitch };
            ys[i] = ys[i].max(min);
        }
        for i in (0..ys.len()).rev() {
            let max = if i + 1 == ys.len() { bottom - pitch / 2.0 } else { ys[i + 1] - pitch };
            ys[i] = ys[i].min(max);
        }
        let (x0, x1) =
            if left { (card.left() + gap, picture.left() - gap) } else { (picture.right() + gap, card.right() - gap) };
        for (&i, &y) in side.iter().zip(&ys) {
            let label = Rect::from_x_y_ranges(x0..=x1, y - pitch / 2.0..=y + pitch / 2.0);
            let from = pos2(if left { x1 } else { x0 }, y);
            out.push(Placed {
                label,
                from,
                to: tags[i].at,
                side: if left { Side::Left } else { Side::Right },
                index: i,
            });
        }
    }
    out
}

/// Put the labels of `which` tags in one row under `top`, each over its part or
/// as little to the left as keeps it clear of the next; `widths`: every tag's.
fn place_above(tags: &[Tag], which: &[usize], widths: &[f32], top: f32, pitch: f32) -> Vec<Placed> {
    let mut row = which.to_vec();
    row.sort_by(|&a, &b| tags[b].at.x.total_cmp(&tags[a].at.x));
    let mut limit = f32::INFINITY;
    let place = |i: usize| {
        let (to, w) = (tags[i].at, widths[i]);
        let x = to.x.min(limit - w / 2.0);
        limit = x - w / 2.0 - pitch * 0.4;
        let label = Rect::from_center_size(pos2(x, top + pitch / 2.0), vec2(w, pitch));
        Placed { label, from: label.center_bottom(), to, side: Side::Above, index: i }
    };
    row.into_iter().map(place).collect()
}

/// Heights in order, moved as little as will keep them `pitch` apart: those
/// that crowd each other are spread evenly around their middle.
fn spread(heights: impl Iterator<Item = f32>, pitch: f32) -> Vec<f32> {
    // Each group: where its first would be, and how many.
    let mut groups: Vec<(f32, usize)> = Vec::new();
    for (i, y) in heights.enumerate() {
        // (Less the pitch each has before it, so a group is one height.)
        let (mut at, mut n) = (y - i as f32 * pitch, 1);
        while let Some((before, k)) = groups.pop_if(|g| g.0 > at) {
            (at, n) = ((before * k as f32 + at * n as f32) / (k + n) as f32, k + n);
        }
        groups.push((at, n));
    }
    let flat = groups.into_iter().flat_map(|(at, n)| std::iter::repeat_n(at, n));
    flat.enumerate().map(|(i, at)| at + i as f32 * pitch).collect()
}

/// The pad's parts of a slot's inputs. A stick direction is the stick's part,
/// unless it only stands in for the d-pad's.
pub fn pad_parts(list: &[Input]) -> Vec<Part> {
    let part = |i: &Input| match i {
        Input::Pad(p) if p.is_stick_dir() => {
            let twin = PadButton::ALL.into_iter().find(|t| t.left_stick_of() == Some(*p));
            let doubled = twin.is_some_and(|t| list.contains(&Input::Pad(t)));
            (!doubled).then_some(Part::Pad(p.part()))
        }
        Input::Pad(p) => Some(Part::Pad(*p)),
        _ => None,
    };
    let mut out: Vec<Part> = Vec::new();
    for p in list.iter().filter_map(part) {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// Which parts of the pad a pad axis is.
pub fn axis_buttons(a: PadAxis) -> &'static [PadButton] {
    match a {
        PadAxis::None => &[],
        PadAxis::LeftStickX | PadAxis::LeftStickY => &[PadButton::LeftStick],
        PadAxis::RightStickX | PadAxis::RightStickY => &[PadButton::RightStick],
        PadAxis::LeftTrigger => &[PadButton::LeftTrigger],
        PadAxis::RightTrigger => &[PadButton::RightTrigger],
        PadAxis::Triggers => &[PadButton::LeftTrigger, PadButton::RightTrigger],
    }
}

/// `text` cut short with "…" to fit `w`.
pub fn fit(p: &Painter, text: &str, font: &FontId, w: f32) -> String {
    let wide = |t: &str| p.layout_no_wrap(t.to_string(), font.clone(), pal().text).size().x;
    if wide(text) <= w {
        return text.to_string();
    }
    let mut t: String = text.to_string();
    while !t.is_empty() && wide(&format!("{t}…")) > w {
        t.pop();
    }
    format!("{}…", t.trim_end())
}

pub fn semibold(s: f32, size: f32) -> FontId {
    FontId::new(size * s, theme::semibold())
}

/// The picture's lit part: a faint outline for any with an action, the
/// focused action's glowing.
pub fn highlight(p: &Painter, art: Art, at: Rect, sp: &Spot, lit: bool, s: f32) {
    let c = art.point(at, sp.x, sp.y);
    let c4 = art.crop();
    let size = vec2(sp.w * at.width() / (c4[2] - c4[0]), sp.h * at.height() / (c4[3] - c4[1]));
    let rect = Rect::from_center_size(c, size + vec2(6.0, 6.0) * s);
    let radius =
        (rect.width().min(rect.height()) / 2.0).min(if (size.x - size.y).abs() < 1.0 { 999.0 } else { 14.0 * s });
    let (hot, faint) = marks();
    let (fill, stroke) = if lit {
        (at_alpha(hot, 70), Stroke::new(3.5 * s, hot))
    } else {
        (at_alpha(faint, 18), Stroke::new(1.5 * s, at_alpha(faint, 120)))
    };
    match sp.shape {
        Shape::Round => {
            if lit {
                p.rect_stroke(
                    rect.expand(5.0 * s),
                    radius + 5.0 * s,
                    Stroke::new(6.0 * s, at_alpha(hot, 60)),
                    egui::StrokeKind::Outside,
                );
            }
            p.rect_filled(rect, radius, fill);
            p.rect_stroke(rect, radius, stroke, egui::StrokeKind::Inside);
        }
        Shape::Ring => {
            let r = rect.width() / 2.0 - 2.0 * s;
            if lit {
                p.circle_stroke(c, r, Stroke::new(12.0 * s, at_alpha(hot, 60)));
            }
            p.circle_stroke(c, r, stroke);
        }
    }
}

/// What a lit and an unlit part are marked in. Over the printed art, whatever
/// the page's ground: the print's red and its navy.
fn marks() -> (Color32, Color32) {
    if crate::look::printed() {
        // (Read once: the look's file is parsed each time it is asked for.)
        static INKS: std::sync::OnceLock<(Color32, Color32)> = std::sync::OnceLock::new();
        *INKS.get_or_init(|| {
            let ink = crate::look::Look::ThreeInks.palette();
            (ink.mark, ink.accent)
        })
    } else {
        (pal().accent, pal().accent)
    }
}

/// `c` (opaque) at `a` of 255.
fn at_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// The labels beside a picture and their leader lines.
pub fn draw_labels(p: &Painter, tags: &[Tag], placed: &[Placed], s: f32) {
    for pl in placed {
        let tag = &tags[pl.index];
        let printed = crate::look::printed();
        let colour = match (tag.lit, printed) {
            (true, true) => marks().0,
            (true, false) => pal().accent,
            (false, true) => pal().accent,
            (false, false) => pal().accent_at(110),
        };
        let stub = pl.stub(s);
        let width = if tag.lit { 2.0 * s } else { 1.2 * s };
        let dot = if tag.lit { 4.5 * s } else { 3.0 * s };
        if printed {
            // (A navy casing, so a line reads where it crosses the cream art
            // as well as on the ground.)
            let casing = marks().1;
            p.add(egui::Shape::line(vec![pl.from, stub, pl.to], Stroke::new(width + 2.0 * s, casing)));
            p.circle_filled(pl.to, dot + 1.5 * s, casing);
        }
        p.add(egui::Shape::line(vec![pl.from, stub, pl.to], Stroke::new(width, colour)));
        p.circle_filled(pl.to, dot, colour);
        let font = semibold(s, TEXT_SIZE);
        let ink = match (tag.lit, tag.set) {
            (true, _) => pal().text,
            (_, true) => pal().text_2,
            _ => pal().text_dim,
        };
        let text = fit(p, &tag.text, &font, pl.label.width() - 4.0 * s);
        let (align, at) = match pl.side {
            Side::Left => (Align2::RIGHT_CENTER, pos2(pl.label.right() - 2.0 * s, pl.label.center().y)),
            Side::Right => (Align2::LEFT_CENTER, pos2(pl.label.left() + 2.0 * s, pl.label.center().y)),
            Side::Above => (Align2::CENTER_CENTER, pl.label.center()),
        };
        p.text(at, align, text, font, ink);
    }
}

/// Where the keyboard picture goes in `area`.
pub fn keyboard_rect(area: Rect) -> Rect {
    let (uw, uh) = KEYBOARD_UNITS;
    let u = (area.width() / uw).min(area.height() / uh);
    Rect::from_center_size(area.center(), vec2(u * uw, u * uh))
}

/// How a key is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KeyMark {
    pub bound: bool,
    /// The focused action's.
    pub lit: bool,
    /// Two actions have it.
    pub clash: bool,
}

/// The keyboard with the game's keys lit, the focused action's brightest.
pub fn keyboard_picture(p: &Painter, area: Rect, s: f32, mark: impl Fn(&str) -> KeyMark) {
    let whole = keyboard_rect(area);
    let u = whole.width() / KEYBOARD_UNITS.0;
    for cap in keyboard() {
        let rect =
            Rect::from_min_size(whole.min + vec2(cap.x * u, cap.row as f32 * u), vec2(cap.w * u, u)).shrink(2.5 * s);
        let KeyMark { lit, clash, bound } = mark(cap.code);
        let (fill, ink, stroke) = if lit {
            (pal().accent, pal().ink, Stroke::NONE)
        } else if clash {
            (Color32::from_rgba_unmultiplied(255, 210, 63, 40), pal().yellow, Stroke::new(2.0 * s, pal().yellow))
        } else if bound {
            (pal().accent_at(60), pal().text, Stroke::new(1.5 * s, pal().accent_at(150)))
        } else {
            (Color32::from_rgb(34, 42, 64), pal().text_dim, Stroke::NONE)
        };
        let fill = if lit || clash || bound { fill } else { crate::look::blank(fill) };
        p.rect_filled(rect, 4.0 * s, fill);
        if stroke != Stroke::NONE {
            p.rect_stroke(rect, 4.0 * s, stroke, egui::StrokeKind::Inside);
        }
        let font = semibold(s, TEXT_SIZE);
        let text = cap_text(cap.code);
        // (A small picture's Shift keys take the sign on them, both alike.)
        let least = if text == "Shift" { 1.25 * u - 5.0 * s } else { rect.width() };
        let fits = p.layout_no_wrap(text.into(), font.clone(), ink).size().x <= least;
        p.text(rect.center(), Align2::CENTER_CENTER, if fits { text } else { short_cap(text) }, font, ink);
    }
}

/// A part with what the game calls it.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub part: Part,
    pub text: String,
    pub lit: bool,
    pub set: bool,
}

/// A device's picture with its labels, as data: a page makes it, and it is
/// drawn where the page's detail panel keeps room.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Figure {
    /// None: the keyboard.
    pub art: Option<Art>,
    /// One for each part the game uses.
    pub marks: Vec<Mark>,
    /// The keys bound, by their codes.
    pub keys: Vec<(String, KeyMark)>,
    /// What is bound to something the picture does not have.
    pub loose: Vec<String>,
    /// A line on the picture itself.
    pub note: Option<&'static str>,
}

/// Text under a picture, two rows at most.
fn line(p: &Painter, text: String, width: f32, s: f32) -> std::sync::Arc<egui::Galley> {
    let font = FontId::new(TEXT_SIZE * s, egui::FontFamily::Proportional);
    let mut job = egui::text::LayoutJob::simple(text, font, pal().text_dim, width);
    job.wrap.max_rows = 2;
    p.layout_job(job)
}

/// A figure laid out: the picture, its labels and the room for the line
/// under it.
pub struct Laid {
    pub picture: Rect,
    pub tags: Vec<Tag>,
    pub placed: Vec<Placed>,
    pub line: Rect,
}

impl Figure {
    /// How far apart the labels are.
    const PITCH: f32 = 24.0;
    /// Two lines of text.
    const LINE_H: f32 = 50.0;
    /// The note's one.
    const NOTE_H: f32 = 22.0;

    /// The room of the lines under the picture.
    fn foot(&self) -> f32 {
        // (Alone, the note has the room of the other line: one gap below both.)
        match (self.note.is_some(), !self.loose.is_empty()) {
            (false, false) => 0.0,
            (true, true) => Self::NOTE_H + Self::LINE_H,
            _ => Self::LINE_H,
        }
    }

    /// The room it wants, design points.
    pub fn height(&self) -> f32 {
        self.foot() + if self.art.is_some() { 226.0 } else { 158.0 }
    }

    /// Every text it can draw.
    #[cfg(test)]
    pub fn draws(&self, text: &str) -> bool {
        let cap = |c: &KeyCap| [cap_text(c.code), short_cap(cap_text(c.code))].contains(&text);
        text.starts_with("Not on the picture: ")
            || self.note == Some(text)
            || self.marks.iter().any(|m| m.text == text)
            || self.art.is_none() && keyboard().iter().any(cap)
    }

    pub fn lay(&self, p: &Painter, area: Rect, s: f32) -> Laid {
        let foot = self.foot() * s;
        let line = Rect::from_min_max(pos2(area.left(), area.bottom() - foot), area.max);
        // (Over it, the glow of what is at the art's very top.)
        let area = Rect::from_min_max(area.min + vec2(0.0, 8.0 * s), pos2(area.right(), area.bottom() - foot));
        let Some(art) = self.art else {
            return Laid { picture: keyboard_rect(area), tags: Vec::new(), placed: Vec::new(), line };
        };
        // Room beside the picture for the labels, a third of the width at most.
        let font = semibold(s, TEXT_SIZE);
        let width = |m: &Mark| p.layout_no_wrap(m.text.clone(), font.clone(), pal().text).size().x;
        // The arcade stick's buttons have theirs above it.
        let above = |m: &&Mark| matches!(m.part, Part::Arcade(ArcadePart::Button(_)));
        let widest = self.marks.iter().filter(|m| !above(m)).map(width).fold(0.0, f32::max);
        let gaps = (2.0 * 0.55 * Self::PITCH + 6.0) * s;
        let side = (widest + gaps).clamp(area.width() * 0.2, area.width() * 0.34);
        let head = if self.marks.iter().any(|m| above(&m)) { (Self::PITCH + 8.0) * s } else { 0.0 };
        let mut inner = area.shrink2(vec2(side, 0.0));
        inner.min.y += head;
        let picture = art.fit(inner);
        let spots = spots(art);
        let marks: Vec<&Mark> = self.marks.iter().filter(|m| spots.iter().any(|s| s.part == m.part)).collect();
        let tag = |m: &&Mark| {
            let (x, y) = spots.iter().find(|s| s.part == m.part)?.pin();
            Some(Tag { at: art.point(picture, x, y), text: m.text.clone(), lit: m.lit, set: m.set })
        };
        let tags: Vec<Tag> = marks.iter().filter_map(tag).collect();
        let (over, beside): (Vec<usize>, Vec<usize>) = (0..tags.len()).partition(|&i| above(&marks[i]));
        let sides: Vec<Tag> = beside.iter().map(|&i| tags[i].clone()).collect();
        let mut placed = place_labels(&sides, area, picture, Self::PITCH * s, area.top(), area.bottom());
        placed.iter_mut().for_each(|l| l.index = beside[l.index]);
        let widths: Vec<f32> = marks.iter().map(|m| width(m) + 6.0 * s).collect();
        placed.extend(place_above(&tags, &over, &widths, picture.top() - head, Self::PITCH * s));
        Laid { picture, tags, placed, line }
    }

    /// The rows the note takes at this width.
    #[cfg(test)]
    pub fn note_rows(&self, p: &Painter, width: f32, s: f32) -> usize {
        self.note.map_or(0, |n| line(p, n.into(), width, s).rows.len())
    }

    /// The line of what has no place, two rows at most.
    pub fn loose_line(&self, p: &Painter, width: f32, s: f32) -> std::sync::Arc<egui::Galley> {
        line(p, format!("Not on the picture: {}", self.loose.join(", ")), width, s)
    }

    /// Draw it in `area`; `texture`: its art's.
    pub fn draw(&self, p: &Painter, area: Rect, s: f32, texture: Option<egui::TextureId>) {
        let laid = self.lay(p, area, s);
        if let Some(art) = self.art {
            if let Some(t) = texture {
                p.image(t, laid.picture, art.uv(), Color32::WHITE);
            }
            for sp in spots(art) {
                if let Some(m) = self.marks.iter().find(|m| m.part == sp.part) {
                    if m.set || m.lit {
                        highlight(p, art, laid.picture, &sp, m.lit, s);
                    }
                }
            }
            draw_labels(p, &laid.tags, &laid.placed, s);
        } else {
            let of = |code: &str| self.keys.iter().find(|k| k.0 == code).map(|k| k.1).unwrap_or_default();
            keyboard_picture(p, laid.picture, s, of);
        }
        let width = laid.line.width();
        let note = self.note.map(|n| line(p, n.into(), width, s));
        let loose = (!self.loose.is_empty()).then(|| self.loose_line(p, width, s));
        let mut y = 8.0;
        for g in note.into_iter().chain(loose) {
            p.galley(laid.line.min + vec2(0.0, y * s), g, pal().text_dim);
            y += Self::NOTE_H;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_art_decodes_and_is_see_through_where_black() {
        for art in Art::ALL {
            let img = load(art).unwrap_or_else(|| panic!("{art:?}"));
            assert_eq!(img.size, [1024, 683], "{art:?}");
            assert_eq!(img.pixels[0].a(), 0, "{art:?}: the black corner is clear");
            assert!(img.pixels.iter().any(|p| p.a() > 200), "{art:?}: has a body");
        }
    }

    #[test]
    fn a_printed_look_has_pictures_of_its_own() {
        for art in Art::ALL {
            let img = crate::art::decode(art.printed_bytes()).unwrap_or_else(|| panic!("{art:?}"));
            assert_eq!(img.size, [1024, 683], "{art:?}");
            assert_eq!(img.pixels[0].a(), 0, "{art:?}: the corner is clear");
            // (A part's middle is solid: navy ink is not see-through.)
            for s in spots(art) {
                let (x, y) = s.pin();
                let at = (y * 683.0) as usize * 1024 + (x * 1024.0) as usize;
                assert!(img.pixels[at].a() > 200, "{art:?} {:?}", s.part);
            }
        }
        let total: usize = Art::ALL.iter().map(|a| a.printed_bytes().len()).sum();
        assert!(total < 1_000_000, "{total} bytes");
    }

    #[test]
    fn the_images_are_small_and_every_part_is_on_its_art() {
        let total: usize = Art::ALL.iter().map(|a| a.bytes().len()).sum();
        assert!(total < 400_000, "{total} bytes");
        for art in Art::ALL {
            let c = art.crop();
            for s in spots(art) {
                assert!(s.x - s.w / 2.0 >= c[0] - 0.02 && s.x + s.w / 2.0 <= c[2] + 0.02, "{art:?} {:?}", s.part);
                assert!(s.y - s.h / 2.0 >= c[1] - 0.02 && s.y + s.h / 2.0 <= c[3] + 0.02, "{art:?} {:?}", s.part);
            }
        }
    }

    /// Both pad pictures have every button, stick and trigger once.
    #[test]
    fn the_pads_have_every_part() {
        for art in [Art::PadOffset, Art::PadSide] {
            let s = spots(art);
            for b in PadButton::ALL {
                let n = s.iter().filter(|s| s.part == Part::Pad(b)).count();
                assert_eq!(n, 1, "{art:?}: {b:?}");
            }
        }
    }

    #[test]
    fn a_point_of_the_image_follows_the_crop() {
        let art = Art::PadOffset;
        let at = art.fit(Rect::from_min_size(pos2(10.0, 20.0), vec2(500.0, 400.0)));
        let c = art.crop();
        assert_eq!(art.point(at, c[0], c[1]), at.min);
        assert!((art.point(at, c[2], c[3]) - at.max).length() < 0.01);
        assert!((at.width() / at.height() - art.aspect()).abs() < 0.01);
    }

    #[test]
    fn the_keyboard_has_no_overlapping_keys() {
        let keys = keyboard();
        for (i, a) in keys.iter().enumerate() {
            assert!(a.x + a.w <= KEYBOARD_UNITS.0 && (a.row as f32) < KEYBOARD_UNITS.1, "{}", a.code);
            for b in &keys[i + 1..] {
                if a.row == b.row {
                    assert!(a.x + a.w <= b.x + 0.001 || b.x + b.w <= a.x + 0.001, "{} and {}", a.code, b.code);
                }
            }
        }
    }

    #[test]
    fn crowded_labels_spread_around_their_parts() {
        let of = |ys: &[f32]| spread(ys.iter().copied(), 10.0);
        assert_eq!(of(&[0.0, 50.0]), [0.0, 50.0]);
        assert_eq!(of(&[50.0, 50.0, 50.0]), [40.0, 50.0, 60.0]);
        assert_eq!(of(&[0.0, 48.0, 52.0, 90.0]), [0.0, 45.0, 55.0, 90.0]);
    }

    /// On the arcade stick no line to one of the first three buttons, Start or
    /// Coin runs over another button or the ball.
    #[test]
    fn the_arcade_sticks_lines_cross_no_button() {
        let art = Art::Arcade;
        let used = [
            ArcadePart::Stick,
            ArcadePart::Button(1),
            ArcadePart::Button(2),
            ArcadePart::Button(3),
            ArcadePart::MenuLeft,
            ArcadePart::MenuRight,
        ];
        let mark = |p| Mark { part: Part::Arcade(p), text: "Short pass".into(), lit: false, set: true };
        let fig = Figure { art: Some(art), marks: used.map(mark).to_vec(), note: Some("x"), ..Figure::default() };
        for w in [440.0, 580.0, 760.0] {
            let ctx = egui::Context::default();
            theme::install(&ctx);
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(w, fig.height()));
                let laid = fig.lay(&ui.ctx().debug_painter(), area, 1.0);
                for l in &laid.placed {
                    let stub = l.stub(1.0);
                    assert!(area.contains_rect(l.label), "{w}: {l:?}");
                    for o in laid.placed.iter().filter(|o| o.index != l.index) {
                        assert!(!o.label.shrink(0.5).intersects(l.label), "{w}: {l:?} {o:?}");
                    }
                    for sp in spots(art).iter().filter(|s| s.part != fig.marks[l.index].part) {
                        let c = art.point(laid.picture, sp.x, sp.y);
                        let k = laid.picture.width() / ((art.crop()[2] - art.crop()[0]) * 1536.0);
                        // (The drawn shape less a hair.)
                        let (rx, ry) = (sp.w * 768.0 * k - 1.0, sp.h * 512.0 * k - 1.0);
                        for i in 0..=100 {
                            let p = stub + (l.to - stub) * (i as f32 / 100.0);
                            let d = ((p.x - c.x) / rx).powi(2) + ((p.y - c.y) / ry).powi(2);
                            assert!(d >= 1.0, "{w}: the line of {:?} crosses {:?}", fig.marks[l.index].part, sp.part);
                        }
                    }
                }
            });
            out.textures_delta.clear();
        }
    }

    #[test]
    fn labels_keep_apart_inside_the_card() {
        let card = Rect::from_min_size(pos2(0.0, 0.0), vec2(776.0, 300.0));
        let picture = Rect::from_center_size(card.center(), vec2(400.0, 280.0));
        // Many parts at nearly one height, on both sides.
        let tags: Vec<Tag> = (0..14)
            .map(|i| Tag {
                at: pos2(if i % 2 == 0 { 250.0 } else { 520.0 }, 20.0 + i as f32),
                text: "x".into(),
                lit: false,
                set: true,
            })
            .collect();
        let placed = place_labels(&tags, card, picture, 30.0, 0.0, 300.0);
        assert_eq!(placed.len(), tags.len());
        for p in &placed {
            assert!(card.contains_rect(p.label), "{p:?}");
            let left = p.side == Side::Left;
            assert_eq!(left, tags[p.index].at.x < picture.center().x);
            assert!(if left { p.label.right() <= picture.left() } else { p.label.left() >= picture.right() });
        }
        for (i, a) in placed.iter().enumerate() {
            for b in &placed[i + 1..] {
                if a.side == b.side {
                    assert!(!a.label.shrink(0.5).intersects(b.label.shrink(0.5)), "{a:?} {b:?}");
                }
            }
        }
    }

    /// Every art with its parts outlined, as PNGs in FIGURE_OUT, to check the
    /// measurements by eye.
    #[test]
    #[ignore = "writes pictures: FIGURE_OUT=DIR"]
    fn parts_over_the_art() {
        let dir = std::env::var("FIGURE_OUT").expect("FIGURE_OUT: the folder to write to");
        for (art, printed) in Art::ALL.into_iter().flat_map(|a| [(a, false), (a, true)]) {
            let img = crate::art::decode(if printed { art.printed_bytes() } else { art.bytes() }).unwrap();
            let [w, h] = img.size;
            let mut px: Vec<u8> = img.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b(), 255]).collect();
            let mut dot = |x: f32, y: f32, c: [u8; 3]| {
                let (x, y) = ((x * w as f32) as usize, (y * h as f32) as usize);
                if x < w && y < h {
                    px[(y * w + x) * 4..][..3].copy_from_slice(&c);
                }
            };
            for s in spots(art) {
                for i in 0..2000 {
                    let (sin, cos) = (i as f32 / 2000.0 * std::f32::consts::TAU).sin_cos();
                    // (A box with round corners: |x|^4 + |y|^4 = 1; a circle where it is one.)
                    let circle = (s.w * 1536.0 - s.h * 1024.0).abs() < 1.0;
                    let r = if circle { 1.0 } else { (cos.powi(4) + sin.powi(4)).powf(-0.25) };
                    dot(s.x + cos * r * s.w / 2.0, s.y + sin * r * s.h / 2.0, [255, 210, 63]);
                }
                let (x, y) = s.pin();
                (0..100).for_each(|i| dot(x + (i % 10) as f32 / 1536.0, y + (i / 10) as f32 / 1024.0, [255, 60, 60]));
            }
            let ink = if printed { "-ink" } else { "" };
            std::fs::write(format!("{dir}/{art:?}{ink}.png"), png::encode_rgba(w, h, &px)).unwrap();
        }
    }
}
