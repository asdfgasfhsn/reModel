//! The Steering and rumble page (docs/play.md, "Steering and rumble"): the
//! tuning every pad has, in four tabs (Steering, Pedals, Sticks, Rumble).
//! From a game's Controls page it is that game's own; from System settings
//! it sets the defaults for every game. Both edit the same settings
//! (`settings.tuning`, `force_feedback`, `ff_gain`), the page only differs
//! in whose they are.

use super::controls::{blocks, response, response_mut, tune, tune_feel, tune_rate, tune_smoothing, Tuned, Tweak};
use super::system::{gain_step, gain_text, rumble_status, RumbleTone, GAIN_HELP, MAC_HELP, RUMBLE_HELP, TEST_HELP};
use super::*;
use crate::controls::{Curve, Response};
use crate::steer::{Feel, Smoothing, MAX_RATE};
use romset::bindings::Axis;
use romset::PadAxis;

/// The page's tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum SteerTab {
    #[default]
    Steering,
    Pedals,
    Sticks,
    Rumble,
}

impl SteerTab {
    pub(super) const ALL: [SteerTab; 4] = [SteerTab::Steering, SteerTab::Pedals, SteerTab::Sticks, SteerTab::Rumble];

    pub(super) fn label(self) -> &'static str {
        match self {
            SteerTab::Steering => "Steering",
            SteerTab::Pedals => "Pedals",
            SteerTab::Sticks => "Sticks",
            SteerTab::Rumble => "Rumble",
        }
    }

    fn at(self) -> usize {
        SteerTab::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }

    /// The tab `d` places on, wrapping round.
    pub(super) fn step(self, d: i32) -> SteerTab {
        SteerTab::ALL[(self.at() as i32 + d).rem_euclid(SteerTab::ALL.len() as i32) as usize]
    }
}

/// Help lines under the rows, per tab (the Rumble tab's rows have their own).
pub(super) const FEEL_HELP: &str = "Feel and the rows under it apply to pad sticks on the steering input. F6 \
                                    (Select+B) flips to Direct and back during a race to compare.";
pub(super) const RATE_HELP: &str = "How many frames a full turn takes: Turn in from the centre to full lock, Return \
                                    from lock back to the centre. Off is no limit.";

/// The rows of the tuning tabs, as an edit names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edit {
    Feel,
    /// 0 dead zone, 1 sensitivity, 2 curve of a kind.
    Response(Tuned, usize),
    Smoothing,
    TurnIn,
    Return,
}

/// The rows a feel shows under itself: Direct and Custom the player's own
/// numbers (Custom with the two rates), the presets fix theirs.
pub(super) fn feel_rows(feel: Feel) -> &'static [&'static str] {
    match feel {
        Feel::Direct => &["Dead zone", "Sensitivity", "Curve", "Smoothing"],
        Feel::Custom => &["Dead zone", "Sensitivity", "Curve", "Smoothing", "Turn in", "Return"],
        Feel::Smooth | Feel::Arcade => &[],
    }
}

/// How a row's step changes a tuning (A cycles a choice, left and right step).
fn tweak(step: Step) -> Tweak {
    match step {
        Step::None => Tweak::None,
        Step::Dec => Tweak::By(-1),
        Step::Inc => Tweak::By(1),
        Step::Cycle => Tweak::Cycle,
    }
}

/// A rate row's value.
fn rate_text(n: u8) -> String {
    if n == 0 {
        "Off".to_string()
    } else {
        format!("{n} frames")
    }
}

