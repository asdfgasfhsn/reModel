//! The menu's Picture and Advanced pages (docs/play.md, "Picture styles").
//!
//! Picture lists the styles, each a card with a name, a tag and one plain
//! sentence: Arcade original, Sharp, Smooth modern, CRT and Custom
//! (`Preset`; Smooth modern is the `enhanced` preset in the files). Choosing
//! one applies it at once to the paused game beside the panel. A line says
//! where the change is kept (the game's own, with the system's style named,
//! or in System settings the default for every game), a game's page can
//! hand its picture back to the system, and Compare shows the game's picture as the arcade
//! original left of a divider and as chosen right of it: the divider
//! follows the pointer (drag) or the pad's left and right. Advanced has a
//! row for each picture setting; changing one makes the style Custom (the
//! one it came from is remembered, for the dots that mark what differs from
//! it and for "Back to the style's values"), and only the focused row says
//! what it does.

use super::{custom_relief, pill, regions, shading_hint, side_panel, Menu, Page, PanelSpec, Step, View};
use super::{CREASES, RELIEF};
use crate::focus::Focus;
use crate::hints::{style_line, style_tag, BLOOM, BLOOM_HELP, CRT, CRT_HELP};
use crate::launcher::{Nav, DIM};
use crate::settings::{GameSettings, Preset, BEZEL_KEYS, PICTURE_KEYS, PRESET_KEYS, SCREEN_KEYS};
use crate::theme::{self, Chip};
use egui::{pos2, vec2, Align2, Color32, FontFamily, FontId, Rect, Sense, Shape, Stroke, StrokeKind};

/// What the pages keep between frames.
#[derive(Default)]
pub(super) struct State {
    /// The focus on each page.
    focus: Focus,
    adv_focus: Focus,
    /// The Advanced page's widest value, design points, as of the last
    /// frame (the value column is that wide).
    adv_value_w: f32,
    /// Compare is on, and the divider's place across the visible picture:
    /// 0 (left edge) to 1.
    pub(super) compare: bool,
    pub(super) wipe: f32,
    /// The last Custom the player made (and the style it came from), for
    /// choosing Custom again after another style.
    stash: Option<(GameSettings, Option<Preset>)>,
    /// The style the Custom settings came from, once it was changed under
    /// a style.
    pub(super) base: Option<Preset>,
    /// Where to show the "before" picture this frame, if Compare is up:
    /// x, y, width, height in window pixels.
    pub wipe_rect: Option<(u32, u32, u32, u32)>,
}

impl State {
    /// Whether Compare's divider is up on `page`.
    pub fn comparing(&self, page: Page) -> bool {
        self.compare && page == Page::Picture
    }
}

/// The picture page's footer: Compare, Advanced and where it's saved, in
/// design points; a game's has a button more, to use the system's picture.
const FOOT_H: f32 = 152.0;
const GAME_FOOT_H: f32 = 176.0;
/// The Advanced page's footer: its one button.
const ADV_FOOT_H: f32 = 64.0;
/// How far the d-pad's moves put a pinned widget past (or before) a
/// scrolling list (`Focus::shift_last`).
const SHIFT: f32 = 100_000.0;
/// What a press of the pad's left or right moves the divider, of the
/// picture's width.
pub(super) const WIPE_STEP: f32 = 0.04;

impl Menu {
    /// Where the "before" picture goes in the window while Compare is up
    /// (x, y, width, height in pixels): left of the divider.
    pub fn wipe_rect(&self) -> Option<(u32, u32, u32, u32)> {
        self.picture.wipe_rect.filter(|_| self.open)
    }

    /// The style `s` is, or came from: the one Advanced's dots and "Back to
    /// the style's values" go by.
    fn base_style(&self, s: &GameSettings, game: Option<&romset::Game>) -> Preset {
        if s.preset != Preset::Custom {
            return s.preset;
        }
        self.picture.base.unwrap_or_else(|| nearest_style(s, game))
    }

    /// Choose style `p` for `s`: its rows, or for Custom the last ones the
    /// player made (kept when another style was chosen over them).
    fn choose_style(&mut self, s: &mut GameSettings, p: Preset, game: Option<&romset::Game>) {
        if p == s.preset {
            return;
        }
        if s.preset == Preset::Custom {
            self.picture.stash = Some((s.clone(), self.picture.base));
        }
        if p == Preset::Custom {
            let from = s.preset;
            match self.picture.stash.clone() {
                Some((c, base)) => {
                    for k in PRESET_KEYS {
                        s.set(k, &c.get(k));
                    }
                    self.picture.base = base;
                }
                None => self.picture.base = Some(from),
            }
            s.preset = Preset::Custom;
        } else {
            s.apply_preset(p, game);
            self.picture.base = None;
        }
    }

