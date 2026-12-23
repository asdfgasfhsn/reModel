//! Every page of the settings screen, at the launcher and in a game, against
//! the kit's limits and its fonts, and every setting's one home.

use super::*;
use crate::kit::limits;
use crate::menu::{CheatRow, Inherit, Keeps, SystemView};
use crate::settings::{Settings, KEYS, PRESET_KEYS};
use std::collections::{BTreeMap, BTreeSet};

/// Where the screen is open from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum From {
    /// The launcher's Settings: the defaults for every game.
    Launcher,
    /// A game's page in the launcher.
    GamePage,
    /// The Esc menu.
    Game,
    Link(usize),
    Network,
}

/// A driving, a gun and a fighting game, and one that can be linked.
const GAMES: [&str; 4] = ["daytona", "hotd", "vf2", "srallyc"];

pub(super) struct Scene {
    pub from: From,
    pub game: &'static romset::Game,
    pub s: GameSettings,
    /// Which settings the game has its own value for.
    pub own: [bool; KEYS.len()],
    /// What the game really inherits, in place of the sample.
    pub inherit: Option<Inherit>,
}

pub(super) fn with_view<R>(scene: &Scene, f: impl FnOnce(&View) -> R) -> R {
    let (from, game) = (scene.from, scene.game);
    let playing = matches!(from, From::Game | From::Link(_) | From::Network);
    let look = model2::look::Look::default();
    let keepers = std::array::from_fn(|page| vec![format!("Keeper{page}")]);
    let system =
        SystemView { rom: "roms".into(), games: 12, packs_default: "packs".into(), keepers, ..Default::default() };
    let cheats = [CheatRow { label: "Infinite time".into(), on: true }];
    let inherit = Inherit {
        system: GameSettings::default(),
        own: scene.own,
        origins: [crate::settings::Source::Default; KEYS.len()],
        wider: [None; KEYS.len()],
    };
    let inherit = scene.inherit.clone().unwrap_or(inherit);
    let files = ["mine.png".to_string()];
    let view = View {
        playing: playing.then_some(game.title),
        game: (from != From::Launcher).then_some(game),
        saves: &[],
        max_anisotropy: 16,
        temporal_supported: true,
        has_bezel: true,
        bezel_files: if playing { &files } else { &[] },
        frame_name: None,
        frame_loading: false,
        light_hint: None,
        no_surface_copy: false,
        has_frame: playing,
        fill_hint: None,
        has_wings: false,
        shape: Default::default(),
        inherit: (from == From::GamePage || playing).then_some(&inherit),
        system: (from == From::Launcher).then_some(&system),
        run_ahead_dropped: false,
        run_ahead_room: Some(2),
        picture: playing.then_some([0.0, 0.0, 1440.0, 1080.0]),
        keeps: Keeps::default(),
        pack: None,
        materials: None,
        look: playing.then_some(&look),
        pad: Default::default(),
        link: match from {
            From::Link(n) => Some(n),
            _ => None,
        },
        running: from == From::Network,
        kept: false,
        cheats: if playing { &cheats } else { &[] },
        rumble: Default::default(),
    };
    f(&view)
}

/// The settings as they come, everything on, and the chip's geometrizer.
fn settings() -> [GameSettings; 3] {
    let plain = GameSettings::default();
    let mut all = GameSettings::default();
    (all.pack, all.materials, all.look, all.temporal) = (true, true, true, true);
    (all.shading, all.aspect, all.bezel) = (gpu::Shading::Vertex, crate::settings::Aspect::Fit, true);
    all.look_tuning.insert("rim".into(), "0.5".into());
    let chip = GameSettings { geo_chip: true, shading: gpu::Shading::Flat, bezel: false, ..all.clone() };
    [plain, all, chip]
}

fn scenes() -> Vec<Scene> {
    let mut out = Vec::new();
    for id in GAMES {
        let game = romset::games::playable(id).unwrap();
        for from in [From::Launcher, From::GamePage, From::Game, From::Link(2), From::Link(4), From::Network] {
            for s in settings() {
                out.push(Scene { from, game, s, own: [true; KEYS.len()], inherit: None });
            }
        }
    }
    out
}

