//! The Model 3 player's Esc menu: the Model 2 player's own (`crate::menu`),
//! offering what applies to this player ([`offers`]), drawn with egui over
//! the picture; and what it keeps between runs ([`Kept`]): the settings
//! and the remapped controls, in the Model 2 player's store under
//! `model3/SET` ([`id_of`]).
//!
//! Its rows: Resume, Quick save, Quick load, Save slots (the Model 2
//! player's page: four slots and the quick save, with thumbnails), Reset
//! game (a power cycle, `super::switches`), Players (the Model 2 player's
//! page and model of who plays, `super::seated`), Operator menu (the
//! Model 2 player's operator mode, `super::switches`), Quit
//! reModel (or Back to games, started from the launcher); Display (the
//! aspect, the resolution, fullscreen, the performance overlay and its
//! corner, variable refresh), Speed and latency (Exact arcade speed, Smooth
//! motion and Run-ahead), Controls (the bindings) and Sound (one level, or the sound
//! board's and the music board's); Picture (the Model 2 player's page: the
//! styles, Compare, the Screen rows, and Advanced with the rows this
//! board's renderer has, `gpu::m3::Styles`: edge smoothing, glow, the CRT
//! and Comic looks); Cheats (the Model 2 player's page, for a set whose
//! Model 3 poke table has cheats: [`Session::cheat_rows`]). The Steering and
//! rumble page's Rumble tab, for a set whose drive board's bytes are decoded
//! (`romset::games::m3_force_feedback`: the racers and the fishing rod's
//! sets): the Model 2 player's,
//! with its Test rumble (`super::rumble`). For any other set the page is
//! Steering and pedals, with no Rumble tab.
//!
//! The pause menu's Settings are System settings, as over a Model 2 game:
//! the system's values, kept for all games by the Model 2 player's own
//! functions ([`keep_system`]), the set's then read again; its Controls
//! page is the Model 2 player's, on the player's own named devices, lent
//! to the session (`Session::lend_joy`).

use super::{scale_of, Args, Session, ASPECTS};
use crate::draw::{apply_egui_textures, paint_egui, OverlayPaint};
use crate::launcher::PlayersView;
use crate::menu::{Action, Offers, Prefs, View};
use crate::settings::{GameSettings, Settings, Source, KEYS};
use romset::bindings::Capture;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// The Cheats page's rows for `set`, those named in `on` on: one for each
/// of its Model 3 poke table's cheats (none, and no Cheats row, for a set
/// without).
pub fn cheat_rows(set: &str, on: &[String]) -> Vec<crate::menu::CheatRow> {
    let defs = romset::pokes::m3_cheats(set);
    crate::cheats::rows(&defs, &romset::pokes::holds(&defs, on))
}

/// Exact arcade speed on a Model 3 board (`Offers::exact_help`): its
/// nominal 60 frames a second (`super::FPS`, unconfirmed).
const EXACT_HELP: &str = "The board's own 60 frames a second. Off runs one a refresh: 0.1% slow at 59.94 Hz.";

/// What the Model 3 player's menu offers: a set with a `music` board has
/// two levels; started from the launcher its way out goes back there.
pub fn offers(music: bool, from_launcher: bool) -> Offers {
    Offers {
        slots: true,
        photo: false,
        reset: true,
        operator: true,
        games: from_launcher,
        report: true,
        styles: true,
        // The bezel rows: the Model 2 player's frames, edge glow and
        // lighting (`super::surround`). The HUD position row only for a set
        // whose HUD goes to the edges (`offers_for`).
        hud: false,
        bezel: true,
        motion: true,
        // Factory settings.
        more: true,
        // Run-ahead (`model3::runahead`) and smooth motion
        // (`model3::smooth`: the lister's in-betweens).
        latency: true,
        smooth: true,
        exact_help: EXACT_HELP,
        music: Some(music),
        model3: true,
        // Set by the session where the system's edge smoothing is left out.
        aa_aside: false,
    }
}

/// [`offers`] for `set`: with the HUD position row (the shared
/// `hud_edges` setting) for a set whose HUD goes to the edges of a wide
/// picture (`model3::hud_edges::wide_hud`, the racers).
pub fn offers_for(set: &str, music: bool, from_launcher: bool) -> Offers {
    Offers { hud: model3::hud_edges::wide_hud(set).is_some(), ..offers(music, from_launcher) }
}

/// A Model 3 set's place in the settings and the controls' files:
/// `model3/SET`, a folder apart from the Model 2 sets' (whose names are
/// the sets' alone).
pub fn id_of(set: &str) -> String {
    format!("model3/{set}")
}

/// The levels a set plays at when nothing has set them: with a music
/// board the boards' mix (`model3::audio::DEFAULT_MIX`), without one its
/// sound board as the board makes it (0 dB).
pub fn default_mix(music: bool) -> (f32, f32) {
    let mix = model3::audio::DEFAULT_MIX;
    if music {
        mix
    } else {
        (0.0, mix.1)
    }
}

/// What the player keeps of a set, as a run starts.
pub struct Kept {
    pub settings: Settings,
    /// The set's place in them ([`id_of`]), and the one it borrows from.
    pub id: String,
    pub parent: Option<String>,
    /// Its settings: the defaults for all games, its own, then the command
    /// line's.
    pub values: GameSettings,
    /// `--aspect W:H` wider than 4:3, which no setting holds.
    pub aspect_wide: Option<f32>,
}

impl Kept {
    /// From the settings file.
    pub(super) fn load(set: &str, parent: Option<&str>, music: bool, args: &Args) -> Kept {
        Kept::with(Settings::load(), set, parent, music, args)
    }

    /// From `settings`, with the command line's on top for this run.
    pub(super) fn with(mut settings: Settings, set: &str, parent: Option<&str>, music: bool, args: &Args) -> Kept {
        // The player's command-line layer, parsed once for both boards
        // (`crate::args`): `--aspect` and `--scale` are `wide` and `render`
        // there, the levels `sfx_db` and `music_db`.
        settings.cli.extend(args.cli.iter().map(|(k, v)| (k.clone(), v.clone())));
        let aspect_wide = args.aspect_wide;
        let id = id_of(set);
        let (values, from) = resolve(&mut settings, set, music);
        // As a Model 2 game's start: what is not the built-in value, and
        // which scope it came from. (Not for the launcher's preview, which
        // says only its one `preview` line, as a Model 2 game's.)
        if !args.preview {
            println!("settings      {}", crate::settings::describe(&id, &values, &from));
        }
        Kept { settings, id, parent: parent.map(id_of), values, aspect_wide }
    }
}

/// The settings `set` plays with, as this player reads them, and where
/// each came from: the settings' layers for its place in them
/// ([`id_of`]), with the Model 3 boards' own levels where nothing has set
/// them (`music`: the set has a music board, [`default_mix`]) and a share
/// of the window's pixels read as the window's. The launcher's Game
/// settings for a Model 3 set show and edit these.
pub fn resolve(settings: &mut Settings, set: &str, music: bool) -> (GameSettings, [Source; KEYS.len()]) {
    as_read(settings.resolve(&id_of(set)), music)
}

/// The settings this player reads otherwise than they stand in the layers
/// ([`as_read`]).
const READ_OTHERWISE: [&str; 4] = ["aa", "sfx_db", "music_db", "render"];

/// The layers' `values` (each from `from`) as this player reads them
/// ([`resolve`]).
fn as_read(
    (mut values, from): (GameSettings, [Source; KEYS.len()]),
    music: bool,
) -> (GameSettings, [Source; KEYS.len()]) {
    if aa_aside(&from) {
        values.aa = 0;
    }
    let unset = |key: &str| KEYS.iter().position(|k| *k == key).is_some_and(|i| from[i] == Source::Default);
    let base = default_mix(music);
    if unset("sfx_db") {
        values.sfx_db = base.0;
    }
    if unset("music_db") {
        values.music_db = base.1;
    }
    // A share of the window's pixels (a Model 2 setting) is the
    // window's own here.
    if let gpu::RenderRes::Percent(_) = values.render {
        values.render = gpu::RenderRes::Screen;
    }
    (values, from)
}

/// What `set`'s settings pages say about the system's (`crate::inherit_for`),
/// in the values this player reads ([`resolve`]).
pub fn inherit(settings: &mut Settings, set: &str, music: bool) -> crate::menu::Inherit {
    let id = id_of(set);
    let (now, from) = resolve(settings, set, music);
    let mut out = crate::inherit_for(settings, &id, &from);
    out.system = as_read(settings.inherited(&id), music).0;
    out.plain = as_read(settings.inherited(""), music).0;
    let own = crate::settings::own_scope(&id);
    for (i, key) in KEYS.iter().enumerate().filter(|(_, k)| READ_OTHERWISE.contains(k)) {
        out.own[i] = from[i] == Source::Game
            && own.is_some_and(|at| settings.says_at(at, key))
            && as_read(settings.without_own(&id, key), music).0.get(key) != now.get(key);
    }
    out
}