    /// The picture styles.
    pub(super) fn picture_page(
        &mut self,
        ctx: &egui::Context,
        settings: &mut GameSettings,
        view: &View,
        navs: &[Nav],
        actions: &mut Vec<super::Action>,
    ) {
        let s = theme::scale(ctx);
        let nav_mode = self.pad_used || self.keys_used;
        self.picture.focus.show = nav_mode;
        let rest = self.picture.focus.begin(navs);
        let mut back = rest.contains(&Nav::Back);
        // Left and right that nothing took move the divider.
        let loose = self.picture.focus.take_loose();
        if self.picture.compare && loose != 0 {
            self.picture.wipe = (self.picture.wipe + WIPE_STEP * loose as f32).clamp(0.0, 1.0);
        }
        let foot_h = if view.inherit.is_some() { GAME_FOOT_H } else { FOOT_H };
        let reg = regions(ctx.content_rect(), s, foot_h);
        if self.picture.compare {
            self.wipe_overlay(ctx, settings.preset, view, reg.panel.left());
        }
        let name = self.who(view);
        let note = scope_note(name, view);
        let use_system = view.inherit.is_some_and(|i| i.own_picture());
        let game_scope = view.inherit.is_some();
        let mut hints = vec![(Chip::A, "Select"), (Chip::B, "Back"), (Chip::Key("Esc"), "Resume")];
        if self.picture.compare {
            // Esc's chip no longer fits with the divider's in a small window.
            hints.insert(1, (Chip::LeftRight, "Divider"));
            hints.pop();
        }
        let spec = PanelSpec { game: name, heading: "Picture", back: true, extra_h: foot_h };
        let (mut chosen, mut to_advanced, mut toggled, mut reset) = (None, false, false, false);
        let (focus, compare, current) = (&mut self.picture.focus, self.picture.compare, settings.preset);
        let mut steps = 0;
        back |= side_panel(ctx, &spec, &hints, |ui, reg| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(reg.body.shrink2(vec2(16.0 * s, 0.0))), |ui| {
                ui.add_space(8.0 * s);
                focus.scroll_area("styles").show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0 * s;
                    for p in Preset::ALL {
                        if style_card(ui, focus, p, p == current, view.game) {
                            chosen = Some(p);
                        }
                    }
                    screen_section(ui, focus, nav_mode, settings);
                    bezel_section(ui, focus, nav_mode, settings, view);
                });
            });
            let foot = reg.extra;
            ui.painter().hline(foot.x_range(), foot.top(), Stroke::new(1.0, Color32::from_white_alpha(20)));
            let (pad, h) = (16.0 * s, 38.0 * s);
            let x = foot.left() + pad;
            let w = foot.width() - 2.0 * pad;
            let at = |dy: f32| Rect::from_min_size(pos2(x, foot.top() + dy * s), vec2(w, h));
            let can_compare = view.picture.is_some();
            let (t, n) = compare_row(ui, focus, at(8.0), compare, can_compare);
            (toggled, steps) = (t, n);
            if pill(ui, focus, at(50.0), "Advanced ›", Some(theme::RAISED), true) {
                to_advanced = true;
            }
            let mut pinned = if can_compare { 2 } else { 1 };
            let mut note_at = 94.0;
            if game_scope {
                if pill(ui, focus, at(92.0), "Use the system's picture", Some(theme::RAISED), use_system) {
                    reset = true;
                }
                (pinned, note_at) = (pinned + 1, 138.0);
            }
            focus.shift_last(pinned, SHIFT);
            let p = ui.painter();
            let galley = p.layout(note, FontId::new(14.0 * s, FontFamily::Proportional), theme::TEXT_DIM, w);
            p.galley(pos2(x, foot.top() + note_at * s), galley, theme::TEXT_DIM);
            false
        });
        self.picture.focus.end();
        if self.picture.compare && steps != 0 {
            self.picture.wipe = (self.picture.wipe + WIPE_STEP * steps as f32).clamp(0.0, 1.0);
        }
        if self.picture.compare {
            self.set_wipe_rect(ctx, view, reg.panel.left());
        }
        if reset {
            actions.push(super::Action::ResetKeys(
                ["preset"].into_iter().chain(PICTURE_KEYS).chain(SCREEN_KEYS).chain(BEZEL_KEYS).collect(),
            ));
        }
        if toggled {
            self.picture.compare = !self.picture.compare;
            self.picture.wipe = 0.5;
        }
        if let Some(p) = chosen {
            self.choose_style(settings, p, view.game);
        }
        if to_advanced || back {
            self.picture.wipe_rect = None;
        }
        if to_advanced {
            self.page = Page::Advanced;
            self.picture.adv_focus = Focus::default();
            self.picture.compare = false;
        } else if back {
            self.back_to_pause();
            self.picture.compare = false;
        }
    }

    /// Compare's divider over the game's picture (left of the panel): the
    /// divider and its handle, the labels at the picture's top corners, and
    /// the pointer's drag. Sets `wipe_rect`: the part of the picture left of
    /// the divider, in pixels.
    fn wipe_overlay(&mut self, ctx: &egui::Context, style: Preset, view: &View, panel_left: f32) {
        let Some(pic) = view.picture else { return };
        let (ppp, s) = (ctx.pixels_per_point(), theme::scale(ctx));
        let at = |v: f32| v / ppp;
        let picture = Rect::from_min_size(pos2(at(pic[0]), at(pic[1])), vec2(at(pic[2]), at(pic[3])));
        // The picture's visible part: the panel covers the rest.
        let vis = Rect::from_min_max(picture.min, pos2(picture.right().min(panel_left), picture.bottom()));
        if vis.width() < 60.0 * s || vis.height() < 60.0 * s {
            return;
        }
        let wipe = &mut self.picture.wipe;
        egui::Area::new(egui::Id::unique("remodel-wipe")).order(egui::Order::Background).fixed_pos(vis.min).show(
            ctx,
            |ui| {
                let r = ui.allocate_rect(vis, Sense::click_and_drag());
                if r.hovered() || r.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                if r.dragged() || r.is_pointer_button_down_on() {
                    if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
                        *wipe = ((p.x - vis.left()) / vis.width()).clamp(0.0, 1.0);
                    }
                }
                let x = vis.left() + *wipe * vis.width();
                let p = ui.painter();
                p.rect_filled(
                    Rect::from_x_y_ranges(x - 7.0 * s..=x + 7.0 * s, vis.y_range()),
                    0.0,
                    Color32::from_rgba_unmultiplied(34, 229, 255, 46),
                );
                p.rect_filled(Rect::from_x_y_ranges(x - 1.5 * s..=x + 1.5 * s, vis.y_range()), 0.0, theme::TEXT);
                let c = pos2(x, vis.center().y);
                p.circle_filled(c, 22.0 * s, theme::TEXT);
                p.circle_stroke(c, 20.0 * s, Stroke::new(4.0 * s, theme::CYAN));
                p.text(c, Align2::CENTER_CENTER, "◂▸", FontId::new(16.0 * s, theme::bold()), theme::INK);
                let tag = |p: &egui::Painter, pos: egui::Pos2, align: Align2, text: String, colour: Color32| {
                    let g = p.layout_no_wrap(text, FontId::new(16.0 * s, theme::semibold()), colour);
                    let size = g.size() + vec2(24.0 * s, 10.0 * s);
                    let rect = align.anchor_size(pos, size);
                    p.rect_filled(rect, 6.0 * s, Color32::from_black_alpha(178));
                    p.galley(rect.min + vec2(12.0 * s, 5.0 * s), g, colour);
                };
                let top = vis.top() + 14.0 * s;
                tag(
                    p,
                    pos2(vis.left() + 16.0 * s, top),
                    Align2::LEFT_TOP,
                    "Before: Arcade original".into(),
                    theme::TEXT,
                );
                tag(
                    p,
                    pos2(vis.right() - 16.0 * s, top),
                    Align2::RIGHT_TOP,
                    format!("After: {}", style.label()),
                    theme::CYAN_LIGHT,
                );
            },
        );
    }

    /// Set `wipe_rect` from the divider's place (after the pad moved it this
    /// frame).
    fn set_wipe_rect(&mut self, ctx: &egui::Context, view: &View, panel_left: f32) {
        let Some(pic) = view.picture else { return };
        let (ppp, s) = (ctx.pixels_per_point(), theme::scale(ctx));
        let right = (pic[0] + pic[2]).min(panel_left * ppp);
        if right - pic[0] < 60.0 * s * ppp || pic[3] < 60.0 * s * ppp {
            return;
        }
        let split = pic[0] + self.picture.wipe * (right - pic[0]);
        let (x0, y0) = (pic[0] as u32, pic[1] as u32);
        let w = (split.round() as u32).saturating_sub(x0);
        self.picture.wipe_rect = Some((x0, y0, w, pic[3] as u32));
    }

    /// The Advanced page: a row for each picture setting.
    pub(super) fn advanced_page(
        &mut self,
        ctx: &egui::Context,
        settings: &mut GameSettings,
        view: &View,
        navs: &[Nav],
    ) {
        let s = theme::scale(ctx);
        let nav_mode = self.pad_used || self.keys_used;
        self.picture.adv_focus.show = nav_mode;
        let rest = self.picture.adv_focus.begin(navs);
        let back = rest.contains(&Nav::Back);
        let was = settings.preset;
        let base_style = self.base_style(settings, view.game);
        let mut base = GameSettings::default();
        base.apply_preset(base_style, view.game);
        let name = if settings.preset == Preset::Custom {
            format!("Custom (from {})", base_style.label())
        } else {
            settings.preset.label().to_string()
        };
        let who = self.who(view);
        let scope = if self.system { "The default for every game".to_string() } else { format!("{who}'s own") };
        let differs = settings.preset == Preset::Custom || PRESET_KEYS.iter().any(|k| settings.get(k) != base.get(k));
        let focus = &mut self.picture.adv_focus;
        let value_w = if self.picture.adv_value_w > 0.0 { self.picture.adv_value_w * s } else { 96.0 * s };
        let mut adv = Adv { focus, nav_mode, base: &base, value_w, widest: 0.0, dim: false, note: None };
        let hints = [(Chip::LeftRight, "Change"), (Chip::B, "Back"), (Chip::Key("Esc"), "Resume")];
        let spec = PanelSpec { game: who, heading: "Advanced", back: true, extra_h: ADV_FOOT_H };
        let mut reset = false;
        let mut widest = 0.0;
        let mut back = back;
        back |= side_panel(ctx, &spec, &hints, |ui, reg| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(reg.body.shrink2(vec2(16.0 * s, 0.0))), |ui| {
                // One line, cut short with "…" rather than widening the page.
                let mut job = egui::text::LayoutJob::default();
                let dim = FontId::new(14.0 * s, FontFamily::Proportional);
                let part = |font: &FontId, color: Color32| egui::TextFormat {
                    font_id: font.clone(),
                    color,
                    ..Default::default()
                };
                job.append("Style: ", 14.0 * s, part(&dim, theme::TEXT_DIM));
                job.append(&name, 0.0, part(&FontId::new(14.0 * s, theme::semibold()), theme::TEXT));
                job.append(&format!(" · {scope}"), 0.0, part(&dim, theme::TEXT_DIM));
                ui.add(egui::Label::new(job).truncate());
                ui.add_space(6.0 * s);
                adv.focus.scroll_area("advanced").show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0 * s;
                    advanced_rows(ui, &mut adv, settings, view);
                });
            });
            let foot = reg.extra;
            ui.painter().hline(foot.x_range(), foot.top(), Stroke::new(1.0, Color32::from_white_alpha(20)));
            let r = Rect::from_center_size(foot.center(), vec2(foot.width() - 32.0 * s, 42.0 * s));
            if pill(ui, adv.focus, r, "Back to the style's values", Some(theme::RAISED), differs) {
                reset = true;
            }
            adv.focus.shift_last(1, SHIFT);
            widest = adv.widest;
            false
        });
        self.picture.adv_value_w = if widest > 0.0 { widest / s + VALUE_PAD } else { 0.0 };
        self.picture.adv_focus.end();
        if reset {
            settings.apply_preset(base_style, view.game);
            self.picture.base = None;
        }
        // A style whose picture rows no longer all match is Custom, from
        // the style it was.
        *settings = settings.clone().settled(view.game);
        if was != Preset::Custom && settings.preset == Preset::Custom {
            self.picture.base = Some(was);
        }
        if back {
            self.page = Page::Picture;
            self.picture.focus = Focus::default();
        }
    }
}

