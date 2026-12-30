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
        // (A dock cell stacks its name over its value: its own tests.)
        for r in log.rows.iter().filter(|r| r.kind != "cell") {
            kinds.insert(r.kind);
            // Each grid's own numbers, the same for every kind and state.
            let pad = r.name_left - r.rect.left();
            let end = r.rect.right() - r.value_end;
            if r.kind != "slot" {
                let slot = grid::SLOT * s;
                let page = close(pad, grid::NAME_PAD * s) && close(end, grid::VALUE_PAD * s + slot);
                let side = close(pad, grid::SIDE_NAME_PAD * s) && close(end, grid::SIDE_VALUE_PAD * s + slot);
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
            if let Some(r) = log.rows.iter().find(|r| r.rect == t.within && r.kind != "slot" && r.kind != "cell") {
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
fn group_headings_and_card_titles_stand_on_the_name_edge() {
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

/// Every page and step page stands in one frame, at every size: what is
/// painted on its left starts on one line, what is on its right ends on one.
#[test]
fn a_pages_text_shares_one_left_and_one_right_edge() {
    let mut pages = 0;
    every(|at, scene, log, _, s| {
        let (head, narrow_values) = match &scene.screen.layout {
            Layout::Page(p) if scene.screen.over.is_none() && scene.open.is_none() && scene.toasts.is_empty() => {
                (&p.who, true)
            }
            Layout::Steps(p) if scene.screen.over.is_none() && scene.open.is_none() && scene.toasts.is_empty() => {
                (&p.who, false)
            }
            _ => return,
        };
        pages += 1;
        let size = SIZES.into_iter().find(|z| at.ends_with(&format!("{}x{}", z.0, z.1))).expect("a size in the name");
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0 as f32, size.1 as f32));
        let (left, right) = grid::frame(screen, s);
        let narrow = screen.width() / s < grid::NARROW;
        // A glyph's ink stands a little inside its advance.
        let ink = |a: f32, b: f32| (a - b).abs() < 2.5 * s;
        // Nothing of the frame's starts left of it but rows, cards and rings.
        for t in &log.texts {
            assert!(t.ink.left() > left - 1.0, "{at}: {:?} starts left of the frame", t.text);
            assert!(t.ink.right() < right + 1.0, "{at}: {:?} ends right of the frame", t.text);
        }
        for r in &log.painted {
            let out = (grid::NAME_PAD + 6.0) * s;
            let full = r.width() >= screen.width() - 1.0;
            assert!(full || (r.left() > left - out && r.right() < right + out), "{at}: {r:?} is outside the frame");
        }
        let first = |xs: &mut dyn Iterator<Item = f32>| xs.fold(f32::MAX, f32::min);
        let rows = first(&mut log.rows.iter().map(|r| r.name_left));
        // (A page whose list has no heading: the detail panel's boxes have their own.)
        let in_list = |x: &f32| !matches!(scene.screen.layout, Layout::Page(_)) || *x < screen.center().x;
        let headings = first(&mut log.headings.iter().copied().filter(in_list));
        match &scene.screen.layout {
            Layout::Steps(p) => {
                // Rows and headings may be the second column's: the prompt
                // stands on the frame's edge.
                let prompt = log.texts.iter().find(|t| p.prompt.starts_with(t.text.as_str()) && !t.text.is_empty());
                assert!(prompt.is_none_or(|t| ink(t.ink.left(), left)), "{at}: the prompt is not at {left}");
                assert!(rows > left - 1.0 && headings > left - 1.0, "{at}: {rows} {headings} left of {left}");
            }
            _ => {
                assert!(log.rows.is_empty() || close(rows, left), "{at}: names at {rows}, the frame at {left}");
                assert!(headings == f32::MAX || close(headings, left), "{at}: a heading at {headings}, not {left}");
            }
        }
        // The heading (or at 4:3 the first tab's cap) and the first hint.
        let bar = |top: bool| {
            let band = |r: &&Rect| {
                let y = r.center().y;
                if top {
                    y < grid::BAR_H * s && r.width() < screen.width() / 2.0
                } else {
                    y > screen.bottom() - grid::HINT_H * s && r.width() < screen.width() / 2.0
                }
            };
            first(&mut log.painted.iter().filter(band).map(|r| r.left()))
        };
        for (what, x) in [("the bar", bar(true)), ("the hints", bar(false))] {
            assert!(x == f32::MAX || ink(x, left), "{at}: {what} starts at {x}, not {left}");
        }
        if let Some(t) = log.texts.iter().find(|t| !head.is_empty() && &t.text == head && t.ink.top() < grid::BAR_H * s)
        {
            assert!(ink(t.ink.right(), right), "{at}: {head:?} ends at {}, not {right}", t.ink.right());
        }
        if narrow && narrow_values && !log.rows.is_empty() {
            let end = log.rows.iter().map(|r| r.value_end).fold(0.0, f32::max);
            let edge = right - grid::SLOT * s;
            assert!(close(end, edge), "{at}: values end at {end}, not {edge}");
        }
        if let (Layout::Page(p), false) = (&scene.screen.layout, narrow) {
            let panel = page::columns(screen, s, p.stage).1.expect("a detail panel");
            assert!(close(panel.right(), right), "{at}: the panel");
            if p.preview.is_some() || p.meters.is_some() {
                let edge =
                    log.painted.iter().filter(|r| panel.contains(r.center())).map(|r| r.right()).fold(0.0, f32::max);
                assert!((edge - right).abs() < 1.5 * s, "{at}: the panel's boxes end at {edge}, not {right}");
            }
        }
    });
    assert!(pages >= 6 * SIZES.len(), "{pages}");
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
            assert!(close(r.value_end, r.rect.right() - (grid::VALUE_PAD + grid::SLOT) * s), "{size:?}: {}", r.kind);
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
            if r.kind != "slot" && r.kind != "cell" && r.value_start < r.value_end {
                assert!(r.name_right + 4.0 * s <= next, "{at}: the name of {} runs into its value", r.id);
            }
        }
    });
}

#[test]
fn nothing_that_carries_meaning_is_under_16_points() {
    every(|at, scene, log, painted, s| {
        for t in &log.texts {
            let least = if t.role == Role::Cap { grid::CAP_SIZE } else { grid::TEXT };
            assert!(t.size >= least, "{at}: {:?} is {} points", t.text, t.size);
        }
        // Every text on screen went through the kit's pen, so none escaped
        // the check above.
        for (text, size) in painted {
            let known = log.texts.iter().any(|t| &t.text == text);
            // (A page's figure is the caller's, and drawn by it.)
            let known = known || scene.figure.as_ref().is_some_and(|f| f.draws(text));
            assert!(known, "{at}: {text:?} was painted past the pen");
            assert!(*size >= grid::CAP_SIZE * s - 0.01, "{at}: {text:?} is {size} screen points at scale {s}");
        }
    });
}

/// What stands under a figure in the detail panel ends over the hint bar.
#[test]
fn the_panel_under_a_figure_fits() {
    let mut seen = 0;
    for scene in gallery::scenes().into_iter().filter(|s| s.figure.is_some()) {
        let Layout::Page(p) = &scene.screen.layout else { continue };
        for size in SIZES {
            let (log, _, s) = lay(&scene, size);
            let full = Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0 as f32, size.1 as f32));
            let Some(panel) = page::columns(full, s, p.stage).1 else { continue };
            let foot = full.bottom() - grid::HINT_H * s;
            for t in log
                .texts
                .iter()
                .filter(|t| t.within.left() >= panel.left() && t.within.top() < foot && t.role != Role::Cap)
            {
                assert!(t.ink.bottom() <= foot, "{} at {size:?}: {:?} is cut", scene.name, t.text);
                seen += 1;
            }
        }
    }
    assert!(seen > 0);
}

