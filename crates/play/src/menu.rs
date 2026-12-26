//! The in-game menu (Esc) and short notices, drawn with egui over the game.
//!
//! The pause menu is a short list: Resume, Save / Load, Picture, Display, Controls,
//! Sound and speed, Photo mode, Back to games, Quit. Save / Load is
//! a small screen of its own (the slots). The picture has two pages of their
//! own (`picture`): a list of styles (Arcade original, Sharp, Smooth modern,
//! Comic, Custom) applied live to the paused game, with a before/after
//! Compare, and an Advanced page with a row for each picture setting. The
//! other settings come in tabs (Display, Motion, Sound, More), each row
//! "label ◂ value ▸": left and right change it, and one help line at the
//! bottom says what the focused (or pointed-at) row does. Options that do
//! nothing as things are set are left out, not greyed.
//!
//! The same pages serve two scopes. Opened for a game (its page, or Esc in
//! play) they show every row as the system's (dim, tagged "System") or the
//! game's own (cyan dot, tagged with the game, "System: X" beside it);
//! changing a row makes it the game's own and X (Delete) on it gives it
//! back to the system. Opened from the launcher's Settings (`Menu::system`)
//! they are the system's: the defaults every game starts from, with the
//! Folders, Steering and rumble and Players pages that belong to no game (`system`).
//!
//! Its Controls page (also the launcher's) remaps the game's keys and
//! gamepad bindings (`romset::bindings`): click a binding, then press what
//! should replace it.
//!
//! From a gamepad (`focus`): the d-pad or left stick moves between the
//! widgets, A activates, left and right change a row, LB and RB switch
//! tabs, B goes back (closing the menu from the first screen), Start
//! resumes. The keyboard does the same: the arrow keys, Enter, Q and E (or
//! Tab and Shift+Tab) for tabs, Backspace to go back; Esc closes the menu.

use crate::focus::Focus;
use crate::launcher::Nav;
use crate::pages::Leave;
use crate::saves::{self, SlotInfo};
use crate::settings::{GameSettings, Preset, KEYS};

mod picture;
mod report;
mod system;
use crate::theme::{self, Chip, Level, Toasts};
use egui::{pos2, vec2, Align2, Color32, FontFamily, FontId, Rect, Sense, Stroke};
pub(crate) use picture::{
    bezel_dims, lighting_note, render_choices, render_help, render_label, State as PictureState, LIGHT_UNAVAILABLE,
};
use romset::bindings::Bindings;
use std::time::Duration;
pub(crate) use system::expand;
pub use system::{page_keys, Folder, RumblePad, RumbleView, SystemView};

/// Save slots shown in the menu; slot 0 is the quick slot (F5 / F9).
pub const SLOTS: u8 = 5;

pub enum Action {
    Resume,
    Save(u8),
    Load(u8),
    /// Leave the game for the launcher.
    Games,
    /// System settings chose the launcher.
    Launcher(crate::library::Style),
    /// System settings: whether the horizon moves.
    Horizon(crate::horizon::Setting),
    /// System settings: whether a start covers the board's own screens.
    Startup(crate::starting::Setting),
    /// System settings: whether the menus make sounds.
    MenuSounds(bool),
    /// LB at the first settings tab: the place before Settings.
    PreviousPlace,
    /// System settings chose how much the menus move.
    Motion(crate::kit::motion::Choice),
    /// System settings: open the folder chooser.
    ChooseFolder(Folder),
    /// Start the game again from power-on.
    Reset,
    /// Operator mode: the pad walks the game's test menu (`operator`).
    Operator,
    /// Factory settings: delete the game's own settings and resume state,
    /// and start it again if it's running (`factory`).
    Factory,
    /// Choice `n` of the cabinet's own setting with this row id (`cabset`).
    Cabinet(&'static str, usize),
    /// Open photo mode.
    Photo,
    /// Open the Players screen: who plays which seat.
    Players,
    /// Turn the game's `n`th cheat (`View::cheats`) on or off.
    Cheat(usize),
    /// The game's bindings changed (save them).
    Bindings,
    /// Steering and rumble: Test rumble, with the `ff_gain` setting as the page has it.
    TestRumble(Option<u8>),
    Quit,
}

/// The screens other than Controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    /// The Esc panel and its pages ([`crate::pages::Panel`]).
    Pause,
    /// Help > Report a problem (`report`).
    Report,
    /// The settings screen ([`crate::pages`]).
    Pages,
}

#[derive(Default)]
pub struct Menu {
    /// Devices that wait to be set up: the Controls row says so.
    pub waiting: Option<u32>,
    pub open: bool,
    /// The corner notices.
    toasts: Toasts,
    /// Show the notices under the top bar at the right (the caller's).
    pub toasts_high: bool,
    /// The menu was open last frame (opening it dismisses error toasts).
    was_open: bool,
    /// Which screen the menu is on.
    pub page: Page,
    /// The menu is the launcher's System settings, not one game's.
    pub system: bool,
    /// Settings was opened from the pause menu, over a game.
    over_game: bool,
    /// The last input came from a gamepad: its focus ring shows, hints show.
    pub pad_used: bool,
    /// The last input came from the keyboard's navigation keys: the focus
    /// ring shows.
    keys_used: bool,
    /// The Picture page's state.
    picture: picture::State,
    /// The Report a problem pages' state.
    report: report::State,
    /// The menu was opened straight onto a page (the launcher's game page
    /// does that): going back from it closes the menu instead of showing
    /// the pause menu.
    direct: bool,
    close_asked: bool,
    /// The settings screen, on the kit.
    pub pages: crate::pages::Pages,
    /// The page shown was opened from the settings screen: Back returns there.
    from_pages: bool,
}

/// Player-wide settings the menu changes besides the game's.
pub struct Prefs<'a> {
    pub fullscreen: &'a mut bool,
    /// The performance overlay (None: no rows for it).
    pub overlay: Option<&'a mut crate::overlay::Setting>,
    /// Variable refresh (None: no row for it).
    pub vrr: Option<&'a mut bool>,
}

/// What a game's pages say about the system's settings (a game's scope):
/// what the system has, and which of the game's settings are its own.
#[derive(Clone, Debug)]
pub struct Inherit {
    /// The settings the game would play with if it had none of its own.
    pub system: GameSettings,
    /// What Settings itself says, without the kind of cabinet's or the
    /// board's: what X gives a game where one of those is in the way.
    pub plain: GameSettings,
    /// Each setting (`KEYS` order) the game has its own value for.
    pub own: [bool; KEYS.len()],
    /// Where each setting's value comes from (`KEYS` order).
    pub origins: [crate::settings::Source; KEYS.len()],
    /// The kind's or board's scope with a line for it (`KEYS` order), where
    /// the value comes from there.
    pub wider: [Option<romset::scopes::Scope>; KEYS.len()],
}

impl Inherit {
    /// Where setting `key`'s value comes from.
    pub fn origin(&self, key: &str) -> crate::settings::Source {
        KEYS.iter().position(|k| *k == key).map_or(crate::settings::Source::Default, |i| self.origins[i])
    }

    /// The kind's or board's scope that setting `key` is set at.
    pub fn wider(&self, key: &str) -> Option<romset::scopes::Scope> {
        KEYS.iter().position(|k| *k == key).and_then(|i| self.wider[i])
    }

    /// The game has its own value for setting `key`.
    pub fn is_own(&self, key: &str) -> bool {
        KEYS.iter().position(|k| *k == key).is_some_and(|i| self.own[i])
    }
}

/// What the menu shows besides the settings.
pub struct View<'a> {
    /// Title of the game running, if any.
    pub playing: Option<&'a str>,
    /// The game running, for what its manifest says (input lag, the most
    /// run-ahead worth having, the preset's choices).
    pub game: Option<&'static romset::Game>,
    /// Each slot, if it has been saved: when, by what, its thumbnail.
    pub saves: &'a [Option<SlotInfo>],
    /// Anisotropic filtering the GPU has (`gpu::max_anisotropy`): the
    /// texture filters offered.
    pub max_anisotropy: u8,
    /// The GPU can do temporal anti-aliasing (`gpu::temporal_supported`).
    pub temporal_supported: bool,
    /// The game has the built-in bezel art.
    pub has_bezel: bool,
    /// The player's frames that apply to the game (file names in the bezels
    /// folder, in lookup order): the Frame row's choices.
    pub bezel_files: &'a [String],
    /// The name of the frame of the player's that is loaded and drawn (None:
    /// none is in use), for the Frame row's Auto label.
    pub frame_name: Option<&'a str>,
    /// The lookup of the player's frame is still running, so "none in use"
    /// is not yet known.
    pub frame_loading: bool,
    /// The level the frame in use suggests (its sidecar), for the Frame lighting row.
    pub light_hint: Option<crate::bezel_frame::Lighting>,
    /// The window's surface cannot be copied from (no `COPY_SRC`), which the
    /// lighting reads the picture through: the Frame lighting row is unavailable.
    pub no_surface_copy: bool,
    /// A frame of the player's is in use (Frame is not Off and one was found).
    pub has_frame: bool,
    /// The fill the frame in use asks for (its sidecar `wide`), for the Side fill row.
    pub fill_hint: Option<crate::bezel_frame::Fill>,
    /// The frame in use has a wing loaded: Wings is a choice.
    pub has_wings: bool,
    /// What the frame in use does to the picture's shape (the notes under Screen shape).
    pub shape: ShapeFacts,
    /// A game's scope: the system's settings and the game's own (None in
    /// System settings, or with no game).
    pub inherit: Option<&'a Inherit>,
    /// System settings' scope: what its pages say besides the settings.
    pub system: Option<&'a SystemView>,
    /// Whether the launcher and menus make their sounds.
    pub menu_sounds: bool,
    /// Run-ahead was switched off because the machine could not keep up.
    pub run_ahead_dropped: bool,
    /// The frames of run-ahead this computer has time for, once measured
    /// (`hints::FrameCost::run_ahead_room`).
    pub run_ahead_room: Option<u32>,
    /// The game's picture in the window, in pixels (x, y, width, height):
    /// where Compare's divider goes. None: no game picture to compare.
    pub picture: Option<[f32; 4]>,
    /// What the picture pages say about where changes are kept.
    pub keeps: Keeps,
    /// How the texture pack is doing (where it is, what it replaced), or
    /// why there is none, while the setting is on.
    pub pack: Option<&'a str>,
    /// What material maps did in the last frame, or why they have no
    /// effect, while the setting is on.
    pub materials: Option<&'a str>,
    /// The look drawn now (its file with the player's tuning), for the
    /// Advanced page's rows; None with the look off.
    pub look: Option<&'a model2::look::Look>,
    /// What the pad reads now (the Controls page's picture and meters).
    pub pad: crate::controls::PadLive,
    /// Link play: how many machines are linked in the window (None: a
    /// single game). The picture and sound rows offer its settings.
    pub link: Option<usize>,
    /// A network game: the game runs on under the menu (the others would
    /// wait for it), so the menu says so instead of "Paused".
    pub running: bool,
    /// Leaving the game keeps a state for Continue.
    pub kept: bool,
    /// What the Steering and rumble page's rumble rows and their status line say.
    pub rumble: RumbleView,
    /// The game's cheats (its poke table's labelled lines) and which are on;
    /// none: the game has none, and the menu has no Cheats row.
    pub cheats: &'a [CheatRow],
}

/// One of a game's cheats, as the Cheats page lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheatRow {
    /// What the page calls it ("Time never runs out").
    pub label: String,
    pub on: bool,
}

