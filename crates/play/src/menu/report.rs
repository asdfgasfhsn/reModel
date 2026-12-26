//! Help > Report a problem (docs/play.md, "Reporting a problem"): what went
//! wrong, what goes in the report, the saved report with its next steps,
//! and the controller check. The files and the URL are `crate::report`'s,
//! the counters of the check `crate::inputcheck`'s; this is the pages.

use super::*;
use crate::inputcheck::{self, Act, Dev};
use crate::report::{self, Gather, Item, Redactor, KINDS};
use std::path::PathBuf;

/// Where the report is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    /// 1: what went wrong.
    #[default]
    Kind,
    /// 2: what goes in the report.
    Items,
    /// 3: saved, and where to next.
    Saved,
    /// The controller check.
    Check,
    /// An item's exact text.
    View,
}

#[derive(Default)]
pub(super) struct State {
    /// The item the focus was on in the last frame (none on Back and Save report).
    on_item: Option<usize>,
    pub step: Step,
    pub kind: usize,
    pub items: Vec<Item>,
    ticked: Vec<bool>,
    /// The ticks of items dropped to be read again (after the check, or
    /// Back), by item id; `enter_items` starts from them.
    kept: Vec<(&'static str, bool)>,
    /// What View shows: the heading, the text, and the step Back goes to.
    view: Option<(String, String, Step)>,
    saved: Option<Result<PathBuf, String>>,
    /// The page shows the web address (no browser opened, or asked for).
    show_url: bool,
    /// The system summary, for Copy summary.
    sys_text: String,
    /// The check's summary, kept when it was left, and ticked on request.
    check_text: Option<String>,
    add_check: bool,
    /// The check has been entered (its counters started).
    entered: bool,
    /// The check was opened from the Controls page, not from a report.
    from_controls: bool,
    kind_focus: Focus,
    items_focus: Focus,
    saved_focus: Focus,
    view_focus: Focus,
    check_focus: Focus,
}

/// The newest 300 lines of `text`, with a note if some were left out.
fn clip(text: &str) -> String {
    const MAX: usize = 300;
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() <= MAX {
        return text.to_string();
    }
    format!(
        "[{} earlier lines are in the file, not shown here]\n{}",
        lines.len() - MAX,
        lines[lines.len() - MAX..].join("\n")
    )
}

/// The game's settings as lines, each marked if the game has its own.
fn settings_text(settings: &GameSettings, inherit: Option<&Inherit>, game: Option<&'static romset::Game>) -> String {
    use crate::settings::Source;
    let mut s = String::new();
    for key in KEYS {
        let own = inherit.is_some_and(|i| i.is_own(key));
        // Where a value not the built-in one comes from (the scope's name).
        let from = inherit.map(|i| i.origin(key)).filter(|o| !matches!(o, Source::Default | Source::Game));
        let note = match from {
            _ if own => "   # this game's own".to_string(),
            Some(o) => format!("   # from {}", o.scope_name(game)),
            None => String::new(),
        };
        s.push_str(&format!("{key} = {}{note}\n", settings.get(key)));
    }
    s
}

fn steps(ui: &mut egui::Ui, n: usize) {
    let s = theme::scale(ui.ctx());
    ui.horizontal(|ui| {
        ui.add_space(20.0 * s);
        ui.label(
            egui::RichText::new(format!("STEP {n} OF 3"))
                .font(FontId::new(12.0 * s, theme::semibold()))
                .color(theme::CYAN_LIGHT),
        );
        let (rect, _) = ui.allocate_exact_size(vec2(60.0 * s, 12.0 * s), Sense::hover());
        for k in 0..3 {
            let r = Rect::from_min_size(
                pos2(rect.left() + k as f32 * 20.0 * s, rect.center().y - 2.0 * s),
                vec2(16.0 * s, 4.0 * s),
            );
            let c = if k < n { theme::CYAN } else { Color32::from_white_alpha(40) };
            ui.painter().rect_filled(r, 2.0 * s, c);
        }
    });
}

fn lead(ui: &mut egui::Ui, text: &str) {
    let s = theme::scale(ui.ctx());
    ui.add_space(4.0 * s);
    ui.horizontal(|ui| {
        ui.add_space(20.0 * s);
        ui.add(
            egui::Label::new(
                egui::RichText::new(text).font(FontId::new(14.0 * s, FontFamily::Proportional)).color(theme::TEXT_DIM),
            )
            .wrap(),
        );
    });
    ui.add_space(6.0 * s);
}

/// A switch drawn in `rect`.
fn switch(p: &egui::Painter, rect: Rect, on: bool, enabled: bool) {
    let s = rect.height() / 20.0;
    // Always in the report: on, but dimmed (it can't be turned off).
    let fill = if !enabled && on {
        theme::CYAN.gamma_multiply(0.45)
    } else if !enabled {
        Color32::from_white_alpha(14)
    } else if on {
        theme::CYAN
    } else {
        Color32::from_white_alpha(40)
    };
    p.rect_filled(rect, theme::ROW_RADIUS * s, fill);
    let knob = if on { rect.right() - 10.0 * s } else { rect.left() + 10.0 * s };
    let c = if on { theme::INK } else { theme::TEXT_DIM };
    let knob = Rect::from_center_size(pos2(knob, rect.center().y), vec2(14.0 * s, 14.0 * s));
    p.rect_filled(knob, 2.0 * s, c);
}

/// A section's text with `~` marked, for the View pages.
fn view_job(text: &str, s: f32, width: f32) -> egui::text::LayoutJob {
    let font = FontId::new(12.0 * s, FontFamily::Monospace);
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = width;
    job.wrap.break_anywhere = true;
    let mut rest = text;
    while !rest.is_empty() {
        let at = rest.find('~').unwrap_or(rest.len());
        if at > 0 {
            job.append(&rest[..at], 0.0, egui::TextFormat::simple(font.clone(), theme::TEXT_2));
        }
        if at < rest.len() {
            let mut fmt = egui::TextFormat::simple(font.clone(), theme::CYAN);
            fmt.background = Color32::from_rgba_unmultiplied(34, 229, 255, 50);
            job.append("~", 0.0, fmt);
            rest = &rest[at + 1..];
        } else {
            break;
        }
    }
    job
}

impl State {
    #[cfg(test)]
    pub(super) fn on_item(&self) -> Option<usize> {
        self.on_item
    }

