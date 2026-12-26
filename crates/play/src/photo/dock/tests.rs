use super::*;
use crate::photo::{saved_notice, Options, Res};
use crate::theme;
use egui::{pos2, vec2};
use gilrs::Button;
use winit::keyboard::KeyCode;

fn options() -> Options {
    Options {
        hud: false,
        hide_base: false,
        shading: None,
        bloom: 0,
        depth: true,
        blur: 1,
        shutter: 0.5,
        res: Res::H(2160),
    }
}

/// Photo mode's dock on its own, in a window of `size` points.
struct Rig {
    ctx: egui::Context,
    m: Mode,
    size: egui::Vec2,
    actions: Vec<Action>,
    shapes: Vec<egui::epaint::ClippedShape>,
}

impl Rig {
    fn sized(w: f32, h: f32) -> Rig {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut m = Mode::new(options());
        m.free = true;
        m.range = Some((0, 600));
        m.live = 600;
        m.frame = 600;
        m.pad_used = true;
        let mut r = Rig { ctx, m, size: vec2(w, h), actions: Vec::new(), shapes: Vec::new() };
        // A page's widgets register on its first frames.
        r.frame(vec![]).frame(vec![]);
        r
    }

    fn new() -> Rig {
        Rig::sized(1280.0, 720.0)
    }

    fn frame(&mut self, events: Vec<egui::Event>) -> &mut Rig {
        theme::sync(&self.ctx, self.size.y);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, self.size)),
            events,
            ..Default::default()
        };
        let picture = Rect::from_min_size(egui::Pos2::ZERO, self.size);
        let Rig { ctx, m, actions, .. } = self;
        let mut out = ctx.run_ui(input, |ui| {
            actions.extend(m.ui(ui.ctx(), picture, "3840×2160 · 1.00x zoom · roll 0°"));
        });
        out.textures_delta.clear();
        self.shapes = out.shapes;
        self
    }

    /// A d-pad (or key) press, then the frame that applies it and one
    /// that lets the focus settle.
    fn press(&mut self, nav: Nav) -> &mut Rig {
        self.m.press(nav);
        self.frame(vec![]).frame(vec![])
    }

    /// A key, as the player hands it to photo mode.
    fn key(&mut self, code: KeyCode) -> &mut Rig {
        self.actions.extend(self.m.key(code, false));
        self.frame(vec![]).frame(vec![])
    }

    /// A gamepad button, pressed and let go.
    fn button(&mut self, b: Button) -> &mut Rig {
        self.actions.extend(self.m.button(b));
        self.m.repeat_held(std::time::Instant::now(), |_| false);
        self.frame(vec![]).frame(vec![])
    }

    fn presses(&mut self, n: usize, nav: Nav) -> &mut Rig {
        for _ in 0..n {
            self.press(nav);
        }
        self
    }

    /// Every text shape drawn: its text, where, and its smallest font size.
    fn texts(&self) -> Vec<(String, egui::Pos2, f32)> {
        fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::Pos2, f32)>) {
            match shape {
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                egui::Shape::Text(t) => {
                    let size = t.galley.job.sections.iter().map(|s| s.format.font_id.size).fold(f32::MAX, f32::min);
                    out.push((t.galley.text().to_string(), t.pos, size));
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        self.shapes.iter().for_each(|c| walk(&c.shape, &mut out));
        out
    }

    fn shows(&self, text: &str) -> bool {
        self.texts().iter().any(|t| t.0 == text)
    }

    fn at(&self, text: &str) -> egui::Pos2 {
        self.texts().into_iter().find(|t| t.0 == text).unwrap_or_else(|| panic!("{text} in {:?}", self.texts())).1
    }

    fn click(&mut self, at: egui::Pos2) -> &mut Rig {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(vec![egui::Event::PointerMoved(at)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)])
    }

    /// Which cell has the pad's focus (none: the bar).
    fn cell(&self) -> Option<usize> {
        let on = self.m.dock.focused.as_ref()?;
        self.m.dock.cells.iter().position(|c| c == on)
    }
}

#[test]
fn lb_and_rb_change_tab_and_stop_at_the_ends() {
    let mut r = Rig::new();
    assert_eq!(r.m.tab, Tab::Camera);
    r.m.step_tab(1);
    assert_eq!(r.m.tab, Tab::Time);
    for _ in 0..4 {
        r.m.step_tab(1);
    }
    assert_eq!(r.m.tab, Tab::Frame);
    r.m.step_tab(1);
    assert_eq!(r.m.tab, Tab::Frame, "no ring");
    r.m.tab = Tab::Camera;
    r.m.step_tab(-1);
    assert_eq!(r.m.tab, Tab::Camera);
    // Each tab shows its own settings, and only those.
    r.m.tab = Tab::Look;
    r.frame(vec![]).frame(vec![]);
    assert!(r.shows("Exposure") && r.shows("Saturation") && r.shows("Tint"));
    assert!(!r.shows("Letterbox") && !r.shows("Field of view"));
    r.m.tab = Tab::Frame;
    r.frame(vec![]).frame(vec![]);
    assert!(r.shows("Letterbox") && r.shows("Photo size") && r.shows("HUD") && !r.shows("Exposure"));
}