/// A game's picture style, music level and speed in a few words each, as the
/// pause menu and the launcher's game page list them. A game without a music
/// board has one level (the Sound page's Volume row): that one is named.
pub fn summary(settings: &GameSettings, game: Option<&romset::Game>) -> (&'static str, String, String) {
    let (name, db) = match game {
        Some(g) if !g.has_music_board() => ("Volume", settings.sfx_db),
        _ => ("Music", settings.music_db),
    };
    let sound = format!("{name} {}{db} dB", if db > 0.0 { "+" } else { "" });
    let speed = if settings.run_ahead > 0 {
        format!("Run-ahead {}", settings.run_ahead)
    } else if settings.exact {
        "Exact speed".to_string()
    } else {
        "Smooth".to_string()
    };
    (settings.preset.label(), sound, speed)
}

/// What the picture pages tell a player about where a change is kept
/// (`Settings::all_games_preset`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Keeps {
    /// The style games with no settings of their own play with.
    pub all_games: Preset,
}

/// Smooth shading's crease angles besides the game's own, in degrees.
pub(crate) const CREASES: [u8; 4] = [20, 30, 40, 60];

/// Material maps' rules: relief strengths and the faithful rule (`off`).
pub const RELIEF: [(&str, &str); 5] = [("1", "1"), ("2", "2"), ("4", "4"), ("8", "8"), ("faithful", "off")];

/// The label of one more relief choice when `r` is none of [`RELIEF`]'s
/// ("custom (1.5)"), so the menu shows the strength in effect.
pub(crate) fn custom_relief(r: gpu::Relief) -> Option<String> {
    (!RELIEF.iter().any(|(_, v)| gpu::Relief::parse(v) == Some(r))).then(|| format!("custom ({})", r.name()))
}

/// What the shading setting does as set (the help line of its row).
fn shading_hint(v: &GameSettings) -> &'static str {
    match v.shading {
        _ if v.shading != gpu::Shading::Flat && v.crease == 0 => "Crease 0: nothing is smoothed.",
        gpu::Shading::Flat => "The game's own: one brightness a polygon.",
        gpu::Shading::Vertex => "Brightness blended across curved surfaces.",
        gpu::Shading::Pixel if v.geo_chip => "With the chip drawn as vertex: per pixel needs the native geometrizer.",
        gpu::Shading::Pixel => "The game's lighting worked out for every pixel.",
    }
}

/// Why the picture drawn is not the shape the Screen shape row says (a note under the row,
/// shown only then). Worked out by `surround::session::Surround::shape_facts`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShapeNote {
    /// The frame has no extend spans, so it cannot follow a wider picture: held at 4:3.
    NoSpans,
    /// A 16:9 picture on a display about 16:9: the widened frame is drawn smaller to fit.
    Smaller,
    /// Fill the screen on a display the frame as made already fills: the solved shape is 4:3.
    FillIsFourThree,
    /// A stored Frame fit of As made holds the picture to the frame's window.
    AsMade,
    /// The frame reached the widest picture it can follow (width over height).
    Limit(f32),
}

impl ShapeNote {
    pub fn text(self) -> String {
        match self {
            ShapeNote::NoSpans => "This bezel is made for 4:3, so the picture stays 4:3. Bezel fit (Advanced) can \
                                   give it a plain frame."
                .to_string(),
            ShapeNote::Smaller => "The bezel is drawn smaller here to go round a 16:9 picture. 4:3 gives a taller \
                                   picture on this display."
                .to_string(),
            ShapeNote::FillIsFourThree => "With this bezel, a 4:3 picture fills this display.".to_string(),
            ShapeNote::AsMade => "Bezel fit is As made, so the picture stays in the bezel's 4:3 window. Change it in \
                                  Advanced."
                .to_string(),
            ShapeNote::Limit(a) => format!("This bezel widens to {a:.2}:1; the sides beyond are filled."),
        }
    }
}

/// What the frame in use says about the picture's shape.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShapeFacts {
    /// The frame in use has no extend spans (it cannot follow a wider picture).
    pub no_spans: bool,
    /// The window leaves room beside the frame, which "Side fill" fills.
    pub sides: bool,
    /// Set where what is drawn differs from the Screen shape row.
    pub note: Option<ShapeNote>,
}

/// The keyboard's navigation keys this frame as `Nav`s, taken out of egui's
/// input (so its own focus and the widgets don't see them again).
fn menu_keys(ctx: &egui::Context) -> Vec<Nav> {
    use egui::{Key, Modifiers};
    let map = [
        (Modifiers::SHIFT, Key::Tab, Nav::PrevGroup),
        (Modifiers::NONE, Key::ArrowLeft, Nav::Left),
        (Modifiers::NONE, Key::ArrowRight, Nav::Right),
        (Modifiers::NONE, Key::ArrowUp, Nav::Up),
        (Modifiers::NONE, Key::ArrowDown, Nav::Down),
        (Modifiers::NONE, Key::Enter, Nav::Accept),
        (Modifiers::NONE, Key::Space, Nav::Accept),
        (Modifiers::NONE, Key::Backspace, Nav::Back),
        // Delete is the pad's X: a settings row back to the system's.
        (Modifiers::NONE, Key::Delete, Nav::Saves),
        (Modifiers::NONE, Key::Tab, Nav::NextGroup),
        (Modifiers::NONE, Key::E, Nav::NextGroup),
        (Modifiers::NONE, Key::Q, Nav::PrevGroup),
        (Modifiers::NONE, Key::PageDown, Nav::NextGroup),
        (Modifiers::NONE, Key::PageUp, Nav::PrevGroup),
    ];
    let mut out = Vec::new();
    ctx.input_mut(|i| {
        for (modifiers, key, nav) in map {
            while i.consume_key(modifiers, key) {
                out.push(nav);
            }
        }
    });
    out
}

impl Menu {
    /// Show `text` briefly in a corner of the screen.
    pub fn notify(&mut self, text: impl Into<String>) {
        self.toast(Level::Ok, text);
    }

    /// Like `notify`, as a warning.
    pub fn warn(&mut self, text: impl Into<String>) {
        self.toast(Level::Warn, text);
    }

    /// Errors said of what has since left the screen go with it.
    pub fn dismiss_errors(&mut self) {
        self.toasts.dismiss_errors();
    }

    /// Like `notify`, as an error: it stays until dismissed (a click, or
    /// opening the menu).
    pub fn error(&mut self, text: impl Into<String>) {
        self.toast(Level::Error, text);
    }

    fn toast(&mut self, level: Level, text: impl Into<String>) {
        let text = text.into();
        // The log has every notice, as the screen shows it only briefly.
        println!("notice        {text}");
        self.toasts.push(level, text);
    }

    #[cfg(test)]
    pub fn notice_texts(&self) -> Vec<&str> {
        self.toasts.texts()
    }

    /// True while there's something to draw.
    pub fn visible(&self) -> bool {
        self.open || self.toasts.active()
    }

    /// The notices, if any are showing.
    pub fn notices(&mut self, ctx: &egui::Context) {
        self.toasts.show(ctx);
    }

    /// `notices` for photo mode: at the top middle, the dock having the
    /// bottom.
    pub fn photo_notices(&mut self, ctx: &egui::Context) {
        let s = theme::scale(ctx);
        self.toasts.show_at(ctx, egui::Align2::CENTER_TOP, [0.0, 20.0 * s]);
    }

    /// Note where this frame's input came from: `navs` (the pad's) turn the
    /// pad's focus and hints on, `keys` (the keyboard's navigation keys)
    /// the focus alone, the pointer or other keys both off.
    fn note_input(&mut self, ctx: &egui::Context, navs: &[Nav], keys: &[Nav]) {
        let other = crate::focus::pointer_or_other_key(ctx);
        if !navs.is_empty() {
            (self.pad_used, self.keys_used) = (true, false);
        } else if !keys.is_empty() {
            (self.pad_used, self.keys_used) = (false, true);
        } else if other {
            (self.pad_used, self.keys_used) = (false, false);
        }
    }

    /// [`Menu::ui_with`] without the player's devices.
    #[cfg(test)]
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        settings: &mut GameSettings,
        prefs: Prefs,
        view: &View,
        bindings: Option<&mut Bindings>,
        navs: &[Nav],
    ) -> Vec<Action> {
        self.ui_with(ctx, settings, prefs, view, bindings, None, navs)
    }

    /// Draw the menu (when open) and the notices; `navs` are the pad's
    /// this frame, `joy` the player's devices, which the settings screen's
    /// Controls works on.
    #[allow(clippy::too_many_arguments)]
    pub fn ui_with(
        &mut self,
        ctx: &egui::Context,
        settings: &mut GameSettings,
        prefs: Prefs,
        view: &View,
        bindings: Option<&mut Bindings>,
        joy: Option<&mut crate::joy::Joy>,
        navs: &[Nav],
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        let was_open = self.was_open;
        if self.open && !was_open {
            self.toasts.dismiss_errors();
        }
        self.was_open = self.open;
        if self.toasts_high && view.playing.is_none() {
            // Over Channels: off the hint bar, the title and the chosen game's line.
            let s = theme::scale(ctx);
            self.toasts.show_at(ctx, egui::Align2::LEFT_TOP, [24.0 * s, 130.0 * s]);
        } else {
            self.notices(ctx);
        }
        if !self.checking() {
            crate::inputcheck::with(|l| l.on = false);
        }
        if !self.open {
            self.page = Page::Pause;
            self.reset_picture();
            self.report = report::State::default();
            self.direct = false;
            self.close_asked = false;
            self.from_pages = false;
            // (The launcher's Settings stay the launcher's to close.)
            if std::mem::take(&mut self.over_game) {
                self.system = false;
            }
            self.pages.hide();
            return actions;
        }
        self.picture.wipe_rect = None;
        // The Esc panel and the settings screen read their own keys and
        // presses (`Pages::feed`).
        if matches!(self.page, Page::Pause | Page::Pages) {
            // Start resumes from any of the panel's pages.
            if self.page == Page::Pause && view.playing.is_some() && navs.contains(&Nav::Start) {
                actions.push(Action::Resume);
                return actions;
            }
            if self.page == Page::Pause {
                self.pages.show_panel(!was_open, self.pad_used);
            }
            self.pages.waiting = self.waiting;
            let mut prefs = prefs;
            let devices = joy.map(|joy| crate::pages::Devices { joy, bindings });
            match self.pages.show(ctx, settings, &mut prefs, view, devices, &mut actions, &mut self.picture) {
                // (Settings opened from the pause menu goes back to it.)
                Some(Leave::Back) if std::mem::take(&mut self.over_game) => {
                    self.system = false;
                    self.back_to_pause();
                }
                Some(Leave::Back) if self.direct || self.system => actions.push(Action::Resume),
                Some(Leave::Back) if self.page == Page::Pause => actions.push(Action::Resume),
                Some(Leave::Back) => self.back_to_pause(),
                Some(Leave::System) => {
                    (self.system, self.over_game) = (true, true);
                    self.go_to(Page::Pages);
                }
                Some(Leave::Report) => self.go_to(Page::Report),
                Some(Leave::Settings) => {
                    self.go_to(Page::Pages);
                    if self.waiting.is_some_and(|n| n > 0) {
                        self.pages.open(crate::pages::Section::Controls, self.pad_used);
                    }
                }
                Some(Leave::To(page)) => {
                    self.go_to(page);
                    self.from_pages = true;
                }
                Some(Leave::Check) => {
                    self.open_check();
                    self.from_pages = true;
                }
                None => {}
            }
            return actions;
        }
        let keys = if !self.checking() { menu_keys(ctx) } else { Vec::new() };
        self.note_input(ctx, navs, &keys);
        let all: Vec<Nav> = navs.iter().chain(&keys).copied().collect();
        let navs = &all[..];
        // Start resumes from any page.
        if view.playing.is_some() && navs.contains(&Nav::Start) {
            actions.push(Action::Resume);
            return actions;
        }
        match self.page {
            Page::Report => self.report_page(ctx, settings, view, navs, &mut actions),
            Page::Pause | Page::Pages => {}
        }
        if std::mem::take(&mut self.close_asked) {
            actions.push(Action::Resume);
        }
        actions
    }

    /// Ask "Quit reModel?" over the launcher (B or Esc on its first page).
    pub fn ask_quit(&mut self) {
        self.page = Page::Pages;
        self.direct = true;
        self.pages.ask_quit(self.pad_used);
    }

    /// Open the menu (already `open`) on the settings screen: Back closes it.
    pub fn open_pages(&mut self) {
        self.page = Page::Pages;
        self.direct = true;
        self.pages.open(self.first_section(), self.pad_used);
    }

    /// Where the settings screen opens: on Controls if the player was just
    /// told of a device there.
    fn first_section(&self) -> crate::pages::Section {
        if self.pages.has_noticed() {
            return crate::pages::Section::Controls;
        }
        match self.system {
            true => Default::default(),
            false => self.pages.chapter(),
        }
    }

    /// The settings screen or the Esc panel is up: keys and presses are its
    /// own.
    pub fn on_pages(&self) -> bool {
        self.open && matches!(self.page, Page::Pause | Page::Pages)
    }

    /// It is asking whether to leave.
    pub fn quitting(&self) -> bool {
        self.pages.quitting()
    }

    /// The settings screen's Controls waits for an input to bind.
    pub fn pages_listen(&self) -> bool {
        self.on_pages() && self.pages.listens()
    }

    /// Controls has a controller being tried.
    pub fn pages_tries(&self) -> bool {
        self.on_pages() && self.pages.tries()
    }

    /// Controls waits for any gamepad, and keys still work the page.
    pub fn pages_asks_pads(&self) -> bool {
        self.on_pages() && self.pages.asks_pads()
    }

    /// The same as [`Menu::pages_listen`], for what a pad may give (not a key).
    pub fn pages_listen_pad(&self) -> bool {
        self.pages_listen() && self.pages.listens_to_pads()
    }

    /// The settings screen has every key (a field, a list, an armed action).
    pub fn holds_keys(&self) -> bool {
        self.on_pages() && self.pages.holds_keys()
    }

    /// The menu was opened or closed: the next frame it shows is an opening.
    pub fn closed(&mut self) {
        self.was_open = false;
    }

    /// Back from a page: to the pause menu, or out of the menu when it was
    /// opened straight onto the page.
    fn back_to_pause(&mut self) {
        if std::mem::take(&mut self.from_pages) {
            self.page = Page::Pages;
            return;
        }
        self.page = Page::Pause;
        if self.direct {
            self.close_asked = true;
        }
    }

    /// Go to `page` with its state fresh.
    fn go_to(&mut self, page: Page) {
        self.from_pages = false;
        self.page = page;
        if page == Page::Pages {
            // (Controls has a row of its own beside it.)
            let on = if self.system { self.pages.chosen() } else { self.pages.chapter() };
            self.pages.open(on, self.pad_used);
        }
        self.reset_picture();
        if page == Page::Report {
            self.report = report::State::default();
        }
    }

    /// The Picture page's state afresh; the Custom pictures made stay.
    fn reset_picture(&mut self) {
        let stash = std::mem::take(&mut self.picture.stash);
        self.picture = picture::State::default();
        self.picture.stash = stash;
    }

    /// The picture of the state just saved to `slot`, for the slots page.
    pub fn fresh_thumb(&mut self, game: &str, slot: u8, size: [usize; 2], rgba: Vec<u8>) {
        self.pages.fresh_thumb(game, slot, size, rgba);
    }
}

