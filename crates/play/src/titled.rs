//! A poster with its game's title lettered on it: real text in Saira, set
//! into the picture once as it is loaded (off the drawing thread), so that
//! it turns and shrinks with the poster. In the black band the picture leaves
//! at its foot: a short bar in the game's colour, the title in lines under it.
//! How each game is set is `assets/posters/titles.json` (made by
//! `make poster-titles`). A player's own cover is left as it is.

use std::sync::OnceLock;

use crate::look::Look;
use egui::{Color32, ColorImage};
use romset::{catalogue::Entry, Kind};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{instance::Size, MetadataProvider};
use vello_cpu::{color, kurbo};

/// The fixed cuts of Saira, one a kind of game.
const RACING: &[u8] = include_bytes!("../../../assets/posters/fonts/Saira-Racing.ttf");
const FIGHTING: &[u8] = include_bytes!("../../../assets/posters/fonts/Saira-Fighting.ttf");
const SHOOTING: &[u8] = include_bytes!("../../../assets/posters/fonts/Saira-Shooting.ttf");
const SPORTS: &[u8] = include_bytes!("../../../assets/posters/fonts/Saira-Sports.ttf");
const TABLE: &str = include_str!("../../../assets/posters/titles.json");
/// The Three inks look: one cut for all, and where each title stands.
const INK_CUT: &[u8] = include_bytes!("../../../assets/posters/fonts/Saira-Ink.ttf");
const INK_TABLE: &str = include_str!("../../../assets/looks/three-inks/posters/titles.txt");

/// The title, of the poster's width: the widest line, the whole block's
/// height at most, and the margin at the side and the foot.
const WIDEST: f32 = 0.86;
const TALLEST: f32 = 0.27;
const MARGIN: f32 = 0.06;
/// A line's height over the letters' size.
const LINE: f32 = 0.94;
/// The bar over the title, of the poster's width: long, high, above the text.
const BAR: (f32, f32, f32) = (0.14, 0.014, 0.026);
const INK: [u8; 3] = [0xf4, 0xf6, 0xfa];

#[derive(Debug, PartialEq)]
struct Setting {
    lines: Vec<String>,
    kind: Kind,
    /// Between letters, of the size.
    tracking: f32,
    accent: [u8; 3],
}

/// `title` in two lines as alike as its words allow, if it is long.
fn broken(title: &str) -> Vec<String> {
    let words: Vec<&str> = title.split_whitespace().collect();
    if title.chars().count() <= 11 || words.len() < 2 {
        return vec![title.to_string()];
    }
    let split = |at: usize| [words[..at].join(" "), words[at..].join(" ")];
    let longest = |at: usize| split(at).iter().map(|l| l.chars().count()).max().unwrap_or(0);
    let at = (1..words.len()).min_by_key(|&at| longest(at)).unwrap_or(1);
    split(at).to_vec()
}

fn colour(hex: &str) -> Option<[u8; 3]> {
    let n = u32::from_str_radix(hex.strip_prefix('#')?, 16).ok()?;
    let [_, r, g, b] = n.to_be_bytes();
    Some([r, g, b])
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Racing => "racing",
        Kind::Fighting => "fighting",
        Kind::Shooting => "shooting",
        Kind::Sports => "sports",
    }
}

fn setting(game: &Entry) -> Setting {
    static READ: OnceLock<serde_json::Value> = OnceLock::new();
    let table = READ.get_or_init(|| serde_json::from_str(TABLE).unwrap_or_default());
    // A version of a title is that title.
    let title = romset::catalogue::find(romset::catalogue::title_of(game.id)).map_or(game.title, |g| g.title);
    let of = [Some(game.id), game.parent, Some(romset::catalogue::title_of(game.id))]
        .into_iter()
        .flatten()
        .find_map(|set| table["games"].get(set));
    let lines = of
        .and_then(|g| g["lines"].as_array())
        .map(|l| l.iter().filter_map(|l| l.as_str().map(String::from)).collect::<Vec<_>>())
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| broken(title));
    let tracking = table["cuts"][kind_name(game.kind)]["tracking"].as_str();
    let tracking = tracking.and_then(|t| t.trim_end_matches("em").parse().ok()).unwrap_or(0.0);
    let accent = of.and_then(|g| g["accent"].as_str()).and_then(colour);
    Setting { lines, kind: game.kind, tracking, accent: accent.unwrap_or(INK) }
}