/// Each section, and each tab of Fine tuning.
fn places() -> Vec<(Section, Option<usize>)> {
    let mut out: Vec<_> = Section::ALL.iter().map(|s| (*s, None)).collect();
    out.extend((0..4).map(|t| (Section::Picture, Some(t))));
    out
}

fn build(pages: &mut Pages, scene: &Scene, place: (Section, Option<usize>)) -> (Screen, Vec<Wired>) {
    (pages.section, pages.fine) = place;
    let (mut fullscreen, mut vrr, mut overlay) = (false, false, crate::overlay::Setting::default());
    let prefs = Prefs { fullscreen: &mut fullscreen, overlay: Some(&mut overlay), vrr: Some(&mut vrr) };
    with_view(scene, |view| {
        // (A section not shown here has no page: nor has a tab past the last.)
        if !Section::shown(view).contains(&place.0) {
            let layout = Layout::Page(Page::default());
            return (Screen { layout, over: None }, Vec::new());
        }
        pages.build(&scene.s, &prefs, view)
    })
}

#[test]
fn a_section_shows_only_where_it_has_a_job() {
    use Section::*;
    let tried = |from, id: &str| {
        let game = romset::games::playable(id).unwrap();
        with_view(
            &Scene { from, game, s: GameSettings::default(), own: [true; KEYS.len()], inherit: None },
            Section::shown,
        )
    };
    let but = |gone: Section| Section::ALL.into_iter().filter(|s| *s != gone).collect::<Vec<_>>();
    for from in [From::Game, From::Link(2), From::Network] {
        assert_eq!(tried(from, "daytona"), but(System), "{from:?}");
    }
    assert_eq!(tried(From::Launcher, "daytona"), but(Game));
    // A game's page in the launcher: Game for what a link game starts with.
    assert_eq!(tried(From::GamePage, "daytona"), Section::ALL);
    assert_eq!(tried(From::GamePage, "hotd"), but(Game));
}

/// On every row of every section, the pad's X does what the hint bar says:
/// "Save for…" where the row can be saved, and nothing anywhere else.
#[test]
fn what_x_is_said_to_do_is_what_it_does() {
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    let mut pages = Pages::default();
    let mut kit = Kit::default();
    let mut tried = [0, 0];
    let game = romset::games::playable("daytona").unwrap();
    let own = std::array::from_fn(|i| ["brightness", "hud_edges", "free_play", "exact", "sfx_db"].contains(&KEYS[i]));
    let scene = Scene { from: From::Game, game, s: GameSettings::default(), own, inherit: None };
    for place in places() {
        let screen = build(&mut pages, &scene, place).0;
        let Layout::Page(page) = &screen.layout else { continue };
        let rows: Vec<(String, bool)> = page
            .groups
            .iter()
            .flat_map(|g| &g.entries)
            .filter_map(|e| match e {
                Entry::Row(r) => {
                    Some((r.id.clone(), r.scope == crate::kit::spec::Scope::PerGame && r.unavailable.is_none()))
                }
                _ => None,
            })
            .collect();
        for (id, saved) in rows {
            kit.focus(&id);
            let mut got = Vec::new();
            for (i, pad) in [None, Some(Nav::Saves), None].into_iter().enumerate() {
                let raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))),
                    time: Some((tried[0] + tried[1]) as f64 + i as f64 * 0.1),
                    ..Default::default()
                };
                let pad: Vec<(Nav, bool)> = pad.into_iter().map(|n| (n, false)).collect();
                let mut out = ctx.run_ui(raw, |ui| {
                    got.extend(kit.show(ui.ctx(), &screen, &Input { pad: &pad, back_held: 0.0 }).events);
                });
                out.textures_delta.clear();
            }
            let hinted = kit.painted("Save for…");
            let opens = got.contains(&Event::SaveFor(id.clone()));
            assert_eq!((hinted, opens), (saved, saved), "{place:?} {id}: {got:?}");
            assert!(!kit.painted("Remove") && !got.contains(&Event::Remove(id.clone())), "{place:?} {id}");
            tried[saved as usize] += 1;
        }
    }
    assert!(tried[0] >= 4 && tried[1] > 20, "{tried:?}");
}