/// Whether `from` leaves edge smoothing (`aa`) to the system: its
/// settings or its style, or a cabinet kind's scope (which both boards'
/// games share). On a Model 3 board edge smoothing is supersampling (4 or
/// 9 times the pixels, `gpu::m3::Styles`), not Model 2's multisampling, so
/// a set has it only where it is set for Model 3 sets or for that set: the
/// `board-model3` scope, its own settings, its title's, or the command
/// line (docs/play.md, "On a Model 3 board").
fn aa_aside(from: &[Source; KEYS.len()]) -> bool {
    let i = KEYS.iter().position(|k| *k == "aa").expect("aa is a setting");
    matches!(from[i], Source::Default | Source::AllGames | Source::Cabinet)
}

/// The edge smoothing the system's settings or style would give set
/// `set` and it leaves out (0: none).
pub fn aa_set_aside(settings: &mut Settings, set: &str) -> u32 {
    let (v, from) = settings.resolve(&id_of(set));
    if aa_aside(&from) {
        v.aa
    } else {
        0
    }
}

/// Keep `new`, the menu's (or the launcher's) change of what a Model 3
/// set had (`shown`), as the set's own (`Settings::edit`; `id` its place,
/// [`id_of`]; `music`: it has a music board). What this player reads
/// otherwise than the layers have it ([`resolve`]: edge smoothing, the
/// levels, the resolution) is no change of the player's while it is as
/// shown, and one the player chose is kept as the set's own wherever it
/// would read otherwise without, even where the system has the same. A
/// style chosen sets its rows as on Model 2.
pub fn edit(settings: &mut Settings, id: &str, music: bool, shown: &GameSettings, new: &GameSettings) {
    let restyled = new.preset != shown.preset;
    let raw = settings.resolve(id).0;
    let mut kept = new.clone();
    let mut chosen = Vec::new();
    for key in READ_OTHERWISE.into_iter().filter(|k| !(restyled && *k == "aa")) {
        match new.get(key) == shown.get(key) {
            true => drop(kept.set(key, &raw.get(key))),
            false => chosen.push(key),
        }
    }
    settings.edit(id, &kept);
    for key in chosen {
        settings.cli.remove(key);
        let without = as_read(settings.without_own(id, key), music).0.get(key);
        let value = Some(new.get(key)).filter(|v| *v != without);
        settings.set_own(id, key, value.as_deref());
    }
}

/// The menu over a set changed what it `shown` to `new`: keep it where it
/// belongs, as the Model 2 player's `keep_values`, and give the values the
/// set plays with from now. What Controls changed (`pages.kept`: the
/// wheel's tuning and the like) is for every game of the set's kind of
/// cabinet, as its bindings are (`Settings::keep_for_kind`), but what the
/// set has its own line for; the rest is the set's own ([`edit`]).
fn keep(
    settings: &mut Settings,
    menu: &mut crate::menu::Menu,
    set: &str,
    music: bool,
    shown: &GameSettings,
    mut new: GameSettings,
) -> GameSettings {
    let id = id_of(set);
    settings.hold_writes(menu.pages.dragging());
    // (What was taken out is in the files: read again, not written back.)
    if menu.pages.commit(settings, Some(&id)) {
        return resolve(settings, set, music).0;
    }
    let mut keys = std::mem::take(&mut menu.pages.kept);
    let mut shown = shown.clone();
    if !keys.is_empty() {
        let (_, from) = settings.resolve(&id);
        if let Some(kept) = settings.keep_for_kind(&id, &mut keys, &from, &new) {
            if let Err(e) = kept {
                menu.error(format!("Settings not saved: {e}"));
                for k in &keys {
                    new.set(k, &shown.get(k));
                }
            }
            shown = resolve(settings, set, music).0;
        }
    }
    if new == shown {
        return shown;
    }
    edit(settings, &id, music, &shown, &new);
    resolve(settings, set, music).0
}

/// The settings screen closes: what a slider of Controls still being
/// dragged holds back, as if it had been let go (the Model 2 player's
/// `let_slider_go`). The values the set plays with from now; None: nothing
/// was held.
fn let_slider_go(
    settings: &mut Settings,
    menu: &mut crate::menu::Menu,
    joy: &mut crate::joy::Joy,
    set: &str,
    music: bool,
    shown: &GameSettings,
) -> Option<GameSettings> {
    let system = menu.system.then(|| settings.system_for(""));
    let mut values = system.as_ref().unwrap_or(shown).clone();
    if !menu.pages.let_go(&mut values, joy) {
        return None;
    }
    // (Nothing is being dragged any more.)
    menu.pages.hide();
    Some(match &system {
        Some(before) => keep_system(settings, menu, values, before, set, music),
        None => keep(settings, menu, set, music, shown, values),
    })
}

/// System settings over a Model 3 set: keep what they changed from
/// `before` for all games, as over a Model 2 game (`crate::keep_system`),
/// and give `set`'s values as they follow from that ([`resolve`]).
pub(crate) fn keep_system(
    settings: &mut Settings,
    menu: &mut crate::menu::Menu,
    values: GameSettings,
    before: &GameSettings,
    set: &str,
    music: bool,
) -> GameSettings {
    crate::keep_system(settings, menu, values, before);
    resolve(settings, set, music).0
}

/// [`Session::aspect`]: `aspect` the setting, `wide` the command line's
/// `--aspect W:H`, `window` the window's shape.
fn picture_aspect(aspect: crate::settings::Aspect, wide: Option<f32>, window: f32) -> f32 {
    match wide.filter(|_| aspect == crate::settings::Aspect::Fit) {
        Some(r) => r,
        None => aspect.picture(window, *ASPECTS.start(), *ASPECTS.end()),
    }
}

impl Session {
    /// The picture's width over its height in a window of shape `window`:
    /// the setting's (`settings::Aspect`, both boards' one rule: Fit the
    /// window's from 4:3 to 32:9, 4:3 the board's, 16:9 the window's up to
    /// 16:9), or the command line's `--aspect W:H` while the setting is Fit.
    pub(super) fn aspect(&self) -> impl Fn(f32) -> f32 {
        let (aspect, wide) = (self.values.aspect, self.aspect_wide);
        move |window| picture_aspect(aspect, wide, window)
    }

    /// Open or close the menu: the game waits while it is open, with
    /// nothing held but the gear lever where it was put.
    pub(super) fn set_menu(&mut self, open: bool) {
        if open == self.menu.open {
            return;
        }
        self.menu.open = open;
        self.load_closes = false;
        // (The next frame is an opening, even if none was drawn while closed.)
        self.menu.closed();
        // A Controls slider closed in the middle of its drag is kept, and the
        // settings screen starts afresh.
        let (set, music) = (self.set().to_string(), self.menu.offers.music.unwrap_or(false));
        let (settings, menu, joy) = (&mut self.settings, &mut self.menu, &mut self.joy);
        if let Some(now) = let_slider_go(settings, menu, joy, &set, music, &self.values) {
            self.use_values(now);
        }
        self.menu.pages.hide();
        if !open {
            // Nothing is listened for or measured any more (as the Model 2
            // player's menu closing).
            self.menu.pages.close_devices(&mut self.joy);
            // The next menu reads the cabinet's settings again.
            self.menu.pages.cabinet.close();
            // System settings were for this opening (as the Model 2
            // player's `set_menu`), and what a drag held back is written.
            self.menu.system = false;
            self.settings.hold_writes(false);
        } else if self.cabinet_home().is_some() && romset::opsettings::table(self.set()).is_some() {
            // Its Cabinet page reads what the board keeps, written first
            // (as the Model 2 player writes a game's EEPROM as its menu
            // opens): `cabinet_open`.
            self.shared.keep_kept.store(true, Ordering::Release);
        }
        if !open {
            self.close_players();
        }
        // The Esc menu opening or closing ends operator mode (as the Model
        // 2 player's does).
        self.end_operator();
        // Closed, the game goes on, unless the box over a lost controller
        // goes up at once (`resume_board`).
        match open {
            true => self.shared.paused.store(true, Ordering::Relaxed),
            false => self.resume_board(),
        }
        // The menu's time is not the board model's (the end's report).
        match open {
            true => self.menu_since = Some(Instant::now()),
            false => self.menu_time += self.menu_since.take().map_or(Duration::ZERO, |t| t.elapsed()),
        }
        for (k, c) in self.controls.iter().enumerate() {
            if !c.name.starts_with("gear") {
                self.by_key[k] = 0.0;
            }
            self.by_pad[k] = 0.0;
            self.by_analog[k] = Default::default();
        }
        self.forget_taps();
        self.hold();
        self.navs.clear();
        self.pad_nav = Default::default();
        self.view_tap = Default::default();
        // (A pad that opened it says so after: `pad_event`, `pad`.)
        self.menu.pad_used = false;
        // Start and Select held now stay away from the game until let go.
        self.each_gate(|g| g.menu_changed());
        if let Some(g) = &self.gpu {
            g.window.request_redraw();
        }
    }