    /// Drop the items so they are read again, remembering their ticks.
    fn forget_items(&mut self) {
        self.kept = self.items.iter().map(|i| i.id).zip(self.ticked.iter().copied()).collect();
        self.items.clear();
    }

    /// The ticks to start the next reading from: the items' own, else the
    /// ones kept when they were dropped.
    fn old_ticks(&mut self) -> Vec<(&'static str, bool)> {
        if self.items.is_empty() {
            return std::mem::take(&mut self.kept);
        }
        self.items.iter().map(|i| i.id).zip(self.ticked.iter().copied()).collect()
    }
}

impl Menu {
    /// The controller check is on screen: the player feeds its counters, and
    /// the keys and buttons are the check's, not the menu's.
    pub fn checking(&self) -> bool {
        self.open && self.page == Page::Report && self.report.step == Step::Check
    }

    /// The report's pages are on screen.
    pub fn reporting(&self) -> bool {
        self.open && self.page == Page::Report
    }

    /// The controller check from the Controls page: Done comes back to it.
    pub(super) fn open_check(&mut self) {
        self.go_to(Page::Report);
        self.report.from_controls = true;
        self.start_check();
    }

    /// Done on the check (Esc, B): back to the report.
    pub fn check_back(&mut self) {
        self.leave_check();
    }

    fn leave_check(&mut self) {
        let text = inputcheck::with(|l| {
            l.on = false;
            (!l.devices.is_empty() || l.acts.iter().any(|a| a.presses > 0)).then(|| l.summary(""))
        });
        if text.is_some() {
            self.report.check_text = text;
        }
        self.report.entered = false;
        self.report.check_focus = Focus::default();
        if std::mem::take(&mut self.report.from_controls) {
            // (The settings screen's Controls opens it too.)
            self.from_pages = false;
            self.page = Page::Pages;
            return;
        }
        self.report.step = Step::Items;
        self.forget_items();
    }

    fn forget_items(&mut self) {
        self.report.forget_items();
    }

    fn start_check(&mut self) {
        self.report.step = Step::Check;
        self.report.entered = false;
        self.report.check_focus = Focus::default();
    }

    /// Read the files for step 2 (keeping the ticks of those already there).
    fn enter_items(&mut self, settings: &GameSettings, view: &View) {
        let data = crate::settings::data_dir();
        let game = if self.system { None } else { view.game.map(|g| (g.id, g.title)) };
        let (picture, sound, speed) = summary(settings, view.game);
        let how = if game.is_some() { format!("picture {picture}, {sound}, speed {speed}") } else { String::new() };
        let redact = Redactor::current();
        let system = report::system_text(game, &how);
        let check = self
            .report
            .check_text
            .as_ref()
            .map(|t| t.replacen("game: \n", &format!("game: {}\n", game.map_or("none", |g| g.0)), 1));
        let played = report::facts().played.clone().filter(|p| game.is_some_and(|g| g.0 == p.game));
        let g = Gather {
            pacing: played.as_ref().map(|p| p.pacing.clone()),
            net: played.as_ref().and_then(|p| p.net.clone()),
            frame: played.and_then(|p| p.frame),
            data: &data,
            game,
            kind: self.report.kind,
            settings: game.map(|_| settings_text(settings, view.inherit, view.game)),
            check,
            system,
        };
        let items = report::gather(&g, &redact);
        let old = self.report.old_ticks();
        self.report.ticked = items
            .iter()
            .map(|i| {
                let was = old.iter().find(|(id, _)| *id == i.id).map(|o| o.1);
                match (i.id, was) {
                    ("ctl", _) if self.report.add_check && i.present => true,
                    (_, Some(t)) => t && i.present,
                    _ => i.on,
                }
            })
            .collect();
        self.report.sys_text = items.iter().find(|i| i.id == "sys").map(|i| i.view.clone()).unwrap_or_default();
        self.report.items = items;
        self.report.step = Step::Items;
    }