/// The side panel's width, and its header's and footer's heights, in
/// design points (720 high).
const PANEL_W: f32 = 380.0;
const HEADER_H: f32 = 84.0;
const FOOTER_H: f32 = 48.0;

/// The panel's rectangle and the regions in it, tiling it top to bottom:
/// header, body, extra (a page's own footer, `extra_h` design points, maybe
/// none) and the hint chips' footer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Regions {
    pub panel: Rect,
    pub header: Rect,
    pub body: Rect,
    pub extra: Rect,
    pub foot: Rect,
}

fn regions(screen: Rect, s: f32, extra_h: f32) -> Regions {
    let panel = Rect::from_min_max(
        pos2(screen.right() - (PANEL_W * s).min(screen.width()), screen.top()),
        screen.right_bottom(),
    );
    let y = |v: f32| (panel.top() + v).clamp(panel.top(), panel.bottom());
    let (header_b, foot_t) = (y(HEADER_H * s), y(panel.height() - FOOTER_H * s));
    let extra_t = y(foot_t - panel.top() - extra_h * s).max(header_b);
    let band = |top: f32, bottom: f32| Rect::from_x_y_ranges(panel.x_range(), top..=bottom);
    Regions {
        panel,
        header: band(panel.top(), header_b),
        body: band(header_b, extra_t),
        extra: band(extra_t, foot_t),
        foot: band(foot_t, panel.bottom()),
    }
}

/// What a page tells the panel.
pub(crate) struct PanelSpec<'a> {
    /// The game (small, above the heading).
    pub game: &'a str,
    pub heading: &'a str,
    /// A back arrow in the header.
    pub back: bool,
    /// Height of the page's own footer region (design points).
    pub extra_h: f32,
}

/// The side panel the menu pages are in, docked on the right edge over the
/// paused game: its shadow, edge, header and button hints; `content` fills
/// the rest (its regions) and returns whether the page was asked to go back.
/// True if it was, or the header's back arrow was clicked.
pub(crate) fn side_panel(
    ctx: &egui::Context,
    spec: &PanelSpec,
    hints: &[(Chip, &str)],
    content: impl FnOnce(&mut egui::Ui, &Regions) -> bool,
) -> bool {
    let s = theme::scale(ctx);
    let reg = regions(ctx.content_rect(), s, spec.extra_h);
    let mut back = false;
    egui::Area::new(egui::Id::unique("remodel-menu-panel"))
        .order(egui::Order::Middle)
        .fixed_pos(reg.panel.min)
        .constrain(false)
        .fade_in(false)
        .show(ctx, |ui| {
            // The panel takes the pointer, so the game's picture behind it
            // doesn't.
            ui.allocate_rect(reg.panel, Sense::click_and_drag());
            let p = ui.painter().clone();
            p.add(
                egui::Shadow { offset: [-10, 0], blur: 60, spread: 0, color: Color32::from_black_alpha(140) }
                    .as_shape(reg.panel, 0.0),
            );
            p.rect_filled(reg.panel, 0.0, theme::PANEL_FILL);
            p.vline(reg.panel.left(), reg.panel.y_range(), Stroke::new(1.0, theme::PANEL_EDGE));
            let rule = Stroke::new(1.0, Color32::from_white_alpha(20));
            p.hline(reg.header.x_range(), reg.header.bottom(), rule);
            p.hline(reg.foot.x_range(), reg.foot.top(), rule);
            // The header: the game, then the page's heading.
            let x = reg.header.left() + 26.0 * s;
            p.text(
                pos2(x, reg.header.top() + 20.0 * s),
                Align2::LEFT_TOP,
                spec.game.to_uppercase(),
                FontId::new(13.0 * s, theme::semibold()),
                theme::CYAN_LIGHT,
            );
            // (Room up to the Back button.)
            theme::panel_heading(
                &p,
                pos2(x, reg.header.top() + 40.0 * s),
                spec.heading,
                reg.header.right() - x - 70.0 * s,
                s,
            );
            if spec.back {
                let r = Rect::from_center_size(
                    pos2(reg.header.right() - 26.0 * s - 16.0 * s, reg.header.top() + 30.0 * s),
                    vec2(32.0 * s, 32.0 * s),
                );
                let resp = ui.interact(r, egui::Id::unique("remodel-menu-back"), Sense::click());
                let fill = if resp.hovered() { Color32::from_white_alpha(36) } else { theme::RAISED };
                p.rect_filled(r, theme::ROW_RADIUS * s, fill);
                p.text(
                    r.center() - vec2(1.0, 2.0 * s),
                    Align2::CENTER_CENTER,
                    "‹",
                    FontId::new(22.0 * s, theme::bold()),
                    theme::TEXT,
                );
                back |= resp.clicked();
            }
            back |= content(ui, &reg);
            let chips = Rect::from_min_size(
                pos2(reg.foot.left() + 26.0 * s, reg.foot.top() + 12.0 * s),
                vec2(reg.foot.width() - 52.0 * s, 24.0 * s),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(chips), |ui| theme::chips(ui, hints));
        });
    back
}

/// A footer button in `rect`: `fill` None is an outline. Clicked, or
/// activated from the pad. Disabled, it can't be focused.
fn pill(ui: &mut egui::Ui, focus: &mut Focus, rect: Rect, text: &str, fill: Option<Color32>, enabled: bool) -> bool {
    pill_sized(ui, focus, rect, text, fill, enabled, 16.0)
}

/// `pill` with its text `size` design points.
fn pill_sized(
    ui: &mut egui::Ui,
    focus: &mut Focus,
    rect: Rect,
    text: &str,
    fill: Option<Color32>,
    enabled: bool,
    size: f32,
) -> bool {
    let s = theme::scale(ui.ctx());
    let id = ui.make_persistent_id(("pill", text));
    ui.add_enabled_ui(enabled, |ui| {
        let r = ui.interact(rect, id, Sense::click());
        let hover = r.hovered() && enabled;
        let p = ui.painter();
        let radius = theme::ROW_RADIUS * s;
        let dim = if enabled { 1.0 } else { 0.4 };
        match fill {
            Some(f) => {
                let f = if hover { f.gamma_multiply(1.15) } else { f };
                p.rect_filled(rect, radius, f.gamma_multiply(dim));
            }
            None => {
                if hover {
                    p.rect_filled(rect, radius, Color32::from_white_alpha(18));
                }
                p.rect_stroke(rect, radius, Stroke::new(1.0, Color32::from_white_alpha(51)), egui::StrokeKind::Inside);
            }
        }
        let ink = if enabled { theme::TEXT } else { theme::TEXT_DIM };
        p.text(rect.center(), Align2::CENTER_CENTER, text, FontId::new(size * s, theme::bold()), ink);
        if focus.is_on(id) {
            theme::focus_ring(p, rect, s, theme::ROW_RADIUS);
        }
        focus.register(ui, &r)
    })
    .inner
}

