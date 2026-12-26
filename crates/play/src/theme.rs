//! The player's shared look: palette, fonts, type scale, and the few widgets
//! every screen is built from (panel, menu row, segmented control, button
//! hint chips, corner toasts). The design is laid out at 1280x720 logical
//! points and scales with the window's height from there (`scale`), so one
//! layout serves a laptop window and a 4K screen alike.
//!
//! Headings are Inter Bold in sentence case, like the rest in Inter. The
//! Classic launcher keeps Exo 2 Black Italic capitals.
//! The faces are bundled (`assets/fonts/`, SIL OFL 1.1).

use crate::look::pal;
use egui::{
    pos2, vec2, Align2, Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Id, Painter, Rect, Response,
    RichText, Sense, Stroke, StrokeKind, TextStyle, Ui,
};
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
/// A menu row's height in design points.
pub const ROW_H: f32 = 40.0;
/// The Esc menu's rows: a little closer, so all of them fit at 720 high.
pub const CARD_RADIUS: f32 = 4.0;

/// The old heading family (Exo 2 Black Italic), for what is not moved to the kit; semibold and bold Inter.
pub fn display() -> FontFamily {
    FontFamily::Name("display".into())
}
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
    let faces: [(&str, &'static [u8]); 6] = [
        ("saira-ink", include_bytes!("../../../assets/posters/fonts/Saira-Ink.ttf")),
        ("inter", include_bytes!("../assets/fonts/inter/Inter-Regular.ttf")),
        ("inter-semibold", include_bytes!("../assets/fonts/inter/Inter-SemiBold.ttf")),
        ("inter-bold", include_bytes!("../assets/fonts/inter/Inter-Bold.ttf")),
        ("saira-bold", include_bytes!("../assets/fonts/saira/SairaSemiCondensed-Bold.ttf")),
        ("exo2-black-italic", include_bytes!("../assets/fonts/exo2/Exo2-BlackItalic.ttf")),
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
    f.families.insert(display(), with("exo2-black-italic"));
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

/// The shadow a side panel throws on the picture (none in print).
pub fn panel_shadow(p: &Painter, panel: egui::Rect) {
    let color = crate::look::soft(pal().shade_at(140));
    p.add(egui::Shadow { offset: [-10, 0], blur: 60, spread: 0, color }.as_shape(panel, 0.0));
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
            (TextStyle::Heading, FontId::new(26.0 * s, display())),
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

/// A seat's number on the Players screen, `size` points.
pub fn seat_numeral(size: f32) -> FontId {
    FontId::new(size, bold())
}

/// An old side panel's heading at `at`, set smaller where it is wider than
/// `room`.
pub fn panel_heading(p: &Painter, at: egui::Pos2, text: &str, room: f32, s: f32) {
    let font = |size: f32| FontId::new(size * s, bold());
    let wide = p.layout_no_wrap(text.to_string(), font(24.0), pal().text).size().x;
    p.text(at, Align2::LEFT_TOP, text, font(if wide > room { 18.0 } else { 24.0 }), pal().text);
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

/// A menu row's focus: the ring, with a 4 point cyan bar down its left.
pub fn menu_row_focus(p: &Painter, r: Rect, s: f32) {
    focus_ring(p, r, s, ROW_RADIUS);
    let bar = Rect::from_min_size(r.min, vec2(4.0 * s, r.height())).shrink2(vec2(0.0, 6.0 * s));
    p.rect_filled(bar, 2.0 * s, pal().accent);
}

/// A menu row, `h` design points tall. In a disabled `ui` the text is dim.
pub fn menu_row_h(ui: &mut Ui, label: &str, hint: &str, focused: bool, h: f32) -> Response {
    let id = ui.make_persistent_id(("menu-row", label));
    menu_row_with(ui, id, label, hint, focused, h)
}

/// `menu_row_h` with its own `id`.
pub fn menu_row_with(ui: &mut Ui, id: egui::Id, label: &str, hint: &str, focused: bool, h: f32) -> Response {
    let s = scale(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h * s), Sense::hover());
    let r = ui.interact(rect, id, Sense::click());
    let enabled = ui.is_enabled();
    let p = ui.painter();
    if focused {
        menu_row_focus(p, rect, s);
    } else if r.hovered() && enabled {
        p.rect_filled(rect, ROW_RADIUS * s, pal().light(14));
    }
    let pad = 20.0 * s;
    let (c1, c2) = if enabled { (pal().text, pal().text_dim) } else { (pal().text_dim, pal().text_off) };
    p.text(rect.left_center() + vec2(pad, 0.0), Align2::LEFT_CENTER, label, FontId::new(18.0 * s, semibold()), c1);
    if !hint.is_empty() {
        p.text(
            rect.right_center() - vec2(pad, 0.0),
            Align2::RIGHT_CENTER,
            hint,
            FontId::new(15.0 * s, FontFamily::Proportional),
            c2,
        );
    }
    r
}

/// A taller menu row of two lines: `title` over `sub` (dim), each cut to the
/// row's width with an ellipsis so nothing overlaps; dimmed when the row is
/// disabled.
pub fn menu_row2(ui: &mut Ui, id: egui::Id, title: &str, sub: &str, focused: bool) -> Response {
    menu_row2_inset(ui, id, title, sub, focused, 0.0)
}

/// `menu_row2` with `inset` design points kept free on its right, for what
/// the page paints there.
pub fn menu_row2_inset(ui: &mut Ui, id: egui::Id, title: &str, sub: &str, focused: bool, inset: f32) -> Response {
    let s = scale(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0 * s), Sense::hover());
    let r = ui.interact(rect, id, Sense::click());
    let enabled = ui.is_enabled();
    let p = ui.painter();
    if focused {
        menu_row_focus(p, rect, s);
    } else if r.hovered() && enabled {
        p.rect_filled(rect, ROW_RADIUS * s, pal().light(14));
    }
    let pad = 20.0 * s;
    let width = (rect.width() - 2.0 * pad - inset * s).max(10.0);
    let line = |text: &str, font: FontId, color: Color32| {
        let mut job = egui::text::LayoutJob::single_section(text.to_string(), egui::TextFormat::simple(font, color));
        job.wrap = egui::text::TextWrapping::truncate_at_width(width);
        ui.fonts_mut(|f| f.layout_job(job))
    };
    let (c1, c2) = if enabled { (pal().text, pal().text_dim) } else { (pal().text_dim, pal().text_off) };
    let g1 = line(title, FontId::new(18.0 * s, semibold()), c1);
    let g2 = line(sub, FontId::new(14.0 * s, FontFamily::Proportional), c2);
    let top = rect.center().y - (g1.size().y + 2.0 * s + g2.size().y) / 2.0;
    p.galley(pos2(rect.left() + pad, top), g1.clone(), c1);
    p.galley(pos2(rect.left() + pad, top + g1.size().y + 2.0 * s), g2, c2);
    r
}

/// A button hint's cap: a face button, the menu button or a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chip<'a> {
    A,
    B,
    #[cfg_attr(not(test), allow(dead_code))]
    X,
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

    /// The cap's text and, for a face button, its colour.
    fn face(self) -> (&'a str, Option<Color32>) {
        match self {
            Chip::A => ("A", Some(pal().cap_a)),
            Chip::B => ("B", Some(pal().cap_b)),
            Chip::X => ("X", Some(pal().cap_x)),
            Chip::Y => ("Y", Some(pal().cap_y)),
            Chip::Menu => ("≡", None),
            Chip::LeftRight => ("◂ ▸", None),
            Chip::Key(k) => (k, None),
            Chip::None => ("", None),
        }
    }
}

/// A chip's size: its diameter in design points (its letters follow it).
pub const CHIP: f32 = 22.0;
/// The launcher's: a little bigger than the panels', for the couch.
pub const CHIP_LARGE: f32 = 26.0;

/// How wide `chip` draws.
fn chip_width(p: &Painter, chip: Chip, s: f32) -> f32 {
    chip_width_at(p, chip, s, CHIP)
}

/// How wide `chip` draws, `d` design points across.
pub fn chip_width_at(p: &Painter, chip: Chip, s: f32, d: f32) -> f32 {
    let (d, f) = (d * s, d * 0.58 * s);
    if chip == Chip::None {
        return 0.0;
    }
    match chip.face() {
        (_, Some(_)) => d,
        (text, None) => {
            let w = p.layout_no_wrap(text.to_owned(), FontId::new(f, bold()), pal().text).size().x + 0.6 * d;
            if chip == Chip::LeftRight {
                1.55 * d
            } else if chip == Chip::Menu {
                w.max(d)
            } else {
                w
            }
        }
    }
}

/// Paint `chip` with its left edge at `at` (centred on `at.y`).
fn paint_chip(p: &Painter, chip: Chip, at: egui::Pos2, s: f32) {
    paint_chip_at(p, chip, at, s, CHIP);
}

/// Paint `chip` `d` design points across, its left edge at `at` (centred on
/// `at.y`).
pub fn paint_chip_at(p: &Painter, chip: Chip, at: egui::Pos2, s: f32, d: f32) {
    if chip == Chip::None {
        return;
    }
    let font = FontId::new(d * 0.58 * s, bold());
    let (text, circle) = chip.face();
    let (w, d) = (chip_width_at(p, chip, s, d), d * s);
    if let Some(fill) = circle {
        let c = pos2(at.x + d / 2.0, at.y);
        p.circle_filled(c, d / 2.0, fill);
        p.text(c, Align2::CENTER_CENTER, text, font, pal().ink);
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
}