impl Menu {
    /// Steering and rumble: Steering (feel and its rows), Pedals, Sticks and
    /// Rumble, in tabs. LB and RB (or a click) change tab.
    pub(super) fn steering_page(
        &mut self,
        ctx: &egui::Context,
        settings: &mut GameSettings,
        view: &View,
        bindings: Option<&Bindings>,
        navs: &[Nav],
        actions: &mut Vec<Action>,
    ) {
        let s = theme::scale(ctx);
        let nav_mode = self.pad_used || self.keys_used;
        let rest = self.sys.steering.begin(navs);
        let mut back = rest.contains(&Nav::Back);
        let step = rest.iter().filter(|n| **n == Nav::NextGroup).count() as i32
            - rest.iter().filter(|n| **n == Nav::PrevGroup).count() as i32;
        let mut tab = self.sys.steer_tab;
        if step != 0 {
            tab = tab.step(step);
            self.sys.steering = Focus::default();
        }
        let focus = &mut self.sys.steering;
        focus.show = nav_mode;
        let mut rows = Rows::new(focus, nav_mode);
        let hints = [(Chip::LeftRight, "Change"), (Chip::Key("LB RB"), "Tabs"), (Chip::B, "Back")];
        // From a game's menu the values are the game's own; from System
        // settings, the defaults for every game.
        let own = (!self.system).then(|| view.playing.or(view.game.map(|g| g.title))).flatten();
        let intro = match own {
            Some(title) => format!(
                "These apply to every controller, for {title} only: System settings sets them for all games. \
                 Button layouts are in Controls."
            ),
            None => {
                let note = view.system.map(|v| v.controllers_note()).unwrap_or_default();
                format!("These apply to every controller. Button layouts are each game's own. {note}")
            }
        };
        // The footer: the intro, and room for the longest help of the page.
        let (intro_lines, line_h) = foot_lines(ctx, &intro, s, FOOT_TEXT_W * s);
        let helps = [Tuned::Steer, Tuned::Stick, Tuned::Pedal].iter().map(|k| k.help()).chain([
            FEEL_HELP,
            RATE_HELP,
            RUMBLE_HELP,
            GAIN_HELP,
            TEST_HELP,
            MAC_HELP,
        ]);
        let help_lines = helps.map(|h| foot_lines(ctx, h, s, FOOT_TEXT_W * s).0).max().unwrap_or(1);
        let text_h = (intro_lines.min(HELP_MAX_LINES) + help_lines.min(HELP_MAX_LINES)) as f32 * line_h;
        let extra_h = ((FOOT_PAD * 3.0 * s + text_h) / s).ceil();
        let spec = PanelSpec { game: own.unwrap_or("System"), heading: "Steering and rumble", back: true, extra_h };
        // What the game reads, for the live bars and the notes: a game's
        // own bindings, or (System settings) the left stick and the triggers.
        let blocks = bindings.map(blocks);
        let has = |k: Tuned| blocks.as_ref().is_none_or(|b| b.iter().any(|x| x.kind == k));
        let steer_axis = blocks
            .as_ref()
            .and_then(|b| b.iter().find(|x| x.kind == Tuned::Steer))
            .map(|b| (b.axis, b.game_dead, b.span))
            .unwrap_or((Axis { axis: PadAxis::LeftStickX, invert: false }, None, 0));
        let pedals = pedal_axes(bindings);
        let pad = view.pad;
        // What the game would get, from the tuning this page edits (not the
        // running game's): a filter of the page's own, stepped as the
        // player's preview is (60 steps a second, a few at most).
        let smoothed = {
            let (filter, at) = &mut self.sys.preview;
            if pad.connected && tab == SteerTab::Steering {
                let steps = at.map_or(1.0, |t| t.elapsed().as_secs_f32() * 60.0).round().clamp(1.0, 4.0) as u32;
                *at = Some(Instant::now());
                let mut out = [0.0; 8];
                for _ in 0..steps {
                    out = filter.step(Some(&pad.axes), settings.tuning);
                }
                out
            } else {
                filter.reset();
                *at = None;
                [0.0; 8]
            }
        };
        let smoothed_at = |a: PadAxis| PadAxis::ALL.iter().position(|x| *x == a).map_or(0.0, |i| smoothed[i]);
        let rumble = &view.rumble;
        let mac = cfg!(target_os = "macos");
        let on = settings.force_feedback == crate::ff::Mode::Rumble;
        let (mut new_on, mut new_gain, mut test) = (on, settings.ff_gain, false);
        let mut edits: Vec<(Edit, Tweak)> = Vec::new();
        let mut to_tab = tab;
        let back_panel = side_panel(ctx, &spec, &hints, |ui, reg| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(reg.body.shrink2(vec2(16.0 * s, 0.0))), |ui| {
                let labels: Vec<&str> = SteerTab::ALL.iter().map(|t| t.label()).collect();
                let mut at = tab.at();
                tab_strip(ui, "steering-tab", &labels, &mut at);
                to_tab = SteerTab::ALL[at];
                rows.focus.scroll_area(&format!("steering-{}", tab.label())).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0 * s;
                    ui.add_space(6.0 * s);
                    match tab {
                        SteerTab::Steering => {
                            let t = settings.tuning;
                            let at = Feel::ALL.iter().position(|f| *f == t.feel).unwrap_or(0);
                            let can = (at > 0, at + 1 < Feel::ALL.len());
                            let st = rows.row(ui, "Feel", t.feel.label(), can, FEEL_HELP);
                            edits.push((Edit::Feel, tweak(st)));
                            let mut text = t.feel.help();
                            if !has(Tuned::Steer) {
                                let who = own.unwrap_or("This game");
                                text = format!("{who} has no steering input, so Feel doesn't change it. {text}");
                            }
                            note(ui, s, &text);
                            let (axis, game_dead, span) = steer_axis;
                            let raw = axis.read(|a| pad.axis(a));
                            let shaping = t.shaping();
                            let got = match (t.feel, t.smooth) {
                                (Feel::Direct, Smoothing::Off) => shaping.response.apply(raw),
                                (Feel::Direct, _) => axis.read(smoothed_at),
                                _ => {
                                    let v = axis.read(smoothed_at);
                                    if shaping.skip {
                                        romset::controls::past_dead(game_dead, span, v)
                                    } else {
                                        v
                                    }
                                }
                            };
                            bars(ui, s, pad.connected, &[("Stick", raw, true), ("Game gets", got, true)]);
                            let r = response(settings, Tuned::Steer);
                            for label in feel_rows(t.feel) {
                                match *label {
                                    "Smoothing" => {
                                        let m = t.smooth;
                                        let at = Smoothing::ALL.iter().position(|x| *x == m).unwrap_or(0);
                                        let can = (at > 0, at + 1 < Smoothing::ALL.len());
                                        let st = rows.row(ui, label, m.label(), can, Tuned::Steer.help());
                                        edits.push((Edit::Smoothing, tweak(st)));
                                    }
                                    "Turn in" | "Return" => {
                                        let (n, e) = if *label == "Turn in" {
                                            (t.turn, Edit::TurnIn)
                                        } else {
                                            (t.back, Edit::Return)
                                        };
                                        let can = (n > 0, n < MAX_RATE);
                                        let st = rows.row(ui, label, &rate_text(n), can, RATE_HELP);
                                        edits.push((e, tweak(st)));
                                    }
                                    _ => {
                                        let i = ["Dead zone", "Sensitivity", "Curve"].iter().position(|l| l == label);
                                        let i = i.unwrap_or(0);
                                        let (v, can) = response_row(r, i);
                                        let st = rows.row(ui, label, &v, can, Tuned::Steer.help());
                                        edits.push((Edit::Response(Tuned::Steer, i), tweak(st)));
                                    }
                                }
                            }
                        }
                        SteerTab::Pedals | SteerTab::Sticks => {
                            let (kind, prefix) = match tab {
                                SteerTab::Pedals => (Tuned::Pedal, "Pedal"),
                                _ => (Tuned::Stick, "Stick"),
                            };
                            let r = response(settings, kind);
                            for (i, name) in ["dead zone", "sensitivity", "curve"].iter().enumerate() {
                                let (v, can) = response_row(r, i);
                                let st = rows.row(ui, &format!("{prefix} {name}"), &v, can, kind.help());
                                edits.push((Edit::Response(kind, i), tweak(st)));
                            }
                            if kind == Tuned::Pedal {
                                section(ui, s, "Live");
                                let items: Vec<(String, f32, bool)> = pedals
                                    .iter()
                                    .map(|(n, a)| (n.clone(), r.apply(a.read(|x| pad.axis(x))), false))
                                    .collect();
                                let items: Vec<(&str, f32, bool)> =
                                    items.iter().map(|(n, v, b)| (n.as_str(), *v, *b)).collect();
                                bars(ui, s, pad.connected, &items);
                            }
                            if !has(kind) {
                                let who = own.unwrap_or("This game");
                                let what = if kind == Tuned::Pedal { "pedals or triggers" } else { "sticks" };
                                note(ui, s, &format!("{who} has no {what} to tune, so these don't change it."));
                            } else if kind == Tuned::Stick {
                                note(ui, s, "For sticks that aim or fly rather than steer.");
                            }
                        }
                        SteerTab::Rumble => {
                            // Rumble: on or off, how strong, and a test.
                            rows.dim = mac;
                            let can = (on, !on);
                            match rows.row(ui, "Rumble", if on { "On" } else { "Off" }, can, RUMBLE_HELP) {
                                Step::Dec => new_on = false,
                                Step::Inc => new_on = true,
                                Step::Cycle => new_on = !on,
                                Step::None => {}
                            }
                            rows.dim = mac || !on;
                            let g = settings.ff_gain;
                            let can = (g.is_some(), g != Some(100));
                            let st = rows.row(ui, "Rumble strength", &gain_text(g), can, GAIN_HELP);
                            new_gain = gain_step(g, tweak(st));
                            rows.dim = mac || rumble.pad.is_none();
                            rows.action = true;
                            let value = if rumble.testing { "Rumbling…" } else { "›" };
                            if rows.row(ui, "Test rumble", value, (false, false), TEST_HELP) == Step::Cycle
                                && !rumble.testing
                                && rumble.pad.is_some()
                            {
                                test = true;
                            }
                            rows.action = false;
                            rows.dim = false;
                            if rumble.testing {
                                ui.ctx().request_repaint_after(Duration::from_millis(50));
                            }
                            ui.add_space(4.0 * s);
                            let (tone, text) = rumble_status(rumble, on, mac);
                            status_line(ui, s, tone, &text);
                        }
                    }
                });
            });
            ui.painter().hline(reg.extra.x_range(), reg.extra.top(), Stroke::new(1.0, Color32::from_white_alpha(20)));
            let area = reg.extra.shrink2(vec2(16.0 * s, FOOT_PAD * s));
            let mut y = area.top();
            for text in [intro.clone(), rows.help()] {
                let galley = foot_galley(ui.painter(), &text, s, area.width());
                let h = galley.size().y;
                ui.painter().galley(pos2(area.left(), y), galley, theme::TEXT_DIM);
                y += h + FOOT_PAD * s;
            }
            false
        });
        back |= back_panel;
        for (edit, tw) in edits {
            if tw == Tweak::None {
                continue;
            }
            match edit {
                Edit::Feel => tune_feel(&mut settings.tuning, tw),
                Edit::Response(kind, i) => tune(response_mut(settings, kind), i, tw),
                Edit::Smoothing => tune_smoothing(&mut settings.tuning.smooth, tw),
                Edit::TurnIn => tune_rate(&mut settings.tuning.turn, tw),
                Edit::Return => tune_rate(&mut settings.tuning.back, tw),
            }
        }
        settings.force_feedback = if new_on { crate::ff::Mode::Rumble } else { crate::ff::Mode::Off };
        settings.ff_gain = new_gain;
        if test && !mac {
            actions.push(Action::TestRumble(settings.ff_gain));
        }
        self.sys.steering.end();
        // A click on a tab (a pad's LB and RB were taken above).
        if to_tab != tab {
            tab = to_tab;
            self.sys.steering = Focus::default();
        }
        self.sys.steer_tab = tab;
        if back {
            if std::mem::take(&mut self.sys.from_controls) {
                self.page = Page::Controls;
            } else {
                self.back_to_pause();
            }
        }
    }
}

