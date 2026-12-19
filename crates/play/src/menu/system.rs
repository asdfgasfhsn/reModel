//! System settings (docs/play.md, "System settings"): what the launcher's
//! Settings (≡) opens. An index of pages (`Menu::system_page`), each the
//! same page a game has (Picture, Display, Motion, Sound, More) but writing
//! the defaults every game starts from, and the pages that belong to no
//! game: Folders (ROM, texture packs, photos), Steering and rumble
//! (`steering`) and Players (`players`). Each defaults page's footer says which
//! games keep their own values for it.

use super::controls::Tweak;
use super::*;
use crate::settings::PICTURE_KEYS;

/// The folders System settings sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Folder {
    /// Where the games' ROM sets are (`--rom`).
    Roms,
    /// Where texture packs are: `<folder>/<set>/texpack/`.
    Packs,
    /// Where photo mode's photos go: `<folder>/<set>/`.
    Photos,
}

impl Folder {
    const ALL: [Folder; 3] = [Folder::Roms, Folder::Packs, Folder::Photos];

    fn label(self) -> &'static str {
        match self {
            Folder::Roms => "ROM folder",
            Folder::Packs => "Texture packs",
            Folder::Photos => "Photos",
        }
    }

    fn help(self) -> &'static str {
        match self {
            Folder::Roms => "MAME sets, zips or folders. Type the folder's path, then Enter.",
            Folder::Packs => "Each game's pack is <folder>/<game>/texpack. Empty goes back to the default.",
            Folder::Photos => "Each game's photos go in <folder>/<game>. Empty goes back to the default.",
        }
    }
}

/// The pages that list which games keep their own values.
pub const KEEP_PAGES: usize = 6;

/// The settings a page of System settings is, by `KEEP_PAGES` index
/// (Picture, Display, Motion, Sound, More, Steering and rumble): a game has its own
/// values for the page when its layer has any of them.
pub fn page_keys(page: usize) -> Vec<&'static str> {
    match page {
        0 => ["preset"]
            .into_iter()
            .chain(PICTURE_KEYS)
            .chain(crate::settings::SCREEN_KEYS)
            .chain(crate::settings::BEZEL_KEYS)
            .collect(),
        1 => vec!["wide", "hud_edges", "link_layout"],
        2 => vec!["exact", "smooth", "run_ahead"],
        3 => vec!["sfx_db", "music_db", "link_audio"],
        4 => vec!["geo", "catalogue", "free_play", "net_delay"],
        _ => vec![
            "stick_dead",
            "stick_sens",
            "stick_curve",
            "pedal_dead",
            "pedal_sens",
            "pedal_curve",
            "steer_dead",
            "steer_sens",
            "steer_curve",
            "steer_smooth",
            "steer_feel",
            "steer_turn",
            "steer_back",
            "force_feedback",
            "ff_gain",
        ],
    }
}

/// What the Steering and rumble page's rumble rows say besides the settings: who
/// gets the rumble, and what the game sends.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RumbleView {
    /// The pad the game's rumble goes to, when it can rumble; None: no
    /// connected controller can.
    pub pad: Option<RumblePad>,
    /// The game (its title, and whether it sends force feedback the player
    /// decodes); None: no game to speak of.
    pub game: Option<(String, bool)>,
    /// Test rumble is running.
    pub testing: bool,
}

/// The pad that gets the rumble.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RumblePad {
    pub name: String,
    /// The seat's number (from 1) when the pad has one; None: it is the
    /// last one used.
    pub player: Option<usize>,
}

/// How the status line under the rumble rows is coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RumbleTone {
    /// Nothing to act on.
    Dim,
    /// Rumble will be felt.
    Good,
    /// Rumble is on but cannot be felt.
    Warn,
}

/// The status line under the rumble rows: its tone and text. `on`: the
/// Rumble setting; `mac`: this platform has no rumble.
pub fn rumble_status(v: &RumbleView, on: bool, mac: bool) -> (RumbleTone, String) {
    if mac {
        return (
            RumbleTone::Dim,
            "Rumble is not available on macOS yet: the controller library has no rumble there.".to_string(),
        );
    }
    if let Some((title, false)) = &v.game {
        return (
            RumbleTone::Dim,
            format!(
                "{title} has no force feedback wheel, so there is nothing to rumble. The setting applies to the \
                 games that have one."
            ),
        );
    }
    let sends = v.game.as_ref().map(|(t, _)| format!("{t} sends force feedback. "));
    match (&v.pad, on) {
        (None, _) => (
            if on { RumbleTone::Warn } else { RumbleTone::Dim },
            format!(
                "{}No connected controller can rumble (a keyboard, or a pad without motors). Connect one and it is \
                 used at once.",
                if on { sends.unwrap_or_default() } else { String::new() }
            ),
        ),
        (Some(p), true) => {
            let who = match p.player {
                Some(n) => format!("player {n}"),
                None => "last used".to_string(),
            };
            (RumbleTone::Good, format!("{}Rumble goes to {} ({who}).", sends.unwrap_or_default(), p.name))
        }
        (Some(p), false) => {
            (RumbleTone::Dim, format!("Rumble is off. {} can rumble: use Test rumble to feel it.", p.name))
        }
    }
}