/// The style closest to `s`'s picture rows: the one most of them match.
fn nearest_style(s: &GameSettings, game: Option<&romset::Game>) -> Preset {
    let score = |p: Preset| {
        let mut want = s.clone();
        want.apply_preset(p, game);
        PICTURE_KEYS.iter().filter(|k| want.get(k) == s.get(k)).count()
    };
    let all = [Preset::Original, Preset::Sharp, Preset::Enhanced, Preset::Crt, Preset::Comic];
    all.into_iter().max_by_key(|p| (score(*p), std::cmp::Reverse(all.iter().position(|q| q == p)))).unwrap_or_default()
}

/// Where the choice is kept, and what the system has: the Picture page's
/// last line.
fn scope_note(game: &str, view: &View) -> String {
    match (view.system, view.inherit) {
        (Some(sv), _) => format!("Saved as the default for every game. {}", sv.picture_note()),
        (None, Some(_)) => format!("Saved for {game}. The system uses {}.", view.keeps.all_games.label()),
        (None, None) => format!("Saved for {game}."),
    }
}

/// A style's card: name, tag and sentence; the chosen one has a cyan border
/// and a faint fill. Clicked, or activated from the pad.
fn style_card(ui: &mut egui::Ui, focus: &mut Focus, p: Preset, on: bool, game: Option<&romset::Game>) -> bool {
    let s = theme::scale(ui.ctx());
    let w = ui.available_width();
    let painter = ui.painter().clone();
    let name = painter.layout_no_wrap(p.label().to_string(), FontId::new(18.0 * s, theme::bold()), theme::TEXT);
    let tag = style_tag(p);
    let tag = (!tag.is_empty())
        .then(|| painter.layout_no_wrap(tag.to_string(), FontId::new(14.0 * s, theme::semibold()), theme::CYAN_LIGHT));
    let line = painter.layout(
        style_line(p, game),
        FontId::new(14.0 * s, FontFamily::Proportional),
        theme::TEXT_2,
        w - 28.0 * s,
    );
    let h = 9.0 * s + name.size().y + 2.0 * s + line.size().y + 9.0 * s;
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let id = ui.make_persistent_id(("style-card", p.name()));
    let r = ui.interact(rect, id, Sense::click());
    let radius = theme::ROW_RADIUS * s;
    if on {
        painter.rect_filled(rect, radius, Color32::from_rgba_unmultiplied(34, 229, 255, 30));
        painter.rect_stroke(rect, radius, Stroke::new(2.0 * s, theme::CYAN), StrokeKind::Inside);
    } else {
        painter.rect_filled(rect, radius, Color32::from_white_alpha(if r.hovered() { 14 } else { 8 }));
    }
    let x = rect.left() + 14.0 * s;
    let top = rect.top() + 9.0 * s;
    let name_h = name.size().y;
    let name_w = name.size().x;
    painter.galley(pos2(x, top), name, theme::TEXT);
    if let Some(tag) = tag {
        let at = pos2(x + name_w + 10.0 * s, top + (name_h - tag.size().y) / 2.0 + 1.0 * s);
        painter.galley(at, tag, theme::CYAN_LIGHT);
    }
    painter.galley(pos2(x, top + name_h + 2.0 * s), line, theme::TEXT_2);
    if focus.is_on(id) {
        theme::focus_ring(&painter, rect, s, theme::ROW_RADIUS);
    }
    focus.register(ui, &r)
}

/// The Screen section's rows: the labels, for finding which is focused.
const SCREEN_LABELS: [&str; 3] = ["Brightness", "Gamma", "Black level"];