/// A response's row `i` (0 dead zone, 1 sensitivity, 2 curve): its value and
/// which steps there are.
fn response_row(r: Response, i: usize) -> (String, (bool, bool)) {
    match i {
        0 => (format!("{}%", r.dead), (r.dead > 0, r.dead < Response::MAX_DEAD)),
        1 => (format!("{}%", r.sens), (r.sens > *Response::SENS.start(), r.sens < *Response::SENS.end())),
        _ => (r.curve.label().to_string(), (r.curve != Curve::ALL[0], r.curve != Curve::ALL[Curve::ALL.len() - 1])),
    }
}

/// The pedals a game reads: each analog on a trigger axis, by its name. With
/// no game (System settings), the two triggers.
fn pedal_axes(b: Option<&Bindings>) -> Vec<(String, Axis)> {
    let Some(b) = b else {
        return vec![
            ("Right trigger".to_string(), Axis { axis: PadAxis::RightTrigger, invert: false }),
            ("Left trigger".to_string(), Axis { axis: PadAxis::LeftTrigger, invert: false }),
        ];
    };
    (0..b.controls().analogs.len())
        .map(|i| (b.controls().analogs[i].label(), b.axis(i)))
        .filter(|(_, a)| a.axis != PadAxis::None && !crate::controls::is_stick(a.axis))
        .collect()
}