#[test]
fn descenders_are_not_clipped() {
    let mut seen = false;
    every(|at, _, log, _, _| {
        // (Text with no ink has no box to hold.)
        for t in log.texts.iter().filter(|t| !t.text.trim().is_empty()) {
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
            // The rows' column is the list's less its own room.
            if !stage && !narrow && screen.width() / s >= 1280.0 {
                assert!(close(list.width(), (grid::LIST_W + 2.0 * crate::focus::LIST_PAD) * s), "{size:?}");
            }
        }
    }
}

#[test]
fn exactly_one_item_is_focused_and_all_seven_sections_show() {
    every(|at, scene, log, _, _| {
        // (A scan's page has nothing to focus: B stops it.)
        if matches!(&scene.screen.layout, Layout::Start(p) if p.rows.is_empty()) {
            return;
        }
        // (A hidden dock is its hint bar: nothing to focus.)
        if matches!(&scene.screen.layout, Layout::Dock(d) if d.hidden) {
            return;
        }
        // (A game's notice over the running game: the game has the input.)
        if matches!(scene.screen.layout, Layout::Under) && scene.screen.over.is_none() {
            return;
        }
        assert_eq!(log.focused.len(), 1, "{at}");
        // All of it in view (a list scrolls to it).
        let (item, clip) = log.focused[0];
        assert!(clip.expand(0.6).contains_rect(item), "{at}: the focused item {item:?} is cut by {clip:?}");
        // (A cover's edge is outside it, in the frame's margin.)
        if scene.name.starts_with("launcher-wall") {
            let edge = clip.x_range().contains(item.left() - 2.0) && clip.x_range().contains(item.right() + 2.0);
            assert!(edge, "{at}: the edge of {item:?} is cut by {clip:?}");
        }
        if let Layout::Page(p) = &scene.screen.layout {
            for tab in &p.sections {
                assert!(log.texts.iter().any(|t| t.text == tab.label && !t.elided), "{at}: {}", tab.label);
            }
            let who = p.who.is_empty() || log.texts.iter().any(|t| t.text == p.who && !t.elided);
            assert!(who, "{at}: {}", p.who);
        }
    });
}

#[test]
fn every_row_of_a_long_page_comes_into_view_whole_with_some_of_the_next() {
    let rows = |from: usize, n: usize| {
        (from..from + n)
            .map(|i| Entry::Row(Row::switch(&format!("r{i}"), &format!("Row {i}"), ["Off", "On"], 0)))
            .collect()
    };
    let groups =
        vec![Group::new("First", rows(0, 9)), Group::new("Second", rows(9, 9)), Group::new("Third", rows(18, 6))];
    let sections = vec![Tab::new("One"), Tab::new("Two")];
    let sub_tabs = vec![Tab::new("A"), Tab::new("B")];
    let mut all = Vec::new();
    for size in SIZES {
        let layout = Layout::Page(Page {
            sections: sections.clone(),
            sub_tabs: sub_tabs.clone(),
            groups: groups.clone(),
            ..Page::default()
        });
        let mut r = Rig::new(Screen { layout, over: None });
        r.size = vec2(size.0 as f32, size.1 as f32);
        r.ctx = gallery::context(r.size);
        r.kit = Kit::default();
        r.idle().idle();
        let s = theme::scale_for(size.1 as f32);
        let mut bad = Vec::new();
        for (step, nav) in (1..24).map(|i| (i, Nav::Down)).chain((0..23).rev().map(|i| (i, Nav::Up))) {
            r.pad(nav);
            for _ in 0..8 {
                r.idle();
            }
            let (item, clip) = r.kit.log.focused[0];
            let ring = item.expand(crate::focus::LIST_PAD * s - 0.6);
            // Where the list goes on, the ring is clear of the faded edge,
            // and the next row starts under it.
            let fade = crate::focus::FADE_H * s;
            let (down, up) = (if step < 23 { fade } else { 0.0 }, if step > 0 { fade } else { 0.0 });
            let cut_below = ring.bottom() > clip.bottom() - down + 0.6;
            let cut_above = ring.top() < clip.top() + up - 0.6;
            if cut_below || cut_above {
                bad.push(format!(
                    "row {step} {nav:?}: {:.1}..{:.1} in {:.1}..{:.1}",
                    item.top(),
                    item.bottom(),
                    clip.top(),
                    clip.bottom()
                ));
            }
        }
        all.extend(bad.into_iter().map(|b| format!("{size:?} {b}")));
    }
    assert!(all.is_empty(), "{all:#?}");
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
        Row::stepper("stepper", "Stepper", &["One", "Two", "Three"], 2).saved_per_game(),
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
        board: None,
        open: None,
        toasts: Vec::new(),
        pad: None,
        figure: None,
        front: None,
        art: Vec::new(),
    }
}

struct Rig {
    ctx: Context,
    kit: Kit,
    screen: Screen,
    size: Vec2,
    time: f64,
    held: f32,
    repeat: bool,
    triggers: [bool; 2],
}

impl Rig {
    fn new(screen: Screen) -> Rig {
        let size = vec2(1280.0, 720.0);
        let mut rig = Rig {
            ctx: gallery::context(size),
            kit: Kit::default(),
            screen,
            size,
            time: 1.0,
            held: 0.0,
            repeat: false,
            triggers: [false; 2],
        };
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
        let Rig { ctx, kit, screen, held, repeat, triggers, .. } = self;
        let mut got = Vec::new();
        let mut out = ctx.run_ui(input, |ui| {
            let pad: Vec<(Nav, bool)> = pad.iter().map(|&n| (n, *repeat)).collect();
            let input = Input { pad: &pad, back_held: *held, triggers: *triggers, from_keys: false, deaf: false };
            got = kit.show(ui.ctx(), screen, &input).events;
        });
        out.textures_delta.clear();
        got
    }