/// The game's own colour: the bar over its title.
pub fn accent(game: &Entry) -> egui::Color32 {
    let [r, g, b] = setting(game).accent;
    egui::Color32::from_rgb(r, g, b)
}

/// The cut a kind of game is lettered in.
fn cut(kind: Kind) -> &'static [u8] {
    match kind {
        Kind::Racing => RACING,
        Kind::Fighting => FIGHTING,
        Kind::Shooting => SHOOTING,
        Kind::Sports => SPORTS,
    }
}

struct Pen<'a> {
    path: &'a mut kurbo::BezPath,
    at: (f64, f64),
}

impl Pen<'_> {
    fn p(&self, x: f32, y: f32) -> (f64, f64) {
        (self.at.0 + f64::from(x), self.at.1 - f64::from(y))
    }
}

impl OutlinePen for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.move_to(self.p(x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.path.line_to(self.p(x, y));
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.path.quad_to(self.p(cx, cy), self.p(x, y));
    }
    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        self.path.curve_to(self.p(ax, ay), self.p(bx, by), self.p(x, y));
    }
    fn close(&mut self) {
        self.path.close_path();
    }
}

/// A line shaped: each glyph, where it starts, and the line's width, all in
/// ems (tracking in).
fn shape(font: &skrifa::FontRef, data: &harfrust::ShaperData, text: &str, s: &Setting) -> (Vec<(u32, f32, f32)>, f32) {
    let shaper = data.shaper(font).build();
    let mut buffer = harfrust::UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    let shaped = shaper.shape(buffer, harfrust::ShapeOptions::new());
    let em = shaper.units_per_em() as f32;
    let (mut x, mut glyphs) = (0.0f32, Vec::new());
    for (info, at) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
        glyphs.push((info.glyph_id, x + at.x_offset as f32 / em, at.y_offset as f32 / em));
        x += at.x_advance as f32 / em + s.tracking;
    }
    (glyphs, (x - s.tracking).max(0.01))
}

/// `over` at `a` over what is at `under`.
fn blend(under: Color32, over: [u8; 3], a: f32) -> Color32 {
    let a = a.clamp(0.0, 1.0);
    let mix = |u: u8, o: u8| (f32::from(u) * (1.0 - a) + f32::from(o) * a).round() as u8;
    Color32::from_rgb(mix(under.r(), over[0]), mix(under.g(), over[1]), mix(under.b(), over[2]))
}

/// How far a scrim darkens what the title stands on: enough that the title
/// reads (4.5:1 and more) over white.
const SCRIM: f32 = 0.65;

/// `poster` with `game`'s title on it, as `look` sets it.
pub fn bake(poster: &ColorImage, game: &Entry, look: Look) -> ColorImage {
    lettered_poster(poster, game, look, false)
}

/// The same on a picture that leaves no band for it: the foot is darkened
/// from over the title down, fading in above.
pub fn bake_on_scrim(picture: &ColorImage, game: &Entry) -> ColorImage {
    lettered_poster(picture, game, Look::Default, true)
}

fn lettered_poster(poster: &ColorImage, game: &Entry, look: Look, scrim: bool) -> ColorImage {
    let mut out = poster.clone();
    let [w, h] = out.size;
    if w < 16 || h < 16 {
        return out;
    }
    match look {
        Look::Default => banded(&mut out, &setting(game), scrim),
        Look::ThreeInks => ink(&mut out, game),
    }
    out
}