/// A slot's card: its thumbnail (or "Empty"), name, when and by what. The
/// selected one has a cyan border and a faint fill. Clicked, or activated
/// from the pad.
pub(crate) fn slot_card(
    ui: &mut egui::Ui,
    focus: &mut Focus,
    id: egui::Id,
    name: &str,
    selected: bool,
    info: Option<&SlotInfo>,
    thumb: Option<&egui::TextureHandle>,
) -> bool {
    let s = theme::scale(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 88.0 * s), Sense::hover());
    let r = ui.interact(rect, id, Sense::click());
    let radius = theme::ROW_RADIUS * s;
    let p = ui.painter().clone();
    if selected {
        p.rect_filled(rect, radius, Color32::from_rgba_unmultiplied(34, 229, 255, 26));
        p.rect_stroke(rect, radius, Stroke::new(2.0 * s, theme::CYAN), egui::StrokeKind::Inside);
    } else {
        let white = if r.hovered() { 14 } else { 8 };
        p.rect_filled(rect, radius, Color32::from_white_alpha(white));
    }
    let pic = Rect::from_min_size(rect.min + vec2(8.0 * s, 8.0 * s), vec2(96.0 * s, 72.0 * s));
    match thumb {
        Some(tex) => egui::Image::from_texture((tex.id(), pic.size())).corner_radius(4.0 * s).paint_at(ui, pic),
        None => {
            p.rect_filled(pic, 4.0 * s, Color32::from_rgb(20, 27, 44));
            let text = if info.is_some() { "No preview" } else { "Empty" };
            p.text(
                pic.center(),
                Align2::CENTER_CENTER,
                text,
                FontId::new(14.0 * s, FontFamily::Proportional),
                Color32::from_rgb(109, 122, 148),
            );
        }
    }
    let x = pic.right() + 14.0 * s;
    let wrap = (rect.right() - 10.0 * s - x).max(40.0);
    let mut y = rect.top() + 10.0 * s;
    let name_font = FontId::new(17.0 * s, theme::bold());
    let name_w = p.layout_no_wrap(name.to_string(), name_font.clone(), theme::TEXT).size().x;
    p.text(pos2(x, y), Align2::LEFT_TOP, name, name_font, theme::TEXT);
    // A state made with a cheat on: a tag after the name.
    if info.is_some_and(|i| !i.cheats.is_empty()) {
        let font = FontId::new(11.0 * s, theme::bold());
        let galley = p.layout_no_wrap("CHEATS".into(), font, theme::YELLOW);
        let tag =
            Rect::from_min_size(pos2(x + name_w + 10.0 * s, y + 3.0 * s), galley.size() + vec2(12.0 * s, 4.0 * s));
        p.rect_filled(tag, 4.0 * s, Color32::from_rgba_unmultiplied(255, 210, 63, 36));
        p.galley(tag.min + vec2(6.0 * s, 2.0 * s), galley, theme::YELLOW);
    }
    y += 23.0 * s;
    if let Some(info) = info {
        for (text, size, colour) in
            [(saves::when_line(info), 14.0, theme::TEXT_2), (saves::meta(info), 14.0, theme::TEXT_DIM)]
        {
            let galley = p.layout(text, FontId::new(size * s, FontFamily::Proportional), colour, wrap);
            let h = galley.size().y;
            p.galley(pos2(x, y), galley, colour);
            y += h + 3.0 * s;
        }
    }
    if focus.is_on(id) {
        theme::focus_ring(&p, rect, s, theme::ROW_RADIUS);
    }
    focus.register(ui, &r)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pause menu's Sound line names the level the Sound page has:
    /// Volume for a game with one, Music where there is a music board.
    #[test]
    fn the_sound_summary_names_the_games_level() {
        let s = GameSettings { sfx_db: 8.0, music_db: -8.0, ..GameSettings::default() };
        let line = |id| summary(&s, romset::games::playable(id)).1;
        assert_eq!(line("daytona"), "Volume +8 dB");
        assert_eq!(line("topskatr"), "Music -8 dB");
        assert_eq!(summary(&s, None).1, "Music -8 dB");
    }

    #[test]
    fn a_relief_off_the_list_is_a_custom_choice() {
        assert_eq!(custom_relief(gpu::Relief::default()), None);
        assert_eq!(custom_relief(gpu::Relief::Faithful), None);
        let r = gpu::Relief::parse("1.5").unwrap();
        assert_eq!(custom_relief(r).as_deref(), Some("custom (1.5)"));
    }

    /// The render resolution rows' choices for a picture's height, the
    /// shares of the screen and then the board's multiples, each largest
    /// first; the multiples only while smaller than the picture; with
    /// temporal smoothing none under half.
    #[test]
    fn render_resolution_choices() {
        use gpu::RenderRes::{Board, Percent, Screen};
        use picture::render_choices;
        let shares = [Screen, Percent(75), Percent(67), Percent(50)];
        let with =
            |boards: &[usize]| shares.into_iter().chain(boards.iter().map(|k| Board(*k as _))).collect::<Vec<_>>();
        assert_eq!(render_choices(1080, false), with(&[2, 1]));
        assert_eq!(render_choices(720, false), with(&[1]));
        assert_eq!(render_choices(2160, false), with(&[5, 4, 3, 2, 1]));
        // A picture of exactly the board's lines has no multiple.
        assert_eq!(render_choices(384, false), with(&[]));
        // Temporal: nothing under 50%.
        assert_eq!(render_choices(1080, true), with(&[2]));
        assert_eq!(render_choices(720, true), with(&[1]));
        assert_eq!(render_choices(2160, true), with(&[5, 4, 3]));
    }

    /// The row's value names the choice; the help gives its real size and
    /// what it does.
    #[test]
    fn render_resolution_labels_and_help() {
        use gpu::RenderRes::{Board, Percent, Screen};
        use picture::{render_help, render_label};
        let at = Some((1920, 1080));
        assert_eq!(render_label(Screen), "Screen's");
        assert_eq!(render_label(Percent(67)), "67%");
        assert_eq!(render_label(Board(1)), "Board ×1");
        let help = |r, t| render_help(r, at, t);
        assert_eq!(
            help(Screen, false),
            (
                "Draws the 3D with your screen's own pixels, 1920×1080. Lower is easier on the GPU.".to_string(),
                "For mini PCs and older graphics cards."
            )
        );
        assert_eq!(
            help(Percent(67), false),
            (
                "Draws the 3D at 1280×720, then scales it up smoothly to your 1920×1080 screen. The HUD and text stay sharp."
                    .to_string(),
                "Easier on the GPU."
            )
        );
        assert_eq!(
            help(Board(1), false),
            (
                "Draws the 3D at 683×384, the board's 384 lines, then scales it up to your 1920×1080 screen with \
                 square, sharp pixels. The HUD and text stay sharp."
                    .to_string(),
                "The original look."
            )
        );
        assert_eq!(
            help(Percent(67), true).0,
            "Draws the 3D at 1280×720 and temporal smoothing scales it up to your 1920×1080 screen. The HUD and text stay sharp."
        );
    }

    /// The menu over a game, headless, a frame at a time.
    struct Rig {
        ctx: egui::Context,
        menu: Menu,
        s: GameSettings,
        b: Bindings,
        game: &'static romset::Game,
        actions: Vec<Action>,
        fullscreen: bool,
        overlay: crate::overlay::Setting,
        vrr: bool,
        /// A game's scope (rows tagged System or the game's own), or None.
        inherit: Option<Inherit>,
        dropped: bool,
        size: egui::Vec2,
        /// The text drawn in the last frame.
        texts: Vec<String>,
        /// The texts of the last frame that end in "…" for want of room.
        cut: Vec<String>,
        /// A network game's menu (the game runs on under it).
        running: bool,
        /// A same-screen link game's machine count.
        link: Option<usize>,
        /// Started with `--game`, the launcher not yet shown.
        kept: bool,
        /// The game's cheats as the menu is shown them.
        cheats: Vec<CheatRow>,
        no_picture: bool,
        /// Nothing has been quick saved.
        no_quick: bool,
        /// The menu is over the launcher: no game on screen.
        over_launcher: bool,
        /// What the Steering and rumble page's rumble rows are told.
        rumble: RumbleView,
        /// What the pad reads.
        pad: crate::controls::PadLive,
        /// The game's look (the comic look's file), or None.
        look: Option<model2::look::Look>,
        /// The Picture page's Bezel rows: built-in art, the player's frames.
        has_bezel: bool,
        bezel_files: Vec<String>,
        /// The frame drawn, and whether its lookup is still running.
        frame_name: Option<String>,
        frame_loading: bool,
        /// A frame is in use (the Side fill row), and its sidecar's fill and wings.
        has_frame: bool,
        fill_hint: Option<crate::bezel_frame::Fill>,
        has_wings: bool,
        shape: ShapeFacts,
        /// The surface cannot be copied from (the lighting is unavailable).
        no_surface_copy: bool,
    }

    impl Rig {
        /// A `View` of the game (for a test that draws the menu itself).
        fn view_for_test(&self) -> View<'static> {
            View {
                playing: Some(self.game.title),
                game: Some(self.game),
                saves: &[],
                max_anisotropy: 16,
                temporal_supported: true,
                has_bezel: false,
                bezel_files: &[],
                frame_name: None,
                frame_loading: false,
                light_hint: None,
                no_surface_copy: false,
                has_frame: false,
                fill_hint: None,
                has_wings: false,
                shape: Default::default(),
                inherit: None,
                system: None,
                menu_sounds: true,
                run_ahead_dropped: false,
                run_ahead_room: None,
                pack: None,
                materials: None,
                look: None,
                pad: Default::default(),
                link: None,
                running: false,
                kept: false,
                rumble: Default::default(),
                cheats: &[],
                picture: None,
                keeps: Keeps { all_games: Preset::Sharp },
            }
        }
    }

    impl Rig {
        fn new(id: &str) -> Rig {
            let game = romset::games::playable(id).unwrap();
            let mut rig = Rig {
                ctx: egui::Context::default(),
                menu: Menu { open: true, ..Default::default() },
                s: GameSettings::default(),
                b: Bindings::defaults(&game.controls),
                game,
                actions: Vec::new(),
                fullscreen: false,
                overlay: Default::default(),
                vrr: false,
                inherit: None,
                dropped: false,
                size: egui::vec2(1920.0, 1080.0),
                texts: Vec::new(),
                cut: Vec::new(),
                running: false,
                link: None,
                kept: false,
                rumble: Default::default(),
                pad: Default::default(),
                cheats: Vec::new(),
                no_picture: false,
                no_quick: false,
                over_launcher: false,
                look: None,
                has_bezel: false,
                bezel_files: Vec::new(),
                frame_name: None,
                frame_loading: false,
                has_frame: false,
                fill_hint: None,
                has_wings: false,
                shape: Default::default(),
                no_surface_copy: false,
            };
            // One frame to lay it out.
            rig.frame(&[], Vec::new());
            rig
        }

        /// A rig whose game shows its table's cheats (the other rigs show none,
        /// so the pause menu's rows stay where the tests of the rest count them).
        fn with_cheats(id: &str) -> Rig {
            let mut rig = Rig::new(id);
            rig.cheats = romset::pokes::cheats(rig.game)
                .into_iter()
                .map(|p| CheatRow { label: p.cheat.clone().unwrap_or_default(), on: false })
                .collect();
            assert!(!rig.cheats.is_empty(), "{id} has cheats");
            rig.frame(&[], Vec::new());
            rig
        }

        fn frame(&mut self, navs: &[Nav], events: Vec<egui::Event>) {
            let saved = SlotInfo {
                time: {
                    static AT: std::sync::OnceLock<std::time::SystemTime> = std::sync::OnceLock::new();
                    *AT.get_or_init(std::time::SystemTime::now)
                },
                made_by: Some("v0.9.0".into()),
                loads: true,
                thumb: None,
                cheats: Vec::new(),
            };
            let saves = [(!self.no_quick).then_some(saved), None, None, None, None];
            let system = self.menu.system.then(crate::menu::SystemView::default);
            let view = View {
                playing: (!self.over_launcher).then_some(self.game.title),
                game: Some(self.game),
                saves: &saves,
                max_anisotropy: 16,
                temporal_supported: true,
                has_bezel: self.has_bezel,
                bezel_files: &self.bezel_files,
                frame_name: self.frame_name.as_deref(),
                frame_loading: self.frame_loading,
                light_hint: None,
                no_surface_copy: self.no_surface_copy,
                has_frame: self.has_frame,
                fill_hint: self.fill_hint,
                has_wings: self.has_wings,
                shape: self.shape,
                inherit: self.inherit.as_ref().filter(|_| system.is_none()),
                system: system.as_ref(),
                menu_sounds: true,
                run_ahead_dropped: self.dropped,
                run_ahead_room: None,
                pack: None,
                materials: None,
                look: self.look.as_ref(),
                pad: self.pad,
                link: self.link,
                running: self.running,
                kept: self.kept,
                rumble: self.rumble.clone(),
                cheats: &self.cheats,
                picture: (!self.no_picture).then_some([0.0, 0.0, self.size.x, self.size.y]),
                keeps: Keeps { all_games: Preset::Sharp },
            };
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
                events,
                ..Default::default()
            };
            let Rig { menu, s, b, actions, fullscreen, overlay, vrr, .. } = self;
            // (As the player feeds the pad's presses.)
            if menu.on_pages() || menu.open && menu.page == Page::Pause {
                menu.pages.feed(&navs.iter().map(|&n| (n, false)).collect::<Vec<_>>());
            }
            let mut out = self.ctx.run_ui(input, |ui| {
                let prefs = Prefs { fullscreen, overlay: Some(overlay), vrr: Some(vrr) };
                actions.extend(menu.ui(ui.ctx(), s, prefs, &view, Some(&mut *b), navs));
            });
            out.textures_delta.clear();
            self.cut = crate::kit::cut_texts(&out.shapes);
            self.texts = out
                .shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(t) => Some(t.galley.text().to_string()),
                    _ => None,
                })
                .collect();
        }

        /// Whether the last frame drew text containing `needle`.
        fn shows(&self, needle: &str) -> bool {
            self.texts.iter().any(|t| t.contains(needle))
        }

        /// A frame for each entry, the pad's `Nav`s that frame.
        fn run(&mut self, frames: &[&[Nav]]) -> &mut Rig {
            for navs in frames {
                self.frame(navs, Vec::new());
            }
            self
        }

        /// `n` presses of `nav`, a frame each.
        fn press(&mut self, n: usize, nav: Nav) -> &mut Rig {
            for _ in 0..n {
                self.frame(&[nav], Vec::new());
            }
            self
        }

        fn names(&self) -> Vec<&'static str> {
            names(&self.actions)
        }

        /// The row of the panel or the settings with the focus.
        fn on(&self) -> &str {
            self.menu.pages.focused_id().unwrap_or("")
        }

        /// Down to the row `id` (the lists wrap).
        fn go(&mut self, id: &str) -> &mut Rig {
            for _ in 0..30 {
                if self.on() == id {
                    return self;
                }
                self.run(&[&[Nav::Down], &[]]);
            }
            panic!("no row {id}: {:?}", self.texts);
        }

        /// Press A on the panel's row `id`, and let the frames settle.
        fn take(&mut self, id: &str) -> &mut Rig {
            self.go(id).run(&[&[Nav::Accept], &[], &[]]);
            self
        }

        fn key(&mut self, key: egui::Key) -> &mut Rig {
            let events = [true, false].map(|pressed| egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Default::default(),
            });
            self.frame(&[], events.to_vec());
            self.frame(&[], Vec::new());
            self.frame(&[], Vec::new());
            self
        }

        /// A gamepad button, pressed and let go, as the player reads it.
        fn button(&mut self, b: gilrs::Button) -> &mut Rig {
            let now = std::time::Instant::now();
            let mut pad = crate::pad::PadNav::default();
            let nav = pad.event(crate::pad::Event::Pressed(b), now);
            let nav = nav.or_else(|| pad.event(crate::pad::Event::Released(b), now));
            self.run(&[&[nav.expect("a button the menu reads")], &[], &[]])
        }

        fn click_row(&mut self, id: &str) -> &mut Rig {
            let at = self.menu.pages.row_rect(id).unwrap_or_else(|| panic!("no row {id}")).center();
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            self.frame(&[], vec![egui::Event::PointerMoved(at)]);
            self.frame(&[], vec![button(true)]);
            self.frame(&[], vec![button(false)]);
            self.frame(&[], Vec::new());
            self
        }

        /// Report a problem, from the panel.
        fn open_report(&mut self) {
            self.run(&[&[]]).take("report");
        }
    }

    fn names(actions: &[Action]) -> Vec<&'static str> {
        actions
            .iter()
            .map(|a| match a {
                Action::Resume => "resume",
                Action::Save(_) => "save",
                Action::Load(_) => "load",
                Action::Games => "games",
                Action::Launcher(..) => "launcher",
                Action::Horizon(..) => "horizon",
                Action::Startup(..) => "startup",
                Action::MenuSounds(..) => "menu-sounds",
                Action::Motion(..) => "motion",
                Action::PreviousPlace => "previous-place",
                Action::ChooseFolder(..) => "choose-folder",
                Action::Reset => "reset",
                Action::Operator => "operator",
                Action::Factory => "factory",
                Action::Cabinet(..) => "cabinet",
                Action::Photo => "photo",
                Action::Players => "players",
                Action::Cheat(_) => "cheat",
                Action::Bindings => "bindings",
                Action::TestRumble(_) => "test-rumble",
                Action::Quit => "quit",
            })
            .collect()
    }

    /// The panel's rows, top to bottom, and what each does: by pad, by key
    /// and by a click.
    #[test]
    fn every_esc_entry_by_pad_keys_and_mouse() {
        use crate::pages::Panel;
        let rows = [
            "resume",
            "qsave",
            "qload",
            "slots",
            "photo",
            "picture",
            "sfx_db",
            "settings",
            "reset",
            "games",
            "remodel-settings",
            "report",
            "quit",
        ];
        let mut r = Rig::with_cheats("topskatr");
        r.run(&[&[]]);
        assert_eq!(r.on(), "resume", "the menu opens on Resume");
        for id in &rows[1..] {
            r.run(&[&[Nav::Down], &[]]);
            assert_eq!(&r.on(), id);
        }
        r.run(&[&[Nav::Down], &[]]);
        assert_eq!(r.on(), "resume", "and round");
        for (id, action) in
            [("resume", "resume"), ("qsave", "save"), ("qload", "load"), ("photo", "photo"), ("games", "games")]
        {
            let mut by_pad = Rig::with_cheats("topskatr");
            by_pad.run(&[&[]]).take(id);
            assert_eq!(by_pad.names(), [action], "{id} by pad");
            let mut by_key = Rig::with_cheats("topskatr");
            by_key.run(&[&[]]).go(id).key(egui::Key::Enter);
            assert_eq!(by_key.names(), [action], "{id} by key");
            let mut by_mouse = Rig::with_cheats("topskatr");
            by_mouse.run(&[&[]]).click_row(id);
            assert_eq!(by_mouse.names(), [action], "{id} by a click");
        }
        for (id, panel) in [("slots", Panel::Slots)] {
            for how in 0..3 {
                let mut r = Rig::with_cheats("topskatr");
                r.run(&[&[]]);
                match how {
                    0 => r.take(id),
                    1 => r.go(id).key(egui::Key::Enter),
                    _ => r.click_row(id),
                };
                assert_eq!(r.menu.pages.panel(), Some(panel), "{id}");
                // And back to where it was.
                match how {
                    0 => r.run(&[&[Nav::Back], &[], &[]]),
                    _ => r.key(egui::Key::Escape),
                };
                assert_eq!((r.menu.pages.panel(), r.on()), (Some(Panel::Esc), id));
                assert!(r.actions.is_empty());
            }
        }
        for how in 0..3 {
            let mut r = Rig::new("topskatr");
            r.run(&[&[]]);
            match how {
                0 => r.take("settings"),
                1 => r.go("settings").key(egui::Key::Enter),
                _ => r.click_row("settings"),
            };
            assert_eq!(r.menu.page, Page::Pages);
            match how {
                0 => r.run(&[&[Nav::Back], &[], &[]]),
                _ => r.key(egui::Key::Escape),
            };
            assert_eq!((r.menu.page, r.on()), (Page::Pause, "settings"), "back on the row");
        }
        // Back, Start and Esc all resume.
        for nav in [Nav::Back, Nav::Start, Nav::View] {
            let mut r = Rig::new("topskatr");
            r.run(&[&[], &[nav]]);
            assert_eq!(r.names(), ["resume"], "{nav:?}");
        }
        let mut r = Rig::new("topskatr");
        r.run(&[&[]]).key(egui::Key::Escape);
        assert_eq!(r.names(), ["resume"]);
    }

    /// Picture opens the dock on the style; Volume is the settings' own row,
    /// changed where it stands.
    #[test]
    fn the_panels_picture_and_volume_change_the_settings() {
        let mut r = Rig::new("topskatr");
        r.run(&[&[]]).take("picture");
        assert_eq!(r.on(), "preset", "{:?}", r.texts);
        let was = r.s.preset;
        r.run(&[&[Nav::Up], &[], &[]]);
        assert_ne!(r.s.preset, was);
        r.run(&[&[Nav::Back], &[], &[]]);
        assert_eq!(r.on(), "picture");
        r.go("sfx_db");
        let was = r.s.sfx_db;
        r.run(&[&[Nav::Right], &[]]);
        assert_eq!(r.s.sfx_db, was + 1.0);
        assert!(r.shows("Effects"), "a game with a music board: {:?}", r.texts);
        // Kept, as the player keeps them, for this game and no other.
        let mut kept = crate::settings::Settings::for_test();
        kept.edit("topskatr", &r.s);
        let mine = kept.resolve("topskatr").0;
        assert_eq!((mine.preset, mine.sfx_db), (r.s.preset, was + 1.0));
        let other = kept.resolve("daytona").0;
        assert_eq!((other.preset, other.sfx_db), (GameSettings::default().preset, was));
        let mut r = Rig::new("daytona");
        r.run(&[&[]]);
        assert!(r.shows("Effects") || r.shows("Volume"), "{:?}", r.texts);
    }

    /// A game with two seats has Players on Controls' This device, and search
    /// finds it; a game of one has none.
    #[test]
    fn players_has_a_row_for_a_game_with_seats() {
        use crate::pages::Section;
        for (id, seats) in [("vf2", true), ("topskatr", false)] {
            let mut r = Rig::new(id);
            r.run(&[&[]]).take("settings");
            r.menu.pages.open(Section::Players, true);
            r.run(&[&[], &[]]);
            assert_eq!(r.shows("Players"), seats, "{id}: {:?}", r.texts);
            if seats {
                r.take("players");
                assert_eq!(r.names(), ["players"]);
            }
            let mut r = Rig::new(id);
            r.run(&[&[]]).take("settings").key(egui::Key::Slash);
            r.frame(&[], vec![egui::Event::Text("players".into())]);
            r.run(&[&[], &[]]);
            assert_eq!(r.shows("Nothing found."), !seats, "{id}: {:?}", r.texts);
        }
    }

    /// Stepping the dock's style does not lose a Custom picture: stepping
    /// back brings it, also after the menu was closed.
    #[test]
    fn a_custom_picture_survives_the_menu_closing() {
        let mut r = Rig::new("topskatr");
        r.s.preset = Preset::Custom;
        (r.s.aa, r.s.bloom, r.s.depth) = (8, 50, true);
        r.run(&[&[]]).take("picture").run(&[&[Nav::Down], &[], &[]]);
        assert_ne!(r.s.preset, Preset::Custom);
        r.menu.open = false;
        r.run(&[&[]]);
        r.menu.open = true;
        r.run(&[&[]]).take("picture");
        r.run(&[&[Nav::Up], &[], &[]]);
        assert_eq!((r.s.preset, r.s.aa, r.s.bloom, r.s.depth), (Preset::Custom, 8, 50, true));
    }

    /// The settings screen's row `id` of `section`.
    fn at_row(section: crate::pages::Section, id: &str) -> Rig {
        let mut r = Rig::new("daytona");
        r.run(&[&[]]).take("settings");
        r.menu.pages.open(section, true);
        r.run(&[&[], &[]]).go(id);
        r
    }

    /// [`at_row`] in Settings, opened from the pause menu.
    fn at_system_row(section: crate::pages::Section, id: &str) -> Rig {
        let mut r = Rig::new("daytona");
        r.run(&[&[]]).take("remodel-settings");
        r.menu.pages.open(section, true);
        r.run(&[&[], &[]]).go(id);
        r
    }

    /// The Picture page's first row and the Esc panel's Picture are the ways
    /// in; B returns to them. Y on a settings row is no way in.
    #[test]
    fn the_dock_is_opened_from_one_row_and_returns_to_it() {
        use crate::pages::Section;
        let mut r = at_row(Section::Picture, "light");
        r.key(egui::Key::T).run(&[&[Nav::Continue], &[], &[]]);
        assert!(!r.shows("Rendering"), "{:?}", r.texts);
        let mut r = at_row(Section::Picture, "tune-over");
        r.run(&[&[Nav::Accept], &[], &[]]);
        assert!(r.shows("Rendering"), "{:?}", r.texts);
        assert_eq!(r.on(), "preset");
        r.run(&[&[Nav::Back], &[], &[]]);
        assert_eq!((r.menu.page, r.on()), (Page::Pages, "tune-over"));
        let mut r = Rig::new("daytona");
        r.run(&[&[]]).take("picture");
        assert_eq!(r.on(), "preset");
        r.run(&[&[Nav::Back], &[], &[]]);
        assert_eq!((r.menu.page, r.on()), (Page::Pause, "picture"));
        // The cell left is the cell come back to.
        r.run(&[&[Nav::Accept], &[], &[]]).run(&[&[Nav::Right], &[], &[]]);
        assert_eq!(r.on(), "shader");
        r.run(&[&[Nav::Back], &[], &[]]).run(&[&[Nav::Accept], &[], &[]]);
        assert_eq!(r.on(), "shader");
        // The menu closed with the dock up: it opens on the panel again.
        r.menu.open = false;
        r.run(&[&[]]);
        r.menu.open = true;
        r.run(&[&[], &[]]);
        assert!(r.shows("Resume") && !r.shows("Rendering"), "{:?}", r.texts);
        assert_eq!(r.on(), "resume");
        // Also when Start closed it, from the dock.
        r.take("picture").run(&[&[Nav::Start]]);
        assert!(r.names().contains(&"resume"), "{:?}", r.names());
        r.menu.open = false;
        r.run(&[&[]]);
        r.menu.open = true;
        r.run(&[&[], &[]]);
        assert_eq!(r.on(), "resume");
    }

    /// A Fine tuning row waiting on a dock setting leads to its cell, and B
    /// comes back to the row.
    #[test]
    fn a_waiting_fine_tuning_row_leads_to_the_cell_it_waits_on() {
        use crate::pages::Section;
        let mut r = at_system_row(Section::Picture, "fine");
        r.s.shading = gpu::Shading::Flat;
        r.run(&[&[Nav::Accept], &[], &[]]).go("crease");
        assert!(r.shows("Shading is Flat") && r.shows("Go to Shading"), "{:?}", r.texts);
        r.run(&[&[Nav::Accept], &[], &[]]);
        assert_eq!(r.on(), "shading", "{:?}", r.texts);
        r.run(&[&[Nav::Up], &[], &[]]);
        assert_ne!(r.s.shading, gpu::Shading::Flat);
        r.run(&[&[Nav::Back], &[], &[]]);
        assert_eq!((r.menu.page, r.on()), (Page::Pages, "crease"));
    }

    /// View takes the last value changed in the dock back.
    #[test]
    fn the_dock_takes_back_a_change() {
        let mut r = Rig::new("daytona");
        r.run(&[&[]]).take("picture").run(&[&[Nav::NextGroup], &[], &[]]);
        let was = (r.s.brightness, r.s.gamma);
        r.run(&[&[Nav::Up], &[], &[Nav::Right], &[], &[Nav::Up], &[], &[]]);
        assert!(r.s.brightness != was.0 && r.s.gamma != was.1);
        assert!(r.shows("Undo Gamma"), "{:?}", r.texts);
        r.run(&[&[Nav::View], &[], &[]]);
        assert_eq!(r.s.gamma, was.1, "{:?}", r.texts);
        assert_ne!(r.s.brightness, was.0, "one step only");
        assert!(!r.shows("Undo Gamma"), "{:?}", r.texts);
    }

    #[test]
    fn a_dock_cell_changes_its_setting_and_hides_with_t() {
        use gilrs::Button;
        let mut r = Rig::new("daytona");
        // Down the panel to Picture, A, RB to Light, up on Brightness.
        r.run(&[&[]]);
        for _ in 0..12 {
            if r.on() == "picture" {
                break;
            }
            r.button(Button::DPadDown);
        }
        r.button(Button::South).button(Button::RightTrigger).button(Button::DPadUp);
        assert_eq!(r.s.brightness, 1);
        r.key(egui::Key::ArrowDown);
        assert_eq!(r.s.brightness, 0);
        assert!(r.shows("Turn Black level down"), "the test strip: {:?}", r.texts);
        // T and Y hide the dock, and show it again.
        r.key(egui::Key::T);
        assert!(r.shows("Show the settings") && !r.shows("Shape"), "{:?}", r.texts);
        r.button(Button::North);
        assert!(r.shows("Shape"), "{:?}", r.texts);
    }

    /// The Look tab has its Picture style however the dock was opened.
    #[test]
    fn the_dock_from_fine_tuning_has_the_picture_style() {
        use crate::pages::Section;
        let mut r = at_system_row(Section::Picture, "fine");
        r.s.shading = gpu::Shading::Flat;
        r.button(gilrs::Button::South).go("crease");
        r.button(gilrs::Button::South);
        assert_eq!(r.on(), "shading", "{:?}", r.texts);
        for _ in 0..tune_tabs() {
            r.button(gilrs::Button::LeftTrigger);
        }
        assert!(r.shows("Picture style") && r.shows("Screen filter"), "{:?}", r.texts);
    }

    fn tune_tabs() -> usize {
        4
    }

    /// An arrow held on another cell moves the focus there first.
    #[test]
    fn holding_a_cells_arrow_focuses_it() {
        let mut r = Rig::new("daytona");
        r.run(&[&[]]).take("picture").button(gilrs::Button::RightTrigger);
        assert_eq!(r.on(), "brightness");
        let cell = r.menu.pages.row_rect("gamma").expect("the cell");
        let at = egui::pos2(cell.right() - 10.0, cell.top() + 12.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        r.frame(&[], vec![egui::Event::PointerMoved(at)]);
        r.frame(&[], vec![button(true)]);
        r.run(&[&[], &[]]);
        assert_eq!(r.on(), "gamma", "while it is held");
        r.frame(&[], vec![button(false)]);
        r.run(&[&[], &[]]);
        assert_eq!((r.on(), r.s.gamma), ("gamma", 105));
    }

    /// Compare, in the dock: a trigger turns it off and on, from any cell, and
    /// it ends with the dock.
    #[test]
    fn compare_in_the_dock_turns_off_and_on_with_a_trigger() {
        use crate::pages::Section;
        let mut r = at_row(Section::Picture, "tune-over");
        assert_eq!(r.menu.wipe_rect(), None);
        r.run(&[&[Nav::Accept], &[], &[], &[]]);
        r.run(&[&[Nav::NextFilter], &[], &[]]);
        assert!(r.shows("Compare: on") && r.menu.wipe_rect().is_some(), "{:?}", r.texts);
        r.run(&[&[Nav::Down], &[Nav::NextGroup], &[], &[]]);
        assert!(r.menu.wipe_rect().is_some(), "it stays across cells and tabs");
        r.run(&[&[Nav::NextFilter], &[], &[]]);
        assert_eq!(r.menu.wipe_rect(), None);
        r.run(&[&[Nav::PrevFilter], &[], &[]]);
        assert!(r.menu.wipe_rect().is_some());
        r.run(&[&[Nav::Back], &[], &[]]);
        assert_eq!((r.menu.wipe_rect(), r.on()), (None, "tune-over"));
    }

    /// A trigger held moves Compare's divider its own way, whether Compare
    /// was up or not.
    #[test]
    fn a_held_trigger_moves_the_divider() {
        let mut r = Rig::new("daytona");
        r.run(&[&[]]).take("picture");
        r.menu.pages.triggers = [false, true];
        r.run(&[&[Nav::NextFilter]]).run(&[&[][..]; 30]);
        let right = r.menu.wipe_rect().expect("Compare is on").2;
        r.menu.pages.triggers = [true, false];
        r.run(&[&[Nav::PrevFilter]]).run(&[&[][..]; 40]);
        let left = r.menu.wipe_rect().expect("and stays on").2;
        assert!(left < right, "{left} {right}");
        r.menu.pages.triggers = [false; 2];
        r.run(&[&[], &[]]);
        let rest = r.menu.wipe_rect().expect("still on").2;
        assert!(rest <= left, "{rest} {left}");
        r.run(&[&[][..]; 20]);
        assert_eq!(r.menu.wipe_rect().map(|w| w.2), Some(rest), "let go, it rests");
    }

    /// The dock by mouse, in a network game (which runs on under it, and is
    /// sent nothing), and nothing of it is left once the menu closes.
    #[test]
    fn the_dock_by_mouse_leaves_nothing_behind() {
        use crate::pages::Section;
        let mut r = Rig::new("daytona");
        r.running = true;
        r.run(&[&[]]).take("settings");
        r.menu.pages.open(Section::Picture, true);
        r.run(&[&[], &[]]).click_row("tune-over").run(&[&[], &[], &[]]);
        r.run(&[&[Nav::NextFilter], &[], &[]]);
        assert!(r.shows("Compare: on") && r.menu.wipe_rect().is_some(), "{:?}", r.texts);
        assert!(r.actions.is_empty(), "{:?}", r.names());
        r.menu.open = false;
        r.run(&[&[], &[]]);
        assert_eq!(r.menu.wipe_rect(), None);
        assert!(!r.shows("Compare") && !r.shows("Before:"), "{:?}", r.texts);
        r.menu.open = true;
        r.run(&[&[], &[]]);
        assert!(r.shows("Resume") && r.menu.wipe_rect().is_none(), "{:?}", r.texts);
    }

    /// Compare's divider is not moved by a click on the dock, between its
    /// cells.
    #[test]
    fn the_divider_stays_put_under_the_dock() {
        use crate::pages::Section;
        let mut r = at_row(Section::Picture, "tune-over");
        r.run(&[&[Nav::Accept], &[], &[], &[]]);
        r.run(&[&[Nav::NextFilter], &[], &[]]);
        let was = r.menu.wipe_rect().expect("the before picture");
        let dock = r.menu.picture.over.expect("the dock");
        let at = dock.min + egui::vec2(4.0, 4.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        r.frame(&[], vec![egui::Event::PointerMoved(at)]);
        r.frame(&[], vec![button(true)]);
        r.frame(&[], Vec::new());
        r.frame(&[], vec![button(false)]);
        r.run(&[&[]]);
        assert_eq!(r.menu.wipe_rect(), Some(was));
        // (On the picture it is.)
        let on = egui::pos2(100.0, 200.0);
        let press = |pressed| egui::Event::PointerButton {
            pos: on,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        r.frame(&[], vec![egui::Event::PointerMoved(on)]);
        r.frame(&[], vec![press(true)]);
        r.run(&[&[]]);
        r.frame(&[], vec![press(false)]);
        r.run(&[&[]]);
        assert_ne!(r.menu.wipe_rect(), Some(was), "dragged on the picture");
    }

    /// A game that ends takes the dock and Compare with it.
    #[test]
    fn a_game_ending_with_compare_on_leaves_no_dock() {
        use crate::pages::Section;
        let mut r = at_row(Section::Picture, "tune-over");
        r.run(&[&[Nav::Accept], &[], &[]]);
        r.run(&[&[Nav::NextFilter], &[], &[]]);
        assert!(r.menu.wipe_rect().is_some());
        r.no_picture = true;
        r.run(&[&[], &[]]);
        assert_eq!(r.menu.wipe_rect(), None);
        assert!(!r.shows("Compare: on") && !r.shows("Before:"), "{:?}", r.texts);
    }

    /// Screen's frame rows: what Auto stands for, and when a row is left out.
    #[test]
    fn the_frame_rows_name_what_auto_is() {
        use crate::pages::Section;
        let shown = |set: &dyn Fn(&mut Rig), row: &str| {
            let mut r = Rig::new("daytona");
            r.has_bezel = true;
            set(&mut r);
            r.run(&[&[]]).take("settings");
            r.menu.pages.open(Section::Picture, true);
            r.run(&[&[], &[]]).go(row).run(&[&[]]);
            r.texts.clone()
        };
        let has = |t: &[String], s: &str| t.iter().any(|x| x.contains(s));
        let files = |r: &mut Rig| r.bezel_files = vec!["daytona.png".into(), "daytona.webp".into()];
        // The frame drawn, not the first file of the list.
        let t = shown(
            &|r| {
                files(r);
                r.frame_name = Some("daytona.webp".into());
                r.has_frame = true;
            },
            "frame",
        );
        assert!(has(&t, "Auto: daytona.webp"), "{t:?}");
        // While the lookup runs, the first is the best guess.
        let t = shown(
            &|r| {
                files(r);
                r.frame_loading = true;
            },
            "frame",
        );
        assert!(has(&t, "Auto: daytona.png"), "{t:?}");
        // Done, with none usable or the frame hidden: the built-in strips.
        let t = shown(&files, "frame");
        assert!(has(&t, "Auto: side art") && !has(&t, "daytona.png"), "{t:?}");
        // With no game on screen: what the game would take.
        let t = shown(
            &|r| {
                files(r);
                r.has_bezel = true;
                r.over_launcher = true;
            },
            "frame",
        );
        assert!(has(&t, "Auto: daytona.png"), "{t:?}");
        let t = shown(&|_| {}, "lighting");
        assert!(has(&t, "Auto: Subtle"), "{t:?}");
        // No way to light it: no row.
        let t = shown(&|r| r.no_surface_copy = true, "frame");
        assert!(!has(&t, "Bezel lighting"), "{t:?}");
    }

    /// With no game's picture there is nothing to tune over.
    #[test]
    fn no_dock_without_a_picture() {
        use crate::pages::Section;
        let mut r = Rig::new("daytona");
        r.no_picture = true;
        r.run(&[&[]]).take("settings");
        r.menu.pages.open(Section::Picture, true);
        r.run(&[&[], &[]]).go("brightness");
        r.key(egui::Key::T).run(&[&[], &[]]);
        assert!(!r.shows("PICTURE · LIGHT") && !r.shows("Compare"), "{:?}", r.texts);
    }

    #[test]
    fn quick_load_with_nothing_saved_says_so_and_does_nothing() {
        let mut r = Rig::new("topskatr");
        r.no_quick = true;
        r.run(&[&[]]).go("qload");
        assert!(r.shows("None yet"), "{:?}", r.texts);
        r.run(&[&[Nav::Accept], &[], &[]]);
        assert!(r.actions.is_empty(), "{:?}", r.names());
    }

    /// Closed and opened again between two frames (photo mode, the menu
    /// button), the panel starts on Resume, or on the row it was asked for.
    #[test]
    fn an_opening_no_frame_saw_closed_still_starts_on_resume() {
        let mut r = Rig::new("topskatr");
        r.run(&[&[], &[Nav::Down], &[], &[Nav::Down], &[]]);
        assert_eq!(r.on(), "qload");
        r.menu.closed();
        r.menu.pages.hide();
        r.run(&[&[], &[]]);
        assert_eq!(r.on(), "resume");
        r.menu.closed();
        r.menu.pages.hide();
        r.menu.pages.return_to(crate::pages::PHOTO);
        r.run(&[&[], &[]]);
        assert_eq!(r.on(), "photo");
    }

    #[test]
    fn the_panel_names_keys_only_to_someone_using_them() {
        let mut r = Rig::new("topskatr");
        r.run(&[&[]]);
        assert!(r.shows("F5") && r.shows("F9"), "{:?}", r.texts);
        r.run(&[&[Nav::Down], &[], &[]]);
        assert!(!r.shows("F5") && !r.shows("F9"), "{:?}", r.texts);
    }

    #[test]
    fn the_save_slots_page_loads_and_saves_from_a_list() {
        // The quick slot is saved: its list starts on Load.
        let mut r = Rig::new("topskatr");
        r.run(&[&[]]).take("slots");
        assert!(r.shows("Save slots") && r.shows("Quick save") && r.shows("Slot 4"), "{:?}", r.texts);
        r.run(&[&[Nav::Accept], &[], &[]]);
        assert!(r.shows("Load") && r.shows("Save over this slot"), "{:?}", r.texts);
        r.run(&[&[Nav::Accept], &[]]);
        assert!(matches!(&r.actions[..], [Action::Load(0)]), "{:?}", r.names());
        // Slot 1 is empty: A saves there at once, with no list of one line.
        let mut r = Rig::new("topskatr");
        r.run(&[&[]]).take("slots").run(&[&[Nav::Down], &[]]);
        assert!(r.shows("Save here"), "{:?}", r.texts);
        r.run(&[&[Nav::Accept], &[]]);
        assert!(matches!(&r.actions[..], [Action::Save(1)]), "{:?}", r.names());
        // B goes back to the panel, which B then closes; Start resumes from
        // here too.
        r.actions.clear();
        r.run(&[&[Nav::Back], &[], &[]]);
        assert_eq!((r.menu.pages.panel(), r.on()), (Some(crate::pages::Panel::Esc), "slots"));
        r.run(&[&[Nav::Back]]);
        assert_eq!(r.names(), ["resume"]);
        let mut r = Rig::new("topskatr");
        r.run(&[&[]]).take("slots").run(&[&[Nav::Start]]);
        assert_eq!(r.names(), ["resume"]);
    }

    #[test]
    fn a_picture_just_taken_is_on_its_slots_card() {
        let mut r = Rig::new("topskatr");
        // For the quick slot (saved), slot 3 (not saved: dropped), and one
        // that is not a picture.
        r.menu.fresh_thumb("topskatr", 0, [2, 2], vec![200; 16]);
        r.menu.fresh_thumb("topskatr", 3, [2, 2], vec![200; 16]);
        r.menu.fresh_thumb("topskatr", 1, [2, 2], vec![200; 3]);
        assert!(!r.menu.pages.has_thumb(0), "nothing is loaded before the page opens");
        r.run(&[&[]]).take("slots");
        assert!(r.menu.pages.has_thumb(0) && !r.menu.pages.has_thumb(3) && !r.menu.pages.has_thumb(1));
        // Gone with the menu.
        r.menu.open = false;
        r.run(&[&[]]);
        assert!(!r.menu.pages.has_thumb(0));
    }

    #[test]
    fn cheats_are_a_chapter_of_game_settings() {
        use crate::pages::Section;
        let mut r = Rig::with_cheats("topskatr");
        r.run(&[&[]]).take("settings");
        r.menu.pages.open(Section::Cheats, true);
        r.run(&[&[], &[]]);
        assert!(r.shows("Time never runs out") && r.shows("off each time a game starts"), "{:?}", r.texts);
        r.run(&[&[Nav::Accept], &[]]);
        assert!(matches!(r.actions[..], [Action::Cheat(0)]), "{:?}", r.names());
    }

    /// A network game runs on under the menu: it is not said to be paused,
    /// and has no photo mode.
    #[test]
    fn a_network_games_menu_is_not_paused_and_has_no_photo_mode() {
        let mut r = Rig::new("vf2");
        r.run(&[&[]]);
        assert!(r.shows("Paused") && r.shows("Photo mode"), "{:?}", r.texts);
        r.running = true;
        r.run(&[&[]]);
        assert!(r.shows("Menu") && !r.shows("Paused") && !r.shows("Photo mode"), "{:?}", r.texts);
        r.take("games");
        assert_eq!(r.names(), ["games"]);
    }

    #[test]
    fn quit_is_the_panels_last_row_and_asks_first() {
        let mut r = Rig::new("topskatr");
        r.kept = true;
        r.run(&[&[]]).take("quit");
        assert!(r.actions.is_empty(), "it asks");
        assert!(r.shows("Quit reModel?") && r.shows("Stay"), "{:?}", r.texts);
        assert!(r.shows("Your place is kept: Continue picks it up."), "{:?}", r.texts);
        // Focus is on Stay: B, then A on the row again and A, both stay.
        r.run(&[&[Nav::Back], &[]]);
        assert!(r.actions.is_empty() && !r.shows("Quit reModel?"), "{:?}", r.names());
        r.run(&[&[Nav::Accept], &[], &[Nav::Accept], &[]]);
        assert!(r.actions.is_empty() && !r.shows("Quit reModel?"), "{:?}", r.names());
        r.run(&[&[Nav::Accept], &[], &[Nav::Up], &[Nav::Accept], &[]]);
        assert_eq!(r.names(), ["quit"]);
    }

    #[test]
    fn a_network_games_question_says_the_others_play_on() {
        let mut r = Rig::new("topskatr");
        r.running = true;
        r.run(&[&[]]).take("quit");
        assert!(r.shows("The other players go on without you."), "{:?}", r.texts);
    }

    /// B on the launcher's first page: the question alone, over it.
    #[test]
    fn the_launchers_question_closes_back_to_it_or_quits() {
        for (navs, want) in
            [(&[Nav::Back][..], "resume"), (&[Nav::Accept], "resume"), (&[Nav::Up, Nav::Accept], "quit")]
        {
            let mut r = Rig::new("topskatr");
            r.menu.system = true;
            r.menu.ask_quit();
            r.run(&[&[], &[]]);
            assert!(r.shows("Quit reModel?") && r.shows("Stay"), "{:?}", r.texts);
            assert!(!r.shows("Settings") && !r.shows("Resume"), "{:?}", r.texts);
            for &nav in navs {
                r.run(&[&[nav], &[]]);
            }
            assert_eq!(r.names(), [want], "{navs:?}");
        }
    }

    #[test]
    fn reset_game_asks_twice() {
        let mut r = Rig::new("topskatr");
        r.run(&[&[]]).take("reset");
        assert!(r.actions.is_empty(), "the first only asks");
        assert!(r.shows("Press again"), "{:?}", r.texts);
        r.run(&[&[Nav::Accept], &[]]);
        assert_eq!(r.names(), ["reset"]);
        // Anything else disarms it.
        let mut r = Rig::new("topskatr");
        r.run(&[&[]]).take("reset").run(&[&[Nav::Up], &[Nav::Down], &[Nav::Accept], &[]]);
        assert!(r.actions.is_empty(), "{:?}", r.names());
    }

    /// The panel with every row fits 720 points without scrolling, and
    /// nothing is drawn once it is closed.
    #[test]
    fn the_panel_fits_and_leaves_nothing_behind() {
        // (With every row: cheats, and the music board's volume.)
        let mut r = Rig::with_cheats("topskatr");
        r.size = egui::vec2(1280.0, 720.0);
        r.run(&[&[], &[]]);
        for id in [
            "resume",
            "qsave",
            "qload",
            "slots",
            "photo",
            "picture",
            "sfx_db",
            "settings",
            "reset",
            "games",
            "remodel-settings",
            "report",
            "quit",
        ] {
            let rect = r.menu.pages.row_rect(id).expect("drawn");
            assert!(rect.bottom() < 720.0 - 48.0 - 16.0, "{id}: {rect:?}");
        }
        // The other ways in are gone from it.
        for gone in ["Operator menu", "Controls"] {
            assert!(!r.shows(gone), "{gone}");
        }
        r.menu.open = false;
        r.run(&[&[], &[]]);
        assert!(r.texts.is_empty(), "{:?}", r.texts);
        assert_eq!(r.menu.pages.panel(), None);
        assert!(!r.menu.on_pages() && !r.menu.holds_keys());
        // Opened again, it starts on Resume.
        r.menu.open = true;
        r.run(&[&[], &[]]);
        assert_eq!(r.on(), "resume");
    }

    /// The hint bar names the keys that do what it says.
    #[test]
    fn the_panels_hints_agree_with_its_keys() {
        let mut r = Rig::new("topskatr");
        r.run(&[&[], &[Nav::Down], &[]]);
        assert!(r.shows("Resume") && r.shows("Choose"), "{:?}", r.texts);
        r.take("slots");
        assert!(r.shows("Back"), "{:?}", r.texts);
    }

    /// A game's settings open on the chapter last shown, not on the tab
    /// Settings was on.
    #[test]
    fn a_games_settings_keep_their_chapter_apart_from_settings_tab() {
        use crate::pages::Section;
        let mut r = Rig::new("srallyc");
        r.run(&[&[]]).take("settings");
        assert_eq!(r.menu.pages.on().0, Section::Cabinet);
        r.run(&[&[Nav::NextGroup], &[], &[]]);
        let chapter = r.menu.pages.on().0;
        assert_ne!(chapter, Section::Cabinet);
        r.menu.open = false;
        r.run(&[&[], &[]]);
        r.menu.open = true;
        r.run(&[&[], &[]]).take("settings");
        assert_eq!(r.menu.pages.on().0, chapter);
        assert_eq!(r.menu.pages.chosen(), Section::default());
    }

    #[test]
    fn a_waiting_device_marks_settings_and_opens_on_controls() {
        let mut r = Rig::new("srallyc");
        r.menu.waiting = Some(3);
        r.run(&[&[], &[]]);
        assert!(r.shows("to set up"), "{:?}", r.texts);
        r.take("settings");
        assert_eq!((r.menu.page, r.menu.pages.on().0), (Page::Pages, crate::pages::Section::Controls));
    }

    #[test]
    fn help_has_report_a_problem_and_its_pages_follow() {
        use super::report::Step;
        let mut r = Rig::new("topskatr");
        r.open_report();
        assert_eq!(r.menu.page, Page::Report);
        assert!(r.shows("What went wrong"));
        for kind in ["Crash or freeze", "Slow or stuttering", "Picture", "Sound", "Controls or input", "Something else"]
        {
            assert!(r.shows(kind), "{kind}");
        }
        // Next, with the first kind: what goes in the report.
        r.press(6, Nav::Down).run(&[&[Nav::Accept], &[], &[]]);
        assert_eq!(r.menu.report.step, Step::Items);
        for file in ["play.log", "play.prev.log", "settings.txt", "system.txt", "controllers.txt"] {
            assert!(r.shows(file), "{file}");
        }
        assert!(r.shows("Nothing is sent"));
        // The hints are the focused row's; on Back and Save report, theirs.
        let hint = |r: &Rig, what: &str| r.texts.iter().any(|t| t == what);
        let mut seen = [false; 2];
        for _ in 0..r.menu.report.items.len() + 2 {
            r.run(&[&[Nav::Down], &[]]);
            let on = r.menu.report.on_item();
            assert_eq!(hint(&r, "Select"), on.is_none(), "{on:?}: {:?}", r.texts);
            assert!(on.is_some() || !hint(&r, "Tick or untick"), "{:?}", r.texts);
            seen[usize::from(on.is_some())] = true;
        }
        assert_eq!(seen, [true; 2], "the rows and the buttons");
        // Back goes to the kinds, and Back from there to the panel.
        r.run(&[&[Nav::Back], &[]]);
        assert_eq!(r.menu.report.step, Step::Kind);
        r.run(&[&[Nav::Back], &[]]);
        r.run(&[&[]]);
        assert_eq!((r.menu.page, r.on()), (Page::Pause, "report"));
    }

    #[test]
    fn the_controls_kind_runs_the_controller_check() {
        use super::report::Step;
        let mut r = Rig::new("topskatr");
        r.open_report();
        // Controls or input, then Next.
        r.press(4, Nav::Down).run(&[&[Nav::Accept], &[]]);
        r.press(2, Nav::Down).run(&[&[Nav::Accept], &[], &[]]);
        assert_eq!(r.menu.report.step, Step::Check);
        assert!(r.menu.checking());
        assert!(r.shows("Controller check") && r.shows("Clear counters") && r.shows("Raw events"));
        assert!(crate::inputcheck::with(|l| l.on), "the counters run while the page is up");
        // Every button is the check's: only Back leaves, to the report.
        r.run(&[&[Nav::Accept], &[Nav::Down], &[]]);
        assert!(r.menu.checking());
        r.run(&[&[Nav::Back], &[]]);
        assert!(!r.menu.checking() && r.menu.report.step == Step::Items);
        assert!(!crate::inputcheck::with(|l| l.on));
    }

    #[test]
    fn no_line_of_the_report_is_cut() {
        use super::report::Step;
        for size in [vec2(1280.0, 720.0), vec2(1600.0, 900.0), vec2(1920.0, 1080.0)] {
            let mut r = Rig::new("daytona");
            // (With the player's own fonts: the widths are theirs.)
            (r.size, r.ctx) = (size, crate::kit::gallery::context(size));
            r.open_report();
            assert_eq!(r.cut, Vec::<String>::new(), "{size:?}: the kinds");
            r.press(6, Nav::Down).run(&[&[Nav::Accept], &[], &[]]);
            assert_eq!(r.menu.report.step, Step::Items);
            assert_eq!(r.cut, Vec::<String>::new(), "{size:?}: the items as they are here");
            // Every item there, with a long size before its line.
            for it in &mut r.menu.report.items {
                (it.present, it.size) = (true, 888_888);
            }
            // (Down through them all: a row scrolled out of view isn't drawn.)
            let (mut cut, mut seen) = (Vec::new(), Vec::new());
            for _ in 0..r.menu.report.items.len() + 2 {
                r.press(1, Nav::Down).run(&[&[] as &[Nav]; 30]);
                seen.extend(r.texts.clone());
                cut.extend(r.cut.iter().filter(|c| !cut.contains(*c)).cloned().collect::<Vec<_>>());
            }
            for it in &r.menu.report.items {
                assert!(seen.iter().any(|t| t.ends_with(&it.sub)), "{size:?}: {} never showed: {seen:?}", it.name);
            }
            assert_eq!(cut, Vec::<String>::new(), "{size:?}: the items, all there");
            r.menu.report.step = Step::Saved;
            r.run(&[&[], &[]]);
            assert_eq!(r.cut, Vec::<String>::new(), "{size:?}: saved");
        }
    }

    #[test]
    fn the_panel_regions_tile_its_edge() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 720.0));
        let r = regions(screen, 1.0, 80.0);
        assert_eq!(r.panel, Rect::from_min_max(pos2(900.0, 0.0), pos2(1280.0, 720.0)));
        assert_eq!(r.header.top(), 0.0);
        assert_eq!(r.header.bottom(), r.body.top());
        assert_eq!(r.body.bottom(), r.extra.top());
        assert_eq!(r.extra.bottom(), r.foot.top());
        assert_eq!(r.foot.bottom(), 720.0);
        assert_eq!(r.extra.height(), 80.0);
        // At 4K the panel is as much of the screen as at 720p.
        let big = regions(Rect::from_min_size(pos2(0.0, 0.0), vec2(3840.0, 2160.0)), 3.0, 0.0);
        assert_eq!(big.panel.width(), 1140.0);
        assert_eq!(big.extra.height(), 0.0);
        // A window too short for its regions squeezes the body to nothing.
        let tiny = regions(Rect::from_min_size(pos2(0.0, 0.0), vec2(500.0, 200.0)), 1.0, 80.0);
        assert!(tiny.body.height() >= 0.0 && tiny.panel.width() == 380.0);
    }

    /// Which rows cannot apply, and the reason each shows (the mockup's
    /// `applies`): Frame alone decides whether art is drawn.
    #[test]
    fn the_bezel_rows_dim_with_their_reason() {
        use crate::bezel_frame::Wide;
        let r = Rig::new("daytona");
        let mut s = GameSettings::default();
        let dims = |s: &GameSettings, art: bool, frame: bool| {
            let mut v = r.view_for_test();
            v.has_bezel = art;
            v.has_frame = frame;
            picture::bezel_dims(s, &v)
        };
        // [Frame, Edge glow, Frame lighting, Frame fit, Side fill]
        // Strips only: wide and fill have no file of the player's to apply to.
        assert_eq!(dims(&s, true, false), [None, None, None, Some("No bezel file"), Some("No bezel file")]);
        // A frame file: everything applies.
        assert_eq!(dims(&s, true, true), [None; 5]);
        // No art at all: Frame and Frame lighting say so; Edge glow never dims.
        assert_eq!(
            dims(&s, false, false),
            [Some("No art found"), None, Some("No art found"), Some("No bezel file"), Some("No bezel file")]
        );
        // No frame when wide: Side fill only.
        s.bezel_wide = Wide::Hide;
        assert_eq!(dims(&s, true, true), [None, None, None, None, Some("No bezel when wide")]);
        // Frame off: the three that belong to it; the stored values are kept.
        s.bezel = false;
        s.edge_glow = crate::surround::Glow::On;
        let off = Some("Bezel is off");
        assert_eq!(dims(&s, true, true), [None, None, off, off, off]);
        assert_eq!((s.bezel_wide, s.edge_glow), (Wide::Hide, crate::surround::Glow::On));
        // System settings has no game to ask: only Frame decides.
        let sv = SystemView { rom: "rom".into(), games: 3, ..Default::default() };
        let v = View { system: Some(&sv), ..r.view_for_test() };
        s.bezel_wide = Wide::AsMade;
        s.bezel = true;
        assert_eq!(picture::bezel_dims(&s, &v), [None; 5]);
        s.bezel = false;
        assert_eq!(picture::bezel_dims(&s, &v), [None, None, off, off, off]);
    }

    #[test]
    fn music_board_comes_from_the_manifest() {
        let has = |id| romset::games::playable(id).is_some_and(|g| g.has_music_board());
        assert!(has("topskatr") && has("stcc"));
        assert!(!has("hotd") && !has("daytona") && !has("vcop"));
    }

    #[test]
    fn enhanced_is_per_game() {
        let preset = |id: &str| {
            let mut s = GameSettings::default();
            s.apply_preset(Preset::Enhanced, romset::games::playable(id));
            s
        };
        // Temporal everywhere but vstriker, which gets 4x multisampling.
        let s = preset("vstriker");
        assert_eq!((s.aa, s.temporal, s.depth, s.shading), (4, false, false, gpu::Shading::Flat));
        let s = preset("stcc");
        assert_eq!((s.temporal, s.depth, s.shading, s.run_ahead), (true, false, gpu::Shading::Vertex, 1));
        // Run-ahead at the useful maximum: sgt24h measured 4, offered 3; the
        // fighters whose stick has no lag get none.
        assert_eq!(preset("sgt24h").run_ahead, 3);
        assert_eq!(preset("schamp").run_ahead, 0);
        assert_eq!(preset("lastbrnx").run_ahead, 0);
        assert_eq!(preset("hotd").run_ahead, 0);
        assert!(preset("bel").depth && !preset("dynabb97").depth && !preset("stcc").depth);
    }

    #[test]
    fn changing_a_row_makes_the_preset_custom() {
        let mut s = GameSettings::default();
        let topskatr = romset::games::playable("topskatr");
        s.apply_preset(Preset::Enhanced, topskatr);
        assert_eq!(s.clone().settled(topskatr).preset, Preset::Enhanced);
        // Smooth motion and run-ahead don't count against a preset...
        s.smooth = false;
        s.run_ahead = 2;
        assert_eq!(s.clone().settled(topskatr).preset, Preset::Enhanced);
        // ... the picture rows do, and keep their values.
        s.depth = false;
        let t = s.clone().settled(topskatr);
        assert_eq!((t.preset, t.temporal, t.shading), (Preset::Custom, true, gpu::Shading::Vertex));
        // Another game's Enhanced isn't this one's.
        let mut s = GameSettings::default();
        s.apply_preset(Preset::Enhanced, topskatr);
        assert_eq!(s.settled(romset::games::playable("stcc")).preset, Preset::Custom);
    }

    #[test]
    fn shading_row() {
        let mut s = GameSettings { shading: gpu::Shading::Pixel, ..Default::default() };
        // Pixel is per pixel with the native geometrizer; the chip doesn't
        // turn it off, but draws it as vertex and says so.
        assert!(!shading_hint(&s).contains("vertex"));
        s.geo_chip = true;
        assert!(shading_hint(&s).contains("as vertex"));
        s.crease = 0;
        assert!(shading_hint(&s).contains("nothing"));
    }

    impl Rig {}
}