    fn resize(&mut self, size: Vec2) {
        self.size = size;
        self.ctx = gallery::context(size);
        self.kit = Kit::default();
        self.idle().idle();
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
            listening: Some(Listening { prompt: "Press…".into(), ends_with: Ends::AnyKey, hold_back }),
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
    // A new prompt ("now let go") starts the wait again.
    let mut r = listening(false);
    r.time += 8.0;
    assert_eq!(r.frame(&[], Vec::new()), vec![]);
    let Layout::Page(page) = &mut r.screen.layout else { unreachable!("a page") };
    let Entry::Row(row) = &mut page.groups[0].entries[0] else { unreachable!("a row") };
    let Control::Binding { listening: Some(l), .. } = &mut row.control else { unreachable!("listening") };
    l.prompt = "Now let go…".into();
    assert_eq!(r.frame(&[], Vec::new()), vec![]);
    r.time += 8.0;
    assert_eq!(r.frame(&[], Vec::new()), vec![], "16 s in all, 8 since the prompt changed");
    r.time += 3.0;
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
    let changed = Row::stepper("s", "Stepper", &["a", "b", "c"], 0).changed("This game");
    let mut r = Rig::page(vec![changed]);
    let shift = egui::Modifiers::SHIFT;
    let ctrl = egui::Modifiers::COMMAND;
    let save = vec![Event::Remove("s".into())];
    assert_eq!(r.pad(Nav::Saves), save);
    assert_eq!(r.press(egui::Key::S), save);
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
fn x_hands_back_a_games_own_value_and_is_named_only_then() {
    let mut r = Rig::page(vec![
        Row::switch("a", "Every", ["Off", "On"], 0).every_game(),
        Row::switch("c", "Changed", ["Off", "On"], 0).changed("This game"),
    ]);
    let hinted = |r: &Rig| r.kit.log.texts.iter().any(|t| t.text == "Follow Settings");
    assert_eq!(r.pad(Nav::Saves), vec![]);
    assert!(!hinted(&r));
    r.pad(Nav::Down);
    assert!(hinted(&r));
    assert_eq!(r.pad(Nav::Saves), vec![Event::Remove("c".into())]);
}

#[test]
fn hints_follow_the_last_input_and_can_be_clicked() {
    let mut r = Rig::page(kinds_rows());
    r.pad(Nav::Down);
    assert!(!r.kit.log.texts.iter().any(|t| t.text == "Esc"));
    r.press(egui::Key::ArrowUp);
    let esc = r.find("Esc");
    assert_eq!(r.click(esc), vec![Event::Back]);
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
            back: Default::default(),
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
fn a_question_starts_on_the_safe_answer() {
    let over = Over::Question(Question {
        title: "Sure?".into(),
        sentence: "It is erased.".into(),
        buttons: ["Erase".into(), "Keep".into()],
        safe: 1,
        ..Question::default()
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
    assert!(r.kit.st.typing.is_none(), "a click on the name only focuses");
    let value = r.find("/a");
    r.click(value);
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
            start: None,
            title: "Save".into(),
            query: query.map(String::from),
            items: vec![
                ListItem::Row(OverRow::switch("all", "All rows", ["Off", "On"], 0)),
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
    let slot = Slot { id: "s".into(), name: "Slot 1".into(), saved: None, picture: None, accept: None };
    let groups = vec![Group::new("", vec![Entry::Device(device)])];
    let mut r = Rig::new(Screen { layout: Layout::Page(Page { groups, ..Page::default() }), over: None });
    assert_eq!(r.pad(Nav::Accept), vec![Event::Device("d".into(), 0)]);
    r.pad(Nav::Right);
    assert_eq!(r.pad(Nav::Accept), vec![Event::Device("d".into(), 1)]);
    let side = SidePanel { blocks: vec![vec![Entry::Slot(slot)]], ..SidePanel::default() };
    r.screen = Screen { layout: Layout::Side(side), over: None };
    r.idle().idle();
    assert_eq!(r.pad(Nav::Accept), vec![Event::Slot("s".into())]);
    let toast = Toast { id: "saved".into(), word: "Saved".into(), text: "there.".into(), button: Some("Undo".into()) };
    r.kit.toast(&r.ctx.clone(), toast);
    r.idle().idle();
    // (The hint bar names it too, drawn before the toast.)
    let undo = r.kit.log.texts.iter().rfind(|t| t.text == "Undo").expect("the toast's button").ink.center();
    assert_eq!(r.click(undo), vec![Event::ToastButton("saved".into())]);
    assert!(!r.kit.log.texts.iter().any(|t| t.text == "Undo"), "pressed, it goes");
    let toast = Toast { id: "saved".into(), word: "Saved".into(), text: "there.".into(), button: Some("Undo".into()) };
    r.kit.toast(&r.ctx.clone(), toast.clone());
    r.idle().idle();
    let body = r.find("Saved there.");
    assert_eq!(r.click(body), vec![]);
    r.idle();
    assert!(!r.kit.log.texts.iter().any(|t| t.text == "Undo"), "a click puts it away");
    r.kit.toast(&r.ctx.clone(), toast);
    r.idle().idle();
    r.time += 6.0;
    r.idle();
    assert!(!r.kit.log.texts.iter().any(|t| t.text == "Undo"), "a toast goes by itself");
}

/// Toasts stand at the page's foot, over the hint bar (and the help lines at
/// 4:3), and never on the row with focus.
#[test]
fn toasts_keep_off_the_focused_row() {
    let rows: Vec<Row> = (0..30)
        .map(|i| {
            Row::new(
                &format!("r{i}"),
                &format!("Row {i}"),
                Control::Switch { names: ["Off".into(), "On".into()], at: 0 },
            )
        })
        .collect();
    let meter =
        |i| Meter { label: format!("Axis {i}"), value: 0.0, centred: true, reading: "0".into(), watched: false };
    let meters = Meters { title: "Now".into(), meters: (0..6).map(meter).collect() };
    let mut fewer = false;
    for (size, meters) in SIZES.into_iter().flat_map(|s| [(s, None), (s, Some(&meters))]) {
        let mut r = Rig::page(rows.clone());
        if let Layout::Page(p) = &mut r.screen.layout {
            p.meters = meters.cloned();
        }
        r.size = vec2(size.0 as f32, size.1 as f32);
        r.ctx = gallery::context(r.size);
        r.idle().idle();
        let s = theme::scale_for(r.size.y);
        let (mut low, mut high) = (0, 0);
        for i in 0..30 {
            let toast =
                |id: &str| Toast { id: id.into(), word: "New".into(), text: "one.".into(), button: Some("Go".into()) };
            r.kit.toast(&r.ctx.clone(), toast("a"));
            r.kit.toast(&r.ctx.clone(), toast("b"));
            r.kit.toast(&r.ctx.clone(), toast("c"));
            r.idle().idle();
            let row = r.kit.log.focused[0].0;
            let toasts: Vec<Rect> = r.kit.log.texts.iter().filter(|t| t.text == "New one.").map(|t| t.within).collect();
            assert!(!toasts.is_empty(), "{size:?} row {i}: none shows");
            fewer |= toasts.len() < 3;
            for t in &toasts {
                assert!(!t.intersects(row), "{size:?} row {i}: {t:?} on {row:?}");
                assert!(t.bottom() <= r.size.y - grid::HINT_H * s, "{size:?} row {i}: {t:?}");
            }
            if toasts[0].top() > (page::UNDER_TABS + 1.0) * s {
                low += 1
            } else {
                high += 1
            }
            r.pad(Nav::Down);
        }
        assert!(low > 0 && high > 0, "{size:?}: {low} at the foot, {high} at the top");
    }
    assert!(fewer, "a short list has room for some only");
}

/// At 4:3 folded meters give their room to the list.
#[test]
fn folded_meters_leave_room_for_rows() {
    let meter = Meter { label: "Axis".into(), value: 0.0, centred: true, reading: "0".into(), watched: false };
    let meters = Meters { title: "Now".into(), meters: vec![meter; 6] };
    let rows = (0..30).map(|i| Row::info(&format!("r{i}"), &format!("Row {i}"), "").help("Help.")).map(Entry::Row);
    let groups = vec![Group::new("Rows", rows.collect())];
    let whole = |folded: bool| {
        let page = Page {
            groups: groups.clone(),
            meters: Some(meters.clone()),
            meters_folded_narrow: folded,
            ..Page::default()
        };
        let (log, _, _) = lay(&scene_of(Layout::Page(page)), (1024, 768));
        let below = log.texts.iter().filter(|t| t.role == Role::Help || t.text == "NOW");
        let foot = below.map(|t| t.ink.top()).fold(f32::MAX, f32::min);
        assert_eq!(log.texts.iter().any(|t| t.text == "Axis"), !folded);
        log.rows.iter().filter(|r| r.rect.bottom() < foot).count()
    };
    assert!(whole(true) >= whole(false) + 2, "{} and {}", whole(true), whole(false));
    assert!(whole(true) >= 7, "{}", whole(true));
}

/// On a short window meters nobody waits on give way, on a page and in a
/// game's sheet: four rows of the list are there to see.
#[test]
fn a_short_window_keeps_four_rows_over_the_meters() {
    let meter = Meter { label: "Axis".into(), value: 0.0, centred: true, reading: "0".into(), watched: false };
    let meters = Meters { title: "Now".into(), meters: vec![meter; 6] };
    let rows = (0..30).map(|i| Row::info(&format!("r{i}"), &format!("Row {i}"), "").help("Help.")).map(Entry::Row);
    let groups = vec![Group::new("Rows", rows.collect())];
    let sheet = Sheet { title: "A game".into(), facts: "Only this game".into(), ..Sheet::default() };
    let bannered = Sheet { banner: "These are the cabinet's own settings.".into(), ..sheet.clone() };
    for (sheet, needed) in [(None, false), (Some(sheet.clone()), false), (Some(bannered), false), (None, true)] {
        let what = format!("sheet {}, needed {needed}", sheet.is_some());
        let page = Page {
            groups: groups.clone(),
            meters: Some(meters.clone()),
            meters_needed: needed,
            sections: vec![Tab::new("One"), Tab::new("Two")],
            sub_tabs: vec![Tab::new("A"), Tab::new("B")],
            sheet: sheet.map(Box::new),
            ..Page::default()
        };
        let (log, _, _) = lay(&scene_of(Layout::Page(page)), (852, 480));
        assert_eq!(log.texts.iter().any(|t| t.text == "Axis"), needed, "{what}");
        if !needed {
            let help = log.texts.iter().filter(|t| t.role == Role::Help);
            let foot = help.map(|t| t.ink.top()).fold(f32::MAX, f32::min);
            let seen = log.rows.iter().filter(|r| r.rect.bottom() < foot).count();
            assert!(seen >= 4, "{what}: {seen} rows");
        }
    }
}

/// A page under the launcher's header that is only seen leaving has no hint
/// bar of its own: the next place's stands still below it.
#[test]
fn a_leaving_page_draws_no_hint_bar() {
    let row = Row::info("r", "A row", "").help("Help.");
    let page = Page { groups: vec![Group::new("Rows", vec![Entry::Row(row)])], ..Page::default() };
    let screen = Screen { layout: Layout::Page(page), over: None };
    let ctx = gallery::context(vec2(1280.0, 720.0));
    let mut kit = Kit::default();
    let mut bar = |leaving: bool| {
        kit.set_below_header(Some(0.0));
        kit.set_leaving(leaving);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 720.0))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            kit.show(ui.ctx(), &screen, &Input::default());
        });
        out.textures_delta.clear();
        kit.log.texts.iter().any(|t| t.ink.top() > 672.0)
    };
    assert!(bar(false) && !bar(true));
}

// ---- who has the keys ----

fn key_event(key: egui::Key, pressed: bool) -> egui::Event {
    egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE }
}

/// The player, as the ownership rule says: Esc opens its menu; while the menu
/// is up it closes on the kit's Back alone.
#[test]
fn open_overlay_close_leaves_each_press_with_one_owner() {
    let mut r = Rig::page(kinds_rows());
    r.kit.hide();
    let esc = vec![key_event(egui::Key::Escape, true)];
    // The Esc that opens the menu reaches egui's first frame of it.
    assert_eq!(r.frame(&[Nav::Back, Nav::Accept], esc), vec![], "the first frame takes no input");
    r.frame(&[], vec![key_event(egui::Key::Escape, false)]);
    assert!(!r.kit.holds_keys());
    r.to("list");
    r.press(egui::Key::Enter);
    r.idle();
    assert!(r.kit.holds_keys(), "an overlay");
    assert_eq!(r.press(egui::Key::Escape), vec![], "Esc closes the list, not the menu");
    assert!(!r.kit.holds_keys());
    r.to("text");
    r.press(egui::Key::Enter);
    assert!(r.kit.holds_keys(), "typing");
    assert_eq!(r.press(egui::Key::Escape), vec![]);
    assert!(!r.kit.holds_keys());
    assert_eq!(r.press(egui::Key::Escape), vec![Event::Back], "now the caller closes");
}

#[test]
fn a_screen_that_was_away_takes_no_input_on_its_first_frame() {
    let mut r = Rig::page(kinds_rows());
    r.press(egui::Key::Enter);
    // Frames with no kit in them: it notices by itself.
    for _ in 0..3 {
        r.time += 0.1;
        let input = egui::RawInput { time: Some(r.time), ..Default::default() };
        let mut out = r.ctx.run_ui(input, |_| {});
        out.textures_delta.clear();
    }
    assert_eq!(r.frame(&[Nav::Back], vec![key_event(egui::Key::Enter, true)]), vec![]);
}

// ---- focus from the caller ----

#[test]
fn the_caller_can_focus_a_row_across_a_change_of_page() {
    let mut r = Rig::page(kinds_rows());
    r.kit.focus("binding");
    r.idle().idle();
    assert_eq!(r.on(), "binding");
    if let Layout::Page(p) = &mut r.screen.layout {
        p.section = 2;
    }
    r.kit.focus("link");
    r.idle().idle();
    assert_eq!(r.on(), "link");
}

#[test]
fn a_focus_target_that_comes_a_frame_late_is_still_focused_unless_the_player_moved() {
    let rows = |ids: &[&str]| ids.iter().map(|id| Row::info(id, id, "")).collect::<Vec<_>>();
    for moved in [false, true] {
        let mut r = Rig::page(rows(&["a", "b"]));
        r.kit.focus("late");
        // The first frame after the screen was away, and it is not there yet.
        r.kit.hide();
        r.idle().idle();
        if moved {
            r.pad(Nav::Down);
        }
        r.screen = Rig::page(rows(&["a", "b", "late"])).screen;
        r.idle().idle();
        assert_eq!(r.on(), if moved { "b" } else { "late" });
    }
}

#[test]
fn back_on_a_step_is_the_step_before_or_out_as_the_page_says() {
    for (back, event, words) in
        [(StepBack::Leave, Event::Back, "Leave"), (StepBack::PreviousStep, Event::PreviousStep, "Previous step")]
    {
        let steps = Steps { steps: vec!["a".into(), "b".into()], at: 1, back, ..Steps::default() };
        let mut r = Rig::new(Screen { layout: Layout::Steps(steps), over: None });
        assert!(r.kit.log.texts.iter().any(|t| t.text == words), "{words}");
        assert_eq!(r.pad(Nav::Back), vec![event.clone()]);
        assert_eq!(r.press(egui::Key::Escape), vec![event]);
    }
}

#[test]
fn game_inputs_are_beyond_the_row_limit_and_a_setting_twice_on_a_page_is_not_allowed() {
    let binding = |i: usize| {
        let control = Control::Binding { input: "A".into(), gone: false, listening: None, options: Vec::new() };
        Entry::Row(Row::new(&format!("b{i}"), "Input", control).help("Help."))
    };
    let setting = |id: &str| Entry::Row(Row::switch(id, "Setting", ["Off", "On"], 0).help("Help."));
    let page = |groups: Vec<Group>| Screen { layout: Layout::Page(Page { groups, ..Page::default() }), over: None };
    let mut groups: Vec<Group> =
        (0..5).map(|g| Group::new("G", (0..6).map(|i| binding(g * 6 + i)).collect())).collect();
    groups.push(Group::new("Settings", vec![setting("s"), Entry::Row(Row::link("l", "Link", "").help("Help."))]));
    assert_eq!(super::limits::problems(&[page(groups)], &[]), Vec::<String>::new());
    let twice = page(vec![Group::new("G", vec![setting("s"), setting("s")])]);
    let got = super::limits::problems(&[twice], &[]).join("\n");
    assert!(got.contains("already on"), "{got}");
}

#[test]
fn the_focus_follows_vanishing_and_reordered_rows() {
    let row = |id: &str| Row::info(id, id, "");
    let mut r = Rig::page(vec![row("a"), row("b"), row("c")]);
    r.pad(Nav::Down);
    let page = |rows: Vec<Row>| Rig::page(rows).screen;
    r.screen = page(vec![row("c"), row("a"), row("b")]);
    r.idle().idle();
    assert_eq!(r.on(), "b", "it follows the row");
    r.screen = page(vec![row("c"), row("a")]);
    r.idle().idle();
    assert_eq!(r.on(), "a", "gone: the one in its place");
}

#[test]
fn the_list_scrolls_when_the_focused_row_moves() {
    let rows = |n: usize| (0..n).map(|i| Row::info(&format!("r{i}"), &format!("Row {i}"), "")).collect::<Vec<_>>();
    let mut r = Rig::page(rows(12));
    r.to("r8");
    let mut more = rows(30);
    // The focused row is now far down the list.
    more.rotate_left(20);
    r.screen = Rig::page(more).screen;
    for _ in 0..4 {
        r.idle();
    }
    assert_eq!(r.on(), "r8");
    let (item, clip) = r.kit.log.focused[0];
    assert!(clip.expand(0.6).contains_rect(item), "{item:?} cut by {clip:?}");
}

#[test]
fn several_presses_in_a_frame_act_in_order() {
    let mut r = Rig::page(kinds_rows());
    assert_eq!(r.frame(&[Nav::Down, Nav::Accept], Vec::new()), set("switch", 1));
    r.idle();
    assert_eq!(r.frame(&[Nav::Up, Nav::Accept], Vec::new()), set("stepper", 0));
}

#[test]
fn a_held_direction_stops_at_the_ends() {
    let mut r = Rig::page(kinds_rows());
    r.repeat = true;
    assert_eq!(r.pad(Nav::Up), vec![]);
    assert_eq!(r.on(), "stepper", "no wrap");
    assert_eq!(r.pad(Nav::Right), vec![], "already last");
    r.repeat = false;
    assert_eq!(r.pad(Nav::Right), set("stepper", 0), "a fresh press wraps");
}

#[test]
fn an_armed_row_that_becomes_unavailable_disarms() {
    let mut r = Rig::page(vec![Row::action("reset", "Reset", "", true)]);
    r.pad(Nav::Accept);
    let was = r.screen.clone();
    r.screen = Rig::page(vec![Row::action("reset", "Reset", "", true).unavailable("Not now")]).screen;
    r.idle();
    r.screen = was;
    r.idle();
    assert_eq!(r.pad(Nav::Accept), vec![], "it arms again");
}

#[test]
fn a_slider_with_its_ends_crossed_does_not_panic() {
    let s = Slider { min: 5.0, max: 1.0, step: 0.0, value: 3.0, ..Slider::default() };
    assert_eq!(super::rows::quantize(9.0, &s), 5.0);
}

// ---- listening ----

#[test]
fn keys_and_clicks_are_dead_around_a_wait_for_an_input() {
    let binding = |listening| Control::Binding { input: "x".into(), gone: false, listening, options: Vec::new() };
    let wait = Some(Listening { prompt: "Press…".into(), ends_with: Ends::AnyKey, hold_back: false });
    let rows = |l| vec![Row::new("b", "Brake", binding(l)), Row::switch("s", "Switch", ["Off", "On"], 0)];
    let mut r = Rig::page(rows(None));
    let waiting = Rig::page(rows(wait)).screen;
    let calm = r.screen.clone();
    r.screen = waiting;
    r.idle();
    let on = r.find("On");
    assert_eq!(r.click(on), vec![], "a click elsewhere does nothing");
    assert_eq!(r.on(), "b");
    // The key that was bound is still down when the wait ends.
    r.screen = calm;
    r.frame(&[], vec![key_event(egui::Key::Enter, true)]);
    assert_eq!(r.frame(&[], vec![key_event(egui::Key::ArrowDown, true)]), vec![]);
    assert_eq!(r.on(), "b", "nothing until all are up");
    r.frame(&[], vec![key_event(egui::Key::Enter, false), key_event(egui::Key::ArrowDown, false)]);
    r.press(egui::Key::ArrowDown);
    assert_eq!(r.on(), "s");
}

// ---- the field ----

#[test]
fn the_field_takes_paste_the_caret_and_events_in_order() {
    let mut r = Rig::page(vec![Row::text("folder", "Folder", "/a")]);
    r.press(egui::Key::Enter);
    r.idle();
    r.frame(&[], vec![egui::Event::Paste("/roms".into())]);
    r.press(egui::Key::Home);
    r.press(egui::Key::ArrowRight);
    r.frame(&[], vec![egui::Event::Text("x".into())]);
    r.press(egui::Key::End);
    // Text, then Enter, then text in one frame: the last is after the end.
    let got = r.frame(
        &[],
        vec![egui::Event::Text("!".into()), key_event(egui::Key::Enter, true), egui::Event::Text("?".into())],
    );
    assert_eq!(got, vec![Event::Set("folder".into(), Value::Text("/xa/roms!".into()))]);
}

#[test]
fn a_long_path_shows_its_tail() {
    let path = format!("/home/player/{}/last-folder", "a-very-long-folder-name/".repeat(6));
    let mut r = Rig::page(vec![Row::text("folder", "Folder", &path)]);
    let shown = |r: &Rig| {
        let t = r.kit.log.texts.iter().find(|t| t.text.ends_with("last-folder")).expect("the path");
        (t.text.clone(), t.ink, t.within)
    };
    assert!(shown(&r).0.starts_with('…'));
    r.press(egui::Key::Enter);
    r.idle().idle();
    let (text, ink, within) = shown(&r);
    assert_eq!(text, path, "the field holds it all");
    assert!(within.expand(0.6).contains_rect(ink), "and shows the end of it");
    assert!(ink.right() > within.right() - 60.0);
}

// ---- the mouse ----

fn button_event(at: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

/// Press at `from`, move to `to`, let go.
fn drag(r: &mut Rig, from: egui::Pos2, to: egui::Pos2) -> Vec<Event> {
    let mut got = r.frame(&[], vec![egui::Event::PointerMoved(from)]);
    got.extend(r.frame(&[], vec![button_event(from, true)]));
    got.extend(r.frame(&[], vec![egui::Event::PointerMoved(to)]));
    got.extend(r.frame(&[], vec![button_event(to, false)]));
    r.idle();
    got
}

#[test]
fn a_drag_begun_on_the_track_reaches_the_end_and_one_from_the_name_does_nothing() {
    let slider = Slider { min: 0.0, max: 10.0, step: 1.0, value: 5.0, ..Slider::default() };
    let mut r = Rig::page(vec![Row::info("first", "First", ""), Row::new("slider", "Slider", Control::Slider(slider))]);
    let row = r.kit.log.rows.iter().find(|x| x.id == "slider").unwrap().clone();
    let y = row.rect.center().y;
    // Far past the end, off the row altogether.
    let got = drag(&mut r, pos2(row.value_start + 40.0, y), pos2(2000.0, y + 300.0));
    assert_eq!(got.last(), Some(&Event::Set("slider".into(), Value::Number(10.0))), "{got:?}");
    assert_eq!(r.on(), "slider", "pressing focuses it");
    let got = drag(&mut r, pos2(row.name_left + 5.0, y), pos2(row.value_start + 40.0, y));
    assert_eq!(got, vec![]);
}

#[test]
fn a_click_on_a_rows_name_only_focuses_it() {
    let mut r = Rig::page(kinds_rows());
    for name in ["Switch", "Stepper", "List", "Binding", "Text"] {
        let at = r.find(name);
        assert_eq!(r.click(at), vec![], "{name}");
        assert!(r.kit.st.open.is_none() && r.kit.st.typing.is_none(), "{name}");
        assert_eq!(r.on(), name.to_lowercase());
    }
}

#[test]
fn the_wheel_adds_up_to_lines() {
    let lines: Vec<String> = (0..40).map(|n| format!("Line {n}")).collect();
    let block = StepBlock::Text(TextBlock { id: "t".into(), title: "T".into(), lines: lines.into() });
    let steps = Steps { columns: vec![vec![block]], ..Steps::default() };
    let mut r = Rig::new(Screen { layout: Layout::Steps(steps), over: None });
    let at = r.find("Line 2");
    r.frame(&[], vec![egui::Event::PointerMoved(at)]);
    // A trackpad's small turns, each under a line.
    for _ in 0..20 {
        r.frame(
            &[],
            vec![egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, -6.0),
                phase: egui::TouchPhase::Move,
                modifiers: egui::Modifiers::NONE,
                source: egui::MouseWheelSource::Unknown,
            }],
        );
    }
    for _ in 0..30 {
        r.idle();
    }
    let at = r.kit.st.scrolled["t"];
    assert!((3..=7).contains(&at), "{at} lines");
}