/// `ff_gain` a step on: Auto, then 10% to 100% in tens. A value off the
/// tens (from the settings file) steps to the next ten either way.
pub fn gain_step(cur: Option<u8>, tw: Tweak) -> Option<u8> {
    let up = |c: Option<u8>| match c {
        None => Some(10),
        Some(n) => Some((n / 10 * 10 + 10).min(100)),
    };
    let down = |c: Option<u8>| match c {
        None => None,
        Some(n) => {
            let lower = if n % 10 == 0 { n.saturating_sub(10) } else { n / 10 * 10 };
            (lower >= 10).then_some(lower)
        }
    };
    match tw {
        Tweak::By(n) if n > 0 => up(cur),
        Tweak::By(n) if n < 0 => down(cur),
        Tweak::Cycle => {
            if cur == Some(100) {
                None
            } else {
                up(cur)
            }
        }
        _ => cur,
    }
}

/// What the Rumble strength row reads.
pub fn gain_text(g: Option<u8>) -> String {
    match g {
        None => format!("Auto ({}%)", crate::ff::GAIN_DEFAULT),
        Some(n) => format!("{n}%"),
    }
}

pub(super) const RUMBLE_HELP: &str =
    "Turns the game's force feedback wheel commands into controller rumble. Off by default.";
pub(super) const GAIN_HELP: &str =
    "Rumble strength: Auto is 70%. A game that pulls hard can feel strong on small pads; turn it \
                         down here.";
pub(super) const TEST_HELP: &str =
    "Test rumble: half a second at the chosen strength on the controller named below. It works \
                         with Rumble off too.";
pub(super) const MAC_HELP: &str = "Rumble is not available on macOS yet.";

/// What System settings' pages say besides the settings.
#[derive(Clone, Debug, Default)]
pub struct SystemView {
    /// The ROM folder, and how many games are in it.
    pub rom: String,
    pub games: usize,
    /// The texture packs and photos folders chosen, and where they are
    /// without (the default); how many games have a pack folder.
    pub packs: Option<String>,
    pub packs_default: String,
    pub packs_found: usize,
    pub photos: Option<String>,
    pub photos_default: String,
    /// The titles of the games with their own values for each page
    /// (`page_keys` order).
    pub keepers: [Vec<String>; KEEP_PAGES],
}

impl SystemView {
    /// A page's footer: which games keep their own values for it.
    pub fn keepers_note(&self, tab: Tab) -> String {
        keepers_text(
            &self.keepers[match tab {
                Tab::Display => 1,
                Tab::Motion => 2,
                Tab::Sound => 3,
                Tab::More => 4,
            }],
        )
    }

    /// The Picture page's: the same, for the picture.
    pub fn picture_note(&self) -> String {
        keepers_text(&self.keepers[0])
    }

    /// The Steering and rumble page's.
    pub fn controllers_note(&self) -> String {
        keepers_text(&self.keepers[5])
    }

    fn folder_text(&self, f: Folder) -> (String, String) {
        match f {
            Folder::Roms => (self.rom.clone(), format!("{} games found", self.games)),
            Folder::Packs => match &self.packs {
                Some(p) => (p.clone(), format!("{} games have a pack here", self.packs_found)),
                None => (self.packs_default.clone(), "The default".to_string()),
            },
            Folder::Photos => match &self.photos {
                Some(p) => (p.clone(), String::new()),
                None => (self.photos_default.clone(), "The default".to_string()),
            },
        }
    }
}

/// "Top Skater keeps its own values for this page." and the like; with none
/// to name, "Every game uses these."
pub fn keepers_text(titles: &[String]) -> String {
    match titles {
        [] => "Every game uses these.".to_string(),
        [one] => format!("{one} keeps its own values for this page."),
        [a, b] => format!("{a} and {b} keep their own values for this page."),
        [a, b, rest @ ..] => format!("{a}, {b} and {} more keep their own values for this page.", rest.len()),
    }
}