/// Where a title's block stands, from the poster's top.
#[derive(Clone, Copy)]
enum Stand {
    /// Its foot this far down.
    Foot(f32),
    /// Its head this far down.
    Head(f32),
}

/// Letter `s`'s lines into `out` in `face`, in `colour`, at the margin: the
/// widest of them `WIDEST` of the poster, the block `TALLEST` of its width at
/// most. The block's height, and its foot.
fn letter(out: &mut ColorImage, face: &[u8], s: &Setting, stand: Stand, colour: [u8; 3]) -> Option<(f32, f32)> {
    let [w, h] = out.size;
    let font = skrifa::FontRef::new(face).ok()?;
    let data = harfrust::ShaperData::new(&font);
    let shaped: Vec<_> = s.lines.iter().map(|l| shape(&font, &data, l, s)).collect();
    let widest = shaped.iter().map(|l| l.1).fold(0.01, f32::max);
    let width = w as f32;
    let lines = shaped.len() as f32;
    let size = (WIDEST * width / widest).min(TALLEST * width / (lines * LINE));
    let location = skrifa::instance::Location::default();
    let metrics = font.metrics(Size::new(size), &location);
    let line = size * LINE;
    let bottom = match stand {
        Stand::Foot(y) => y,
        Stand::Head(y) => y + line * lines,
    };
    // (A line's letters stand in the middle of its height.)
    let below = (line - (metrics.ascent - metrics.descent)) / 2.0 - metrics.descent;
    let outlines = font.outline_glyphs();
    let mut path = kurbo::BezPath::new();
    for (i, (glyphs, _)) in shaped.iter().enumerate() {
        let baseline = bottom - below - line * (lines - 1.0 - i as f32);
        for &(id, x, y) in glyphs {
            let Some(outline) = outlines.get(skrifa::GlyphId::new(id)) else { continue };
            let at = (f64::from(MARGIN * width + x * size), f64::from(baseline - y * size));
            let settings = DrawSettings::unhinted(Size::new(size), &location);
            let _ = outline.draw(settings, &mut Pen { path: &mut path, at });
        }
    }
    let mut ctx = vello_cpu::RenderContext::new(w.min(u16::MAX as usize) as u16, h.min(u16::MAX as usize) as u16);
    ctx.set_paint(color::OpaqueColor::<color::Srgb>::WHITE);
    ctx.fill_path(&path);
    let mut mask = vello_cpu::Pixmap::new(ctx.width(), ctx.height());
    ctx.render(&mut mask, &mut vello_cpu::Resources::new());
    for (p, m) in out.pixels.iter_mut().zip(mask.data_as_u8_slice().as_chunks::<4>().0) {
        if m[3] > 0 {
            *p = blend(*p, colour, f32::from(m[3]) / 255.0);
        }
    }
    Some((line * lines, bottom))
}

/// The default look: in the band the picture leaves at its foot, a short bar
/// in the game's colour over the title.
fn banded(out: &mut ColorImage, s: &Setting, scrim: bool) {
    let [w, h] = out.size;
    let width = w as f32;
    let foot = h as f32 - MARGIN * width;
    if scrim {
        // (Full from just over the bar; the letters' block is measured on a
        // copy first.)
        let Some((block, bottom)) = letter(&mut out.clone(), cut(s.kind), s, Stand::Foot(foot), INK) else { return };
        let from = (bottom - block - (BAR.2 + BAR.1 + 0.02) * width).max(0.0);
        let fade = 0.16 * width;
        for y in (from - fade).max(0.0) as usize..h {
            let a = SCRIM * ((y as f32 - (from - fade)) / fade).clamp(0.0, 1.0);
            out.pixels[y * w..(y + 1) * w].iter_mut().for_each(|p| *p = blend(*p, [0, 0, 0], a));
        }
    }
    let Some((block, bottom)) = letter(out, cut(s.kind), s, Stand::Foot(foot), INK) else { return };
    let bar_bottom = bottom - block - BAR.2 * width;
    let (x0, x1) = ((MARGIN * width) as usize, ((MARGIN + BAR.0) * width) as usize);
    let (y0, y1) = ((bar_bottom - BAR.1 * width).max(0.0) as usize, (bar_bottom.max(0.0) as usize).min(h));
    for y in y0..y1.max(y0 + 1).min(h) {
        out.pixels[y * w + x0..y * w + x1.min(w)].iter_mut().for_each(|p| *p = blend(*p, s.accent, 1.0));
    }
}

