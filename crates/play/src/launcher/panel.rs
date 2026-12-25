//! A game's panel in Channels (X, "More"): the kit's side panel over the game's own channel
//! picture, or over the Wall, dimmed. The levels, what each row does and the
//! way back are [`page`]'s; only the drawing and the input differ.

use super::page::{GamePage, Info, Level};
use super::*;
use crate::kit::front::Body;
use crate::kit::spec::{BackTo, Entry, List, ListItem, Over, Row, Screen, SidePanel, Slot};
use crate::kit::{Event, Input, Layout as Screens, Source, Value};
use romset::VariantKind;

/// The kit's picture handles for the slots' thumbnails start here.
const PICTURE: u64 = 100;

/// The panel's foot says this while a pad's focus is on the name's row
/// (which lets it by).
const NEEDS_KEYBOARD: &str = "Your name needs a keyboard.";

const SAVES_LEAD: &str = "Start the game from a save. Saving is in the pause menu.";

/// What this game's panel continues: a save of this game, never another's
/// (and not "from the start", which is Play).
fn continues<'a>(cont: Option<&'a Continue>, game: &romset::Game) -> Option<&'a Continue> {
    cont.filter(|c| c.game.id == game.id && c.from != Start::New)
}

/// What the panel says that is not the game's: the input, the preview.
struct Now<'a> {
    /// Where this version can be picked up.
    place: Option<Place>,
    picture: &'static str,
    progress: Option<f32>,
    no_preview: Option<&'a str>,
    name: &'a str,
}

fn link(id: &str, name: &str, value: &str) -> Row {
    Row::link(id, name, value)
}

fn act(id: &str, name: &str, value: &str) -> Row {
    Row::action(id, name, value, false)
}

/// The blocks as entries, each row's A named `accept`, empty blocks left out.
fn entries(blocks: Vec<Vec<Row>>, accept: &str) -> Vec<Vec<Entry>> {
    let named = |mut row: Row| {
        row.accept_hint = Some(accept.to_string());
        Entry::Row(row)
    };
    blocks.into_iter().filter(|b| !b.is_empty()).map(|b| b.into_iter().map(named).collect()).collect()
}

fn main_blocks(info: &Info, now: &Now, cant_start: bool) -> Vec<Vec<Row>> {
    let mut top = Vec::new();
    let place = now.place.filter(|_| !cant_start);
    if let Some(p) = place {
        let row = act("continue", "Continue", &age(p.at));
        top.push(if p.why_not.is_some() { row.unavailable("Can't load") } else { row });
    }
    let play = act("play", if place.is_some() { "Play from the start" } else { "Play" }, "");
    top.push(if cant_start { play.unavailable("Can't start") } else { play });
    if info.versions.len() > 1 {
        top.push(link("version", "Version", &info.version_label));
    }
    if info.cabinet > 1 {
        top.push(link("players", "Players", &format!("{} on one cabinet", info.cabinet)));
    }
    if info.links {
        let row = link("together", "Play together", &format!("2 to {} machines", info.machines.unwrap_or(2)));
        top.push(if info.link_ok { row } else { row.unavailable("Not for this version") });
    }
    let saves = link("saves", "Saves", &format!("{} saved", info.used));
    let saves = if info.used == 0 { saves.unavailable("None yet") } else { saves };
    let middle = vec![saves, link("settings", "Game settings", now.picture)];
    let about = (!info.about.is_empty()).then(|| link("about", "About this version", ""));
    vec![top, middle, about.into_iter().collect()]
}

fn together_blocks(info: &Info, name: &str) -> Vec<Vec<Row>> {
    let here =
        (2..=info.on_screen).map(|n| act(&format!("players{n}"), &format!("{n} players on this screen"), "")).collect();
    let mut net = Vec::new();
    if let Some((host, players, max)) = &info.hosted {
        net.push(link("join hosted", &format!("Join {host}'s game"), &format!("{players} of {max}")));
    }
    net.push(link("host", "Host a network game", ""));
    net.push(link("join", "Join a network game", ""));
    let name = if name.is_empty() { linknet::default_name() } else { name.to_string() };
    vec![here, net, vec![Row::text("name", "Your name", &name)]]
}

