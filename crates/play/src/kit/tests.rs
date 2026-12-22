//! The grid and the text rules, laid out with the player's fonts, and what
//! each press does.

use super::gallery::{self, Scene, FRAMES, SIZES};
use super::log::{Log, Role};
use super::spec::*;
use super::{grid, page, Event, Input, Kit, Source, Value};
use crate::launcher::Nav;
use crate::theme;
use egui::{pos2, vec2, Context, Rect, Vec2};

/// What a scene lays out at `size`: the log, the texts painted and the scale.
fn lay(scene: &Scene, size: (u32, u32)) -> (Log, Vec<(String, f32)>, f32) {
    let size = vec2(size.0 as f32, size.1 as f32);
    let ctx = gallery::context(size);
    let mut kit = gallery::kit(scene);
    let mut painted = Vec::new();
    for i in 0..FRAMES {
        let mut out = gallery::frame(&ctx, &mut kit, scene, size, i, |_| {});
        out.textures_delta.clear();
        painted = out.shapes.iter().flat_map(|c| texts(&c.shape)).collect();
    }
    (kit.log, painted, theme::scale_for(size.y))
}

/// Every text shape and the size of each of its parts, screen points.
fn texts(shape: &egui::Shape) -> Vec<(String, f32)> {
    match shape {
        egui::Shape::Text(t) => {
            t.galley.job.sections.iter().map(|s| (t.galley.text().to_string(), s.format.font_id.size)).collect()
        }
        egui::Shape::Vec(v) => v.iter().flat_map(texts).collect(),
        _ => Vec::new(),
    }
}

/// Every scene at every size.
fn every(mut check: impl FnMut(&str, &Scene, &Log, &[(String, f32)], f32)) {
    for scene in gallery::scenes() {
        for size in SIZES {
            let (log, painted, s) = lay(&scene, size);
            let at = format!("{} at {}x{}", scene.name, size.0, size.1);
            check(&at, &scene, &log, &painted, s);
        }
    }
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.6
}

// ---- the grid ----

#[test]
fn rows_in_a_column_share_name_mark_value_edges_and_one_baseline() {
    let mut kinds = std::collections::BTreeSet::new();
    every(|at, _, log, _, s| {
        for r in &log.rows {
            kinds.insert(r.kind);
            // Each grid's own numbers, the same for every kind and state.
            let pad = r.name_left - r.rect.left();
            let end = r.rect.right() - r.value_end;
            if r.kind != "slot" {
                let page = close(pad, grid::NAME_PAD * s) && close(end, grid::VALUE_PAD * s);
                let side = close(pad, grid::SIDE_NAME_PAD * s) && close(end, grid::SIDE_VALUE_PAD * s);
                let step = close(pad, 4.0 * s) && close(end, 4.0 * s);
                assert!(page || side || step, "{at}: {} ({}) is off the grid: name {pad}, value {end}", r.id, r.kind);
                assert!(close(r.name_baseline, r.rect.center().y + grid::BASELINE * s), "{at}: {}", r.id);
            }
            if let Some(b) = r.value_baseline {
                assert!(close(b, r.name_baseline), "{at}: {} ({}) value off the baseline", r.id, r.kind);
            }
            // Every other row of the column lines up with this one.
            for o in
                log.rows.iter().filter(|o| close(o.rect.left(), r.rect.left()) && close(o.rect.width(), r.rect.width()))
            {
                assert!(close(o.name_left, r.name_left), "{at}: names of {} and {}", r.id, o.id);
                assert!(close(o.value_end, r.value_end), "{at}: values of {} and {}", r.id, o.id);
                if let (Some(a), Some(b)) = (r.mark_end, o.mark_end) {
                    assert!(close(a, b), "{at}: marks of {} and {}", r.id, o.id);
                }
            }
        }
        // What is inside a row sits on its baseline, but for key caps.
        for t in &log.texts {
            if !matches!(t.role, Role::Value | Role::Mark | Role::Reason) {
                continue;
            }
            if let Some(r) = log.rows.iter().find(|r| r.rect == t.within && r.kind != "slot") {
                assert!(close(t.baseline, r.name_baseline), "{at}: {:?} off the baseline of {}", t.text, r.id);
            }
        }
    });
    let all = ["binding", "info", "link", "list", "slider", "stepper", "switch", "text", "unavailable"];
    for k in all {
        assert!(kinds.contains(k), "no scene shows {k}: {kinds:?}");
    }
}