/// How the Three inks look sets a title.
#[derive(Debug, PartialEq)]
pub struct InkTitle {
    pub top: bool,
    /// One of the poster's own inks, and its paper.
    pub colour: [u8; 3],
    pub paper: Option<[u8; 3]>,
    lines: Vec<String>,
}

/// `game`'s line of `titles.txt`, its own or its title's.
pub fn ink_title(game: &Entry) -> Option<InkTitle> {
    let sets = [Some(game.id), game.parent, Some(romset::catalogue::title_of(game.id))];
    sets.into_iter().flatten().find_map(|set| {
        let line = INK_TABLE.lines().find_map(|l| l.strip_prefix(set)?.strip_prefix(" = "))?;
        let field = |name: &str| line.split_whitespace().find_map(|f| f.strip_prefix(name));
        let lines = line.split_once("lines:\"")?.1.strip_suffix('"')?;
        Some(InkTitle {
            top: field("where:") == Some("top"),
            colour: field("colour:").and_then(colour)?,
            paper: field("paper:").and_then(colour),
            lines: lines.split('|').map(String::from).collect(),
        })
    })
}

/// The Three inks look: upright capitals on the poster's own paper, at the
/// top or the foot.
fn ink(out: &mut ColorImage, game: &Entry) {
    let [w, h] = out.size;
    let title = ink_title(game);
    let mut s = setting(game);
    let (top, colour) = title.as_ref().map_or((false, INK), |t| (t.top, t.colour));
    if let Some(t) = title {
        s.lines = t.lines;
    }
    s.lines.iter_mut().for_each(|l| *l = l.to_uppercase());
    let table: serde_json::Value = serde_json::from_str(TABLE).unwrap_or_default();
    let tracking = table["cuts"]["ink"]["tracking"].as_str();
    s.tracking = tracking.and_then(|t| t.trim_end_matches("em").parse().ok()).unwrap_or(0.0);
    let margin = MARGIN * w as f32;
    let stand = if top { Stand::Head(margin) } else { Stand::Foot(h as f32 - margin) };
    letter(out, INK_CUT, &s, stand, colour);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The band a poster leaves at its foot, of its height.
    const BAND: f32 = 0.27;

    fn game(id: &str) -> Entry {
        romset::catalogue::find(id).unwrap()
    }

    /// Every Model 2 game and every Model 3 set ready for release.
    fn boards() -> impl Iterator<Item = Entry> {
        let model3 = romset::games::model3::SETS.iter().filter(|e| e.ready).copied();
        romset::games::ALL.iter().map(|g| Entry::model2(g)).chain(model3)
    }

    #[test]
    fn long_titles_break_into_two_alike_lines() {
        assert_eq!(broken("Virtual On"), ["Virtual On"]);
        assert_eq!(broken("Sega Touring Car Championship"), ["Sega Touring", "Car Championship"]);
        assert_eq!(broken("Supercalifragilistic"), ["Supercalifragilistic"]);
    }

    #[test]
    fn every_game_has_a_setting_and_the_listed_ones_their_own() {
        assert_eq!(setting(&game("hotd")).lines, ["The House", "of the Dead"]);
        assert_eq!(setting(&game("srallyc")).accent, [0xd9, 0xa0, 0x5c]);
        for g in romset::games::ALL.iter().map(|g| romset::catalogue::Entry::model2(g)) {
            let s = setting(&g);
            assert!(!s.lines.is_empty() && s.lines.len() <= 2, "{}: {s:?}", g.id);
        }
    }

    /// Over the worst picture there is for white letters.
    #[test]
    fn a_title_on_the_players_picture_reads() {
        fn luminance(c: Color32) -> f32 {
            let lin = |v: u8| {
                let v = f32::from(v) / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
        }
        let ink = luminance(Color32::from_rgb(INK[0], INK[1], INK[2]));
        let (w, h) = (600, 900);
        let white = ColorImage::filled([w, h], Color32::WHITE);
        for g in romset::games::ALL.iter().map(|g| romset::catalogue::Entry::model2(g)) {
            let out = bake_on_scrim(&white, &g);
            // Every row with a letter in it is as dark as that beside it.
            let lettered = (0..h)
                .filter(|y| (0..w / 2).any(|x| out.pixels[y * w + x] == Color32::from_rgb(INK[0], INK[1], INK[2])));
            let mut any = false;
            for y in lettered {
                any = true;
                let under = luminance(out.pixels[y * w + w - 1]);
                let contrast = (ink + 0.05) / (under + 0.05);
                assert!(contrast >= 4.5, "{}: {contrast} at {y}", g.id);
            }
            assert!(any, "{}", g.id);
            assert_eq!(out.pixels[..w * h / 3], white.pixels[..w * h / 3], "{}: the top is left", g.id);
        }
    }

    #[test]
    fn the_title_is_lettered_at_the_foot_and_nowhere_else_is_touched() {
        let red = Color32::from_rgb(200, 30, 30);
        for (w, h) in [(200, 300), (600, 900)] {
            let plain = ColorImage::filled([w, h], red);
            for g in romset::games::ALL.iter().map(|g| romset::catalogue::Entry::model2(g)) {
                let out = bake(&plain, &g, Look::Default);
                let above = (h as f32 * (1.0 - BAND)) as usize * w;
                assert_eq!(out.pixels[..above], plain.pixels[..above], "{}: above the band", g.id);
                let inked = |p: &&Color32| p.g() > 150 && p.b() > 150;
                assert!(out.pixels[above..].iter().filter(inked).count() > w * h / 400, "{}: lettered", g.id);
                // Nothing against the right edge.
                assert!((above / w..h).all(|y| !inked(&&out.pixels[y * w + w - 1])), "{}: cut off", g.id);
            }
        }
    }

    #[test]
    fn every_built_in_poster_has_its_lines_and_colour_listed() {
        let table: serde_json::Value = serde_json::from_str(TABLE).unwrap();
        for g in boards().filter(|g| crate::art::own_poster(g).is_some()) {
            let listed = [Some(g.id), g.parent, Some(romset::catalogue::title_of(g.id))];
            assert!(listed.into_iter().flatten().any(|s| table["games"].get(s).is_some()), "{}", g.id);
        }
    }

    #[test]
    fn every_ink_poster_has_its_line_and_is_lettered_where_it_says() {
        let navy = Color32::from_rgb(3, 20, 68);
        let plain = ColorImage::filled([200, 300], navy);
        for g in boards() {
            let has = crate::art::poster_in(Look::ThreeInks, &g).is_some_and(|p| p.1 == Look::ThreeInks);
            if !has {
                continue;
            }
            let title = ink_title(&g).unwrap_or_else(|| panic!("{}: no line in titles.txt", g.id));
            let out = bake(&plain, &g, Look::ThreeInks);
            let rows: Vec<usize> =
                (0..300).filter(|y| out.pixels[y * 200..(y + 1) * 200].iter().any(|p| *p != navy)).collect();
            let (first, last) = (rows[0], rows[rows.len() - 1]);
            assert!(if title.top { last < 100 } else { first > 200 }, "{}: rows {first}..{last}", g.id);
        }
    }
}