// ---- the dock ----

fn dock_of(cells: Vec<Row>) -> Dock {
    Dock {
        tabs: vec!["Look".into(), "Light".into()],
        cells,
        triggers: Some("Compare".into()),
        sweeps: true,
        back: "Back".into(),
        scope: "Game · kept for this game".into(),
        ..Dock::default()
    }
}

fn dock_screen(dock: Dock) -> Screen {
    Screen { layout: Layout::Dock(dock), over: None }
}

/// A stepper, a slider at its top, a switch and a long list.
fn dock_four() -> Vec<Row> {
    let long = ["aa", "bb", "cc", "dd", "ee", "ff", "gg"];
    let top = Slider { min: 0.0, max: 10.0, step: 5.0, value: 10.0, ..Slider::default() };
    vec![
        Row::stepper("a", "Stepper", &["one", "two", "three"], 2).saved_per_game(),
        Row::new("b", "Slider", Control::Slider(top)).saved_per_game(),
        Row::switch("c", "Switch", ["Off", "On"], 0).saved_per_game(),
        Row::list("d", "List", &long, 1).saved_per_game(),
    ]
}

fn dock_rig() -> Rig {
    Rig::new(dock_screen(dock_of(dock_four())))
}

/// N1: left and right walk the cells, up and down change the one focused.
#[test]
fn in_the_dock_left_and_right_walk_and_up_and_down_change() {
    let mut r = dock_rig();
    assert_eq!(r.on(), "a");
    for (nav, to) in [(Nav::Right, "b"), (Nav::Right, "c"), (Nav::Left, "b")] {
        assert_eq!((r.pad(nav), r.on()), (vec![], to.to_string()), "{nav:?}");
    }
    assert_eq!(r.press(egui::Key::ArrowRight), vec![]);
    assert_eq!(r.on(), "c");
    assert_eq!(r.pad(Nav::Up), set("c", 1));
    assert_eq!(r.on(), "c", "a change does not move");
    assert_eq!(r.press(egui::Key::ArrowLeft), vec![]);
    assert_eq!(r.press(egui::Key::ArrowDown), vec![Event::Set("b".into(), Value::Number(5.0))]);
}

