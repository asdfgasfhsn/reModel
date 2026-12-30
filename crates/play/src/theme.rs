//! The player's shared look: palette, fonts, type scale, and the few widgets
//! every screen is built from (panel, menu row, segmented control, button
//! hint chips, corner toasts). The design is laid out at 1280x720 logical
//! points and scales with the window's height from there (`scale`), so one
//! layout serves a laptop window and a 4K screen alike.
//!
//! Headings are Inter Bold in sentence case, like the rest in Inter.
//! The faces are bundled (`assets/fonts/`, SIL OFL 1.1).

use crate::controls::{pad_in_use, PadStyle};
use crate::look::pal;
use egui::{
    pos2, vec2, Align2, Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Id, Painter, Rect, RichText,
    Sense, Stroke, StrokeKind, TextStyle, Ui,
};
use romset::PadButton;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The design's height in logical points: scale 1.0.
pub const DESIGN_HEIGHT: f32 = 720.0;
/// The smallest scale: below it a window's text would drop under legible.
pub const MIN_SCALE: f32 = 0.85;

// (Status colours, and the controller's buttons: the same in every look.)
pub const RED: Color32 = Color32::from_rgb(255, 42, 61);
pub const YELLOW: Color32 = Color32::from_rgb(255, 210, 63);
pub const GREEN: Color32 = Color32::from_rgb(47, 211, 107);
/// What a label over the game's picture is set on (Compare's).
pub const TAG_FILL: Color32 = Color32::from_black_alpha(178);

/// Radii in points at scale 1.
pub const ROW_RADIUS: f32 = 4.0;
/// The Esc menu's rows: a little closer, so all of them fit at 720 high.
pub const CARD_RADIUS: f32 = 4.0;

/// Semibold and bold Inter.
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}
pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

/// The face of game titles and the header's plates, and of nothing else:
/// Saira Semi Condensed Bold, upright.
pub fn title() -> FontFamily {
    // (A printed look's headings are its poster titles' cut.)
    FontFamily::Name(if crate::look::printed() { "title-ink".into() } else { "title".into() })
}

