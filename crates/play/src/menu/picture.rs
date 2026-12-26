//! What the settings screen and the live dock share about the picture: the
//! Custom picture kept, Compare's divider over the game, the render
//! resolutions and why a row of the frame cannot do anything now
//! (docs/play.md, "Picture styles"). The rows are [`crate::pages`]'.

use super::{shading_hint, Menu, View};
use crate::look::pal;
use crate::settings::{GameSettings, Preset, PRESET_KEYS};
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke};

/// What the pages keep between frames.
#[derive(Default)]
pub(crate) struct State {
    /// Compare is on, and the divider's place across the visible picture:
    /// 0 (left edge) to 1.
    pub(crate) compare: bool,
    pub(super) wipe: f32,
    /// The last Custom the player made of each game ("": every game's), and
    /// the style it came from, for choosing Custom again after another style.
    /// Kept while the player runs.
    pub(crate) stash: std::collections::HashMap<&'static str, (GameSettings, Option<Preset>)>,
    /// The style the Custom settings came from, once it was changed under
    /// a style.
    pub(crate) base: Option<Preset>,
    /// Where to show the "before" picture this frame, if Compare is up:
    /// x, y, width, height in window pixels.
    pub wipe_rect: Option<(u32, u32, u32, u32)>,
    /// What of the window is the live dock's (all of it while a list is open
    /// over it): a press there is not the divider's, held or not.
    pub(crate) over: Option<Rect>,
    held_off: bool,
}

impl State {
    /// One frame of Compare: the divider over the game's picture, and where
    /// the "before" picture goes.
    pub(crate) fn show_wipe(&mut self, ctx: &egui::Context, style: Preset, filter: gpu::Filter, view: &View) {
        self.start_wipe();
        self.wipe_overlay(ctx, style, filter, view);
        self.set_wipe_rect(ctx, view);
    }