/// Up is more, or the next choice; down less, or the one before: pad and keys.
#[test]
fn up_in_the_dock_is_more() {
    let level = Slider { min: 0.0, max: 10.0, step: 1.0, value: 5.0, ..Slider::default() };
    let cells = vec![
        Row::stepper("a", "Stepper", &["one", "two", "three"], 1),
        Row::new("b", "Slider", Control::Slider(level)),
        Row::switch("c", "Switch", ["Off", "On"], 0),
    ];
    let mut r = Rig::new(dock_screen(dock_of(cells)));
    let number = |n| vec![Event::Set("b".into(), Value::Number(n))];
    assert_eq!(r.pad(Nav::Up), set("a", 2));
    assert_eq!(r.pad(Nav::Down), set("a", 0));
    assert_eq!(r.press(egui::Key::ArrowUp), set("a", 2));
    assert_eq!(r.press(egui::Key::ArrowDown), set("a", 0));
    r.pad(Nav::Right);
    assert_eq!(r.pad(Nav::Up), number(6.0));
    assert_eq!(r.pad(Nav::Down), number(4.0));
    r.pad(Nav::Right);
    assert_eq!(r.pad(Nav::Up), set("c", 1));
    assert_eq!(r.pad(Nav::Down), vec![], "off stays off");
    // The hint says it as it is, and a click on it does the same.
    let change = r.find("Change");
    assert_eq!(r.click(change), set("c", 1));
    let setting = r.find("Setting");
    r.pad(Nav::Left);
    r.click(setting);
    assert_eq!(r.on(), "c", "a click on Setting walks on");
    assert!(r.find("Setting").x < r.find("Change").x, "walking is said first");
}