fn slot_entries(saves: &[SaveItem]) -> Vec<Entry> {
    let used = saves.iter().enumerate().filter_map(|(i, item)| {
        let info = item.info.as_ref()?;
        Some(Entry::Slot(Slot {
            id: format!("save{i}"),
            name: item.name.clone(),
            saved: Some([saves::when_line(info), saves::meta(info)]),
            picture: item.thumb.as_ref().map(|_| PICTURE + i as u64),
        }))
    });
    used.collect()
}

fn versions(info: &Info) -> Over {
    let items = info.versions.iter().map(|v| {
        let note = match romset::variants::get(v.id).map(|v| v.kind) {
            _ if crate::link::title_links(v.id) && crate::link::play_for(v.id).is_none() => "No link play",
            Some(VariantKind::Hack) => "Hack",
            Some(VariantKind::Prototype) => "Prototype",
            _ => "",
        };
        ListItem::choice(&library::version_label(v), note, v.id == info.game.id)
    });
    Over::List(List { title: "Version".into(), items: items.collect(), ..List::default() })
}

/// The panel at `level`.
fn screen(level: Level, info: &Info, now: &Now, saves: &[SaveItem]) -> Screen {
    let broken = now.no_preview.and_then(channels::broken_file);
    let (heading, lead, blocks) = match level {
        // (The Version list lies over the main menu.)
        Level::Main | Level::Version => {
            let lead = match (&broken, now.no_preview) {
                (Some(why), _) => format!("Can't start: {why}."),
                (None, Some(why)) if why.contains(" not in ") => {
                    "No preview: chips are missing from the ROM folder.".into()
                }
                (None, Some(why)) => format!("No preview: {why}"),
                (None, None) => String::new(),
            };
            (info.game.title, lead, entries(main_blocks(info, now, broken.is_some()), "Select"))
        }
        Level::Together => ("Play together", String::new(), entries(together_blocks(info, now.name), "Choose")),
        Level::Saves => ("Saves", SAVES_LEAD.to_string(), vec![slot_entries(saves)]),
        Level::About => {
            let back = vec![vec![act("back", "Back", "")]];
            ("About this version", info.about.join("\n\n"), entries(back, "Choose"))
        }
    };
    let panel = SidePanel {
        game: super::wall::facts(info.game),
        heading: heading.to_string(),
        lead,
        blocks,
        // (The foot's line: what the picture behind is still waiting for.)
        version: now
            .progress
            .map_or_else(String::new, |f| format!("Getting the preview ready, {:.0}%", f.clamp(0.0, 1.0) * 100.0)),
        back: if matches!(level, Level::Main) { BackTo::Games } else { BackTo::Back },
    };
    let over = (level == Level::Version).then(|| versions(info));
    Screen { layout: Screens::Side(panel), over }
}