#[test]
fn every_page_keeps_the_kits_limits() {
    let mut pages = Pages::default();
    for scene in scenes() {
        let screens: Vec<Screen> = places().into_iter().map(|p| build(&mut pages, &scene, p).0).collect();
        let at = format!("{} from {:?}", scene.game.id, scene.from);
        assert_eq!(limits::problems(&screens, &[]), Vec::<String>::new(), "{at}");
    }
}

#[test]
fn nothing_on_a_page_is_cut_short() {
    let mut cut = BTreeSet::new();
    let sizes = [(1024.0, 768.0), (1280.0, 720.0), (1920.0, 1080.0), (3440.0, 1440.0)];
    for (w, h) in sizes {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut kit = Kit::default();
        let mut pages = Pages::default();
        for scene in scenes().into_iter().filter(|s| s.game.id != "srallyc") {
            for place in places() {
                let (mut screen, _) = build(&mut pages, &scene, place);
                // The detail panel shows the focused row's help: each in turn.
                let Layout::Page(page) = &screen.layout else { continue };
                let ids: Vec<String> = page
                    .groups
                    .iter()
                    .flat_map(|g| &g.entries)
                    .filter_map(|e| match e {
                        Entry::Row(r) => Some(r.id.clone()),
                        _ => None,
                    })
                    .collect();
                for id in ids {
                    kit.focus(&id);
                    for _ in 0..2 {
                        let input = egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))),
                            ..Default::default()
                        };
                        let mut out = ctx.run_ui(input, |ui| {
                            kit.show(ui.ctx(), &screen, &Input::default());
                        });
                        out.textures_delta.clear();
                    }
                    cut.extend(kit.cut_short().into_iter().map(|t| format!("{w}x{h} {place:?}: {t}")));
                }
                screen.over = None;
            }
        }
    }
    assert!(cut.is_empty(), "{} cut short:\n{}", cut.len(), cut.into_iter().collect::<Vec<_>>().join("\n"));
}

/// Settings with no row on these pages, and why.
const ELSEWHERE: &[(&str, &str)] = &[
    ("table_black", "no row anywhere: the settings file and --table-black"),
    ("shader.arcade-crt.scanlines", "the dock's Filter tab; kept with the Screen filter row"),
    ("shader.arcade-crt.mask", "the dock's Filter tab; kept with the Screen filter row"),
    ("shader.arcade-crt.curve", "the dock's Filter tab; kept with the Screen filter row"),
    ("shader.arcade-crt.glow", "the dock's Filter tab; kept with the Screen filter row"),
    ("shader.studio-crt.scanlines", "the dock's Filter tab; kept with the Screen filter row"),
    ("shader.studio-crt.mask", "the dock's Filter tab; kept with the Screen filter row"),
    ("shader.studio-crt.curve", "the dock's Filter tab; kept with the Screen filter row"),
    ("shader.studio-crt.glow", "the dock's Filter tab; kept with the Screen filter row"),
    ("shader.lines-only.scanlines", "the dock's Filter tab; kept with the Screen filter row"),
    ("shader.lines-only.mask", "the dock's Filter tab; kept with the Screen filter row"),
    ("shader.lines-only.curve", "the dock's Filter tab; kept with the Screen filter row"),
    ("shader.lines-only.glow", "the dock's Filter tab; kept with the Screen filter row"),
    ("wheel_dead", "Controls' pages"),
    ("wheel_curve", "Controls' pages"),
    ("steer_lock", "Controls' pages"),
    ("gear_lever", "Controls' pages"),
    ("stick_dead", "Controls' pages"),
    ("stick_sens", "Controls' pages"),
    ("stick_curve", "Controls' pages"),
    ("pedal_dead", "Controls' pages"),
    ("pedal_sens", "Controls' pages"),
    ("pedal_curve", "Controls' pages"),
    ("steer_dead", "Controls' pages"),
    ("steer_sens", "Controls' pages"),
    ("steer_curve", "Controls' pages"),
    ("steer_smooth", "Controls' pages"),
    ("steer_feel", "Controls' pages"),
    ("steer_turn", "Controls' pages"),
    ("steer_back", "Controls' pages"),
    ("force_feedback", "Controls' pages"),
    ("ff_gain", "Controls' pages"),
];