    /// The report's pages.
    pub(super) fn report_page(
        &mut self,
        ctx: &egui::Context,
        settings: &GameSettings,
        view: &View,
        navs: &[Nav],
        actions: &mut Vec<Action>,
    ) {
        let _ = actions;
        match self.report.step {
            Step::Kind => self.kind_step(ctx, view, navs),
            Step::Items => {
                if self.report.items.is_empty() {
                    self.enter_items(settings, view);
                }
                self.items_step(ctx, view, navs)
            }
            Step::View => self.view_step(ctx, view, navs),
            Step::Saved => self.saved_step(ctx, view, navs),
            Step::Check => self.check_step(ctx, view, navs),
        }
    }

    fn spec<'a>(&self, view: &View<'a>, heading: &'a str, extra_h: f32) -> PanelSpec<'a> {
        let _ = view;
        PanelSpec { game: "Help · Report a problem", heading, back: true, extra_h }
    }

    /// The button hints: `a` for A (none if empty), `b` for B and `x` for X.
    fn hints(&self, a: &'static str, b: &'static str, x: Option<&'static str>) -> Vec<(Chip<'static>, &'static str)> {
        let pad = self.pad_used;
        let a = (!a.is_empty()).then_some((if pad { Chip::A } else { Chip::Key("Enter") }, a));
        let x = x.map(|x| (if pad { Chip::X } else { Chip::Key("Del") }, x));
        let b = (if pad { Chip::B } else { Chip::Key("Esc") }, b);
        a.into_iter().chain(x).chain([b]).collect()
    }