/// What System settings keeps between frames.
#[derive(Default)]
pub(super) struct State {
    index: Focus,
    folders: Focus,
    pub(super) players: Focus,
    /// A folder's path being typed, and the text field wants the focus.
    edit: Option<(Folder, String)>,
    edit_new: bool,
    /// Opened to quit (Esc on the launcher): the focus goes to Quit reModel.
    pub(super) to_quit: bool,
    /// The Steering and rumble page's focus and tab.
    pub(super) steering: Focus,
    pub(super) steer_tab: super::steering::SteerTab,
    /// The page's preview of what the game gets: the filter and when it was last stepped.
    pub(super) preview: (crate::steer::SteerFilter, Option<Instant>),
    /// The Steering and rumble page was opened from a game's Controls page: B goes back there.
    pub(super) from_controls: bool,
}

impl State {
    /// A page has just opened.
    pub(super) fn fresh(&mut self) {
        self.folders = Focus::default();
        self.steering = Focus::default();
        self.steer_tab = Default::default();
        self.players = Focus::default();
        self.edit = None;
    }
}

/// `~/` as the home folder.
fn expand(text: &str) -> String {
    match (text.strip_prefix("~/"), dirs::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest).display().to_string(),
        _ => text.to_string(),
    }
}

impl Menu {
    /// A folder's path is being typed: the keys are the text's.
    pub fn editing(&self) -> bool {
        self.sys.edit.is_some()
    }