/// Every settings key is on one page (Fine tuning's two comic tabs hold the
/// look's values between them) or on the list above. The Esc menu's Picture
/// and Advanced pages are not counted: they go with the live dock.
#[test]
fn every_setting_has_exactly_one_home() {
    let mut homes: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    let mut pages = Pages::default();
    for scene in scenes() {
        for place in places() {
            for w in build(&mut pages, &scene, place).1 {
                // The style cards set every picture row, and are only the
                // home of the style itself.
                let keys = if w.id == "preset" { &w.keys[..1] } else { w.keys };
                for key in keys {
                    let comic = matches!(place.1, Some(2 | 3));
                    let tab = if comic { Some(2) } else { place.1 };
                    // (The rows for testing stand at the foot of Game, or of
                    // System where there is no Game: one home.)
                    let testing = ["geo", "catalogue"].contains(&w.id.as_str());
                    let section = if testing { Section::Game } else { place.0 };
                    homes.entry(key).or_default().insert(format!("{section:?} {tab:?} {}", w.id));
                }
            }
        }
    }
    for (key, at) in &homes {
        // The look's values are a row each.
        assert!(at.len() == 1 || *key == "look_tuning", "{key} is on {at:?}");
    }
    let elsewhere: BTreeSet<&str> = ELSEWHERE.iter().map(|e| e.0).collect();
    for key in KEYS {
        assert!(homes.contains_key(key) != elsewhere.contains(key), "{key}: on a page or on the list, not both");
    }
}