    /// Step 1: what went wrong.
    fn kind_step(&mut self, ctx: &egui::Context, view: &View, navs: &[Nav]) {
        let mut focus = std::mem::take(&mut self.report.kind_focus);
        focus.show = self.pad_used || self.keys_used;
        let mut back = focus.begin(navs).contains(&Nav::Back);
        let s = theme::scale(ctx);
        let hints = self.hints("Choose", "Back", None);
        let spec = self.spec(view, "What went wrong?", 66.0);
        let mut kind = self.report.kind;
        let mut next = false;
        let hint_text = if kind == 4 { "Next: check the controllers" } else { "Next: what goes in the report" };
        back |= side_panel(ctx, &spec, &hints, |ui, reg| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(reg.body.shrink2(vec2(12.0 * s, 0.0))), |ui| {
                focus.scroll_area("report-kind").show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0 * s;
                    ui.add_space(8.0 * s);
                    steps(ui, 1);
                    lead(
                        ui,
                        "Pick the closest. It sets which files are suggested next and fills in \"What kind of \
                         problem\" on GitHub.",
                    );
                    for (i, k) in KINDS.iter().enumerate() {
                        let id = ui.make_persistent_id(("report-kind", i));
                        let r = theme::menu_row2_inset(ui, id, k.label, k.sub, focus.is_on(id), 36.0);
                        let c = pos2(r.rect.right() - 26.0 * s, r.rect.center().y);
                        let p = ui.painter();
                        let mark = Rect::from_center_size(c, vec2(16.0 * s, 16.0 * s));
                        let colour = if kind == i { theme::CYAN } else { theme::TEXT_DIM };
                        p.rect_stroke(mark, 2.0 * s, Stroke::new(2.0, colour), egui::StrokeKind::Inside);
                        if kind == i {
                            p.rect_filled(mark.shrink(4.0 * s), 2.0 * s, theme::CYAN);
                        }
                        if focus.register(ui, &r) {
                            kind = i;
                        }
                    }
                });
            });
            let foot = reg.extra;
            ui.painter().hline(foot.x_range(), foot.top(), Stroke::new(1.0, Color32::from_white_alpha(20)));
            let (pad, h) = (20.0 * s, 44.0 * s);
            let r = Rect::from_min_size(
                pos2(foot.left() + pad, foot.center().y - h / 2.0),
                vec2(foot.width() - 2.0 * pad, h),
            );
            if pill(ui, &mut focus, r, hint_text, Some(theme::BLUE), true) {
                next = true;
            }
            false
        });
        focus.end();
        self.report.kind_focus = focus;
        self.report.kind = kind;
        if next {
            self.report.add_check = false;
            if kind == 4 {
                self.start_check();
            } else {
                self.report.items.clear();
                self.report.kept.clear();
                self.report.step = Step::Items;
            }
        } else if back {
            self.back_to_pause();
        }
    }

    /// Step 2: what goes in the report.
    fn items_step(&mut self, ctx: &egui::Context, view: &View, navs: &[Nav]) {
        let mut focus = std::mem::take(&mut self.report.items_focus);
        focus.show = self.pad_used || self.keys_used;
        let rest = focus.begin(navs);
        let mut back = rest.contains(&Nav::Back);
        let want_view = rest.contains(&Nav::Saves);
        let s = theme::scale(ctx);
        // What A and X do where the focus is (as of the last frame).
        let hints = match self.report.on_item.and_then(|i| self.report.items.get(i)) {
            Some(it) if !it.present => self.hints("Run", "Back", None),
            Some(it) => self.hints(if it.optional { "Tick or untick" } else { "" }, "Back", Some("View")),
            None => self.hints("Select", "Back", None),
        };
        let mut on_item = None;
        let title = KINDS[self.report.kind].label;
        let spec = PanelSpec {
            game: "Help · Report a problem",
            heading: "What goes in the report",
            back: true,
            extra_h: 118.0,
        };
        let _ = (view, title);
        let n = self.report.items.len();
        let mut tick: Option<usize> = None;
        let mut open: Option<usize> = None;
        let mut save = false;
        let mut run_check = false;
        let total: usize = self
            .report
            .items
            .iter()
            .zip(&self.report.ticked)
            .filter(|(i, t)| **t && i.present)
            .map(|(i, _)| i.size)
            .sum();
        let items = &self.report.items;
        let ticked = &self.report.ticked;
        back |= side_panel(ctx, &spec, &hints, |ui, reg| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(reg.body.shrink2(vec2(12.0 * s, 0.0))), |ui| {
                focus.scroll_area("report-items").show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0 * s;
                    ui.add_space(8.0 * s);
                    steps(ui, 2);
                    ui.add_space(6.0 * s);
                    for (i, it) in items.iter().enumerate() {
                        let id = ui.make_persistent_id(("report-item", it.id));
                        let on = ticked[i];
                        // The check not yet run can be started from its row.
                        let can = it.present || it.id == "ctl";
                        let sub = if it.present { format!("{} · {}", human(it.size), it.sub) } else { it.sub.clone() };
                        let r = ui
                            .add_enabled_ui(can, |ui| {
                                theme::menu_row2_inset(ui, id, &it.name, &sub, focus.is_on(id), 96.0)
                            })
                            .inner;
                        let rect = r.rect;
                        let sw = Rect::from_center_size(
                            pos2(rect.right() - 36.0 * s, rect.center().y),
                            vec2(40.0 * s, 20.0 * s),
                        );
                        let p = ui.painter().clone();
                        if it.present {
                            switch(&p, sw, on, it.optional);
                            let vr = Rect::from_center_size(
                                pos2(rect.right() - 82.0 * s, rect.center().y),
                                vec2(40.0 * s, 28.0 * s),
                            );
                            let vresp = ui.interact(vr, ui.make_persistent_id(("report-view", it.id)), Sense::click());
                            let col = if vresp.hovered() { theme::CYAN_LIGHT } else { theme::CYAN };
                            p.text(
                                vr.center(),
                                Align2::CENTER_CENTER,
                                "View",
                                FontId::new(14.0 * s, theme::semibold()),
                                col,
                            );
                            if vresp.clicked() {
                                open = Some(i);
                            }
                        } else {
                            let t = if it.id == "ctl" { "Run" } else { "none" };
                            p.text(
                                pos2(rect.right() - 20.0 * s, rect.center().y),
                                Align2::RIGHT_CENTER,
                                t,
                                FontId::new(13.0 * s, theme::semibold()),
                                if it.id == "ctl" { theme::CYAN } else { theme::TEXT_DIM },
                            );
                        }
                        let focused = focus.focused() == Some(id);
                        if focused {
                            on_item = Some(i);
                        }
                        if focus.register(ui, &r) {
                            if !it.present && it.id == "ctl" {
                                run_check = true;
                            } else if it.optional && it.present {
                                tick = Some(i);
                            }
                        }
                        if want_view && focused && it.present {
                            open = Some(i);
                        }
                    }
                });
            });
            let foot = reg.extra;
            ui.painter().hline(foot.x_range(), foot.top(), Stroke::new(1.0, Color32::from_white_alpha(20)));
            let pad = 20.0 * s;
            let text = format!(
                "Nothing is sent. The report is saved as a file you attach yourself. About {} before zipping.",
                human(total)
            );
            let galley = ui.painter().layout(
                text,
                FontId::new(13.0 * s, FontFamily::Proportional),
                theme::TEXT_DIM,
                foot.width() - 2.0 * pad,
            );
            ui.painter().galley(pos2(foot.left() + pad, foot.top() + 8.0 * s), galley, theme::TEXT_DIM);
            let h = 40.0 * s;
            let top = foot.bottom() - h - 10.0 * s;
            let back_w = 90.0 * s;
            let gap = 8.0 * s;
            let r1 = Rect::from_min_size(pos2(foot.left() + pad, top), vec2(back_w, h));
            let r2 = Rect::from_min_size(pos2(r1.right() + gap, top), vec2(foot.right() - pad - r1.right() - gap, h));
            if pill(ui, &mut focus, r1, "Back", None, true) {
                back = true;
            }
            if pill(ui, &mut focus, r2, "Save report", Some(theme::BLUE), true) {
                save = true;
            }
            false
        });
        focus.end();
        self.report.items_focus = focus;
        if self.report.on_item != on_item {
            self.report.on_item = on_item;
            ctx.request_repaint();
        }
        let _ = n;
        if let Some(i) = tick {
            self.report.ticked[i] = !self.report.ticked[i];
        }
        if let Some(i) = open {
            let it = &self.report.items[i];
            let text = if it.binary_view() { it.view.clone() } else { clip(&it.view) };
            let note = match (it.binary_view(), it.changed) {
                (true, _) => "Not changed: a dump is binary".to_string(),
                (_, 0) => "Nothing needed removing".to_string(),
                (_, 1) => "1 place had the home folder or user name replaced by ~".to_string(),
                (_, n) => format!("{n} places had the home folder or user name replaced by ~"),
            };
            self.report.view = Some((format!("{}\n{note}", it.name), text, Step::Items));
            self.report.view_focus = Focus::default();
            self.report.step = Step::View;
        } else if run_check {
            self.start_check();
        } else if save {
            self.save_report(view);
        } else if back {
            self.forget_items();
            self.report.step = Step::Kind;
        }
    }

    fn save_report(&mut self, view: &View) {
        let data = crate::settings::data_dir();
        let game = if self.system { None } else { view.game.map(|g| g.id) };
        let result = report::save(&data, game, &self.report.items, &self.report.ticked);
        match &result {
            Ok(p) => println!("report        saved {}", Redactor::current().apply(&p.display().to_string())),
            Err(e) => self.error(format!("Could not save the report: {e}")),
        }
        self.report.saved = Some(result);
        self.report.show_url = false;
        self.report.saved_focus = Focus::default();
        self.report.step = Step::Saved;
    }

    /// One item's (or the check's) exact text.
    fn view_step(&mut self, ctx: &egui::Context, view: &View, navs: &[Nav]) {
        let mut focus = std::mem::take(&mut self.report.view_focus);
        focus.show = self.pad_used || self.keys_used;
        let mut back = focus.begin(navs).contains(&Nav::Back);
        let s = theme::scale(ctx);
        let hints = self.hints("Close", "Close", None);
        let Some((name, text, to)) = self.report.view.clone() else {
            self.report.step = Step::Items;
            return;
        };
        let spec =
            PanelSpec { game: "Help · Report a problem", heading: "Exactly this text", back: true, extra_h: 56.0 };
        let _ = view;
        back |= side_panel(ctx, &spec, &hints, |ui, reg| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(reg.body.shrink2(vec2(16.0 * s, 0.0))), |ui| {
                ui.add_space(8.0 * s);
                let (file, note) = name.split_once('\n').unwrap_or((&name, ""));
                ui.label(
                    egui::RichText::new(file).font(FontId::new(15.0 * s, theme::semibold())).color(theme::CYAN_LIGHT),
                );
                ui.label(
                    egui::RichText::new(note)
                        .font(FontId::new(12.5 * s, FontFamily::Proportional))
                        .color(theme::TEXT_DIM),
                );
                ui.add_space(4.0 * s);
                egui::ScrollArea::vertical().id_salt("report-view-text").auto_shrink([false, false]).show(ui, |ui| {
                    let w = ui.available_width();
                    ui.add(egui::Label::new(view_job(&text, s, w)));
                });
            });
            let foot = reg.extra;
            ui.painter().hline(foot.x_range(), foot.top(), Stroke::new(1.0, Color32::from_white_alpha(20)));
            let (pad, h) = (20.0 * s, 40.0 * s);
            let r = Rect::from_min_size(
                pos2(foot.left() + pad, foot.center().y - h / 2.0),
                vec2(foot.width() - 2.0 * pad, h),
            );
            if pill(ui, &mut focus, r, "Close", Some(theme::BLUE), true) {
                back = true;
            }
            false
        });
        focus.end();
        self.report.view_focus = focus;
        if back {
            self.report.view = None;
            self.report.step = to;
        }
    }

    /// Step 3: saved, and what to do next.
    fn saved_step(&mut self, ctx: &egui::Context, view: &View, navs: &[Nav]) {
        let mut focus = std::mem::take(&mut self.report.saved_focus);
        focus.show = self.pad_used || self.keys_used;
        let mut back = focus.begin(navs).contains(&Nav::Back);
        let s = theme::scale(ctx);
        let hints = self.hints("Choose", "Done", None);
        let spec = PanelSpec { game: "Help · Report a problem", heading: "Report saved", back: true, extra_h: 78.0 };
        let game = if self.system { None } else { view.game.map(|g| g.id) };
        let kind = self.report.kind;
        let redact = Redactor::current();
        let saved = self.report.saved.clone();
        let show_url = self.report.show_url;
        let (mut gh, mut show, mut copy, mut url) = (false, false, false, false);
        let started = report::started(&report::facts().clone()).0;
        back |= side_panel(ctx, &spec, &hints, |ui, reg| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(reg.body.shrink2(vec2(12.0 * s, 0.0))), |ui| {
                focus.scroll_area("report-saved").show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0 * s;
                    ui.add_space(8.0 * s);
                    steps(ui, 3);
                    ui.add_space(8.0 * s);
                    let (text, colour) = match &saved {
                        Some(Ok(p)) => {
                            let size = std::fs::metadata(p).map_or(0, |m| m.len() as usize);
                            (format!("{} ({})", redact.apply(&p.display().to_string()), human(size)), theme::TEXT)
                        }
                        Some(Err(e)) => (e.clone(), theme::RED),
                        None => (String::new(), theme::TEXT),
                    };
                    ui.horizontal(|ui| {
                        ui.add_space(20.0 * s);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(text).font(FontId::new(14.0 * s, FontFamily::Monospace)).color(colour),
                            )
                            .wrap(),
                        );
                    });
                    ui.add_space(8.0 * s);
                    let ok = matches!(saved, Some(Ok(_)));
                    let hw = report::facts().hardware();
                    let filled = format!(
                        "The GitHub form starts with: version {}, kind \"{}\", game {}, system {}, graphics card{}, started \"{started}\".",
                        remodel_version::VERSION,
                        KINDS[kind].form,
                        game.unwrap_or("none"),
                        report::os_option(),
                        if hw.is_empty() { "" } else { " and driver" },
                    );
                    lead(ui, &filled);
                    if focus.menu_row2(ui, "gh", "Open GitHub issue", "Opens the browser.") {
                        gh = true;
                    }
                    if ok && focus.menu_row2(ui, "show", "Show the file", "Opens the reports folder.") {
                        show = true;
                    }
                    if focus.menu_row2(ui, "copy", "Copy summary", "The system summary, as text to paste.") {
                        copy = true;
                    }
                    if focus.menu_row2(
                        ui,
                        "url",
                        if show_url { "Hide the web address" } else { "Show the web address" },
                        "For a phone, or if no browser opens.",
                    ) {
                        url = true;
                    }
                    if show_url {
                        ui.add_space(6.0 * s);
                        ui.horizontal(|ui| {
                            ui.add_space(20.0 * s);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(
                                        "On a phone or another computer, go to\n\ngithub.com/asdfgasfhsn/reModel/issues/new\n\n\
                                         It opens a blank bug report. Write what happened, and add the file from a \
                                         computer.",
                                    )
                                    .font(FontId::new(14.0 * s, FontFamily::Proportional))
                                    .color(theme::TEXT_2),
                                )
                                .wrap(),
                            );
                        });
                    }
                });
            });
            let foot = reg.extra;
            ui.painter().hline(foot.x_range(), foot.top(), Stroke::new(1.0, Color32::from_white_alpha(20)));
            let galley = ui.painter().layout(
                "On GitHub, describe what happened and drag the file into Logs. The form is not filled with log text."
                    .to_string(),
                FontId::new(13.0 * s, FontFamily::Proportional),
                theme::TEXT_DIM,
                foot.width() - 40.0 * s,
            );
            ui.painter().galley(pos2(foot.left() + 20.0 * s, foot.top() + 10.0 * s), galley, theme::TEXT_DIM);
            false
        });
        focus.end();
        self.report.saved_focus = focus;
        if gh {
            let u = report::issue_url_for(kind, game);
            match report::open_url(&u) {
                Ok(()) => self.notify("Opened the bug report in your browser"),
                Err(e) => {
                    println!("report        no browser: {e}");
                    self.report.show_url = true;
                    self.warn("No browser could be opened here: the web address is shown");
                }
            }
        }
        if show {
            if let Some(Ok(p)) = &self.report.saved {
                if let Err(e) = report::show_file(p) {
                    self.warn(format!("The folder could not be opened: {e}"));
                }
            }
        }
        if copy {
            ctx.copy_text(self.report.sys_text.clone());
            self.notify("System summary copied");
        }
        if url {
            self.report.show_url = !self.report.show_url;
        }
        if back {
            self.back_to_pause();
        }
    }

    /// The controller check.
    fn check_step(&mut self, ctx: &egui::Context, view: &View, navs: &[Nav]) {
        let _ = view;
        if !self.report.entered {
            self.report.entered = true;
            inputcheck::with(|l| {
                l.on = true;
                l.frame = inputcheck::FRAME;
                l.clear();
            });
        }
        let mut focus = std::mem::take(&mut self.report.check_focus);
        focus.show = false;
        // Every key and button is the check's: only Back leaves.
        let _ = focus.begin(&[]);
        let mut back = navs.contains(&Nav::Back);
        let s = theme::scale(ctx);
        let hints = if self.pad_used { vec![(Chip::B, "Done")] } else { vec![(Chip::Key("Esc"), "Done")] };
        let spec =
            PanelSpec { game: "Report · Controller check", heading: "Controller check", back: true, extra_h: 102.0 };
        let (acts, devs, dups, summary) =
            inputcheck::with(|l| (l.acts.clone(), l.devices.clone(), l.duplicates(), l.summary("")));
        ctx.request_repaint_after(Duration::from_millis(60));
        let (mut clear, mut raw, mut add, mut done) = (false, false, false, false);
        let from_controls = self.report.from_controls;
        back |= side_panel(ctx, &spec, &hints, |ui, reg| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(reg.body.shrink2(vec2(12.0 * s, 0.0))), |ui| {
                egui::ScrollArea::vertical().id_salt("report-check").auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0 * s;
                    ui.add_space(8.0 * s);
                    lead(ui, "Press each button a few times, quick taps and firm presses.");
                    if acts.is_empty() {
                        lead(ui, "No game is running: only the devices below are counted.");
                    }
                    for a in &acts {
                        act_row(ui, a, s);
                    }
                    section(ui, "Devices", s);
                    if devs.is_empty() {
                        lead(ui, "Nothing yet: press a button or move a stick.");
                    }
                    for d in &devs {
                        dev_row(ui, d, s);
                    }
                    for d in &dups {
                        warn_row(ui, d, s);
                    }
                    lead(
                        ui,
                        "A press shorter than one game frame (17 ms) can fall between two reads of the inputs, so \
                         it may never reach the game: it is counted as too short.",
                    );
                });
            });
            let foot = reg.extra;
            ui.painter().hline(foot.x_range(), foot.top(), Stroke::new(1.0, Color32::from_white_alpha(20)));
            let (pad, gap, h) = (16.0 * s, 8.0 * s, 38.0 * s);
            let w = (foot.width() - 2.0 * pad - gap) / 2.0;
            let at = |col: f32, row: f32| {
                Rect::from_min_size(
                    pos2(foot.left() + pad + col * (w + gap), foot.top() + 10.0 * s + row * (h + gap)),
                    vec2(w, h),
                )
            };
            if pill_sized(ui, &mut focus, at(0.0, 0.0), "Clear counters", Some(theme::RAISED), true, 14.0) {
                clear = true;
            }
            if pill_sized(ui, &mut focus, at(1.0, 0.0), "Raw events", Some(theme::RAISED), true, 14.0) {
                raw = true;
            }
            if pill_sized(ui, &mut focus, at(0.0, 1.0), "Add to report", Some(theme::BLUE), !from_controls, 14.0) {
                add = true;
            }
            if pill_sized(ui, &mut focus, at(1.0, 1.0), "Done", None, true, 14.0) {
                done = true;
            }
            false
        });
        focus.end();
        self.report.check_focus = focus;
        if clear {
            inputcheck::with(|l| l.clear());
        }
        if raw {
            self.report.view = Some(("Raw device events".into(), summary, Step::Check));
            self.report.view_focus = Focus::default();
            // The counters keep running behind the text; Close comes back.
            self.report.step = Step::View;
        } else if add {
            self.report.add_check = true;
            self.leave_check();
        } else if done || back {
            self.leave_check();
        }
    }
}