/// The Screen section under the style cards: brightness, gamma and black
/// level (`SCREEN_KEYS`), whatever the style. Under them a strip of 16 grey
/// steps shows what the adjustment does to them, to turn
/// the black level down until the two darkest merge.
fn screen_section(ui: &mut egui::Ui, focus: &mut Focus, nav_mode: bool, st: &mut GameSettings) {
    let s = theme::scale(ui.ctx());
    group(ui, "SCREEN");
    let base = GameSettings::default();
    let ids = SCREEN_LABELS.map(|l| ui.make_persistent_id(("adv-row", l)));
    let mut adv = Adv {
        focus: &mut *focus,
        nav_mode,
        base: &base,
        value_w: 96.0 * theme::scale(ui.ctx()),
        widest: 0.0,
        dim: false,
        note: None,
    };
    let d = adv.differs(st, &["brightness"]);
    let bright: Vec<(i8, String)> =
        (-5..=5).map(|b: i8| (b, if b > 0 { format!("+{b}") } else { b.to_string() })).collect();
    let bright: Vec<(i8, &str)> = bright.iter().map(|(v, t)| (*v, t.as_str())).collect();
    adv.choose(
        ui,
        SCREEN_LABELS[0],
        d,
        &mut st.brightness,
        &bright,
        "Scales the light of the whole picture, over any style. Each step is 6%.",
        "",
    );
    let d = adv.differs(st, &["gamma"]);
    let gammas: Vec<(u8, String)> = (80..=140).step_by(5).map(|g| (g, format!("{:.2}", g as f32 / 100.0))).collect();
    let gammas: Vec<(u8, &str)> = gammas.iter().map(|(v, t)| (*v, t.as_str())).collect();
    adv.choose(
        ui,
        SCREEN_LABELS[1],
        d,
        &mut st.gamma,
        &gammas,
        "Above 1.00 darkens the mid-tones, below lightens them. Black and white stay put.",
        "",
    );
    let d = adv.differs(st, &["black_level"]);
    let levels = [(0u8, "Game's"), (32, "Deeper"), (64, "Deepest")];
    adv.choose(
        ui,
        SCREEN_LABELS[2],
        d,
        &mut st.black_level,
        &levels,
        "Game's is the game's own black, with the floor its colour tables sit on taken off where it has one. Deeper and Deepest take more off the bottom.",
        "",
    );
    // The strip is always there: the list's length must not change as the
    // focus leaves the section (it would be left scrolled past its end).
    {
        let focused = focus.focused().is_some_and(|f| ids.contains(&f));
        let q = gpu::Quality {
            brightness: st.brightness,
            gamma: st.gamma,
            black_level: st.black_level,
            ..Default::default()
        };
        let w = ui.available_width() - 28.0 * s;
        let (rect, _) = ui.allocate_exact_size(vec2(w + 28.0 * s, 68.0 * s), Sense::hover());
        if focused {
            ui.scroll_to_rect(rect, None);
        }
        let strip = Rect::from_min_size(rect.min + vec2(14.0 * s, 8.0 * s), vec2(w, 26.0 * s));
        let p = ui.painter();
        let cell = w / 16.0;
        for i in 0..16 {
            let g = (q.screen_adjust(i as f32 / 15.0) * 255.0).round() as u8;
            let x = strip.left() + cell * i as f32;
            let r = Rect::from_min_max(pos2(x, strip.top()), pos2(x + cell, strip.bottom()));
            p.rect_filled(r, 0.0, Color32::from_gray(g));
        }
        p.text(
            pos2(strip.left(), strip.bottom() + 4.0 * s),
            Align2::LEFT_TOP,
            "Turn down until the two darkest steps just merge.",
            FontId::new(14.0 * s, FontFamily::Proportional),
            theme::TEXT_2,
        );
    }
}

/// Whether the game has any art to draw: the built-in strips or a frame of
/// the player's (System settings has no game to ask: any game's).
pub(super) fn has_art(view: &View) -> bool {
    view.has_bezel || !view.bezel_files.is_empty() || view.system.is_some()
}

/// What the Frame lighting row says where the window's surface cannot be copied from.
const LIGHT_UNAVAILABLE: &str = "Unavailable";