impl Launcher {
    /// One frame of the game's panel: what is behind it, then (unless
    /// something lies over it: `blocked`) the panel and what it was asked.
    /// `navs` are the pad's presses, or the keyboard's (`from_keys`).
    pub(super) fn panel_frame(
        &mut self,
        ctx: &egui::Context,
        view: &View,
        navs: Vec<Nav>,
        from_keys: bool,
        blocked: bool,
        clicks: &mut Vec<Click>,
    ) {
        let (Some(card), Some(game)) = (self.cur, self.version()) else { return };
        // The picture stays as it was: a channel without its bar and title,
        // the Wall dimmed. No tile or hint of theirs can be reached.
        self.channel_art(ctx);
        let mut front = self.front_data(ctx, view);
        front.covered = true;
        match &mut front.body {
            Body::Channel(c) => c.shown = 0.0,
            Body::Wall(_) => front.dim = true,
            Body::Together(_) | Body::Settings => {}
        }
        // (So the bar is there again when the panel goes.)
        self.touched = Instant::now();
        for event in self.front.front(ctx, &front, self.pad_used) {
            if let crate::kit::front::Event::Packed { cols, first_row } = event {
                self.packed = (cols, first_row);
            }
        }
        let Some(mut page) = self.page.take() else { return };
        // The second press of a double click that opened the panel plays.
        if let Some(t) = page.dbl_until {
            if Instant::now() >= t {
                page.dbl_until = None;
            } else if ctx.input(|i| i.pointer.primary_pressed()) {
                self.last_click = None;
                clicks.push(Click::PlayCard(card));
                self.page = Some(page);
                return;
            }
        }
        let info = self.page_info(ctx, &mut page, card, game);
        self.draw_panel(ctx, view, &mut page, &info, navs, from_keys, blocked, clicks);
        self.page = Some(page);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_panel(
        &mut self,
        ctx: &egui::Context,
        view: &View,
        page: &mut GamePage,
        info: &Info,
        navs: Vec<Nav>,
        from_keys: bool,
        blocked: bool,
        clicks: &mut Vec<Click>,
    ) {
        if let Some(row) = page.seek.take() {
            self.panel.focus(&row);
        }
        page.pending = None;
        if blocked {
            return;
        }
        let typing = ctx.egui_wants_keyboard_input();
        let mut pad = Vec::new();
        for nav in navs {
            match nav {
                Nav::Start | Nav::Settings if !typing => clicks.push(Click::Settings),
                // Y on a game's panel continues that game, never another.
                Nav::Continue if continues(view.cont.as_ref(), info.game).is_some() => clicks.push(Click::Continue),
                Nav::Start | Nav::Settings | Nav::Continue => {}
                other => pad.push((other, false)),
            }
        }
        for (i, item) in page.saves.iter().enumerate() {
            if let Some(thumb) = &item.thumb {
                self.panel.set_picture(PICTURE + i as u64, thumb.id());
            }
        }
        let now = Now {
            place: self.places.get(info.game.id).copied(),
            picture: view.picture,
            progress: view.progress.filter(|_| view.no_preview.is_none()),
            no_preview: view.no_preview,
            name: &self.player_name,
        };
        let mut screen = screen(page.level, info, &now, &page.saves);
        // The foot says what the focused item can't: why A does nothing.
        let foot = match self.panel.focused_slot(&screen).and_then(|id| slot(&page.saves, id)) {
            Some(item) => item.info.as_ref().and_then(saves::cannot_load),
            None if page.level == Level::Main => now.place.and_then(|p| p.why_not),
            None => (self.pad_used && self.panel.focused_row(&screen) == Some("name")).then_some(NEEDS_KEYBOARD),
        };
        if let (Some(text), Screens::Side(panel)) = (foot, &mut screen.layout) {
            panel.version = text.to_string();
        }
        self.panel.set_source(if self.pad_used { Source::Pad } else { Source::Keys });
        let input = Input { pad: &pad, from_keys, ..Input::default() };
        for event in self.panel.show(ctx, &screen, &input).events {
            match event {
                Event::Back | Event::Close => clicks.push(Click::PageBack),
                Event::Choose(i) => clicks.extend(info.versions.get(i).map(|&v| Click::SetVersion(v))),
                Event::Slot(id) => {
                    let item = slot(&page.saves, &id).filter(|item| item.info.as_ref().is_some_and(|i| i.loads));
                    clicks.extend(item.map(|item| Click::Load(item.from)));
                }
                Event::Set(id, Value::Text(name)) if id == "name" => {
                    let name: String = name.chars().take(linknet::MAX_NAME).collect();
                    // (Kept as it was offered, the name is still the machine's.)
                    if !(self.player_name.is_empty() && name == linknet::default_name()) {
                        self.player_name = name;
                        self.name_edited = true;
                    }
                }
                Event::Activate(id) => clicks.extend(activated(&id)),
                _ => {}
            }
        }
    }
}

/// The save behind the card `id`.
fn slot<'a>(saves: &'a [SaveItem], id: &str) -> Option<&'a SaveItem> {
    saves.get(id.strip_prefix("save")?.parse::<usize>().ok()?)
}