#[test]
fn group_headings_card_titles_and_sub_tabs_stand_on_the_name_edge() {
    every(|at, _, log, _, s| {
        // Step columns and overlays have their own left edges; a heading must
        // stand on the names below it.
        for &x in &log.headings {
            let under: Vec<_> = log.rows.iter().filter(|r| (r.name_left - x).abs() < 40.0 * s).collect();
            assert!(under.is_empty() || under.iter().any(|r| close(r.name_left, x)), "{at}: a heading at {x}");
        }
        // The first card of each line of presets.
        for t in log.texts.iter().filter(|t| t.role == Role::Name && t.text == "Arcade original") {
            assert!(close(t.within.left() + grid::NAME_PAD * s, log.headings[0]), "{at}: cards off the name edge");
        }
    });
}

#[test]
fn every_value_width_ends_on_the_same_line() {
    // One page, one row of each kind: their value ends are one number.
    let groups = vec![Group::new("All", kinds_rows().into_iter().map(Entry::Row).collect())];
    for size in SIZES {
        let scene = scene_of(Layout::Page(Page { groups: groups.clone(), ..Page::default() }));
        let (log, _, s) = lay(&scene, size);
        assert_eq!(log.rows.len(), 8, "{size:?}");
        for r in &log.rows {
            assert!(close(r.value_end, log.rows[0].value_end), "{size:?}: {}", r.kind);
            assert!(close(r.value_end, r.rect.right() - grid::VALUE_PAD * s), "{size:?}: {}", r.kind);
        }
    }
}

// ---- text ----

#[test]
fn a_row_name_is_never_truncated() {
    every(|at, _, log, _, s| {
        for t in log.texts.iter().filter(|t| t.role == Role::Name) {
            assert!(!t.elided, "{at}: {:?} is cut", t.text);
        }
        for r in &log.rows {
            let next = r.mark_start.unwrap_or(r.value_start).min(r.value_start);
            if r.kind != "slot" && r.value_start < r.value_end {
                assert!(r.name_right + 4.0 * s <= next, "{at}: the name of {} runs into its value", r.id);
            }
        }
    });
}

#[test]
fn nothing_that_carries_meaning_is_under_16_points() {
    every(|at, _, log, painted, s| {
        for t in &log.texts {
            let least = if t.role == Role::Cap { grid::CAP_SIZE } else { grid::TEXT };
            assert!(t.size >= least, "{at}: {:?} is {} points", t.text, t.size);
        }
        // Every text on screen went through the kit's pen, so none escaped
        // the check above.
        for (text, size) in painted {
            let known = log.texts.iter().any(|t| &t.text == text);
            assert!(known, "{at}: {text:?} was painted past the pen");
            assert!(*size >= grid::CAP_SIZE * s - 0.01, "{at}: {text:?} is {size} screen points at scale {s}");
        }
    });
}

#[test]
fn descenders_are_not_clipped() {
    let mut seen = false;
    every(|at, _, log, _, _| {
        for t in &log.texts {
            seen |= t.text.contains(['g', 'j', 'p', 'q', 'y']);
            assert!(t.within.expand(0.6).contains_rect(t.ink), "{at}: {:?} {:?} leaves {:?}", t.text, t.ink, t.within);
        }
    });
    assert!(seen);
}

#[test]
fn help_and_reasons_fit_their_room() {
    every(|at, _, log, _, _| {
        for t in log.texts.iter().filter(|t| matches!(t.role, Role::Help | Role::Reason)) {
            assert!(!t.elided, "{at}: {:?} does not fit", t.text);
        }
    });
}

#[test]
fn the_detail_panel_gives_way_first() {
    for size in SIZES {
        let s = theme::scale_for(size.1 as f32);
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0 as f32, size.1 as f32));
        for stage in [false, true] {
            let (list, detail) = page::columns(screen, s, stage);
            let narrow = screen.width() / s < grid::NARROW;
            assert_eq!(detail.is_none(), narrow, "{size:?}");
            assert!(list.left() >= 0.0 && detail.unwrap_or(list).right() <= screen.right() + 0.5, "{size:?}");
            if let Some(d) = detail {
                assert!(list.right() < d.left(), "{size:?}");
            }
            if !stage && !narrow {
                assert!(close(list.width(), grid::LIST_W * s), "{size:?}");
            }
        }
    }
}