/// Why each Bezel row cannot do anything now (docs/bezels-reference.md, "Bezel settings"), in
/// the page's order: Frame, Edge glow, Frame lighting, Frame fit, Side
/// fill (the last two are on the Advanced page). A row that cannot stays in place, dimmed, with the reason for its
/// value and its stored setting kept; None: the row applies. Frame alone
/// decides whether art is drawn, so the rows that belong to the frame look
/// at it first.
pub(super) fn bezel_dims(st: &GameSettings, view: &View) -> [Option<&'static str>; 5] {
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

/// The Shape and frame section under the Screen rows (docs/bezels-reference.md, "Bezel
/// settings"): four rows, always there, always in this order. Screen shape, Frame (Off, Auto or
/// one of the player's frames that apply to the game, `view.bezel_files`), Edge glow and Frame
/// lighting; one that cannot apply is dimmed with its reason (`bezel_dims`). Frame fit and Side
/// fill are on the Advanced page (`frame_group`).
fn bezel_section(ui: &mut egui::Ui, focus: &mut Focus, nav_mode: bool, st: &mut GameSettings, view: &View) {
    use crate::bezel_frame::Lighting;
    group(ui, "SHAPE AND FRAME");
    let base = GameSettings::default();
    let mut adv = Adv {
        focus: &mut *focus,
        nav_mode,
        base: &base,
        value_w: 120.0 * theme::scale(ui.ctx()),
        widest: 0.0,
        dim: false,
        note: None,
    };
    let dims = bezel_dims(st, view);

    screen_shape_row(ui, &mut adv, st, view);

    // Frame: Off, Auto, then each frame; the value as an index into that
    // list. A file named by --bezel or a settings file that the list does
    // not have (it may not apply to this game) still shows as itself.
    let mut files = view.bezel_files.to_vec();
    if !st.bezel_frame.is_empty() && !files.contains(&st.bezel_frame) {
        files.push(st.bezel_frame.clone());
    }
    // What Auto is using: the frame loaded and drawn. The first of the list is only a
    // guess (it may be a file that cannot be a frame), so it is named while the lookup
    // still runs or the Frame row is Off, and otherwise nothing of the player's is in use.
    let auto = match (view.frame_name, view.bezel_files.first()) {
        (Some(f), _) => format!("Auto ({f})"),
        (None, Some(f)) if view.frame_loading || !st.bezel => format!("Auto ({f})"),
        (None, _) if view.has_bezel => "Auto (strips)".to_string(),
        (None, _) => "Auto".to_string(),
    };
    let names: Vec<String> = ["Off".to_string(), auto].into_iter().chain(files.iter().cloned()).collect();
    let mut at = match (st.bezel, files.iter().position(|f| *f == st.bezel_frame)) {
        (false, _) => 0,
        (true, Some(i)) => i + 2,
        (true, None) => 1,
    };
    let options: Vec<(usize, &str)> = names.iter().enumerate().map(|(i, n)| (i, n.as_str())).collect();
    let d = adv.differs(st, &["bezel", "bezel_frame"]);
    let help = if view.bezel_files.is_empty() {
        "Auto draws the cabinet's own strips beside a 4:3 picture in a wider window. Your frames go in the bezels \
         folder (docs/bezels.md)."
    } else {
        "Auto uses the first frame found for the game (yours, then a built-in one), else the strips. Or pick one: \
         your files from the bezels folder, then the built-in frames. Off draws no art."
    };
    if let Some(why) = dims[0] {
        adv.dim_row(ui, "Frame", why, help);
    } else if adv.choose(ui, "Frame", d, &mut at, &options, help, "") {
        st.bezel = at != 0;
        st.bezel_frame = if at >= 2 { files[at - 2].clone() } else { String::new() };
    }

    // Edge glow: today's spill and streaks, behind any frame.
    let d = adv.differs(st, &["edge_glow"]);
    let glows: Vec<(crate::surround::Glow, &str)> =
        crate::surround::Glow::ALL.iter().map(|g| (*g, g.label())).collect();
    adv.choose(
        ui,
        "Edge glow",
        d,
        &mut st.edge_glow,
        &glows,
        "The game's picture carried outwards as light behind any frame. Auto: what the frame itself asks for \
         (speed lines, a spill). The strips hide it beside a 4:3 picture.",
        "",
    );

    // The frame lit by the picture (docs/bezels-reference.md, "Bezel lighting"): Auto (the
    // frame's suggestion, else Subtle), or a level. Lights whatever Frame
    // draws, the strips included.
    let d = adv.differs(st, &["lighting"]);
    let help = "Lights the frame or strips from the picture. Auto: the frame's level, else Subtle. The strips cover a \
                4:3 picture's sides, hiding Edge glow there.";
    if let Some(why) = dims[2] {
        let help = if why == LIGHT_UNAVAILABLE {
            "The window's surface cannot be copied from here (this GPU or display does not allow it), and the lighting \
             reads the picture through a copy"
        } else {
            help
        };
        adv.dim_row(ui, "Frame lighting", why, help);
    } else {
        let auto = match view.light_hint {
            Some(l) => format!("Auto ({})", l.label()),
            None => format!("Auto ({})", Lighting::default().label()),
        };
        let mut levels: Vec<(Option<Lighting>, &str)> = vec![(None, auto.as_str())];
        levels.extend(Lighting::ALL.iter().map(|l| (Some(*l), l.label())));
        adv.choose(ui, "Frame lighting", d, &mut st.lighting, &levels, help, "");
    }
}

/// The Screen shape row: the shape of the game's picture, and so of its frame. The same row
/// (`wide`) is first on Settings, Display. A dim line says why what is drawn differs.
pub(super) fn screen_shape_row(ui: &mut egui::Ui, adv: &mut Adv, st: &mut GameSettings, view: &View) {
    use crate::settings::Aspect;
    let d = adv.differs(st, &["wide"]);
    adv.note = view.shape.note.map(|n| n.text());
    let shapes = [(Aspect::Four3, "4:3"), (Aspect::Wide169, "16:9"), (Aspect::Fit, "Fill the screen")];
    adv.choose(ui, "Screen shape", d, &mut st.aspect, &shapes, SHAPE_HELP, "");
}

/// The Screen shape row's help (also on Settings, Display).
pub(super) const SHAPE_HELP: &str = "The shape of the game's picture. The frame widens to fit it. Fill the screen \
    picks the shape at which picture and frame together fill this display.";

/// The Advanced page's Frame group: what a frame does for a picture shaped unlike its window,
/// and what fills a wide display's sides.
fn frame_group(ui: &mut egui::Ui, adv: &mut Adv, st: &mut GameSettings, view: &View) {
    use crate::bezel_frame::{Fill, Wide};
    group(ui, "FRAME");
    let dims = bezel_dims(st, view);
    // What a frame does for a picture shaped unlike its window.
    let d = adv.differs(st, &["bezel_wide"]);
    let help = "For a wider picture: Follow picture widens the frame, As made keeps its window, Plain \
                frame is generated.";
    if let Some(why) = dims[3] {
        adv.dim_row(ui, "Frame fit", why, help);
    } else {
        if st.bezel_wide == Wide::Follow && view.shape.no_spans {
            adv.note = Some("This frame is made for 4:3. Plain frame gives a wider picture.".to_string());
        }
        let wides: Vec<(Wide, &str)> = Wide::ALL.iter().map(|w| (*w, w.label())).collect();
        adv.choose(ui, "Frame fit", d, &mut st.bezel_wide, &wides, help, "");
    }

    // What fills the sides of an ultra-wide display (docs/bezels-reference.md, "Picture
    // shapes and ultra-wide displays"). Not judged by the window's shape: the
    // player may be about to go fullscreen.
    let d = adv.differs(st, &["bezel_fill"]);
    let help = "What fills a wide display's sides. Auto: the frame's choice, else Glow where a spill \
                is drawn, else Dark (also with no frame). Wings: its side art.";
    if let Some(why) = dims[4] {
        adv.dim_row(ui, "Side fill", why, help);
    } else {
        let auto = format!(
            "Auto ({})",
            view.fill_hint
                .unwrap_or(if st.edge_glow == crate::surround::Glow::On { Fill::Spill } else { Fill::Dark })
                .label()
        );
        let mut fills: Vec<(Option<Fill>, &str)> = vec![(None, auto.as_str())];
        let wings = view.has_wings || view.system.is_some();
        fills.extend(
            Fill::ALL
                .iter()
                .filter(|f| **f != Fill::Wings || wings || st.bezel_fill == Some(**f))
                .map(|f| (Some(*f), f.label())),
        );
        adv.choose(ui, "Side fill", d, &mut st.bezel_fill, &fills, help, "");
    }
}

/// The Compare row: a switch, and with it on the pad's left and right move
/// the divider. Returns whether it was switched and how far the pad moved
/// the divider.
fn compare_row(ui: &mut egui::Ui, focus: &mut Focus, rect: Rect, on: bool, can: bool) -> (bool, i32) {
    let s = theme::scale(ui.ctx());
    if !can {
        // No game picture to compare (the launcher): dimmed, and not a stop.
        let p = ui.painter();
        let radius = theme::ROW_RADIUS * s;
        p.rect_stroke(rect, radius, Stroke::new(1.0, Color32::from_white_alpha(24)), StrokeKind::Inside);
        let text = "Compare: start a game to compare";
        p.text(rect.center(), Align2::CENTER_CENTER, text, FontId::new(15.0 * s, theme::semibold()), theme::TEXT_DIM);
        return (false, 0);
    }
    let id = ui.make_persistent_id("compare-row");
    let r = ui.interact(rect, id, Sense::click());
    let (pad, accepted) = focus.stepper(ui, &r);
    let p = ui.painter().clone();
    let radius = theme::ROW_RADIUS * s;
    let font = FontId::new(16.0 * s, theme::bold());
    if on {
        p.rect_filled(rect, radius, theme::CYAN);
        p.text(rect.center(), Align2::CENTER_CENTER, "Compare", font.clone(), theme::INK);
        for (dir, side) in [(-1.0, rect.left() + 24.0 * s), (1.0, rect.right() - 24.0 * s)] {
            let c = pos2(side, rect.center().y);
            let tip = c + vec2(6.0 * dir, 0.0) * s;
            let back = c - vec2(4.0 * dir, 0.0) * s;
            p.add(Shape::convex_polygon(
                vec![tip, back + vec2(0.0, -7.0 * s), back + vec2(0.0, 7.0 * s)],
                theme::INK,
                Stroke::NONE,
            ));
        }
    } else {
        if r.hovered() {
            p.rect_filled(rect, radius, Color32::from_white_alpha(18));
        }
        p.rect_stroke(rect, radius, Stroke::new(1.0, Color32::from_white_alpha(51)), StrokeKind::Inside);
        p.text(rect.center(), Align2::CENTER_CENTER, "Compare", font, theme::TEXT);
    }
    if focus.is_on(id) {
        theme::focus_ring(&p, rect, s, theme::ROW_RADIUS);
    }
    (r.clicked() || accepted, if on { pad } else { 0 })
}

/// Room beside the widest value in the Advanced page's value column (design
/// points).
const VALUE_PAD: f32 = 6.0;

/// How wide `text` is as an Advanced row's value (pixels).
fn text_width(p: &egui::Painter, text: &str, s: f32) -> f32 {
    p.layout_no_wrap(text.to_string(), FontId::new(15.0 * s, theme::bold()), theme::CYAN_LIGHT).size().x
}

/// The Advanced page's rows as they are drawn: the focus, and the style's
/// values (a dot marks a row that differs).
pub(super) struct Adv<'a> {
    focus: &'a mut Focus,
    nav_mode: bool,
    base: &'a GameSettings,
    /// The value column's width (pixels): the widest value of the last
    /// frame, or a guess before there was one.
    value_w: f32,
    /// The widest value of any row this frame, any of its choices (pixels).
    widest: f32,
    /// The next row is dimmed: its value is the reason it does nothing, and
    /// it has no arrows (`dim_row`).
    dim: bool,
    /// A dim line under the next row's head, shown whether or not it is focused: what is
    /// drawn is not what the row says (`Adv::noted`).
    note: Option<String>,
}

