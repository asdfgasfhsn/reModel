//! The launcher's and the menus' colours, by name (docs/launcher-looks.md).
//! Every part takes its colours from [`pal`]; no part has a colour of its own.
//! The default look is the constant [`DEFAULT`]; another look is its
//! `look.txt` laid over it.
//!
//! The current palette is per thread: the UI sets it before it draws, and a
//! test of one look never sees another's.

use egui::Color32;
use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering};

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied_const(r, g, b, a)
}

/// Bytes as a shader's 0 to 1.
pub fn unit(rgb: [u8; 3]) -> [f32; 3] {
    rgb.map(|v| f32::from(v) / 255.0)
}

pub fn unit3(colour: Color32) -> [f32; 3] {
    let [r, g, b, _] = colour.to_srgba_unmultiplied();
    unit([r, g, b])
}

/// `colour`'s own red, green and blue, at `a` of 255. (For an opaque colour,
/// or white.)
pub fn at(colour: Color32, a: u8) -> Color32 {
    let [r, g, b, _] = colour.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

macro_rules! palette {
    ($($(#[$doc:meta])* $field:ident, $key:literal, $default:expr;)*) => {
        /// The colours of a look.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Palette {
            $($(#[$doc])* pub $field: Color32,)*
        }

        /// The default look.
        pub const DEFAULT: Palette = Palette { $($field: $default,)* };

        impl Palette {
            /// The colour `look.txt` calls `key`.
            fn named(&mut self, key: &str) -> Option<&mut Color32> {
                match key {
                    $($key => Some(&mut self.$field),)*
                    _ => None,
                }
            }
        }
    };
}

palette! {
    /// The window behind everything.
    ground, "ground", rgb(4, 6, 11);
    /// Side panels, menus, the hint bar.
    panel, "panel", rgba(8, 12, 22, 247);
    /// Where a panel meets the scene.
    panel_edge, "panel-edge", rgba(34, 229, 255, 89);
    /// The top of the header's shade (its foot is `ground`).
    head_top, "head-top", rgb(7, 11, 20);
    /// A small box over the scene (a question).
    boxed, "box", rgb(10, 15, 27);
    /// The deepest card: the dock, the game page's screen.
    deep, "deep", rgb(6, 9, 16);
    /// Behind a thumbnail that isn't there.
    well, "well", rgb(20, 27, 44);
    /// A save's card, under its picture.
    card, "card", rgb(14, 20, 34);
    /// Behind a poster that isn't there.
    blank, "blank", rgb(12, 18, 32);
    text, "text", rgb(255, 255, 255);
    text_2, "text-2", rgb(211, 218, 232);
    text_dim, "text-dim", rgb(154, 166, 189);
    /// An unavailable item.
    text_off, "text-off", rgb(110, 118, 135);
    /// Dark text on a bright fill (a chip's letter, a selected segment).
    ink, "ink", rgb(4, 6, 11);
    /// Highlights: values, rings, a selected segment. Text and shapes.
    accent, "accent", rgb(34, 229, 255);
    accent_light, "accent-light", rgb(143, 243, 255);
    /// The main button's fill.
    primary, "primary", rgb(31, 107, 255);
    primary_hover, "primary-hover", rgb(60, 130, 255);
    /// A raised element on a panel (a pill, a button).
    raised, "raised", Color32::from_rgba_premultiplied(20, 20, 20, 20);
    /// The lit plate's fill or tint, and the text on it.
    plate_lit, "plate-lit", rgba(34, 229, 255, 31);
    on_plate, "on-plate", rgb(255, 255, 255);
    /// An unlit plate's outline.
    plate_edge, "plate-edge", rgba(255, 255, 255, 41);
    /// Progress lines, arrows, small marks: shapes only.
    mark, "mark", rgb(34, 229, 255);
    /// The header's rail, and its lit piece.
    rail, "rail", rgba(255, 42, 61, 140);
    rail_lit, "rail-lit", rgb(255, 42, 61);
    /// The offset block behind a chosen part, where a look draws one.
    block, "block", rgb(255, 42, 61);
    /// The horizon.
    floor, "floor", Color32::TRANSPARENT;
    /// The printed ground behind a page of words: its far ridge and rule, and
    /// its second ground, both shades of the navy.
    floor_quiet, "floor-quiet", Color32::TRANSPARENT;
    floor_quiet_2, "floor-quiet-2", Color32::TRANSPARENT;
    floor_2, "floor-2", Color32::TRANSPARENT;
    floor_line, "floor-line", rgb(34, 229, 255);
    horizon_line, "horizon-line", rgba(34, 229, 255, 153);
    dots, "dots", Color32::TRANSPARENT;
    /// The chosen screen's outline.
    screen_edge, "screen-edge", rgba(255, 255, 255, 59);
    /// A cabinet drawing's faces (top, towards the player, side, glass) and
    /// its lines.
    cab_top, "cab-top", rgb(0x2b, 0x34, 0x47);
    cab_front, "cab-front", rgb(0x1b, 0x22, 0x31);
    cab_side, "cab-side", rgb(0x11, 0x16, 0x20);
    cab_glass, "cab-glass", rgb(0x07, 0x09, 0x0e);
    cab_line, "cab-line", rgb(0xdf, 0xe5, 0xf0);
    /// Scrims over a picture or a page, and shadows: thinned where used.
    shade, "shade", rgb(0, 0, 0);
    /// Wrong, short of something, and well.
    red, "red", rgb(255, 42, 61);
    yellow, "yellow", rgb(255, 210, 63);
    green, "green", rgb(47, 211, 107);
    /// The pad's face buttons, as a cap or a chip shows them.
    cap_a, "cap-a", rgb(47, 211, 107);
    cap_b, "cap-b", rgb(255, 77, 94);
    cap_x, "cap-x", rgb(58, 160, 255);
    cap_y, "cap-y", rgb(255, 210, 63);
}

impl Palette {
    /// The text colour, thinned: hairlines and hover fills. (White at `a` in
    /// the default look.)
    pub fn light(&self, a: u8) -> Color32 {
        at(self.text, a)
    }

    pub fn accent_at(&self, a: u8) -> Color32 {
        at(self.accent, a)
    }

    pub fn primary_at(&self, a: u8) -> Color32 {
        at(self.primary, a)
    }

    pub fn ground_at(&self, a: u8) -> Color32 {
        at(self.ground, a)
    }

    pub fn panel_at(&self, a: u8) -> Color32 {
        at(self.panel, a)
    }

    pub fn deep_at(&self, a: u8) -> Color32 {
        at(self.deep, a)
    }

    pub fn shade_at(&self, a: u8) -> Color32 {
        at(self.shade, a)
    }

    pub fn rail_at(&self, a: u8) -> Color32 {
        at(self.rail_lit, a)
    }

    pub fn cabinet(&self) -> [Color32; 4] {
        [self.cab_top, self.cab_front, self.cab_side, self.cab_glass]
    }
}

thread_local! {
    static CURRENT: Cell<Palette> = const { Cell::new(DEFAULT) };
    /// What the header and the hint bar are drawn in, and what a focused row
    /// is: the look's `[band]` and `[lit]` over its page colours. In the
    /// default look they are the page's own.
    static BAND: Cell<Palette> = const { Cell::new(DEFAULT) };
    static LIT: Cell<Palette> = const { Cell::new(DEFAULT) };
    /// A printed look's page (cream) and its navy ground, whose text is the
    /// paper's colour; and the picture of the quiet printed ground that full
    /// pages over a game stand on, if one is drawn.
    static PAGE: Cell<Palette> = const { Cell::new(DEFAULT) };
    static GROUND: Cell<Palette> = const { Cell::new(DEFAULT) };
    static SHEET_LIT: Cell<Palette> = const { Cell::new(DEFAULT) };
    static GROUND_LIT: Cell<Palette> = const { Cell::new(DEFAULT) };
    static SCENE: Cell<Option<egui::TextureId>> = const { Cell::new(None) };
    /// The printed ground under the launcher is the chosen kind's own ink.
    static RED_GROUND: Cell<bool> = const { Cell::new(false) };
}

/// Draws in other colours until dropped.
#[must_use]
pub struct Swap(Palette, Variants, Palette);

impl Drop for Swap {
    fn drop(&mut self) {
        CURRENT.set(self.0);
        STYLES.set(self.1);
        LIT.set(self.2);
    }
}

fn swap(palette: Palette) -> Swap {
    Swap(CURRENT.replace(palette), STYLES.get(), LIT.get())
}

/// The default look, colours and styles, while the result lives: Classic and
/// the figures over a game keep their own.
pub fn plain() -> Swap {
    let was = swap(DEFAULT);
    STYLES.set(Variants::default());
    was
}

/// The header's and the hint bar's colours, while the result lives.
pub fn band() -> Swap {
    swap(BAND.get())
}

/// A focused row's colours while the result lives, if `on`.
pub fn lit(on: bool) -> Option<Swap> {
    on.then(|| swap(LIT.get()))
}

/// On a printed look's navy ground, while the result lives: text is the
/// paper's colour, and a focused row is a slip of the paper. In the default
/// look there is no other ground, and nothing changes.
pub fn on_ground() -> Option<Swap> {
    printed().then(|| {
        let was = swap(GROUND.get());
        LIT.set(GROUND_LIT.get());
        was
    })
}

/// Back on the paper, while the result lives: a cream slip on the navy
/// ground, for what is read.
pub fn sheet() -> Option<Swap> {
    printed().then(|| {
        let was = swap(PAGE.get());
        LIT.set(SHEET_LIT.get());
        was
    })
}

/// The quiet printed ground, drawn over the whole window, that full pages
/// stand on (`page_ground`).
pub fn set_scene(scene: Option<egui::TextureId>) {
    SCENE.set(scene);
}

/// Fill `r` with what a full page stands on: the look's ground, or in print the
/// part of the quiet scene that lies there, where there is one.
pub fn page_ground(p: &egui::Painter, r: egui::Rect) {
    match SCENE.get().filter(|_| printed()) {
        Some(scene) => {
            let all = p.ctx().viewport_rect();
            let at = |v: egui::Pos2| ((v - all.min) / all.size()).to_pos2();
            p.image(scene, r, egui::Rect::from_min_max(at(r.min), at(r.max)), Color32::WHITE);
        }
        None => {
            p.rect_filled(r, 0.0, pal().ground);
        }
    }
}

/// The printed ground under the launcher is now the chosen game's own ink
/// (red for a fight): the block behind a focus is yellow on it.
pub fn set_red_ground(red: bool) {
    RED_GROUND.set(red);
}

/// The block's colour changed to suit a red ground, while the result lives.
pub fn over_red_ground() -> Option<Swap> {
    (printed() && RED_GROUND.get()).then(|| {
        let mut p = pal();
        p.block = p.floor_line;
        swap(p)
    })
}

/// The Three inks look's navy ground, for the tests of what reads on it.
#[cfg(test)]
pub fn ground_of_three_inks() -> Palette {
    over(Look::ThreeInks.palette(), THREE_INKS, &["[ground]"]).0
}

/// Whether the look is printed: hard edges, flat fills, its own focus.
pub fn printed() -> bool {
    variants().block_focus
}

/// A soft shadow's or a glow's colour: none in print, which has hard edges.
pub fn soft(c: Color32) -> Color32 {
    if printed() {
        Color32::TRANSPARENT
    } else {
        c
    }
}

/// A pixel of a drawing made for a dark ground (its brightness is its
/// opacity): in print, the one ink at that strength.
pub fn inked(c: Color32) -> Color32 {
    if printed() {
        pal().text.gamma_multiply(f32::from(c.a()) / 255.0)
    } else {
        c
    }
}

/// The fill of something empty that is solid on a dark ground: nearly the
/// paper in print.
pub fn blank(c: Color32) -> Color32 {
    if printed() {
        pal().well
    } else {
        c
    }
}

/// The current look's colours.
pub fn pal() -> Palette {
    CURRENT.get()
}

/// The drawing styles of a look (docs/launcher-looks.md, section 3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Variants {
    /// `horizon = floor-dots`: a flat floor under rows of dots, so no
    /// reflection and no shade behind the words on it.
    pub floor_dots: bool,
    /// `focus = keyline-block`.
    pub block_focus: bool,
    /// `plate = flat-block`.
    pub flat_plate: bool,
    /// `edge-light = dots`.
    pub dot_light: bool,
    /// `sky = paper`.
    pub paper_sky: bool,
    /// `corner = 0`.
    pub square: bool,
}

thread_local! {
    static STYLES: Cell<Variants> = const { Cell::new(Variants {
        floor_dots: false,
        block_focus: false,
        flat_plate: false,
        dot_light: false,
        paper_sky: false,
        square: false,
    }) };
}

/// The current look's drawing styles.
pub fn variants() -> Variants {
    STYLES.get()
}

/// The styles a `look.txt` names.
fn variants_of(text: &str) -> Variants {
    let is = |key: &str, value: &str| {
        let mut pairs = text.lines().take_while(|l| !l.trim().starts_with('[')).filter_map(|l| l.split_once('='));
        pairs.any(|(k, v)| k.trim() == key && v.trim() == value)
    };
    Variants {
        floor_dots: is("horizon", "floor-dots"),
        block_focus: is("focus", "keyline-block"),
        flat_plate: is("plate", "flat-block"),
        dot_light: is("edge-light", "dots"),
        paper_sky: is("sky", "paper"),
        square: is("corner", "0"),
    }
}

/// The look the player chose, for what is not drawn on the UI's thread (the
/// games' frames).
static CHOSEN: AtomicU8 = AtomicU8::new(0);

pub fn choose(look: Look) {
    CHOSEN.store(look as u8, Ordering::Relaxed);
}

pub fn chosen() -> Look {
    Look::ALL[usize::from(CHOSEN.load(Ordering::Relaxed)).min(Look::ALL.len() - 1)]
}

/// Draw in `look` from here on, on this thread.
pub fn apply(look: Look) {
    let page = look.palette();
    let part = |name: &str| match look {
        Look::Default => page,
        Look::ThreeInks => over(page, THREE_INKS, &[name]).0,
    };
    CURRENT.set(page);
    PAGE.set(page);
    GROUND.set(part("[ground]"));
    // (A focused row there is a slip of the paper, and what is on it is navy,
    // on a plate or off.)
    let mut slip = page;
    (slip.plate_lit, slip.on_plate) = (page.ground, page.text);
    GROUND_LIT.set(slip);
    BAND.set(part("[band]"));
    LIT.set(part("[lit]"));
    SHEET_LIT.set(part("[lit]"));
    STYLES.set(match look {
        Look::Default => Variants::default(),
        Look::ThreeInks => variants_of(THREE_INKS),
    });
}

/// A look (`launcher_look =` in the settings): colours, art and a few drawing styles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Default,
    ThreeInks,
}

impl Look {
    pub const ALL: [Look; 2] = [Look::Default, Look::ThreeInks];

    pub fn label(self) -> &'static str {
        match self {
            Look::Default => "reModel",
            Look::ThreeInks => "Three inks",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Look::Default => "default",
            Look::ThreeInks => "three-inks",
        }
    }

    pub fn parse(s: &str) -> Option<Look> {
        Look::ALL.into_iter().find(|l| l.name() == s)
    }

    /// Its colours. (A built-in file is checked by the tests, so what could
    /// not be read of it is not told here.)
    pub fn palette(self) -> Palette {
        match self {
            Look::Default => DEFAULT,
            Look::ThreeInks => palette_of(THREE_INKS).0,
        }
    }
}

/// A colour as `look.txt` writes it: `#rrggbb`, with `at N%` after it for
/// opacity. What follows a comma (an edge's width) is not the colour's.
fn colour(value: &str) -> Option<Color32> {
    let value = value.split(',').next()?.trim();
    let (hex, opacity) = match value.split_once(" at ") {
        Some((hex, p)) => (hex.trim(), p.trim().strip_suffix('%')?.parse::<f32>().ok()?),
        None => (value, 100.0),
    };
    let hex = hex.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii())?;
    let part = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    let a = (opacity.clamp(0.0, 100.0) * 2.55).round() as u8;
    Some(Color32::from_rgba_unmultiplied(part(0)?, part(2)?, part(4)?, a))
}