/// Install the fonts. Inter leads the proportional family (the stock fonts
/// stay behind it for the symbols Inter lacks).
fn install_fonts(ctx: &Context) {
    let mut f = FontDefinitions::default();
    let faces: [(&str, &'static [u8]); 5] = [
        ("saira-ink", include_bytes!("../../../assets/posters/fonts/Saira-Ink.ttf")),
        ("inter", include_bytes!("../assets/fonts/inter/Inter-Regular.ttf")),
        ("inter-semibold", include_bytes!("../assets/fonts/inter/Inter-SemiBold.ttf")),
        ("inter-bold", include_bytes!("../assets/fonts/inter/Inter-Bold.ttf")),
        ("saira-bold", include_bytes!("../assets/fonts/saira/SairaSemiCondensed-Bold.ttf")),
    ];
    for (name, bytes) in faces {
        f.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    }
    let stock = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let with = |first: &str| std::iter::once(first.to_owned()).chain(stock.iter().cloned()).collect::<Vec<_>>();
    f.families.insert(FontFamily::Proportional, with("inter"));
    f.families.insert(semibold(), with("inter-semibold"));
    f.families.insert(bold(), with("inter-bold"));
    f.families.insert(title(), with("saira-bold"));
    f.families.insert(FontFamily::Name("title-ink".into()), with("saira-ink"));
    ctx.set_fonts(f);
}

/// The UI scale for a window `height` logical points tall.
pub fn scale_for(height: f32) -> f32 {
    (height / DESIGN_HEIGHT).max(MIN_SCALE)
}

/// The UI scale now: 1.0 at 720 points tall, with a floor.
pub fn scale(ctx: &Context) -> f32 {
    scale_for(ctx.content_rect().height())
}

fn shadow(offset_y: i8, blur: u8, alpha: u8) -> egui::Shadow {
    egui::Shadow { offset: [0, offset_y], blur, spread: 0, color: crate::look::soft(pal().shade_at(alpha)) }
}

/// egui's style at scale `s`: the palette, the type scale (body 16, small
/// 14, heading 26 points at 720p), radii and spacing.
fn style_at(ctx: &Context, s: f32) {
    ctx.all_styles_mut(|st| {
        let v = &mut st.visuals;
        *v = egui::Visuals::dark();
        v.window_fill = pal().panel;
        v.panel_fill = pal().panel;
        v.extreme_bg_color = pal().ground;
        v.faint_bg_color = pal().light(8);
        v.window_stroke = Stroke::new(1.0, pal().panel_edge);
        v.window_corner_radius = (CARD_RADIUS * s).into();
        v.menu_corner_radius = (ROW_RADIUS * s).into();
        v.window_shadow = shadow(12, 36, 140);
        v.selection.bg_fill = pal().accent_at(90);
        v.selection.stroke = Stroke::new(1.0, pal().accent);
        v.hyperlink_color = pal().accent;
        v.override_text_color = Some(pal().text);
        let r: egui::CornerRadius = (ROW_RADIUS * s).into();
        let w = &mut v.widgets;
        w.noninteractive.bg_stroke = Stroke::new(1.0, pal().light(28));
        for x in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            x.corner_radius = r;
        }
        w.inactive.bg_fill = pal().raised;
        w.inactive.weak_bg_fill = pal().raised;
        w.hovered.bg_fill = pal().light(36);
        w.hovered.weak_bg_fill = pal().light(36);
        w.hovered.bg_stroke = Stroke::new(1.0, pal().accent);
        w.active.bg_fill = pal().accent_at(70);
        w.active.weak_bg_fill = pal().accent_at(70);
        w.active.bg_stroke = Stroke::new(1.5, pal().accent);
        st.spacing.button_padding = vec2(14.0, 7.0) * s;
        st.spacing.item_spacing = vec2(10.0, 8.0) * s;
        st.spacing.interact_size.y = 30.0 * s;
        st.text_styles = [
            (TextStyle::Heading, FontId::new(26.0 * s, bold())),
            (TextStyle::Body, FontId::new(16.0 * s, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(16.0 * s, semibold())),
            (TextStyle::Small, FontId::new(14.0 * s, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(15.0 * s, FontFamily::Monospace)),
        ]
        .into();
    });
}

/// Set the fonts and the style up (once, at start).
pub fn install(ctx: &Context) {
    install_fonts(ctx);
    style_at(ctx, 1.0);
    ctx.data_mut(|d| d.insert_temp(Id::unique("theme-scale"), 1.0f32));
}

/// Draw in `look` from here on: its colours, and egui's widgets in them.
pub fn set_look(ctx: &Context, look: crate::look::Look) {
    crate::look::choose(look);
    crate::look::apply(look);
    let s = ctx.data(|d| d.get_temp::<f32>(Id::unique("theme-scale")));
    style_at(ctx, s.unwrap_or(1.0));
}

/// Follow the window: re-style when the UI scale (for a window `height`
/// logical points tall) has changed. Cheap when it hasn't.
pub fn sync(ctx: &Context, height: f32) {
    let s = scale_for(height);
    let was = ctx.data(|d| d.get_temp::<f32>(Id::unique("theme-scale")));
    if was.is_none_or(|w| (w - s).abs() > 0.005) {
        style_at(ctx, s);
        ctx.data_mut(|d| d.insert_temp(Id::unique("theme-scale"), s));
    }
}

/// The focus ring round `r`: a 4 point cyan outline standing outside it
/// (drawn over any clip, so a row at a list's edge keeps its ring), and a
/// faint cyan fill inside.
pub fn focus_ring(p: &Painter, r: Rect, s: f32, radius: f32) {
    let p = p.with_clip_rect(p.ctx().content_rect());
    if crate::look::printed() {
        // The block behind, then a keyline.
        let by = 6.0 * s;
        let below = Rect::from_min_max(pos2(r.left() + by, r.bottom()), r.max + vec2(by, by));
        let beside = Rect::from_min_max(pos2(r.right(), r.top() + by), r.max + vec2(by, 0.0));
        p.rect_filled(below, 0.0, pal().block);
        p.rect_filled(beside, 0.0, pal().block);
        p.rect_filled(r, 0.0, pal().accent_at(20));
        p.rect_stroke(r, 0.0, Stroke::new(2.0 * s, pal().accent), StrokeKind::Outside);
        return;
    }
    p.rect_filled(r, radius * s, pal().accent_at(31));
    // (A printed look has a hard edge and no glow.)
    if !crate::look::variants().block_focus {
        let glow = egui::epaint::RectShape::stroke(
            r,
            radius * s,
            Stroke::new(4.0 * s, pal().accent.gamma_multiply(0.35)),
            StrokeKind::Outside,
        )
        .with_blur_width(8.0 * s);
        p.add(glow);
    }
    p.rect_stroke(r, radius * s, Stroke::new(2.0 * s, pal().accent), StrokeKind::Outside);
}

/// A printer's control strip of nine patches centred on `at`, filled one by
/// one to `done` (0 to 1): how print says how far something is.
pub fn control_strip(p: &Painter, at: egui::Pos2, s: f32, done: f32) {
    let (patch, inks) = (12.0 * s, [pal().floor, pal().floor, pal().block, pal().block, pal().floor_line]);
    let filled = (done.clamp(0.0, 1.0) * 9.0).round() as usize;
    let left = at.x - 4.5 * patch;
    let all = Rect::from_min_size(pos2(left, at.y - patch / 2.0), vec2(9.0 * patch, patch));
    p.rect_filled(all.expand(3.0 * s), 0.0, pal().panel);
    for i in 0..9 {
        let r = Rect::from_min_size(pos2(left + i as f32 * patch, all.top()), egui::Vec2::splat(patch));
        if i < filled {
            p.rect_filled(r, 0.0, inks[i % inks.len()]);
        }
        p.rect_stroke(r, 0.0, Stroke::new(1.5 * s, pal().floor), StrokeKind::Inside);
    }
}

/// A dashed keyline round an empty place, in print.
pub fn dashed(p: &Painter, r: Rect, s: f32) {
    let r = r.shrink(0.75 * s);
    let line = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    p.extend(egui::Shape::dashed_line(&line, Stroke::new(1.5 * s, pal().panel_edge), 6.0 * s, 4.0 * s));
}

/// A button hint's cap: a face button, the menu button or a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chip<'a> {
    A,
    B,
    #[cfg_attr(not(test), allow(dead_code))]
    X,
    #[cfg_attr(not(test), allow(dead_code))]
    Y,
    /// The pad's menu button (Start), drawn "≡".
    Menu,
    /// Left and right: a stepper's change, drawn as two arrows.
    LeftRight,
    /// Any other cap: "LB RB", "Esc", "D-pad".
    Key(&'a str),
    /// No cap at all: an action the pad reaches by focus and A, where the
    /// keyboard has a key (drawn as nothing, zero wide).
    None,
}

impl<'a> Chip<'a> {
    #[cfg(test)]
    /// The chip for a button's name as the menus spell it.
    pub fn named(name: &'a str) -> Chip<'a> {
        match name {
            "A" => Chip::A,
            "B" => Chip::B,
            "X" => Chip::X,
            "Y" => Chip::Y,
            "Start" | "Menu" | "≡" => Chip::Menu,
            "◂ ▸" | "← →" => Chip::LeftRight,
            other => Chip::Key(other),
        }
    }

    /// The face button, if the chip is one's.
    fn button(self) -> Option<PadButton> {
        match self {
            Chip::A => Some(PadButton::South),
            Chip::B => Some(PadButton::East),
            Chip::X => Some(PadButton::West),
            Chip::Y => Some(PadButton::North),
            _ => None,
        }
    }

    /// The chip as the pad last used has it: a PlayStation pad's menu button
    /// is "Options".
    fn for_pad(self) -> Chip<'a> {
        match self {
            Chip::Menu if pad_in_use() == PadStyle::SideBySide => Chip::Key(pad_in_use().key_cap("Start")),
            other => other,
        }
    }

    /// The text of a chip that is no face button.
    fn text(self) -> &'a str {
        match self {
            Chip::Menu => "≡",
            Chip::LeftRight => "◂ ▸",
            Chip::Key(k) => k,
            _ => "",
        }
    }
}

/// The disc of a face button's cap, `d` points across, for the pad last
/// used. On an Xbox-style pad it returns the letter for the caller to set on
/// it, in its own face; on a PlayStation one the button's shape is painted
/// here and there is nothing to set. The one place that chooses.
pub fn face_disc(p: &Painter, c: egui::Pos2, d: f32, button: PadButton) -> Option<&'static str> {
    let ps = pad_in_use() == PadStyle::SideBySide;
    let pal = pal();
    // (Each pad's own usual colours, by where the button is.)
    let fill = match (button, ps) {
        (PadButton::East, _) => pal.cap_b,
        (PadButton::South, false) => pal.cap_a,
        (PadButton::West, false) => pal.cap_x,
        (PadButton::North, false) => pal.cap_y,
        (PadButton::South, true) => pal.cap_x,
        (PadButton::West, true) => pal.cap_square,
        _ => pal.cap_a,
    };
    p.circle_filled(c, d / 2.0, fill);
    if !ps {
        return Some(button.label());
    }
    face_shape(p, c, d, button, pal.ink);
    None
}