impl Adv<'_> {
    /// One row: label, a dot if `changed`, "◀ value ▶". The focused row
    /// alone shows `help` (and the dim `cost` after it). Clicking a row
    /// focuses it; its arrows step it; A steps on.
    #[allow(clippy::too_many_arguments)]
    fn row(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        value: &str,
        can: (bool, bool),
        changed: bool,
        help: &str,
        cost: &str,
    ) -> Step {
        let s = theme::scale(ui.ctx());
        let dim = std::mem::take(&mut self.dim);
        let note = self.note.take();
        let id = ui.make_persistent_id(("adv-row", label));
        let open = self.focus.focused() == Some(id);
        let width = ui.available_width();
        let painter = ui.painter().clone();
        #[cfg(test)]
        ui.ctx().data_mut(|d| {
            d.get_temp_mut_or_default::<Vec<String>>(egui::Id::unique("adv-helps")).push(format!("{help} {cost}"))
        });
        let galley = open.then(|| {
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = width - 28.0 * s;
            let font = FontId::new(14.0 * s, FontFamily::Proportional);
            job.append(
                help,
                0.0,
                egui::TextFormat { font_id: font.clone(), color: theme::TEXT_2, ..Default::default() },
            );
            if !cost.is_empty() {
                job.append(
                    &format!(" {cost}"),
                    0.0,
                    egui::TextFormat { font_id: font, color: theme::TEXT_DIM, ..Default::default() },
                );
            }
            painter.layout_job(job)
        });
        let note = note.map(|n| {
            painter.layout(n, FontId::new(13.0 * s, FontFamily::Proportional), theme::TEXT_DIM, width - 28.0 * s)
        });
        let head = 46.0 * s;
        let note_h = note.as_ref().map_or(0.0, |g| g.size().y + 6.0 * s);
        let h = head + note_h + galley.as_ref().map_or(0.0, |g| g.size().y + 10.0 * s);
        let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
        let r = ui.interact(rect, id, Sense::click());
        let (pad, accepted) = self.focus.stepper(ui, &r);
        let radius = theme::ROW_RADIUS * s;
        let ring = self.focus.is_on(id);
        if open && !ring {
            painter.rect_filled(rect, radius, Color32::from_rgba_unmultiplied(34, 229, 255, 26));
            painter.rect_stroke(rect, radius, Stroke::new(2.0 * s, theme::CYAN), StrokeKind::Inside);
        } else if r.hovered() && !self.nav_mode && !open {
            painter.rect_filled(rect, radius, Color32::from_white_alpha(14));
        }
        let mid = rect.top() + head / 2.0;
        let btn = 30.0 * s;
        let right = Rect::from_center_size(pos2(rect.right() - 10.0 * s - btn / 2.0, mid), vec2(btn, btn));
        let label_font = FontId::new(15.0 * s, theme::semibold());
        // The value column is the widest value on the page, so the arrows
        // line up; narrower on a row whose label would reach it (down to the
        // row's own value), leaving a gap for the changed dot.
        let label_end = rect.left()
            + 14.0 * s
            + painter.layout_no_wrap(label.to_string(), label_font.clone(), theme::TEXT).size().x;
        let own_w = text_width(&painter, value, s) + VALUE_PAD * s;
        let value_w = self.value_w.min((right.left() - btn - label_end - 24.0 * s).max(own_w));
        self.widest = self.widest.max(text_width(&painter, value, s));
        let left = Rect::from_center_size(pos2(right.left() - value_w - btn / 2.0, mid), vec2(btn, btn));
        for (b, glyph, on) in [(left, "◀", can.0), (right, "▶", can.1)].into_iter().filter(|_| !dim) {
            painter.rect_filled(b, 9.0 * s, Color32::from_white_alpha(20));
            let c = if on { theme::TEXT } else { DIM.gamma_multiply(0.45) };
            painter.text(b.center(), Align2::CENTER_CENTER, glyph, FontId::new(13.0 * s, FontFamily::Proportional), c);
        }
        painter.text(
            pos2(left.right() + value_w / 2.0, mid),
            Align2::CENTER_CENTER,
            value,
            FontId::new(15.0 * s, theme::bold()),
            if dim { DIM } else { theme::CYAN_LIGHT },
        );
        painter.text(
            pos2(rect.left() + 14.0 * s, mid),
            Align2::LEFT_CENTER,
            label,
            label_font,
            if dim { DIM } else { theme::TEXT },
        );
        if changed {
            painter.circle_filled(pos2(left.left() - 12.0 * s, mid), 4.0 * s, theme::YELLOW);
        }
        if let Some(g) = note {
            painter.galley(pos2(rect.left() + 14.0 * s, rect.top() + head - 4.0 * s), g, theme::TEXT_DIM);
        }
        if let Some(g) = galley {
            painter.galley(pos2(rect.left() + 14.0 * s, rect.top() + head + note_h), g, theme::TEXT_2);
        }
        if ring {
            theme::focus_ring(&painter, rect, s, theme::ROW_RADIUS);
        }
        if r.clicked() {
            match r.interact_pointer_pos() {
                Some(at) if left.contains(at) => return Step::Dec,
                Some(at) if right.contains(at) => return Step::Inc,
                _ => self.focus.focus_to(id),
            }
        }
        if accepted {
            Step::Cycle
        } else if pad < 0 {
            Step::Dec
        } else if pad > 0 {
            Step::Inc
        } else {
            Step::None
        }
    }

    /// A row that cannot apply now: in its place, dimmed, no arrows, its
    /// value the reason (`why`); the focused row's help starts with it. What
    /// the setting holds is kept and does not change here.
    fn dim_row(&mut self, ui: &mut egui::Ui, label: &str, why: &str, help: &str) {
        self.dim = true;
        self.row(ui, label, why, (false, false), false, &format!("{why}. {help}"), "");
    }

    /// A row choosing `value` among `options` (`keys`: the settings it
    /// stands for, for the dot): whether it changed.
    #[allow(clippy::too_many_arguments)]
    fn choose<T: Copy + PartialEq>(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        changed: bool,
        value: &mut T,
        options: &[(T, &str)],
        help: &str,
        cost: &str,
    ) -> bool {
        let at = options.iter().position(|o| o.0 == *value);
        let n = options.len();
        let text = at.map_or("", |i| options[i].1);
        let can = at.map_or((false, false), |i| (i > 0, i + 1 < n));
        // The column is as wide as any choice, so stepping never changes it.
        let painter = ui.painter().clone();
        for o in options {
            self.widest = self.widest.max(text_width(&painter, o.1, theme::scale(ui.ctx())));
        }
        let to = match (self.row(ui, label, text, can, changed, help, cost), at) {
            (Step::Dec, Some(i)) if i > 0 => i - 1,
            (Step::Inc, Some(i)) if i + 1 < n => i + 1,
            (Step::Cycle, Some(i)) => (i + 1) % n,
            _ => return false,
        };
        *value = options[to].0;
        true
    }

    /// An off/on row (`off` and `on` are the words).
    #[allow(clippy::too_many_arguments)]
    fn toggle(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        changed: bool,
        value: &mut bool,
        words: (&str, &str),
        help: &str,
        cost: &str,
    ) -> bool {
        self.choose(ui, label, changed, value, &[(false, words.0), (true, words.1)], help, cost)
    }

    /// Whether any of `keys` differs from the style's value.
    fn differs(&self, s: &GameSettings, keys: &[&str]) -> bool {
        keys.iter().any(|k| s.get(k) != self.base.get(k))
    }
}

/// A heading above a group of rows.
fn group(ui: &mut egui::Ui, text: &str) {
    let s = theme::scale(ui.ctx());
    ui.add_space(10.0 * s);
    ui.horizontal(|ui| {
        ui.add_space(14.0 * s);
        ui.label(egui::RichText::new(text).font(FontId::new(13.0 * s, theme::semibold())).color(theme::TEXT_DIM));
    });
    ui.add_space(4.0 * s);
}