/// What a row's A does.
fn activated(id: &str) -> Option<Click> {
    Some(match id {
        "continue" => Click::Resume,
        "play" => Click::Play,
        "version" => Click::Enter(Level::Version),
        "players" => Click::Players,
        "together" => Click::Enter(Level::Together),
        "saves" => Click::Enter(Level::Saves),
        "settings" => Click::GameSettings,
        "about" => Click::Enter(Level::About),
        "back" => Click::PageBack,
        "join hosted" => Click::NetJoinHosted,
        "host" => Click::NetHost,
        "join" => Click::NetJoin,
        other => Click::Together(other.strip_prefix("players")?.parse().ok()?),
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::{continuing, games, saved_place, Rig, SET};
    use super::*;
    use crate::kit::limits;

    /// Channels on `game`'s channel.
    fn rig(game: &str) -> Rig {
        let mut r = Rig::new(&[], &[]);
        r.l.set_style(Style::Channels);
        r.l.set_games(&games(&SET), &[game.to_string()]);
        r.frame(&[], Vec::new());
        r.frame(&[], Vec::new());
        r.actions.clear();
        r
    }

    fn level(r: &Rig) -> Option<Level> {
        r.l.page.as_ref().map(|p| p.level)
    }

    #[test]
    fn a_after_x_starts_continue_where_it_is_there_and_play_where_not() {
        for view in [ViewMode::Channels, ViewMode::Wall] {
            let mut r = rig("stcc");
            r.l.set_mode(view);
            r.press(1, Nav::Saves).press(1, Nav::Accept);
            assert_eq!(r.played(), [("stcc".to_string(), Start::New)], "{view:?}");
            let mut r = rig("stcc");
            r.l.set_mode(view);
            r.l.places.insert("stcc", saved_place(Start::Resume, None));
            r.press(1, Nav::Saves);
            assert!(r.l.panel.painted("Continue") && r.l.panel.painted("Play from the start"), "{view:?}");
            r.press(1, Nav::Accept);
            assert_eq!(r.played(), [("stcc".to_string(), Start::Resume)], "{view:?}");
        }
    }

    #[test]
    fn a_game_with_nothing_saved_has_no_continue_row() {
        let mut r = rig("stcc");
        r.cont = continuing("stcc", Start::New);
        r.press(1, Nav::Saves);
        assert!(r.l.panel.painted("Play") && !r.l.panel.painted("Continue"));
        r.press(1, Nav::Continue);
        assert!(r.played().is_empty());
    }

    #[test]
    fn the_press_that_opens_the_panel_does_nothing_in_it() {
        let mut r = rig("stcc");
        r.frame(&[Nav::Saves], Vec::new());
        r.frame(&[Nav::Accept], Vec::new());
        assert_eq!(level(&r), Some(Level::Main));
        assert!(r.played().is_empty());
    }

    #[test]
    fn the_wall_stays_behind_the_panel_and_starts_no_preview() {
        let mut r = rig("stcc");
        r.l.set_mode(ViewMode::Wall);
        r.press(1, Nav::Saves);
        assert!(r.l.page.is_some() && !r.l.wants_preview());
        assert!(!r.l.front.painted("Quit"), "no hint of the Wall's beside the panel's");
        r.press(1, Nav::Back);
        assert!(r.l.page.is_none());
        assert_eq!((r.l.mode, r.selected()), (ViewMode::Wall, "stcc"));
    }

    #[test]
    fn a_pad_goes_past_the_name_and_is_told_it_needs_a_keyboard() {
        let mut r = rig("stcc");
        r.l.open_page(Level::Together, false);
        // Up from the first row is round to the last: the name. (The panel's
        // first frame takes no press.)
        r.frame(&[], Vec::new());
        r.press(1, Nav::Up);
        assert!(r.l.panel.painted(NEEDS_KEYBOARD) && r.l.panel.painted("Your name"));
        // Only there: the rows stay where they were.
        let at = r.l.panel.row_rect("name");
        r.press(1, Nav::Up);
        assert!(!r.l.panel.painted(NEEDS_KEYBOARD));
        assert_eq!(r.l.panel.row_rect("name"), at);
        r.press(1, Nav::Down);
        r.actions.clear();
        r.press(1, Nav::Accept);
        assert!(r.actions.is_empty() && !r.l.panel.holds_keys(), "{}", r.actions.len());
        r.press(1, Nav::Up).press(1, Nav::Accept);
        assert!(matches!(r.actions.last(), Some(Action::NetJoin { .. })), "the row above the name");
    }

    #[test]
    fn a_keyboard_types_the_name() {
        let mut r = rig("stcc");
        r.l.open_page(Level::Together, false);
        r.frame(&[], Vec::new());
        r.frame(&[], Vec::new());
        r.key(egui::Key::ArrowUp);
        r.key(egui::Key::Enter);
        assert!(r.l.panel.holds_keys(), "typing");
        r.frame(&[], Vec::new());
        r.frame(&[], vec![egui::Event::Text("Z".into())]);
        r.key(egui::Key::Enter);
        assert!(r.l.player_name.ends_with('Z'), "{:?}", r.l.player_name);
        assert!(r.actions.iter().any(|a| matches!(a, Action::SetPlayerName(n) if n.ends_with('Z'))));
    }

    #[test]
    fn every_level_and_the_way_back() {
        let mut r = rig("stcc");
        // Play, Play together, Saves (none yet), Game settings, About.
        r.press(1, Nav::Saves).press(1, Nav::Up).press(1, Nav::Accept);
        assert_eq!(level(&r), Some(Level::About));
        r.press(1, Nav::Accept);
        assert_eq!(level(&r), Some(Level::Main), "the About level's Back");
        r.press(1, Nav::Up);
        r.actions.clear();
        r.press(1, Nav::Accept);
        assert!(matches!(r.actions[..], [Action::GameSettings]));
        r.press(1, Nav::Back);
        assert_eq!(level(&r), None);
    }

    /// The Version list lies over the panel: the current one ticked, a
    /// choice closes it and changes what is played.
    #[test]
    fn a_version_is_chosen_from_the_list_over_the_panel() {
        let mut r = Rig::new(&[], &[]);
        r.l.set_style(Style::Channels);
        r.l.set_games(&games(&["daytona", "daytonase", "daytonat"]), &["daytona".to_string()]);
        r.press(1, Nav::Saves).press(1, Nav::Down).press(1, Nav::Accept);
        assert_eq!(level(&r), Some(Level::Version));
        assert!(r.l.panel.painted("Version") && r.l.panel.painted("Hack"), "{:?}", r.texts());
        r.press(1, Nav::Back);
        assert_eq!(level(&r), Some(Level::Main));
        r.press(1, Nav::Accept).press(1, Nav::Down).press(1, Nav::Accept);
        assert_eq!(level(&r), Some(Level::Main));
        assert_ne!(r.selected(), "daytona");
    }

    #[test]
    fn every_level_fits_the_kit_s_limits() {
        let mut r = rig("stcc");
        r.l.open_page(Level::Main, false);
        let (card, game) = (r.l.cur.unwrap(), r.l.version().unwrap());
        let ctx = r.ctx.clone();
        let mut page = r.l.page.take().unwrap();
        let mut info = r.l.page_info(&ctx, &mut page, card, game);
        info.hosted = Some(("W".repeat(linknet::MAX_NAME), 1, 8));
        (info.cabinet, info.used, info.on_screen) = (2, 5, 4);
        info.versions = SET.iter().map(|id| romset::games::find(id).unwrap()).collect();
        info.about = vec!["One.".into(), "Two.".into()];
        let place = Some(saved_place(Start::Resume, None));
        let mut screens = Vec::new();
        for no_preview in [None, Some("stcc.zip: not a zip archive")] {
            let now = Now { place, picture: "Arcade original", progress: Some(0.5), no_preview, name: "" };
            for level in [Level::Main, Level::Version, Level::Together, Level::Saves, Level::About] {
                screens.push(screen(level, &info, &now, &[]));
            }
        }
        assert_eq!(limits::problems(&screens, &[]), Vec::<String>::new());
    }

    /// A frame with several presses at once.
    fn at_once(r: &mut Rig, navs: &[Nav]) {
        r.frame(navs, Vec::new());
        r.frame(&[], Vec::new());
    }

    #[test]
    fn a_direction_in_the_same_frame_does_not_change_whose_button_it_was() {
        let mut r = rig("stcc");
        at_once(&mut r, &[Nav::Accept, Nav::Right]);
        assert_eq!(r.played(), [("stcc".to_string(), Start::New)]);
        let mut r = rig("stcc");
        at_once(&mut r, &[Nav::Saves, Nav::Right]);
        assert_eq!((r.selected(), level(&r)), ("stcc", Some(Level::Main)));
        // Down is a version of the card it was pressed on.
        let mut r = Rig::new(&[], &[]);
        r.l.set_style(Style::Channels);
        r.l.set_games(&games(&["daytona", "daytonase", "hotd"]), &["daytona".to_string()]);
        r.frame(&[], Vec::new());
        r.actions.clear();
        at_once(&mut r, &[Nav::Down, Nav::Right]);
        let chosen: Vec<_> = r
            .actions
            .iter()
            .filter_map(|a| match a {
                Action::Version { title, set } => Some((title.as_str(), set.as_str())),
                _ => None,
            })
            .collect();
        assert_eq!(chosen, [("daytona", "daytonase")]);
    }

    /// A game played from the panel leaves a save: the panel says so, and A
    /// is on Continue, not on starting over.
    #[test]
    fn back_from_a_game_the_panel_is_read_again() {
        // (A set no other test keeps saves for.)
        let _ = std::fs::remove_dir_all(saves::dir("skytargt"));
        let mut r = Rig::new(&[], &[]);
        r.l.set_style(Style::Channels);
        r.l.set_games(&games(&["skytargt", "hotd"]), &["skytargt".to_string()]);
        r.frame(&[], Vec::new());
        r.press(1, Nav::Saves).press(1, Nav::Down);
        assert!(r.l.panel.painted("None yet"));
        std::fs::create_dir_all(saves::dir("skytargt")).unwrap();
        std::fs::write(saves::resume_file("skytargt"), b"state").unwrap();
        r.l.places.insert("skytargt", saved_place(Start::Resume, None));
        r.l.back_from_game();
        r.press(1, Nav::Up).press(1, Nav::Down).press(1, Nav::Up);
        assert!(r.l.panel.painted("1 saved") && !r.l.panel.painted("None yet"), "{:?}", r.texts());
        r.l.back_from_game();
        r.press(1, Nav::Accept).press(1, Nav::Accept);
        assert_eq!(r.played().first(), Some(&("skytargt".to_string(), Start::Resume)));

        // A file that is no save says why A does nothing on it, and the
        // state a fresh run replaced is offered.
        std::fs::write(saves::before_file("skytargt"), b"state").unwrap();
        r.l.back_from_game();
        r.actions.clear();
        r.l.open_page(Level::Saves, false);
        r.press(1, Nav::Down).press(1, Nav::Up);
        assert!(r.l.panel.painted("Before that") && r.l.panel.painted("Can't load: not a save it can read."));
        r.press(1, Nav::Accept);
        assert!(r.played().is_empty());
        std::fs::remove_dir_all(saves::dir("skytargt")).unwrap();
    }

    #[test]
    fn a_save_says_why_it_cannot_be_loaded() {
        let mut save = SlotInfo {
            time: SystemTime::now(),
            made_by: Some("9.9.9".into()),
            loads: false,
            thumb: None,
            cheats: Vec::new(),
        };
        assert_eq!(saves::cannot_load(&save), Some("Can't load: needs a newer reModel."));
        save.loads = true;
        assert_eq!(saves::cannot_load(&save), None);
    }

    #[test]
    fn a_game_gone_in_a_rescan_takes_its_panel_with_it() {
        let mut r = rig("stcc");
        r.press(1, Nav::Saves);
        r.l.set_games(&games(&["daytona", "hotd"]), &[]);
        r.press(1, Nav::Up);
        assert_eq!(level(&r), None);
    }

    #[test]
    fn joining_from_the_banner_shows_the_game_a_filter_hid() {
        let mut r = rig("stcc");
        r.l.set_filter(Filter::Kind(romset::Kind::Racing));
        r.l.lan_hosts = vec![linknet::Found {
            addr: "192.168.1.20:47890".parse().unwrap(),
            game: "vf2".into(),
            name: "Sam".into(),
            players: 1,
            max: 2,
            version: env!("CARGO_PKG_VERSION").into(),
            rom_hash: None,
            delay: 2,
            lobby: linknet::Lobby::Open,
            addrs: Vec::new(),
            mdns: true,
            broadcast: false,
        }];
        r.l.apply(Click::LanJoin, &tests_view(), &mut r.actions);
        assert_eq!((r.selected(), r.l.filter), ("vf2", Filter::All));
        assert!(r.l.index().is_some());
    }

    fn tests_view() -> View<'static> {
        View {
            preview: None,
            progress: None,
            no_preview: None,
            resume: None,
            cont: None,
            menu_open: false,
            capturing: false,
            menu_owns_keys: false,
            resting: false,
            bezel: false,
            picture: "",
        }
    }
}