/// The shape on a PlayStation pad's face button, painted for a button `d`
/// points across.
pub fn face_shape(p: &Painter, c: egui::Pos2, d: f32, button: PadButton, ink: Color32) {
    let line = Stroke::new((0.095 * d).max(1.3), ink);
    match button {
        PadButton::South => {
            let a = 0.19 * d;
            p.line_segment([c + vec2(-a, -a), c + vec2(a, a)], line);
            p.line_segment([c + vec2(-a, a), c + vec2(a, -a)], line);
        }
        PadButton::East => {
            p.circle_stroke(c, 0.235 * d, line);
        }
        PadButton::West => {
            let a = 0.2 * d;
            let square = Rect::from_center_size(c, vec2(2.0 * a, 2.0 * a));
            p.rect_stroke(square, 0.0, line, StrokeKind::Middle);
        }
        _ => {
            // (Its middle below the disc's, so it looks centred.)
            let r = 0.29 * d;
            let corner = |x: f32, y: f32| c + vec2(x * r, y * r - 0.02 * d);
            let points = vec![corner(0.0, -1.0), corner(0.866, 0.5), corner(-0.866, 0.5)];
            p.add(egui::Shape::closed_line(points, line));
        }
    }
}

/// A chip's size: its diameter in design points (its letters follow it).
pub const CHIP: f32 = 22.0;