#[test]
fn tabs_with_nothing_to_set_are_left_out() {
    let mut m = Mode::new(options());
    // No free camera, no history: Camera and Time have nothing.
    assert_eq!(m.tabs(), [Tab::Focus, Tab::Look, Tab::Effects, Tab::Frame]);
    m.step_tab(1);
    assert_ne!(m.tab, Tab::Camera);
    m.free = true;
    m.range = Some((0, 10));
    assert_eq!(m.tabs().len(), 6);
    // Focus distance, aperture and bokeh wait for depth of field.
    assert_eq!(Tab::Focus.rows().iter().filter(|r| m.shows(**r)).count(), 1);
    m.dof = true;
    assert_eq!(Tab::Focus.rows().iter().filter(|r| m.shows(**r)).count(), 4);
    // Every setting is on exactly one tab.
    for row in [Row::Zoom, Row::Roll, Row::Near, Row::Reset, Row::Frame, Row::Exposure, Row::Resolution, Row::Shading] {
        assert_eq!(TABS.iter().filter(|t| t.rows().contains(&row)).count(), 1, "{row:?}");
    }
}

#[test]
fn the_pad_walks_a_tab_and_changes_values() {
    let mut r = Rig::new();
    assert_eq!(r.cell(), Some(0), "on the first cell");
    let zoom = r.m.camera.zoom;
    r.press(Nav::Up);
    assert!(r.m.camera.zoom > zoom, "up on Field of view zooms");
    r.press(Nav::Down).press(Nav::Down);
    assert!(r.m.camera.zoom < zoom);
    // Right is the next cell: Roll.
    let roll = r.m.camera.roll;
    r.press(Nav::Right).press(Nav::Up);
    assert!(r.m.camera.roll > roll);
    // Reset is a button: A presses it.
    r.m.camera.zoom = 3.0;
    r.presses(2, Nav::Right);
    assert_eq!(r.cell(), Some(r.m.dock.cells.len() - 1));
    r.press(Nav::Accept);
    assert_eq!(r.m.camera.zoom, 1.0, "Reset camera");
    assert!(r.actions.is_empty());
    // Right on the last cell stays there.
    r.press(Nav::Right);
    assert_eq!(r.cell(), Some(r.m.dock.cells.len() - 1));
    // A on a value takes the photo, as it always did.
    r.press(Nav::Left);
    r.press(Nav::Accept);
    assert!(matches!(r.actions.as_slice(), [Action::Take]), "{:?}", r.actions);
}

/// The keyboard reads the dock as the pad does: comma and full stop walk,
/// PageUp is more and PageDown less.
#[test]
fn the_keyboard_walks_and_changes_as_the_pad_does() {
    let mut r = Rig::new();
    let (zoom, roll) = (r.m.camera.zoom, r.m.camera.roll);
    r.key(KeyCode::PageUp);
    assert!(r.m.camera.zoom > zoom);
    r.key(KeyCode::PageDown).key(KeyCode::PageDown);
    assert!(r.m.camera.zoom < zoom);
    r.key(KeyCode::Period);
    assert_eq!(r.cell(), Some(1));
    r.key(KeyCode::PageUp);
    assert!(r.m.camera.roll > roll);
    r.key(KeyCode::Comma);
    assert_eq!(r.cell(), Some(0));
}

#[test]
fn the_hint_bar_says_what_photo_mode_has() {
    let mut r = Rig::new();
    for what in ["Setting", "Change", "Take photo", "Zoom", "Hide", "Back"] {
        assert!(r.shows(what), "{what}: {:?}", r.texts());
    }
    assert!(!r.shows("Compare") && !r.shows("Follow Settings"));
    // The keyboard's own keys, where the arrows move the camera: from the
    // first key on, also one that moves the dock or changes its tab.
    for code in [KeyCode::Period, KeyCode::BracketRight] {
        r.button(Button::DPadRight);
        assert!(!r.shows("PgUp") && r.shows("A"), "{:?}", r.texts());
        r.key(code);
        for cap in ["[", "]", "PgUp", "PgDn", ",", ".", "Z", "X", "H", "Enter", "Esc"] {
            assert!(r.shows(cap), "{code:?} {cap}: {:?}", r.texts());
        }
    }
}