/// The real pages for `make kit-gallery`, by name: the launcher's, and a
/// driving game's with everything on.
pub fn gallery_screens() -> Vec<(String, Screen)> {
    let game = romset::games::playable("daytona").unwrap();
    let [plain, all, _] = settings();
    let scenes = [("launcher", From::Launcher, plain.clone()), ("game", From::Game, plain), ("all", From::Game, all)];
    let mut out = Vec::new();
    let mut pages = Pages::default();
    // As a player's: a row or two changed, the rest as they came.
    let changed = ["brightness", "hud_edges"];
    let own = std::array::from_fn(|i| changed.contains(&KEYS[i]));
    for (name, from, mut s) in scenes {
        (s.brightness, s.hud_edges) = (2, false);
        let scene = Scene { from, game, s, own, inherit: None };
        for place in places() {
            let tab = place.1.map_or(String::new(), |t| format!("-fine{t}"));
            let name = format!("real-{name}-{:?}{tab}", place.0).to_lowercase();
            let mut screen = build(&mut pages, &scene, place).0;
            // (The heading and the tabs, as `Pages::show` adds them.)
            if let Layout::Page(p) = &mut screen.layout {
                if !p.groups.is_empty() {
                    with_view(&scene, |view| dress(place.0, p, view, None));
                }
            }
            if !matches!(&screen.layout, Layout::Page(p) if p.groups.is_empty()) {
                out.push((name, screen));
            }
        }
    }
    pages.asking = true;
    let scene = Scene { from: From::Game, game, s: GameSettings::default(), own, inherit: None };
    let mut screen = build(&mut pages, &scene, (Section::Game, None)).0;
    if let Layout::Page(p) = &mut screen.layout {
        with_view(&scene, |view| dress(Section::Game, p, view, None));
    }
    out.push(("real-game-factory".into(), screen));
    pages.asking = false;
    // "Save for…" over Picture, and the search with what it found.
    let mut screen = build(&mut pages, &scene, (Section::Picture, None)).0;
    if let Layout::Page(p) = &mut screen.layout {
        with_view(&scene, |view| dress(Section::Picture, p, view, None));
    }
    let mut settings = Settings::for_test();
    let places = save::places(&mut settings, Some("daytona"), &["brightness"], None);
    let worded = Some(vec!["2".to_string(), "Not set".into(), "Not set".into()]);
    let list = SaveList {
        row: "brightness".into(),
        name: "Brightness".into(),
        keys: vec!["brightness"],
        changed: (vec!["brightness", "hud_edges"], 2),
        all: false,
        marked: Some("This game".into()),
        places: Some(places),
        worded,
    };
    let (list, _) = list.list().expect("looked up and worded");
    out.push(("real-save-for".into(), Screen { over: Some(Over::List(list)), ..screen.clone() }));
    let found = |id: &str, name: &str, place: &str| Found {
        id: id.into(),
        name: name.into(),
        help: String::new(),
        section: Section::Speed,
        fine: None,
        controls: None,
        place: place.into(),
    };
    let rows = vec![
        found("smooth", "In-between frames", "Speed and input lag"),
        found("temporal", "Shimmer reduction", "Picture · Fine tuning"),
    ];
    let find = Find { query: "smooth".into(), rows };
    out.push(("real-search".into(), Screen { over: Some(Over::List(find.list())), ..screen }));
    // The Esc panel and its pages.
    pages.waiting = Some(2);
    let panels = [
        ("real-esc", From::Game, Panel::Esc, None),
        ("real-esc-network", From::Network, Panel::Esc, None),
        ("real-slots", From::Game, Panel::Slots, None),
        ("real-slot-list", From::Game, Panel::Slots, Some(0)),
        ("real-cheats", From::Game, Panel::Cheats, None),
    ];
    for (name, from, panel, slot) in panels {
        (pages.panel, pages.slot) = (Some(panel), slot);
        let scene = Scene { from, game, s: GameSettings::default(), own, inherit: None };
        out.push((name.into(), build(&mut pages, &scene, (Section::Picture, None)).0));
    }
    // "Quit reModel?" over the panel and over the launcher.
    (pages.panel, pages.slot) = (Some(Panel::Esc), None);
    for (name, from, quitting) in [
        ("real-quit", From::Game, super::Quitting::Game),
        ("real-quit-network", From::Network, super::Quitting::Game),
        ("real-quit-launcher", From::Game, super::Quitting::Launcher),
    ] {
        pages.quitting = Some(quitting);
        let scene = Scene { from, game, s: GameSettings::default(), own, inherit: None };
        out.push((name.into(), build(&mut pages, &scene, (Section::Picture, None)).0));
    }
    pages.quitting = None;
    // The live dock over the game.
    (pages.panel, pages.slot) = (None, None);
    for (name, tab, from, compare) in [
        ("real-dock-light", 1, "brightness", false),
        ("real-dock-rendering", 2, "render", false),
        ("real-dock-frame", 4, "edge_glow", false),
        ("real-dock-compare", 0, "preset", true),
    ] {
        pages.tune = Some(super::tune::Tune::new(tab, from, compare));
        let scene = Scene { from: From::Game, game, s: GameSettings::default(), own, inherit: None };
        out.push((name.into(), build(&mut pages, &scene, (Section::Picture, None)).0));
    }
    pages.tune = None;
    out
}