/// The strength rows' choices, with the one set by flag or file that isn't
/// among them.
fn with_current(list: &[(u8, &str)], now: u8) -> Vec<(u8, String)> {
    let mut out: Vec<(u8, String)> = list.iter().map(|(n, t)| (*n, t.to_string())).collect();
    if !out.iter().any(|o| o.0 == now) {
        out.push((now, format!("{now}%")));
    }
    out
}

/// The height the render resolutions are listed for when the picture's is
/// not known (no game running).
const RENDER_FALLBACK_HEIGHT: u32 = 1080;

/// The render resolution choices for a picture `height` lines high, the
/// most lines first: the screen's own, 75%, 67%, 50% and the board's
/// multiples that are smaller than the picture. With temporal smoothing,
/// whose upscaler draws no smaller than half, none under 50%.
pub(super) fn render_choices(height: u32, temporal: bool) -> Vec<gpu::RenderRes> {
    use gpu::RenderRes::{Board, Percent, Screen};
    let mut list = vec![Screen, Percent(75), Percent(67), Percent(50)];
    let line = model2::video::HEIGHT as u32;
    list.extend((1..=gpu::BOARD_MULTIPLES).filter(|k| line * *k as u32 <= height.saturating_sub(1)).map(Board));
    // The width does not change the lines (a 16:9 stand-in).
    let lines = |r: gpu::RenderRes| r.size(height * 16 / 9, height).1;
    list.retain(|r| !temporal || lines(*r) * 2 >= height);
    list.sort_by_key(|r| std::cmp::Reverse(lines(*r)));
    list
}

/// A render resolution's value as the row shows it. Its size, which does
/// not fit beside the label, starts the help line (`render_help`).
pub(super) fn render_label(r: gpu::RenderRes) -> String {
    match r {
        gpu::RenderRes::Screen => "Screen's".into(),
        gpu::RenderRes::Percent(n) => format!("{n}%"),
        gpu::RenderRes::Board(k) => format!("Board ×{k}"),
    }
}