    /// Fullscreen on or off, kept for every game as the Model 2 player
    /// keeps it.
    pub(super) fn set_fullscreen(&mut self, on: bool) {
        self.settings.fullscreen = on;
        self.settings.save();
        if let Some(g) = &self.gpu {
            crate::set_fullscreen(&g.window, on, &mut self.was_windowed);
        }
    }

    /// The Display tab's Variable refresh, as the Model 2 player's: it
    /// replaces `--vrr` and is kept for every game (the player takes it on
    /// when the session closes, `Ended::vrr`). The board's clock paces
    /// with it on (`pacing`).
    pub(super) fn set_vrr(&mut self, on: bool) {
        if on == self.vrr {
            return;
        }
        self.vrr = on;
        self.args.vrr = None;
        self.settings.vrr = on;
        self.settings.save();
    }

    /// What the board model's side has said since the last frame, in the
    /// menu's corner.
    pub(super) fn take_notes(&mut self) {
        let notes = std::mem::take(&mut *self.shared.notes.lock().unwrap());
        // A save written (or not): the slots are read again.
        if !notes.is_empty() {
            self.slot_cache = None;
        }
        for (level, text) in notes {
            self.menu.toast(level, text);
        }
        // (A load that failed leaves the menu up, its reason over it.)
        let took = self.shared.load_answer.lock().unwrap().take();
        if took.is_some() && std::mem::take(&mut self.load_closes) && took == Some(true) {
            self.set_menu(false);
        }
    }

    /// Something of the set's own is over the game (its menu, a notice, its test mode or
    /// photo mode): a start's cover goes at once, as over a Model 2 game.
    pub(crate) fn over_the_game(&self) -> bool {
        self.menu.visible() || self.operator.is_some() || self.photo.is_some()
    }

    /// Whether the menus' sounds are on (`Play` plays them: [`Session::cue`]).
    pub(crate) fn menu_sounds(&self) -> bool {
        self.settings.menu_sounds
    }

    /// For the play time: whether the game ran on since this was last asked,
    /// or None for a scripted run, which is nobody's play.
    pub(crate) fn ran_on(&mut self) -> Option<bool> {
        let frames = self.frames();
        let ran = frames != std::mem::replace(&mut self.counted, frames);
        (!self.args.scripted()).then_some(ran)
    }

    /// Whether the board stands still: the menu (but in a network game, which
    /// runs on under it) or photo mode.
    pub(crate) fn over_a_pause(&self) -> bool {
        self.shared.paused.load(Ordering::Relaxed)
    }

    /// The frames the board model has run since power-on (or the reset), which a
    /// start's cover waits on (`starting::Cover::at`).
    pub(crate) fn frames(&self) -> u64 {
        self.shared.frames.load(Ordering::Relaxed)
    }

    /// Where the picture is in the window, in points at `ppp` pixels a point (the whole
    /// window before the first picture): where a start's cover that does not rest goes.
    pub(crate) fn picture_place(&self, ppp: f32) -> egui::Rect {
        let Some(g) = &self.gpu else { return egui::Rect::ZERO };
        let (w, h) = (g.config.width, g.config.height);
        let at = g.place.or_else(|| self.frame.as_ref().map(|f| super::shown(w, h, f.list.width, f.list.more)));
        let (left, top, pw, ph) = at.unwrap_or((0.0, 0.0, w as f32, h as f32));
        egui::Rect::from_min_size(egui::pos2(left, top) / ppp, egui::vec2(pw, ph) / ppp)
    }

    /// Read the title's poster from `dir` (the launcher's covers folder) for
    /// Game settings' sheet, as the launcher reads one for a game started from
    /// the command line (`Launcher::game_poster`).
    pub(crate) fn read_poster(&mut self, dir: std::path::PathBuf) {
        let Some(set) = romset::catalogue::model3(&self.args.names[0]).copied() else { return };
        let card = romset::catalogue::find(romset::catalogue::title_of(set.id)).unwrap_or(set);
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = std::thread::Builder::new().name("sheet art".into()).spawn(move || {
            let cover = crate::own_cover::load(&card, &dir).map(|(image, letter)| {
                let image = crate::launcher::shrink_cover(image, 512);
                crate::own_cover::lettered(&image, &card, letter).unwrap_or(image)
            });
            let _ = tx.send(cover);
        });
        self.poster = Some(Poster { coming: Some(rx), texture: None });
    }

    /// What System settings over the set say of the player's library: the
    /// Model 2 games found (`ids`) and the launcher's count of games
    /// (`cards`), as over a Model 2 game (`crate::system_view`).
    pub(crate) fn lend_library(&mut self, ids: Vec<&'static str>, cards: usize) {
        self.library = (ids, cards);
    }