/// A paragraph of dim text under a row.
fn note(ui: &mut egui::Ui, s: f32, text: &str) {
    let galley = ui.painter().layout(
        text.to_string(),
        FontId::new(14.0 * s, FontFamily::Proportional),
        theme::TEXT_DIM,
        ui.available_width() - 28.0 * s,
    );
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y + 4.0 * s), Sense::hover());
    ui.painter().galley(pos2(rect.left() + 14.0 * s, rect.top()), galley, theme::TEXT_DIM);
}

/// A small heading over a group of rows.
fn section(ui: &mut egui::Ui, s: f32, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0 * s), Sense::hover());
    ui.painter().text(
        pos2(rect.left() + 14.0 * s, rect.bottom()),
        Align2::LEFT_BOTTOM,
        text.to_uppercase(),
        FontId::new(13.0 * s, theme::semibold()),
        theme::TEXT_DIM,
    );
}

/// Live bars, a row each: the name, a bar (from the middle for a stick, from
/// the left for a pedal) and the value in percent.
fn bars(ui: &mut egui::Ui, s: f32, connected: bool, items: &[(&str, f32, bool)]) {
    let row_h = 26.0 * s;
    let (rect, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), row_h * items.len() as f32 + 8.0 * s), Sense::hover());
    let p = ui.painter();
    let font = FontId::new(14.0 * s, FontFamily::Proportional);
    for (i, (name, v, both)) in items.iter().enumerate() {
        let y = rect.top() + 4.0 * s + i as f32 * row_h + row_h / 2.0;
        p.text(pos2(rect.left() + 14.0 * s, y), Align2::LEFT_CENTER, *name, font.clone(), theme::TEXT_DIM);
        let text = match (connected, both) {
            (false, _) => "no pad".to_string(),
            (true, true) => format!("{:+.0}%", v * 100.0),
            (true, false) => format!("{:.0}%", v * 100.0),
        };
        let value = p.text(pos2(rect.right() - 12.0 * s, y), Align2::RIGHT_CENTER, text, font.clone(), theme::TEXT);
        let _ = value;
        let bar =
            Rect::from_x_y_ranges((rect.left() + 108.0 * s)..=(rect.right() - 76.0 * s), (y - 5.0 * s)..=(y + 5.0 * s));
        p.rect_filled(bar, 5.0 * s, Color32::from_white_alpha(26));
        let (a, b) = if *both {
            (bar.center().x, bar.center().x + v.clamp(-1.0, 1.0) * bar.width() / 2.0)
        } else {
            (bar.left(), bar.left() + v.clamp(0.0, 1.0) * bar.width())
        };
        let colour = if i == 0 && *both { Color32::from_white_alpha(120) } else { theme::CYAN };
        p.rect_filled(Rect::from_x_y_ranges(a.min(b)..=a.max(b), bar.y_range()), 5.0 * s, colour);
        if *both {
            p.vline(bar.center().x, bar.y_range().expand(3.0 * s), Stroke::new(1.5 * s, Color32::from_white_alpha(90)));
        }
    }
}

/// The rumble rows' status line: a dot in the tone's colour and the text,
/// in a raised box.
fn status_line(ui: &mut egui::Ui, s: f32, tone: RumbleTone, text: &str) {
    let width = ui.available_width() - 4.0 * s;
    let galley = ui.painter().layout(
        text.to_string(),
        FontId::new(14.0 * s, FontFamily::Proportional),
        theme::TEXT_DIM,
        width - 40.0 * s,
    );
    let (rect, _) = ui.allocate_exact_size(vec2(width, galley.size().y + 20.0 * s), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, theme::ROW_RADIUS * s, Color32::from_white_alpha(18));
    let colour = match tone {
        RumbleTone::Dim => theme::TEXT_DIM,
        RumbleTone::Good => theme::GREEN,
        RumbleTone::Warn => theme::YELLOW,
    };
    p.circle_filled(pos2(rect.left() + 16.0 * s, rect.top() + 19.0 * s), 3.5 * s, colour);
    p.galley(pos2(rect.left() + 30.0 * s, rect.top() + 10.0 * s), galley, theme::TEXT_DIM);
}
