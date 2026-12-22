//! The in-game menu (Esc) and short notices, drawn with egui over the game.
//!
//! The pause menu is a short list: Resume, Save / Load, Picture, Display, Controls,
//! Sound and speed, Photo mode, Back to games, Quit. Save / Load is
//! a small screen of its own (the slots). The picture has two pages of their
//! own (`picture`): a list of styles (Arcade original, Sharp, Smooth modern,
//! CRT, Custom) applied live to the paused game, with a before/after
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
use crate::hints::{run_ahead_help, run_ahead_max, run_ahead_shown, RUN_AHEAD};
use crate::launcher::{Nav, DIM};
use crate::pages::Leave;
use crate::saves::{self, SlotInfo};
#[cfg(test)]
use crate::settings::Aspect;
use crate::settings::{GameSettings, Preset, KEYS};

mod cheats;
mod controls;
pub use controls::conflict_text;
mod figure;
mod picture;
mod players;
mod report;
mod steering;
mod system;
use crate::theme::{self, Chip, Level, Toasts};
use egui::{pos2, vec2, Align2, Color32, FontFamily, FontId, Rect, Sense, Shape, Stroke};
use romset::bindings::{Bindings, Slot};
use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime};
pub(crate) use system::expand;
pub use system::{page_keys, Folder, RumblePad, RumbleView, SystemView};

/// Save slots shown in the menu; slot 0 is the quick slot (F5 / F9).
pub const SLOTS: u8 = 5;
/// The Controls page waits this long for a binding, then gives up.
pub const CAPTURE_WAIT: Duration = Duration::from_secs(10);

pub enum Action {
    Resume,
    Save(u8),
    Load(u8),
    /// Leave the game for the launcher.
    Games,
    /// Drop all the game's own settings, so it takes the system's.
    ResetOwn,
    /// Drop these keys from the game's own settings (a row's reset).
    ResetKeys(Vec<&'static str>),
    /// System settings: a folder was chosen (None: the default again).
    SetFolder(Folder, Option<String>),
    /// Start the game again from power-on.
    Reset,
    /// Operator mode: the pad walks the game's test menu (`operator`).
    Operator,
    /// Factory settings: delete the game's own settings and resume state,
    /// and start it again if it's running (`factory`).
    Factory,
    /// Open photo mode.
    Photo,
    /// Open the Players screen: who plays which seat.
    Players,
    /// Exchange the two controllers of one model ([`Menu::swap`]).
    Swap,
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
    Pause,
    SaveLoad,
    Settings,
    /// The picture styles, and Compare.
    Picture,
    /// Each picture setting.
    Advanced,
    /// The game's controls: bindings, the device's picture, the tuning.
    Controls,
    /// System settings: the ROM, texture pack and photo folders.
    Folders,
    /// Steering and rumble: the tuning every controller has (steering feel,
    /// pedals, sticks) and rumble; a game's own from its Controls page.
    Steering,
    /// System settings: who plays (`players`).
    Players,
    /// The game's cheats (`cheats`).
    Cheats,
    /// Help > Report a problem (`report`).
    Report,
    /// The settings screen ([`crate::pages`]).
    Pages,
}

/// The settings tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Display,
    Motion,
    Sound,
    More,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Display, Tab::Motion, Tab::Sound, Tab::More];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Display => "Display",
            Tab::Motion => "Motion",
            Tab::Sound => "Sound",
            Tab::More => "More",
        }
    }

    /// The page's heading: the Motion tab is "Speed and latency" there.
    pub fn heading(self) -> &'static str {
        match self {
            Tab::Motion => "Speed and latency",
            other => other.label(),
        }
    }

    /// The tab `d` places on, wrapping round.
    pub fn step(self, d: i32) -> Tab {
        let i = Tab::ALL.iter().position(|t| *t == self).unwrap_or(0) as i32;
        Tab::ALL[(i + d).rem_euclid(Tab::ALL.len() as i32) as usize]
    }
}

#[derive(Default)]
pub struct Menu {
    pub open: bool,
    /// The controllers of one model that the running game uses for different
    /// things, by name: the pause menu can exchange them.
    pub swap: Option<String>,
    /// The corner notices.
    toasts: Toasts,
    /// The menu was open last frame (opening it dismisses error toasts).
    was_open: bool,
    /// Which screen the menu is on (besides Controls) and which settings tab.
    pub page: Page,
    pub tab: Tab,
    /// The menu is the launcher's System settings, not one game's.
    pub system: bool,
    /// System settings' own state (the pages' focus, a folder being typed).
    sys: system::State,
    /// The focused row was the game's own last frame (its hints offer reset).
    own_focused: bool,
    /// Waiting for a key, button or stick to bind into a slot: in place of
    /// its nth binding, or added (None).
    pub capture: Option<(Slot, Option<usize>)>,
    /// The Controls page lists inputs the manifest leaves unbound too.
    show_unbound: bool,
    /// Since when the Controls page has waited for `capture`.
    capture_since: Option<((Slot, Option<usize>), Instant)>,
    /// The last input came from a gamepad: its focus ring shows, hints show.
    pub pad_used: bool,
    /// The last input came from the keyboard's navigation keys: the focus
    /// ring shows.
    keys_used: bool,
    /// The focus on each screen.
    pause_focus: Focus,
    slots_focus: Focus,
    cheats_focus: Focus,
    settings_focus: Focus,
    /// The Picture and Advanced pages' state.
    picture: picture::State,
    /// The Controls page's state.
    ctl: controls::State,
    /// The Report a problem pages' state.
    report: report::State,
    /// The slot the slots page has selected.
    slot_sel: u8,
    /// The slots' thumbnails as textures, loaded as the slots page opens,
    /// and pictures just taken, waiting to become textures.
    thumbs: HashMap<u8, Thumb>,
    fresh: HashMap<u8, egui::ColorImage>,
    /// Reset game was selected once, and wants a second.
    reset_armed: Option<Instant>,
    /// Operator menu was selected once, and wants a second.
    operator_armed: Option<Instant>,
    /// Factory settings (More) was selected once, and wants a second.
    factory_armed: Option<Instant>,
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

/// A slot's thumbnail on the GPU: of the save made at `saved`, read from
/// the PNG written at `stamp` (None: taken just now, the PNG not yet seen).
struct Thumb {
    saved: SystemTime,
    stamp: Option<SystemTime>,
    tex: egui::TextureHandle,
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
    /// Each setting (`KEYS` order) the game has its own value for.
    pub own: [bool; KEYS.len()],
    /// How many of the game's settings differ from the system's.
    pub differ: usize,
    /// Where each setting's value comes from (`KEYS` order).
    pub origins: [crate::settings::Source; KEYS.len()],
}

impl Inherit {
    /// Where setting `key`'s value comes from.
    pub fn origin(&self, key: &str) -> crate::settings::Source {
        KEYS.iter().position(|k| *k == key).map_or(crate::settings::Source::Default, |i| self.origins[i])
    }

    /// The game has its own value for setting `key`.
    pub fn is_own(&self, key: &str) -> bool {
        KEYS.iter().position(|k| *k == key).is_some_and(|i| self.own[i])
    }

    /// The game's own picture (a style or any row it sets) differs.
    pub fn own_picture(&self) -> bool {
        self.is_own("preset")
            || crate::settings::PICTURE_KEYS
                .iter()
                .chain(&crate::settings::SCREEN_KEYS)
                .chain(&crate::settings::BEZEL_KEYS)
                .any(|k| self.is_own(k))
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
    /// The game was started from the command line (`--game`) and the
    /// launcher hasn't been shown: Quit reModel comes before Back to games.
    pub quit_row: bool,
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
const CREASES: [u8; 4] = [20, 30, 40, 60];

/// Material maps' rules: relief strengths and the faithful rule (`off`).
pub const RELIEF: [(&str, &str); 5] = [("1", "1"), ("2", "2"), ("4", "4"), ("8", "8"), ("faithful", "off")];

/// The label of one more relief choice when `r` is none of [`RELIEF`]'s
/// ("custom (1.5)"), so the menu shows the strength in effect.
fn custom_relief(r: gpu::Relief) -> Option<String> {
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

/// How a row was changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    None,
    Dec,
    Inc,
    /// On to the next, from the first again after the last (A, a click).
    Cycle,
}

/// The rows of a settings screen as they are drawn: the pad's focus, and
/// the help line of the row it's on (or the pointer).
struct Rows<'a> {
    focus: &'a mut Focus,
    /// The focus is what picks the help line, not the pointer.
    nav_mode: bool,
    focused: Option<String>,
    hovered: Option<String>,
    /// A game's scope: the system's settings and the game's own, and the
    /// game's name for the tag.
    inherit: Option<&'a Inherit>,
    game: &'a str,
    /// What the system's value of each row (by label) reads.
    system_text: HashMap<String, String>,
    /// Draw nothing: just note each row's value in `noted` (for `system_text`).
    dry: bool,
    noted: HashMap<String, String>,
    /// X or Delete was pressed: the focused row, if it is the game's own,
    /// adds its keys to `reset`.
    reset_pressed: bool,
    reset: Vec<&'static str>,
    /// The focused row is the game's own.
    own_focused: bool,
    /// Factory settings was pressed once already (it wants a second).
    factory_armed: bool,
    /// Factory settings was pressed this frame.
    factory: bool,
    /// The next row is an action, not a choice: no arrows.
    action: bool,
    /// The next rows are greyed: they show their value and take no change.
    dim: bool,
    /// Every row's help line, in the order drawn (a dry run's, for sizing).
    helps: Vec<String>,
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
            ShapeNote::NoSpans => "This frame is made for 4:3, so the picture stays 4:3. Frame fit (Advanced) can \
                                   give it a plain frame."
                .to_string(),
            ShapeNote::Smaller => "The frame is drawn smaller here to go round a 16:9 picture. 4:3 gives a taller \
                                   picture on this display."
                .to_string(),
            ShapeNote::FillIsFourThree => "With this frame, a 4:3 picture fills this display.".to_string(),
            ShapeNote::AsMade => "Frame fit is As made, so the picture stays in the frame's 4:3 window. Change it in \
                                  Advanced."
                .to_string(),
            ShapeNote::Limit(a) => format!("This frame widens to {a:.2}:1; the sides beyond are filled."),
        }
    }
}

/// What the frame in use says about the picture's shape.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShapeFacts {
    /// The frame in use has no extend spans (it cannot follow a wider picture).
    pub no_spans: bool,
    /// Set where what is drawn differs from the Screen shape row.
    pub note: Option<ShapeNote>,
}

/// The settings each row of the settings pages is (by its label), for what
/// is the game's own and what resetting it drops.
fn row_keys(label: &str) -> &'static [&'static str] {
    match label {
        "Screen shape" => &["wide"],
        "HUD position" => &["hud_edges"],
        "Frame" => &["bezel", "bezel_frame"],
        "Edge glow" => &["edge_glow"],
        "Frame lighting" => &["lighting"],
        "Frame fit" => &["bezel_wide"],
        "Side fill" => &["bezel_fill"],
        "Link play layout" => &["link_layout"],
        "Exact arcade speed" => &["exact"],
        "Smooth motion" => &["smooth"],
        "Run-ahead" => &["run_ahead"],
        "Effects" | "Volume" => &["sfx_db"],
        "Music" => &["music_db"],
        "Link play sound" => &["link_audio"],
        "Free play" => &["free_play"],
        "Input delay (hosting)" => &["net_delay"],
        "Geometrizer" => &["geo"],
        "Catalogue" => &["catalogue"],
        "Texture filtering" => &["tex_filter"],
        "Rumble" => &["force_feedback"],
        "Rumble strength" => &["ff_gain"],
        _ => &[],
    }
}

impl<'a> Rows<'a> {
    fn new(focus: &'a mut Focus, nav_mode: bool) -> Rows<'a> {
        Rows {
            focus,
            nav_mode,
            focused: None,
            hovered: None,
            inherit: None,
            game: "",
            system_text: HashMap::new(),
            dry: false,
            noted: HashMap::new(),
            reset_pressed: false,
            reset: Vec::new(),
            own_focused: false,
            factory_armed: false,
            factory: false,
            action: false,
            dim: false,
            helps: Vec::new(),
        }
    }

    /// One "label ◂ value ▸" row, the label over the value; `can`: whether
    /// there is a choice before and after.
    fn row(&mut self, ui: &mut egui::Ui, label: &str, value: &str, can: (bool, bool), help: &str) -> Step {
        if self.dry {
            self.noted.insert(label.to_string(), value.to_string());
            self.helps.push(help.to_string());
            return Step::None;
        }
        let s = theme::scale(ui.ctx());
        let keys = row_keys(label);
        let own = self.inherit.is_some_and(|i| keys.iter().any(|k| i.is_own(k)));
        let inherited = self.inherit.is_some() && !keys.is_empty() && !own;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0 * s), Sense::hover());
        let r = ui.interact(rect, ui.make_persistent_id(("row", label)), Sense::CLICK);
        let (pad, accepted) = self.focus.stepper(ui, &r);
        let arrow = 28.0 * s;
        let right = Rect::from_min_max(
            pos2(rect.right() - arrow - 8.0 * s, rect.top()),
            pos2(rect.right() - 8.0 * s, rect.bottom()),
        );
        let left = Rect::from_min_max(pos2(right.left() - arrow, rect.top()), pos2(right.left(), rect.bottom()));
        let p = ui.painter();
        if r.hovered() && !self.nav_mode {
            p.rect_filled(rect, theme::ROW_RADIUS * s, Color32::from_white_alpha(14));
        }
        let x = rect.left() + 14.0 * s;
        let label_font = FontId::new(14.0 * s, FontFamily::Proportional);
        let label_colour = if self.dim { theme::TEXT_DIM.gamma_multiply(0.6) } else { theme::TEXT_DIM };
        let label_at = p.text(pos2(x, rect.top() + 6.0 * s), Align2::LEFT_TOP, label, label_font, label_colour);
        let value_colour = if self.dim {
            theme::TEXT_DIM.gamma_multiply(0.6)
        } else if inherited {
            theme::TEXT_DIM
        } else {
            theme::TEXT
        };
        let value_at = p.text(
            pos2(x, rect.top() + 24.0 * s),
            Align2::LEFT_TOP,
            value,
            FontId::new(17.0 * s, theme::semibold()),
            value_colour,
        );
        let tag_font = FontId::new(12.0 * s, theme::semibold());
        if own {
            // The game's own: a cyan dot, its name beside the value, and
            // what the system has.
            p.circle_filled(pos2(rect.left() + 6.0 * s, label_at.center().y), 3.0 * s, theme::CYAN);
            let room = (left.left() - 10.0 * s - value_at.right() - 10.0 * s).max(0.0);
            p.text(
                pos2(value_at.right() + 10.0 * s, value_at.center().y + 1.0 * s),
                Align2::LEFT_CENTER,
                fit_text(p, self.game, &tag_font, room),
                tag_font.clone(),
                theme::CYAN_LIGHT,
            );
            if let Some(sys) = self.system_text.get(label) {
                let font = FontId::new(13.0 * s, FontFamily::Proportional);
                let room = (left.left() - 10.0 * s - label_at.right() - 12.0 * s).max(0.0);
                p.text(
                    pos2(left.left() - 10.0 * s, label_at.center().y),
                    Align2::RIGHT_CENTER,
                    fit_text(p, &format!("System: {sys}"), &font, room),
                    font,
                    theme::TEXT_DIM,
                );
            }
        } else if inherited {
            p.text(
                pos2(value_at.right() + 10.0 * s, value_at.center().y + 1.0 * s),
                Align2::LEFT_CENTER,
                "System",
                tag_font,
                theme::TEXT_DIM.gamma_multiply(0.8),
            );
        }
        for (rect, dir, on) in [(left, -1.0, can.0), (right, 1.0, can.1)] {
            if self.action {
                break;
            }
            let c = rect.center() + vec2(0.0, 4.0 * s);
            let color = if on && !self.dim { theme::CYAN } else { DIM.gamma_multiply(0.35) };
            let tip = c + vec2(6.0 * dir, 0.0) * s;
            let back = c - vec2(4.0 * dir, 0.0) * s;
            p.add(Shape::convex_polygon(
                vec![tip, back + vec2(0.0, -7.0 * s), back + vec2(0.0, 7.0 * s)],
                color,
                egui::Stroke::NONE,
            ));
        }
        if self.focus.focused() == Some(r.id) {
            self.focused = Some(help.to_string());
            self.own_focused = own;
            if own && self.reset_pressed {
                self.reset.extend_from_slice(keys);
            }
        }
        if r.hovered() {
            self.hovered = Some(help.to_string());
        }
        let step = if r.clicked() {
            match r.interact_pointer_pos() {
                Some(at) if left.contains(at) => Step::Dec,
                Some(at) if right.contains(at) => Step::Inc,
                _ => Step::Cycle,
            }
        } else if accepted {
            Step::Cycle
        } else if pad < 0 {
            Step::Dec
        } else if pad > 0 {
            Step::Inc
        } else {
            Step::None
        };
        if self.dim {
            Step::None
        } else {
            step
        }
    }

    /// A row choosing `value` among `options`: whether it changed.
    fn choose<T: Copy + PartialEq>(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        value: &mut T,
        options: &[(T, &str)],
        help: &str,
    ) -> bool {
        let at = options.iter().position(|o| o.0 == *value);
        let n = options.len();
        let text = at.map_or("", |i| options[i].1);
        let can = at.map_or((false, false), |i| (i > 0, i + 1 < n));
        let to = match (self.row(ui, label, text, can, help), at) {
            (Step::Dec, Some(i)) if i > 0 => i - 1,
            (Step::Inc, Some(i)) if i + 1 < n => i + 1,
            (Step::Cycle, Some(i)) => (i + 1) % n,
            _ => return false,
        };
        *value = options[to].0;
        true
    }

    /// An on/off row.
    fn toggle(&mut self, ui: &mut egui::Ui, label: &str, value: &mut bool, help: &str) -> bool {
        self.choose(ui, label, value, &[(false, "Off"), (true, "On")], help)
    }

    /// A level in dB, a step at a time.
    fn db(&mut self, ui: &mut egui::Ui, label: &str, value: &mut f32, range: (f32, f32), help: &str) {
        let text = format!("{}{} dB", if *value > 0.0 { "+" } else { "" }, *value);
        let step = match self.row(ui, label, &text, (*value > range.0, *value < range.1), help) {
            Step::Dec => -1.0,
            Step::Inc | Step::Cycle => 1.0,
            Step::None => 0.0,
        };
        *value = (*value + step).clamp(range.0, range.1);
    }

    /// The help line to show.
    fn help(&self) -> String {
        let (first, second) =
            if self.nav_mode { (&self.focused, &self.hovered) } else { (&self.hovered, &self.focused) };
        first.as_ref().or(second.as_ref()).cloned().unwrap_or_default()
    }
}

/// `text` cut short with "…" to fit `w`.
fn fit_text(p: &egui::Painter, text: &str, font: &FontId, w: f32) -> String {
    let wide = |t: &str| p.layout_no_wrap(t.to_string(), font.clone(), theme::TEXT).size().x;
    if wide(text) <= w {
        return text.to_string();
    }
    let mut t = text.to_string();
    while !t.is_empty() && wide(&format!("{t}…")) > w {
        t.pop();
    }
    if t.is_empty() {
        String::new()
    } else {
        format!("{}…", t.trim_end())
    }
}