/// How wide `chip` draws.
fn chip_width(p: &Painter, chip: Chip, s: f32) -> f32 {
    chip_width_at(p, chip, s, CHIP)
}

/// How wide `chip` draws, `d` design points across.
pub fn chip_width_at(p: &Painter, chip: Chip, s: f32, d: f32) -> f32 {
    let (d, f) = (d * s, d * 0.58 * s);
    let chip = chip.for_pad();
    if chip == Chip::None {
        return 0.0;
    }
    if chip.button().is_some() {
        return d;
    }
    let w = p.layout_no_wrap(chip.text().to_owned(), FontId::new(f, bold()), pal().text).size().x + 0.6 * d;
    if chip == Chip::LeftRight {
        1.55 * d
    } else if chip == Chip::Menu {
        w.max(d)
    } else {
        w
    }
}

/// Paint `chip` with its left edge at `at` (centred on `at.y`).
fn paint_chip(p: &Painter, chip: Chip, at: egui::Pos2, s: f32) {
    paint_chip_at(p, chip, at, s, CHIP);
}

/// Paint `chip` `d` design points across, its left edge at `at` (centred on
/// `at.y`).
pub fn paint_chip_at(p: &Painter, chip: Chip, at: egui::Pos2, s: f32, d: f32) {
    let chip = chip.for_pad();
    if chip == Chip::None {
        return;
    }
    let font = FontId::new(d * 0.58 * s, bold());
    let text = chip.text();
    let (w, d) = (chip_width_at(p, chip, s, d), d * s);
    if let Some(button) = chip.button() {
        let c = pos2(at.x + d / 2.0, at.y);
        if let Some(letter) = face_disc(p, c, d, button) {
            p.text(c, Align2::CENTER_CENTER, letter, font, pal().ink);
        }
        return;
    }
    let r = Rect::from_min_size(pos2(at.x, at.y - d / 2.0), vec2(w, d));
    let (fill, ink) = if chip == Chip::Menu {
        (if crate::look::printed() { pal().text } else { Color32::from_rgb(230, 235, 245) }, pal().ink)
    } else {
        (pal().light(36), pal().text)
    };
    p.rect_filled(r, 2.0 * s, fill);
    if chip == Chip::LeftRight {
        // Two painted arrows: the bundled fonts may lack the glyphs.
        let (h, w) = (0.24 * d, 0.2 * d);
        for dir in [-1.0, 1.0] {
            let c = pos2(r.center().x + dir * 0.36 * d, r.center().y);
            let tip = c + vec2(dir * w * 0.6, 0.0);
            let back = c - vec2(dir * w * 0.4, 0.0);
            p.add(egui::Shape::convex_polygon(vec![tip, back + vec2(0.0, -h), back + vec2(0.0, h)], ink, Stroke::NONE));
        }
        return;
    }
    if chip == Chip::Menu {
        // Three bars: no font has the "≡" to be sure of.
        let (half, gap) = (0.26 * d, 0.2 * d);
        for i in [-1.0, 0.0, 1.0] {
            let y = r.center().y + i * gap;
            p.line_segment([pos2(r.center().x - half, y), pos2(r.center().x + half, y)], Stroke::new(0.085 * d, ink));
        }
        return;
    }
    p.text(r.center(), Align2::CENTER_CENTER, text, font, ink);
}