#[test]
fn exactly_one_item_is_focused_and_all_seven_sections_show() {
    every(|at, scene, log, _, _| {
        assert_eq!(log.focused.len(), 1, "{at}");
        // All of it in view (a list scrolls to it).
        let (item, clip) = log.focused[0];
        assert!(clip.expand(0.6).contains_rect(item), "{at}: the focused item {item:?} is cut by {clip:?}");
        if let Layout::Page(p) = &scene.screen.layout {
            for tab in &p.sections {
                assert!(log.texts.iter().any(|t| t.text == tab.label && !t.elided), "{at}: {}", tab.label);
            }
            assert!(log.texts.iter().any(|t| t.text == p.who && !t.elided), "{at}: {}", p.who);
        }
    });
}

// ---- input ----

fn kinds_rows() -> Vec<Row> {
    let binding = Control::Binding {
        input: "Axis 1".into(),
        gone: false,
        listening: None,
        options: vec!["Flip".into(), "Clear".into()],
    };
    let slider = Slider { min: 0.0, max: 10.0, step: 1.0, value: 10.0, ..Slider::default() };
    vec![
        Row::stepper("stepper", "Stepper", &["One", "Two", "Three"], 2).saved_per_game().dock(),
        Row::switch("switch", "Switch", ["Off", "On"], 0),
        Row::new("slider", "Slider", Control::Slider(slider)),
        Row::list("list", "List", &["a", "b", "c", "d", "e", "f", "g"], 3),
        Row::link("link", "Link", "there"),
        Row::new("binding", "Binding", binding),
        Row::text("text", "Text", "/a"),
        Row::info("info", "Info", "fact"),
    ]
}

fn scene_of(layout: Layout) -> Scene {
    Scene {
        name: "test".into(),
        screen: Screen { layout, over: None },
        focus: None,
        source: Source::Keys,
        armed: None,
        typing: None,
        open: None,
        toasts: Vec::new(),
    }
}

struct Rig {
    ctx: Context,
    kit: Kit,
    screen: Screen,
    size: Vec2,
    time: f64,
    held: f32,
}

impl Rig {
    fn new(screen: Screen) -> Rig {
        let size = vec2(1280.0, 720.0);
        let mut rig = Rig { ctx: gallery::context(size), kit: Kit::default(), screen, size, time: 1.0, held: 0.0 };
        rig.idle().idle();
        rig
    }

    fn page(rows: Vec<Row>) -> Rig {
        let groups = vec![Group::new("Rows", rows.into_iter().map(Entry::Row).collect())];
        let sections = vec![Tab::new("One"), Tab::new("Two"), Tab::new("Three")];
        let sub_tabs = vec![Tab::new("A"), Tab::new("B")];
        let layout = Layout::Page(Page { sections, sub_tabs, groups, ..Page::default() });
        Rig::new(Screen { layout, over: None })
    }

    fn frame(&mut self, pad: &[Nav], events: Vec<egui::Event>) -> Vec<Event> {
        self.time += 0.1;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), self.size)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let Rig { ctx, kit, screen, held, .. } = self;
        let mut got = Vec::new();
        let mut out = ctx.run_ui(input, |ui| {
            got = kit.show(ui.ctx(), screen, &Input { pad, back_held: *held }).events;
        });
        out.textures_delta.clear();
        got
    }

    fn idle(&mut self) -> &mut Rig {
        self.frame(&[], Vec::new());
        self
    }

    fn pad(&mut self, nav: Nav) -> Vec<Event> {
        let got = self.frame(&[nav], Vec::new());
        self.idle();
        got
    }

    fn key(&mut self, key: egui::Key, modifiers: egui::Modifiers) -> Vec<Event> {
        let e = egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        let mut got = self.frame(&[], vec![e.clone()]);
        // Released, or egui takes the next press for a repeat.
        let up = match e {
            egui::Event::Key { key, modifiers, .. } => {
                egui::Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers }
            }
            e => e,
        };
        got.extend(self.frame(&[], vec![up]));
        got
    }

    fn press(&mut self, key: egui::Key) -> Vec<Event> {
        self.key(key, egui::Modifiers::NONE)
    }

    fn click(&mut self, at: egui::Pos2) -> Vec<Event> {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let mut got = self.frame(&[], vec![egui::Event::PointerMoved(at)]);
        got.extend(self.frame(&[], vec![button(true)]));
        got.extend(self.frame(&[], vec![button(false)]));
        // A press the hint bar queued.
        got.extend(self.frame(&[], Vec::new()));
        got
    }

    fn on(&self) -> String {
        self.kit.focused_row(&self.screen).unwrap_or_default().to_string()
    }

    /// Focus the row `id`, going down.
    fn to(&mut self, id: &str) -> &mut Rig {
        for _ in 0..20 {
            if self.on() == id {
                return self;
            }
            self.pad(Nav::Down);
        }
        panic!("no row {id}");
    }

    /// The middle of the text `text`.
    fn find(&self, text: &str) -> egui::Pos2 {
        self.kit.log.texts.iter().find(|t| t.text == text).unwrap_or_else(|| panic!("no text {text}")).ink.center()
    }
}