/// The render resolution row's help and its second, dim line.
pub(super) fn render_help(r: gpu::RenderRes, screen: Option<(u32, u32)>, temporal: bool) -> (String, &'static str) {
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
fn advanced_rows(ui: &mut egui::Ui, adv: &mut Adv, s: &mut GameSettings, view: &View) {
    let temporal = s.temporal_on() && view.temporal_supported;
    // Render resolution: how many pixels the 3D is drawn with, then scaled
    // up. The player's, whatever the style (no dot).
    let screen = view.picture.map(|p| (p[2].round().max(1.0) as u32, p[3].round().max(1.0) as u32));
    let mut list: Vec<(gpu::RenderRes, String)> =
        render_choices(screen.map_or(RENDER_FALLBACK_HEIGHT, |p| p.1), temporal)
            .into_iter()
            .map(|r| (r, render_label(r)))
            .collect();
    if !list.iter().any(|o| o.0 == s.render) {
        list.push((s.render, render_label(s.render)));
    }
    let list: Vec<(gpu::RenderRes, &str)> = list.iter().map(|(r, t)| (*r, t.as_str())).collect();
    let (help, cost) = render_help(s.render, screen, temporal);
    adv.choose(ui, "Render resolution", false, &mut s.render, &list, &help, cost);
    if !temporal {
        let d = adv.differs(s, &["aa"]);
        adv.choose(
            ui,
            "Edge smoothing",
            d,
            &mut s.aa,
            &[(0, "Off"), (4, "4×"), (8, "8×")],
            "Softens jagged edges on polygons.",
            "Costs GPU memory.",
        );
    }
    if !s.geo_chip && view.temporal_supported {
        let d = adv.differs(s, &["temporal"]);
        let mut on = s.temporal;
        if adv.toggle(
            ui,
            "Temporal smoothing",
            d,
            &mut on,
            ("Off", "On"),
            "Blends frames to remove shimmer on fine detail, and takes the place of edge smoothing. Can look a \
             little soft.",
            "Costs GPU time.",
        ) {
            s.temporal = on;
            // Temporal smoothing draws no smaller than half.
            let height = screen.map_or(RENDER_FALLBACK_HEIGHT, |p| p.1);
            if on && s.render.size(height * 16 / 9, height).1 * 2 < height {
                s.render = gpu::RenderRes::Percent(50);
            }
        }
    }
    let d = adv.differs(s, &["shading"]);
    let note = lighting_note(s);
    let lighting = [(gpu::Shading::Flat, "Flat"), (gpu::Shading::Vertex, "Smooth"), (gpu::Shading::Pixel, "Per pixel")];
    adv.choose(
        ui,
        "Lighting",
        d,
        &mut s.shading,
        &lighting,
        "Flat is the board's own; smooth blends light across each polygon, and per pixel works it out for every \
         pixel.",
        note,
    );
    if view.temporal_supported {
        let d = adv.differs(s, &["bloom"]);
        let list = with_current(&BLOOM, s.bloom);
        let list: Vec<(u8, &str)> = list.iter().map(|(v, t)| (*v, t.as_str())).collect();
        adv.choose(ui, "Glow", d, &mut s.bloom, &list, BLOOM_HELP, "");
    }
    if !s.geo_chip {
        let d = adv.differs(s, &["smooth"]);
        adv.toggle(
            ui,
            "In-between frames",
            d,
            &mut s.smooth,
            ("Off", "On"),
            "Draws extra frames between the game's own for screens faster than 60 Hz. Motion only: the game is \
             unchanged.",
            "Shows each a frame later.",
        );
    }
    if s.aspect.wide() {
        let mut edges = s.hud_edges;
        if adv.choose(
            ui,
            "Wide screens",
            false,
            &mut edges,
            &[(true, "HUD at edges"), (false, "Centre HUD")],
            "Where the game's 4:3 score and timer go on a wide screen.",
            "",
        ) {
            s.hud_edges = edges;
        }
    }
    let d = adv.differs(s, &["pack"]);
    let pack_help = match (s.pack, view.pack) {
        (true, Some(text)) => text,
        _ => "Replacement textures from this game's texpack folder, if it has one.",
    };
    adv.toggle(ui, "Texture pack", d, &mut s.pack, ("None", "On"), pack_help, "");
    if let (Some(n), true) = (view.link, s.pack) {
        let d = adv.differs(s, &["link_pack"]);
        let mut list = crate::link::PackViews::choices(n);
        if !list.iter().any(|o| o.0 == s.link_pack) {
            list.push((s.link_pack, format!("Views {}", s.link_pack.name())));
        }
        let list: Vec<(crate::link::PackViews, &str)> = list.iter().map(|(v, t)| (*v, t.as_str())).collect();
        adv.choose(
            ui,
            "Pack in link play",
            d,
            &mut s.link_pack,
            &list,
            "Which of the split screen's views draw the texture pack. One view with it and one without shows the \
             game as it was drawn beside the pack, live; the machines and the link are the same either way.",
            "",
        );
    }
    let d = adv.differs(s, &["crt"]);
    let list = with_current(&CRT, s.crt);
    let list: Vec<(u8, &str)> = list.iter().map(|(v, t)| (*v, t.as_str())).collect();
    adv.choose(ui, "CRT", d, &mut s.crt, &list, CRT_HELP, "Looks best on a tall screen.");
    let d = adv.differs(s, &["look"]);
    adv.toggle(
        ui,
        "Comic look",
        d,
        &mut s.look,
        ("Off", "On"),
        "Ink outlines, flat bands of light and halftone dots. Uses the texture pack's look.txt when it has one.",
        "Needs smooth lighting for the bands.",
    );
    if let (true, Some(look)) = (s.look, view.look) {
        look_rows(ui, adv, s, look);
    }

    // More: the picture settings that don't fit above.
    group(ui, "MORE");
    let d = adv.differs(s, &["depth"]);
    adv.toggle(
        ui,
        "Depth buffer",
        d,
        &mut s.depth,
        ("Off", "On"),
        "Polygons that cross sort right. Off draws them in the game's order.",
        "",
    );
    if temporal {
        let d = adv.differs(s, &["stipple"]);
        adv.choose(
            ui,
            "See-through polygons",
            d,
            &mut s.stipple_keep,
            &[(false, "Even blend"), (true, "Checkerboard")],
            "How the games' checkerboard shadows and glass look with temporal smoothing: an even blend, or the \
             original pattern.",
            "",
        );
    }
    if s.shading != gpu::Shading::Flat {
        let d = adv.differs(s, &["crease"]);
        let game_crease = view.game.map_or(romset::Shading::DEFAULT.crease, |g| g.shading.crease);
        let mut list = vec![(gpu::CREASE_AUTO, format!("The game's ({game_crease}°)"))];
        list.extend(CREASES.iter().map(|c| (*c, format!("{c}°"))));
        if !list.iter().any(|o| o.0 == s.crease) {
            list.push((s.crease, if s.crease == 0 { "0° (none)".into() } else { format!("{}°", s.crease) }));
        }
        let list: Vec<(u8, &str)> = list.iter().map(|(v, t)| (*v, t.as_str())).collect();
        adv.choose(
            ui,
            "Crease angle",
            d,
            &mut s.crease,
            &list,
            "Faces meeting at a sharper angle than this keep a hard edge: boxes and limbs stay faceted, bodies \
             smooth.",
            "",
        );
    }
    if s.light_on() {
        let d = adv.differs(s, &["shading_fine"]);
        adv.toggle(
            ui,
            "Blend brightness levels",
            d,
            &mut s.shading_fine,
            ("Off", "On"),
            "No banding on large smooth surfaces. Off keeps the game's 64 levels.",
            "",
        );
        let d = adv.differs(s, &["shading_balance"]);
        adv.toggle(
            ui,
            "Brightness balance",
            d,
            &mut s.shading_balance,
            ("Off", "On"),
            "Each smooth surface as bright as the game's. Off, bumpy surfaces come out brighter.",
            "",
        );
    }
    if s.pack && !s.geo_chip {
        let d = adv.differs(s, &["materials"]);
        let help = match (s.materials, view.materials) {
            (true, Some(text)) => text,
            _ => "The pack's normal maps: bumps and grooves lit by the game's own lights.",
        };
        adv.toggle(ui, "Material maps", d, &mut s.materials, ("Off", "On"), help, "");
    }
    if s.materials_on() && !s.geo_chip {
        let d = adv.differs(s, &["materials_relief"]);
        let custom = custom_relief(s.materials_relief);
        let mut list: Vec<(gpu::Relief, &str)> =
            RELIEF.iter().filter_map(|(text, v)| gpu::Relief::parse(v).map(|r| (r, *text))).collect();
        if let Some(text) = &custom {
            list.push((s.materials_relief, text.as_str()));
        }
        adv.choose(
            ui,
            "Material relief",
            d,
            &mut s.materials_relief,
            &list,
            "How strongly the bumps shade, 2 by default. Faithful keeps the game's own lighting sum: subtler.",
            "",
        );
    }
    if s.pack {
        let d = adv.differs(s, &["tex_filter"]);
        let mut list: Vec<(model2::enhance::TexFilter, &str)> = crate::settings::tex_filters(view.max_anisotropy)
            .iter()
            .filter_map(|(label, v)| model2::enhance::TexFilter::parse(v).map(|f| (f, *label)))
            .collect();
        if !list.iter().any(|o| o.0 == s.tex_filter) {
            list.push((s.tex_filter, "Not on this GPU"));
        }
        adv.choose(
            ui,
            "Texture filtering",
            d,
            &mut s.tex_filter,
            &list,
            "Of the texture pack's images: mipmaps stop the shimmer at a distance, anisotropic filtering adds \
             sharpness.",
            "",
        );
    }
    frame_group(ui, adv, s, view);
}

/// The look's rows: each parameter as steps over its range; a change goes
/// into the settings' tuning (over the look file's value), live.
fn look_rows(ui: &mut egui::Ui, adv: &mut Adv, s: &mut GameSettings, look: &model2::look::Look) {
    use model2::look::{Kind, PARAMS, SPEED_LINES};
    group(ui, "LOOK");
    // Colours have no steps to choose between (`look.txt` sets them): their
    // grid would be endless and its list run the player out of memory.
    for p in PARAMS.iter().chain([&SPEED_LINES]).filter(|p| !p.label.is_empty() && !matches!(p.kind, Kind::Colour)) {
        let now = look.params.num(p.name);
        let text = |v: f32| match p.kind {
            Kind::Flag => (if v >= 0.5 { "On" } else { "Off" }).to_string(),
            Kind::Steps => {
                if v < 2.0 {
                    "Off".to_string()
                } else {
                    format!("{}", v as u32)
                }
            }
            _ if p.step >= 1.0 => format!("{v:.0}"),
            _ => format!("{v:.2}"),
        };
        // The grid of values, and the current one if it isn't on it.
        let step = if p.max >= 1000.0 { 1000.0 } else { p.step };
        let mut vals: Vec<f32> = match p.kind {
            Kind::Flag => vec![0.0, 1.0],
            Kind::Steps => std::iter::once(0.0).chain((2..=p.max as u32).map(|n| n as f32)).collect(),
            _ => (0..=((p.max - p.min) / step).round() as u32).map(|i| p.min + i as f32 * step).collect(),
        };
        let key = |v: f32| (v * 1000.0).round() as i64;
        if !vals.iter().any(|v| key(*v) == key(now)) {
            vals.push(now);
            vals.sort_by(|a, b| a.total_cmp(b));
        }
        let list: Vec<(i64, String)> = vals.iter().map(|v| (key(*v), text(*v))).collect();
        let list: Vec<(i64, &str)> = list.iter().map(|(k, t)| (*k, t.as_str())).collect();
        let mut cur = key(now);
        let changed = s.look_tuning.contains_key(p.name);
        if adv.choose(ui, p.label, changed, &mut cur, &list, p.help, "") {
            let v = cur as f32 / 1000.0;
            let value = match p.kind {
                Kind::Flag => (if v >= 0.5 { "on" } else { "off" }).to_string(),
                Kind::Steps => format!("{}", v as u32),
                _ => format!("{v}"),
            };
            s.look_tuning.insert(p.name.to_string(), value);
        }
    }
    let mut reset = false;
    if !s.look_tuning.is_empty()
        && adv.choose(
            ui,
            "Look tuning",
            true,
            &mut reset,
            &[(false, "Changed"), (true, "Reset")],
            "Go back to the look file's own values.",
            "",
        )
        && reset
    {
        s.look_tuning.clear();
    }
}

/// The Lighting row's dim note when the setting isn't doing what it says
/// (`shading_hint`'s cases that matter).
fn lighting_note(s: &GameSettings) -> &'static str {
    match shading_hint(s) {
        h if s.shading != gpu::Shading::Flat && (s.crease == 0 || s.geo_chip) => h,
        _ => "",
    }
}