/// A line of button hints: each chip and what it does ("A  Select").
pub fn chips(ui: &mut Ui, hints: &[(Chip, &str)]) {
    let s = scale(ui.ctx());
    let font = FontId::new(16.0 * s, FontFamily::Proportional);
    let (gap, between) = (7.0 * s, 18.0 * s);
    let p = ui.painter().clone();
    let widths: Vec<(f32, f32)> = hints
        .iter()
        .map(|(chip, what)| {
            (chip_width(&p, *chip, s), p.layout_no_wrap(what.to_string(), font.clone(), pal().text_2).size().x)
        })
        .collect();
    let total: f32 =
        widths.iter().map(|(a, b)| a + gap + b).sum::<f32>() + between * hints.len().saturating_sub(1) as f32;
    let (rect, _) = ui.allocate_exact_size(vec2(total, 24.0 * s), Sense::hover());
    let mut x = rect.left();
    for ((chip, what), (cw, tw)) in hints.iter().zip(&widths) {
        paint_chip(&p, *chip, pos2(x, rect.center().y), s);
        p.text(pos2(x + cw + gap, rect.center().y), Align2::LEFT_CENTER, what, font.clone(), pal().text_2);
        x += cw + gap + tw + between;
    }
}

/// How serious a toast is: its dot's colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Ok,
    Warn,
    /// Stays until dismissed.
    Error,
}

impl Level {
    fn colour(self) -> Color32 {
        match self {
            Level::Ok => GREEN,
            Level::Warn => YELLOW,
            Level::Error => RED,
        }
    }
}

struct Toast {
    id: u64,
    text: String,
    level: Level,
    at: Instant,
}