/// Hidden, B and Esc leave photo mode for the game, and the hint says so.
#[test]
fn hidden_the_way_out_is_named_for_where_it_goes() {
    let mut r = Rig::new();
    r.button(Button::North);
    assert!(r.shows("Back to the game"), "{:?}", r.texts());
    r.button(Button::East);
    r.key(KeyCode::Escape);
    assert_eq!(r.actions, [Action::Leave, Action::Leave]);
}

#[test]
fn a_cells_help_says_what_it_does() {
    let mut r = Rig::new();
    assert!(r.texts().iter().any(|t| t.0.contains("narrower view")), "{:?}", r.texts());
    r.button(Button::DPadRight);
    assert!(r.texts().iter().any(|t| t.0.contains("Tilts the camera")), "{:?}", r.texts());
}

#[test]
fn hiding_the_dock_leaves_the_picture() {
    let mut r = Rig::new();
    assert!(r.shows("Camera") && r.shows("Hide"));
    r.m.ui = false;
    r.frame(vec![]).frame(vec![]);
    assert!(!r.shows("Camera") && !r.shows("Field of view"));
    assert_eq!(r.m.dock.height, 0.0, "no dock");
    assert!(r.shows("Show the settings"), "a way back");
    // The way back works with the mouse, and the pad's presses are not kept.
    r.m.press(Nav::Right);
    r.frame(vec![]);
    let at = r.at("Show the settings");
    r.click(at + vec2(20.0, 10.0));
    r.frame(vec![]);
    assert!(r.m.ui);
    r.frame(vec![]);
    assert!(r.shows("Camera"));
    assert_eq!(r.m.camera.zoom, 1.0, "the press made while hidden did nothing");
    // The Hide button hides.
    let at = r.at("Hide");
    r.click(at + vec2(20.0, 10.0)).frame(vec![]);
    assert!(!r.m.ui);
}

#[test]
fn the_mouse_reaches_everything() {
    let mut r = Rig::new();
    // A tab.
    let at = r.at("Look");
    r.click(at + vec2(10.0, 8.0));
    assert_eq!(r.m.tab, Tab::Look);
    r.frame(vec![]);
    assert!(r.shows("Exposure"));
    // An arrow: Exposure's up one, at the cell's top right.
    r.frame(vec![]);
    let cell = r.m.dock.kit.row_rect("Exposure").expect("the cell");
    let before = r.m.look.exposure;
    r.click(pos2(cell.right() - 13.0, cell.top() + 14.0));
    r.frame(vec![]);
    assert!(r.m.look.exposure > before, "{} > {before}", r.m.look.exposure);
    // And the down one under it.
    r.click(pos2(cell.right() - 16.0, cell.top() + 21.0));
    r.frame(vec![]);
    assert_eq!(r.m.look.exposure, before);
    // The shutter and Leave.
    let at = r.at("Back");
    r.actions.clear();
    r.click(at + vec2(10.0, 8.0)).frame(vec![]);
    assert!(matches!(r.actions.as_slice(), [Action::Leave]), "{:?}", r.actions);
    r.actions.clear();
    let at = r.at("Take photo");
    r.click(at + vec2(10.0, 8.0)).frame(vec![]);
    assert!(matches!(r.actions.as_slice(), [Action::Take]), "{:?}", r.actions);
    // A switch flips on the second click: the thirds grid, and the HUD.
    r.m.tab = Tab::Frame;
    r.frame(vec![]).frame(vec![]);
    for name in ["Grid", "HUD"] {
        let at = r.at(name) + vec2(20.0, 30.0);
        r.click(at);
        r.click(at);
        r.frame(vec![]);
    }
    assert!(r.m.dock.grid && r.m.opts.hud);
}

#[test]
fn the_time_strip_scrubs() {
    let mut r = Rig::new();
    r.m.tab = Tab::Time;
    r.frame(vec![]).frame(vec![]);
    assert!(r.shows("Live") && r.texts().iter().any(|t| t.0.starts_with("−10.")), "{:?}", r.texts());
    // From the pad: down steps back a frame.
    r.press(Nav::Down);
    assert_eq!(r.m.wanted, Some(599));
    r.m.wanted = None;
    // From the mouse: halfway along is halfway back (the strip runs from
    // its oldest label's left to the end of "Live").
    let x0 = r.texts().iter().find(|t| t.0.starts_with('−')).unwrap().1.x;
    let x1 = r.at("Live").x + 30.0;
    r.click(pos2((x0 + x1) / 2.0, r.m.dock.top + 54.0 + 40.0));
    let at = r.m.wanted.unwrap();
    assert!((280..=320).contains(&at), "{at}");
}