    /// Compare's divider over the game's picture (left of the panel): the
    /// divider and its handle, the labels at the picture's top corners, and
    /// the pointer's drag. Sets `wipe_rect`: the part of the picture left of
    /// the divider, in pixels.
    fn wipe_overlay(&mut self, ctx: &egui::Context, style: Preset, filter: gpu::Filter, view: &View) {
        let Some(pic) = view.picture else { return };
        let (ppp, s) = (ctx.pixels_per_point(), theme::scale(ctx));
        let at = |v: f32| v / ppp;
        let picture = Rect::from_min_size(pos2(at(pic[0]), at(pic[1])), vec2(at(pic[2]), at(pic[3])));
        let vis = picture;
        if vis.width() < 60.0 * s || vis.height() < 60.0 * s {
            return;
        }
        let wipe = &mut self.wipe;
        let (over, held_off) = (self.over, &mut self.held_off);
        egui::Area::new(egui::Id::unique("remodel-wipe"))
            .order(egui::Order::Background)
            .fixed_pos(vis.min)
            .fade_in(false)
            .show(ctx, |ui| {
                let r = ui.allocate_rect(vis, Sense::click_and_drag());
                if r.hovered() || r.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                let (down, from) = ui.input(|i| (i.pointer.any_down(), i.pointer.press_origin()));
                *held_off = down && (*held_off || over.zip(from).is_some_and(|(o, p)| o.contains(p)));
                if (r.dragged() || r.is_pointer_button_down_on()) && !*held_off {
                    if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
                        *wipe = ((p.x - vis.left()) / vis.width()).clamp(0.0, 1.0);
                    }
                }
                let x = vis.left() + *wipe * vis.width();
                let p = ui.painter();
                p.rect_filled(
                    Rect::from_x_y_ranges(x - 7.0 * s..=x + 7.0 * s, vis.y_range()),
                    0.0,
                    pal().accent_at(46),
                );
                p.rect_filled(Rect::from_x_y_ranges(x - 1.5 * s..=x + 1.5 * s, vis.y_range()), 0.0, pal().text);
                let c = pos2(x, vis.center().y);
                p.circle_filled(c, 22.0 * s, pal().text);
                p.circle_stroke(c, 20.0 * s, Stroke::new(4.0 * s, pal().accent));
                // (Drawn: the fonts have no small triangles.)
                for dir in [-1.0, 1.0] {
                    let tip = c + vec2(11.0 * dir, 0.0) * s;
                    let back = c + vec2(3.0 * dir, 0.0) * s;
                    let points = vec![tip, back + vec2(0.0, -6.0) * s, back + vec2(0.0, 6.0) * s];
                    p.add(egui::Shape::convex_polygon(points, pal().ink, Stroke::NONE));
                }
                // (Over the game: light letters on a dark tag, in a printed look too.)
                let _band = crate::look::band();
                // How far right the labels drawn reach.
                let taken = std::cell::Cell::new(f32::NEG_INFINITY);
                let tag = |p: &egui::Painter, pos: egui::Pos2, align: Align2, text: String, colour: Color32| {
                    let g = p.layout_no_wrap(text, FontId::new(16.0 * s, theme::semibold()), colour);
                    let size = g.size() + vec2(24.0 * s, 10.0 * s);
                    let mut rect = align.anchor_size(pos, size);
                    // Under the first where a narrow picture has no room beside it.
                    if rect.left() < taken.get() {
                        rect = rect.translate(vec2(0.0, size.y + 6.0 * s));
                    }
                    taken.set(rect.right() + 8.0 * s);
                    p.rect_filled(rect, theme::ROW_RADIUS * s, theme::TAG_FILL);
                    p.galley(rect.min + vec2(12.0 * s, 5.0 * s), g, colour);
                };
                let top = vis.top() + 14.0 * s;
                tag(
                    p,
                    pos2(vis.left() + 16.0 * s, top),
                    Align2::LEFT_TOP,
                    "Before: Arcade original".into(),
                    pal().text,
                );
                tag(
                    p,
                    pos2(vis.right() - 16.0 * s, top),
                    Align2::RIGHT_TOP,
                    match filter {
                        gpu::Filter::Off => format!("After: {}", style.label()),
                        f => format!("After: {}, {}", style.label(), f.label()),
                    },
                    pal().accent_light,
                );
            });
    }

    /// Set `wipe_rect` from the divider's place (after the pad moved it this
    /// frame).
    fn set_wipe_rect(&mut self, ctx: &egui::Context, view: &View) {
        let Some(pic) = view.picture else { return };
        let (ppp, s) = (ctx.pixels_per_point(), theme::scale(ctx));
        let right = pic[0] + pic[2];
        if right - pic[0] < 60.0 * s * ppp || pic[3] < 60.0 * s * ppp {
            return;
        }
        let split = pic[0] + self.wipe * (right - pic[0]);
        let (x0, y0) = (pic[0] as u32, pic[1] as u32);
        let w = (split.round() as u32).saturating_sub(x0);
        self.wipe_rect = Some((x0, y0, w, pic[3] as u32));
    }

    /// Compare starts with the divider in the middle.
    fn start_wipe(&mut self) {
        if !std::mem::replace(&mut self.compare, true) {
            self.wipe = 0.5;
        }
    }

    /// A held trigger moves the divider `by` of the picture's width.
    pub(crate) fn sweep(&mut self, by: f32) {
        self.start_wipe();
        self.wipe = (self.wipe + by).clamp(0.0, 1.0);
    }

    /// Choose style `p` for `s`: its rows, or for Custom the last ones the
    /// player made (kept when another style was chosen over them).
    pub(crate) fn choose_style(&mut self, s: &mut GameSettings, p: Preset, game: Option<&romset::Game>) {
        if p == s.preset {
            return;
        }
        let id = game.map_or("", |g| g.id);
        if s.preset == Preset::Custom {
            self.stash.insert(id, (s.clone(), self.base));
        }
        if p == Preset::Custom {
            let from = s.preset;
            match self.stash.get(id).cloned() {
                Some((c, base)) => {
                    for k in PRESET_KEYS {
                        s.set(k, &c.get(k));
                    }
                    self.base = base;
                }
                None => self.base = Some(from),
            }
            s.preset = Preset::Custom;
        } else {
            s.apply_preset(p, game);
            self.base = None;
        }
    }
}

impl Menu {
    /// Where the "before" picture goes in the window while Compare is up
    /// (x, y, width, height in pixels): left of the divider.
    pub fn wipe_rect(&self) -> Option<(u32, u32, u32, u32)> {
        self.picture.wipe_rect.filter(|_| self.open)
    }
}

/// Whether the game has any art to draw: the built-in strips or a frame of
/// the player's (System settings has no game to ask: any game's).
pub(super) fn has_art(view: &View) -> bool {
    view.has_bezel || !view.bezel_files.is_empty() || view.system.is_some()
}

/// What the Frame lighting row says where the window's surface cannot be copied from.
pub(crate) const LIGHT_UNAVAILABLE: &str = "Unavailable";