fn set(id: &str, i: usize) -> Vec<Event> {
    vec![Event::Set(id.into(), Value::Index(i))]
}

#[test]
fn lists_wrap_at_the_ends() {
    let mut r = Rig::page(kinds_rows());
    assert_eq!(r.on(), "stepper");
    r.pad(Nav::Up);
    assert_eq!(r.on(), "info");
    r.pad(Nav::Down);
    assert_eq!(r.on(), "stepper");
}

#[test]
fn left_right_and_accept_change_each_row_as_it_should() {
    let mut r = Rig::page(kinds_rows());
    assert_eq!(r.pad(Nav::Right), set("stepper", 0), "a stepper wraps");
    assert_eq!(r.pad(Nav::Left), set("stepper", 1));
    assert_eq!(r.press(egui::Key::Enter), set("stepper", 0), "A is the next choice");
    r.to("switch");
    assert_eq!(r.pad(Nav::Left), vec![], "already first");
    assert_eq!(r.pad(Nav::Right), set("switch", 1));
    assert_eq!(r.pad(Nav::Accept), set("switch", 1), "A flips");
    r.to("slider");
    assert_eq!(r.pad(Nav::Right), vec![], "a slider stops at its end");
    assert_eq!(r.pad(Nav::Left), vec![Event::Set("slider".into(), Value::Number(9.0))]);
    r.to("list");
    assert_eq!(r.pad(Nav::Right), vec![]);
    r.to("link");
    assert_eq!(r.pad(Nav::Accept), vec![Event::Activate("link".into())]);
    r.to("binding");
    assert_eq!(r.pad(Nav::Accept), vec![Event::Listen("binding".into())]);
    r.to("info");
    assert_eq!(r.pad(Nav::Accept), vec![]);
}

#[test]
fn a_list_opens_the_overlay_and_back_closes_it() {
    let mut r = Rig::page(kinds_rows());
    r.to("list");
    r.pad(Nav::Accept);
    r.idle();
    assert_eq!(r.pad(Nav::Down), vec![]);
    assert_eq!(r.pad(Nav::Accept), set("list", 4), "it starts on the current choice");
    r.pad(Nav::Accept);
    r.idle();
    assert_eq!(r.pad(Nav::Back), vec![], "the overlay takes it");
    assert_eq!(r.on(), "list");
    assert_eq!(r.pad(Nav::Back), vec![Event::Back]);
}

#[test]
fn a_bindings_options_open_on_y_or_o() {
    let mut r = Rig::page(kinds_rows());
    r.to("binding");
    r.pad(Nav::Continue);
    r.idle();
    r.pad(Nav::Down);
    assert_eq!(r.pad(Nav::Accept), vec![Event::Option("binding".into(), 1)]);
    r.press(egui::Key::O);
    r.idle();
    assert_eq!(r.press(egui::Key::Enter), vec![Event::Option("binding".into(), 0)]);
}