impl Item {
    /// The item's view is a note, not its text (binary files).
    fn binary_view(&self) -> bool {
        self.id == "dump"
    }
}

fn human(n: usize) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 10 << 20 {
        format!("{} KB", n.div_ceil(1024))
    } else {
        format!("{:.1} MB", n as f64 / (1 << 20) as f64)
    }
}

fn section(ui: &mut egui::Ui, text: &str, s: f32) {
    ui.add_space(6.0 * s);
    ui.horizontal(|ui| {
        ui.add_space(20.0 * s);
        ui.label(
            egui::RichText::new(text.to_uppercase())
                .font(FontId::new(13.0 * s, theme::semibold()))
                .color(theme::TEXT_DIM),
        );
    });
}

fn act_row(ui: &mut egui::Ui, a: &Act, s: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0 * s), Sense::hover());
    let p = ui.painter();
    let lit = a.down.is_some();
    p.rect_filled(
        rect,
        theme::ROW_RADIUS * s,
        if lit { Color32::from_rgba_unmultiplied(34, 229, 255, 40) } else { theme::RAISED },
    );
    if lit {
        p.rect_stroke(rect, theme::ROW_RADIUS * s, Stroke::new(1.0, theme::CYAN), egui::StrokeKind::Inside);
    }
    p.text(
        rect.left_top() + vec2(16.0 * s, 8.0 * s),
        Align2::LEFT_TOP,
        &a.name,
        FontId::new(16.0 * s, theme::semibold()),
        theme::TEXT,
    );
    p.text(
        rect.right_top() + vec2(-16.0 * s, 10.0 * s),
        Align2::RIGHT_TOP,
        &a.keys,
        FontId::new(12.0 * s, FontFamily::Proportional),
        theme::TEXT_DIM,
    );
    let short = if a.short > 0 { theme::YELLOW } else { theme::TEXT_DIM };
    let line = format!("presses {} · held a frame or more {} · too short {}", a.presses, a.reached, a.short);
    p.text(
        rect.left_bottom() + vec2(16.0 * s, -8.0 * s),
        Align2::LEFT_BOTTOM,
        line,
        FontId::new(12.5 * s, FontFamily::Proportional),
        short,
    );
}