/// The order left and right walk is the order the eye reads: along a line,
/// then the next, wide or narrow; and they stop at the ends.
#[test]
fn the_docks_walk_reads_line_by_line() {
    let ids = ["a", "b", "c", "d", "e"];
    let cells: Vec<Row> = ids.iter().map(|i| Row::switch(i, i, ["Off", "On"], 0)).collect();
    for (size, lines) in [(vec2(1280.0, 720.0), 1), (vec2(1024.0, 768.0), 2)] {
        let mut r = Rig::new(dock_screen(dock_of(cells.clone())));
        r.resize(size);
        let mut seen = vec![r.on()];
        for _ in 1..ids.len() {
            r.pad(Nav::Right);
            seen.push(r.on());
        }
        assert_eq!(seen, ids, "{size:?}");
        r.pad(Nav::Right);
        assert_eq!(r.on(), "e", "{size:?}: the right end stops");
        let at: Vec<Rect> = ids.iter().map(|i| r.kit.row_rect(i).expect("a cell")).collect();
        for pair in at.windows(2) {
            let along = close(pair[0].top(), pair[1].top()) && pair[1].left() > pair[0].right();
            let next = pair[1].top() > pair[0].bottom() && pair[1].left() < pair[0].left();
            assert!(along || next, "{size:?}: {pair:?}");
        }
        let tops = at.windows(2).filter(|p| !close(p[0].top(), p[1].top())).count() + 1;
        assert_eq!(tops, lines, "{size:?}");
        for _ in 0..9 {
            r.pad(Nav::Left);
        }
        assert_eq!(r.on(), "a", "{size:?}: the left end stops");
    }
}

/// N2, N3: the ends stop, and nothing but a cell takes the focus.
#[test]
fn the_dock_walk_stops_at_the_ends_on_cells_only() {
    let mut r = dock_rig();
    r.pad(Nav::Left);
    assert_eq!(r.on(), "a", "Left on the first goes nowhere");
    for _ in 0..9 {
        r.pad(Nav::Right);
    }
    assert_eq!(r.on(), "d", "nothing past the last cell");
    r.press(egui::Key::ArrowRight);
    assert_eq!(r.on(), "d");
    assert!(!r.kit.painted("Hide this") && r.kit.painted("Look"), "the tabs are labels");
}

/// N5: up and down stop at the ends; A steps a short value round.
#[test]
fn dock_values_stop_at_their_ends() {
    let mut r = dock_rig();
    assert_eq!(r.pad(Nav::Up), vec![], "the last choice");
    assert_eq!(r.pad(Nav::Accept), set("a", 0), "A goes round");
    r.pad(Nav::Right);
    assert_eq!(r.pad(Nav::Up), vec![], "the slider's top");
    r.pad(Nav::Right);
    assert_eq!(r.pad(Nav::Down), vec![], "off stays off");
    assert_eq!(r.pad(Nav::Accept), set("c", 1));
}

/// N6: A opens a long list, and B closes it.
#[test]
fn a_opens_a_long_list_in_the_dock() {
    let mut r = dock_rig();
    for _ in 0..3 {
        r.pad(Nav::Right);
    }
    assert_eq!(r.pad(Nav::Accept), vec![]);
    r.idle();
    assert!(r.kit.holds_keys() && r.kit.painted("gg"), "the whole list is up");
    assert!(r.kit.painted("Close"), "and the hint bar says how to leave it");
    r.pad(Nav::Down);
    assert_eq!(r.pad(Nav::Accept), set("d", 2));
    r.pad(Nav::Accept);
    r.idle();
    assert_eq!(r.pad(Nav::Back), vec![]);
    r.idle();
    assert!(!r.kit.holds_keys(), "B closes the list, not the dock");
}

/// N8: a tap on a trigger is Compare on or off, a hold sweeps the divider,
/// from any cell.
#[test]
fn a_trigger_tap_toggles_and_a_hold_sweeps() {
    let mut r = dock_rig();
    r.pad(Nav::Right);
    for (nav, key) in [(Nav::PrevFilter, egui::Key::PageUp), (Nav::NextFilter, egui::Key::PageDown)] {
        assert_eq!(r.pad(nav), vec![Event::Compare(None)], "a press already let go is a tap");
        let got = r.press(key);
        assert_eq!(got, vec![Event::Compare(None)]);
    }
    let hint = r.find("Compare");
    assert_eq!(r.click(hint), vec![Event::Compare(None)], "a click on the hint");
    r.triggers = [false, true];
    let mut got = r.frame(&[Nav::NextFilter], Vec::new());
    assert_eq!(got, vec![], "not yet held");
    for _ in 0..5 {
        got.extend(r.frame(&[], Vec::new()));
    }
    assert!(got.len() >= 2, "{got:?}");
    assert!(got.iter().all(|e| matches!(e, Event::Compare(Some(by)) if *by > 0.0)), "{got:?}");
    r.triggers = [false, false];
    assert_eq!(r.frame(&[], Vec::new()), vec![], "a sweep's end is no tap");
    assert_eq!(r.on(), "b", "the cell keeps the focus");
}

#[test]
fn a_tap_is_reported_on_release() {
    let mut r = dock_rig();
    r.triggers = [true, false];
    assert_eq!(r.frame(&[Nav::PrevFilter], Vec::new()), vec![]);
    r.triggers = [false, false];
    assert_eq!(r.frame(&[], Vec::new()), vec![Event::Compare(None)]);
}

/// N9: hidden, the hint bar says what Y, B and A do there, by name.
#[test]
fn a_hidden_dock_says_where_b_goes() {
    let hidden = Dock { hidden: true, back: "Back to Settings".into(), note: "Game".into(), ..dock_of(dock_four()) };
    let mut r = Rig::new(dock_screen(hidden));
    r.pad(Nav::Up);
    assert!(r.kit.painted("Show the settings") && r.kit.painted("Back to Settings"));
    assert_eq!(r.pad(Nav::Accept), vec![Event::DockHidden(false)]);
    assert_eq!(r.press(egui::Key::Enter), vec![Event::DockHidden(false)]);
    assert_eq!(r.pad(Nav::Continue), vec![Event::DockHidden(false)]);
    assert_eq!(r.press(egui::Key::T), vec![Event::DockHidden(false)]);
    assert_eq!(r.pad(Nav::Back), vec![Event::Back]);
    let hint = r.find("Show the settings");
    assert_eq!(r.click(hint), vec![Event::DockHidden(false)]);
}

/// LB and RB change tab and stop at the ends; Y hides; B leaves.
#[test]
fn the_docks_tabs_stop_at_the_ends() {
    let mut r = dock_rig();
    assert_eq!(r.pad(Nav::PrevGroup), vec![]);
    assert_eq!(r.pad(Nav::NextGroup), vec![Event::SubTab(1)]);
    assert_eq!(r.press(egui::Key::Tab), vec![Event::SubTab(1)]);
    let light = r.find("Light");
    assert_eq!(r.click(light), vec![Event::SubTab(1)]);
    assert_eq!(r.pad(Nav::Continue), vec![Event::DockHidden(true)]);
    assert_eq!(r.pad(Nav::Back), vec![Event::Back]);
    assert_eq!(r.press(egui::Key::Escape), vec![Event::Back]);
}

/// N11: the mouse focuses with a click, changes with the arrows, and a second
/// click on the focused list or switch opens or flips it.
#[test]
fn the_mouse_in_the_dock() {
    let mut r = dock_rig();
    let mid = r.find("Switch") + vec2(0.0, 24.0);
    assert_eq!(r.click(mid), vec![], "the first click focuses");
    assert_eq!(r.on(), "c");
    assert_eq!(r.click(mid), set("c", 1), "the second flips a switch");
    // The arrows stand one over the other: up, more; down, less.
    let arrow = |r: &Rig, id: &str, down: f32| {
        let rect = r.kit.row_rect(id).expect("a cell");
        let s = rect.height() / grid::CELL_H;
        pos2(rect.right() - 16.0 * s, rect.top() + down * s)
    };
    let (more, less) = (arrow(&r, "a", 10.0), arrow(&r, "a", 20.0));
    assert_eq!(r.click(less), set("a", 1));
    assert_eq!(r.on(), "a");
    assert_eq!(r.click(more), vec![], "it stops at the end");
    let list = r.find("List") + vec2(0.0, 24.0);
    assert_eq!(r.click(list), vec![]);
    assert!(!r.kit.holds_keys());
    r.click(list);
    r.idle();
    assert!(r.kit.holds_keys(), "the second click opens the list");
}