    /// The poster for the sheet once read (None before, or without one).
    fn sheet_art(&mut self) -> Option<crate::kit::poster::Tile> {
        let p = self.poster.as_mut()?;
        if let Some(rx) = &p.coming {
            match rx.try_recv() {
                Ok(image) => {
                    let ctx = &self.gpu.as_ref()?.egui_ctx;
                    p.texture = image.map(|i| ctx.load_texture("sheet poster", i, egui::TextureOptions::LINEAR));
                    p.coming = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => p.coming = None,
            }
        }
        let art = p.texture.as_ref()?.id();
        Some(crate::kit::poster::Tile { art: Some(art), ..Default::default() })
    }

    /// Lay the menu (and its notices) out for this redraw, over the
    /// performance overlay when it is up, and do what it was asked; None
    /// when there is nothing to show.
    pub(super) fn menu_pass(&mut self) -> Option<OverlayPaint> {
        let pressed: Vec<_> = self.navs.iter().map(|n| n.0).collect();
        let pad = crate::menu_cue_of(&pressed);
        let paint = self.menu_passes();
        let typed = self.typed.take().or(pad);
        self.cue = self.menu_sound.redrawn(self.menu.open, typed);
        paint
    }

    fn menu_passes(&mut self) -> Option<OverlayPaint> {
        if !self.menu.visible()
            && self.overlay_facts().is_none()
            && self.net_panel().is_none()
            && self.views.is_empty()
            && self.operator.is_none()
            && !self.lost.is_up()
            && self.stick_sights().is_empty()
        {
            self.navs.clear();
            return None;
        }
        // The pad's moves since the last redraw, a pass each and a pass
        // after, as they would have come a frame apart (a window the
        // desktop draws seldom, or not at all while hidden, gets several).
        let navs = std::mem::take(&mut self.navs);
        if navs.len() > 1 {
            for nav in navs {
                for one in [&[nav][..], &[]] {
                    let o = self.menu_layout(one)?;
                    let g = self.gpu.as_mut()?;
                    apply_egui_textures(&g.device, &g.queue, &mut g.egui, &o);
                }
            }
            return self.menu_layout(&[]);
        }
        self.menu_layout(&navs)
    }

    /// Whose each picture is in link play on one screen, as over a Model 2
    /// game (`crate::linktags`): None in any other.
    fn link_tags(&self) -> Option<crate::linktags::Tags> {
        let g = self.gpu.as_ref().filter(|_| !self.views.is_empty())?;
        let n = self.views.len() + 1;
        let (cells, empty) = crate::link::cells(n, (g.config.width, g.config.height), self.values.link_layout);
        let frames = std::iter::once(self.frame.as_ref()).chain(self.views.iter().map(|v| v.frame.as_ref()));
        let at = |(c, f): (&crate::link::Cell, Option<&super::Frame>)| <[f32; 4]>::from(super::in_cell(c, f));
        Some(crate::linktags::Tags {
            pictures: cells.iter().zip(frames).map(at).collect(),
            cells,
            empty,
            seats: crate::linktags::seats(n, &self.who, &self.seating.ctx()),
            title: romset::catalogue::display_name(self.set()),
        })
    }

    /// One pass of the menu, given the pad's `navs`.
    fn menu_layout(&mut self, pad: &[(crate::launcher::Nav, bool)]) -> Option<OverlayPaint> {
        let facts = self.overlay_facts();
        let operator_bar = self.operator.clone().filter(|_| !self.menu.open);
        let sights = self.stick_sights();
        let (net_panel, tags) = (self.net_panel(), self.link_tags());
        let aside = facts.is_none()
            && net_panel.is_none()
            && tags.is_none()
            && operator_bar.is_none()
            && !self.lost.is_up()
            && sights.is_empty();
        if !self.menu.visible() && aside {
            return None;
        }
        // (The system's settings, from the pause menu, have none, as over a Model 2 game.)
        self.menu.pages.sheet_art = self.sheet_art().filter(|_| self.menu.open && !self.menu.system);
        self.cabinet_open();
        // The picture's place in the window, for the operator bar.
        let picture = self.frame.as_ref().zip(self.gpu.as_ref()).map(|(f, g)| {
            let (left, top, w, h) =
                g.place.unwrap_or_else(|| super::shown(g.config.width, g.config.height, f.list.width, f.list.more));
            [left, top, w, h]
        });
        // The Bezel rows' facts (the Model 2 menu's, `surround::session`), only while the menu shows them.
        let bezel = match self.gpu.as_ref().filter(|_| self.menu.open) {
            Some(g) => {
                let (w, h) = (g.config.width, g.config.height);
                self.bezel_facts(w, h)
            }
            None => Default::default(),
        };
        // System settings, from the pause menu's Settings, as over a Model 2
        // game: the system's values shown and kept for all games
        // (`crate::keep_system`), then the set's own read again.
        let system_mode = self.menu.system;
        let system_view = (system_mode && self.menu.open).then(|| {
            let (ids, cards) = &self.library;
            crate::system_view(&mut self.settings, ids, *cards)
        });
        let system_values = system_mode.then(|| self.settings.system_for(""));
        self.menu.pages.own_style = system_values.as_ref().is_some_and(|v| v.preset != self.values.preset);
        self.live_picture(picture);
        let saves = if self.menu.open { self.slot_infos() } else { Vec::new() };
        let cheats = self.cheat_rows();
        let room = self.run_ahead_room();
        // (Where each of Controls' rows is set, as a Model 2 game's.)
        if self.menu.on_pages() {
            self.menu.pages.refresh(&mut self.settings, (!system_mode).then_some(self.id.as_str()));
        }
        // What is the set's own and what follows Settings, as over a Model 2
        // game (read only while the menu shows it).
        let (set, music) = (self.set().to_string(), self.menu.offers.music.unwrap_or(false));
        let inherit = (self.menu.open && !system_mode).then(|| inherit(&mut self.settings, &set, music));
        let keeps = match self.menu.open {
            true => crate::menu::Keeps { all_games: self.settings.all_games_preset(&self.id) },
            false => Default::default(),
        };
        let g = self.gpu.as_mut()?;
        let size = [g.config.width, g.config.height];
        let ppp = g.window.scale_factor() as f32;
        // The launcher's name for the set ("Daytona USA 2 (Power Edition)").
        let title = romset::catalogue::display_name(&self.args.names[0]);
        // Who plays, as the pause panel's Players row says it.
        let who_plays = crate::players::words(self.who.count_in(&self.seating.ctx()));
        let view = View {
            playing: Some(&title),
            game: None,
            // (Its sheet over the game: its title, facts and poster, as a Model 2 game's.)
            set: romset::catalogue::model3(&self.args.names[0]).copied(),
            offers: self.menu.offers,
            saves: &saves,
            max_anisotropy: 1,
            temporal_supported: false,
            bezel_files: &bezel.files,
            menu_sounds: self.settings.menu_sounds,
            frame_name: bezel.frame_name.as_deref(),
            frame_loading: bezel.frame_loading,
            light_hint: bezel.light_hint,
            no_surface_copy: !self.copy_offered,
            has_frame: bezel.has_frame,
            fill_hint: bezel.fill_hint,
            has_wings: bezel.has_wings,
            shape: bezel.shape,
            inherit: inherit.as_ref(),
            system: system_view.as_ref(),
            players: &who_plays,
            players_set: self.who.is_set(&self.seating.ctx()),
            run_ahead_dropped: self.shared.run_ahead_dropped.load(Ordering::Relaxed),
            run_ahead_room: room,
            // Where Compare's divider goes: the picture in the window.
            picture,
            keeps,
            pack: None,
            materials: None,
            look: g.styling.look(),
            pad: self.pad_live,
            // Link play on one screen: its machines (the other views and
            // this one), for its rows (layout, sound) as Model 2's.
            link: (!self.views.is_empty()).then_some(self.views.len() + 1),
            // A network game runs on under the menu, as Model 2's.
            running: self.net,
            rumble: self.rumble_view.clone(),
            cheats: &cheats,
        };
        let mut values = match &system_values {
            Some(system) => crate::system_shown(&mut self.settings, &self.menu.pages, system),
            None => self.values.clone(),
        };
        let mut fullscreen = self.settings.fullscreen;
        let mut overlay_pref = self.perf.overlay.set;
        let mut vrr_pref = self.vrr;
        // The Players page asks the model about this set, with its controls
        // (a copy while the page is up: Controls has them meanwhile).
        let page_bindings = self.players.as_ref().map(|_| self.bindings.clone());
        let page_ctx = self.seating.ctx();
        let (menu, perf, joy) = (&mut self.menu, &self.perf, &mut self.joy);
        // (The set's bindings are Game settings'; System settings' Controls
        // are a kind's, on a stand-in of it, as over a Model 2 game.)
        let mut bindings = (!system_mode).then_some(&mut self.bindings);
        let mut players_out = None;
        // (Linked pictures on this screen stand as the Model 2 player's do: `link::stacked`.)
        let stacked = !self.views.is_empty() && crate::link::stacked((size[0], size[1]), self.values.link_layout);
        let page = PlayersView { ctx: page_ctx, bindings: page_bindings.as_ref(), stacked };
        let (screen, who) = (&mut self.players, &mut self.who);
        let typed = &mut self.typed;
        // The box over a lost controller, the Model 2 player's (`lost`), over
        // the game while the menu is closed.
        let (lost, mut lost_out) = (&mut self.lost.up, None);
        // The crosshairs stay on a picture that a bezel is round.
        let look = self.values.sights;
        let inside =
            g.place.map(|(x, y, w, h)| egui::Rect::from_min_size(egui::pos2(x, y) / ppp, egui::vec2(w, h) / ppp));
        let (paint, actions, _) =
            crate::draw::lay_out(&g.egui_ctx, &mut g.egui_state, &g.window, false, size, ppp, false, |ctx| {
                *typed = typed.take().or_else(|| crate::typed_cue(ctx));
                for &([x, y], player) in &sights {
                    crate::draw_crosshair(ctx, &look, egui::pos2(x, y) / ppp, player, inside);
                }
                if let Some(t) = &tags {
                    t.paint(ctx, ppp);
                }
                if let Some(panel) = &net_panel {
                    crate::overlay::paint_badge(ctx, perf.overlay.set.drawn(facts.is_some()), panel);
                }
                // Beneath the menu's notices (and not shown with it open).
                if let Some(f) = &facts {
                    crate::overlay::paint(ctx, perf.overlay.set, &perf.overlay.data, f);
                }
                if let Some(mode) = &operator_bar {
                    crate::operator::paint(ctx, mode, picture);
                }
                // The Players screen over the menu takes the input first.
                let presses: Vec<crate::launcher::Nav> = pad.iter().map(|p| p.0).collect();
                let pad =
                    if Session::players_ui(screen, who, &page, ctx, &presses, &mut players_out) { &[] } else { pad };
                let prefs =
                    Prefs { fullscreen: &mut fullscreen, overlay: Some(&mut overlay_pref), vrr: Some(&mut vrr_pref) };
                // As the Model 2 player's `menu_frame`: the settings screen
                // takes the pad's presses as they come, the other pages View
                // as Back.
                menu.pages.feed(pad);
                let presses: Vec<crate::launcher::Nav> = pad.iter().map(|p| p.0).collect();
                let navs = crate::launcher::Nav::view_as_back(&presses);
                let actions = menu.ui_with(ctx, &mut values, prefs, &view, bindings.as_deref_mut(), Some(joy), &navs);
                if let Some(b) = lost.as_mut().filter(|_| !menu.open) {
                    lost_out = b.frame(who, ctx, &presses, &page.ctx, Instant::now());
                }
                actions
            });
        if let Some(out) = players_out {
            self.players_said(out);
        }
        if let Some(answer) = lost_out {
            self.lost_answer(answer);
        }
        if fullscreen != self.settings.fullscreen {
            self.set_fullscreen(fullscreen);
        }
        self.set_overlay(overlay_pref);
        self.set_vrr(vrr_pref);
        if let Some(before) = &system_values {
            let (set, music) = (self.set().to_string(), self.menu.offers.music.unwrap_or(false));
            let now = keep_system(&mut self.settings, &mut self.menu, values, before, &set, music);
            self.use_values(now);
            for a in actions {
                self.act(a);
            }
            return Some(paint);
        }
        let (set, music) = (self.set().to_string(), self.menu.offers.music.unwrap_or(false));
        let now = keep(&mut self.settings, &mut self.menu, &set, music, &self.values, values);
        self.use_values(now);
        for a in actions {
            self.act(a);
        }
        Some(paint)
    }

    /// Settings' picture of the game for the menu's Picture and Screen
    /// pages, as the Model 2 player's (`live_picture`, the same texture
    /// slot, `crate::live_slot`): a texture of the window's size, the
    /// picture at `picture` in it as in the window, while a page wants it;
    /// none in link play on one screen (one window, several machines) or
    /// for the launcher's preview, as on Model 2.
    pub(super) fn live_picture(&mut self, picture: Option<[f32; 4]>) {
        self.menu.pages.has_game = self.menu.on_pages() && self.views.is_empty() && !self.args.preview;
        let wanted = self.menu.pages.wants_picture();
        let Some(g) = self.gpu.as_mut() else { return };
        let mut size = [g.config.width, g.config.height];
        // The style's close-up: its own size, the picture as large as fits
        // (`super::paint_closeup`).
        // (With the gun border round it when it has one.)
        let mut picture = match g.border {
            Some(b) => picture.map(|_| b.outer().map(|v| v as f32)),
            None => picture,
        };
        if self.menu.pages.closeup() {
            size = crate::CLOSEUP;
            picture = self.frame.as_ref().map(|f| {
                let (left, top, w, h) = super::shown(size[0], size[1], f.list.width, f.list.more);
                [left, top, w, h]
            });
        }
        let (size, pic) = match picture.filter(|_| wanted) {
            Some(pic) => (Some(size), pic),
            None => (None, [0.0; 4]),
        };
        self.menu.pages.live = crate::live_slot(&mut g.live, &g.device, &mut g.egui, g.config.format, size, pic);
    }

    /// Where the game's picture is drawn (`super::paint_game`): for the
    /// page alone while it shows Settings' picture, or the style's close-up
    /// there, else in the window.
    pub(super) fn onto(&self) -> super::Onto {
        let page = self.menu.on_pages() && self.menu.pages.shows_picture();
        match page && self.gpu.as_ref().is_some_and(|g| g.live.is_some()) {
            true if self.menu.pages.closeup() => {
                super::Onto::Closeup { compare: self.values.preset != crate::settings::Preset::Original }
            }
            true => super::Onto::Page,
            false => super::Onto::Window,
        }
    }

    /// The frames of run-ahead this computer has time for, as the Model 2
    /// player reckons it (`hints::FrameCost`): the board model's own frame
    /// and the copy, as they have run (the frame without run-ahead's), the
    /// drawing on threads of its own; None until a second of frames has
    /// run.
    fn run_ahead_room(&self) -> Option<u32> {
        let s = &self.shared;
        let hz = f64::from_bits(s.hz.load(Ordering::Relaxed));
        let emulate = f64::from_bits(s.frame_cost.load(Ordering::Relaxed));
        if s.frames.load(Ordering::Relaxed) < 60 || emulate <= 0.0 {
            return None;
        }
        let budget = 1.0 / if hz > 0.0 { hz.min(super::FPS) } else { super::FPS };
        let overhead = f64::from_bits(s.copy_cost.load(Ordering::Relaxed));
        Some(crate::hints::FrameCost { emulate, overhead, draw: 0.0, budget, overlap: true }.run_ahead_room())
    }

    /// Play with `values` from now on: the set's settings, changed in its
    /// menu or read again after System settings changed the system's (as
    /// the Model 2 player's `use_values`).
    fn use_values(&mut self, values: GameSettings) {
        if values == self.values {
            return;
        }
        if values.run_ahead != self.values.run_ahead {
            // Set again: tried again, even after it was switched off.
            self.shared.run_ahead_dropped.store(false, Ordering::Relaxed);
            self.shared.run_ahead.store(values.run_ahead, Ordering::Relaxed);
        }
        if values.aspect != self.values.aspect {
            self.aspect_wide = None;
        }
        if (values.sfx_db, values.music_db) != (self.values.sfx_db, self.values.music_db) {
            if let Some(snd) = &self.sound {
                snd.set_mix(values.sfx_db, values.music_db);
            }
            // Link play: every other machine's boards too, on the board
            // model's thread (`link::LinkSet::set_mix`, as Model 2's).
            if !self.views.is_empty() {
                *self.shared.link_mix.lock().unwrap() = Some((values.sfx_db, values.music_db));
            }
        }
        if values.link_audio != self.values.link_audio && !self.views.is_empty() {
            *self.shared.link_audio.lock().unwrap() = Some(values.link_audio);
        }
        self.values = values;
        let set = self.set().to_string();
        self.menu.offers.aa_aside = aa_set_aside(&mut self.settings, &set) > 0;
        // The tuning, for the board model.
        self.hold();
    }

    /// F6: the steering feel, or Direct and back, to compare (as the Model
    /// 2 player's F6; for this run, not kept).
    pub(super) fn toggle_steering_feel(&mut self) {
        if !self.controls.iter().any(super::feel::steers) {
            return self.menu.notify("Steering feel: no steering in this game");
        }
        let feel = self.values.tuning.feel;
        if feel == crate::steer::Feel::Direct {
            return self.menu.notify("Steering: Direct (choose a feel on the Controls page)");
        }
        self.steer_ab = !self.steer_ab;
        let now = if self.steer_ab { crate::steer::Feel::Direct } else { feel };
        self.menu.notify(format!("Steering: {}", now.label()));
        self.hold();
    }

    /// Where the cabinet's settings are (`cabset::Home`): its kept file,
    /// in its home; None in link play or a network game (whose cabinets
    /// are the session's), or a run that keeps no file.
    pub(super) fn cabinet_home(&self) -> Option<crate::cabset::Home> {
        let kept = self.args.kept.clone().filter(|_| self.views.is_empty() && !self.net)?;
        let dir = super::home_of(self.set(), Some(&kept), self.args.home.as_deref());
        Some(crate::cabset::Home { dir, kept: Some(kept) })
    }

    /// The menu is open on Game settings: read the cabinet's settings for
    /// its Cabinet page, once the board has kept its file (`set_menu`).
    fn cabinet_open(&mut self) {
        let set = self.set().to_string();
        if !self.menu.open || self.menu.pages.cabinet.looked(&set) || self.shared.keep_kept.load(Ordering::Acquire) {
            return;
        }
        if let Some(home) = self.cabinet_home() {
            self.menu.pages.cabinet.open_at(home, &set);
        }
    }

    fn act(&mut self, a: Action) {
        match a {
            Action::Resume => self.set_menu(false),
            Action::Save(slot) => self.save_slot(slot),
            Action::Load(slot) => self.load_slot(slot),
            Action::Bindings => self.bindings_changed(),
            Action::Quit => {
                self.quit_asked = true;
                self.stop();
            }
            Action::Games => self.stop(),
            Action::Photo => {
                // (Its hints name what opened it, and leaving it is the menu
                // again.)
                let pad = self.menu.pad_used;
                self.photo_open();
                self.photo_from_menu(pad);
            }
            Action::Reset => self.reset_game(),
            Action::Players => self.open_players(),
            Action::Operator => self.operator_menu(),
            Action::Factory => self.factory_settings(),
            Action::Cheat(i) => self.toggle_cheat(i),
            // The game is running: the choice waits for its restart, as a
            // Model 2 game's (`Play::cabinet_setting`).
            Action::Cabinet(id, n) => self.menu.pages.cabinet.keep(id, n),
            // The player's gilrs plays it (`super::rumble`).
            Action::TestRumble(gain) => self.ff_test = Some(gain),
            // System settings' look, horizon, start-up, menu sounds and
            // motion, as over a Model 2 game (the player takes them on as
            // the session ends: `Ended::settings`).
            a @ (Action::Look(_)
            | Action::Horizon(_)
            | Action::Motion(_)
            | Action::Startup(_)
            | Action::MenuSounds(_)) => {
                crate::system_choice(&mut self.settings, &a, self.gpu.as_ref().map(|g| &g.egui_ctx));
            }
            // The launcher's alone: not offered over a game. (Each is named, so
            // a new action does not build until it is answered here too.)
            Action::PreviousPlace | Action::ChooseFolder(_) | Action::ShowExperimental(_) => {}
        }
    }

    /// The Cheats page's rows: the set's cheats (none: no Cheats row), each
    /// on as the board model holds it or the menu last asked; none in link
    /// play on one screen (several machines in one window), as Model 2's.
    pub(super) fn cheat_rows(&self) -> Vec<crate::menu::CheatRow> {
        if !self.views.is_empty() {
            return Vec::new();
        }
        cheat_rows(self.set(), &self.shared.cheats_shown())
    }

    /// Turn the `i`th cheat on or off: the board model holds the new set
    /// from its next frame (`emulate`). Not in a network game or link play,
    /// as Model 2's.
    pub(super) fn toggle_cheat(&mut self, i: usize) {
        if self.net || !self.views.is_empty() {
            return;
        }
        let defs = romset::pokes::m3_cheats(self.set());
        let Some(name) = defs.get(i).map(|p| p.name.clone()) else { return };
        let mut c = self.shared.cheats.lock().unwrap();
        let shown = c.wanted.clone().unwrap_or_else(|| c.on.clone());
        let (names, on) = crate::cheats::toggled(&shown, &name);
        c.wanted = Some(names);
        drop(c);
        println!("cheat         {name}={}", if on { "on" } else { "off" });
    }

    /// The bindings changed: keep them, and play by them, with what
    /// Controls set for the set's kind of cabinet under its own lines (as
    /// the Model 2 player's `Action::Bindings`).
    pub(super) fn bindings_changed(&mut self) {
        self.take_profile();
        crate::settings::save_bindings_of(&self.id, self.parent.as_deref(), &self.bindings);
    }

    /// A pad's event while the settings screen waits for an input to bind:
    /// the input wanted, and no move in the menu (the Model 2 player's
    /// `pages_input`). False if it does not wait for a pad's.
    pub(super) fn pages_input(&mut self, ev: crate::pad::Event, src: crate::Src, now: Instant) -> bool {
        use crate::pad::Event;
        use crate::Src;
        if !self.menu.pages_listen_pad() {
            return false;
        }
        let id = match src {
            Src::Pad(id) => Some(usize::from(id)),
            Src::Player => None,
        };
        // Guide ends a try, for a pad whose B doesn't work.
        if ev == Event::Pressed(gilrs::Button::Mode) && self.menu.pages_tries() {
            self.gate.keep(gilrs::Button::Mode);
            self.menu.pages.end_try();
            return true;
        }
        let pages = &mut self.menu.pages;
        match ev {
            // B held cancels: it is the input wanted once let go.
            Event::Pressed(gilrs::Button::East) => {
                self.gate.keep(gilrs::Button::East);
                pages.back_button(true, now);
            }
            Event::Released(b) => {
                self.gate.release(b, now);
                self.pad_nav.event(ev, now);
                if b == gilrs::Button::East && pages.back_button(false, now) {
                    pages.caught(id, Capture::Button(romset::PadButton::East));
                }
            }
            ev => {
                if let Event::Pressed(b) = ev {
                    self.gate.keep(b);
                }
                self.pad_nav.swallow(ev, now);
                if let Some(c) = crate::controls::captured(ev) {
                    pages.caught(id, c);
                }
            }
        }
        if let Some(g) = &self.gpu {
            g.window.request_redraw();
        }
        true
    }

    /// The window as it shows, the menu over the picture: its width,
    /// height and RGB pixels (`--shot` with the menu open).
    pub(super) fn window_shot(&mut self) -> Result<(u32, u32, Vec<u8>), String> {
        // egui places some things a pass late: two passes before the one
        // drawn (their textures kept, as egui sends each once).
        for _ in 0..2 {
            if let (Some(o), Some(g)) = (self.menu_pass(), self.gpu.as_mut()) {
                apply_egui_textures(&g.device, &g.queue, &mut g.egui, &o);
            }
        }
        let overlay = self.menu_pass();
        let bordered = self.gpu.as_ref().is_some_and(|g| g.border.is_some());
        if overlay.is_none() && !self.surround_on && !bordered {
            return Err("neither the menu, the overlay, the operator bar, a bezel nor the gun border is showing".into());
        }
        self.sync_styles();
        let wipe = self.menu.wipe_rect();
        // The bezel surround as the window draws it (`super::surround`), its
        // picture taken at once.
        let (w, h) = self.gpu.as_ref().map(|g| (g.config.width, g.config.height)).ok_or("no window")?;
        let pic = self.gpu.as_ref().and_then(|g| {
            g.place.or_else(|| self.frame.as_ref().map(|f| super::shown(w, h, f.list.width, f.list.more)))
        });
        let pic = pic.map(|(x, y, pw, ph)| [x as u32, y as u32, pw as u32, ph as u32]);
        let onto = self.onto();
        let job = pic.filter(|_| onto == super::Onto::Window).and_then(|pic| self.surround_job(w, h, pic, true));
        let look = self.look();
        let g = self.gpu.as_mut().ok_or("no window")?;
        if let Some(sheets) = self.frame.as_mut().and_then(|f| f.sheets.take()) {
            g.renderer.send_sheets_sent(&sheets);
            super::keep_sheets(&mut self.sheets, sheets);
            g.drawn = None;
        }
        let (w, h) = (g.config.width, g.config.height);
        let texture = shot_texture(g, w, h);
        let view = texture.create_view(&Default::default());
        super::paint_game(g, self.frame.as_ref(), scale_of(self.values.render), (w, h), &view, look, wipe, onto);
        if let Some(j) = &job {
            g.surround.draw(&g.device, &g.queue, &texture, j);
        }
        if let Some(overlay) = &overlay {
            paint_egui(&g.device, &g.queue, &mut g.egui, overlay, &view);
        }
        Ok((w, h, rgb_of(g, &texture, w, h)))
    }
}

/// A `w` by `h` texture of the window's format to draw a shot into.
pub(super) fn shot_texture(g: &super::Gpu, w: u32, h: u32) -> wgpu::Texture {
    g.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shot"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: g.config.format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

/// A shot texture's pixels as RGB. Blocks.
pub(super) fn rgb_of(g: &super::Gpu, texture: &wgpu::Texture, w: u32, h: u32) -> Vec<u8> {
    let rgba = read_back(&g.device, &g.queue, texture, w, h);
    let bgr = matches!(g.config.format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
    rgba.as_chunks::<4>().0.iter().flat_map(|p| if bgr { [p[2], p[1], p[0]] } else { [p[0], p[1], p[2]] }).collect()
}

/// A `w` by `h` texture's pixels, four bytes each in its own order.
/// Blocks.
pub(super) fn read_back(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    w: u32,
    h: u32,
) -> Vec<u8> {
    let enc = device.create_command_encoder(&Default::default());
    gpu::try_read_back(device, queue, enc, texture, w, h, 4).expect("the shot's buffer is mapped")
}

/// The title's poster on its way (`Session::read_poster`), then its texture.
pub(crate) struct Poster {
    coming: Option<std::sync::mpsc::Receiver<Option<egui::ColorImage>>>,
    texture: Option<egui::TextureHandle>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args_of(line: &str) -> Args {
        crate::args::model3_line(line.split_whitespace().map(String::from).collect()).unwrap()
    }

    /// The command line's settings are this run's, over the set's own; with
    /// none, a set plays at the Model 3 boards' own levels.
    #[test]
    fn the_command_line_is_over_the_kept_settings() {
        let k = Kept::with(Settings::default(), "vf3a", None, true, &args_of("vf3a"));
        assert_eq!(k.id, "model3/vf3a");
        assert_eq!((k.values.sfx_db, k.values.music_db), model3::audio::DEFAULT_MIX);
        assert!(
            k.values.aspect == crate::settings::Aspect::Fit
                && k.aspect_wide.is_none()
                && k.values.render == gpu::RenderRes::Screen
        );
        // No music board: one level, the board's own.
        let k = Kept::with(Settings::default(), "vf3a", None, false, &args_of("vf3a"));
        assert_eq!(k.values.sfx_db, 0.0);
        let k = Kept::with(
            Settings::default(),
            "scudj",
            Some("scud"),
            true,
            &args_of("scudj scud --aspect 21:9 --scale 3 --sound-db 2 --music-db -9"),
        );
        assert_eq!(k.parent.as_deref(), Some("model3/scud"));
        assert!(
            k.values.aspect == crate::settings::Aspect::Fit
                && k.aspect_wide.is_some_and(|a| (a - 21.0 / 9.0).abs() < 1e-6)
        );
        // 21:9 on any window; the shared rule with the setting at Fit.
        assert!((picture_aspect(k.values.aspect, k.aspect_wide, 4.0 / 3.0) - 21.0 / 9.0).abs() < 1e-6);
        let wide = picture_aspect(crate::settings::Aspect::Wide169, None, 21.0 / 9.0);
        assert!((wide - 16.0 / 9.0).abs() < 1e-6, "16:9 on a wider window: {wide}");
        assert_eq!(k.values.render, gpu::RenderRes::Board(3));
        assert_eq!((k.values.sfx_db, k.values.music_db), (2.0, -9.0));
        let k = Kept::with(Settings::default(), "vf3a", None, true, &args_of("vf3a --aspect 4:3"));
        assert!(k.values.aspect == crate::settings::Aspect::Four3 && k.aspect_wide.is_none());
        let k = Kept::with(Settings::default(), "vf3a", None, true, &args_of("vf3a --aspect 16:9"));
        assert!(k.values.aspect == crate::settings::Aspect::Wide169 && k.aspect_wide.is_none());
    }

    /// A change in the menu is kept as the set's own, in the Model 2
    /// player's store, and comes back next time, under the command line's.
    #[test]
    fn the_menus_changes_are_kept_for_the_set() {
        let set = format!("kept-{}", std::process::id());
        let mut k = Kept::with(Settings::default(), &set, None, true, &args_of("x"));
        let mut v = k.values.clone();
        (v.aspect, v.render, v.music_db) = (crate::settings::Aspect::Four3, gpu::RenderRes::Board(2), -12.0);
        k.settings.edit(&k.id, &v);
        let file = crate::settings::data_dir().join(id_of(&set)).join("settings.txt");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("wide = false") && text.contains("render = board2"), "{text}");
        let again = Kept::with(Settings::default(), &set, None, true, &args_of("x"));
        assert_eq!(
            (again.values.aspect, again.values.render, again.values.music_db),
            (crate::settings::Aspect::Four3, v.render, -12.0)
        );
        // The command line still wins, for its run.
        let flags = Kept::with(Settings::default(), &set, None, true, &args_of("x --aspect fit --scale 1"));
        assert!(flags.values.aspect == crate::settings::Aspect::Fit && flags.values.render == gpu::RenderRes::Board(1));
        let _ = std::fs::remove_file(file);
    }

    /// System settings over a Model 3 set keep their change for all games,
    /// as over a Model 2 game (`crate::keep_system`), and the set's values
    /// follow, but where the set has its own; the player takes the change on
    /// as the session ends (`Settings::take_system`).
    #[test]
    fn system_settings_over_a_set_are_kept_and_the_set_follows() {
        use crate::settings::Preset;
        let dir = std::env::temp_dir().join(format!("remodel-m3-system-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut settings = Settings::for_test_in(&dir);
        let mut player = Settings::for_test_in(&dir);
        // vf3b has a style of its own.
        let shown = resolve(&mut settings, "vf3b", false).0;
        let mut own = shown.clone();
        own.apply_preset(Preset::Sharp, None);
        edit(&mut settings, &id_of("vf3b"), false, &shown, &own);
        let mut menu = crate::menu::Menu::default();
        (menu.open, menu.system) = (true, true);
        let before = settings.system_for("");
        let mut v = before.clone();
        v.apply_preset(Preset::Comic, None);
        v.music_db = -6.0;
        let now = keep_system(&mut settings, &mut menu, v, &before, "vf3a", true);
        assert_eq!((now.preset, now.music_db), (Preset::Comic, -6.0), "the set follows");
        assert_eq!(resolve(&mut settings, "vf3b", false).0.preset, Preset::Sharp, "its own style stays");
        // Kept: in the file, for every game.
        let again = Settings::for_test_in(&dir).system_for("");
        assert_eq!((again.preset, again.music_db), (Preset::Comic, -6.0));
        assert_eq!(Settings::for_test_in(&dir).resolve("daytona").0.preset, Preset::Comic);
        // The player's own copy takes it on.
        assert_ne!(player.system_for("").preset, Preset::Comic);
        settings.look = crate::look::Look::ThreeInks;
        player.take_system(&settings);
        assert_eq!((player.system_for("").preset, player.look), (Preset::Comic, crate::look::Look::ThreeInks));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// System settings' Controls over a set show what the kind of cabinet
    /// its page is about plays with, not the built-in values, and a change
    /// made there is what they show next.
    #[test]
    fn system_controls_over_a_set_show_the_kinds_own_values() {
        use crate::pages::controls::STAND_IN;
        let mut settings = Settings::for_test();
        let kind = romset::scopes::Scope::Cabinet(STAND_IN);
        let mut theirs = GameSettings::default();
        theirs.wheel.dead = 5;
        settings.save_at(None, kind, &["wheel_dead"], &theirs, false).unwrap();
        let mut menu = crate::menu::Menu::default();
        (menu.open, menu.system) = (true, true);
        assert_eq!(menu.pages.controls_kind(), STAND_IN);
        let before = settings.system_for("");
        let mut v = crate::system_shown(&mut settings, &menu.pages, &before);
        assert_eq!((before.wheel.dead, v.wheel.dead), (0, 5));
        v.wheel.dead = 7;
        menu.pages.kept = vec!["wheel_dead"];
        let now = keep_system(&mut settings, &mut menu, v, &before, "scud", true);
        assert_eq!(now.wheel.dead, 7, "the set, of that kind, plays with it");
        let before = settings.system_for("");
        assert_eq!(before.wheel.dead, 0, "the kind's alone");
        assert_eq!(crate::system_shown(&mut settings, &menu.pages, &before).wheel.dead, 7, "no jump back");
    }

    /// Settings kept in a folder of the test's own.
    fn settings_in(name: &str) -> (std::path::PathBuf, Settings) {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch").join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let s = Settings::for_test_in(&dir);
        (dir, s)
    }

    /// A change in the menu keeps that row and no other: not the levels the
    /// boards play at when nothing sets them, nor the resolution a share of
    /// the window's reads as. A level set for every game then still reaches
    /// the set.
    #[test]
    fn a_change_keeps_no_other_row_as_the_sets_own() {
        let (dir, mut s) = settings_in("m3-no-other-row");
        s.defaults.insert("render".into(), "150".into());
        let mut menu = crate::menu::Menu::default();
        let shown = resolve(&mut s, "scud", true).0;
        assert_eq!((shown.sfx_db, shown.render), (5.0, gpu::RenderRes::Screen));
        // The wheel's tuning, which is the kind's.
        let mut v = shown.clone();
        v.wheel.dead = 7;
        menu.pages.kept = vec!["wheel_dead"];
        let shown = keep(&mut s, &mut menu, "scud", true, &shown, v);
        assert_eq!(shown.wheel.dead, 7);
        assert!(!dir.join("model3/scud/settings.txt").exists(), "the set has nothing of its own");
        // And a row of its own.
        let mut v = shown.clone();
        v.brightness = 3;
        let shown = keep(&mut s, &mut menu, "scud", true, &shown, v);
        let file = std::fs::read_to_string(dir.join("model3/scud/settings.txt")).unwrap();
        let lines: Vec<&str> = file.lines().filter(|l| !l.starts_with('#')).collect();
        assert_eq!(lines, ["brightness = 3"]);
        assert_eq!((shown.sfx_db, shown.music_db), (5.0, -5.0));
        let mut all = s.system_for("");
        all.sfx_db = -3.0;
        s.edit_system(&all);
        assert_eq!(resolve(&mut s, "scud", true).0.sfx_db, -3.0);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A level chosen is kept, whichever it is: also the one a Model 2 game
    /// has when nothing sets it. Put back to what lies under it, it is the
    /// set's own no more.
    #[test]
    fn a_chosen_level_is_kept_whichever_it_is() {
        let (dir, mut s) = settings_in("m3-chosen-level");
        let mut menu = crate::menu::Menu::default();
        let own = |s: &mut Settings| inherit(s, "scud", true).is_own("sfx_db");
        let shown = resolve(&mut s, "scud", true).0;
        let mut v = shown.clone();
        v.sfx_db = GameSettings::default().sfx_db;
        assert_ne!(v.sfx_db, shown.sfx_db);
        let now = keep(&mut s, &mut menu, "scud", true, &shown, v.clone());
        assert_eq!(now.sfx_db, v.sfx_db);
        assert!(own(&mut s), "and its row is marked");
        assert_eq!(resolve(&mut Settings::for_test_in(&dir), "scud", true).0.sfx_db, v.sfx_db);
        v.sfx_db = shown.sfx_db;
        assert_eq!(keep(&mut s, &mut menu, "scud", true, &now, v).sfx_db, shown.sfx_db);
        assert!(!own(&mut s));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The set's settings pages say where each value comes from: its own,
    /// its kind of cabinet's, or Settings'.
    #[test]
    fn a_sets_pages_say_where_a_value_comes_from() {
        let mut s = Settings::for_test();
        let kind = romset::scopes::Scope::Cabinet(romset::Cabinet::Driving);
        let mut v = GameSettings::default();
        (v.brightness, v.gamma) = (4, 120);
        s.save_at(None, kind, &["brightness"], &v, false).unwrap();
        s.save_at(Some("model3/scud"), crate::settings::own_scope("model3/scud").unwrap(), &["gamma"], &v, false)
            .unwrap();
        s.defaults.insert("aa".into(), "4".into());
        let i = inherit(&mut s, "scud", true);
        assert!(i.is_own("gamma") && !i.is_own("brightness") && !i.is_own("aa"));
        assert_eq!(i.wider("brightness"), Some(kind));
        assert_eq!((i.wider("gamma"), i.wider("contrast")), (None, None));
        // Edge smoothing is never the system's here, nor are its levels Model 2's.
        assert_eq!((i.system.aa, i.system.sfx_db, i.plain.sfx_db), (0, 5.0, 5.0));
    }

    /// The menu closed in the middle of a slider's drag keeps what it had got
    /// to, as letting go does.
    #[test]
    fn a_slider_dragged_as_the_menu_closes_is_kept() {
        let mut s = Settings::for_test();
        let mut menu = crate::menu::Menu::default();
        let mut joy = crate::joy::Joy::lent();
        let shown = resolve(&mut s, "scud", true).0;
        assert_eq!(let_slider_go(&mut s, &mut menu, &mut joy, "scud", true, &shown), None);
        let mut held = shown.clone();
        held.wheel.dead = 9;
        menu.pages.hold_back(vec!["wheel_dead"], held);
        let now = let_slider_go(&mut s, &mut menu, &mut joy, "scud", true, &shown).unwrap();
        assert_eq!(now.wheel.dead, 9);
        assert_eq!(resolve(&mut s, "srally2", true).0.wheel.dead, 9, "the kind's, as any change there");
    }

    /// Edge smoothing on a Model 3 board is supersampling, so a set has it
    /// only where it is set for that set: the system's style (or its
    /// `aa`) gives it none, the set's own settings, its title's or the
    /// command line do. A Model 2 game keeps the system's.
    #[test]
    fn a_model_3_set_s_edge_smoothing_is_its_own() {
        let mut system = Settings::default();
        system.defaults.insert("preset".into(), "sharp".into());
        assert_eq!(system.clone().resolve("daytona").0.aa, 4);
        let set = format!("aa-{}", std::process::id());
        let k = Kept::with(system.clone(), &set, None, true, &args_of("x"));
        assert_eq!((k.values.aa, k.values.preset), (0, crate::settings::Preset::Sharp));
        let flag = Kept::with(system.clone(), &set, None, true, &args_of("x --aa 4"));
        assert_eq!(flag.values.aa, 4);
        // Another row changed keeps the style, and the system's edge
        // smoothing out of the set's own.
        let mut k = Kept::with(system.clone(), &set, None, true, &args_of("x"));
        let mut v = k.values.clone();
        v.music_db = -5.0;
        edit(&mut k.settings, &k.id, true, &k.values, &v);
        let again = Kept::with(system.clone(), &set, None, true, &args_of("x"));
        assert_eq!((again.values.aa, again.values.music_db, again.values.preset), (0, -5.0, v.preset));
        // Chosen for the set, even as the system's: it has it.
        let mut v = again.values.clone();
        v.aa = 4;
        let mut k = again;
        edit(&mut k.settings, &k.id, true, &k.values, &v);
        let again = Kept::with(system, &set, None, true, &args_of("x"));
        assert_eq!(again.values.aa, 4);
        let _ = std::fs::remove_dir_all(crate::settings::data_dir().join(id_of(&set)));
    }

    /// The committed settings file (`crates/play/golden/`, as the menu
    /// writes a set's) still gives the values it did, in a set's place in
    /// the data folder: a player's settings must load in every later
    /// reModel (docs/play.md, "Files"). A key renamed or read otherwise
    /// fails here.
    #[test]
    fn the_golden_settings_file_still_reads() {
        let golden = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("golden/model3-settings-1.txt");
        let set = format!("golden-{}", std::process::id());
        let file = crate::settings::data_dir().join(id_of(&set)).join("settings.txt");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::copy(&golden, &file).unwrap_or_else(|e| panic!("{}: {e}", golden.display()));
        let k = Kept::with(Settings::default(), &set, None, true, &args_of("x"));
        let v = &k.values;
        assert_eq!(
            (v.aspect, v.render, v.sfx_db, v.music_db),
            (crate::settings::Aspect::Four3, gpu::RenderRes::Board(2), -3.0, -12.0)
        );
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    /// The Model 3 player's menu leaves out what it has not got.
    #[test]
    fn the_model_3_menu_offers_what_applies() {
        let o = offers(false, false);
        assert!(o.slots && !o.photo && o.reset && o.operator && !o.games && o.report);
        // Speed and input lag with the exact speed, smooth motion and
        // run-ahead, as the Model 2 player's.
        assert!(o.motion && o.latency && o.smooth);
        // Factory settings.
        assert!(o.more);
        assert!(o.exact_help.contains("60 frames"));
        // The picture styles, with this board's rows; the bezel rows, not the HUD's.
        assert!(o.styles && o.model3 && o.bezel && !o.hud);
        assert_eq!(o.music, Some(false));
        assert!(offers(true, true).games && offers(true, true).music == Some(true));
        // The racers' HUD goes to the edges: theirs have its row.
        assert!(offers_for("daytona2", true, false).hud && offers_for("scudplus", true, false).hud);
        assert!(!offers_for("vf3a", false, false).hud);
    }

    /// The rumble line names whether a set's force feedback is decoded
    /// (the racers' drive boards), as the Controls page's Rumble says.
    #[test]
    fn the_rumble_line_is_per_set() {
        for set in ["srally2", "ecap", "scud", "daytona2", "lemans24", "dirtdvls", "harley"] {
            assert!(crate::menu::m3_rumble_game(set).1, "{set}");
        }
        for set in ["vf3a", "vs2", "srally2x", "srally2p"] {
            assert!(!crate::menu::m3_rumble_game(set).1, "{set}");
        }
    }

    /// The rumble's settings for a set: the command line's for its run,
    /// the menu's kept as the set's own, and all games' under them.
    #[test]
    fn the_rumble_settings_round_trip() {
        use crate::ff::Mode;
        // On by default since 0.23.0, as for a Model 2 game.
        let k = Kept::with(Settings::default(), "vf3a", None, false, &args_of("vf3a"));
        assert_eq!((k.values.force_feedback, k.values.ff_gain), (Mode::Rumble, None));
        let k = Kept::with(
            Settings::default(),
            "vf3a",
            None,
            false,
            &args_of("vf3a --force-feedback rumble --ff-gain 40 --ff-log out/scratch/x.ff"),
        );
        assert_eq!((k.values.force_feedback, k.values.ff_gain), (Mode::Rumble, Some(40)));
        assert!(crate::args::model3_line(vec!["x".into(), "--ff-gain".into(), "101".into()]).is_err());
        assert!(crate::args::model3_line(vec!["x".into(), "--force-feedback".into(), "wheel".into()]).is_err());
        // The menu's change is the set's own, and comes back.
        let set = format!("ff-{}", std::process::id());
        let mut k = Kept::with(Settings::default(), &set, None, false, &args_of("x"));
        let mut v = k.values.clone();
        (v.force_feedback, v.ff_gain) = (Mode::Off, Some(60));
        edit(&mut k.settings, &k.id, true, &k.values, &v);
        let again = Kept::with(Settings::default(), &set, None, false, &args_of("x"));
        assert_eq!((again.values.force_feedback, again.values.ff_gain), (Mode::Off, Some(60)));
        let _ = std::fs::remove_dir_all(crate::settings::data_dir().join(id_of(&set)));
        // All games' setting reaches a set with none of its own.
        let mut all = Settings::default();
        all.defaults.insert("force_feedback".into(), "off".into());
        all.defaults.insert("ff_gain".into(), "30".into());
        let k = Kept::with(all, "vf3a", None, false, &args_of("vf3a"));
        assert_eq!((k.values.force_feedback, k.values.ff_gain), (Mode::Off, Some(30)));
    }
}