#[test]
fn a_destructive_action_arms_first_and_gives_up_after_ten_seconds() {
    let mut r = Rig::page(vec![Row::action("reset", "Reset", "", true)]);
    assert_eq!(r.pad(Nav::Accept), vec![]);
    assert_eq!(r.pad(Nav::Accept), vec![Event::Activate("reset".into())]);
    assert_eq!(r.pad(Nav::Accept), vec![], "armed again");
    assert_eq!(r.pad(Nav::Back), vec![], "Back disarms and goes nowhere");
    assert_eq!(r.pad(Nav::Accept), vec![]);
    r.time += 11.0;
    r.idle();
    assert_eq!(r.pad(Nav::Accept), vec![], "the arming ran out");
}

#[test]
fn listening_ends_on_esc_a_held_b_or_ten_seconds() {
    let listening = |hold_back| {
        let control = Control::Binding {
            input: "x".into(),
            gone: false,
            listening: Some(Listening { prompt: "Press…".into(), ends_with: "Any key".into(), hold_back }),
            options: Vec::new(),
        };
        Rig::page(vec![Row::new("b", "Brake", control), Row::info("i", "Other", "")])
    };
    let cancel = vec![Event::CancelListen("b".into())];
    let mut r = listening(true);
    assert_eq!(r.pad(Nav::Down), vec![], "the focus stays");
    assert_eq!(r.on(), "b");
    assert_eq!(r.pad(Nav::Back), vec![], "a short B is the input");
    r.held = 1.1;
    assert_eq!(r.frame(&[Nav::Back], Vec::new()), cancel);
    let mut r = listening(true);
    assert_eq!(r.press(egui::Key::Escape), cancel);
    let mut r = listening(false);
    assert_eq!(r.pad(Nav::Back), cancel);
    let mut r = listening(false);
    r.time += 11.0;
    assert_eq!(r.frame(&[], Vec::new()), cancel);
}

#[test]
fn typing_keeps_on_enter_and_drops_on_esc_and_needs_a_keyboard() {
    let rows = vec![Row::text("folder", "Folder", "/a")];
    let mut r = Rig::page(rows);
    assert_eq!(r.pad(Nav::Accept), vec![]);
    assert!(r.kit.st.typing.is_none(), "a pad can't type");
    assert!(r.kit.log.texts.iter().any(|t| t.text == "Needs a keyboard"));
    r.press(egui::Key::Enter);
    r.frame(&[], vec![egui::Event::Text("b s".into())]);
    r.press(egui::Key::Backspace);
    assert_eq!(r.press(egui::Key::Enter), vec![Event::Set("folder".into(), Value::Text("/ab ".into()))]);
    r.press(egui::Key::Enter);
    assert_eq!(r.press(egui::Key::Escape), vec![]);
    assert!(r.kit.st.typing.is_none());
    r.press(egui::Key::Enter);
    r.time += 11.0;
    r.idle();
    assert!(r.kit.st.typing.is_none(), "it gives up after ten seconds without a key");
}

#[test]
fn every_pad_action_has_a_key() {
    let changed = Row::stepper("s", "Stepper", &["a", "b", "c"], 0).changed("This game").dock();
    let mut r = Rig::page(vec![changed]);
    let shift = egui::Modifiers::SHIFT;
    let ctrl = egui::Modifiers::COMMAND;
    let save = vec![Event::SaveFor("s".into())];
    assert_eq!(r.pad(Nav::Saves), save);
    assert_eq!(r.press(egui::Key::S), save);
    let tune = vec![Event::Tune("s".into())];
    assert_eq!(r.pad(Nav::Continue), tune);
    assert_eq!(r.press(egui::Key::T), tune);
    assert_eq!(r.pad(Nav::NextGroup), vec![Event::Section(1)]);
    assert_eq!(r.press(egui::Key::Tab), vec![Event::Section(1)]);
    assert_eq!(r.pad(Nav::PrevGroup), vec![Event::Section(2)]);
    assert_eq!(r.key(egui::Key::Tab, shift), vec![Event::Section(2)]);
    assert_eq!(r.pad(Nav::NextFilter), vec![Event::SubTab(1)]);
    assert_eq!(r.press(egui::Key::PageDown), vec![Event::SubTab(1)]);
    assert_eq!(r.press(egui::Key::Delete), vec![Event::Remove("s".into())]);
    assert_eq!(r.pad(Nav::View), vec![Event::Undo]);
    assert_eq!(r.key(egui::Key::Z, ctrl), vec![Event::Undo]);
    assert_eq!(r.press(egui::Key::Slash), vec![Event::Find]);
    assert_eq!(r.press(egui::Key::Escape), vec![Event::Back]);
}