/// A game with a value of its own for everything, away from what it
/// inherits.
fn all_of_its_own() -> Settings {
    let mut s = Settings::for_test();
    let system = s.system_for("daytona");
    let mut v = system.clone();
    let candidates = [
        "false", "true", "on", "off", "4", "3", "2", "1", "-3", "1.20", "20", "vertex", "pixel", "mip", "always",
        "never", "4:3", "16:9", "chip", "dark", "glow", "strips", "frame", "picture", "all", "none", "mine.png",
    ];
    for key in KEYS.into_iter().filter(|k| !matches!(*k, "preset" | "look_tuning")) {
        for c in candidates {
            let mut t = v.clone();
            if t.set(key, c) && t.get(key) != v.get(key) {
                v = t;
                break;
            }
        }
    }
    for name in ["outline_weight", "outline_opacity", "outline_depth"] {
        if let Some((_, p)) = model2::look::param(name) {
            v.look_tuning.insert(name.into(), format!("{}", p.max));
        }
    }
    assert!(v.look_tuning.len() >= 2, "no look values to try");
    s.edit("daytona", &v);
    s
}

pub(super) fn inherit_of(s: &mut Settings) -> Inherit {
    let system = s.system_for("daytona");
    let origins = s.resolve("daytona").1;
    let own =
        std::array::from_fn(|i| origins[i] == crate::settings::Source::Game && s.removal_changes("daytona", KEYS[i]));
    let scopes = romset::scopes::chain(romset::games::find("daytona").unwrap());
    let wider = std::array::from_fn(|i| {
        use crate::settings::Source;
        use romset::scopes::Scope;
        let at = *scopes.iter().find(|x| matches!(x, Scope::Cabinet(_)) && origins[i] == Source::Cabinet)?;
        s.says_at(at, KEYS[i]).then_some(at)
    });
    Inherit { system, own, origins, wider }
}

/// `key` pressed and let go (egui takes a second press for a repeat else).
fn press(key: egui::Key) -> [egui::Event; 2] {
    [true, false].map(|pressed| egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Default::default(),
    })
}

/// Del on a marked row takes back that row's value and no other, on every
/// section's rows, through to what the game then plays with.
#[test]
fn remove_takes_back_one_rows_value() {
    let game = romset::games::playable("daytona").unwrap();
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    let mut time = 0.0;
    let mut tried = 0;
    for place in places().into_iter().filter(|p| p.0 != Section::Controls) {
        let mut s = all_of_its_own();
        let scene = |s: &mut Settings| {
            let values = s.resolve("daytona").0;
            let inherit = Some(inherit_of(s));
            Scene { from: From::Game, game, s: values, own: [true; KEYS.len()], inherit }
        };
        let screen = build(&mut Pages::default(), &scene(&mut s), place).0;
        let Layout::Page(page) = &screen.layout else { continue };
        let marked: Vec<String> = page
            .groups
            .iter()
            .flat_map(|g| &g.entries)
            .filter_map(|e| match e {
                Entry::Row(r) if r.changed.is_some() => Some(r.id.clone()),
                _ => None,
            })
            .collect();
        for id in marked {
            let mut s = all_of_its_own();
            let scene = scene(&mut s);
            let mut files = s.clone();
            let before = scene.s.clone();
            let mut pages = Pages::default();
            (pages.section, pages.fine) = place;
            let mut values = before.clone();
            let mut actions = Vec::new();
            let (mut fullscreen, mut picture) = (false, PictureState::default());
            for key in [None, None, Some(egui::Key::Delete), None] {
                if key.is_none() {
                    pages.kit.focus(&id);
                }
                time += 0.1;
                let events = key.into_iter().flat_map(press);
                let raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))),
                    time: Some(time),
                    events: events.collect(),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(raw, |ui| {
                    let mut prefs = Prefs { fullscreen: &mut fullscreen, overlay: None, vrr: None };
                    with_view(&scene, |view| {
                        pages.show(ui.ctx(), &mut values, &mut prefs, view, None, &mut actions, &mut picture);
                    });
                });
                out.textures_delta.clear();
                pages.commit(&mut files, Some("daytona"));
            }
            // (As the player does: what the menu changed; what it took out is
            // written already.)
            assert!(actions.is_empty(), "{place:?} {id}");
            let done = pages.undo.len();
            s = files;
            if values != before {
                s.edit("daytona", &values);
            }
            let after = s.resolve("daytona").0;
            let diff: Vec<&str> = KEYS.into_iter().filter(|k| before.get(k) != after.get(k)).collect();
            let at = format!("{place:?} {id}: {diff:?} {done}");
            assert!(!diff.is_empty(), "{at}: said Removed and changed nothing");
            match id.as_str() {
                "preset" => assert!(diff.iter().all(|k| *k == "preset" || PRESET_KEYS.contains(k)), "{at}"),
                _ if model2::look::param(&id).is_some() && diff == ["look_tuning"] => {
                    let mut rest = before.look_tuning.clone();
                    rest.remove(&id);
                    assert_eq!(after.look_tuning, rest, "{at}");
                }
                "frame" => assert!(diff.iter().all(|k| matches!(*k, "bezel" | "bezel_frame")), "{at}"),
                _ => assert_eq!(diff.len(), 1, "{at}"),
            }
            tried += 1;
        }
    }
    assert!(tried > 20, "{tried}");
}