/// Corner notices: a short queue, newest at the bottom, each fading out
/// after `LIFE`, or later with more to read (errors stay until dismissed).
#[derive(Default)]
pub struct Toasts {
    list: Vec<Toast>,
    next: u64,
}

impl Toasts {
    /// How long a short toast shows, and how much of that it fades over.
    pub const LIFE: Duration = Duration::from_millis(2500);
    const FADE: Duration = Duration::from_millis(400);
    /// The most shown at once.
    const MAX: usize = 3;

    /// Queue a toast (the same text again just restarts the one showing).
    pub fn push(&mut self, level: Level, text: impl Into<String>) {
        self.push_at(level, text.into(), Instant::now());
    }

    fn push_at(&mut self, level: Level, text: String, now: Instant) {
        self.list.retain(|t| t.text != text);
        self.next += 1;
        self.list.push(Toast { id: self.next, text, level, at: now });
        let extra = self.list.len().saturating_sub(Self::MAX);
        self.list.drain(..extra);
    }

    /// How long `t` shows: 15 characters a second, up to 8 s.
    fn life(t: &Toast) -> Duration {
        let read = Duration::from_millis(t.text.chars().count() as u64 * 1000 / 15);
        read.clamp(Self::LIFE, Duration::from_secs(8))
    }

    fn live(t: &Toast, now: Instant) -> bool {
        t.level == Level::Error || now.saturating_duration_since(t.at) < Self::life(t)
    }

    #[cfg(test)]
    pub fn texts(&self) -> Vec<&str> {
        self.list.iter().map(|t| t.text.as_str()).collect()
    }

    /// Something is showing (the screen needs redrawing).
    pub fn active(&self) -> bool {
        let now = Instant::now();
        self.list.iter().any(|t| Self::live(t, now))
    }

    /// Dismiss the errors (they've been seen).
    pub fn dismiss_errors(&mut self) {
        self.list.retain(|t| t.level != Level::Error);
    }

    /// Draw the toasts in the screen's bottom-left corner.
    pub fn show(&mut self, ctx: &Context) {
        let s = scale(ctx);
        self.show_at(ctx, Align2::LEFT_BOTTOM, [24.0 * s, -24.0 * s]);
    }