/// "Paused", a pill at the game's top left while the menu is up.
fn paused_pill(ctx: &egui::Context) {
    let s = theme::scale(ctx);
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("remodel-paused-pill")));
    let galley = p.layout_no_wrap("Paused".into(), FontId::new(17.0 * s, theme::semibold()), theme::TEXT);
    let size = vec2(galley.size().x + 52.0 * s, galley.size().y + 16.0 * s);
    let rect = Rect::from_min_size(pos2(24.0 * s, 24.0 * s), size);
    p.rect_filled(rect, 999.0, Color32::from_rgba_unmultiplied(4, 6, 11, 204));
    let dot = Rect::from_center_size(pos2(rect.left() + 21.0 * s, rect.center().y), vec2(10.0 * s, 10.0 * s));
    p.rect_filled(dot, 2.0 * s, theme::YELLOW);
    p.galley(pos2(rect.left() + 36.0 * s, rect.center().y - galley.size().y / 2.0), galley, theme::TEXT);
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
        mut bindings: Option<&mut Bindings>,
        joy: Option<&mut crate::joy::Joy>,
        navs: &[Nav],
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        if self.open && !self.was_open {
            self.toasts.dismiss_errors();
        }
        self.was_open = self.open;
        self.notices(ctx);
        if !self.checking() {
            crate::inputcheck::with(|l| l.on = false);
        }
        if !self.open {
            self.capture = None;
            self.page = Page::Pause;
            self.pause_focus = Focus::default();
            self.slots_focus = Focus::default();
            self.cheats_focus = Focus::default();
            self.settings_focus = Focus::default();
            self.ctl = controls::State::default();
            self.picture = picture::State::default();
            self.sys = system::State::default();
            self.report = report::State::default();
            self.thumbs.clear();
            self.reset_armed = None;
            self.operator_armed = None;
            self.factory_armed = None;
            self.direct = false;
            self.close_asked = false;
            self.own_focused = false;
            self.from_pages = false;
            self.pages.hide();
            return actions;
        }
        self.picture.wipe_rect = None;
        // The settings screen reads its own keys and presses (`Pages::feed`).
        if self.page == Page::Pages {
            let mut prefs = prefs;
            let devices = joy.map(|joy| crate::pages::Devices { joy, bindings });
            match self.pages.show(ctx, settings, &mut prefs, view, devices, &mut actions) {
                Some(Leave::Back) if self.direct || self.system => actions.push(Action::Resume),
                Some(Leave::Back) => self.back_to_pause(),
                Some(Leave::To(page, tab)) => {
                    self.go_to(page, tab);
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
        if view.playing.is_some() && !view.running && !self.picture.comparing(self.page) && self.page != Page::Controls
        {
            paused_pill(ctx);
        }
        let keys =
            if self.capture.is_none() && !self.editing() && !self.checking() { menu_keys(ctx) } else { Vec::new() };
        self.note_input(ctx, navs, &keys);
        let all: Vec<Nav> = navs.iter().chain(&keys).copied().collect();
        let navs = &all[..];
        // Start resumes from any page.
        if self.capture.is_none() && view.playing.is_some() && navs.contains(&Nav::Start) {
            actions.push(Action::Resume);
            return actions;
        }
        if self.page == Page::Controls {
            match bindings.as_deref_mut() {
                Some(b) => {
                    if self.controls_page(ctx, settings, view, b, navs) {
                        actions.push(Action::Bindings);
                    }
                    if std::mem::take(&mut self.close_asked) {
                        actions.push(Action::Resume);
                    }
                    return actions;
                }
                // Nothing to bind: back to the pause menu.
                None => self.page = Page::Pause,
            }
        }
        match self.page {
            Page::Pause if self.system => self.system_page(ctx, settings, view, navs, &mut actions),
            Page::Pause => self.pause_page(ctx, settings, view, navs, &mut actions),
            Page::SaveLoad => self.save_page(ctx, view, navs, &mut actions),
            Page::Settings => self.settings_page(ctx, settings, prefs, view, navs, &mut actions),
            Page::Picture => self.picture_page(ctx, settings, view, navs, &mut actions),
            Page::Advanced => self.advanced_page(ctx, settings, view, navs),
            Page::Folders => self.folders_page(ctx, view, navs, &mut actions),
            Page::Steering => self.steering_page(ctx, settings, view, bindings.as_deref(), navs, &mut actions),
            Page::Players => self.players_page(ctx, view, navs, &mut actions),
            Page::Cheats => self.cheats_page(ctx, view, navs, &mut actions),
            Page::Report => self.report_page(ctx, settings, view, navs, &mut actions),
            Page::Controls | Page::Pages => {}
        }
        if std::mem::take(&mut self.close_asked) {
            actions.push(Action::Resume);
        }
        actions
    }

    /// System settings opened to quit (Esc on the launcher): Quit reModel is
    /// chosen, with its focus showing.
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
        Default::default()
    }

    /// The settings screen is up: keys and presses are its own.
    pub fn on_pages(&self) -> bool {
        self.open && self.page == Page::Pages
    }

    /// The settings screen's Controls waits for an input to bind.
    pub fn pages_listen(&self) -> bool {
        self.on_pages() && self.pages.listens()
    }

    /// The same, for what a pad may give (not a key).
    pub fn pages_listen_pad(&self) -> bool {
        self.pages_listen() && self.pages.listens_to_pads()
    }

    /// The settings screen has every key (a field, a list, an armed action).
    pub fn holds_keys(&self) -> bool {
        self.on_pages() && self.pages.holds_keys()
    }

    /// Open the menu (already `open`) straight onto `page` (and `tab`, for
    /// Settings): a way back from it closes the menu.
    pub fn open_at(&mut self, page: Page, tab: Tab) {
        self.page = page;
        self.tab = tab;
        self.direct = true;
    }

    /// Back from a page: to the pause menu, or out of the menu when it was
    /// opened straight onto the page.
    fn back_to_pause(&mut self) {
        if std::mem::take(&mut self.from_pages) {
            self.page = Page::Pages;
            return;
        }
        self.page = Page::Pause;
        self.factory_armed = None;
        self.pause_focus = Focus::default();
        if self.direct {
            self.close_asked = true;
        }
    }

    /// The pause menu: what to do (the top rows), then where the settings
    /// are, each with its value.
    fn pause_page(
        &mut self,
        ctx: &egui::Context,
        settings: &GameSettings,
        view: &View,
        navs: &[Nav],
        actions: &mut Vec<Action>,
    ) {
        let focus = &mut self.pause_focus;
        focus.show = self.pad_used || self.keys_used;
        focus.row_h = Some(theme::PAUSE_ROW_H);
        for nav in focus.begin(navs) {
            // B resumes the game, or from the launcher closes the menu.
            if nav == Nav::Back {
                actions.push(Action::Resume);
            }
        }
        if self.reset_armed.is_some_and(|t| t.elapsed() > RESET_CONFIRM) {
            self.reset_armed = None;
        }
        if self.operator_armed.is_some_and(|t| t.elapsed() > RESET_CONFIRM) {
            self.operator_armed = None;
        }
        let playing = view.playing.is_some();
        let armed = self.reset_armed.is_some();
        let operator_armed = self.operator_armed.is_some();
        let mut arm_operator = false;
        let used = view.saves.iter().flatten().count();
        let (picture, _, _) = summary(settings, view.game);
        let mut go: Option<(Page, Tab)> = None;
        let mut arm = false;
        let s = theme::scale(ctx);
        let way_out = if playing { "Resume" } else { "Close" };
        // The way out is the pad's B or the keyboard's Esc, by what is in use.
        let hints = if self.pad_used {
            [(Chip::A, "Select"), (Chip::B, way_out)]
        } else {
            [(Chip::Key("Enter"), "Select"), (Chip::Key("Esc"), way_out)]
        };
        let spec = PanelSpec {
            game: view.playing.or(view.game.map(|g| g.title)).unwrap_or("reModel"),
            heading: if playing && !view.running { "Paused" } else { "Menu" },
            back: false,
            extra_h: 0.0,
        };
        side_panel(ctx, &spec, &hints, |ui, reg| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(reg.body.shrink2(vec2(12.0 * s, 0.0))), |ui| {
                focus.scroll_area("pause").tight().show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.spacing_mut().interact_size.y = 0.0;
                    if playing {
                        if focus.menu_row(ui, "Resume", "Esc") {
                            actions.push(Action::Resume);
                        }
                        if focus.menu_row(ui, "Quick save", "F5") {
                            actions.push(Action::Save(0));
                        }
                        if focus.menu_row(ui, "Quick load", "F9") {
                            actions.push(Action::Load(0));
                        }
                        if focus.menu_row(ui, "Save slots", &format!("{used} used ›")) {
                            go = Some((Page::SaveLoad, Tab::Display));
                        }
                        // Not in link play (one machine's picture) or a network game (the others would wait).
                        if view.link.is_none() && !view.running && focus.menu_row(ui, "Photo mode", "F8") {
                            actions.push(Action::Photo);
                        }
                        // A game with cheats: the page of them (not in link play, whose machines are
                        // one window's; greyed in a network game, where every machine must run the same).
                        if !view.cheats.is_empty() && view.link.is_none() {
                            if view.running {
                                ui.add_enabled_ui(false, |ui| {
                                    theme::menu_row_h(ui, "Cheats", cheats::NET_NOTE, false, theme::PAUSE_ROW_H);
                                });
                            } else {
                                let on = view.cheats.iter().filter(|c| c.on).count();
                                let value = if on > 0 { format!("{on} on ›") } else { "off ›".to_string() };
                                if focus.menu_row(ui, "Cheats", &value) {
                                    go = Some((Page::Cheats, Tab::Display));
                                }
                            }
                        }
                        // Who plays which seat, for a game with more than one (not a network game's).
                        let seated = view.link.is_some()
                            || view.game.is_some_and(|g| crate::seats::cabinet_players(&g.controls) > 1);
                        if seated && !view.running && focus.menu_row(ui, "Players", "›") {
                            actions.push(Action::Players);
                        }
                        if focus.menu_row(ui, "Reset game", if armed { "again to confirm" } else { "" }) {
                            if armed {
                                actions.push(Action::Reset);
                            } else {
                                arm = true;
                            }
                        }
                        // Walk the game's test menu with the pad: ends the game in progress. Not in link
                        // play (several machines in one window) or a network game (the others would wait).
                        if view.running || view.link.is_some() {
                            let note = if view.running { OPERATOR_NET_NOTE } else { OPERATOR_LINK_NOTE };
                            ui.add_enabled_ui(false, |ui| {
                                theme::menu_row_h(ui, "Operator menu", note, false, theme::PAUSE_ROW_H);
                            });
                        } else {
                            let hint = if operator_armed { OPERATOR_ARMED } else { "" };
                            if focus.menu_row(ui, "Operator menu", hint) {
                                if operator_armed {
                                    actions.push(Action::Operator);
                                } else {
                                    arm_operator = true;
                                }
                            }
                        }
                    }
                    if playing && view.quit_row && focus.menu_row(ui, "Quit reModel", "") {
                        actions.push(Action::Quit);
                    }
                    if playing && focus.menu_row(ui, "Back to games", "") {
                        actions.push(Action::Games);
                    }
                    ui.add_space(6.0 * s);
                    ui.horizontal(|ui| {
                        ui.add_space(20.0 * s);
                        ui.label(
                            egui::RichText::new("SETTINGS")
                                .font(FontId::new(13.0 * s, theme::semibold()))
                                .color(theme::TEXT_DIM),
                        );
                    });
                    ui.add_space(5.0 * s);
                    if focus.menu_row(ui, "Picture", &format!("{picture} ›")) {
                        go = Some((Page::Picture, Tab::Display));
                    }
                    // (From the launcher the game is the one selected.)
                    if (playing || view.game.is_some()) && focus.menu_row(ui, "Controls", "›") {
                        go = Some((Page::Controls, Tab::Display));
                    }
                    if focus.menu_row(ui, "Settings", "›") {
                        go = Some((Page::Pages, Tab::Display));
                    }
                    ui.add_space(6.0 * s);
                    ui.horizontal(|ui| {
                        ui.add_space(20.0 * s);
                        ui.label(
                            egui::RichText::new("HELP")
                                .font(FontId::new(13.0 * s, theme::semibold()))
                                .color(theme::TEXT_DIM),
                        );
                    });
                    ui.add_space(5.0 * s);
                    if focus.menu_row(ui, "Report a problem", "›") {
                        go = Some((Page::Report, Tab::Display));
                    }
                    // (Last: a row more above HELP would not fit at 720 points.)
                    if let Some(name) = self.swap.as_ref().filter(|_| playing) {
                        if focus.menu_row(ui, "Swap the two controllers", name) {
                            actions.push(Action::Swap);
                        }
                    }
                    if !playing && focus.menu_row(ui, "Quit reModel", "") {
                        actions.push(Action::Quit);
                    }
                    ui.add_space(2.0 * s);
                    ui.horizontal(|ui| {
                        ui.add_space(20.0 * s);
                        ui.label(
                            egui::RichText::new(format!("reModel {}", remodel_version::VERSION))
                                .font(FontId::new(14.0 * s, FontFamily::Proportional))
                                .color(theme::TEXT_DIM),
                        );
                    });
                });
            });
            false
        });
        self.pause_focus.end();
        if arm {
            self.reset_armed = Some(Instant::now());
            self.operator_armed = None;
            self.warn("Select Reset game again to confirm");
        }
        if arm_operator {
            self.operator_armed = Some(Instant::now());
            self.reset_armed = None;
            self.warn("Select Operator menu again: it ends the game in progress");
        }

        if let Some((page, tab)) = go {
            self.go_to(page, tab);
        }
    }

    /// Go to `page` (and `tab`, for Settings) with its state fresh.
    fn go_to(&mut self, page: Page, tab: Tab) {
        self.reset_armed = None;
        self.operator_armed = None;
        self.factory_armed = None;
        self.from_pages = false;
        self.page = page;
        if page == Page::Pages {
            self.pages.open(self.first_section(), self.pad_used);
        }
        if page == Page::Settings {
            self.tab = tab;
        }
        self.slots_focus = Focus::default();
        self.cheats_focus = Focus::default();
        self.settings_focus = Focus::default();
        self.picture = picture::State::default();
        self.ctl = controls::State::default();
        if page == Page::Report {
            self.report = report::State::default();
        }
        self.sys.fresh();
    }

    /// What the pages call the scope they're for: the game (the one
    /// playing, or the one the launcher has selected), or the system.
    fn who<'a>(&self, view: &View<'a>) -> &'a str {
        if self.system {
            return "System";
        }
        view.playing.or(view.game.map(|g| g.title)).unwrap_or("reModel")
    }

    /// Bring the slots' thumbnails up to date: a picture just taken, or
    /// the PNG beside a state read when it is new to the menu (a page
    /// at a time, as the slots page opens, not every frame).
    fn sync_thumbs(&mut self, ctx: &egui::Context, saves: &[Option<SlotInfo>]) {
        for slot in 0..SLOTS {
            let Some(info) = saves.get(slot as usize).and_then(|i| i.as_ref()) else {
                self.thumbs.remove(&slot);
                self.fresh.remove(&slot);
                continue;
            };
            let stamp = info.thumb.as_ref().map(|t| t.1);
            let image = if let Some(img) = self.fresh.remove(&slot) {
                Some(img)
            } else if let Some((path, _)) =
                info.thumb.as_ref().filter(|(_, t)| self.thumbs.get(&slot).is_none_or(|k| k.stamp != Some(*t)))
            {
                saves::read_thumb(path).map(|(size, rgba)| egui::ColorImage::from_rgba_unmultiplied(size, &rgba))
            } else {
                // Nothing new; a picture of an older save with none now.
                if self.thumbs.get(&slot).is_some_and(|k| k.saved != info.time && stamp.is_none()) {
                    self.thumbs.remove(&slot);
                }
                continue;
            };
            match image {
                Some(img) => {
                    let tex = ctx.load_texture(format!("slot-{slot}"), img, egui::TextureOptions::LINEAR);
                    self.thumbs.insert(slot, Thumb { saved: info.time, stamp, tex });
                }
                None => {
                    self.thumbs.remove(&slot);
                }
            }
        }
    }

    /// The picture of the state just saved to `slot`, for the slots page
    /// (its PNG is being written beside the state).
    pub fn fresh_thumb(&mut self, slot: u8, size: [usize; 2], rgba: Vec<u8>) {
        if rgba.len() == size[0] * size[1] * 4 {
            self.fresh.insert(slot, egui::ColorImage::from_rgba_unmultiplied(size, &rgba));
        }
    }

    /// The save slots: a card each, then Load, Save here and Back.
    fn save_page(&mut self, ctx: &egui::Context, view: &View, navs: &[Nav], actions: &mut Vec<Action>) {
        self.sync_thumbs(ctx, view.saves);
        let focus = &mut self.slots_focus;
        focus.show = self.pad_used || self.keys_used;
        let mut back = focus.begin(navs).contains(&Nav::Back);
        let mut sel = self.slot_sel.min(SLOTS - 1);
        let thumbs = &self.thumbs;
        let s = theme::scale(ctx);
        let hints = [(Chip::A, "Select"), (Chip::B, "Back"), (Chip::Key("Esc"), "Resume")];
        let spec =
            PanelSpec { game: view.playing.unwrap_or("reModel"), heading: "Save slots", back: true, extra_h: 68.0 };
        let mut jump = None;
        back |= side_panel(ctx, &spec, &hints, |ui, reg| {
            let (load_id, save_id) =
                (ui.make_persistent_id(("pill", "Load")), ui.make_persistent_id(("pill", "Save here")));
            ui.scope_builder(egui::UiBuilder::new().max_rect(reg.body.shrink2(vec2(24.0 * s, 0.0))), |ui| {
                focus.scroll_area("slots").show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0 * s;
                    ui.add_space(12.0 * s);
                    for slot in 0..SLOTS {
                        let id = ui.make_persistent_id(("slot-card", slot));
                        let info = view.saves.get(slot as usize).and_then(|i| i.as_ref());
                        let name = if slot == 0 { "Quick save".to_string() } else { format!("Slot {slot}") };
                        if slot_card(ui, focus, id, &name, sel == slot, info, thumbs.get(&slot).map(|t| &t.tex)) {
                            // Selected: on to what's done with it.
                            sel = slot;
                            jump = Some(if info.is_some_and(|i| i.loads) { load_id } else { save_id });
                        }
                    }
                    ui.add_space(16.0 * s);
                });
            });
            // Load, Save here, Back.
            let foot = reg.extra;
            ui.painter().hline(foot.x_range(), foot.top(), Stroke::new(1.0, Color32::from_white_alpha(20)));
            let (pad, gap, h) = (20.0 * s, 8.0 * s, 44.0 * s);
            let top = foot.center().y - h / 2.0;
            let back_w = 84.0 * s;
            let w = (foot.width() - 2.0 * pad - 2.0 * gap - back_w) / 2.0;
            let at = |x: f32, w: f32| Rect::from_min_size(pos2(x, top), vec2(w, h));
            let info = view.saves.get(sel as usize).and_then(|i| i.as_ref());
            let can_load = info.is_some_and(|i| i.loads);
            let x = foot.left() + pad;
            if pill(ui, focus, at(x, w), "Load", Some(theme::BLUE), can_load) {
                actions.push(Action::Load(sel));
            }
            if pill(ui, focus, at(x + w + gap, w), "Save here", Some(theme::RAISED), true) {
                actions.push(Action::Save(sel));
            }
            let mut back = false;
            if pill(ui, focus, at(x + 2.0 * (w + gap), back_w), "Back", None, true) {
                back = true;
            }
            back
        });
        self.slot_sel = sel;
        if let Some(id) = jump {
            self.slots_focus.focus_to(id);
        }
        self.slots_focus.end();
        if back {
            self.back_to_pause();
        }
    }

    /// The settings: tabs of rows. For a game, each row is the system's or
    /// the game's own, with a reset for it and for all of them; in System
    /// settings they are the defaults, with what games keep their own.
    fn settings_page(
        &mut self,
        ctx: &egui::Context,
        settings: &mut GameSettings,
        mut prefs: Prefs,
        view: &View,
        navs: &[Nav],
        actions: &mut Vec<Action>,
    ) {
        let rest = self.settings_focus.begin(navs);
        let mut back = rest.contains(&Nav::Back);
        let reset_pressed = rest.contains(&Nav::Saves);
        let tab_step = rest.iter().filter(|n| **n == Nav::NextGroup).count() as i32
            - rest.iter().filter(|n| **n == Nav::PrevGroup).count() as i32;
        if tab_step != 0 {
            self.tab = self.tab.step(tab_step);
            self.settings_focus = Focus::default();
        }
        let nav_mode = self.pad_used || self.keys_used;
        let mut tab = self.tab;
        let s = theme::scale(ctx);
        let who = self.who(view);
        let (pad_used, own_before) = (self.pad_used, self.own_focused);
        let focus = &mut self.settings_focus;
        focus.show = nav_mode;
        if self.factory_armed.is_some_and(|t| t.elapsed() > RESET_CONFIRM) {
            self.factory_armed = None;
        }
        let mut rows = Rows::new(focus, nav_mode);
        rows.factory_armed = self.factory_armed.is_some();
        rows.inherit = view.inherit;
        rows.game = who;
        rows.reset_pressed = reset_pressed;
        let mut hints = vec![(Chip::LeftRight, "Change"), (Chip::Key("LB RB"), "Tabs")];
        hints.push(match (view.inherit.is_some() && own_before, pad_used) {
            (true, true) => (Chip::X, "Reset"),
            (true, false) => (Chip::Key("Del"), "Reset"),
            _ => (Chip::B, "Back"),
        });
        let note = view.system.map(|sv| sv.keepers_note(tab)).unwrap_or_default();
        let helps = tab_helps(ctx, tab, settings, *prefs.fullscreen, view);
        let foot = SettingsFoot::measure(ctx, s, who, view.inherit.is_some(), &note, &helps);
        let spec = PanelSpec { game: who, heading: tab.heading(), back: true, extra_h: foot.extra_h };
        let mut reset_all = false;
        back |= side_panel(ctx, &spec, &hints, |ui, reg| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(reg.body.shrink2(vec2(16.0 * s, 0.0))), |ui| {
                tabs(ui, &mut tab);
                // What the system has for these rows, read as they'd read.
                if let Some(inh) = rows.inherit {
                    let mut idle = Focus::default();
                    let mut dry = Rows::new(&mut idle, false);
                    dry.dry = true;
                    let (mut sys, mut full) = (inh.system.clone(), *prefs.fullscreen);
                    tab_rows(
                        ui,
                        &mut dry,
                        tab,
                        &mut sys,
                        &mut Prefs {
                            fullscreen: &mut full,
                            overlay: Some(&mut Default::default()),
                            vrr: Some(&mut false),
                        },
                        view,
                    );
                    rows.system_text = dry.noted;
                }
                rows.focus.scroll_area("settings").show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0 * s;
                    tab_rows(ui, &mut rows, tab, settings, &mut prefs, view);
                });
            });
            ui.painter().hline(reg.extra.x_range(), reg.extra.top(), Stroke::new(1.0, Color32::from_white_alpha(20)));
            let area = reg.extra.shrink2(vec2(16.0 * s, FOOT_PAD * s));
            let mut y = area.top();
            if let Some(inh) = view.inherit {
                // The line about the system's settings, and its button beside it.
                let galley = foot_galley(ui.painter(), &differ_text(who, inh.differ), s, foot.text_w);
                let top = Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), foot.top_h));
                let at = pos2(area.left(), top.center().y - galley.size().y / 2.0);
                ui.painter().galley(at, galley, theme::TEXT_DIM);
                let r = Rect::from_center_size(
                    pos2(area.right() - foot.btn_w / 2.0, top.center().y),
                    vec2(foot.btn_w, FOOT_BTN_H * s),
                );
                if pill_sized(ui, rows.focus, r, "Reset all to system", Some(theme::RAISED), inh.differ > 0, 14.0) {
                    reset_all = true;
                }
                y += foot.top_h + FOOT_PAD * s;
            } else if !note.is_empty() {
                let galley = foot_galley(ui.painter(), &note, s, area.width());
                y += galley.size().y + FOOT_PAD * s;
                ui.painter().galley(pos2(area.left(), area.top()), galley, theme::TEXT_DIM);
            }
            let galley = foot_galley(ui.painter(), &rows.help(), s, area.width());
            ui.painter().galley(pos2(area.left(), y), galley, theme::TEXT_DIM);
            false
        });
        let Rows { reset, own_focused, factory, .. } = rows;
        self.own_focused = own_focused;
        if factory {
            if self.factory_armed.take().is_some() {
                actions.push(Action::Factory);
            } else {
                self.factory_armed = Some(Instant::now());
                self.warn(FACTORY_ARMED);
            }
        }
        if !reset.is_empty() {
            actions.push(Action::ResetKeys(reset));
        }
        if reset_all {
            actions.push(Action::ResetOwn);
        }
        self.settings_focus.end();
        if tab != self.tab {
            self.tab = tab;
            self.settings_focus = Focus::default();
        }
        // A picture style whose rows no longer all match (texture
        // filtering, on More) is Custom.
        *settings = settings.clone().settled(view.game);
        if back {
            self.back_to_pause();
        }
    }
}

