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
    with_saves(scene, &[], f)
}

/// [`with_view`] for a player that offers `offers`.
fn with_view_offering<R>(scene: &Scene, offers: crate::menu::Offers, f: impl FnOnce(&View) -> R) -> R {
    with_saves_offering(scene, &[], offers, f)
}

fn with_saves<R>(scene: &Scene, saves: &[Option<crate::saves::SlotInfo>], f: impl FnOnce(&View) -> R) -> R {
    with_saves_offering(scene, saves, crate::menu::Offers::ALL, f)
}

fn with_saves_offering<R>(
    scene: &Scene,
    saves: &[Option<crate::saves::SlotInfo>],
    offers: crate::menu::Offers,
    f: impl FnOnce(&View) -> R,
) -> R {
    let (from, game) = (scene.from, scene.game);
    let playing = matches!(from, From::Game | From::Link(_) | From::Network);
    let look = model2::look::Look::default();
    let keepers = std::array::from_fn(|page| vec![format!("Keeper{page}")]);
    let system =
        SystemView { rom: "roms".into(), games: 12, packs_default: "packs".into(), keepers, ..Default::default() };
    let cheats = [CheatRow { label: "Infinite time".into(), on: true }];
    let inherit = Inherit {
        system: GameSettings::default(),
        plain: GameSettings::default(),
        own: scene.own,
        origins: [crate::settings::Source::Default; KEYS.len()],
        wider: [None; KEYS.len()],
    };
    let inherit = scene.inherit.clone().unwrap_or(inherit);
    let files = ["mine.png".to_string()];
    let view = View {
        playing: playing.then_some(game.title),
        // (A Model 3 set has no Model 2 game behind it.)
        game: (from != From::Launcher && !offers.model3).then_some(game),
        // (Its entry instead, as the launcher gives it.)
        set: (from != From::Launcher && offers.model3).then(|| *romset::catalogue::model3("scud").expect("a set")),
        offers,
        saves,
        max_anisotropy: 16,
        temporal_supported: true,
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
        players: "Just you",
        players_set: false,
        menu_sounds: true,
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
    let mut out: Vec<_> = Section::SETTINGS.iter().map(|s| (*s, None)).collect();
    out.extend([Section::Cabinet, Section::Cheats, Section::Players].map(|s| (s, None)));
    out.extend((0..=sight::PAGE).map(|t| (Section::Picture, Some(t))));
    out
}

fn build(pages: &mut Pages, scene: &Scene, place: (Section, Option<usize>)) -> (Screen, Vec<Wired>) {
    (pages.section, pages.fine) = place;
    let (mut fullscreen, mut vrr, mut overlay) = (false, false, crate::overlay::Setting::default());
    let prefs = Prefs { fullscreen: &mut fullscreen, overlay: Some(&mut overlay), vrr: Some(&mut vrr) };
    with_view(scene, |view| {
        // (A section not shown here has no page: nor has a tab past the last.)
        // (Fine tuning is Settings'; a gun game has the crosshairs' page.)
        let sights = place.1 == Some(sight::PAGE) && sight::applies(view);
        if !Section::shown(view).contains(&place.0) || view.system.is_none() && place.1.is_some() && !sights {
            let layout = Layout::Page(Page::default());
            return (Screen { layout, over: None }, Vec::new());
        }
        pages.build(&scene.s, &prefs, view)
    })
}

/// The Model 3 player's pages (`m3::menu::offers`): the rows of the Model 2
/// renderer and geometrizer and the HUD row left out, the bezel rows kept, its own Render resolution and
/// no texture pack tab, Back to games only from the launcher.
#[test]
fn a_model_3_set_has_its_players_rows_only() {
    let game = romset::games::playable("daytona").unwrap();
    let scene = Scene { from: From::Game, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
    let mut offers = crate::m3::menu::offers(true, false);
    // (As its session has it.)
    offers.photo = true;
    let mut pages = Pages::default();
    let (mut fullscreen, mut vrr, mut overlay) = (false, false, crate::overlay::Setting::default());
    let mut ids = BTreeSet::new();
    // (Its game's settings, and Settings as it opens from there.)
    let settings = Scene { from: From::Launcher, s: GameSettings::default(), inherit: None, ..scene };
    for (scene, place) in [&scene, &settings].into_iter().flat_map(|s| places().into_iter().map(move |p| (s, p))) {
        (pages.section, pages.fine) = place;
        let prefs = Prefs { fullscreen: &mut fullscreen, overlay: Some(&mut overlay), vrr: Some(&mut vrr) };
        let screen = with_view_offering(scene, offers, |view| pages.build(&scene.s, &prefs, view).0);
        if let Layout::Page(page) = &screen.layout {
            if place == (Section::Picture, Some(2)) {
                // (A running game has the look's values as well.)
                let comic = if scene.from == From::Game { "Comic lines" } else { "Comic look" };
                assert_eq!(page.sub_tabs.iter().map(|t| t.label.as_str()).collect::<Vec<_>>()[2], comic);
            }
            for e in page.groups.iter().flat_map(|g| &g.entries) {
                if let Entry::Row(r) = e {
                    ids.insert(r.id.clone());
                }
            }
        }
    }
    // The bezel rows are both boards' (the shared surround); the HUD's is Model 2's 2D HUD.
    for gone in ["temporal", "shading", "pack", "materials", "geo", "hud_edges"] {
        assert!(!ids.contains(gone), "{gone}: {ids:?}");
    }
    for kept in [
        "preset",
        "render",
        "aa",
        "shader",
        "bloom",
        "wide",
        "run_ahead",
        "smooth",
        "exact",
        "factory",
        // (Start the game over: Cabinet's last row, as a Model 2 game's.)
        "reset",
        "frame",
        "edge_glow",
        "lighting",
        "bezel_fill",
        "bezel_wide",
    ] {
        assert!(ids.contains(kept), "{kept}: {ids:?}");
    }
    // Over the game: no Back to games when it was started from the command line.
    pages.panel = Some(esc::Panel::Esc);
    let prefs = Prefs { fullscreen: &mut fullscreen, overlay: Some(&mut overlay), vrr: Some(&mut vrr) };
    let screen = with_view_offering(&scene, offers, |view| pages.build(&scene.s, &prefs, view).0);
    let Layout::Side(side) = &screen.layout else { panic!("the Esc panel") };
    let rows: Vec<&str> = side
        .blocks
        .iter()
        .flatten()
        .filter_map(|e| match e {
            Entry::Row(r) => Some(r.id.as_str()),
            _ => None,
        })
        .collect();
    assert!(!rows.contains(&"games") && rows.contains(&"photo"), "{rows:?}");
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
    for from in [From::Game, From::Link(2), From::GamePage] {
        let shown = tried(from, "daytona");
        assert!(shown.iter().all(|s| Section::GAME.contains(s)), "a game's chapters: {from:?} {shown:?}");
        assert!(shown.contains(&Picture) && shown.contains(&Players), "{from:?} {shown:?}");
    }
    assert_eq!(tried(From::Launcher, "daytona"), Section::SETTINGS, "Settings has no chapter and no Game");
    assert!(!tried(From::GamePage, "hotd").contains(&Players), "nobody to share with");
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
    ("side_panels", "the Game settings of the games that have them"),
    ("wheel_dead", "Controls' pages"),
    ("wheel_curve", "Controls' pages"),
    ("steer_lock", "Controls' pages"),
    ("gear_lever", "Controls' pages"),
    ("stick_aim", "Controls' pages"),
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
    ("gun_border_width", "Picture, while the gun border is on"),
    ("gun_border_light", "Picture, while the gun border is on"),
];

/// Every settings key is on one page (Fine tuning's two comic tabs hold the
/// look's values between them) or on the list above. The Esc menu's Picture
/// and Advanced pages are not counted: they go with the live dock.
#[test]
fn every_setting_has_exactly_one_home() {
    let mut homes: BTreeMap<(bool, &str), BTreeSet<String>> = BTreeMap::new();
    let mut pages = Pages::default();
    for scene in scenes() {
        for place in places() {
            for w in build(&mut pages, &scene, place).1 {
                // The style cards set every picture row, and are only the
                // home of the style itself.
                // ("Light" is the three rows it stands for, in a sheet.)
                let keys = match w.id.as_str() {
                    "preset" => &w.keys[..1],
                    "light" => &[][..],
                    _ => w.keys,
                };
                for key in keys {
                    let comic = matches!(place.1, Some(3 | 4));
                    let tab = if comic { Some(3) } else { place.1 };
                    // (A game's row and the Settings one it follows are one
                    // home each.)
                    let game = scene.from != From::Launcher;
                    homes.entry((game, key)).or_default().insert(format!("{:?} {tab:?} {}", place.0, w.id));
                }
            }
        }
    }
    for ((_, key), at) in &homes {
        // The look's values are a row each.
        assert!(at.len() == 1 || *key == "look_tuning", "{key} is on {at:?}");
    }
    let elsewhere: BTreeSet<&str> = ELSEWHERE.iter().map(|e| e.0).collect();
    for key in KEYS {
        // (A filter's controls are cells of the dock, kept with the row.)
        let listed = elsewhere.contains(key) || key.starts_with("shader.");
        assert!(homes.keys().any(|k| k.1 == key) != listed, "{key}: on a page or on the list, not both");
    }
}

/// The settings with a row for one board's games only, and why. A new setting
/// that reaches one board and not the other fails
/// [`both_boards_have_every_setting`] until it is wired there too or listed
/// here with its reason (docs/design/board-interface.md).
const MODEL2_SETTINGS: &[(&str, &str)] = &[
    ("crease", "the Model 2 renderer's: the Model 3 renderer has no such pass"),
    ("depth", "the Model 2 renderer's: the Model 3 renderer has no such pass"),
    ("link_pack", "texture packs are made for Model 2 games"),
    ("materials", "texture packs are made for Model 2 games"),
    ("materials_relief", "texture packs are made for Model 2 games"),
    ("shading", "the Model 2 renderer's: the Model 3 renderer has no such pass"),
    ("shading_balance", "the Model 2 renderer's: the Model 3 renderer has no such pass"),
    ("shading_fine", "the Model 2 renderer's: the Model 3 renderer has no such pass"),
    ("side_panels", "Behind Enemy Lines' own border art"),
    ("stipple", "the Model 2 renderer's: the Model 3 renderer has no such pass"),
    ("temporal", "the Model 2 renderer's: the Model 3 renderer has no such pass"),
    ("tex_filter", "texture packs are made for Model 2 games"),
    ("trigger_flash", "the Model 3 gun games have no flash (docs/play.md, \"Trigger flash\")"),
];
const MODEL3_SETTINGS: &[(&str, &str)] = &[];

/// The settings `scene`'s pages have a row for, as `view` makes them.
fn rows_for(
    scene: &Scene,
    offers: crate::menu::Offers,
    set: Option<romset::catalogue::Entry>,
) -> BTreeSet<&'static str> {
    let mut keys = BTreeSet::new();
    let mut pages = Pages::default();
    for place in places() {
        (pages.section, pages.fine) = place;
        let (mut full, mut vrr, mut overlay) = (false, false, crate::overlay::Setting::default());
        let prefs = Prefs { fullscreen: &mut full, overlay: Some(&mut overlay), vrr: Some(&mut vrr) };
        let wired = with_view_offering(scene, offers, |view| {
            let set = set.or(view.set);
            pages.build(&scene.s, &prefs, &View { set, rumble: Default::default(), ..*view }).1
        });
        // (A style stands for every picture row, and "Light" for three.)
        for w in wired.iter().filter(|w| w.id != "light") {
            keys.extend(if w.id == "preset" { &w.keys[..1] } else { w.keys });
        }
    }
    keys
}

#[test]
fn both_boards_have_every_setting() {
    let (mut model2, mut model3) = (BTreeSet::new(), BTreeSet::new());
    for from in [From::Game, From::GamePage, From::Link(2), From::Network] {
        for s in settings() {
            let s = GameSettings { gun_border: true, ..s };
            let scene = |game| Scene { from, game, s: s.clone(), own: [true; KEYS.len()], inherit: None };
            for game in romset::games::ALL.iter().filter(|g| romset::games::playable(g.id).is_some()) {
                model2.extend(rows_for(&scene(game), crate::menu::Offers::ALL, None));
            }
            let stand_in = romset::games::playable("daytona").unwrap();
            for e in romset::games::model3::SETS {
                let offers = crate::m3::menu::offers_for(e.id, true, true);
                model3.extend(rows_for(&scene(stand_in), offers, Some(*e)));
            }
        }
    }
    let listed = |l: &[(&'static str, &str)]| l.iter().map(|e| e.0).collect::<BTreeSet<_>>();
    let only2: BTreeSet<_> = model2.difference(&model3).copied().collect();
    let only3: BTreeSet<_> = model3.difference(&model2).copied().collect();
    assert_eq!(only2, listed(MODEL2_SETTINGS), "rows only Model 2 games have");
    assert_eq!(only3, listed(MODEL3_SETTINGS), "rows only Model 3 games have");
}

/// The real pages for `make kit-gallery`, by name: the launcher's, and a
/// driving game's with everything on.
pub fn stopped_panel() -> Screen {
    let game = romset::games::playable("indy500").unwrap();
    let mut pages = Pages::default();
    pages.wheel.stop_key();
    pages.panel = Some(Panel::Esc);
    let scene = Scene { from: From::Game, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
    build(&mut pages, &scene, (Section::Picture, None)).0
}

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
    let mut screen = build(&mut pages, &scene, (Section::Cabinet, None)).0;
    if let Layout::Page(p) = &mut screen.layout {
        with_view(&scene, |view| dress(Section::Cabinet, p, view, None));
    }
    out.push(("real-game-factory".into(), screen));
    pages.asking = false;
    // The search with what it found.
    let mut screen = build(&mut pages, &scene, (Section::Picture, None)).0;
    if let Layout::Page(p) = &mut screen.layout {
        with_view(&scene, |view| dress(Section::Picture, p, view, None));
    }
    let found = |id: &str, name: &str, place: &str| Found {
        id: id.into(),
        name: name.into(),
        help: String::new(),
        section: Section::Display,
        fine: None,
        controls: None,
        place: place.into(),
        dock: false,
        off: false,
    };
    let rows = vec![
        found("smooth", "In-between frames", "Display"),
        found("temporal", "Shimmer reduction", "Picture · Fine tuning"),
    ];
    let find = Find { query: "smooth".into(), rows };
    out.push(("real-search".into(), Screen { over: Some(Over::List(find.list())), ..screen }));
    // The Esc panel and its pages.
    pages.waiting = Some(2);
    let panels = [
        ("real-esc", From::Game, Panel::Esc, None),
        ("real-esc-network", From::Network, Panel::Esc, None),
        ("real-help", From::Game, Panel::Help, None),
        ("real-slots", From::Game, Panel::Slots, None),
        ("real-slot-list", From::Game, Panel::Slots, Some(0)),
    ];
    for (name, from, panel, slot) in panels {
        (pages.panel, pages.slot) = (Some(panel), slot);
        let scene = Scene { from, game, s: GameSettings::default(), own, inherit: None };
        out.push((name.into(), build(&mut pages, &scene, (Section::Picture, None)).0));
    }
    // "Quit reModel?" over the launcher.
    (pages.panel, pages.slot) = (None, None);
    pages.quitting = true;
    let scene = Scene { from: From::Game, game, s: GameSettings::default(), own, inherit: None };
    out.push(("real-quit-launcher".into(), build(&mut pages, &scene, (Section::Picture, None)).0));
    pages.quitting = false;
    // The live dock over the game.
    (pages.panel, pages.slot) = (None, None);
    for (name, tab, compare) in [
        ("real-dock-look", 0, false),
        ("real-dock-light", 1, false),
        ("real-dock-shape", 2, false),
        ("real-dock-frame", 3, false),
        ("real-dock-rendering", 4, false),
        ("real-dock-compare", 0, true),
    ] {
        let mut tune = super::tune::Tune::new(tab, super::tune::OVER, false);
        tune.compare = compare;
        pages.tune = Some(tune);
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

pub(super) fn inherit_of(s: &mut Settings, set: &str) -> Inherit {
    let origins = s.resolve(set).1;
    crate::inherit_for(s, set, &origins)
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
            let inherit = Some(inherit_of(s, "daytona"));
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
                "light" => assert!(diff.iter().all(|k| matches!(*k, "brightness" | "gamma" | "black_level")), "{at}"),
                _ => assert_eq!(diff.len(), 1, "{at}"),
            }
            tried += 1;
        }
    }
    assert!(tried >= 8, "{tried}");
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
    let mut pages = Pages { section: Section::Cabinet, asking: true, ..Pages::default() };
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
    // (The shape and the bezel are on Picture, with its own.)
    let sections: [(Section, &[usize]); 3] =
        [(Section::Picture, &[0, 1]), (Section::Display, &[2]), (Section::Sound, &[3])];
    for (section, theirs) in sections {
        let mut pages = Pages { section, ..Pages::default() };
        let (screen, _) = build(&mut pages, &scene, (section, None));
        let said = format!("{screen:?}");
        for other in 0..5 {
            assert_eq!(said.contains(&format!("Keeper{other} keeps")), theirs.contains(&other), "{section:?} {other}");
        }
    }
}

/// A game's settings say where their values come from for either board's
/// set (a Model 3 set's pages had no such line, its `View::game` being None).
#[test]
fn a_game_s_settings_say_what_they_follow_on_both_boards() {
    let game = romset::games::playable("daytona").unwrap();
    let scene = Scene { from: From::Game, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
    let model3 = *romset::games::model3::SETS.iter().find(|e| e.id == "daytona2").unwrap();
    with_view_offering(&scene, Default::default(), |view| {
        let model3 = View { set: Some(model3), game: None, rumble: Default::default(), ..*view };
        for view in [view, &model3] {
            assert_eq!(sheet_note(Section::Picture, view, false), "Everything here follows Settings.");
            assert_eq!(sheet_note(Section::Controls, view, false), "For every driving game: Settings > Controls");
        }
    });
}

/// With nothing pressed no section of the launcher's settings asks to be
/// drawn again at once, so the launcher can rest under it. (Controls
/// measures the devices.)
#[test]
fn a_quiet_section_asks_for_no_frames() {
    let game = romset::games::playable("daytona").unwrap();
    let scene =
        Scene { from: From::Launcher, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
    for section in [Section::Picture, Section::Display, Section::Sound, Section::System] {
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
    let scene =
        Scene { from: From::Launcher, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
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
        plain: GameSettings::default(),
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
    // (The dock's cells are these rows: a game's chapter has no Fine tuning.)
    let mut pages = Pages::default();
    (pages.section, pages.fine) = (Section::Picture, Some(0));
    let (mut fullscreen, mut vrr, mut overlay) = (false, false, crate::overlay::Setting::default());
    let prefs = Prefs { fullscreen: &mut fullscreen, overlay: Some(&mut overlay), vrr: Some(&mut vrr) };
    let screen = with_view(&scene, |view| pages.build(&scene.s, &prefs, view).0);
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

/// The settings screen over `indy500` with a made-up wheel, driven as a
/// player does: egui's keys and pointer.
struct Player {
    ctx: egui::Context,
    pages: Pages,
    desk: controls::scenes::Desk,
    settings: GameSettings,
    time: f64,
}

impl Player {
    fn new() -> Player {
        let mut desk = controls::scenes::Desk::new("indy500");
        desk.force_wheel(controls::force_scenes::G29, "Logitech G29");
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut pages = Pages::default();
        std::mem::swap(&mut pages.wheel, &mut desk.force);
        pages.open(Section::Controls, false);
        let mut s = Player { ctx, pages, desk, settings: GameSettings::default(), time: 0.0 };
        s.pages.controls_tab(0);
        s.frames(3);
        s
    }

    fn frame(&mut self, events: Vec<egui::Event>) {
        self.time += 0.02;
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let game = romset::games::playable("indy500").unwrap();
        // (Wheel force is in Settings, which names no game.)
        let scene =
            Scene { from: From::Launcher, game, s: self.settings.clone(), own: [false; KEYS.len()], inherit: None };
        let (pages, settings, rig) = (&mut self.pages, &mut self.settings, &mut self.desk.rig);
        let (mut fullscreen, mut vrr, mut overlay) = (false, false, crate::overlay::Setting::default());
        let mut picture = crate::menu::PictureState::default();
        let mut out = with_view(&scene, |view| {
            self.ctx.run_ui(raw, |ui| {
                let mut prefs = Prefs { fullscreen: &mut fullscreen, overlay: Some(&mut overlay), vrr: Some(&mut vrr) };
                let devices = Devices { joy: &mut rig.j, bindings: Some(&mut rig.b) };
                let mut actions = Vec::new();
                pages.show(ui.ctx(), settings, &mut prefs, view, Some(devices), &mut actions, &mut picture);
            })
        });
        out.textures_delta.clear();
    }

    fn frames(&mut self, n: usize) {
        (0..n).for_each(|_| self.frame(Vec::new()));
    }

    /// `ms` pass on the screen's clock, the wheel's thread keeping up.
    fn pass(&mut self, ms: u64) {
        for _ in 0..ms / 100 {
            self.pages.skew += std::time::Duration::from_millis(100);
            let now = std::time::Instant::now() + self.pages.skew;
            if let Some(run) = self.pages.wheel.run() {
                if matches!(run.push, crate::wheel_force::Push::Pushing { until, .. } if now >= until) {
                    run.keep_up(now, false);
                }
            }
            self.frame(Vec::new());
        }
        match self.pages.wheel.run() {
            Some(run) => run.keep_up(std::time::Instant::now() + self.pages.skew, true),
            None => std::thread::sleep(std::time::Duration::from_millis(40)),
        }
        self.frames(2);
    }

    fn key(&mut self, key: egui::Key) {
        let press = |pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Default::default(),
        };
        self.frame(vec![press(true)]);
        self.frame(vec![press(false)]);
        // (A step's first button ignores a press just after it appears.)
        self.time += 1.0;
        self.frames(2);
    }

    fn pointer(&mut self, at: egui::Pos2, pressed: bool) {
        let button = egui::PointerButton::Primary;
        let click = egui::Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() };
        self.frame(vec![egui::Event::PointerMoved(at), click]);
    }

    fn click_at(&mut self, at: egui::Pos2) {
        self.time += 1.0;
        self.frame(vec![egui::Event::PointerMoved(at)]);
        self.pointer(at, true);
        self.pointer(at, false);
        self.frames(2);
    }

    fn rect(&self, id: egui::Id) -> egui::Rect {
        self.ctx.read_response(id).expect("on screen").rect
    }

    /// A row, scrolled into view.
    fn row(&mut self, id: &str) -> egui::Rect {
        self.pages.focus(id);
        self.frames(40);
        self.pages.kit.row_rect(id).expect("on screen")
    }

    fn button(&mut self, i: usize) {
        let at = self.rect(crate::kit::button_id(i)).center();
        self.click_at(at);
    }

    fn saved(&self) -> crate::wheel_force::Saved {
        self.desk.rig.j.wheel_saved(self.pages.wheel.here().unwrap().key)
    }

    fn at(&self) -> usize {
        self.pages.wheel.run().expect("a run").at()
    }

    fn wheel_button(&mut self, n: u16) {
        let e = crate::pages::controls::force_scenes::wheel_code(n);
        let now = self.desk.rig.now;
        self.pages.wheel.input(controls::scenes::WHEEL, e, 1.0, now);
        self.frames(3);
    }
}

#[test]
fn the_first_run_by_keyboard() {
    use egui::Key;
    let mut s = Player::new();
    s.pages.focus(controls::FORCE_ROW);
    s.frames(2);
    s.key(Key::Enter);
    s.key(Key::ArrowRight);
    assert_eq!(s.at(), 0, "On starts the test");
    s.key(Key::Enter);
    // (Kept, if the wheel is still opening.)
    s.pass(100);
    assert_eq!(s.at(), 1);
    s.pass(3200);
    s.pass(1400);
    s.key(Key::ArrowLeft);
    s.pass(3200);
    s.pass(1400);
    s.key(Key::ArrowRight);
    assert_eq!(s.at(), 2);
    s.pass(3400);
    // (As the player's loop gives it while the screen listens.)
    assert!(s.pages.listens() && !s.pages.listens_to_pads());
    s.pages.caught(None, Capture::Key("KeyK".into()));
    s.frames(3);
    assert_eq!(s.at(), 3);
    // Up to the slider, one step up, and down to the buttons again.
    // On the slider: one step up, then down to the buttons.
    s.key(Key::ArrowRight);
    s.key(Key::ArrowDown);
    s.key(Key::ArrowRight);
    s.key(Key::Enter);
    let saved = s.saved();
    assert!(s.pages.wheel.run().is_none() && saved.on && saved.tested, "{saved:?}");
    assert_eq!(
        saved.strength,
        Some(crate::wheel_force::Limits::default().default + 5),
        "the slider works in a step's block"
    );
    assert_eq!(saved.stop, crate::wheel_force::Stop::Key(winit::keyboard::KeyCode::KeyK));
}

#[test]
fn the_first_run_by_mouse_with_the_wheels_button_to_stop() {
    let mut s = Player::new();
    let at = s.row(controls::FORCE_ROW).center();
    s.click_at(at);
    // The switch's right half is On.
    let r = s.row(controls::FORCE_ROW);
    s.click_at(egui::pos2(r.right() - 48.0, r.center().y));
    assert_eq!(s.at(), 0, "On starts the test");
    s.button(0);
    // (Kept, if the wheel is still opening.)
    s.pass(100);
    s.pass(3200);
    s.pass(1400);
    s.button(0);
    s.pass(3200);
    s.pass(1400);
    s.button(1);
    assert_eq!(s.at(), 2);
    s.pass(3400);
    s.wheel_button(9);
    assert_eq!(s.at(), 3);
    // Drag the slider to its far end.
    let r = s.pages.kit.row_rect("wheel-strength").expect("on screen");
    let from = egui::pos2(r.right() - 160.0, r.center().y);
    s.time += 1.0;
    s.pointer(from, true);
    for x in 1..=10 {
        s.frame(vec![egui::Event::PointerMoved(from + egui::vec2(20.0 * x as f32, 0.0))]);
    }
    s.pointer(from + egui::vec2(200.0, 0.0), false);
    s.frames(2);
    assert_eq!(s.pages.wheel.run().unwrap().saved.strength, Some(100));
    s.button(1);
    let saved = s.saved();
    assert!(saved.on && saved.tested && saved.strength == Some(100), "{saved:?}");
}

#[test]
fn leaving_by_esc_or_stop_here_leaves_it_off() {
    let mut s = Player::new();
    s.pages.focus(controls::FORCE_ROW);
    s.frames(2);
    s.key(egui::Key::Enter);
    s.key(egui::Key::ArrowRight);
    s.key(egui::Key::Escape);
    assert!(s.pages.wheel.run().is_none() && !s.saved().on && !s.saved().tested);
    s.pages.focus(controls::FORCE_ROW);
    s.frames(2);
    s.key(egui::Key::ArrowRight);
    s.button(1);
    assert!(s.pages.wheel.run().is_none() && !s.saved().on && !s.saved().tested);
}

#[test]
fn the_pause_menu_turns_a_stopped_force_on_again() {
    let row = |p: &Pages| {
        let game = romset::games::playable("indy500").unwrap();
        let own = [false; KEYS.len()];
        let scene = Scene { from: From::Game, game, s: GameSettings::default(), own, inherit: None };
        let screen = with_view(&scene, |view| {
            let (mut fullscreen, mut vrr, mut overlay) = (false, false, crate::overlay::Setting::default());
            let prefs = Prefs { fullscreen: &mut fullscreen, overlay: Some(&mut overlay), vrr: Some(&mut vrr) };
            p.build(&GameSettings::default(), &prefs, view).0
        });
        assert_eq!(limits::problems(std::slice::from_ref(&screen), &[]), Vec::<String>::new());
        format!("{screen:?}").contains("\"wheel-force\"")
    };
    let mut pages = Pages::default();
    pages.show_panel(true, false);
    assert!(!row(&pages), "not while it is not stopped");
    pages.wheel.stop_key();
    assert!(row(&pages));
    let game = romset::games::playable("indy500").unwrap();
    let scene = Scene { from: From::Game, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
    with_view(&scene, |view| {
        let on = Event::Set("wheel-force".into(), Value::Index(1));
        assert!(pages.panel_event(&on, view, &mut Vec::new()));
    });
    assert!(!pages.wheel.stopped() && !row(&pages));
}

/// The pause menu at its fullest, a stopped force's row in it, as the player
/// builds it: nothing to scroll for at 720 high, or at 4:3.
#[test]
fn the_fullest_pause_menu_needs_no_scrolling() {
    let game = romset::games::playable("indy500").unwrap();
    let mut pages = Pages::default();
    pages.show_panel(true, false);
    pages.wheel.stop_key();
    let scene = Scene { from: From::Game, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
    let screen = build(&mut pages, &scene, (Section::Picture, None)).0;
    for size in [egui::vec2(1280.0, 720.0), egui::vec2(1024.0, 768.0)] {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut kit = crate::kit::Kit::default();
        for _ in 0..3 {
            crate::theme::sync(&ctx, size.y);
            let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size));
            let input = egui::RawInput { screen_rect, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                kit.show(ui.ctx(), &screen, &crate::kit::Input::default());
            });
            out.textures_delta.clear();
        }
        let s = crate::theme::scale_for(size.y);
        let row = |id: &str| kit.row_rect(id).unwrap_or_else(|| panic!("{size:?}: no row {id}"));
        row("wheel-force");
        assert!(row("games").bottom() <= size.y - 48.0 * s, "{size:?}: {:?}", row("games"));
    }
}

/// The pause menu's slot list gives the panel's words for a save this build
/// can't load.
#[test]
fn the_pause_menu_says_why_a_slot_cannot_be_loaded() {
    let game = romset::games::playable("daytona").unwrap();
    let slot = |loads, made_by: Option<&str>| {
        Some(crate::saves::SlotInfo {
            time: std::time::SystemTime::now(),
            made_by: made_by.map(String::from),
            loads,
            thumb: None,
            cheats: Vec::new(),
        })
    };
    let saves = [slot(false, Some("9.9.9")), slot(true, Some("0.1.0")), slot(false, None)];
    let scene = Scene { from: From::Game, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
    let mut pages = Pages::default();
    pages.show_panel(true, false);
    pages.panel = Some(Panel::Slots);
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    let said = |pages: &mut Pages, id: &str| {
        pages.focus(id);
        let mut texts = Vec::new();
        for _ in 0..3 {
            let mut picture = Default::default();
            let out = with_saves(&scene, &saves, |view| {
                let (mut fullscreen, mut vrr, mut overlay) = (false, false, crate::overlay::Setting::default());
                let prefs =
                    &mut Prefs { fullscreen: &mut fullscreen, overlay: Some(&mut overlay), vrr: Some(&mut vrr) };
                let mut settings = GameSettings::default();
                ctx.run_ui(egui::RawInput::default(), |ui| {
                    pages.show(ui.ctx(), &mut settings, prefs, view, None, &mut Vec::new(), &mut picture);
                })
            });
            let mut out = out;
            out.textures_delta.clear();
            texts = crate::kit::texts(&out.shapes);
        }
        texts.into_iter().find(|t| t.starts_with("Can't load"))
    };
    assert_eq!(said(&mut pages, "slot0").as_deref(), Some("Can't load: needs a newer reModel."));
    assert_eq!(said(&mut pages, "slot1"), None);
    assert_eq!(said(&mut pages, "slot2").as_deref(), Some("Can't load: not a save it can read."));
}

/// The player on the Stop key row, waiting, over a game being sent force whose
/// stop input is the wheel's button 6.
fn waiting_row() -> Player {
    use crate::wheel_force::{Saved, Stop};
    let mut s = Player::new();
    let key = s.pages.wheel.here().unwrap().key;
    let stop = Stop::Button(crate::pages::controls::force_scenes::wheel_code(5));
    let saved = Saved { on: true, tested: true, stop, ..s.saved() };
    s.desk.rig.j.set_wheel(key, saved).unwrap();
    s.frames(3);
    s.pages.focus(controls::FORCE_ROW);
    s.frames(2);
    s.key(egui::Key::Enter);
    s.play();
    s.pages.focus("wheel-stop");
    s.frames(3);
    s.key(egui::Key::Enter);
    assert!(s.pages.wheel.listening(), "the row waits");
    s
}

impl Player {
    fn play(&mut self) {
        let wheel = self.pages.wheel.here().unwrap().wheel.clone().unwrap();
        self.pages.wheel.start(crate::wheel_force::games::find("indy500").unwrap());
        self.pages.wheel.frame(1, crate::wheel_force::games::Asks::default(), (true, true), Some(&wheel));
        assert!(self.pages.wheel.live());
    }

    /// The row waits no longer, and button 6 stops the force.
    fn stop_button_works(&mut self, after: &str) {
        assert!(!self.pages.wheel.listening(), "{after}: still waiting");
        self.wheel_button(2);
        assert_eq!(self.pages.wheel.take_pressed(), None, "{after}: swallowed");
        self.wheel_button(5);
        assert!(self.pages.wheel.stopped(), "{after}: the stop button is dead");
    }
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn w1_closing_the_menu_ends_the_row_s_wait() {
    let mut s = waiting_row();
    // What `Play::set_menu` does, as the Guide button has it.
    s.pages.hide();
    s.pages.close_devices(&mut s.desk.rig.j);
    s.stop_button_works("the menu closed");
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn w1_esc_ends_the_row_s_wait() {
    let mut s = waiting_row();
    s.key(egui::Key::Escape);
    s.stop_button_works("Esc");
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn w1_another_section_ends_the_row_s_wait() {
    let mut s = waiting_row();
    s.pages.section = Section::Sound;
    s.frames(3);
    s.stop_button_works("another section");
}

#[test]
#[cfg_attr(not(force_feedback), ignore = "no wheel force on this system")]
fn w4_the_already_in_use_question_takes_the_keyboard() {
    let mut s = waiting_row();
    // (Gear + on the keyboard.)
    s.pages.caught(None, Capture::Key("KeyA".into()));
    s.frames(3);
    assert!(!s.pages.listens(), "the question has the keys");
    s.time += 1.0;
    s.key(egui::Key::ArrowRight);
    s.key(egui::Key::Enter);
    assert_eq!(s.saved().stop, crate::wheel_force::Stop::Key(winit::keyboard::KeyCode::KeyA));
    // "Pick another" waits for the other one.
    s.pages.focus("wheel-stop");
    s.frames(3);
    s.key(egui::Key::Enter);
    s.pages.caught(None, Capture::Key("KeyZ".into()));
    s.frames(3);
    s.time += 1.0;
    s.key(egui::Key::Enter);
    assert!(s.pages.listens() && s.pages.wheel.listening());
}

#[test]
fn w8_enter_at_the_direction_step_raises_no_strength() {
    let mut s = Player::new();
    s.pages.focus(controls::FORCE_ROW);
    s.frames(2);
    s.key(egui::Key::Enter);
    s.key(egui::Key::ArrowRight);
    s.key(egui::Key::Enter);
    // (Kept, if the wheel is still opening.)
    s.pass(100);
    assert_eq!(s.at(), 1);
    let level = |s: &Player| s.pages.wheel.run().unwrap().test().level();
    let before = level(&s);
    // (On "Push again" while nothing has been seen of a push.)
    s.key(egui::Key::Enter);
    s.pass(3200);
    assert_eq!(level(&s), before);
    s.pass(1400);
    // (This wheel never moves: the focus goes to "I felt nothing".)
    assert_eq!(s.pages.kit.on(), Some(crate::kit::button_id(2)));
}

/// Every row of the old seven pages that is kept is in Settings, in a game's
/// settings or in both (settings-notes' table). Dropped: "Compare" (the
/// tuning dock has it), "Save for…" (a row follows, is the game's own, or is
/// handed back), and "Pack in link play" from Fine tuning (a game's Players
/// chapter has it). Controls' own pages are as they were.
#[test]
fn every_old_row_is_in_one_of_the_two_places() {
    const SETTINGS: &str = "aa bezel_fill bezel_wide bloom catalogue corner crease depth edge_glow fine \
        fullscreen geo halftone halftone_angle halftone_pitch halftone_ramp horizon hud_edges look \
        look_reset materials materials_relief menu_sounds motion music_db overlay packs photos render report \
        roms run_ahead shading shading_balance shading_fine speed_lines startup stipple temporal \
        tex_filter toon_cut toon_floor toon_gain toon_steps version";
    const BOTH: &str = "black_level brightness exact frame gamma lighting preset sfx_db shader smooth vrr wide";
    const GAME: &str = "factory free_play link_audio link_layout link_pack net_delay light operator pack tune-over";
    let mut pages = Pages::default();
    let (mut settings, mut game) = (BTreeSet::new(), BTreeSet::new());
    for scene in scenes() {
        for place in places() {
            for w in build(&mut pages, &scene, place).1 {
                let ids = if scene.from == From::Launcher { &mut settings } else { &mut game };
                ids.insert(w.id.clone());
            }
        }
    }
    let words = |s: &str| s.split_whitespace().map(String::from).collect::<BTreeSet<_>>();
    for id in words(SETTINGS).union(&words(BOTH)) {
        assert!(settings.contains(id), "{id} is not in Settings");
    }
    for id in words(GAME).union(&words(BOTH)) {
        assert!(game.contains(id), "{id} is not in Game settings");
    }
    for id in words(SETTINGS) {
        assert!(!game.contains(&id), "{id} is Settings' alone");
    }
    for id in words(GAME) {
        assert!(!settings.contains(&id), "{id} is a game's alone");
    }
}

/// Every row of every page a game's settings have, as built.
fn game_rows(scene: &Scene) -> Vec<Row> {
    let mut all = Vec::new();
    for section in [Section::Cabinet, Section::Picture, Section::Display, Section::Players] {
        let screen = build(&mut Pages::default(), scene, (section, None)).0;
        let Layout::Page(page) = screen.layout else { continue };
        for entry in page.groups.into_iter().flat_map(|g| g.entries) {
            if let Entry::Row(row) = entry {
                all.push(row);
            }
        }
    }
    all
}

/// A row Settings has no counterpart of says nothing of following it, and a
/// game's own value is said to be for that game only.
#[test]
fn a_games_rows_say_whose_their_value_is() {
    let game = romset::games::playable("daytona").unwrap();
    let scene = |own| Scene { from: From::GamePage, game, s: GameSettings::default(), own, inherit: None };
    let rows = game_rows(&scene([false; KEYS.len()]));
    assert!(rows.iter().any(|r| r.scope_line.as_deref() == Some("Follows Settings.")));
    for r in rows.iter().filter(|r| GAME_ONLY.contains(&r.id.as_str())) {
        assert_eq!((r.scope_line.as_deref(), r.beside.clone()), (None, None), "{}", r.id);
    }
    let rows = game_rows(&scene([true; KEYS.len()]));
    assert!(rows.iter().any(|r| r.scope_line.as_deref() == Some("Only for Daytona USA.")));
    for r in &rows {
        assert_ne!(r.scope_line.as_deref(), Some("Same for every game"), "{}", r.id);
    }
}

/// The one question a cabinet setting asks says what it costs in its title.
#[test]
fn a_cabinet_change_asks_about_the_place_it_costs() {
    let game = romset::games::playable("daytona").unwrap();
    let scene = Scene { from: From::Game, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
    let mut pages = Pages { cab_ask: Some(("cab-difficulty", 1)), ..Pages::default() };
    let screen = build(&mut pages, &scene, (Section::Cabinet, None)).0;
    let Some(Over::Question(q)) = screen.over else { panic!("no question") };
    assert_eq!(q.title, "Lose your place in Daytona USA?");
    assert_eq!((q.buttons.join(" / "), q.safe), ("Change it / Cancel".to_string(), 1));
}

/// The style is a row like the others: the four styles, and Custom once there
/// is one.
#[test]
fn custom_is_a_style_once_there_is_one() {
    let game = romset::games::playable("daytona").unwrap();
    let styles = |preset, mixed| {
        let s = GameSettings { preset, ..GameSettings::default() };
        let scene = Scene { from: From::Launcher, game, s, own: [false; KEYS.len()], inherit: None };
        let mut pages = Pages { mixed, ..Pages::default() };
        let (screen, _) = build(&mut pages, &scene, (Section::Picture, None));
        let row = super::row_of(&screen, "preset").expect("the style's row");
        let Control::Stepper { choices, at } = &row.control else { panic!("{:?}", row.control) };
        (choices.len(), choices[*at].clone())
    };
    assert_eq!(styles(Preset::Original, false), (4, "Arcade original".to_string()));
    assert_eq!(styles(Preset::Custom, false), (5, "Custom".to_string()));
    assert_eq!(styles(Preset::Comic, true), (5, "Comic".to_string()));
}

/// The style's row shows a close-up beside the arcade original; the others,
/// the whole picture.
#[test]
fn the_style_is_shown_close_up_beside_the_original() {
    let game = romset::games::playable("daytona").unwrap();
    let close = |preset, focused: &str, drawn: bool| {
        let s = GameSettings { preset, ..GameSettings::default() };
        let scene = Scene { from: From::Launcher, game, s, own: [false; KEYS.len()], inherit: None };
        let texture = egui::TextureId::User(1);
        let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
        let live = drawn.then_some(Live { texture, uv, aspect: 4.0 / 3.0 });
        let focused = Some(focused.to_string());
        let mut pages = Pages { has_game: true, shown_game: Some("Daytona USA"), live, focused, ..Pages::default() };
        let (screen, _) = build(&mut pages, &scene, (Section::Picture, None));
        let Layout::Page(page) = screen.layout else { panic!("a page") };
        let p = page.preview.expect("a picture");
        (p.close.map(|c| c.join("/")), p.caption)
    };
    let said = "Daytona USA, with these settings".to_string();
    assert_eq!(close(Preset::Comic, "preset", true), (Some("Arcade original/Comic".into()), said.clone()));
    assert_eq!(close(Preset::Original, "preset", true), (Some("Arcade original/".into()), said.clone()));
    assert_eq!(close(Preset::Comic, "shader", true), (None, said));
    assert_eq!(close(Preset::Comic, "preset", false), (None, "Starting Daytona USA".to_string()));
}

/// The rows of a side panel's screen.
fn panel_rows(screen: &Screen) -> Vec<Row> {
    let Layout::Side(panel) = &screen.layout else { panic!("a panel") };
    panel.blocks.iter().flatten().filter_map(|e| if let Entry::Row(r) = e { Some(r.clone()) } else { None }).collect()
}

/// Players is second in the pause panel of every game, a network game's too,
/// and Game settings has no row for it.
#[test]
fn players_is_second_in_the_pause_panel_and_nowhere_in_game_settings() {
    for name in ["daytona", "vf2", "topskatr"] {
        let game = romset::games::playable(name).unwrap();
        for from in [From::Game, From::Network] {
            let scene = Scene { from, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
            let mut pages = Pages { panel: Some(Panel::Esc), ..Pages::default() };
            let rows = panel_rows(&build(&mut pages, &scene, (Section::Picture, None)).0);
            assert_eq!((rows[0].id.as_str(), rows[1].name.as_str()), ("resume", "Players"), "{name}");
            assert!(matches!(&rows[1].control, Control::Link { value, .. } if value == "Just you"), "{name}");
        }
        for from in [From::Game, From::GamePage] {
            let scene = Scene { from, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
            let pages = Pages { section: Section::Players, ..Pages::default() };
            let mut pages = pages;
            let text = format!("{:?}", build(&mut pages, &scene, (Section::Players, None)).0);
            assert!(!text.contains("Rumble controller") && !text.contains("This cabinet"), "{name}");
        }
    }
}

/// The fullest panel (every row of a game, a stopped wheel's too) is within
/// the panel's thirteen.
#[test]
fn the_fullest_pause_panel_holds_thirteen_rows() {
    let mut most = 0;
    for game in romset::games::ALL.iter().copied() {
        let mut pages = Pages { panel: Some(Panel::Esc), ..Pages::default() };
        pages.wheel.stop_key();
        let scene =
            Scene { from: From::Game, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
        most = most.max(panel_rows(&build(&mut pages, &scene, (Section::Picture, None)).0).len());
    }
    assert_eq!(most, crate::kit::limits::SIDE_ROWS);
}

/// Opened from the game's page, its settings are a page of their own under
/// that page's header; over the running game they stay a sheet.
#[test]
fn from_the_games_page_the_settings_are_a_page_of_their_own() {
    let game = romset::games::playable("daytona").unwrap();
    let scene =
        Scene { from: From::GamePage, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
    let mut pages = Pages::default();
    let (screen, _) = build(&mut pages, &scene, (Section::Picture, None));
    let Layout::Page(mut page) = screen.layout else { panic!("a page") };
    let opened = beside::Opened {
        home: "Games",
        logo: None,
        window: 16.0 / 9.0,
        seats: Vec::new(),
        drawing: None,
        screen: None,
    };
    with_view(&scene, |view| {
        assert!(beside::applies(view));
        let drawn = beside::dress(Section::Picture, &mut page, view, &opened, None, "note".into());
        assert!(drawn.is_some());
    });
    let from = page.from_game.expect("the game's header");
    assert_eq!((from.home, from.stage, from.caption.as_str()), ("Games", true, "note"));
    assert!(page.sheet.is_none() && page.preview.is_none());
    assert!(page.groups.iter().any(|g| g.title.as_deref() == Some("Sound")), "the sheet's names for them");
    let over = Scene { from: From::Game, ..scene };
    with_view(&over, |view| assert!(!beside::applies(view)));
}

/// A Model 3 set's settings opened from its page are the same page, its
/// picture beside Picture and sound as a Model 2 game's is: either board's
/// set, by its entry (it has no Model 2 game).
#[test]
fn a_model_3_sets_settings_from_its_page_are_the_same_page() {
    let game = romset::games::playable("daytona").unwrap();
    let scene =
        Scene { from: From::GamePage, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
    let offers = crate::m3::menu::offers(true, false);
    let pages = Pages { section: Section::Picture, ..Pages::default() };
    let (mut fullscreen, mut vrr, mut overlay) = (false, false, crate::overlay::Setting::default());
    let prefs = Prefs { fullscreen: &mut fullscreen, overlay: Some(&mut overlay), vrr: Some(&mut vrr) };
    let screen = with_view_offering(&scene, offers, |view| pages.build(&scene.s, &prefs, view).0);
    let Layout::Page(mut page) = screen.layout else { panic!("a page") };
    let opened = beside::Opened {
        home: "Games",
        logo: None,
        window: 16.0 / 9.0,
        seats: Vec::new(),
        drawing: None,
        screen: None,
    };
    with_view_offering(&scene, offers, |view| {
        assert!(view.game.is_none() && view.set.is_some(), "a Model 3 set's");
        assert!(beside::applies(view));
        assert!(beside::dress(Section::Picture, &mut page, view, &opened, None, "note".into()).is_some());
    });
    let from = page.from_game.expect("the set's header");
    assert_eq!((from.game.as_str(), from.stage), ("Scud Race", true));
}

/// Side panels are in the Game settings of the game that has them only, and
/// can be turned on again from the 4:3 picture that Off leaves.
#[test]
fn the_side_panels_row_is_only_for_games_with_panels() {
    let shown = |id: &str, from: From, on: bool| {
        let game = romset::games::playable(id).unwrap();
        let mut s = GameSettings { side_panels: on, ..Default::default() };
        s.set("wide", if on { "true" } else { "false" });
        let scene = Scene { from, game, s, own: [false; KEYS.len()], inherit: None };
        let wired = build(&mut Pages::default(), &scene, (Section::Picture, None)).1;
        wired.iter().any(|w| w.id == "side_panels")
    };
    assert!(shown("bel", From::Game, true) && shown("bel", From::Game, false));
    assert!(!shown("bel", From::Launcher, true) && !shown("daytona", From::Game, true));
}

/// The gun border's rows are in the Game settings of the light-gun games
/// alone, its width and brightness while it is on.
#[test]
fn the_gun_border_rows_are_only_for_light_gun_games() {
    let shown = |id: &str, from: From, on: bool| {
        let game = romset::games::playable(id).unwrap();
        let s = GameSettings { gun_border: on, ..GameSettings::default() };
        let scene = Scene { from, game, s, own: [false; KEYS.len()], inherit: None };
        let wired = build(&mut Pages::default(), &scene, (Section::Picture, None)).1;
        ["gun_border", "gun_border_width", "gun_border_light"].map(|id| wired.iter().any(|w| w.id == id))
    };
    for id in ["vcop", "vcop2", "hotd", "bel", "gunblade"] {
        assert_eq!(shown(id, From::Game, false), [true, false, false], "{id}");
        assert_eq!(shown(id, From::Game, true), [true; 3], "{id}");
    }
    assert_eq!(shown("daytona", From::Game, true), [false; 3]);
    assert_eq!(shown("hotd", From::Launcher, true), [false; 3]);
    // A Model 3 set by its entry.
    for (id, there) in [("lostwsga", true), ("oceanhuna", true), ("lamachin", true), ("scud", false)] {
        let game = romset::games::playable("daytona").unwrap();
        let s = GameSettings { gun_border: true, ..GameSettings::default() };
        let scene = Scene { from: From::Game, game, s, own: [false; KEYS.len()], inherit: None };
        let (mut full, mut pages) = (false, Pages::default());
        (pages.section, pages.fine) = (Section::Picture, None);
        let prefs = Prefs { fullscreen: &mut full, overlay: None, vrr: None };
        let wired = with_view_offering(&scene, crate::m3::menu::offers(true, false), |view| {
            let set = romset::catalogue::model3(id).copied();
            pages.build(&scene.s, &prefs, &View { set, rumble: Default::default(), ..*view }).1
        });
        assert_eq!(wired.iter().any(|w| w.id == "gun_border_light"), there, "{id}");
    }
}

/// The trigger flash's row is in the Game settings of the games that have a
/// flash, and nowhere else: not another game's, not Settings'.
#[test]
fn the_trigger_flash_row_is_only_for_games_with_a_flash() {
    let shown = |id: &str, from: From| {
        let game = romset::games::playable(id).unwrap();
        let scene = Scene { from, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
        let wired = build(&mut Pages::default(), &scene, (Section::Picture, None)).1;
        wired.iter().any(|w| w.id == "trigger_flash")
    };
    for id in ["vcop", "vcop2", "hotd"] {
        assert!(shown(id, From::Game), "{id}");
    }
    for id in ["bel", "gunblade", "rchase2", "daytona"] {
        assert!(!shown(id, From::Game), "{id}");
    }
    assert!(!shown("hotd", From::Launcher));
}

/// The crosshairs' row is in the settings of the games a crosshair of ours is
/// aimed in, once on Cabinet and once on Picture, and in Settings' Picture for
/// them all; so is the dock's tab. Where the game's own are used it says so.
#[test]
fn the_crosshairs_row_is_only_for_games_they_are_in() {
    let shown = |id: &str, from: From, section| {
        let game = romset::games::playable(id).unwrap();
        let scene = Scene { from, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
        let count =
            build(&mut Pages::default(), &scene, (section, None)).1.iter().filter(|w| w.id == sight::LINK).count();
        (count, with_view(&scene, super::tune::tab_count))
    };
    for section in [Section::Cabinet, Section::Picture] {
        for id in ["vcop", "vcop2", "hotd", "bel", "gunblade"] {
            assert_eq!(shown(id, From::Game, section), (1, 6), "{id}");
            assert_eq!(shown(id, From::GamePage, section).0, 1, "{id}");
        }
        for id in ["rchase2", "daytona"] {
            assert_eq!(shown(id, From::Game, section), (0, 5), "{id}");
        }
    }
    assert_eq!(shown("daytona", From::Launcher, Section::Picture).0, 1);
    let sights = crate::sight::Sights::default();
    let value = |own| match sight::link("Crosshair", &sights, own).control {
        Control::Link { value, .. } => value,
        _ => String::new(),
    };
    assert_eq!((value(false).as_str(), value(true).as_str()), ("100%", "The game's own"));
    // A Model 3 set has them by its entry, in and out of the game.
    let offers = crate::m3::menu::offers(true, false);
    for (id, there) in [("lostwsga", true), ("oceanhuna", true), ("lamachin", true), ("scud", false)] {
        for (from, section) in [From::Game, From::GamePage].into_iter().zip([Section::Cabinet, Section::Picture]) {
            let game = romset::games::playable("daytona").unwrap();
            let scene = Scene { from, game, s: GameSettings::default(), own: [false; KEYS.len()], inherit: None };
            let (mut full, mut pages) = (false, Pages::default());
            (pages.section, pages.fine) = (section, None);
            let prefs = Prefs { fullscreen: &mut full, overlay: None, vrr: None };
            let wired = with_view_offering(&scene, offers, |view| {
                let set = romset::catalogue::model3(id).copied();
                let view = View { set, rumble: Default::default(), ..*view };
                assert_eq!(super::tune::tab_count(&view), if there { 6 } else { 5 }, "{id}");
                // (With players set, the game's own.)
                let set = View { players_set: true, rumble: Default::default(), ..view };
                assert_eq!(sight::sample(&scene.s, &set).is_some(), !there, "{id}");
                pages.build(&scene.s, &prefs, &view).1
            });
            assert_eq!(wired.iter().any(|w| w.id == sight::LINK), there, "{id} {from:?}");
        }
    }
    for (id, set, own) in [("bel", true, true), ("bel", false, false), ("hotd", true, false)] {
        let game = romset::games::playable(id).unwrap();
        let s = GameSettings::default();
        let scene = Scene { from: From::Game, game, s: s.clone(), own: [false; KEYS.len()], inherit: None };
        with_view(&scene, |view| {
            let view = View { players_set: set, rumble: Default::default(), ..*view };
            assert_eq!(sight::sample(&s, &view).is_none(), own, "{id} {set}");
        });
    }
}
