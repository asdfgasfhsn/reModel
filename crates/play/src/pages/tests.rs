//! Every page of the settings screen, at the launcher and in a game, against
//! the kit's limits and its fonts, and every setting's one home.

use super::*;
use crate::kit::limits;
use crate::menu::{CheatRow, Inherit, Keeps, SystemView};
use crate::settings::KEYS;
use std::collections::{BTreeMap, BTreeSet};

/// Where the screen is open from.
#[derive(Clone, Copy, Debug, PartialEq)]
enum From {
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

struct Scene {
    from: From,
    game: &'static romset::Game,
    s: GameSettings,
    /// Which settings the game has its own value for.
    own: [bool; KEYS.len()],
}

fn with_view<R>(scene: &Scene, f: impl FnOnce(&View) -> R) -> R {
    let (from, game) = (scene.from, scene.game);
    let playing = matches!(from, From::Game | From::Link(_) | From::Network);
    let look = model2::look::Look::default();
    let system = SystemView { rom: "roms".into(), games: 12, packs_default: "packs".into(), ..Default::default() };
    let cheats = [CheatRow { label: "Infinite time".into(), on: true }];
    let inherit = Inherit {
        system: GameSettings::default(),
        own: scene.own,
        origins: [crate::settings::Source::Default; KEYS.len()],
    };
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
        quit_row: false,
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
                out.push(Scene { from, game, s, own: [true; KEYS.len()] });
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
        with_view(&Scene { from, game, s: GameSettings::default(), own: [true; KEYS.len()] }, Section::shown)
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
/// "Remove" where the value is the game's own, and nothing anywhere else.
#[test]
fn what_x_is_said_to_do_is_what_it_does() {
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    let mut pages = Pages::default();
    let mut kit = Kit::default();
    let mut tried = [0, 0];
    let game = romset::games::playable("daytona").unwrap();
    let own = std::array::from_fn(|i| ["brightness", "hud_edges", "free_play", "exact", "sfx_db"].contains(&KEYS[i]));
    let scene = Scene { from: From::Game, game, s: GameSettings::default(), own };
    for place in places() {
        let screen = build(&mut pages, &scene, place).0;
        let Layout::Page(page) = &screen.layout else { continue };
        let rows: Vec<(String, bool)> = page
            .groups
            .iter()
            .flat_map(|g| &g.entries)
            .filter_map(|e| match e {
                Entry::Row(r) => Some((r.id.clone(), r.changed.is_some())),
                _ => None,
            })
            .collect();
        for (id, changed) in rows {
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
            let hinted = kit.painted("Remove");
            let removes = got.contains(&Event::Remove(id.clone()));
            assert_eq!((hinted, removes), (changed, changed), "{place:?} {id}: {got:?}");
            tried[changed as usize] += 1;
        }
    }
    assert!(tried[0] > 10 && tried[1] >= 4, "{tried:?}");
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
    ("wheel_dead", "no row anywhere: the settings file (Controls will have it)"),
    ("wheel_curve", "no row anywhere: the settings file (Controls will have it)"),
    ("steer_lock", "no row anywhere: the settings file (Controls will have it)"),
    ("gear_lever", "no row anywhere: the settings file (Controls will have it)"),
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
        let scene = Scene { from, game, s, own };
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
    let scene = Scene { from: From::Game, game, s: GameSettings::default(), own };
    let mut screen = build(&mut pages, &scene, (Section::Game, None)).0;
    if let Layout::Page(p) = &mut screen.layout {
        with_view(&scene, |view| dress(Section::Game, p, view, None));
    }
    out.push(("real-game-factory".into(), screen));
    out
}