/// Six hints at most, Compare never dropped, at every shape.
#[test]
fn the_docks_hint_bar_keeps_six_entries_at_most() {
    let cells = dock_four();
    for size in SIZES {
        for accept in [None, Some("Take photo".to_string())] {
            for (i, row) in cells.iter().enumerate() {
                for source in [Source::Pad, Source::Keys] {
                    let d = Dock { accept: accept.clone(), ..dock_of(cells.clone()) };
                    let layout = Layout::Dock(d);
                    let bar = super::hints::bar(
                        &layout,
                        None,
                        super::hints::Focused::Row(row),
                        source,
                        super::hints::Waiting::No,
                    );
                    assert!(bar.hints.len() <= super::bar::HINTS, "{i} {:?}", bar.hints);
                    assert!(bar.hints.iter().any(|h| h.what == "Compare"));
                    let mut rig = Rig::new(Screen { layout, over: None });
                    rig.resize(vec2(size.0 as f32, size.1 as f32));
                    rig.kit.set_source(source);
                    for _ in 0..i {
                        rig.pad(Nav::Right);
                    }
                    rig.kit.set_source(source);
                    rig.idle();
                    for h in &bar.hints {
                        assert!(rig.kit.painted(&h.what), "{size:?} {source:?}: {} is not drawn", h.what);
                    }
                }
            }
        }
    }
}

#[test]
fn a_cell_that_cant_change_takes_the_focus_and_does_nothing() {
    let off = Row::stepper("o", "Off cell", &["a", "b"], 0).saved_per_game().unavailable("Frame is off");
    let mut r = Rig::new(dock_screen(dock_of(vec![off.changed("This game")])));
    assert_eq!(r.on(), "o");
    for nav in [Nav::Left, Nav::Right, Nav::Up, Nav::Down, Nav::Accept] {
        assert_eq!(r.pad(nav), vec![], "{nav:?}");
    }
    // (X still hands back the game's own value.)
    assert_eq!(r.pad(Nav::Saves), vec![Event::Remove("o".into())]);
    assert!(r.kit.painted_part("Frame is off."), "the help says why");
}

#[test]
fn view_takes_back_from_the_tab_line() {
    let mut r = Rig::new(dock_screen(Dock { undo: Some("Curve".into()), ..dock_of(dock_four()) }));
    assert_eq!(r.pad(Nav::View), vec![Event::Undo]);
    assert_eq!(r.key(egui::Key::Z, egui::Modifiers::COMMAND), vec![Event::Undo]);
    let undo = r.find("Undo Curve");
    assert_eq!(r.click(undo), vec![Event::Undo]);
}

/// The height, the cells' width and the text's edges are the same on every
/// tab and with a lone cell, and are the page frame's.
#[test]
fn the_dock_keeps_one_height_and_the_frames_edges() {
    for size in [vec2(1280.0, 720.0), vec2(1920.0, 1080.0), vec2(3440.0, 1440.0), vec2(1024.0, 768.0)] {
        let mut seen: Option<(Rect, f32)> = None;
        for cells in [dock_four(), dock_four()[..1].to_vec()] {
            let mut r = Rig::new(dock_screen(dock_of(cells)));
            r.resize(size);
            let s = theme::scale(&r.ctx);
            let screen = Rect::from_min_size(pos2(0.0, 0.0), size);
            let (left, right) = grid::frame(screen, s);
            let cell = r.kit.row_rect("a").expect("a cell");
            assert!(close(cell.left(), left), "{size:?}: cell at {}, frame {left}", cell.left());
            let tabs = r.kit.log.texts.iter().find(|t| t.text == "LB" || t.text == "Shift+Tab").expect("a cap");
            assert!(tabs.ink.left() > left && tabs.ink.left() < left + 16.0 * s, "{size:?}");
            let help = r.kit.log.texts.iter().find(|t| t.text.starts_with("Stepper. ")).expect("help");
            assert!((help.ink.left() - left).abs() < 3.0 * s, "{size:?}: help at {}", help.ink.left());
            let scope = r.kit.log.texts.iter().find(|t| t.text.starts_with("Game · ")).map(|t| t.ink.right());
            assert!(scope.is_none_or(|x| x <= right), "{size:?}");
            let strip = r.kit.log.painted.iter().map(|p| p.top()).filter(|t| *t > size.y / 2.0);
            let top = strip.fold(f32::MAX, f32::min);
            if let Some((other, was)) = seen {
                assert!(close(other.width(), cell.width()), "{size:?}: a lone cell is no wider");
                assert!(close(was, top), "{size:?}: the same height");
            }
            seen = Some((cell, top));
        }
    }
}

#[test]
fn dock_cells_show_lists() {
    let cells = vec![
        Row::list("l", "List", &["aa", "bb", "cc", "dd", "ee", "ff", "gg"], 1),
        Row::stepper("p", "Preset", &["Plain", "Vivid"], 1),
    ];
    let mut r = Rig::new(dock_screen(dock_of(cells)));
    r.find("bb");
    r.find("Vivid");
    assert_eq!(r.pad(Nav::Up), set("l", 2));
}

// ---- across columns and layouts ----

#[test]
fn a_layout_has_one_text_edge_per_column() {
    for size in SIZES {
        for scene in gallery::scenes() {
            let narrow_steps = matches!(&scene.screen.layout, Layout::Steps(_));
            if !narrow_steps {
                continue;
            }
            let (log, _, s) = lay(&scene, size);
            let Layout::Steps(steps) = &scene.screen.layout else { continue };
            let text = |t: &str| log.texts.iter().find(|x| x.text == t).map(|x| x.ink.left());
            // (Over a picture there are no columns: the prompt and the lead
            // share the panel's edge.)
            if steps.behind.is_some() {
                let (p, l) = (text(&steps.prompt).unwrap(), text(&steps.lead).unwrap());
                assert!((p - l).abs() < 3.0 * s, "{} {size:?}: prompt at {p}, lead at {l}", scene.name);
                continue;
            }
            let edge = log.rows.iter().map(|r| r.name_left).fold(f32::MAX, f32::min);
            let edge = edge.min(*log.headings.iter().min_by(|a, b| a.total_cmp(b)).unwrap_or(&edge));
            // Prompt, lead and note stand on the first column's.
            // (A warned lead stands after its mark, which is on the edge.)
            let lead = if steps.warn { &steps.prompt } else { &steps.lead };
            for t in [&steps.prompt, lead, &steps.note] {
                if let Some(x) = text(t.split('\n').next().unwrap_or_default()) {
                    assert!((x - edge).abs() < 3.0 * s, "{} {size:?}: {t:?} at {x}, edge {edge}", scene.name);
                }
            }
            // Every column: its headings and names on one line.
            let columns: Vec<f32> = log.headings.clone();
            for r in &log.rows {
                assert!(columns.iter().any(|x| close(*x, r.name_left)), "{} {size:?}: {}", scene.name, r.id);
            }
        }
    }
}

#[test]
fn rows_have_the_same_edges_in_every_layout() {
    every(|at, scene, log, _, s| {
        let side = matches!(scene.screen.layout, Layout::Side(_));
        for r in log.rows.iter().filter(|r| r.kind != "slot" && r.kind != "cell") {
            let over = log.rows.iter().any(|_| scene.screen.over.is_some() || scene.open.is_some());
            if side && !over {
                assert!(close(r.name_left - r.rect.left(), grid::SIDE_NAME_PAD * s), "{at}: {}", r.id);
            } else if !side {
                assert!(close(r.name_left - r.rect.left(), grid::NAME_PAD * s), "{at}: {}", r.id);
                assert!(close(r.rect.right() - r.value_end, (grid::VALUE_PAD + grid::SLOT) * s), "{at}: {}", r.id);
            }
        }
        // One place for the changed square.
        let marks: Vec<f32> = log.rows.iter().filter_map(|r| r.mark_end).collect();
        if scene.screen.over.is_none() && matches!(scene.screen.layout, Layout::Page(_)) {
            assert!(marks.windows(2).all(|w| close(w[0], w[1])), "{at}: {marks:?}");
        }
    });
}

// ---- page limits ----