#[test]
fn save_for_is_only_offered_where_a_row_can_be_saved() {
    let mut r = Rig::page(vec![
        Row::switch("a", "Every", ["Off", "On"], 0).every_game(),
        Row::switch("b", "Off", ["Off", "On"], 0).saved_per_game().unavailable("No"),
    ]);
    assert_eq!(r.pad(Nav::Saves), vec![]);
    r.pad(Nav::Down);
    assert_eq!(r.pad(Nav::Saves), vec![]);
    assert_eq!(r.pad(Nav::Right), vec![]);
    assert!(!r.kit.log.texts.iter().any(|t| t.text == "Save for…"));
}

#[test]
fn hints_follow_the_last_input_and_can_be_clicked() {
    let mut r = Rig::page(kinds_rows());
    r.pad(Nav::Down);
    assert!(!r.kit.log.texts.iter().any(|t| t.text == "Esc"));
    r.press(egui::Key::ArrowUp);
    let esc = r.find("Esc");
    assert_eq!(r.click(esc), vec![Event::Back]);
    let save = r.find("Save for…");
    assert_eq!(r.click(save), vec![Event::SaveFor("stepper".into())]);
    r.pad(Nav::Down);
    assert!(r.kit.log.texts.iter().any(|t| t.text == "B" && t.role == Role::Cap));
}

#[test]
fn the_mouse_picks_a_half_an_arrow_a_tab_and_a_place_on_a_track() {
    let mut r = Rig::page(kinds_rows());
    let on = r.find("On");
    assert_eq!(r.click(on), set("switch", 1));
    assert_eq!(r.on(), "switch", "a click focuses");
    let row = r.kit.log.rows.iter().find(|x| x.id == "stepper").unwrap();
    let (left, right, y) = (row.value_start, row.value_end, row.rect.center().y);
    assert_eq!(r.click(pos2(left + 4.0, y)), set("stepper", 1));
    assert_eq!(r.click(pos2(right - 4.0, y)), set("stepper", 0));
    let two = r.find("Two");
    assert_eq!(r.click(two), vec![Event::Section(1)]);
    let row = r.kit.log.rows.iter().find(|x| x.id == "slider").unwrap();
    let at = pos2(row.value_start + 1.0, row.rect.center().y);
    let got = r.click(at);
    assert!(got.contains(&Event::Set("slider".into(), Value::Number(0.0))), "{got:?}");
}

#[test]
fn a_page_reopens_on_the_row_it_was_left_on() {
    let mut r = Rig::page(kinds_rows());
    r.to("link");
    let was = r.screen.clone();
    if let Layout::Page(p) = &mut r.screen.layout {
        p.section = 1;
    }
    r.idle().idle();
    assert_eq!(r.on(), "stepper", "a page opened for the first time starts at the top");
    r.screen = was;
    r.idle().idle();
    assert_eq!(r.on(), "link");
}

#[test]
fn a_step_that_moved_on_ignores_next_for_half_a_second() {
    let steps = |at| Screen {
        layout: Layout::Steps(Steps {
            steps: vec!["a".into(), "b".into()],
            at,
            buttons: vec!["Next".into(), "Stop".into()],
            ..Steps::default()
        }),
        over: None,
    };
    let mut r = Rig::new(steps(0));
    assert_eq!(r.pad(Nav::Accept), vec![Event::Button(0)]);
    r.screen = steps(1);
    r.idle();
    assert_eq!(r.pad(Nav::Accept), vec![]);
    r.time += 0.5;
    assert_eq!(r.pad(Nav::Accept), vec![Event::Button(0)]);
    r.pad(Nav::Right);
    assert_eq!(r.pad(Nav::Accept), vec![Event::Button(1)]);
}