fn dev_row(ui: &mut egui::Ui, d: &Dev, s: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0 * s), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, theme::ROW_RADIUS * s, theme::RAISED);
    let lit = d.last.is_some_and(|t| t.elapsed() < Duration::from_millis(350));
    p.rect_filled(
        Rect::from_center_size(pos2(rect.right() - 18.0 * s, rect.top() + 18.0 * s), vec2(10.0 * s, 10.0 * s)),
        2.0 * s,
        if lit { theme::GREEN } else { Color32::from_white_alpha(40) },
    );
    let mut job = egui::text::LayoutJob::single_section(
        d.name.clone(),
        egui::TextFormat::simple(FontId::new(15.0 * s, theme::semibold()), theme::TEXT),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 56.0 * s);
    let g = p.layout_job(job);
    p.galley(rect.left_top() + vec2(16.0 * s, 8.0 * s), g, theme::TEXT);
    let info = format!("{} · {} events · {:.0}/s · peak {}/s", d.kind, d.events, d.rate(), d.peak);
    p.text(
        rect.left_top() + vec2(16.0 * s, 28.0 * s),
        Align2::LEFT_TOP,
        info,
        FontId::new(12.0 * s, FontFamily::Proportional),
        theme::TEXT_DIM,
    );
    let short = if d.short() > 0 { theme::YELLOW } else { theme::TEXT_DIM };
    p.text(
        rect.left_top() + vec2(16.0 * s, 42.0 * s),
        Align2::LEFT_TOP,
        format!("presses {} · too short {}", d.presses(), d.short()),
        FontId::new(12.0 * s, FontFamily::Proportional),
        short,
    );
}

fn warn_row(ui: &mut egui::Ui, text: &str, s: f32) {
    ui.horizontal(|ui| {
        ui.add_space(8.0 * s);
        ui.add(
            egui::Label::new(
                egui::RichText::new(format!("! {text}"))
                    .font(FontId::new(13.0 * s, FontFamily::Proportional))
                    .color(theme::YELLOW),
            )
            .wrap(),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &'static str) -> Item {
        Item {
            id,
            name: String::new(),
            sub: String::new(),
            optional: true,
            present: true,
            on: true,
            files: Vec::new(),
            view: String::new(),
            size: 0,
            changed: 0,
        }
    }

    #[test]
    fn ticks_survive_dropping_the_items() {
        let mut st = State { items: vec![item("log"), item("sys")], ticked: vec![false, true], ..State::default() };
        st.forget_items();
        assert!(st.items.is_empty());
        assert_eq!(st.old_ticks(), [("log", false), ("sys", true)]);
        // Used once.
        assert!(st.old_ticks().is_empty());
    }
}