/// The Time tab's button beside the strip saves the moment shown, from
/// the mouse and from the pad (right from the strip, then A).
#[test]
fn the_time_tab_saves_the_moment_shown() {
    let mut r = Rig::new();
    r.m.tab = Tab::Time;
    r.frame(vec![]).frame(vec![]);
    assert!(r.shows("Save this moment") && r.shows("F5"), "{:?}", r.texts());
    let at = r.at("Save this moment");
    r.click(at + vec2(20.0, 10.0));
    assert_eq!(r.actions, [Action::Save]);
    r.actions.clear();
    let strip = r.at("Live");
    r.click(strip + vec2(-100.0, 30.0));
    r.actions.clear();
    r.press(Nav::Right).press(Nav::Accept);
    assert_eq!(r.actions, [Action::Save]);
}

/// One height on every tab, clear of the picture's middle.
#[test]
fn the_dock_keeps_one_height_on_every_tab() {
    for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0), (960.0, 720.0), (2560.0, 1440.0)] {
        let mut r = Rig::sized(w, h);
        let mut height = None;
        for &tab in &TABS {
            r.m.dof = true;
            r.m.tab = tab;
            r.frame(vec![]).frame(vec![]);
            let (top, tall) = (r.m.dock.top, r.m.dock.height);
            assert!(top > h * 0.55 && top + tall <= h, "{tab:?} at {h}: {top} {tall}");
            assert!(height.replace(tall).is_none_or(|was: f32| (was - tall).abs() < 0.5), "{tab:?} at {h}");
            assert!(r.m.dock.kit.cut_short().is_empty(), "{tab:?} at {w}: {:?}", r.m.dock.kit.cut_short());
        }
    }
}

#[test]
fn nothing_is_set_under_14_points() {
    for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0)] {
        let s = theme::scale_for(h);
        let mut r = Rig::sized(w, h);
        r.m.dof = true;
        r.m.opts.blur = 8;
        r.m.dock.grid = true;
        for &tab in &TABS {
            r.m.tab = tab;
            r.frame(vec![]).frame(vec![]);
            let texts = r.texts();
            assert!(texts.len() > 10, "{tab:?}: {texts:?}");
            for (text, _, size) in texts {
                assert!(size >= 14.0 * s - 0.01, "{tab:?}: {text:?} is {size} points at scale {s}");
            }
        }
        // Hidden, and a toast over it.
        r.m.ui = false;
        let mut menu = crate::menu::Menu::default();
        menu.notify("Saved srallyc-1432-08811.png (3840x2160)");
        theme::sync(&r.ctx, h);
        let input =
            egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, r.size)), ..Default::default() };
        let mut shapes = Vec::new();
        for _ in 0..2 {
            let mut out = r.ctx.run_ui(input.clone(), |ui| {
                menu.photo_notices(ui.ctx());
                r.m.ui(ui.ctx(), Rect::from_min_size(egui::Pos2::ZERO, r.size), "readout");
            });
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        r.shapes = shapes;
        let texts = r.texts();
        assert!(texts.iter().any(|t| t.0.starts_with("Saved srallyc")), "{texts:?}");
        for (text, pos, size) in texts {
            assert!(size >= 14.0 * s - 0.01, "{text:?} is {size} points");
            if text.starts_with("Saved") {
                assert!(pos.y < 100.0 * s, "the toast is at the top, off the dock: {pos:?}");
            }
        }
    }
}

#[test]
fn the_thirds_follow_the_letterbox() {
    let picture = Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 720.0));
    assert_eq!(framed(picture, 0.0), picture);
    let wide = framed(picture, 2.39);
    assert!((wide.width() - 1280.0).abs() < 0.1 && (wide.height() - 1280.0 / 2.39).abs() < 0.1);
    assert_eq!(wide.center(), picture.center());
    let square = framed(picture, 1.0);
    assert!((square.width() - 720.0).abs() < 0.1 && (square.height() - 720.0).abs() < 0.1);
    // The grid is four lines over the picture, on when asked.
    let mut r = Rig::new();
    let lines = |r: &Rig| r.shapes.iter().filter(|c| matches!(&c.shape, egui::Shape::LineSegment { .. })).count();
    let none = lines(&r);
    r.m.dock.grid = true;
    r.frame(vec![]);
    assert_eq!(lines(&r), none + 4);
}

#[test]
fn a_photo_saved_is_told_by_its_file_name() {
    let line = "/home/me/Pictures/reModel/srallyc/srallyc-1432-08811.png (3840x2160, drawn at 7680x4320 with 4x MSAA in 41 ms, frame 8811); written in 120 ms";
    assert_eq!(saved_notice(line).as_deref(), Some("Saved srallyc-1432-08811.png (3840x2160)"));
    assert_eq!(saved_notice("/nowhere/x.png: Permission denied (os error 13)"), None);
}