/// The `[colours]` and `[cabinet]` of a `look.txt` over the default look, and
/// what of it could not be used (each is left as the default has it).
pub fn palette_of(text: &str) -> (Palette, Vec<String>) {
    over(DEFAULT, text, &["[colours]", "[cabinet]"])
}

/// `base` with what `text` says in `sections`.
pub fn over(base: Palette, text: &str, sections: &[&str]) -> (Palette, Vec<String>) {
    let mut palette = base;
    let mut warnings = Vec::new();
    let mut colours = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            colours = sections.contains(&line);
        } else if colours && !line.is_empty() && !line.starts_with('#') {
            let Some((key, value)) = line.split_once('=') else {
                warnings.push(format!("not \"name = value\": {line}"));
                continue;
            };
            match (palette.named(key.trim()), colour(value.trim())) {
                (Some(slot), Some(c)) => *slot = c,
                (None, _) => warnings.push(format!("no colour is called {}", key.trim())),
                (_, None) => warnings.push(format!("not a colour: {line}")),
            }
        }
    }
    (palette, warnings)
}

/// The Three inks look's file.
pub const THREE_INKS: &str = include_str!("../../../assets/looks/three-inks/look.txt");

/// Run `check` once in each look that is built in, naming it.
#[cfg(test)]
pub fn in_each(check: impl Fn(&str)) {
    for look in Look::ALL {
        apply(look);
        check(look.name());
    }
    apply(Look::Default);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_inks_file_is_read_whole() {
        let (palette, warnings) = palette_of(THREE_INKS);
        assert_eq!(warnings, Vec::<String>::new());
        assert_eq!(palette.text, rgb(0x10, 0x1a, 0x3a));
        assert_eq!(palette.plate_edge, rgba(0x10, 0x1a, 0x3a, 140));
        assert_eq!(palette.cab_line, palette.text);
        assert_ne!(palette.ground, DEFAULT.ground);
    }

    #[test]
    fn three_inks_draws_its_own_way() {
        let v = variants_of(THREE_INKS);
        assert!(v.floor_dots && v.block_focus && v.flat_plate && v.dot_light && v.paper_sky && v.square);
    }

    /// Three inks: every colour a text is set in, on every ground it is set
    /// on, at 4.5 to 1 or better.
    #[test]
    fn three_inks_text_reads_on_every_ground() {
        fn light(c: Color32) -> f32 {
            let f = |v: u8| {
                let v = f32::from(v) / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
        }
        let ratio = |a, b| {
            let (a, b) = (light(a), light(b));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        };
        let page = palette_of(THREE_INKS).0;
        let band = over(page, THREE_INKS, &["[band]"]).0;
        let lit = over(page, THREE_INKS, &["[lit]"]).0;
        let ground = over(page, THREE_INKS, &["[ground]"]).0;
        for (part, p) in [("page", page), ("band", band), ("lit", lit), ("ground", ground)] {
            let texts = [p.text, p.text_2, p.text_dim, p.text_off, p.red, p.yellow, p.green, p.accent];
            for under in [p.ground, Color32::from_rgb(p.panel.r(), p.panel.g(), p.panel.b())] {
                // (A panel is all but opaque: its own colour stands for it.)
                let under = if part == "page" && under != p.ground { rgb(0xf4, 0xec, 0xd6) } else { under };
                for text in texts {
                    assert!(ratio(text, under) >= 4.5, "{part}: {text:?} on {under:?}: {}", ratio(text, under));
                }
            }
            assert!(ratio(p.ink, p.accent) >= 4.5, "{part}: ink on accent");
        }
        assert!(ratio(band.on_plate, band.plate_lit) >= 4.5);
        for cap in [band.cap_a, band.cap_b, band.cap_x, band.cap_y] {
            assert!(ratio(band.ink, cap) >= 4.5, "a pad letter on its button");
        }
    }

    #[test]
    fn a_colour_that_cannot_be_read_keeps_the_default() {
        let (palette, warnings) = palette_of("[colours]\ntext = cream\nnothing = #000000\nink = #010203");
        assert_eq!((palette.text, palette.ink), (DEFAULT.text, rgb(1, 2, 3)));
        assert_eq!(warnings.len(), 2, "{warnings:?}");
    }

    #[test]
    fn thinned_white_is_egui_white() {
        for a in 0..=255 {
            assert_eq!(DEFAULT.light(a), Color32::from_white_alpha(a));
            assert_eq!(DEFAULT.shade_at(a), Color32::from_black_alpha(a));
        }
    }
}