/// Why each Bezel row cannot do anything now (docs/bezels-reference.md, "Bezel settings"), in
/// the page's order: Frame, Edge glow, Frame lighting, Frame fit, Side
/// fill (the last two are on the Advanced page). A row that cannot stays in place, dimmed, with the reason for its
/// value and its stored setting kept; None: the row applies. Frame alone
/// decides whether art is drawn, so the rows that belong to the frame look
/// at it first.
pub(crate) fn bezel_dims(st: &GameSettings, view: &View) -> [Option<&'static str>; 5] {
    let art = has_art(view);
    let on = st.bezel;
    // A frame file of the player's is in use (System settings has none to ask).
    let file = view.has_frame || view.system.is_some();
    let wide = if !on {
        Some("Frame is off")
    } else if !file {
        Some("No frame file")
    } else {
        None
    };
    let hidden = st.bezel_wide == crate::bezel_frame::Wide::Hide;
    [
        (!art).then_some("No art found"),
        None,
        if !art {
            Some("No art found")
        } else if !on {
            Some("Frame is off")
        } else {
            view.no_surface_copy.then_some(LIGHT_UNAVAILABLE)
        },
        wide,
        wide.or(hidden.then_some("No frame when wide")),
    ]
}

/// The render resolution choices for a picture `height` lines high: the
/// screen's own, 75%, 67%, 50%, then the board's multiples that are smaller
/// than the picture, largest first. With temporal smoothing, whose upscaler
/// draws no smaller than half, none under 50%.
pub(crate) fn render_choices(height: u32, temporal: bool) -> Vec<gpu::RenderRes> {
    use gpu::RenderRes::{Board, Percent, Screen};
    let mut list = vec![Screen, Percent(75), Percent(67), Percent(50)];
    let line = model2::video::HEIGHT as u32;
    let boards = (1..=gpu::BOARD_MULTIPLES).rev().filter(|k| line * *k as u32 <= height.saturating_sub(1));
    list.extend(boards.map(Board));
    // The width does not change the lines (a 16:9 stand-in).
    let lines = |r: gpu::RenderRes| r.size(height * 16 / 9, height).1;
    list.retain(|r| !temporal || lines(*r) * 2 >= height);
    list
}

/// A render resolution's value as the row shows it. Its size, which does
/// not fit beside the label, starts the help line (`render_help`).
pub(crate) fn render_label(r: gpu::RenderRes) -> String {
    match r {
        gpu::RenderRes::Screen => "Screen's".into(),
        gpu::RenderRes::Percent(n) => format!("{n}%"),
        gpu::RenderRes::Board(k) => format!("Board ×{k}"),
    }
}

/// The render resolution row's help and its second, dim line.
pub(crate) fn render_help(r: gpu::RenderRes, screen: Option<(u32, u32)>, temporal: bool) -> (String, &'static str) {
    let Some((w, h)) = screen else {
        return match r {
            gpu::RenderRes::Screen => ("Draws the 3D with your screen's own pixels. Lower is easier on the GPU.".into(), "For mini PCs and older graphics cards."),
            gpu::RenderRes::Percent(_) => ("Draws the 3D smaller, then scales it up smoothly to your screen. The HUD and text stay sharp.".into(), "Easier on the GPU."),
            gpu::RenderRes::Board(_) => ("Draws the 3D at the board's own lines, scaled up to your screen with square, sharp pixels. The HUD and text stay sharp.".into(), "The original look."),
        };
    };
    let (rw, rh) = r.size(w, h);
    match r {
        gpu::RenderRes::Screen => (
            format!("Draws the 3D with your screen's own pixels, {w}×{h}. Lower is easier on the GPU."),
            "For mini PCs and older graphics cards.",
        ),
        _ if temporal => (
            format!(
                "Draws the 3D at {rw}×{rh} and temporal smoothing scales it up to your {w}×{h} screen. The HUD and text stay sharp."
            ),
            "Easier on the GPU.",
        ),
        gpu::RenderRes::Percent(_) => (
            format!("Draws the 3D at {rw}×{rh}, then scales it up smoothly to your {w}×{h} screen. The HUD and text stay sharp."),
            "Easier on the GPU.",
        ),
        gpu::RenderRes::Board(_) => (
            format!(
                "Draws the 3D at {rw}×{rh}, the board's {rh} lines, then scales it up to your {w}×{h} screen with \
                 square, sharp pixels. The HUD and text stay sharp."
            ),
            "The original look.",
        ),
    }
}

/// The Advanced page's rows, for the settings that apply as things are set
/// (the rest are left out, as in the other tabs).
/// The Lighting row's dim note when the setting isn't doing what it says
/// (`shading_hint`'s cases that matter).
pub(crate) fn lighting_note(s: &GameSettings) -> &'static str {
    match shading_hint(s) {
        h if s.shading != gpu::Shading::Flat && (s.crease == 0 || s.geo_chip) => h,
        _ => "",
    }
}