#[test]
fn in_the_dock_a_is_right_and_y_hides() {
    let dock = Dock {
        tabs: vec!["Light".into(), "Shape".into()],
        cells: vec![Row::stepper("c", "Cell", &["a", "b", "c"], 2).saved_per_game()],
        ..Dock::default()
    };
    let mut r = Rig::new(Screen { layout: Layout::Dock(dock), over: None });
    assert_eq!(r.pad(Nav::Accept), set("c", 0));
    assert_eq!(r.pad(Nav::Left), set("c", 1));
    assert_eq!(r.pad(Nav::NextGroup), vec![Event::SubTab(1)]);
    assert_eq!(r.pad(Nav::Saves), vec![Event::SaveFor("c".into())]);
    assert_eq!(r.pad(Nav::Continue), vec![Event::DockHidden(true)]);
    assert_eq!(r.pad(Nav::Back), vec![Event::Back]);
}

#[test]
fn a_question_starts_on_the_safe_answer() {
    let over = Over::Question(Question {
        title: "Sure?".into(),
        sentence: "It is erased.".into(),
        buttons: ["Erase".into(), "Keep".into()],
        safe: 1,
    });
    let mut r = Rig::page(kinds_rows());
    r.screen.over = Some(over);
    r.idle().idle();
    assert_eq!(r.pad(Nav::Accept), vec![Event::Button(1)]);
    assert_eq!(r.pad(Nav::Back), vec![Event::Close]);
}

#[test]
fn a_click_elsewhere_disarms_and_drops_typing() {
    let mut r = Rig::page(vec![Row::action("reset", "Reset", "", true), Row::text("t", "Folder", "/a")]);
    r.press(egui::Key::Enter);
    let folder = r.find("Folder");
    r.click(folder);
    assert!(r.kit.st.armed.is_none());
    assert_eq!(r.on(), "t");
    assert!(r.kit.st.typing.is_some(), "the click starts typing");
    let reset = r.find("Reset");
    assert_eq!(r.click(reset), vec![]);
    assert!(r.kit.st.typing.is_none());
}

#[test]
fn the_callers_overlay_reports_rows_choices_and_search() {
    let list = |query: Option<&str>| {
        Over::List(List {
            title: "Save".into(),
            query: query.map(String::from),
            items: vec![
                ListItem::Row(Row::switch("all", "All rows", ["Off", "On"], 0)),
                ListItem::Rule,
                ListItem::choice("This game", "", false),
            ],
            ..List::default()
        })
    };
    let mut r = Rig::page(kinds_rows());
    r.screen.over = Some(list(None));
    r.idle().idle();
    assert_eq!(r.pad(Nav::Right), set("all", 1));
    r.pad(Nav::Down);
    assert_eq!(r.pad(Nav::Accept), vec![Event::Choose(2)]);
    r.screen.over = Some(list(Some("sm")));
    r.idle();
    let got = r.frame(&[], vec![egui::Event::Text("o".into())]);
    assert_eq!(got, vec![Event::Query("smo".into())]);
    assert_eq!(r.press(egui::Key::Escape), vec![Event::Close]);
}

#[test]
fn device_buttons_slots_and_toasts() {
    let device = Device {
        id: "d".into(),
        info: DeviceInfo {
            name: "Wheel".into(),
            kind: "Wheel".into(),
            used_for: String::new(),
            state: DeviceState::NotSetUp,
        },
    };
    let slot = Slot { id: "s".into(), name: "Slot 1".into(), saved: None, picture: None };
    let groups = vec![Group::new("", vec![Entry::Device(device)])];
    let mut r = Rig::new(Screen { layout: Layout::Page(Page { groups, ..Page::default() }), over: None });
    assert_eq!(r.pad(Nav::Accept), vec![Event::Device("d".into(), 0)]);
    r.pad(Nav::Right);
    assert_eq!(r.pad(Nav::Accept), vec![Event::Device("d".into(), 1)]);
    let side = SidePanel { blocks: vec![vec![Entry::Slot(slot)]], ..SidePanel::default() };
    r.screen = Screen { layout: Layout::Side(side), over: None };
    r.idle().idle();
    assert_eq!(r.pad(Nav::Accept), vec![Event::Slot("s".into())]);
    let toast = Toast { word: "Saved".into(), text: "there.".into(), button: Some("Undo".into()) };
    r.kit.toast(&r.ctx.clone(), toast);
    r.idle().idle();
    let undo = r.find("Undo");
    assert_eq!(r.click(undo), vec![Event::ToastButton]);
    r.time += 6.0;
    r.idle();
    assert!(!r.kit.log.texts.iter().any(|t| t.text == "Undo"), "a toast goes by itself");
}