/// A value the game's style gives has no line of its own to take out.
#[test]
fn a_styles_value_is_not_marked_as_one_to_remove() {
    let mut s = Settings::for_test();
    let mut v = s.system_for("daytona");
    v.apply_preset(Preset::Enhanced, romset::games::find("daytona").ok());
    s.edit("daytona", &v);
    assert!(s.removal_changes("daytona", "preset"));
    for key in PRESET_KEYS {
        assert!(!s.removal_changes("daytona", key), "{key}");
    }
}

/// One frame of `pages` over `scene` with `key` pressed.
fn one_frame(
    ctx: &egui::Context,
    pages: &mut Pages,
    scene: &Scene,
    time: f64,
    key: Option<egui::Key>,
) -> (bool, std::time::Duration) {
    let events = key.into_iter().flat_map(press);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))),
        time: Some(time),
        events: events.collect(),
        ..Default::default()
    };
    let (mut values, mut fullscreen, mut picture) = (scene.s.clone(), false, PictureState::default());
    let mut left = false;
    let mut out = ctx.run_ui(raw, |ui| {
        let mut prefs = Prefs { fullscreen: &mut fullscreen, overlay: None, vrr: None };
        with_view(scene, |view| {
            let mut actions = Vec::new();
            left = pages.show(ui.ctx(), &mut values, &mut prefs, view, None, &mut actions, &mut picture).is_some();
        });
    });
    out.textures_delta.clear();
    (left, out.viewport_output[&egui::ViewportId::ROOT].repaint_delay)
}