    /// The index of System settings (in the pause menu's place).
    pub(super) fn system_page(
        &mut self,
        ctx: &egui::Context,
        settings: &GameSettings,
        view: &View,
        navs: &[Nav],
        actions: &mut Vec<Action>,
    ) {
        let focus = &mut self.sys.index;
        focus.show = self.pad_used || self.keys_used;
        for nav in focus.begin(navs) {
            if nav == Nav::Back {
                actions.push(Action::Resume);
            }
        }
        let (picture, sound, speed) = summary(settings, view.game);
        let aspect = if settings.wide { "Fit the window" } else { "4:3" };
        let rom = view.system.map(|v| v.rom.clone()).unwrap_or_default();
        let s = theme::scale(ctx);
        let hints = if self.pad_used {
            [(Chip::A, "Open"), (Chip::B, "Close")]
        } else {
            [(Chip::Key("Enter"), "Open"), (Chip::Key("Esc"), "Close")]
        };
        let spec = PanelSpec { game: "reModel", heading: "System settings", back: false, extra_h: 0.0 };
        let mut go = None;
        side_panel(ctx, &spec, &hints, |ui, reg| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(reg.body.shrink2(vec2(12.0 * s, 0.0))), |ui| {
                focus.scroll_area("system").show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0 * s;
                    ui.add_space(8.0 * s);
                    let pages: [(&str, String, Page, Tab); 8] = [
                        ("Folders", short_path(&rom), Page::Folders, Tab::Display),
                        ("Picture", picture.to_string(), Page::Picture, Tab::Display),
                        ("Display", aspect.to_string(), Page::Settings, Tab::Display),
                        ("Motion", speed, Page::Settings, Tab::Motion),
                        ("Sound", sound, Page::Settings, Tab::Sound),
                        ("More", String::new(), Page::Settings, Tab::More),
                        ("Steering and rumble", String::new(), Page::Steering, Tab::Display),
                        ("Players", String::new(), Page::Players, Tab::Display),
                    ];
                    for (label, value, page, tab) in pages {
                        let hint = if value.is_empty() { "›".to_string() } else { format!("{value} ›") };
                        if focus.menu_row(ui, label, &hint) {
                            go = Some((page, tab));
                        }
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
                    if focus.menu_row(ui, "Report a problem", "›") {
                        go = Some((Page::Report, Tab::Display));
                    }
                    ui.add_space(10.0 * s);
                    if focus.menu_row(ui, "Quit reModel", "") {
                        actions.push(Action::Quit);
                    }
                    if self.sys.to_quit {
                        let quit = ui.make_persistent_id(("menu-row", "Quit reModel"));
                        focus.focus_to(quit);
                        self.sys.to_quit = focus.focused() != Some(quit);
                    }
                    ui.add_space(6.0 * s);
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
        self.sys.index.end();
        if let Some((page, tab)) = go {
            self.go_to(page, tab);
        }
    }

    /// Folders: the ROM, texture pack and photo folders, a row each; A (or a
    /// click) types a new path.
    pub(super) fn folders_page(&mut self, ctx: &egui::Context, view: &View, navs: &[Nav], actions: &mut Vec<Action>) {
        let default = SystemView::default();
        let sv = view.system.unwrap_or(&default);
        let s = theme::scale(ctx);
        let editing = self.sys.edit.is_some();
        let nav_mode = self.pad_used || self.keys_used;
        let focus = &mut self.sys.folders;
        focus.show = nav_mode;
        let mut back = focus.begin(navs).contains(&Nav::Back);
        let esc = editing && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let hints: Vec<(Chip, &str)> = if editing {
            vec![(Chip::Key("Enter"), "Save"), (Chip::Key("Esc"), "Cancel")]
        } else if self.pad_used {
            vec![(Chip::A, "Change"), (Chip::B, "Back")]
        } else {
            vec![(Chip::Key("Enter"), "Change"), (Chip::B, "Back")]
        };
        let spec = PanelSpec { game: "System", heading: "Folders", back: true, extra_h: 96.0 };
        let (mut start, mut done): (Option<Folder>, Option<(Folder, String)>) = (None, None);
        let mut edit = self.sys.edit.take();
        let fresh = std::mem::take(&mut self.sys.edit_new);
        back |= side_panel(ctx, &spec, &hints, |ui, reg| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(reg.body.shrink2(vec2(12.0 * s, 0.0))), |ui| {
                focus.scroll_area("folders").show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0 * s;
                    ui.add_space(8.0 * s);
                    for f in Folder::ALL {
                        let (path, note) = sv.folder_text(f);
                        let sub = if note.is_empty() { path } else { format!("{path} · {note}") };
                        if focus.menu_row2(ui, f.label(), f.label(), &sub) {
                            start = Some(f);
                        }
                        if let Some((at, text)) = edit.as_mut().filter(|e| e.0 == f) {
                            let field = egui::TextEdit::singleline(text)
                                .id(egui::Id::unique("folder-edit"))
                                .font(FontId::new(16.0 * s, FontFamily::Monospace))
                                .desired_width(ui.available_width() - 8.0 * s);
                            let r = ui.add(field);
                            if fresh {
                                r.request_focus();
                            }
                            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if enter {
                                done = Some((*at, text.clone()));
                            }
                        }
                    }
                });
            });
            let foot = reg.extra.shrink2(vec2(16.0 * s, 8.0 * s));
            ui.painter().hline(reg.extra.x_range(), reg.extra.top(), Stroke::new(1.0, Color32::from_white_alpha(20)));
            ui.scope_builder(egui::UiBuilder::new().max_rect(foot), |ui| {
                let help = match &edit {
                    Some((f, _)) => f.help().to_string(),
                    None => "Changing a folder doesn't move what is in it. reModel looks there from the next \
                             screen on."
                        .to_string(),
                };
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(help)
                            .font(FontId::new(14.0 * s, FontFamily::Proportional))
                            .color(theme::TEXT_DIM),
                    )
                    .wrap(),
                );
            });
            false
        });
        self.sys.folders.end();
        self.sys.edit = edit;
        if let Some(f) = start {
            let text = match f {
                Folder::Roms => sv.rom.clone(),
                Folder::Packs => sv.packs.clone().unwrap_or_default(),
                Folder::Photos => sv.photos.clone().unwrap_or_default(),
            };
            self.sys.edit = Some((f, text));
            self.sys.edit_new = true;
        }
        if let Some((f, text)) = done {
            self.sys.edit = None;
            let text = expand(text.trim());
            match (f, text.is_empty()) {
                (Folder::Roms, true) => {}
                (_, true) => actions.push(Action::SetFolder(f, None)),
                (_, false) => actions.push(Action::SetFolder(f, Some(text))),
            }
        }
        // Back, or Esc, leaves a path being typed before it leaves the page.
        if esc || (back && self.sys.edit.is_some()) {
            self.sys.edit = None;
            back = false;
        }
        if back {
            self.back_to_pause();
        }
    }
}