    /// `show`, anchored elsewhere (photo mode's dock takes the bottom).
    pub fn show_at(&mut self, ctx: &Context, anchor: Align2, offset: [f32; 2]) {
        let now = Instant::now();
        self.list.retain(|t| Self::live(t, now));
        if self.list.is_empty() {
            return;
        }
        let s = scale(ctx);
        let mut dismissed = None;
        egui::Area::new(Id::unique("toasts")).order(egui::Order::Foreground).anchor(anchor, offset).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0 * s;
            for t in &self.list {
                let left = Self::life(t).saturating_sub(now.saturating_duration_since(t.at));
                let fade = if t.level == Level::Error {
                    1.0
                } else {
                    (left.as_secs_f32() / Self::FADE.as_secs_f32()).min(1.0)
                };
                ui.scope(|ui| {
                    ui.set_opacity(if crate::look::printed() { 1.0 } else { fade });
                    let frame = egui::Frame::new()
                        // (A printed toast is a slip of the lighter paper.)
                        .fill(if crate::look::printed() {
                            pal().panel
                        } else {
                            Color32::from_rgba_unmultiplied(13, 18, 32, 235)
                        })
                        .stroke(Stroke::new(1.0, pal().accent_at(102)))
                        .corner_radius(ROW_RADIUS * s)
                        .inner_margin(egui::Margin::symmetric((18.0 * s) as i8, (12.0 * s) as i8))
                        .shadow(shadow(10, 30, 128));
                    let out = frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0 * s;
                            let (dot, _) = ui.allocate_exact_size(vec2(10.0 * s, 10.0 * s), Sense::hover());
                            ui.painter().rect_filled(dot, 2.0 * s, t.level.colour());
                            // (A long notice takes two lines, not the edge.)
                            let room = (ui.ctx().content_rect().width() - 140.0 * s).max(100.0);
                            let text = RichText::new(&t.text).font(FontId::new(18.0 * s, FontFamily::Proportional));
                            let font = FontId::new(18.0 * s, FontFamily::Proportional);
                            let wide = ui.painter().layout_no_wrap(t.text.clone(), font, Color32::WHITE).size().x;
                            ui.scope(|ui| {
                                ui.set_max_width(wide.min(room));
                                ui.add(egui::Label::new(text).wrap());
                            });
                            if t.level == Level::Error {
                                ui.label(RichText::new("×").size(20.0 * s).color(pal().text_dim));
                            }
                        });
                    });
                    if ui.interact(out.response.rect, ui.scope_id().with(("toast", t.id)), Sense::click()).clicked() {
                        dismissed = Some(t.id);
                    }
                });
            }
        });
        if let Some(id) = dismissed {
            self.list.retain(|t| t.id != id);
        }
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_follows_height_with_a_floor() {
        assert_eq!(scale_for(720.0), 1.0);
        assert_eq!(scale_for(2160.0), 3.0);
        assert_eq!(scale_for(300.0), MIN_SCALE);
    }

    #[test]
    fn chips_are_named_by_their_button() {
        assert_eq!(Chip::named("A"), Chip::A);
        assert_eq!(Chip::named("Start"), Chip::Menu);
        assert_eq!(Chip::named("D-pad"), Chip::Key("D-pad"));
    }

    #[test]
    fn toasts_expire_but_errors_stay() {
        let mut t = Toasts::default();
        let past = Instant::now() - Toasts::LIFE * 2;
        t.push_at(Level::Ok, "saved".into(), past);
        t.push_at(Level::Error, "broke".into(), past);
        assert!(t.active(), "the error is still up");
        t.dismiss_errors();
        assert!(!t.active());
        t.push(Level::Warn, "hm");
        assert!(t.active());
    }

    #[test]
    fn toasts_dedupe_and_cap() {
        let mut t = Toasts::default();
        for i in 0..5 {
            t.push(Level::Ok, format!("n{i}"));
        }
        t.push(Level::Ok, "n4");
        assert_eq!(t.list.len(), Toasts::MAX);
        assert_eq!(t.list.last().unwrap().text, "n4");
    }
}

#[cfg(test)]
mod toast_width_tests {
    use super::*;

    #[test]
    fn a_long_notice_stays_on_the_screen() {
        let ctx = egui::Context::default();
        install(&ctx);
        let mut toasts = Toasts::default();
        toasts.push(Level::Warn, "A very long notice about a wheel ".repeat(8));
        let size = vec2(1280.0, 720.0);
        for _ in 0..4 {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| toasts.show(ui.ctx()));
            out.textures_delta.clear();
        }
        let r = ctx.memory(|m| m.area_rect(egui::Id::unique("toasts"))).expect("drawn");
        assert!(r.right() <= size.x && r.height() > 50.0, "{r:?}");
    }

    /// The line a game starting says of four players stays inside the window.
    #[test]
    fn a_long_start_line_wraps_inside_the_window() {
        let name = "8BitDo Ultimate 2C Wireless Controller for Windows and Android";
        let line: Vec<String> = (1..=4).map(|p| format!("Player {p}: {name}.")).collect();
        for size in [egui::vec2(1280.0, 720.0), egui::vec2(900.0, 1600.0)] {
            let ctx = crate::kit::gallery::context(size);
            let mut toasts = Toasts::default();
            toasts.push(Level::Ok, line.join(" "));
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
                let mut full = ctx.run_ui(input, |ui| toasts.show(ui.ctx()));
                full.textures_delta.clear();
            }
            let at = ctx.memory(|m| m.area_rect(egui::Id::unique("toasts"))).expect("drawn");
            assert!(screen.contains_rect(at), "{size:?}: {at:?}");
        }
    }
}