/// The side panel's width, and its header's and footer's heights, in
/// design points (720 high).
const PANEL_W: f32 = 380.0;
const HEADER_H: f32 = 84.0;
const FOOTER_H: f32 = 48.0;
/// Reset game (and Operator menu, and Factory settings) want a second
/// selection within this long.
const RESET_CONFIRM: Duration = Duration::from_secs(4);

/// The Operator menu row's hint: armed, and where it is off.
const OPERATOR_ARMED: &str = "again to confirm";
const OPERATOR_NET_NOTE: &str = "Not in a network game";
const OPERATOR_LINK_NOTE: &str = "Not in link play";

/// Why Smooth motion and Run-ahead are greyed in a network or link game.
fn fixed_session_note(view: &View) -> &'static str {
    if view.running {
        "Fixed for this network game."
    } else {
        "Fixed for this link game."
    }
}

/// What Factory settings says on More, and when it has been pressed once.
const FACTORY_HELP: &str = "Puts the game's own settings (its test menu: difficulty, coins, records) back to the \
    factory's and restarts it. Save slots, controls and reModel's settings are kept; Continue is cleared.";
const FACTORY_ARMED: &str = "Press again: high scores and records are erased too";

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
            let size = if spec.heading.len() > 12 { 22.0 } else { 26.0 };
            p.text(
                pos2(x, reg.header.top() + 40.0 * s),
                Align2::LEFT_TOP,
                spec.heading.to_uppercase(),
                FontId::new(size * s, theme::display()),
                theme::TEXT,
            );
            if spec.back {
                let r = Rect::from_center_size(
                    pos2(reg.header.right() - 26.0 * s - 16.0 * s, reg.header.top() + 30.0 * s),
                    vec2(32.0 * s, 32.0 * s),
                );
                let resp = ui.interact(r, egui::Id::unique("remodel-menu-back"), Sense::click());
                let fill = if resp.hovered() { Color32::from_white_alpha(36) } else { theme::RAISED };
                p.circle_filled(r.center(), r.width() / 2.0, fill);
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

/// The settings' tab strip: the one clicked is chosen.
fn tabs(ui: &mut egui::Ui, tab: &mut Tab) {
    let labels: Vec<&str> = Tab::ALL.iter().map(|t| t.label()).collect();
    let mut at = Tab::ALL.iter().position(|t| t == tab).unwrap_or(0);
    tab_strip(ui, "settings-tab", &labels, &mut at);
    *tab = Tab::ALL[at];
}

/// A strip of tabs (the settings page's, and Steering and rumble's): the
/// labels in a row, the chosen one underlined; a click chooses.
fn tab_strip(ui: &mut egui::Ui, id: &str, labels: &[&str], at: &mut usize) {
    let s = theme::scale(ui.ctx());
    let font = FontId::new(15.0 * s, theme::semibold());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0 * s), Sense::hover());
    let mut x = rect.left() + 8.0 * s;
    for (i, label) in labels.iter().enumerate() {
        let w = ui.painter().layout_no_wrap(label.to_string(), font.clone(), theme::TEXT).size().x;
        let r = Rect::from_min_size(pos2(x - 6.0 * s, rect.top()), vec2(w + 12.0 * s, rect.height()));
        let resp = ui.interact(r, ui.make_persistent_id((id, i)), Sense::click());
        let on = i == *at;
        let colour = if on {
            theme::TEXT
        } else if resp.hovered() {
            theme::TEXT_2
        } else {
            theme::TEXT_DIM
        };
        ui.painter().text(pos2(x, rect.center().y - 1.0 * s), Align2::LEFT_CENTER, label, font.clone(), colour);
        if on {
            let y = rect.bottom() - 4.0 * s;
            ui.painter().rect_filled(Rect::from_min_size(pos2(x, y), vec2(w, 3.0 * s)), 1.5 * s, theme::CYAN);
        }
        if resp.clicked() {
            *at = i;
        }
        x += w + 18.0 * s;
    }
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
        Some(tex) => egui::Image::from_texture((tex.id(), pic.size())).corner_radius(8.0 * s).paint_at(ui, pic),
        None => {
            p.rect_filled(pic, 8.0 * s, Color32::from_rgb(20, 27, 44));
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

/// "3 of Daytona USA's settings differ from the system." (the footer).
fn differ_text(game: &str, n: usize) -> String {
    match n {
        0 => format!("{game} uses the system settings."),
        1 => format!("1 of {game}'s settings differs from the system."),
        n => format!("{n} of {game}'s settings differ from the system."),
    }
}

/// The most lines a settings page's help may run to; the region it is in
/// is as tall as the page's longest.
pub(crate) const HELP_MAX_LINES: usize = 4;
/// The width a page's footer text has, design points.
pub(crate) const FOOT_TEXT_W: f32 = PANEL_W - 32.0;
/// The footer's padding, and its button's height (design points).
const FOOT_PAD: f32 = 6.0;
const FOOT_BTN_H: f32 = 30.0;

/// A footer's dim 14 point text laid out at `width`, at most
/// `HELP_MAX_LINES` lines (cut short with "…").
fn foot_galley(p: &egui::Painter, text: &str, s: f32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(
        text.to_string(),
        FontId::new(14.0 * s, FontFamily::Proportional),
        theme::TEXT_DIM,
        width,
    );
    job.wrap.max_rows = HELP_MAX_LINES.max(1);
    job.wrap.break_anywhere = false;
    p.layout_job(job)
}

/// How many lines `text` runs to as a settings footer's text `width` wide, and a line's height.
pub(crate) fn foot_lines(ctx: &egui::Context, text: &str, s: f32, width: f32) -> (usize, f32) {
    let p = ctx.layer_painter(egui::LayerId::background());
    let mut job = egui::text::LayoutJob::simple(
        text.to_string(),
        FontId::new(14.0 * s, FontFamily::Proportional),
        theme::TEXT_DIM,
        width,
    );
    job.wrap.max_rows = usize::MAX;
    let g = p.layout_job(job);
    let one = p.layout_no_wrap("Ag".to_string(), FontId::new(14.0 * s, FontFamily::Proportional), theme::TEXT_DIM);
    (g.rows.len(), one.size().y)
}

/// Every help line the rows of `tab` can show as the page is now, for
/// sizing its footer (a dry run of the rows, drawing nothing).
pub(crate) fn tab_helps(
    ctx: &egui::Context,
    tab: Tab,
    settings: &GameSettings,
    fullscreen: bool,
    view: &View,
) -> Vec<String> {
    let mut idle = Focus::default();
    let mut rows = Rows::new(&mut idle, false);
    rows.dry = true;
    let (mut s, mut full) = (settings.clone(), fullscreen);
    let mut ui = egui::Ui::new(
        ctx.clone(),
        egui::Id::unique("remodel-help-dry"),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(Rect::from_min_size(egui::Pos2::ZERO, vec2(100.0, 100.0))),
    );
    tab_rows(
        &mut ui,
        &mut rows,
        tab,
        &mut s,
        &mut Prefs { fullscreen: &mut full, overlay: Some(&mut Default::default()), vrr: Some(&mut false) },
        view,
    );
    let mut helps = std::mem::take(&mut rows.helps);
    if tab == Tab::More {
        helps.push(FACTORY_ARMED.to_string());
    }
    helps
}

/// The sizes of a settings page's footer region, from what it holds.
struct SettingsFoot {
    /// The region's height, design points.
    extra_h: f32,
    /// Pixels: the top part (the line about the system with its button, or
    /// the note), the button's width, the text beside it.
    top_h: f32,
    btn_w: f32,
    text_w: f32,
}

impl SettingsFoot {
    /// The region as tall as the longest of `helps` (at most `HELP_MAX_LINES`),
    /// the page's note or the line about the system, with room between.
    fn measure(ctx: &egui::Context, s: f32, game: &str, scoped: bool, note: &str, helps: &[String]) -> SettingsFoot {
        let width = FOOT_TEXT_W * s;
        let lines = helps.iter().map(|h| foot_lines(ctx, h, s, width).0).max().unwrap_or(1);
        let (_, line_h) = foot_lines(ctx, "Ag", s, width);
        let help_h = lines.clamp(1, HELP_MAX_LINES) as f32 * line_h;
        let p = ctx.layer_painter(egui::LayerId::background());
        let btn_font = FontId::new(14.0 * s, theme::bold());
        let btn_w = p.layout_no_wrap("Reset all to system".to_string(), btn_font, theme::TEXT).size().x + 24.0 * s;
        let text_w = width - btn_w - 10.0 * s;
        let top_h = if scoped {
            // The longest the line gets (a count of two digits).
            let (n, _) = foot_lines(ctx, &differ_text(game, 10), s, text_w);
            (n.min(HELP_MAX_LINES) as f32 * line_h).max(FOOT_BTN_H * s)
        } else if note.is_empty() {
            0.0
        } else {
            foot_lines(ctx, note, s, width).0.min(HELP_MAX_LINES) as f32 * line_h
        };
        let gap = if top_h > 0.0 { FOOT_PAD * s } else { 0.0 };
        let extra_h = ((FOOT_PAD * s * 2.0 + top_h + gap + help_h) / s).ceil();
        SettingsFoot { extra_h, top_h, btn_w, text_w }
    }
}

/// The rows of a settings tab.
fn tab_rows(ui: &mut egui::Ui, rows: &mut Rows, tab: Tab, s: &mut GameSettings, prefs: &mut Prefs, view: &View) {
    match tab {
        Tab::Display => display_rows(ui, rows, s, prefs, view),
        Tab::Motion => motion_rows(ui, rows, s, view),
        Tab::Sound => sound_rows(ui, rows, s, view),
        Tab::More => more_rows(ui, rows, s, view),
    }
}

fn display_rows(ui: &mut egui::Ui, rows: &mut Rows, s: &mut GameSettings, prefs: &mut Prefs, view: &View) {
    let help = match view.shape.note {
        Some(n) => format!("{} {}", picture::SHAPE_HELP, n.text()),
        None => picture::SHAPE_HELP.to_string(),
    };
    rows.choose(
        ui,
        "Screen shape",
        &mut s.aspect,
        &[
            (crate::settings::Aspect::Four3, "4:3"),
            (crate::settings::Aspect::Wide169, "16:9"),
            (crate::settings::Aspect::Fit, "Fill the screen"),
        ],
        &help,
    );
    if s.aspect.wide() {
        rows.choose(
            ui,
            "HUD position",
            &mut s.hud_edges,
            &[(true, "At the edges"), (false, "Centred")],
            "Where the score, speed and other displays go on a wide screen: out at the edges, or together in the \
             middle as in the original.",
        );
    }
    rows.toggle(ui, "Fullscreen", &mut *prefs.fullscreen, "Fills the screen (F11 does the same, any time).");
    if let Some(o) = prefs.overlay.as_deref_mut() {
        use crate::overlay::{Corner, Mode};
        let modes: Vec<(Mode, &str)> = Mode::ALL.iter().map(|m| (*m, m.label())).collect();
        rows.choose(
            ui,
            "Performance overlay",
            &mut o.mode,
            &modes,
            "A readout over the game: frame rate against the game's, speed, the display's mode, and with Full a \
             frame-time graph and the audio's state. F7 cycles it while playing.",
        );
        let corners: Vec<(Corner, &str)> = Corner::ALL.iter().map(|c| (*c, c.label())).collect();
        rows.choose(
            ui,
            "Overlay corner",
            &mut o.corner,
            &corners,
            "Which top corner of the window the performance overlay sits in.",
        );
    }
    if let Some(v) = prefs.vrr.as_deref_mut() {
        rows.toggle(
            ui,
            "Variable refresh",
            v,
            "For a G-Sync or FreeSync display with it on in the desktop or driver, fullscreen: shows each game frame \
             once, at exact speed, so the display follows the game. Judders on a fixed-rate display.",
        );
    }
    if view.link == Some(2) {
        let list: Vec<(crate::link::Layout, &str)> = crate::link::Layout::ALL.iter().map(|l| (*l, l.label())).collect();
        rows.choose(
            ui,
            "Link play layout",
            &mut s.link_layout,
            &list,
            "Two players: side by side, stacked, or whichever gives each picture more room in this window. Three and \
             four players take quadrants.",
        );
    }
}

fn motion_rows(ui: &mut egui::Ui, rows: &mut Rows, s: &mut GameSettings, view: &View) {
    rows.toggle(
        ui,
        "Exact arcade speed",
        &mut s.exact,
        "The arcade board runs at 57.5 frames a second. Off shows one game frame per screen refresh: about 4% \
         fast, but smooth.",
    );
    // In a link or network game the picture's recording is fixed at the start
    // (the others would wait for a machine that changed): greyed, not changeable.
    let fixed = view.running || view.link.is_some();
    let was = rows.dim;
    rows.dim = was || fixed;
    let fixed_note = |help: &str| {
        if fixed {
            format!("{help} {}", fixed_session_note(view))
        } else {
            help.to_string()
        }
    };
    if !s.geo_chip {
        rows.toggle(
            ui,
            "Smooth motion",
            &mut s.smooth,
            &fixed_note("Draws in-between frames on screens faster than 60 Hz, a frame later."),
        );
    }
    let max = run_ahead_max(view.game);
    // What the game takes: a setting past that (from before, or another
    // game's) is the most, which is what the player runs (off for a game
    // with none, whose row is then not shown).
    if view.game.is_some() {
        s.run_ahead = s.run_ahead.min(max);
    }
    if run_ahead_shown(view.game) {
        let list: Vec<(u32, &str)> = RUN_AHEAD.iter().copied().filter(|(n, _)| *n <= max).collect();
        let help = run_ahead_help(view.game, view.run_ahead_dropped && !fixed, view.run_ahead_room, s.run_ahead);
        rows.choose(ui, "Run-ahead", &mut s.run_ahead, &list, &fixed_note(&help));
    }
    rows.dim = was;
}

fn sound_rows(ui: &mut egui::Ui, rows: &mut Rows, s: &mut GameSettings, view: &View) {
    // Only a game with a music board (the manifest says) has a second level;
    // the rest play everything on the sound board. No game (System
    // settings): both rows, for the games that have one.
    if view.game.is_some_and(|g| !g.has_music_board()) {
        rows.db(
            ui,
            "Volume",
            &mut s.sfx_db,
            (-20.0, 20.0),
            "This game plays its music on the same sound chip as its effects, so they share one level, in dB.",
        );
    } else {
        rows.db(
            ui,
            "Effects",
            &mut s.sfx_db,
            (-20.0, 20.0),
            "The level of the sound board: effects and announcer, in dB.",
        );
        rows.db(ui, "Music", &mut s.music_db, (-30.0, 10.0), "The level of the music board, in dB.");
    }
    if view.link.is_some() {
        let list: Vec<(crate::link::Audio, &str)> = crate::link::Audio::ALL.iter().map(|a| (*a, a.label())).collect();
        rows.choose(
            ui,
            "Link play sound",
            &mut s.link_audio,
            &list,
            "Which machines you hear. Player 1 loudest keeps the others quiet behind it; All equal mixes them; \
             Spread pans them left to right; Player 1 only turns the other sound boards off, saving CPU time.",
        );
    }
}

fn more_rows(ui: &mut egui::Ui, rows: &mut Rows, s: &mut GameSettings, view: &View) {
    if view.game.and_then(|g| crate::link::play_for(g.id)).is_some_and(|p| p.free_play.is_some()) {
        let list: Vec<(crate::link::FreePlay, &str)> =
            crate::link::FreePlay::ALL.iter().map(|f| (*f, f.label())).collect();
        rows.choose(
            ui,
            "Free play",
            &mut s.free_play,
            &list,
            "Start a game without coins, from the next start. Link play only (the default) leaves a single game as \
             the arcade has it. In a network game the host's choice counts.",
        );
    }
    if view.game.is_some_and(|g| crate::link::play_for(g.id).is_some()) {
        rows.choose(
            ui,
            "Input delay (hosting)",
            &mut s.net_delay,
            &[
                (0, "Automatic"),
                (1, "1 frame"),
                (2, "2 frames"),
                (3, "3 frames"),
                (4, "4 frames"),
                (5, "5 frames"),
                (6, "6 frames"),
            ],
            "For network games you host, from the next game. Automatic follows the network (sharp; or \
             --net-delay smooth). A number fixes it: more frames, fewer holds, later controls.",
        );
    }
    rows.choose(
        ui,
        "Geometrizer",
        &mut s.geo_chip,
        &[(false, "Native"), (true, "The game's chip")],
        "Takes effect the next time a game starts. Native is faster and needed for smooth motion, temporal \
         anti-aliasing and smooth lighting; the chip runs the game's own program.",
    );
    rows.toggle(
        ui,
        "Catalogue",
        &mut s.catalogue,
        "Takes effect the next time a game starts. Records the textures, tile patterns, 2D layouts and objects the \
         game shows into out/GAME/catalogue as you play: a map of its art for restyling.",
    );
    if s.pack {
        let mut list: Vec<(model2::enhance::TexFilter, &str)> = crate::settings::tex_filters(view.max_anisotropy)
            .iter()
            .filter_map(|(label, v)| model2::enhance::TexFilter::parse(v).map(|f| (f, *label)))
            .collect();
        if !list.iter().any(|o| o.0 == s.tex_filter) {
            list.push((s.tex_filter, "Not on this GPU"));
        }
        rows.choose(
            ui,
            "Texture filtering",
            &mut s.tex_filter,
            &list,
            "Of the texture pack's images: mipmaps stop the shimmer at a distance, anisotropic filtering adds \
             sharpness.",
        );
    }
    if view.game.is_some() && view.system.is_none() && !view.running {
        let (value, help) = if rows.factory_armed { ("Press again", FACTORY_ARMED) } else { ("", FACTORY_HELP) };
        rows.action = true;
        if rows.row(ui, "Factory settings", value, (false, false), help) == Step::Cycle {
            rows.factory = true;
        }
        rows.action = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_relief_off_the_list_is_a_custom_choice() {
        assert_eq!(custom_relief(gpu::Relief::default()), None);
        assert_eq!(custom_relief(gpu::Relief::Faithful), None);
        let r = gpu::Relief::parse("1.5").unwrap();
        assert_eq!(custom_relief(r).as_deref(), Some("custom (1.5)"));
    }

    /// The render resolution rows' choices for a picture's height, the
    /// most lines first; the board's multiples only while smaller than the
    /// picture; with temporal smoothing none under half.
    #[test]
    fn render_resolution_choices() {
        use gpu::RenderRes::{Board, Percent, Screen};
        use picture::render_choices;
        assert_eq!(render_choices(1080, false), [Screen, Percent(75), Board(2), Percent(67), Percent(50), Board(1)]);
        assert_eq!(render_choices(720, false), [Screen, Percent(75), Percent(67), Board(1), Percent(50)]);
        assert_eq!(
            render_choices(2160, false),
            [Screen, Board(5), Percent(75), Board(4), Percent(67), Board(3), Percent(50), Board(2), Board(1)]
        );
        // A picture of exactly the board's lines has no multiple.
        assert_eq!(render_choices(384, false), [Screen, Percent(75), Percent(67), Percent(50)]);
        // Temporal: nothing under 50%.
        assert_eq!(render_choices(1080, true), [Screen, Percent(75), Board(2), Percent(67), Percent(50)]);
        assert_eq!(render_choices(720, true), [Screen, Percent(75), Percent(67), Board(1), Percent(50)]);
        assert_eq!(
            render_choices(2160, true),
            [Screen, Board(5), Percent(75), Board(4), Percent(67), Board(3), Percent(50)]
        );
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
        /// A network game's menu (the game runs on under it).
        running: bool,
        /// A same-screen link game's machine count.
        link: Option<usize>,
        /// Started with `--game`, the launcher not yet shown.
        quit_row: bool,
        /// The game's cheats as the menu is shown them.
        cheats: Vec<CheatRow>,
        no_picture: bool,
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
                run_ahead_dropped: false,
                run_ahead_room: None,
                pack: None,
                materials: None,
                look: None,
                pad: Default::default(),
                link: None,
                running: false,
                quit_row: false,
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
                running: false,
                link: None,
                quit_row: false,
                rumble: Default::default(),
                pad: Default::default(),
                cheats: Vec::new(),
                no_picture: false,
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
                time: SystemTime::now(),
                made_by: Some("v0.9.0".into()),
                loads: true,
                thumb: None,
                cheats: Vec::new(),
            };
            let saves = [Some(saved), None, None, None, None];
            let view = View {
                playing: Some(self.game.title),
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
                inherit: self.inherit.as_ref(),
                system: None,
                run_ahead_dropped: self.dropped,
                run_ahead_room: None,
                pack: None,
                materials: None,
                look: self.look.as_ref(),
                pad: self.pad,
                link: self.link,
                running: self.running,
                quit_row: self.quit_row,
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
            let mut out = self.ctx.run_ui(input, |ui| {
                let prefs = Prefs { fullscreen, overlay: Some(overlay), vrr: Some(vrr) };
                actions.extend(menu.ui(ui.ctx(), s, prefs, &view, Some(&mut *b), navs));
            });
            out.textures_delta.clear();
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

        /// Into the old Settings pages, onto their first row.
        fn open_settings(&mut self) -> &mut Rig {
            self.menu.go_to(Page::Settings, Tab::Display);
            self.run(&[&[], &[]]);
            assert_eq!(self.menu.tab, Tab::Display);
            self
        }

        /// Into the Picture page, onto its first widget (the first style).
        fn open_picture(&mut self) -> &mut Rig {
            self.press(8, Nav::Down).run(&[&[Nav::Accept], &[]]);
            assert_eq!(self.menu.page, Page::Picture);
            self
        }

        /// Into the Advanced page, onto its first row.
        fn open_advanced(&mut self) -> &mut Rig {
            // Six styles, the Screen rows, the four Shape and frame rows, Compare, Advanced.
            self.open_picture().press(14, Nav::Down).run(&[&[Nav::Accept], &[], &[]]);
            assert_eq!(self.menu.page, Page::Advanced);
            self
        }

        /// Into the settings tab `t`.
        fn open_tab(&mut self, t: Tab) -> &mut Rig {
            self.open_settings();
            let n = Tab::ALL.iter().position(|x| *x == t).unwrap();
            self.press(n, Nav::NextGroup);
            self.frame(&[], Vec::new());
            assert_eq!(self.menu.tab, t);
            self
        }

        fn names(&self) -> Vec<&'static str> {
            names(&self.actions)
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
                Action::ResetOwn => "reset-own",
                Action::ResetKeys(_) => "reset-keys",
                Action::SetFolder(..) => "set-folder",
                Action::Reset => "reset",
                Action::Operator => "operator",
                Action::Factory => "factory",
                Action::Photo => "photo",
                Action::Players => "players",
                Action::Swap => "swap",
                Action::Cheat(_) => "cheat",
                Action::Bindings => "bindings",
                Action::TestRumble(_) => "test-rumble",
                Action::Quit => "quit",
            })
            .collect()
    }

    #[test]
    fn opens_on_resume() {
        for nav in [Nav::Accept, Nav::Start, Nav::Back] {
            let mut r = Rig::new("topskatr");
            r.run(&[&[nav]]);
            assert_eq!(r.names(), ["resume"], "{nav:?}");
        }
    }

    /// A game with a second player's controls has a Players row after Reset game, which asks
    /// for the Players screen; a game of one player's has none.
    #[test]
    fn the_pause_menu_of_a_cabinet_of_two_offers_the_players_screen() {
        let mut r = Rig::new("vf2");
        // Resume, Quick save, Quick load, Save slots, Photo mode, Players.
        r.press(5, Nav::Down).run(&[&[Nav::Accept], &[]]);
        assert_eq!(r.names(), ["players"]);
        let mut r = Rig::new("vf2");
        r.frame(&[], Vec::new());
        assert!(r.shows("Players"), "{:?}", r.texts);
        let r = Rig::new("topskatr");
        assert!(!r.shows("Players"), "{:?}", r.texts);
    }

    /// A network game's menu offers no photo mode (it would hold up the
    /// others) and no Players screen.
    #[test]
    fn a_network_games_menu_has_no_photo_mode() {
        let mut r = Rig::new("vf2");
        r.frame(&[], Vec::new());
        assert!(r.shows("Photo mode"), "{:?}", r.texts);
        r.running = true;
        r.frame(&[], Vec::new());
        assert!(!r.shows("Photo mode"), "{:?}", r.texts);
        assert!(!r.shows("Players"), "{:?}", r.texts);
        assert!(r.shows("Resume"), "{:?}", r.texts);
    }

    /// Two controllers of one model with different uses can be exchanged, only then.
    #[test]
    fn the_swap_row_is_there_for_two_of_one_model_only() {
        let mut r = Rig::new("von");
        assert!(!r.shows("Swap the two controllers"), "{:?}", r.texts);
        r.menu.swap = Some("Example Arcade Stick".into());
        r.frame(&[], Vec::new());
        assert!(r.shows("Swap the two controllers") && r.shows("Example Arcade Stick"), "{:?}", r.texts);
        // It is the last row, after Report a problem, and a pad reaches it.
        let reached = (5..20).any(|n| {
            let mut r = Rig::new("von");
            r.menu.swap = Some("Example Arcade Stick".into());
            r.press(n, Nav::Down).run(&[&[Nav::Accept]]);
            r.names() == ["swap"]
        });
        assert!(reached);
    }

    /// A game with a poke table of cheats has a Cheats row after Photo mode,
    /// saying how many are on; a game without has none.
    #[test]
    fn the_cheats_row_is_there_for_a_game_with_a_table_only() {
        let r = Rig::new("topskatr");
        assert!(!r.shows("Cheats"), "{:?}", r.texts);
        let mut r = Rig::with_cheats("topskatr");
        assert!(r.shows("Cheats") && r.shows("off ›"), "{:?}", r.texts);
        r.cheats[0].on = true;
        r.frame(&[], Vec::new());
        assert!(r.shows("1 on ›") && !r.shows("off ›"), "{:?}", r.texts);
        // Resume, Quick save, Quick load, Save slots, Photo mode, Cheats: opens its page.
        let mut r = Rig::with_cheats("topskatr");
        r.press(5, Nav::Down).run(&[&[Nav::Accept], &[]]);
        assert_eq!(r.menu.page, Page::Cheats);
        assert!(r.actions.is_empty());
        assert!(r.shows("Time never runs out") && r.shows("off each time a game starts"), "{:?}", r.texts);
        assert!(r.shows("never changes the game's own settings or EEPROM"), "{:?}", r.texts);
        // Reset game follows it on the pause menu.
        let mut r = Rig::with_cheats("topskatr");
        r.press(6, Nav::Down).run(&[&[Nav::Accept], &[Nav::Accept]]);
        assert_eq!(r.names(), ["reset"]);
    }

    /// A row toggles its cheat (the action names its index), and B goes back
    /// to the pause menu.
    #[test]
    fn cheats_toggle_from_their_page() {
        let mut r = Rig::with_cheats("topskatr");
        r.press(5, Nav::Down).run(&[&[Nav::Accept], &[], &[Nav::Accept]]);
        assert!(matches!(r.actions[..], [Action::Cheat(0)]), "{:?}", r.names());
        r.actions.clear();
        r.run(&[&[Nav::Back]]);
        assert_eq!(r.menu.page, Page::Pause);
        assert!(r.actions.is_empty(), "back leaves it as it is");
    }

    /// In a network game the row is there but greyed, with why, and cannot be
    /// opened.
    #[test]
    fn cheats_are_greyed_in_a_network_game() {
        let mut r = Rig::with_cheats("topskatr");
        r.running = true;
        r.frame(&[], Vec::new());
        assert!(r.shows("Cheats") && r.shows("Not in a network game"));
        r.press(1, Nav::Down).run(&[&[Nav::Accept]]);
        assert_ne!(r.menu.page, Page::Cheats);
        // Asked for anyway (a page left open when a game started): back to the menu.
        r.menu.page = Page::Cheats;
        r.frame(&[], Vec::new());
        assert_eq!(r.menu.page, Page::Pause);
    }

    #[test]
    fn a_game_started_from_the_command_line_can_quit_from_its_menu() {
        // Quit reModel takes Back to games' place, which moves down one.
        let at = |downs: usize| {
            let mut r = Rig::new("topskatr");
            r.quit_row = true;
            r.press(downs, Nav::Down).run(&[&[Nav::Accept], &[]]);
            r
        };
        assert_eq!(at(7).names(), ["quit"]);
        assert_eq!(at(8).names(), ["games"]);
        assert_eq!(at(9).menu.page, Page::Picture);
        // From the launcher: no Quit row while playing.
        let mut r = Rig::new("topskatr");
        r.frame(&[], Vec::new());
        assert!(!r.shows("Quit reModel"));
        r.quit_row = true;
        r.frame(&[], Vec::new());
        assert!(r.shows("Quit reModel"));
    }

    #[test]
    fn the_pause_menu_lists_what_to_do_then_the_settings() {
        // Resume, Quick save, Quick load, Save slots, Photo mode, Reset
        // game, Operator menu, Back to games; then Picture, Controls,
        // Settings.
        let at = |downs: usize| {
            let mut r = Rig::new("topskatr");
            r.press(downs, Nav::Down).run(&[&[Nav::Accept], &[]]);
            r
        };
        assert_eq!(at(1).names(), ["save"]);
        assert_eq!(at(2).names(), ["load"]);
        assert_eq!(at(3).menu.page, Page::SaveLoad);
        assert_eq!(at(4).names(), ["photo"]);
        assert_eq!(at(7).names(), ["games"]);
        assert_eq!(at(8).menu.page, Page::Picture);
        assert!(at(9).menu.on_controls());
        assert_eq!(at(10).menu.page, Page::Pages);
        // Report a problem, under HELP, is the last row.
        for downs in [11, 30] {
            assert_eq!(at(downs).menu.page, Page::Report, "{downs}");
        }
    }

    #[test]
    fn help_has_report_a_problem_and_its_pages_follow() {
        use super::report::Step;
        let mut r = Rig::new("topskatr");
        // The last row, in a HELP group under SETTINGS.
        r.run(&[&[]]);
        assert!(r.shows("HELP") && r.shows("Report a problem"));
        r.press(11, Nav::Down).run(&[&[Nav::Accept], &[]]);
        assert_eq!(r.menu.page, Page::Report);
        assert!(r.shows("WHAT WENT WRONG"));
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
        // Back goes to the kinds, and Back from there to the pause menu.
        r.run(&[&[Nav::Back], &[]]);
        assert_eq!(r.menu.report.step, Step::Kind);
        r.run(&[&[Nav::Back], &[]]);
        assert_eq!(r.menu.page, Page::Pause);
    }

    #[test]
    fn the_controls_kind_runs_the_controller_check() {
        use super::report::Step;
        let mut r = Rig::new("topskatr");
        r.press(12, Nav::Down).run(&[&[Nav::Accept], &[]]);
        // Controls or input, then Next.
        r.press(4, Nav::Down).run(&[&[Nav::Accept], &[]]);
        r.press(2, Nav::Down).run(&[&[Nav::Accept], &[], &[]]);
        assert_eq!(r.menu.report.step, Step::Check);
        assert!(r.menu.checking());
        assert!(r.shows("CONTROLLER CHECK") && r.shows("Clear counters") && r.shows("Raw events"));
        assert!(crate::inputcheck::with(|l| l.on), "the counters run while the page is up");
        // Every button is the check's: only Back leaves, to the report.
        r.run(&[&[Nav::Accept], &[Nav::Down], &[]]);
        assert!(r.menu.checking());
        r.run(&[&[Nav::Back], &[]]);
        assert!(!r.menu.checking() && r.menu.report.step == Step::Items);
        assert!(!crate::inputcheck::with(|l| l.on));
    }

    #[test]
    fn system_settings_end_with_help_and_report_a_problem() {
        let game = romset::games::find("topskatr").unwrap();
        let mut menu = Menu { open: true, system: true, ..Default::default() };
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut s = GameSettings::default();
        let mut fullscreen = false;
        let sv = SystemView::default();
        let mut run = |menu: &mut Menu, navs: &[Nav]| {
            let view = View {
                playing: None,
                game: Some(game),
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
                system: Some(&sv),
                run_ahead_dropped: false,
                run_ahead_room: None,
                pack: None,
                materials: None,
                look: None,
                pad: Default::default(),
                link: None,
                running: false,
                quit_row: false,
                rumble: Default::default(),
                cheats: &[],
                picture: None,
                keeps: Keeps::default(),
            };
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                menu.ui(
                    ui.ctx(),
                    &mut s,
                    Prefs { fullscreen: &mut fullscreen, overlay: None, vrr: None },
                    &view,
                    None,
                    navs,
                );
            });
            out.textures_delta.clear();
            out.shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(t) => Some(t.galley.text().to_string()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        run(&mut menu, &[]);
        let texts = run(&mut menu, &[]);
        assert!(texts.iter().any(|t| t == "HELP") && texts.iter().any(|t| t == "Report a problem"), "{texts:?}");
        // The eight pages, then Report a problem.
        for _ in 0..8 {
            run(&mut menu, &[Nav::Down]);
        }
        run(&mut menu, &[Nav::Accept]);
        let texts = run(&mut menu, &[]);
        assert_eq!(menu.page, Page::Report);
        assert!(texts.iter().any(|t| t.contains("WHAT WENT WRONG")), "{texts:?}");
        // On to the files: no game's settings or perf log.
        for _ in 0..6 {
            run(&mut menu, &[Nav::Down]);
        }
        run(&mut menu, &[Nav::Accept]);
        let texts = run(&mut menu, &[]);
        assert!(texts.iter().any(|t| t == "system.txt"), "{texts:?}");
        assert!(!texts.iter().any(|t| t == "settings.txt" || t == "perf.log"), "{texts:?}");
    }

    /// The Esc menu with every optional row showing (Cheats, Players, Operator menu, Quit reModel)
    /// fits the 720-point panel's body without scrolling down to its HELP group: everything above
    /// it is on screen at rest, and the group (a header and a row) is a scroll away.
    #[test]
    fn the_pause_menu_with_every_row_fits_at_720() {
        let id = romset::games::ALL
            .iter()
            .find(|g| !romset::pokes::cheats(g).is_empty() && crate::seats::cabinet_players(&g.controls) > 1)
            .expect("a game with cheats and two players")
            .id;
        let mut r = Rig::with_cheats(id);
        r.size = egui::vec2(1280.0, 720.0);
        r.quit_row = true;
        r.run(&[&[], &[]]);
        for row in ["Cheats", "Players", "Operator menu", "Quit reModel", "Settings"] {
            assert!(r.shows(row), "{row}: {:?}", r.texts);
        }
        let (content, view) = crate::focus::list_extent(&r.ctx, "pause").expect("the list was drawn");
        let help = 68.0; // the HELP header, its spacing and one row
        assert!(content <= view + help, "the Esc menu's rows are {content} points in a view of {view}");
        assert!(r.shows("Report a problem"), "the HELP row: {:?}", r.texts);
    }

    /// Every help line of the settings pages runs to at most four lines at the panel's width, in
    /// the theme's font: past that it would cover the hint bar. Detail belongs in docs/play.md.
    #[test]
    fn every_settings_help_fits_in_four_lines() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))),
            ..Default::default()
        };
        let sysview = SystemView::default();
        let mut long: Vec<String> = Vec::new();
        let mut checked = 0;
        let mut out = ctx.run_ui(input, |ui| {
            let ctx = ui.ctx().clone();
            let mut check = |text: &str, long: &mut Vec<String>| {
                checked += 1;
                let n = foot_lines(&ctx, text, 1.0, FOOT_TEXT_W).0;
                if n > HELP_MAX_LINES && !long.iter().any(|l| l.ends_with(text)) {
                    long.push(format!("{n} lines: {text}"));
                }
            };
            for game in romset::games::ALL {
                if romset::games::playable(game.id).is_none() {
                    continue;
                }
                let rig = Rig::new(game.id);
                for (link, dropped, room, system) in [
                    (None, false, None, false),
                    (Some(2), true, Some(0), false),
                    (Some(4), false, Some(1), false),
                    (None, true, Some(3), true),
                ] {
                    let mut view = rig.view_for_test();
                    view.link = link;
                    view.run_ahead_dropped = dropped;
                    view.run_ahead_room = room;
                    view.system = system.then_some(&sysview);
                    // (Switched off, run-ahead is off.)
                    let ra = |n: u32| if dropped { 0 } else { n };
                    for settings in [
                        GameSettings::default(),
                        GameSettings { aspect: Aspect::Four3, pack: true, run_ahead: ra(3), ..Default::default() },
                        GameSettings { geo_chip: true, run_ahead: ra(9), ..Default::default() },
                    ] {
                        for tab in Tab::ALL {
                            for help in tab_helps(&ctx, tab, &settings, false, &view) {
                                check(&help, &mut long);
                            }
                        }
                    }
                }
            }
            for kind in [controls::Tuned::Stick, controls::Tuned::Steer, controls::Tuned::Pedal] {
                check(kind.help(), &mut long);
            }
            for help in [steering::FEEL_HELP, steering::RATE_HELP] {
                check(help, &mut long);
            }
            check(FACTORY_HELP, &mut long);
            check(FACTORY_ARMED, &mut long);
        });
        out.textures_delta.clear();
        assert!(checked > 100, "{checked} lines checked");
        assert!(long.is_empty(), "help over {HELP_MAX_LINES} lines:\n{}", long.join("\n"));
    }

    /// The help the Advanced page and the Picture page's Screen rows show under the focused row runs
    /// to at most four lines in the room it has (the panel less the list's padding and the row's).
    #[test]
    fn every_advanced_help_fits_in_four_lines() {
        let width = PANEL_W - 32.0 - 2.0 * crate::focus::LIST_PAD - 28.0;
        let mut texts: Vec<String> = Vec::new();
        let key = egui::Id::unique("adv-helps");
        for preset in Preset::ALL {
            for pack in [false, true] {
                // The Picture page (its Screen rows), then the Advanced page.
                for advanced in [false, true] {
                    let mut r = Rig::new("topskatr");
                    r.s.apply_preset(preset, Some(r.game));
                    r.s.pack = pack;
                    if advanced {
                        r.open_advanced();
                    } else {
                        r.open_picture();
                    }
                    r.frame(&[], Vec::new());
                    texts.extend(r.ctx.data(|d| d.get_temp::<Vec<String>>(key)).unwrap_or_default());
                }
            }
        }
        texts.sort();
        texts.dedup();
        assert!(texts.len() > 15, "{} help lines seen", texts.len());
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))),
            ..Default::default()
        };
        let mut long = Vec::new();
        let mut out = ctx.run_ui(input, |ui| {
            for text in &texts {
                let n = foot_lines(ui.ctx(), text, 1.0, width).0;
                if n > HELP_MAX_LINES {
                    long.push(format!("{n} lines: {text}"));
                }
            }
        });
        out.textures_delta.clear();
        assert!(long.is_empty(), "Advanced help over {HELP_MAX_LINES} lines:\n{}", long.join("\n"));
    }

    #[test]
    fn reset_game_asks_twice() {
        let mut r = Rig::new("topskatr");
        r.press(5, Nav::Down).run(&[&[Nav::Accept], &[]]);
        assert!(r.actions.is_empty(), "the first only asks");
        r.run(&[&[Nav::Accept]]);
        assert_eq!(r.names(), ["reset"]);
        // Moving the focus about does not disarm it.
        let mut r = Rig::new("topskatr");
        r.press(5, Nav::Down).run(&[&[Nav::Accept], &[Nav::Up], &[Nav::Down], &[Nav::Accept]]);
        assert_eq!(r.names(), ["reset"], "moving the focus doesn't");
        let mut r = Rig::new("topskatr");
        r.press(5, Nav::Down).run(&[&[Nav::Accept]]);
        r.menu.reset_armed = r.menu.reset_armed.map(|t| t - RESET_CONFIRM * 2);
        r.run(&[&[Nav::Accept]]);
        assert!(r.actions.is_empty(), "too late: it asks again");
    }

    #[test]
    fn operator_menu_asks_twice_after_reset_game() {
        let mut r = Rig::new("topskatr");
        r.press(6, Nav::Down).run(&[&[Nav::Accept], &[]]);
        assert!(r.actions.is_empty(), "the first only asks");
        assert!(r.shows("again to confirm"), "{:?}", r.texts);
        r.run(&[&[Nav::Accept]]);
        assert_eq!(r.names(), ["operator"]);
        // Moving the focus about does not disarm it, and the row is where Reset game ends.
        let mut r = Rig::new("topskatr");
        r.press(6, Nav::Down).run(&[&[Nav::Accept], &[Nav::Up], &[Nav::Down], &[Nav::Accept]]);
        assert_eq!(r.names(), ["operator"]);
        // Too late: it asks again.
        let mut r = Rig::new("topskatr");
        r.press(6, Nav::Down).run(&[&[Nav::Accept]]);
        r.menu.operator_armed = r.menu.operator_armed.map(|t| t - RESET_CONFIRM * 2);
        r.run(&[&[Nav::Accept]]);
        assert!(r.actions.is_empty());
        // Arming one disarms the other.
        let mut r = Rig::new("topskatr");
        r.press(5, Nav::Down).run(&[&[Nav::Accept], &[Nav::Down], &[Nav::Accept]]);
        assert!(r.actions.is_empty() && r.menu.reset_armed.is_none() && r.menu.operator_armed.is_some());
    }

    #[test]
    fn operator_menu_is_greyed_in_a_network_game_and_in_link_play() {
        let mut r = Rig::new("topskatr");
        r.running = true;
        r.run(&[&[]]);
        assert!(r.shows("Operator menu") && r.shows("Not in a network game"), "{:?}", r.texts);
        // Not reachable: the focus skips it, so a press never arms it.
        r.press(6, Nav::Down).run(&[&[Nav::Accept], &[Nav::Accept]]);
        assert!(!r.names().contains(&"operator"));
        assert!(r.menu.operator_armed.is_none());
    }

    #[test]
    fn factory_settings_is_on_more_and_asks_twice() {
        let mut r = Rig::new("topskatr");
        r.open_tab(Tab::More);
        assert!(r.shows("Factory settings"), "{:?}", r.texts);
        // It is the last row on More: down to it, A asks, A again does it.
        r.press(30, Nav::Down).run(&[&[Nav::Accept]]);
        assert!(r.actions.is_empty(), "the first only asks");
        assert!(r.menu.factory_armed.is_some());
        r.run(&[&[]]);
        assert!(r.shows("Press again") && r.shows(FACTORY_ARMED), "{:?}", r.texts);
        r.run(&[&[Nav::Accept]]);
        assert_eq!(r.names(), ["factory"]);
        assert!(r.menu.factory_armed.is_none());
        // Too late: it asks again.
        let mut r = Rig::new("topskatr");
        r.open_tab(Tab::More);
        r.press(30, Nav::Down).run(&[&[Nav::Accept]]);
        r.menu.factory_armed = r.menu.factory_armed.map(|t| t - RESET_CONFIRM * 2);
        r.run(&[&[Nav::Accept]]);
        assert!(r.actions.is_empty() && r.menu.factory_armed.is_some());
    }

    #[test]
    fn factory_settings_has_its_help_and_is_not_in_a_network_game_or_system_settings() {
        let mut r = Rig::new("topskatr");
        r.open_tab(Tab::More);
        r.press(30, Nav::Down).run(&[&[]]);
        assert!(r.shows("Puts the game's own settings"), "{:?}", r.texts);
        assert!(r.shows("Continue is cleared."), "{:?}", r.texts);
        let mut r = Rig::new("topskatr");
        r.open_tab(Tab::More);
        assert!(r.shows("Factory settings"));
        r.running = true;
        r.run(&[&[]]);
        assert!(!r.shows("Factory settings"));
    }

    #[test]
    fn save_and_load_slots() {
        let mut r = Rig::new("topskatr");
        // Down to Save slots, in. A on the quick slot (saved) selects it
        // and goes on to Load.
        r.press(3, Nav::Down).run(&[&[Nav::Accept], &[]]);
        assert_eq!(r.menu.page, Page::SaveLoad);
        r.run(&[&[Nav::Accept], &[Nav::Accept]]);
        assert!(matches!(&r.actions[..], [Action::Load(0)]));
        // Slot 1 is empty: A selects it and goes on to Save here (Load
        // can't be focused).
        let mut r = Rig::new("topskatr");
        r.press(3, Nav::Down).run(&[&[Nav::Accept], &[], &[Nav::Down], &[Nav::Accept], &[Nav::Accept]]);
        assert!(matches!(&r.actions[..], [Action::Save(1)]));
        assert_eq!(r.menu.slot_sel, 1);
        // B goes back to the pause menu, which B then closes.
        r.run(&[&[Nav::Back], &[]]);
        assert_eq!(r.menu.page, Page::Pause);
        r.run(&[&[Nav::Back]]);
        assert_eq!(r.names(), ["save", "resume"]);
    }

    #[test]
    fn thumbnails_become_textures_when_the_slots_page_opens() {
        let mut r = Rig::new("topskatr");
        // A picture just taken for the quick slot (saved), another for slot
        // 3 (not saved: dropped).
        r.menu.fresh_thumb(0, [2, 2], vec![200; 16]);
        r.menu.fresh_thumb(3, [2, 2], vec![200; 16]);
        r.menu.fresh_thumb(1, [2, 2], vec![200; 3]);
        assert!(r.menu.thumbs.is_empty(), "nothing is loaded before the page opens");
        r.press(3, Nav::Down).run(&[&[Nav::Accept], &[]]);
        assert_eq!(r.menu.page, Page::SaveLoad);
        assert!(r.menu.thumbs.contains_key(&0));
        assert!(!r.menu.thumbs.contains_key(&3) && !r.menu.thumbs.contains_key(&1));
        // Closing the menu frees them.
        r.menu.open = false;
        r.run(&[&[]]);
        assert!(r.menu.thumbs.is_empty());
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

    #[test]
    fn rows_change_with_left_and_right() {
        let mut r = Rig::new("topskatr");
        assert_eq!(r.s.aspect, Aspect::Fit);
        // Screen shape (4:3, 16:9, Fill the screen): left to 16:9, and on to 4:3, where the HUD
        // row goes (left again at the start of the choices does nothing); Right twice goes
        // back to Fill the screen.
        r.open_settings().run(&[&[Nav::Left]]);
        assert_eq!(r.s.aspect, Aspect::Wide169);
        r.run(&[&[Nav::Left]]);
        assert_eq!(r.s.aspect, Aspect::Four3);
        r.run(&[&[Nav::Left]]);
        assert_eq!(r.s.aspect, Aspect::Four3);
        r.run(&[&[Nav::Right], &[Nav::Right]]);
        assert_eq!(r.s.aspect, Aspect::Fit);
        r.run(&[&[Nav::Down], &[Nav::Right]]);
        assert!(!r.s.hud_edges, "At the edges is the first choice: right goes on to Centred");
    }

    #[test]
    fn hud_row_follows_the_aspect() {
        let mut r = Rig::new("topskatr");
        // Fill the screen: HUD position is the second row (centred with
        // right); the third is Fullscreen.
        r.open_settings().run(&[&[Nav::Down], &[Nav::Right], &[Nav::Down], &[Nav::Accept]]);
        assert!(!r.s.hud_edges);
        assert!(r.fullscreen);
        // 4:3: no HUD row; Fullscreen is the second.
        let mut r = Rig::new("topskatr");
        r.open_settings().run(&[&[Nav::Left], &[Nav::Left], &[Nav::Down], &[Nav::Accept]]);
        assert!(r.s.aspect == Aspect::Four3 && r.s.hud_edges);
    }

    /// The Picture page's Bezel rows: five, always there, in the same order
    /// (Screen shape, Frame, Edge glow, Frame lighting) whatever
    /// the game has; the first at ten stops down from the first style.
    /// Auto names the frame that is drawn, not the first file of the list (which may be
    /// one that cannot be a frame): the list's first only while the lookup runs.
    #[test]
    fn auto_names_the_frame_in_use() {
        let label = |files: &[&str], name: Option<&str>, loading: bool, art: bool| {
            let mut r = Rig::new("daytona");
            r.bezel_files = files.iter().map(|f| f.to_string()).collect();
            r.frame_name = name.map(str::to_string);
            r.frame_loading = loading;
            r.has_bezel = art;
            r.has_frame = name.is_some();
            r.open_picture().press(10, Nav::Down);
            r.run(&[&[]]);
            r.texts.clone()
        };
        let has = |t: &[String], s: &str| t.iter().any(|x| x.contains(s));
        // The first file failed to load; the second is drawn.
        let t = label(&["daytona.png", "daytona.webp"], Some("daytona.webp"), false, true);
        assert!(has(&t, "Auto (daytona.webp)") && !has(&t, "Auto (daytona.png)"), "{t:?}");
        // While the lookup runs, the first is the best guess.
        let t = label(&["daytona.png", "daytona.webp"], None, true, true);
        assert!(has(&t, "Auto (daytona.png)"), "{t:?}");
        // Done, with none usable: nothing of the player's is in use.
        let t = label(&["daytona.png"], None, false, true);
        assert!(has(&t, "Auto (strips)") && !has(&t, "Auto (daytona.png)"), "{t:?}");
        let t = label(&["daytona.png"], None, false, false);
        assert!(!has(&t, "daytona.png"), "{t:?}");
    }

    #[test]
    fn the_picture_page_has_four_shape_and_frame_rows() {
        // A game with no art and no frames: all four, and Frame says why.
        let mut r = Rig::new("daytona");
        r.open_picture();
        for row in ["Screen shape", "Frame", "Edge glow", "Frame lighting"] {
            assert!(r.shows(row), "{row}: {:?}", r.texts);
        }
        assert!(r.shows("No art found"), "{:?}", r.texts);
        // Built-in art only: Frame is Auto (strips); Left from Auto is Off,
        // and the rows that belong to the frame say so.
        let mut r = Rig::new("daytona");
        r.has_bezel = true;
        r.open_picture().press(10, Nav::Down);
        assert!(r.shows("Auto (strips)") && !r.shows("No art found"), "{:?}", r.texts);
        r.press(1, Nav::Left);
        assert!(!r.s.bezel);
        assert_eq!(r.s.get("bezel"), "false");
        r.run(&[&[]]);
        assert!(r.shows("Frame is off"), "{:?}", r.texts);
        r.press(1, Nav::Right);
        assert!(r.s.bezel && r.s.bezel_frame.is_empty());
        // Frames found for the game: Auto names the first; each is a choice.
        let mut r = Rig::new("daytona");
        r.bezel_files = vec!["kind-driving.png".into(), "default.png".into()];
        r.has_frame = true;
        r.frame_name = Some("kind-driving.png".into());
        r.open_picture().press(10, Nav::Down);
        assert!(r.shows("Auto (kind-driving.png)"), "{:?}", r.texts);
        r.press(1, Nav::Right);
        assert!(r.s.bezel && r.s.bezel_frame == "kind-driving.png", "{:?}", r.s.bezel_frame);
        r.press(1, Nav::Right);
        assert_eq!(r.s.bezel_frame, "default.png");
        r.press(3, Nav::Left);
        assert!(!r.s.bezel, "Off");
        // Frame fit, on the Advanced page: Follow picture, As made, Plain frame, No frame when wide
        // (with the frame on). Stretch frame is gone, and an old `stretch` reads as Follow picture.
        let mut r = Rig::new("daytona");
        r.bezel_files = vec!["kind-driving.png".into()];
        r.has_frame = true;
        r.open_advanced().press(11, Nav::Down);
        assert_eq!(r.s.bezel_wide, crate::bezel_frame::Wide::Follow, "the default is Follow picture");
        r.run(&[&[]]);
        assert!(r.shows("Frame fit") && r.shows("Follow picture"), "{:?}", r.texts);
        r.press(1, Nav::Right);
        assert_eq!(r.s.bezel_wide, crate::bezel_frame::Wide::AsMade);
        r.run(&[&[]]);
        assert!(r.shows("As made"));
        r.press(1, Nav::Right);
        assert_eq!(r.s.bezel_wide, crate::bezel_frame::Wide::Frame);
        r.run(&[&[]]);
        assert!(r.shows("Plain frame") && !r.shows("Stretch frame"));
        r.press(1, Nav::Right);
        assert_eq!(r.s.get("bezel_wide"), "hide");
        r.run(&[&[]]);
        assert!(r.shows("No frame when wide"));
        r.press(3, Nav::Right);
        assert_eq!(r.s.get("bezel_wide"), "hide", "the last choice");
        assert!(r.s.set("bezel_wide", "stretch"));
        assert_eq!(r.s.get("bezel_wide"), "follow", "a stored stretch is Follow picture");
        // A 720p window shows them too.
        let mut r = Rig::new("daytona");
        r.size = egui::vec2(1280.0, 720.0);
        r.bezel_files = vec!["kind-driving.png".into()];
        r.open_picture().press(10, Nav::Down);
        assert!(r.shows("Frame") && r.shows("Auto"), "{:?}", r.texts);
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
        assert_eq!(dims(&s, true, false), [None, None, None, Some("No frame file"), Some("No frame file")]);
        // A frame file: everything applies.
        assert_eq!(dims(&s, true, true), [None; 5]);
        // No art at all: Frame and Frame lighting say so; Edge glow never dims.
        assert_eq!(
            dims(&s, false, false),
            [Some("No art found"), None, Some("No art found"), Some("No frame file"), Some("No frame file")]
        );
        // No frame when wide: Side fill only.
        s.bezel_wide = Wide::Hide;
        assert_eq!(dims(&s, true, true), [None, None, None, None, Some("No frame when wide")]);
        // Frame off: the three that belong to it; the stored values are kept.
        s.bezel = false;
        s.edge_glow = crate::surround::Glow::On;
        let off = Some("Frame is off");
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

    /// Frame lighting's Auto names the level it comes to (Subtle with no
    /// suggestion), and the row is unavailable, with its reason, where the
    /// window's surface cannot be copied from.
    #[test]
    fn the_lighting_row_names_auto_and_says_when_it_is_unavailable() {
        let mut r = Rig::new("daytona");
        r.has_bezel = true;
        r.open_picture().press(10, Nav::Down);
        assert!(r.shows("Auto (Subtle)"), "{:?}", r.texts);
        let mut r = Rig::new("daytona");
        r.has_bezel = true;
        r.no_surface_copy = true;
        r.open_picture().press(10, Nav::Down);
        assert!(r.shows("Unavailable") && !r.shows("Auto (Subtle)"), "{:?}", r.texts);
        let mut v = r.view_for_test();
        v.has_bezel = true;
        v.no_surface_copy = true;
        let s = GameSettings::default();
        assert_eq!(picture::bezel_dims(&s, &v)[2], Some("Unavailable"));
        // Frame Off says so first: the surface is not what is wrong.
        let off = GameSettings { bezel: false, ..GameSettings::default() };
        assert_eq!(picture::bezel_dims(&off, &v)[2], Some("Frame is off"));
    }

    /// The Frame row's Auto names the strips when a frame is loaded but hidden
    /// for this picture (Frame fit: No frame when wide), since they are what is drawn.
    #[test]
    fn the_frame_row_names_the_strips_when_the_frame_is_hidden() {
        let mut r = Rig::new("daytona");
        r.has_bezel = true;
        r.has_frame = true;
        r.bezel_files = vec!["kind-driving.png".into()];
        r.frame_name = None;
        r.open_picture().press(10, Nav::Down);
        assert!(r.shows("Auto (strips)"), "{:?}", r.texts);
    }

    /// The Edge glow row: Auto by default, then On and Off, the key
    /// `edge_glow`; the Side fill row's Auto follows it, and Spill is
    /// called Glow.
    #[test]
    fn the_edge_glow_row_and_side_fill_auto() {
        use crate::bezel_frame::Fill;
        let mut r = Rig::new("daytona");
        r.bezel_files = vec!["kind-driving.png".into()];
        r.has_frame = true;
        use crate::surround::Glow;
        assert_eq!(r.s.edge_glow, Glow::Auto);
        assert_eq!(r.s.surround(), crate::surround::Mode::Art, "auto with no frame layers: art alone");
        assert_eq!(r.s.surround_for(true), crate::surround::Mode::Both, "auto with a frame that asks for layers");
        r.open_picture().press(11, Nav::Down).press(1, Nav::Right);
        assert_eq!(r.s.edge_glow, Glow::On);
        assert_eq!(r.s.get("edge_glow"), "on");
        assert_eq!(r.s.surround(), crate::surround::Mode::Both, "the frame over the glow");
        // Side fill (Advanced) names what Auto comes to under it.
        let fill_label = |glow: Glow| {
            let mut a = Rig::new("daytona");
            a.bezel_files = vec!["kind-driving.png".into()];
            a.has_frame = true;
            a.s.edge_glow = glow;
            a.open_advanced().press(12, Nav::Down).run(&[&[]]);
            (a.shows("Auto (Glow)"), a.shows("Auto (Dark)"))
        };
        assert_eq!(fill_label(Glow::On), (true, false));
        assert_eq!(fill_label(Glow::Auto), (false, true));
        r.press(1, Nav::Left);
        assert!(r.s.edge_glow == Glow::Auto && r.s.surround() == crate::surround::Mode::Art);
        r.press(2, Nav::Right);
        assert_eq!(r.s.edge_glow, Glow::Off);
        assert_eq!(r.s.surround_for(true), crate::surround::Mode::Art, "off ignores the frame's layers");
        // The sidecar's own fill is what Auto names.
        let mut r = Rig::new("daytona");
        r.bezel_files = vec!["kind-driving.png".into()];
        r.has_frame = true;
        r.fill_hint = Some(Fill::Spill);
        r.open_advanced().press(12, Nav::Down).run(&[&[]]);
        assert!(r.shows("Auto (Glow)"), "{:?}", r.texts);
        assert!(crate::settings::BEZEL_KEYS.contains(&"edge_glow"));
        // Frame Off and glow on is the glow alone; neither is nothing.
        let mut s = GameSettings { bezel: false, edge_glow: Glow::On, ..GameSettings::default() };
        assert_eq!(s.surround(), crate::surround::Mode::Spill);
        s.edge_glow = Glow::Off;
        assert_eq!(s.surround(), crate::surround::Mode::Off);
    }

    /// The Side fill row: Auto, Dark, Glow, and Wings only with a wing
    /// loaded; Auto can be had again; dimmed (no arrows) with Frame off.
    #[test]
    fn the_picture_page_has_the_side_fill_row() {
        use crate::bezel_frame::Fill;
        let rig = |wings: bool| {
            let mut r = Rig::new("daytona");
            r.bezel_files = vec!["kind-driving.png".into()];
            r.has_frame = true;
            r.has_wings = wings;
            r
        };
        let mut r = rig(false);
        r.open_advanced().press(12, Nav::Down).press(1, Nav::Right);
        assert_eq!(r.s.bezel_fill, Some(Fill::Dark));
        r.press(1, Nav::Right);
        assert_eq!(r.s.get("bezel_fill"), "spill");
        r.run(&[&[]]);
        assert!(r.shows("Glow"), "{:?}", r.texts);
        r.press(2, Nav::Right);
        assert_ne!(r.s.bezel_fill, Some(Fill::Wings), "no wing loaded: no Wings choice");
        r.press(5, Nav::Left);
        assert_eq!(r.s.bezel_fill, None, "Auto again");
        assert!(crate::settings::BEZEL_KEYS.contains(&"bezel_fill"));
        // With a wing, Wings is the last choice.
        let mut r = rig(true);
        r.open_advanced().press(12, Nav::Down).press(3, Nav::Right);
        assert_eq!(r.s.bezel_fill, Some(Fill::Wings));
        // A dimmed row has no arrows: stepping it changes nothing, and what
        // it holds is kept.
        let mut r = rig(true);
        r.s.bezel_fill = Some(Fill::Dark);
        r.s.bezel = false;
        r.open_advanced().press(12, Nav::Down).press(2, Nav::Right);
        assert_eq!(r.s.bezel_fill, Some(Fill::Dark));
        assert!(r.shows("Frame is off"), "{:?}", r.texts);
        let mut r = rig(true);
        r.s.bezel_wide = crate::bezel_frame::Wide::Hide;
        r.open_advanced().press(12, Nav::Down).press(1, Nav::Right);
        assert_eq!(r.s.bezel_fill, None);
        assert!(r.shows("No frame when wide"), "{:?}", r.texts);
    }

    /// The Frame lighting row: Auto first (the frame's suggestion, else
    /// Subtle), then the levels; Auto can be had again; dimmed with no art
    /// or with Frame off, and there for the built-in strips.
    #[test]
    fn the_picture_page_has_the_frame_lighting_row() {
        use crate::bezel_frame::Lighting;
        let mut r = Rig::new("daytona");
        r.has_bezel = true;
        r.open_picture().press(12, Nav::Down);
        assert!(r.shows("Auto"), "{:?}", r.texts);
        assert_eq!((r.s.lighting, r.s.get("lighting")), (None, "auto".to_string()));
        r.press(1, Nav::Right);
        assert_eq!(r.s.lighting, Some(Lighting::Off));
        r.press(3, Nav::Right);
        assert_eq!(r.s.lighting, Some(Lighting::Showroom));
        r.press(4, Nav::Left);
        assert_eq!(r.s.lighting, None, "Auto again");
        assert!(crate::settings::BEZEL_KEYS.contains(&"lighting"));
        // Edge glow alone (Frame off): nothing to light.
        let mut r = Rig::new("daytona");
        r.has_bezel = true;
        r.s.bezel = false;
        r.s.edge_glow = crate::surround::Glow::On;
        r.open_picture().press(12, Nav::Down).press(1, Nav::Right);
        assert_eq!(r.s.lighting, None);
        assert!(r.shows("Frame is off"), "{:?}", r.texts);
        // Strips with Edge glow on: the strips are drawn, lit.
        let mut r = Rig::new("daytona");
        r.has_bezel = true;
        r.s.edge_glow = crate::surround::Glow::On;
        r.open_picture().press(12, Nav::Down).press(1, Nav::Right);
        assert_eq!(r.s.lighting, Some(Lighting::Off));
    }

    #[test]
    fn tabs_switch_with_the_shoulder_buttons_and_keys() {
        let mut r = Rig::new("topskatr");
        r.open_settings();
        assert_eq!(r.menu.tab, Tab::Display);
        r.run(&[&[Nav::NextGroup], &[Nav::NextGroup]]);
        assert_eq!(r.menu.tab, Tab::Sound);
        r.run(&[&[Nav::PrevGroup]]);
        assert_eq!(r.menu.tab, Tab::Motion);
        // Round the ends.
        r.run(&[&[Nav::PrevGroup], &[Nav::PrevGroup]]);
        assert_eq!(r.menu.tab, Tab::More);
        r.run(&[&[Nav::NextGroup]]);
        assert_eq!(r.menu.tab, Tab::Display);
        // The keyboard: E and Tab forward, Q and Shift+Tab back.
        let key = |k: egui::Key, shift: bool| egui::Event::Key {
            key: k,
            physical_key: Some(k),
            pressed: true,
            repeat: false,
            modifiers: if shift { egui::Modifiers::SHIFT } else { egui::Modifiers::NONE },
        };
        r.frame(&[], vec![key(egui::Key::E, false)]);
        assert_eq!(r.menu.tab, Tab::Motion);
        r.frame(&[], vec![key(egui::Key::Tab, false)]);
        assert_eq!(r.menu.tab, Tab::Sound);
        r.frame(&[], vec![key(egui::Key::Q, false)]);
        r.frame(&[], vec![key(egui::Key::Tab, true)]);
        assert_eq!(r.menu.tab, Tab::Display);
        // The arrow keys move and change a row like the pad's d-pad.
        r.frame(&[], vec![key(egui::Key::ArrowLeft, false)]);
        assert_eq!(r.s.aspect, Aspect::Wide169);
        assert!(!r.menu.pad_used, "the keyboard isn't the pad");
        assert!(r.menu.keys_used);
    }

    #[test]
    fn sound_rows_are_in_decibels() {
        let mut r = Rig::new("topskatr");
        let (sfx, music) = (r.s.sfx_db, r.s.music_db);
        // Effects: right three, left one; music: left one.
        r.open_tab(Tab::Sound).press(3, Nav::Right).press(1, Nav::Left);
        r.run(&[&[Nav::Down], &[Nav::Left]]);
        assert_eq!((r.s.sfx_db, r.s.music_db), (sfx + 2.0, music - 1.0));
    }

    #[test]
    fn music_row_only_for_games_with_a_music_board() {
        // topskatr (DSB2) has Effects and Music; daytona plays all on the SCSP.
        let mut r = Rig::new("topskatr");
        r.open_tab(Tab::Sound);
        let (sfx, music) = (r.s.sfx_db, r.s.music_db);
        r.run(&[&[Nav::Down], &[Nav::Left]]);
        assert_eq!((r.s.sfx_db, r.s.music_db), (sfx, music - 1.0), "Music is the second row");
        let mut r = Rig::new("daytona");
        r.open_tab(Tab::Sound);
        let (sfx, music) = (r.s.sfx_db, r.s.music_db);
        r.run(&[&[Nav::Left], &[Nav::Down], &[Nav::Left]]);
        assert_eq!(r.s.music_db, music, "daytona has no Music row to land on");
        assert!(r.s.sfx_db < sfx, "its one row, Volume, is the first");
    }

    #[test]
    fn music_board_comes_from_the_manifest() {
        let has = |id| romset::games::playable(id).is_some_and(|g| g.has_music_board());
        assert!(has("topskatr") && has("stcc"));
        assert!(!has("hotd") && !has("daytona") && !has("vcop"));
    }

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

    /// A game's scope: its rows are the system's (dim, tagged "System") or
    /// its own; changing one makes it the game's, X gives it back, and the
    /// footer counts them and resets them all. No switch of scope anywhere.
    #[test]
    fn a_games_rows_are_the_systems_or_its_own() {
        let inherit = |own: &[&str]| {
            let mut i = Inherit {
                system: GameSettings::default(),
                own: [false; KEYS.len()],
                differ: own.len(),
                origins: [crate::settings::Source::Default; KEYS.len()],
            };
            for k in own {
                i.own[KEYS.iter().position(|x| x == k).unwrap()] = true;
            }
            i
        };
        for t in Tab::ALL {
            let mut r = Rig::new("topskatr");
            r.inherit = Some(inherit(&[]));
            r.open_tab(t);
            assert!(r.shows("Top Skater uses the system settings."), "{t:?}: {:?}", r.texts);
            assert!(r.shows("Reset all to system") && !r.shows("Applies to") && !r.shows("All games"));
        }
        // Display: Screen shape is the game's own (the system has 4:3 in this
        // test: "System: 4:3" beside it), the HUD and the rest inherited.
        let mut r = Rig::new("topskatr");
        let mut i = inherit(&["wide"]);
        i.system.aspect = Aspect::Four3;
        r.inherit = Some(i);
        r.s.aspect = Aspect::Fit;
        r.open_tab(Tab::Display);
        assert!(r.shows("System: 4:3"), "{:?}", r.texts);
        assert!(r.shows("Top Skater"), "the game's tag: {:?}", r.texts);
        assert!(r.shows("System"), "the inherited rows' tag");
        assert!(r.shows("1 of Top Skater's settings differs from the system."), "{:?}", r.texts);
        // X on the focused (own) row hands it back; on another it does nothing.
        r.run(&[&[Nav::Saves]]);
        assert!(r.actions.iter().any(|a| matches!(a, Action::ResetKeys(k) if k == &["wide"])), "{:?}", r.names());
        let mut r2 = Rig::new("topskatr");
        r2.inherit = Some(inherit(&["wide"]));
        r2.open_tab(Tab::Display).press(1, Nav::Down).run(&[&[Nav::Saves]]);
        assert!(r2.names().is_empty(), "{:?}", r2.names());
        // Reset all to system, from the footer.
        let mut r3 = Rig::new("topskatr");
        r3.inherit = Some(inherit(&["wide"]));
        r3.open_tab(Tab::Display).press(60, Nav::Down).run(&[&[Nav::Accept]]);
        assert_eq!(r3.names(), ["reset-own"]);
        // Keyboard: Delete is X.
        let mut r4 = Rig::new("topskatr");
        r4.inherit = Some(inherit(&["wide"]));
        r4.open_tab(Tab::Display);
        r4.frame(
            &[],
            vec![egui::Event::Key {
                key: egui::Key::Delete,
                physical_key: Some(egui::Key::Delete),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert_eq!(r4.names(), ["reset-keys"]);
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

    /// The styles, from the pad: a card each (Arcade original, Sharp, Smooth
    /// modern, CRT, Comic, Custom), Compare, Advanced.
    #[test]
    fn choosing_a_style_sets_its_rows() {
        let mut r = Rig::new("topskatr");
        assert_eq!(r.s.preset, Preset::Original);
        r.open_picture().press(1, Nav::Down).press(1, Nav::Accept);
        assert_eq!((r.s.preset, r.s.aa, r.s.tex_filter), (Preset::Sharp, 4, model2::enhance::TexFilter::Mip));
        assert_eq!((r.s.temporal, r.s.depth, r.s.shading), (false, false, gpu::Shading::Flat));
        assert_eq!((r.s.smooth, r.s.crt), (false, 0));
        // Smooth modern: for topskatr temporal at full size, the depth
        // buffer, smooth shading, in-between frames.
        r.press(1, Nav::Down).press(1, Nav::Accept);
        assert_eq!(r.s.preset, Preset::Enhanced);
        assert_eq!((r.s.temporal, r.s.depth, r.s.shading), (true, true, gpu::Shading::Vertex));
        assert_eq!((r.s.smooth, r.s.run_ahead, r.s.crt), (true, 0, 0));
        // CRT: Sharp with scanlines; nothing of Smooth modern left.
        r.press(1, Nav::Down).press(1, Nav::Accept);
        assert_eq!((r.s.preset, r.s.aa, r.s.crt), (Preset::Crt, 4, crate::settings::CRT_STYLE_STRENGTH));
        assert_eq!((r.s.temporal, r.s.depth, r.s.smooth), (false, false, false));
        // Back to Arcade original: everything off again, CRT too.
        r.press(3, Nav::Up).press(1, Nav::Accept);
        assert_eq!(r.s.preset, Preset::Original);
        assert_eq!(GameSettings { sfx_db: r.s.sfx_db, music_db: r.s.music_db, ..r.s.clone() }, GameSettings::default());
        // Custom with nothing made before keeps the rows as they are.
        r.press(5, Nav::Down).press(1, Nav::Accept);
        assert_eq!((r.s.preset, r.s.aa, r.s.crt), (Preset::Custom, 0, 0));
        // B goes back to the pause menu.
        r.run(&[&[Nav::Back], &[]]);
        assert_eq!(r.menu.page, Page::Pause);
    }

    /// Choosing Custom again brings back the last mix the player made.
    #[test]
    fn custom_restores_the_last_custom_values() {
        let mut r = Rig::new("topskatr");
        r.s.preset = Preset::Custom;
        (r.s.aa, r.s.bloom, r.s.crt) = (8, 50, 30);
        r.open_picture().press(1, Nav::Down).press(1, Nav::Accept);
        assert_eq!((r.s.preset, r.s.aa, r.s.bloom, r.s.crt), (Preset::Sharp, 4, 0, 0));
        r.press(4, Nav::Down).press(1, Nav::Accept);
        assert_eq!((r.s.preset, r.s.aa, r.s.bloom, r.s.crt), (Preset::Custom, 8, 50, 30));
    }

    /// Where it's saved: a line says so, naming what the system uses; no
    /// switch. A game's page can hand its picture back; System settings
    /// say which games keep their own.
    #[test]
    fn the_picture_page_says_where_it_is_saved() {
        let mut r = Rig::new("topskatr");
        r.inherit = Some(Inherit {
            system: GameSettings::default(),
            own: [false; KEYS.len()],
            differ: 0,
            origins: [crate::settings::Source::Default; KEYS.len()],
        });
        r.open_picture();
        assert!(r.shows("Saved for Top Skater. The system uses Sharp."), "{:?}", r.texts);
        assert!(!r.shows("All games") && !r.shows("only"), "{:?}", r.texts);
        // Nothing of its own to hand back: the button is there, not
        // focusable.
        assert!(r.shows("Use the system's picture"));
        r.press(60, Nav::Down).run(&[&[Nav::Accept]]);
        assert_eq!(r.menu.page, Page::Advanced, "A on the last widget (Advanced), not the reset");
        // With its own picture the button hands it back.
        let mut r = Rig::new("topskatr");
        let mut i = Inherit {
            system: GameSettings::default(),
            own: [false; KEYS.len()],
            differ: 1,
            origins: [crate::settings::Source::Default; KEYS.len()],
        };
        i.own[0] = true;
        r.inherit = Some(i);
        r.open_picture().press(60, Nav::Down).run(&[&[Nav::Accept]]);
        assert_eq!(r.names(), ["reset-keys"]);
        // System settings: the default for every game.
        let mut r = Rig::new("topskatr");
        r.menu.system = true;
        let sv = SystemView {
            keepers: std::array::from_fn(|i| if i == 0 { vec!["Top Skater".into()] } else { vec![] }),
            ..Default::default()
        };
        let (ctx, mut menu, mut s) = (
            egui::Context::default(),
            Menu { open: true, system: true, page: Page::Picture, ..Default::default() },
            GameSettings::default(),
        );
        let view = View { game: None, system: Some(&sv), inherit: None, ..r.view_for_test() };
        let mut fullscreen = false;
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                menu.ui(
                    ui.ctx(),
                    &mut s,
                    Prefs { fullscreen: &mut fullscreen, overlay: None, vrr: None },
                    &view,
                    None,
                    &[],
                );
            });
            out.textures_delta.clear();
            r.texts = out
                .shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(t) => Some(t.galley.text().to_string()),
                    _ => None,
                })
                .collect();
        }
        assert!(
            r.shows("Saved as the default for every game. Top Skater keeps its own values for this page."),
            "{:?}",
            r.texts
        );
        assert!(r.shows("SYSTEM"), "{:?}", r.texts);
    }

    /// Compare: A switches it, then left and right move the divider (from
    /// Compare itself or any other widget); the part of the picture left of
    /// it goes to `wipe_rect`.
    #[test]
    fn compare_moves_with_the_pad() {
        let mut r = Rig::new("topskatr");
        r.open_picture();
        assert_eq!(r.menu.wipe_rect(), None, "off");
        // Six styles, the Screen rows, then Compare.
        r.press(13, Nav::Down).press(1, Nav::Accept).run(&[&[], &[]]);
        assert!(r.menu.picture.compare);
        // The picture is the window (1920x1080: 1.5x), the panel 570 wide.
        let visible = 1920.0 - 570.0;
        let rect = |wipe: f32| Some((0, 0, (wipe * visible).round() as u32, 1080));
        assert_eq!(r.menu.wipe_rect(), rect(0.5));
        r.press(3, Nav::Right);
        assert_eq!(r.menu.wipe_rect(), rect(0.5 + 3.0 * picture::WIPE_STEP));
        // From a card too (nothing is beside it): left.
        r.press(9, Nav::Up).press(2, Nav::Left);
        assert_eq!(r.menu.wipe_rect(), rect(0.5 + picture::WIPE_STEP));
        // To the ends and no further.
        r.press(40, Nav::Left);
        assert_eq!(r.menu.wipe_rect(), Some((0, 0, 0, 1080)));
        r.press(60, Nav::Right);
        assert_eq!(r.menu.wipe_rect(), rect(1.0));
        // On the other page it's gone.
        r.press(10, Nav::Down).press(1, Nav::Accept);
        assert_eq!(r.menu.page, Page::Advanced);
        assert_eq!(r.menu.wipe_rect(), None);
    }

    /// In the launcher there is no game picture: Compare shows, dimmed, and
    /// is no stop for the pad, so A on it does nothing.
    #[test]
    fn compare_is_off_without_a_game_picture() {
        let mut r = Rig::new("topskatr");
        r.no_picture = true;
        r.open_picture();
        assert!(r.shows("Compare: start a game to compare"), "{:?}", r.texts);
        r.press(60, Nav::Down).run(&[&[Nav::Accept]]);
        assert_eq!(r.menu.page, Page::Advanced, "the last stop is Advanced");
        assert!(!r.menu.picture.compare);
        let mut r = Rig::new("topskatr");
        r.open_picture();
        assert!(!r.shows("start a game to compare"), "{:?}", r.texts);
    }

    /// The pointer drags the divider.
    #[test]
    fn compare_drags_with_the_pointer() {
        let mut r = Rig::new("topskatr");
        r.open_picture().press(13, Nav::Down).press(1, Nav::Accept).run(&[&[], &[]]);
        let at = egui::pos2(300.0, 200.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        r.frame(&[], vec![egui::Event::PointerMoved(at)]);
        r.frame(&[], vec![button(true)]);
        r.frame(&[], vec![button(false)]);
        // The window is 1920x1080 pixels at 1 point a pixel here: the picture
        // shows 1920 - 380 * 1.5 = 1350 points of it.
        let w = r.menu.picture.wipe;
        assert!((w - 300.0 / 1350.0).abs() < 0.01, "{w}");
    }

    /// The Picture page's Screen section: three rows below the styles that
    /// step with left and right, a dot when off the default, the grey strip
    /// and its line under them, and the style left as it is.
    #[test]
    fn the_screen_rows_step_and_leave_the_style_alone() {
        let mut r = Rig::new("topskatr");
        r.open_picture().press(2, Nav::Down).press(1, Nav::Accept);
        assert_eq!(r.s.preset, Preset::Enhanced);
        assert!(r.shows("Brightness") && r.shows("Gamma") && r.shows("Black level"), "{:?}", r.texts);
        // Down the rest of the styles (three more), onto Brightness.
        r.press(4, Nav::Down);
        assert!(r.shows("Turn down until the two darkest steps just merge."), "{:?}", r.texts);
        r.press(2, Nav::Right);
        assert_eq!((r.s.brightness, r.s.gamma, r.s.black_level), (2, 100, 0));
        r.press(5, Nav::Left);
        assert_eq!(r.s.brightness, -3);
        r.press(20, Nav::Left);
        assert_eq!(r.s.brightness, -5);
        // Gamma in steps of 0.05, black level through its three values.
        r.press(1, Nav::Down).press(3, Nav::Right);
        assert_eq!(r.s.gamma, 115);
        r.press(1, Nav::Down).press(1, Nav::Right);
        assert_eq!(r.s.black_level, 32);
        r.press(5, Nav::Right);
        assert_eq!(r.s.black_level, 64);
        // None of it changed the style or what it sets.
        assert_eq!(r.s.preset, Preset::Enhanced);
        assert_eq!(r.menu.picture.base, None);
        // The strip stays as the focus leaves the rows.
        r.press(1, Nav::Down);
        assert!(r.shows("Turn down until the two darkest steps just merge."));
    }

    /// Advanced: only the focused row says what it does.
    #[test]
    fn only_the_focused_row_shows_its_help() {
        let mut r = Rig::new("topskatr");
        r.open_advanced();
        // The first row is the render resolution.
        assert!(r.shows("Draws the 3D with your screen's own pixels"));
        assert!(!r.shows("Softens jagged edges"));
        r.press(1, Nav::Down);
        assert!(r.shows("Softens jagged edges"));
        assert!(!r.shows("Blends frames to remove shimmer"));
        r.press(1, Nav::Down);
        assert!(r.shows("Blends frames to remove shimmer"));
        assert!(!r.shows("Softens jagged edges"));
        // The style line.
        assert!(r.shows("Arcade original") && r.shows(" · Top Skater's own"), "{:?}", r.texts);
    }

    /// A row changed under a style makes it Custom, from that style; the
    /// button goes back to its values.
    #[test]
    fn changing_a_row_in_advanced_makes_the_style_custom() {
        let mut r = Rig::new("topskatr");
        r.open_picture().press(2, Nav::Down).press(1, Nav::Accept);
        assert_eq!(r.s.preset, Preset::Enhanced);
        // Advanced: with temporal on the rows are Resolution, Temporal
        // smoothing, Lighting, Glow, ...: right on Glow (the fourth).
        r.press(13, Nav::Down).press(1, Nav::Accept).run(&[&[], &[]]);
        assert_eq!(r.menu.page, Page::Advanced);
        r.press(3, Nav::Down).press(1, Nav::Right);
        assert_eq!((r.s.preset, r.s.bloom), (Preset::Custom, 25));
        assert_eq!(r.menu.picture.base, Some(Preset::Enhanced));
        r.run(&[&[]]);
        assert!(r.shows("Custom (from Smooth modern)"), "{:?}", r.texts);
        // Another change: still from Smooth modern.
        r.press(1, Nav::Up).press(1, Nav::Right);
        assert_eq!(r.menu.picture.base, Some(Preset::Enhanced));
        // Back to the style's values: the last widget.
        r.press(60, Nav::Down).press(1, Nav::Accept).run(&[&[]]);
        assert_eq!((r.s.preset, r.s.bloom), (Preset::Enhanced, 0));
        assert_eq!(r.s.shading, gpu::Shading::Vertex);
        assert!(r.shows("Smooth modern") && !r.shows("Custom (from"));
    }

    /// In-between frames are part of the style's values (a dot) but, as
    /// before, don't make it Custom; wide-screen HUD placement isn't the
    /// picture's. CRT is a row.
    #[test]
    fn the_other_rows() {
        let mut r = Rig::new("topskatr");
        r.s.preset = Preset::Custom;
        r.open_advanced();
        // Original rows: Render resolution, Edge smoothing, Temporal
        // smoothing, Lighting, Glow, In-between frames, Wide screens,
        // Texture pack, CRT.
        r.press(1, Nav::Right);
        assert_eq!(r.s.render, gpu::RenderRes::Percent(75));
        r.press(1, Nav::Left);
        assert_eq!(r.s.render, gpu::RenderRes::Screen);
        r.press(5, Nav::Down).press(1, Nav::Right);
        assert!(r.s.smooth);
        r.press(1, Nav::Down).press(1, Nav::Right);
        assert!(!r.s.hud_edges);
        r.press(2, Nav::Down).press(1, Nav::Right);
        assert_eq!(r.s.crt, 30);
        // More: the depth buffer.
        r.press(2, Nav::Down).press(1, Nav::Accept);
        assert!(r.s.depth);
        // With the chip: no temporal smoothing or in-between frames.
        let mut r = Rig::new("topskatr");
        (r.s.preset, r.s.geo_chip) = (Preset::Custom, true);
        r.open_advanced();
        assert!(r.shows("Edge smoothing") && !r.shows("Temporal smoothing") && !r.shows("In-between frames"));
    }
    /// With the comic look on, its numbers are rows and its colours are
    /// not: a colour has no steps, and its endless list of values ran the
    /// player out of memory (128 GiB asked for) as the page opened.
    #[test]
    fn the_comic_looks_rows() {
        let mut r = Rig::new("topskatr");
        (r.s.preset, r.s.look, r.look) = (Preset::Custom, true, Some(model2::look::Look::comic()));
        r.open_advanced();
        assert!(r.shows("Line weight") && r.shows("Dot pitch") && r.shows("Speed lines"));
        assert!(!r.shows("Ink colour") && !r.shows("Dot colour"));
    }

    #[test]
    fn motion_rows_and_the_run_ahead_cap() {
        // topskatr has no lag to hide: exact speed, smooth motion, nothing
        // else.
        let mut r = Rig::new("topskatr");
        r.open_tab(Tab::Motion).press(1, Nav::Down).press(1, Nav::Down).press(1, Nav::Right);
        assert!(r.s.run_ahead == 0);
        // stcc lags a frame: run-ahead is the third row, off or 1.
        let mut r = Rig::new("stcc");
        r.open_tab(Tab::Motion).press(2, Nav::Down).press(5, Nav::Right);
        assert_eq!(r.s.run_ahead, 1);
        // sgt24h measures 4: offered up to 3.
        let mut r = Rig::new("sgt24h");
        r.open_tab(Tab::Motion).press(2, Nav::Down).press(5, Nav::Right);
        assert_eq!(r.s.run_ahead, 3);
        // With the chip there are no in-betweens: smooth motion's row goes,
        // run-ahead is the second.
        let mut r = Rig::new("stcc");
        r.s.geo_chip = true;
        r.open_tab(Tab::Motion).press(1, Nav::Down).press(1, Nav::Right);
        assert_eq!(r.s.run_ahead, 1);
        // A value above the cap (another game's, or from before) becomes the
        // cap: off for a game with none, and stcc's 1, which can be turned off.
        let mut r = Rig::new("topskatr");
        r.s.run_ahead = 3;
        r.open_tab(Tab::Motion);
        assert_eq!(r.s.run_ahead, 0);
        let mut r = Rig::new("stcc");
        r.s.run_ahead = 3;
        r.open_tab(Tab::Motion);
        assert_eq!(r.s.run_ahead, 1);
        r.press(2, Nav::Down).press(5, Nav::Left);
        assert_eq!(r.s.run_ahead, 0);
    }

    /// A link or network game's menu greys Smooth motion and Run-ahead: they
    /// change the machine, which the others cannot follow mid-game.
    #[test]
    fn motion_rows_are_greyed_in_a_network_game() {
        let mut r = Rig::new("stcc");
        r.s.smooth = false;
        r.open_tab(Tab::Motion);
        r.running = true;
        r.press(1, Nav::Down).press(1, Nav::Right);
        assert!(!r.s.smooth, "smooth motion changed in a network game");
        r.press(1, Nav::Down).press(5, Nav::Right);
        assert_eq!(r.s.run_ahead, 0, "run-ahead changed in a network game");
        // The speed row stays live.
        let mut r = Rig::new("stcc");
        let exact = r.s.exact;
        r.open_tab(Tab::Motion);
        r.running = true;
        r.press(1, Nav::Right);
        assert_ne!(r.s.exact, exact);
    }

    /// The same-screen link game's menu greys them too (`view.link`).
    #[test]
    fn motion_rows_are_greyed_in_a_link_game() {
        let mut r = Rig::new("stcc");
        r.s.smooth = false;
        r.open_tab(Tab::Motion);
        r.link = Some(2);
        r.press(1, Nav::Down).press(1, Nav::Right);
        assert!(!r.s.smooth, "smooth motion changed in a link game");
        r.press(1, Nav::Down).press(5, Nav::Right);
        assert_eq!(r.s.run_ahead, 0, "run-ahead changed in a link game");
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

    #[test]
    fn focus_glows_for_the_pad_and_keys_only() {
        let mut r = Rig::new("topskatr");
        let glow = |r: &mut Rig, navs: &[Nav], events: Vec<egui::Event>| {
            let before = r.ctx.cumulative_frame_nr();
            let saves = [None, None, None, None, None];
            let view = View {
                playing: Some("A game"),
                game: None,
                saves: &saves,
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
                run_ahead_dropped: false,
                run_ahead_room: None,
                pack: None,
                materials: None,
                look: None,
                pad: Default::default(),
                link: None,
                running: false,
                quit_row: false,
                rumble: Default::default(),
                cheats: &[],
                picture: None,
                keeps: Keeps::default(),
            };
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))),
                events,
                ..Default::default()
            };
            let Rig { menu, s, fullscreen, overlay, vrr, .. } = r;
            let mut out = r.ctx.run_ui(input, |ui| {
                menu.ui(ui.ctx(), s, Prefs { fullscreen, overlay: Some(overlay), vrr: Some(vrr) }, &view, None, navs);
            });
            out.textures_delta.clear();
            assert!(r.ctx.cumulative_frame_nr() > before);
            out.shapes
                .iter()
                // Cyan (fading in with the window).
                .filter(|c| {
                    matches!(&c.shape, egui::Shape::Rect(r)
                        if r.stroke.width == 4.0 && r.stroke.color.to_opaque().b() > 150 && r.stroke.color.r() < 100)
                })
                .count()
        };
        glow(&mut r, &[], Vec::new());
        assert_eq!(glow(&mut r, &[], Vec::new()), 0, "keyboard and mouse: no glow");
        assert_eq!(glow(&mut r, &[Nav::Down], Vec::new()), 1, "the pad: one");
        let key = egui::Event::Key {
            key: egui::Key::ArrowDown,
            physical_key: Some(egui::Key::ArrowDown),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        r.menu.pad_used = false;
        r.menu.keys_used = false;
        assert_eq!(glow(&mut r, &[], vec![key.clone()]), 1, "the navigation keys: one");
        let up = egui::Event::Key {
            key: egui::Key::ArrowDown,
            physical_key: Some(egui::Key::ArrowDown),
            pressed: false,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        assert_eq!(glow(&mut r, &[], vec![up]), 1, "letting the key go keeps it");
        assert_eq!(glow(&mut r, &[], Vec::new()), 1, "and it stays");
        let click = egui::Event::PointerButton {
            pos: egui::pos2(5.0, 5.0),
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        };
        assert_eq!(glow(&mut r, &[], vec![click]), 0, "the mouse turns it off");
    }

    /// The menu over the launcher is System settings: an index of pages, no
    /// game rows.
    #[test]
    fn from_the_launcher_the_menu_is_the_systems() {
        let game = romset::games::find("topskatr").unwrap();
        let mut menu = Menu { open: true, system: true, ..Default::default() };
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut s = GameSettings::default();
        let mut fullscreen = false;
        let sv = SystemView { rom: "rom".into(), games: 3, ..Default::default() };
        let mut run = |menu: &mut Menu, navs: &[Nav]| {
            let view = View {
                playing: None,
                game: Some(game),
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
                system: Some(&sv),
                run_ahead_dropped: false,
                run_ahead_room: None,
                pack: None,
                materials: None,
                look: None,
                pad: Default::default(),
                link: None,
                running: false,
                quit_row: false,
                rumble: Default::default(),
                cheats: &[],
                picture: None,
                keeps: Keeps::default(),
            };
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))),
                ..Default::default()
            };
            let mut actions = Vec::new();
            let mut out = ctx.run_ui(input, |ui| {
                let prefs = Prefs { fullscreen: &mut fullscreen, overlay: None, vrr: None };
                actions = menu.ui(ui.ctx(), &mut s, prefs, &view, None, navs);
            });
            out.textures_delta.clear();
            let texts: Vec<String> = out
                .shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(t) => Some(t.galley.text().to_string()),
                    _ => None,
                })
                .collect();
            (names(&actions), texts)
        };
        run(&mut menu, &[]);
        let (_, texts) = run(&mut menu, &[]);
        let has = |t: &[String], n: &str| t.iter().any(|x| x.contains(n));
        for page in
            ["Folders", "Picture", "Display", "Motion", "Sound", "Steering and rumble", "Players", "Quit reModel"]
        {
            assert!(has(&texts, page), "{page}: {texts:?}");
        }
        assert!(
            !has(&texts, "Back to games") && !has(&texts, "Resume") && !has(&texts, "Use the settings"),
            "{texts:?}"
        );
        assert!(has(&texts, "SYSTEM SETTINGS"), "{texts:?}");
        // Into Folders (the first row): the three folders, the ROM one's path.
        run(&mut menu, &[Nav::Accept]);
        let (_, texts) = run(&mut menu, &[]);
        assert_eq!(menu.page, Page::Folders);
        for f in ["ROM folder", "Texture packs", "Photos"] {
            assert!(has(&texts, f), "{f}: {texts:?}");
        }
        // A changes the ROM folder: the field opens with the path; Enter
        // saves it as an action.
        run(&mut menu, &[Nav::Accept]);
        run(&mut menu, &[]);
        assert!(menu.editing());
        // B cancels the typing first, then leaves the page.
        run(&mut menu, &[Nav::Back]);
        assert!(!menu.editing() && menu.page == Page::Folders);
        run(&mut menu, &[Nav::Back]);
        assert_eq!(menu.page, Page::Pause);
        // Steering and rumble, and Players: their pages.
        for _ in 0..6 {
            run(&mut menu, &[Nav::Down]);
        }
        run(&mut menu, &[Nav::Accept]);
        let (_, texts) = run(&mut menu, &[]);
        assert_eq!(menu.page, Page::Steering);
        assert!(has(&texts, "STEERING AND RUMBLE") && has(&texts, "Feel") && has(&texts, "Pedals"), "{texts:?}");
        run(&mut menu, &[Nav::Back]);
        run(&mut menu, &[Nav::Down]);
        run(&mut menu, &[Nav::Accept]);
        let (_, texts) = run(&mut menu, &[]);
        assert_eq!(menu.page, Page::Players);
        assert!(has(&texts, "Who plays P1 and P2"), "{texts:?}");
        run(&mut menu, &[Nav::Back]);
        // B from the index closes it (as Resume does over a game).
        let (acts, _) = run(&mut menu, &[Nav::Back]);
        assert_eq!(acts, ["resume"]);
        // Opened to quit (Esc on the launcher): Quit reModel is chosen, so
        // Enter quits.
        menu.ask_quit();
        run(&mut menu, &[]);
        run(&mut menu, &[]);
        menu.pages.feed(&[(Nav::Accept, false)]);
        let (acts, _) = run(&mut menu, &[]);
        assert_eq!(acts, ["quit"]);
    }

    impl Rig {
        /// Into the Controls page, onto its first action.
        fn open_controls(&mut self) -> &mut Rig {
            self.press(9, Nav::Down).run(&[&[Nav::Accept], &[], &[]]);
            assert_eq!(self.menu.page, Page::Controls);
            self
        }

        /// The first action row's slot (topskatr, on the keyboard: Coin).
        fn first_slot(&self) -> romset::bindings::Slot {
            controls::rows(&self.b, controls::Device::Keys, crate::controls::PadStyle::Offset, false).0[0].slot
        }
    }

    #[test]
    fn the_controls_page_leads_to_the_games_steering_and_rumble_page_and_back() {
        let mut r = Rig::new("srallyc");
        r.open_controls();
        assert!(r.shows("Steering and rumble ›") && r.shows("Controller check"), "{:?}", r.texts);
        // The button: the game's own page, its title on top.
        click(&mut r, egui::pos2(1350.0 - 42.0 - 24.0 - 90.0, 1080.0 - 42.0 - 48.0));
        r.run(&[&[], &[]]);
        assert!(r.shows("Sega Rally") && r.shows("Feel"), "{:?}", r.texts);
        assert!(r.texts.iter().any(|t| t.contains("only: System settings sets them for all games")), "{:?}", r.texts);
        // B goes back to Controls, then to the pause menu.
        r.run(&[&[Nav::Back]]);
        assert_eq!(r.menu.page, Page::Controls);
        r.run(&[&[Nav::Back]]);
        assert_eq!(r.menu.page, Page::Pause);
    }

    /// A rig on the Steering and rumble page's tab `tab`, on its first row.
    fn steering_rig(id: &str, tab: steering::SteerTab) -> Rig {
        let mut r = Rig::new(id);
        r.menu.open_at(Page::Steering, Tab::Display);
        r.menu.sys.steer_tab = tab;
        r.frame(&[], Vec::new());
        r.frame(&[], Vec::new());
        r
    }

    /// A rig on the Rumble tab (macOS has none).
    #[cfg(not(target_os = "macos"))]
    fn controllers_rig(id: &str) -> Rig {
        steering_rig(id, steering::SteerTab::Rumble)
    }

    /// The rows before Rumble on its tab: none.
    #[cfg(not(target_os = "macos"))]
    const ROWS_BEFORE_RUMBLE: usize = 0;

    #[cfg(not(target_os = "macos"))]
    fn a_pad() -> RumbleView {
        RumbleView {
            pad: Some(RumblePad { name: "Test Pad".into(), player: Some(1) }),
            game: Some(("Sega Rally Championship".into(), true)),
            testing: false,
        }
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn the_rumble_tab_has_the_rumble_rows_only() {
        let r = controllers_rig("srallyc");
        assert_eq!(r.menu.page, Page::Steering);
        for t in ["Rumble", "Rumble strength", "Auto (70%)", "Test rumble"] {
            assert!(r.shows(t), "{t}: {:?}", r.texts);
        }
        assert!(!r.shows("Pedal curve") && !r.shows("Dead zone"), "{:?}", r.texts);
        // Off by default.
        assert!(r.shows("Off"));
        assert_eq!(r.s.force_feedback, crate::ff::Mode::Off);
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn rumble_row_turns_it_on_and_off() {
        let mut r = controllers_rig("srallyc");
        r.press(ROWS_BEFORE_RUMBLE, Nav::Down).press(1, Nav::Right);
        assert_eq!(r.s.force_feedback, crate::ff::Mode::Rumble);
        r.run(&[&[]]);
        assert!(r.shows("On"));
        r.press(1, Nav::Left);
        assert_eq!(r.s.force_feedback, crate::ff::Mode::Off);
        // A cycles it.
        r.press(1, Nav::Accept);
        assert_eq!(r.s.force_feedback, crate::ff::Mode::Rumble);
        // Both rows are this page's keys, so a game can keep its own.
        let keys = page_keys(5);
        assert!(keys.contains(&"force_feedback") && keys.contains(&"ff_gain"));
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn rumble_strength_steps_in_tens() {
        let mut r = controllers_rig("srallyc");
        r.press(ROWS_BEFORE_RUMBLE, Nav::Down).press(1, Nav::Right).press(1, Nav::Down);
        assert_eq!(r.s.ff_gain, None);
        r.press(1, Nav::Right);
        assert_eq!(r.s.ff_gain, Some(10));
        r.press(2, Nav::Right);
        assert_eq!(r.s.ff_gain, Some(30));
        r.run(&[&[]]);
        assert!(r.shows("30%"));
        r.press(1, Nav::Left);
        assert_eq!(r.s.ff_gain, Some(20));
        // Left past 10% is Auto again.
        r.press(2, Nav::Left);
        assert_eq!(r.s.ff_gain, None);
        r.press(1, Nav::Left);
        assert_eq!(r.s.ff_gain, None);
        // Right stops at 100%.
        r.press(12, Nav::Right);
        assert_eq!(r.s.ff_gain, Some(100));
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn rumble_strength_is_greyed_while_rumble_is_off() {
        let mut r = controllers_rig("srallyc");
        r.press(ROWS_BEFORE_RUMBLE + 1, Nav::Down).press(3, Nav::Right);
        assert_eq!(r.s.ff_gain, None, "no change while Rumble is off");
        // A on the greyed row changes nothing either.
        r.press(1, Nav::Accept);
        assert_eq!(r.s.ff_gain, None);
        // Switched on, the same presses step it.
        r.press(1, Nav::Up).press(1, Nav::Right).press(1, Nav::Down).press(1, Nav::Right);
        assert_eq!(r.s.ff_gain, Some(10));
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn test_rumble_asks_for_the_pad_at_the_chosen_strength() {
        let mut r = controllers_rig("srallyc");
        r.rumble = a_pad();
        r.s.ff_gain = Some(40);
        // Works with Rumble off.
        r.press(ROWS_BEFORE_RUMBLE + 2, Nav::Down).press(1, Nav::Accept);
        assert!(matches!(r.actions[..], [Action::TestRumble(Some(40))]), "{:?}", r.names());
        // While it runs: "Rumbling…" and no second test.
        r.actions.clear();
        r.rumble.testing = true;
        r.press(1, Nav::Accept);
        assert!(r.shows("Rumbling…"), "{:?}", r.texts);
        assert!(r.actions.is_empty());
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn test_rumble_needs_a_pad_that_can_rumble() {
        let mut r = controllers_rig("srallyc");
        r.press(ROWS_BEFORE_RUMBLE + 2, Nav::Down).press(1, Nav::Accept);
        assert!(r.actions.is_empty(), "{:?}", r.names());
        assert!(r.shows("No connected controller can rumble"), "{:?}", r.texts);
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn the_status_line_names_the_game_and_the_pad() {
        let mut r = controllers_rig("srallyc");
        r.rumble = a_pad();
        r.s.force_feedback = crate::ff::Mode::Rumble;
        r.run(&[&[]]);
        assert!(
            r.shows("Sega Rally Championship sends force feedback. Rumble goes to Test Pad (player 1)."),
            "{:?}",
            r.texts
        );
        let mut r = controllers_rig("vf2");
        r.rumble = RumbleView { game: Some(("Virtua Fighter 2".into(), false)), ..a_pad() };
        r.run(&[&[]]);
        assert!(r.shows("Virtua Fighter 2 has no force feedback wheel, so there is nothing to rumble"));
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn the_rumble_rows_are_in_the_launchers_steering_and_rumble_page_too() {
        let game = romset::games::find("srallyc").unwrap();
        let mut menu = Menu { open: true, system: true, page: Page::Steering, ..Default::default() };
        menu.sys.steer_tab = steering::SteerTab::Rumble;
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let (mut s, mut fullscreen) = (GameSettings::default(), false);
        let sv = SystemView { rom: "rom".into(), games: 3, ..Default::default() };
        let rumble = a_pad();
        let view = View {
            playing: None,
            game: Some(game),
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
            system: Some(&sv),
            run_ahead_dropped: false,
            run_ahead_room: None,
            pack: None,
            materials: None,
            look: None,
            pad: Default::default(),
            link: None,
            running: false,
            quit_row: false,
            cheats: &[],
            picture: None,
            keeps: Keeps::default(),
            rumble,
        };
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))),
            ..Default::default()
        };
        let mut texts = Vec::new();
        for _ in 0..2 {
            let mut out = ctx.run_ui(input.clone(), |ui| {
                let prefs = Prefs { fullscreen: &mut fullscreen, overlay: None, vrr: None };
                menu.ui(ui.ctx(), &mut s, prefs, &view, None, &[]);
            });
            out.textures_delta.clear();
            texts = out
                .shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(t) => Some(t.galley.text().to_string()),
                    _ => None,
                })
                .collect();
        }
        for t in ["Rumble", "Rumble strength", "Test rumble", "Rumble is off. Test Pad can rumble"] {
            assert!(texts.iter().any(|x| x.contains(t)), "{t}: {texts:?}");
        }
    }

    #[test]
    fn controls_page_from_the_pad() {
        let mut r = Rig::new("topskatr");
        r.open_controls();
        assert!(r.actions.is_empty());
        assert!(r.shows("CONTROLS") && r.shows("Keyboard"), "{:?}", r.texts);
        // A on the first action waits for a binding.
        let first = r.first_slot();
        r.run(&[&[Nav::Accept]]);
        assert_eq!(r.menu.capture.map(|c| c.0), Some(first), "waiting for a binding");
        r.run(&[&[]]);
        assert!(r.shows("Press a key or button"), "{:?}", r.texts);
        // While it waits, the pad's input is the binding's, not the page's.
        r.run(&[&[Nav::Back]]);
        assert_eq!(r.menu.page, Page::Controls);
        assert!(r.menu.capture.is_some());
        // Waiting too long gives up.
        r.menu.capture_since = r.menu.capture_since.map(|(c, at)| (c, at - CAPTURE_WAIT));
        r.run(&[&[]]);
        assert!(r.menu.capture.is_none());
        // B goes back to the pause menu, on Controls; B there resumes.
        r.run(&[&[Nav::Back]]);
        assert_eq!(r.menu.page, Page::Pause);
        r.run(&[&[Nav::Back]]);
        assert_eq!(r.names(), ["resume"]);
    }

    #[test]
    fn x_adds_y_clears_and_y_again_restores() {
        let mut r = Rig::new("topskatr");
        r.open_controls();
        let first = r.first_slot();
        let before = r.b.get(first).cloned().unwrap();
        // X waits to add another.
        r.run(&[&[Nav::Saves]]);
        assert_eq!(r.menu.capture, Some((first, None)));
        r.menu.capture = None;
        r.run(&[&[]]);
        // Y takes the keyboard's bindings off, and says the game changed.
        r.run(&[&[Nav::Continue]]);
        assert!(r.names().contains(&"bindings"));
        assert!(r.b.get(first).unwrap().inputs().iter().all(|i| matches!(i, romset::bindings::Input::Pad(_))));
        assert!(r.shows("not bound here"));
        // Y on the empty row brings the game's own back.
        r.run(&[&[], &[Nav::Continue]]);
        assert_eq!(r.b.get(first), Some(&before));
    }

    #[test]
    fn reset_asks_twice_and_puts_everything_back() {
        let mut r = Rig::new("topskatr");
        r.open_controls();
        let first = r.first_slot();
        r.run(&[&[Nav::Continue]]);
        assert!(!r.b.is_default(first));
        r.s.tuning.stick.dead = 30;
        // Down to the last widget (the summary's Change pill), and up past the footer's pair to
        // the reset button.
        r.press(40, Nav::Down).press(2, Nav::Up).run(&[&[Nav::Accept]]);
        assert!(r.menu.ctl.armed.is_some() && !r.b.is_default(first), "the first press only asks");
        r.run(&[&[], &[Nav::Accept]]);
        assert!(r.b.is_default(first));
        assert_eq!(r.s.tuning, Default::default());
    }

    #[test]
    fn a_doubled_binding_shows_on_the_page() {
        let mut r = Rig::new("topskatr");
        let jump = r.b.slot_named("jumpfront").unwrap();
        let tail = r.b.slot_named("jumptail").unwrap();
        r.b.assign(tail, None, romset::bindings::Input::Key("KeyZ".into()), romset::bindings::RESERVED_KEYS).unwrap();
        let _ = jump;
        r.open_controls();
        assert!(r.shows("also "), "{:?}", r.texts);
        assert!(r.shows("on two actions"));
    }

    #[test]
    fn the_shoulder_buttons_change_device() {
        let mut r = Rig::new("topskatr");
        r.open_controls();
        assert_eq!(r.menu.ctl.device, None);
        r.run(&[&[Nav::PrevGroup], &[]]);
        assert_eq!(r.menu.ctl.device, Some(controls::Device::Pad));
        assert!(r.shows("Jump front") || r.shows("Jump"));
        r.run(&[&[Nav::NextGroup], &[]]);
        assert_eq!(r.menu.ctl.device, Some(controls::Device::Keys));
        // A wheel game starts on its wheel.
        let mut r = Rig::new("daytona");
        r.open_controls();
        assert!(r.shows("Wheel"));
        assert_eq!(r.menu.device(controls::cabinet_art(Some(r.game)), &Default::default()), controls::Device::Cabinet);
    }

    /// reModel's shortcuts are a tab of their own after Keyboard (the wheel's games too), and the
    /// Pad and Keyboard tabs list bindings only.
    #[test]
    fn the_shortcuts_are_their_own_tab() {
        let mut r = Rig::new("topskatr");
        r.open_controls();
        r.run(&[&[Nav::PrevGroup], &[]]);
        assert_eq!(r.menu.ctl.device, Some(controls::Device::Pad));
        assert!(!r.shows("Select + Start") && !r.shows("F8"), "{:?}", r.texts);
        r.run(&[&[Nav::NextGroup], &[Nav::NextGroup], &[]]);
        assert_eq!(r.menu.ctl.device, Some(controls::Device::Shortcuts));
        assert!(r.shows("Shortcuts") && r.shows("Select + Start") && r.shows("Select + X twice"), "{:?}", r.texts);
        assert!(r.shows("F8") && r.shows("F1 / F2"), "{:?}", r.texts);
        // Down walks the list; B leaves the page.
        r.press(3, Nav::Down).run(&[&[Nav::Back], &[]]);
        assert_eq!(r.menu.page, Page::Pause);
        // A game with a wheel has Wheel | Pad | Keyboard | Shortcuts.
        assert_eq!(controls::devices(Some(figure::Art::Wheel)).len(), 4);
        assert_eq!(controls::devices(None).len(), 3);
    }

    /// A click at `at`: the pointer moves there, presses and lets go.
    fn click(r: &mut Rig, at: egui::Pos2) {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        r.frame(&[], vec![egui::Event::PointerMoved(at)]);
        r.frame(&[], vec![button(true)]);
        r.frame(&[], vec![button(false)]);
    }

    #[test]
    fn the_controls_page_has_a_summary_card_and_its_change_pill_opens_the_page() {
        let mut r = Rig::new("daytona");
        r.open_controls();
        // The tuning card is gone; a line says what feel and rumble are set to.
        assert!(r.shows("Steering feel") && r.shows("Smooth") && r.shows("Rumble") && r.shows("Off"), "{:?}", r.texts);
        assert!(r.shows("Change ›") && r.shows("Steering and rumble ›"), "{:?}", r.texts);
        assert!(!r.shows("Dead zone") && !r.shows("Sensitivity") && !r.shows("Rumble ›"), "{:?}", r.texts);
        // With the settings changed it says so.
        r.s.tuning.feel = crate::steer::Feel::Arcade;
        r.s.force_feedback = crate::ff::Mode::Rumble;
        r.s.ff_gain = Some(60);
        r.run(&[&[]]);
        assert!(r.shows("Arcade") && r.shows("On · 60%"), "{:?}", r.texts);
        // The window is 1920x1080 points here (scale 1.5): the card is at the foot of the
        // left side, the pill at its right end.
        click(&mut r, egui::pos2(1350.0 - 42.0 - 24.0 - 90.0, 1080.0 - 42.0 - 48.0));
        assert_eq!(r.menu.page, Page::Steering);
        assert!(r.menu.sys.from_controls);
        r.run(&[&[]]);
        assert!(r.shows("STEERING AND RUMBLE") && r.shows("DAYTONA"), "{:?}", r.texts);
        // B goes back to Controls.
        r.run(&[&[Nav::Back]]);
        assert_eq!(r.menu.page, Page::Controls);
        // From the pad: Down to the end of the page reaches the Change pill, A opens the page.
        let mut r = Rig::new("daytona");
        r.open_controls();
        r.press(80, Nav::Down).press(1, Nav::Accept);
        assert_eq!(r.menu.page, Page::Steering);
    }

    #[test]
    fn the_summary_names_the_steering_feel_only_for_games_that_steer() {
        let mut r = Rig::new("srallyc");
        r.open_controls();
        assert!(r.shows("Steering feel"), "{:?}", r.texts);
        let mut r = Rig::new("vf2");
        r.menu.page = Page::Controls;
        r.run(&[&[], &[]]);
        assert!(!r.shows("Steering feel") && r.shows("Rumble") && r.shows("Change ›"), "{:?}", r.texts);
    }

    #[test]
    fn the_steering_tab_opens_on_feel_and_feel_cycles() {
        let mut r = steering_rig("daytona", steering::SteerTab::Steering);
        // Smooth is the default; start from Direct to see its rows.
        assert_eq!(r.s.tuning.feel, crate::steer::Feel::Smooth);
        r.s.tuning.feel = crate::steer::Feel::Direct;
        r.run(&[&[]]);
        assert!(r.shows("Steering") && r.shows("Pedals") && r.shows("Sticks") && r.shows("Rumble"), "{:?}", r.texts);
        // Feel first, with what it does, the live bars and Direct's four rows.
        assert!(
            r.shows("Feel") && r.shows("Direct") && r.shows("The stick goes straight to the game"),
            "{:?}",
            r.texts
        );
        assert!(r.shows("Stick") && r.shows("Game gets"), "{:?}", r.texts);
        for t in ["Dead zone", "Sensitivity", "Curve", "Smoothing"] {
            assert!(r.shows(t), "{t}: {:?}", r.texts);
        }
        assert!(!r.shows("Turn in") && !r.shows("Return"), "{:?}", r.texts);
        // A on Feel (the first row) goes on: Smooth and Arcade show no rows, with their numbers.
        r.press(1, Nav::Accept).run(&[&[]]);
        assert_eq!(r.s.tuning.feel, crate::steer::Feel::Smooth);
        assert!(r.shows("Big flicks ease in: full lock in 10 frames, back to centre in 6."), "{:?}", r.texts);
        assert!(!r.shows("Dead zone") && !r.shows("Smoothing"), "{:?}", r.texts);
        r.press(1, Nav::Accept).run(&[&[]]);
        assert_eq!(r.s.tuning.feel, crate::steer::Feel::Arcade);
        assert!(r.shows("full lock in 16 frames, back to centre in 8"), "{:?}", r.texts);
        assert!(!r.shows("Dead zone"), "{:?}", r.texts);
        // Custom adds the two rates, from the preset's.
        r.press(1, Nav::Accept).run(&[&[]]);
        assert_eq!(r.s.tuning.feel, crate::steer::Feel::Custom);
        for t in ["Dead zone", "Sensitivity", "Curve", "Smoothing", "Turn in", "Return", "16 frames", "8 frames"] {
            assert!(r.shows(t), "{t}: {:?}", r.texts);
        }
        // And round to Direct; Left and Right step too.
        r.press(1, Nav::Accept);
        assert_eq!(r.s.tuning.feel, crate::steer::Feel::Direct);
        r.press(1, Nav::Right).press(1, Nav::Left);
        assert_eq!(r.s.tuning.feel, crate::steer::Feel::Direct);
    }

    #[test]
    fn the_steering_rows_edit_the_settings() {
        let mut r = steering_rig("daytona", steering::SteerTab::Steering);
        r.s.tuning.feel = crate::steer::Feel::Direct;
        r.run(&[&[]]);
        // Down from Feel: dead zone, then sensitivity, curve, smoothing.
        let was = r.s.tuning.steer.dead;
        r.press(1, Nav::Down).run(&[&[Nav::Right], &[Nav::Right], &[Nav::Left]]);
        assert_eq!(r.s.tuning.steer.dead, was + 1);
        r.press(2, Nav::Down).run(&[&[Nav::Accept]]);
        assert_eq!(r.s.tuning.steer.curve, crate::controls::Curve::Gentle);
        assert!(r.shows("Light"));
        r.press(1, Nav::Down).run(&[&[Nav::Right]]);
        assert_eq!(r.s.tuning.smooth, crate::steer::Smoothing::Medium);
        // Custom's rates step by a frame.
        r.s.tuning.feel = crate::steer::Feel::Custom;
        r.s.tuning.turn = 10;
        r.run(&[&[], &[Nav::Down], &[Nav::Right], &[Nav::Down], &[Nav::Left]]);
        assert_eq!((r.s.tuning.turn, r.s.tuning.back), (11, 5));
    }

    #[test]
    fn game_gets_follows_the_tuning_the_page_edits() {
        let mut r = Rig::new("daytona");
        // The stick is at 50%; the page works from its own tuning (Direct, no smoothing).
        r.pad = crate::controls::PadLive { connected: true, ..Default::default() };
        r.pad.axes[1] = 0.5;
        r.s.tuning.feel = crate::steer::Feel::Direct;
        r.s.tuning.smooth = crate::steer::Smoothing::Off;
        r.menu.open_at(Page::Steering, Tab::Display);
        r.run(&[&[], &[]]);
        assert!(r.shows("+50%"), "{:?}", r.texts);
        let gets = r.texts.iter().filter(|t| t.starts_with('+')).count();
        assert_eq!(gets, 2, "{:?}", r.texts);
    }

    #[test]
    fn pedals_and_sticks_have_their_own_tabs() {
        let mut r = steering_rig("daytona", steering::SteerTab::Steering);
        r.run(&[&[Nav::NextGroup], &[]]);
        assert_eq!(r.menu.sys.steer_tab, steering::SteerTab::Pedals);
        for t in ["Pedal dead zone", "Pedal sensitivity", "Pedal curve", "Gas", "Brake"] {
            assert!(r.shows(t), "{t}: {:?}", r.texts);
        }
        assert!(!r.shows("Feel"), "{:?}", r.texts);
        let was = r.s.tuning.pedal.dead;
        r.run(&[&[Nav::Right]]);
        assert_eq!(r.s.tuning.pedal.dead, was + 1);
        r.run(&[&[Nav::NextGroup], &[]]);
        assert_eq!(r.menu.sys.steer_tab, steering::SteerTab::Sticks);
        for t in ["Stick dead zone", "Stick sensitivity", "Stick curve", "Daytona USA has no sticks to tune"] {
            assert!(r.shows(t), "{t}: {:?}", r.texts);
        }
        let was = r.s.tuning.stick.dead;
        r.run(&[&[Nav::Right]]);
        assert_eq!(r.s.tuning.stick.dead, was + 1);
    }

    #[test]
    fn lb_and_rb_and_clicks_switch_tabs() {
        let mut r = steering_rig("daytona", steering::SteerTab::Steering);
        use steering::SteerTab::*;
        for want in [Pedals, Sticks, Rumble, Steering] {
            r.run(&[&[Nav::NextGroup], &[]]);
            assert_eq!(r.menu.sys.steer_tab, want);
        }
        r.run(&[&[Nav::PrevGroup], &[]]);
        assert_eq!(r.menu.sys.steer_tab, Rumble);
        // Each tab starts on its first row.
        assert!(r.shows("Rumble strength") && r.shows("Test rumble"), "{:?}", r.texts);
        // A click on a tab: the strip is under the header (84 points, scale 1.5) at the
        // panel's left edge (1350), the Pedals tab second, after Steering's 100 or so.
        click(&mut r, egui::pos2(1545.0, (84.0 + 19.0) * 1.5));
        assert_eq!(r.menu.sys.steer_tab, Pedals);
    }

    #[test]
    fn the_page_fits_at_720p_with_custom_feel_and_every_tab() {
        for tab in steering::SteerTab::ALL {
            let mut r = steering_rig("daytona", tab);
            r.size = egui::vec2(1280.0, 720.0);
            r.s.tuning.feel = crate::steer::Feel::Custom;
            r.run(&[&[], &[]]);
            // The footer's intro and the tab strip are on screen; the rows scroll if need be.
            assert!(
                r.shows("STEERING AND RUMBLE") && r.shows("These apply to every controller"),
                "{tab:?}: {:?}",
                r.texts
            );
        }
    }

    #[test]
    fn the_shortcuts_still_name_f6_for_the_steering_feel() {
        let mut r = Rig::new("daytona");
        r.open_controls();
        r.menu.ctl.device = Some(controls::Device::Shortcuts);
        r.run(&[&[]]);
        assert!(r.shows("F6") && r.shows("Steering feel or Direct"), "{:?}", r.texts);
        assert!(r.shows("Select + B"), "{:?}", r.texts);
        // The page's own help says how to compare.
        let r = steering_rig("daytona", steering::SteerTab::Steering);
        assert!(r.shows("F6 (Select+B) flips to Direct and back"), "{:?}", r.texts);
    }
}