/// A path cut from the left to fit a menu row's value.
fn short_path(path: &str) -> String {
    const MAX: usize = 22;
    let n = path.chars().count();
    if n <= MAX {
        return path.to_string();
    }
    format!("…{}", path.chars().skip(n - MAX + 1).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad(player: Option<usize>) -> Option<RumblePad> {
        Some(RumblePad { name: "Xbox Wireless Controller".into(), player })
    }

    fn view(pad: Option<RumblePad>, game: Option<(&str, bool)>) -> RumbleView {
        RumbleView { pad, game: game.map(|(t, d)| (t.to_string(), d)), testing: false }
    }

    #[test]
    fn status_for_a_game_that_sends_force_feedback() {
        let v = view(pad(Some(1)), Some(("Sega Rally", true)));
        let (tone, text) = rumble_status(&v, true, false);
        assert_eq!(tone, RumbleTone::Good);
        assert_eq!(text, "Sega Rally sends force feedback. Rumble goes to Xbox Wireless Controller (player 1).");
        // The pad is the last one used when no seat has it.
        let (_, text) = rumble_status(&view(pad(None), Some(("Sega Rally", true))), true, false);
        assert!(text.ends_with("Rumble goes to Xbox Wireless Controller (last used)."), "{text}");
    }

    #[test]
    fn status_with_rumble_off_points_at_the_test() {
        let v = view(pad(Some(1)), Some(("Sega Rally", true)));
        let (tone, text) = rumble_status(&v, false, false);
        assert_eq!(tone, RumbleTone::Dim);
        assert_eq!(text, "Rumble is off. Xbox Wireless Controller can rumble: use Test rumble to feel it.");
    }

    #[test]
    fn status_for_a_game_without_force_feedback() {
        let v = view(pad(Some(1)), Some(("Virtua Fighter 2", false)));
        for on in [false, true] {
            let (tone, text) = rumble_status(&v, on, false);
            assert_eq!(tone, RumbleTone::Dim);
            assert!(text.starts_with("Virtua Fighter 2 has no force feedback wheel, so there is nothing to rumble"));
        }
    }

    #[test]
    fn status_without_a_pad_that_can_rumble() {
        let v = view(None, Some(("Sega Rally", true)));
        let (tone, text) = rumble_status(&v, true, false);
        assert_eq!(tone, RumbleTone::Warn);
        assert!(text.contains("No connected controller can rumble"), "{text}");
        // Off, it is not a problem to warn about.
        assert_eq!(rumble_status(&v, false, false).0, RumbleTone::Dim);
    }

    #[test]
    fn status_with_no_game_is_the_pad_part_alone() {
        let (_, text) = rumble_status(&view(pad(Some(1)), None), true, false);
        assert_eq!(text, "Rumble goes to Xbox Wireless Controller (player 1).");
        let (_, text) = rumble_status(&view(None, None), true, false);
        assert!(text.starts_with("No connected controller can rumble"), "{text}");
    }

    #[test]
    fn status_on_macos_says_why_not() {
        let v = view(pad(Some(1)), Some(("Sega Rally", true)));
        let (tone, text) = rumble_status(&v, true, true);
        assert_eq!(tone, RumbleTone::Dim);
        assert_eq!(text, "Rumble is not available on macOS yet: the controller library has no rumble there.");
    }

    #[test]
    fn gain_steps_from_auto_to_a_hundred() {
        assert_eq!(gain_step(None, Tweak::By(1)), Some(10));
        assert_eq!(gain_step(Some(10), Tweak::By(1)), Some(20));
        assert_eq!(gain_step(Some(100), Tweak::By(1)), Some(100));
        assert_eq!(gain_step(Some(20), Tweak::By(-1)), Some(10));
        assert_eq!(gain_step(Some(10), Tweak::By(-1)), None);
        assert_eq!(gain_step(None, Tweak::By(-1)), None);
        // A cycles round: past 100% is Auto.
        assert_eq!(gain_step(Some(100), Tweak::Cycle), None);
        assert_eq!(gain_step(None, Tweak::Cycle), Some(10));
        // Off the tens (from the file): on to the next ten either way.
        assert_eq!(gain_step(Some(33), Tweak::By(1)), Some(40));
        assert_eq!(gain_step(Some(33), Tweak::By(-1)), Some(30));
        assert_eq!(gain_step(Some(5), Tweak::By(-1)), None);
        assert_eq!(gain_step(Some(95), Tweak::By(1)), Some(100));
        assert_eq!(gain_text(None), "Auto (70%)");
        assert_eq!(gain_text(Some(30)), "30%");
    }

    #[test]
    fn rumble_settings_round_trip_through_the_file() {
        let mut g = GameSettings { force_feedback: crate::ff::Mode::Rumble, ff_gain: Some(60), ..Default::default() };
        let mut back = GameSettings::default();
        for k in ["force_feedback", "ff_gain"] {
            assert!(back.set(k, &g.get(k)), "{k}");
        }
        assert_eq!((back.force_feedback, back.ff_gain), (crate::ff::Mode::Rumble, Some(60)));
        g.ff_gain = None;
        assert_eq!(g.get("ff_gain"), "auto");
        assert!(back.set("ff_gain", &g.get("ff_gain")) && back.ff_gain.is_none());
    }
}