#[test]
fn the_limits_name_what_is_over_them() {
    let ok = Row::switch("a", "Fine", ["Off", "On"], 0).help("Help.");
    let page = |groups: Vec<Group>| Screen { layout: Layout::Page(Page { groups, ..Page::default() }), over: None };
    let group = |rows: &[Row]| Group::new("G", rows.iter().cloned().map(Entry::Row).collect());
    assert_eq!(super::limits::problems(&[page(vec![group(std::slice::from_ref(&ok))])], &[]), Vec::<String>::new());
    let many: Vec<Row> = (0..13).map(|i| Row::switch(&format!("r{i}"), "n", ["Off", "On"], 0).help("h")).collect();
    let bad = [
        Row::switch("n", "A name that goes on for far too long to fit", ["Off", "On"], 0),
        Row::stepper("s", "Two", &["a", "a choice much longer than twenty"], 0).help("h"),
    ];
    let pages = [
        page(many.chunks(3).map(group).collect()),
        page(vec![group(&bad)]),
        page(vec![group(std::slice::from_ref(&ok))]),
        Screen {
            layout: Layout::Page(Page {
                section: 1,
                groups: vec![group(std::slice::from_ref(&ok))],
                ..Page::default()
            }),
            over: None,
        },
    ];
    let got = super::limits::problems(&pages, &[]).join("\n");
    for want in ["13 rows", "5 groups", "name \"A name", "no help", "Stepper of 2", "choice \"a choice", "already on"] {
        assert!(got.contains(want), "{want}: {got}");
    }
    assert!(!super::limits::problems(&pages, &["a"]).join("\n").contains("already on"));
}

#[test]
fn the_hint_bar_names_undo_while_a_toast_offers_it() {
    let mut r = Rig::page(vec![Row::switch("a", "A", ["Off", "On"], 0)]);
    let cap = |r: &Rig, c: &str| r.kit.log.texts.iter().any(|t| t.text == c);
    let key = if cfg!(target_os = "macos") { "Cmd+Z" } else { "Ctrl+Z" };
    r.pad(Nav::Down);
    assert!(!cap(&r, "View") && !cap(&r, key), "nothing to undo");
    let toast = |button: &str| Toast {
        id: "t".into(),
        word: "Saved".into(),
        text: "there.".into(),
        button: Some(button.into()),
    };
    r.kit.toast(&r.ctx.clone(), toast("Undo"));
    r.pad(Nav::Down);
    r.idle();
    assert!(cap(&r, "View"), "{:?}", r.kit.log.texts);
    r.key(egui::Key::ArrowDown, egui::Modifiers::NONE);
    r.idle();
    assert!(cap(&r, key) && !cap(&r, "View"), "{:?}", r.kit.log.texts);
    r.kit.toast(&r.ctx.clone(), toast("Set up"));
    r.idle().idle();
    assert!(!cap(&r, key), "another button is not Undo");
}

#[test]
fn the_side_panel_s_last_row_has_room_for_its_box() {
    let rows = (0..20).map(|i| Entry::Row(Row::link(&format!("r{i}"), "Row", ""))).collect();
    let side = SidePanel { blocks: vec![rows], ..SidePanel::default() };
    let mut r = Rig::new(Screen { layout: Layout::Side(side), over: None });
    r.pad(Nav::Down);
    r.pad(Nav::Up);
    r.pad(Nav::Up);
    for _ in 0..12 {
        r.idle();
    }
    let (item, clip) = r.kit.log.focused[0];
    let ring = item.expand(crate::focus::LIST_PAD * theme::scale_for(r.size.y) - 0.6);
    assert!(ring.bottom() <= clip.bottom() + 0.6 && ring.top() >= clip.top() - 0.6, "{item:?} in {clip:?}");
}

/// The pause menu at its fullest (a stopped wheel force shown): every row on
/// screen at 720 high, and a focused first row's ring clear of the heading.
#[test]
fn a_full_side_panel_needs_no_scrolling() {
    for (rows, version) in [([6, 3, 4], true), ([6, 4, 4], false)] {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut n = 0;
        let mut block = |len: usize| {
            (0..len)
                .map(|_| {
                    n += 1;
                    Entry::Row(Row::action(&format!("r{n}"), "Row", "", false))
                })
                .collect::<Vec<_>>()
        };
        let panel = SidePanel {
            game: "Game".into(),
            heading: "Paused".into(),
            lead: String::new(),
            blocks: rows.iter().map(|&len| block(len)).collect(),
            version: "reModel 0.0.0".into(),
            back: BackTo::Resume,
        };
        let screen = Screen { layout: Layout::Side(panel), over: None };
        let mut kit = Kit::default();
        let size = egui::vec2(1280.0, 720.0);
        for _ in 0..3 {
            crate::theme::sync(&ctx, size.y);
            let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size));
            let input = egui::RawInput { screen_rect, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                kit.show(ui.ctx(), &screen, &Input::default());
            });
            out.textures_delta.clear();
        }
        let (first, last) = (kit.row_rect("r1").unwrap(), kit.row_rect(&format!("r{n}")).unwrap());
        assert!(first.top() >= 86.0, "{first:?}");
        assert!(last.bottom() <= size.y - grid::HINT_H - if version { 30.0 } else { 0.0 }, "{rows:?}: {last:?}");
        assert_eq!(kit.painted("reModel 0.0.0"), version, "{rows:?}");
    }
}

// ---- a PlayStation pad's caps ----

/// Every page drawn with the pad's caps: the samples and the player's own.
fn pad_scenes() -> Vec<Scene> {
    let real = crate::pages::gallery_screens().into_iter().map(|(name, screen)| Scene {
        name,
        screen,
        focus: None,
        source: Source::Pad,
        armed: None,
        typing: None,
        board: None,
        open: None,
        toasts: Vec::new(),
        pad: None,
        figure: None,
        front: None,
        art: Vec::new(),
    });
    gallery::scenes().into_iter().filter(|s| s.source == Source::Pad).chain(real).collect()
}

#[test]
fn a_playstation_pad_leaves_no_xbox_cap_on_any_page() {
    use crate::controls::{set_pad_in_use, PadStyle};
    let caps = |log: &Log| -> Vec<String> {
        log.texts.iter().filter(|t| t.role == Role::Cap).map(|t| t.text.clone()).collect()
    };
    let xbox = ["A", "B", "X", "Y", "LB", "RB", "LT", "RT", "Start", "View", "≡"];
    let mut seen = std::collections::BTreeSet::new();
    for scene in pad_scenes() {
        for size in SIZES {
            set_pad_in_use(PadStyle::SideBySide);
            let (log, ..) = lay(&scene, size);
            let at = format!("{} at {}x{}", scene.name, size.0, size.1);
            for cap in caps(&log) {
                assert!(!xbox.contains(&cap.as_str()), "{at}: {cap}");
                seen.insert(cap);
            }
            // The longer names still stand clear of the words beside them.
            let line: Vec<_> = log.texts.iter().filter(|t| matches!(t.role, Role::Cap | Role::Other)).collect();
            for (i, a) in line.iter().enumerate().filter(|a| a.1.role == Role::Cap) {
                for (j, b) in line.iter().enumerate() {
                    let over = a.ink.shrink(0.5).intersect(b.ink.shrink(0.5));
                    assert!(i == j || !over.is_positive(), "{at}: {} over {}", a.text, b.text);
                }
            }
        }
    }
    for name in ["L1", "R1", "L2", "R2", "Options"] {
        assert!(seen.contains(name), "{name} is on no page: {seen:?}");
    }
    set_pad_in_use(PadStyle::Offset);
}

#[test]
fn a_caps_width_follows_the_pad() {
    use super::bar::Cap;
    use crate::controls::{set_pad_in_use, PadStyle};
    let ctx = gallery::context(vec2(1024.0, 768.0));
    let mut out = ctx.run_ui(Default::default(), |ui| {
        let mut log = Log::default();
        let pen = super::pen::Pen::new(ui, 1.0, &mut log);
        let widths = |style| {
            set_pad_in_use(style);
            [Cap::A, Cap::B, Cap::X, Cap::Y, Cap::Key("LB"), Cap::Key("Start")].map(|c| pen.cap_width(&c))
        };
        let (xbox, ps) = (widths(PadStyle::Offset), widths(PadStyle::SideBySide));
        assert_eq!(xbox[..4], ps[..4], "a face button's cap keeps its size");
        assert!(ps[4] <= xbox[4], "L1 takes no more room than LB: {ps:?} {xbox:?}");
        assert!(ps[5] > xbox[5], "Options is longer than Start: {ps:?} {xbox:?}");
        set_pad_in_use(PadStyle::Offset);
    });
    out.textures_delta.clear();
}