#[test]
fn back_closes_the_factory_question_and_a_quiet_page_rests() {
    let game = romset::games::playable("daytona").unwrap();
    let scene = Scene { from: From::Game, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    let mut pages = Pages { section: Section::Game, asking: true, ..Pages::default() };
    one_frame(&ctx, &mut pages, &scene, 1.0, None);
    one_frame(&ctx, &mut pages, &scene, 1.1, None);
    let (left, _) = one_frame(&ctx, &mut pages, &scene, 1.2, Some(egui::Key::Escape));
    assert!(!pages.asking && !left);
    let mut delay = std::time::Duration::ZERO;
    for n in 0..8 {
        delay = one_frame(&ctx, &mut pages, &scene, 2.0 + n as f64, None).1;
    }
    assert!(delay > std::time::Duration::from_secs(1), "{delay:?}");
    // Put away in the middle of a drag: the drag is over.
    pages.kit.hold_slider("volume");
    pages.hide();
    assert!(!pages.dragging() && !pages.shows_picture());
}

/// Each section of the system's settings names the games that keep their own
/// values for what is on it.
#[test]
fn a_sections_note_names_its_own_keepers() {
    use crate::menu::page_keys;
    assert!(page_keys(1).contains(&"wide") && !page_keys(0).contains(&"wide"));
    let game = romset::games::playable("daytona").unwrap();
    let scene =
        Scene { from: From::Launcher, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
    // (Game is no section of the system's settings.)
    let sections = [(Section::Picture, 0), (Section::Screen, 1), (Section::Speed, 2), (Section::Sound, 3)];
    for (section, page) in sections {
        let mut pages = Pages { section, ..Pages::default() };
        let (screen, _) = build(&mut pages, &scene, (section, None));
        let said = format!("{screen:?}");
        for other in 0..5 {
            assert_eq!(said.contains(&format!("Keeper{other} keeps")), other == page, "{section:?} {other}");
        }
    }
}

/// With nothing pressed no section of the launcher's settings asks to be
/// drawn again at once, so the launcher can rest under it. (Controls
/// measures the devices.)
#[test]
fn a_quiet_section_asks_for_no_frames() {
    let game = romset::games::playable("daytona").unwrap();
    let scene =
        Scene { from: From::Launcher, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
    for section in [Section::Picture, Section::Screen, Section::Speed, Section::Sound, Section::Game, Section::System] {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut pages = Pages { section, ..Pages::default() };
        let mut delay = std::time::Duration::ZERO;
        for i in 0..5 {
            delay = one_frame(&ctx, &mut pages, &scene, 1.0 + f64::from(i), None).1;
        }
        assert!(delay > std::time::Duration::from_secs(1), "{section:?} {delay:?}");
    }
}

/// A page that had the game's picture and is closed wants none.
#[test]
fn a_closed_page_wants_no_picture() {
    let game = romset::games::playable("daytona").unwrap();
    let scene = Scene { from: From::Game, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    let mut pages = Pages { section: Section::Picture, ..Pages::default() };
    pages.has_game = true;
    pages.live = Some(Live {
        texture: egui::TextureId::User(1),
        uv: egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        aspect: 4.0 / 3.0,
    });
    for i in 0..2 {
        one_frame(&ctx, &mut pages, &scene, 1.0 + f64::from(i), None);
    }
    assert!(pages.wants_picture() && pages.shows_picture());
    pages.hide();
    assert!(!pages.wants_picture() && !pages.shows_picture() && pages.live.is_none());
}

/// A style's value is said to be the style's, not "not changed".
#[test]
fn a_styles_value_is_said_to_be_the_styles() {
    let game = romset::games::playable("daytona").unwrap();
    let preset = KEYS.iter().position(|k| *k == "preset").unwrap();
    let mut inherit = Inherit {
        system: GameSettings::default(),
        own: [false; KEYS.len()],
        origins: [crate::settings::Source::Default; KEYS.len()],
        wider: [None; KEYS.len()],
    };
    inherit.own[preset] = true;
    for k in PRESET_KEYS {
        if let Some(i) = KEYS.iter().position(|x| *x == k) {
            inherit.origins[i] = crate::settings::Source::Game;
        }
    }
    let s = GameSettings { preset: Preset::Comic, ..GameSettings::default() };
    let scene = Scene { from: From::Game, game, s, own: inherit.own, inherit: Some(inherit) };
    let (screen, _) = build(&mut Pages::default(), &scene, (Section::Picture, Some(0)));
    assert!(format!("{screen:?}").contains("From the picture style."));
}

/// Taking the game's own style back leaves what was set by hand on Speed,
/// though a style sets it too.
#[test]
fn removing_the_style_keeps_smooth_motion_set_by_hand() {
    let mut s = Settings::for_test();
    let mut v = s.system_for("daytona");
    v.apply_preset(Preset::Comic, romset::games::find("daytona").ok());
    s.edit("daytona", &v);
    let mut v = s.resolve("daytona").0;
    let hand = !v.smooth;
    v.smooth = hand;
    s.edit("daytona", &v);
    assert!(s.removal_changes("daytona", "preset"));
    s.reset_keys("daytona", picture::style_keys());
    let after = s.resolve("daytona").0;
    assert_eq!((after.preset, after.smooth), (Preset::Original, hand));
}
