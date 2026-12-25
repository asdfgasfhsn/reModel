//! A game's page in Channels (X, "Game page"): the kit's game page, its
//! picture grown from the channel or tile the player came from. The levels
//! and the way back are [`page`]'s: playing together lies over the page, the
//! rest is on it.

use super::channels::CHANNEL_SHAPE;
use super::page::{Info, Level};
use super::*;
use crate::kit::front::Channel;
use crate::kit::spec::{Entry, GameAction, GameView, Row, Screen, Shelf, SidePanel, Slot, Tab};
use crate::kit::{Event, Input, Layout as Screens, Source, Value};
use romset::VariantKind;

/// The kit's picture handles for the slots' thumbnails start here.
const PICTURE: u64 = 100;

/// The shelf's tabs, in order.
const TABS: [&str; 4] = ["Saves", "Controls", "About", "Extras"];
const SAVES: usize = 0;
const ABOUT: usize = 2;

const NEEDS_KEYBOARD: &str = "Your name needs a keyboard.";

const SAVES_LEAD: &str = "Start the game from a save. Saving is in the pause menu.";
const NO_SAVES: &str = "No saves yet. Quick save from the pause menu while you play and it shows up here with its \
                        picture and time. reModel also keeps your place when you leave a game.";

/// What the page says that is not the game's: the preview, where the player
/// stands.
struct Now<'a> {
    /// Where this version can be picked up.
    place: Option<Place>,
    picture: &'static str,
    no_preview: Option<&'a str>,
    bezel: bool,
}

fn act(id: &str, name: &str) -> Row {
    Row::action(id, name, "", false)
}

fn actions(info: &Info, now: &Now) -> (Vec<GameAction>, String) {
    let broken = now.no_preview.and_then(channels::broken_file);
    let one =
        |id: &str, label: &str| GameAction { id: id.into(), label: label.into(), note: String::new(), off: false };
    let mut out = Vec::new();
    let mut reason = String::new();
    let place = now.place.filter(|_| broken.is_none());
    if let Some(p) = place {
        let mut a = one("continue", "Continue");
        a.note = age(p.at);
        a.off = p.why_not.is_some();
        reason = p.why_not.unwrap_or_default().to_string();
        out.push(a);
    }
    let mut play = one("play", if place.is_some() { "Play from the start" } else { "Play" });
    if let Some(why) = broken {
        play.off = true;
        reason = format!("Can't start: {why}.");
    }
    out.push(play);
    if info.cabinet > 1 {
        out.push(one("players", "Players"));
    }
    if info.links {
        let mut a = one("together", "Play together");
        a.off = !info.link_ok;
        if a.off && reason.is_empty() {
            reason = "Link play is not for this version.".into();
        }
        out.push(a);
    }
    out.push(one("settings", "Game settings"));
    (out, reason)
}

/// The version's name, with what sets it apart.
fn version_name(g: &romset::Game) -> String {
    let mut name = library::version_label(g);
    match romset::variants::get(g.id).map(|v| v.kind) {
        Some(VariantKind::Hack) => name += " · Hack",
        Some(VariantKind::Prototype) => name += " · Prototype",
        _ => {}
    }
    name
}

fn version(info: &Info) -> (Option<Row>, String) {
    let n = info.versions.len();
    if n < 2 {
        return (None, "The only version.".into());
    }
    let at = info.versions.iter().position(|g| g.id == info.game.id).unwrap_or(0);
    let names: Vec<String> = info.versions.iter().map(|g| version_name(g)).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let row = Row::stepper("version", "Version", &names, at);
    let mut note = format!("{} of {n} versions.", at + 1);
    if crate::link::title_links(info.game.id) && !info.link_ok {
        note += " No link play in this one.";
    }
    (Some(row), note)
}

/// What a pad's inputs do in the game, the first player's.
fn pad_controls(game: &romset::Game) -> Vec<(String, String)> {
    let c = &game.controls;
    let first = |name: &str| c.role_of(name).is_none_or(|r| r.player == 1);
    let mut out: Vec<(String, String)> = Vec::new();
    if !c.guns.is_empty() {
        out.push(("Mouse, touch or a stick".into(), "Aim".into()));
    }
    for a in c.analogs.iter().filter(|a| first(a.name)) {
        if !a.axis.label().is_empty() {
            let axis = a.axis.label();
            let axis =
                axis.chars().next().map_or_else(String::new, |f| f.to_uppercase().to_string() + &axis[f.len_utf8()..]);
            out.push((axis, a.label()));
        }
    }
    for b in c.buttons.iter().filter(|b| first(b.name)) {
        if let Some(pad) = b.pad.first() {
            out.push((pad.label().to_string(), b.label()));
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|(_, what)| seen.insert(what.clone()));
    out.truncate(12);
    out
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

fn shelf(tab: usize, info: &Info, now: &Now, saves: &[SaveItem]) -> Shelf {
    let row = |id: &str, name: &str, value: &str| Entry::Row(Row::link(id, name, value));
    let fact = |what: &str, says: String| (what.to_string(), says);
    match TABS.get(tab).copied() {
        Some("Saves") => {
            let entries = slot_entries(saves);
            let lead = if entries.is_empty() { NO_SAVES } else { SAVES_LEAD };
            Shelf { lead: lead.into(), entries, ..Shelf::default() }
        }
        Some("Controls") => Shelf {
            lead: "On a gamepad, as the game comes.".into(),
            facts: pad_controls(info.game),
            entries: vec![row("controls", "Change controls", "")],
            ..Shelf::default()
        },
        Some("About") => {
            let g = info.game;
            let players = match (info.links, info.cabinet) {
                (true, _) => format!("Up to {} linked", info.machines.unwrap_or(2)),
                (false, n) if n > 1 => format!("{n} on one cabinet"),
                _ => "1 player".into(),
            };
            // (The line is the title's: another version may differ.)
            let state = romset::games::state::of(g.id).filter(|_| g.id == info.card.id);
            Shelf {
                facts: vec![
                    fact("Board", g.board.name().into()),
                    fact("Year", g.year.to_string()),
                    fact("Kind", g.genre.into()),
                    fact("Cabinet", g.cabinet.name().into()),
                    fact("Players", players),
                    fact("Versions", info.versions.len().max(1).to_string()),
                ],
                lines: state.map(str::to_string).into_iter().chain(info.about.iter().cloned()).collect(),
                ..Shelf::default()
            }
        }
        _ => {
            let mut entries = vec![row("picture", "Picture", now.picture)];
            if now.bezel {
                entries.push(row("bezel", "Bezel", "Has its own art"));
            }
            Shelf { entries, ..Shelf::default() }
        }
    }
}

/// Playing together: the side panel, over the page.
fn together(info: &Info, name: &str) -> Screen {
    let named = |mut row: Row| {
        row.accept_hint = Some("Choose".to_string());
        Entry::Row(row)
    };
    let here: Vec<Entry> = (2..=info.on_screen)
        .map(|n| named(act(&format!("players{n}"), &format!("{n} players on this screen"))))
        .collect();
    let mut net = Vec::new();
    if let Some((host, players, max)) = &info.hosted {
        let value = format!("{players} of {max}");
        net.push(named(Row::link("join hosted", &format!("Join {host}'s game"), &value)));
    }
    net.push(named(Row::link("host", "Host a network game", "")));
    net.push(named(Row::link("join", "Join a network game", "")));
    let name = if name.is_empty() { linknet::default_name() } else { name.to_string() };
    let blocks = vec![here, net, vec![named(Row::text("name", "Your name", &name))]];
    let panel = SidePanel {
        game: super::wall::facts(info.game),
        heading: "Play together".into(),
        blocks: blocks.into_iter().filter(|b| !b.is_empty()).collect(),
        ..SidePanel::default()
    };
    Screen { layout: Screens::Side(panel), over: None }
}

/// The page: `tab` of its shelf, `hero` in its picture, grown from `from`.
fn screen(tab: usize, info: &Info, now: &Now, saves: &[SaveItem], mut hero: Channel, from: Option<Rect>) -> Screen {
    let (actions, mut reason) = actions(info, now);
    let (version, note) = version(info);
    let g = info.card;
    let kind = if g.cabinet == romset::Cabinet::Special { "Its own" } else { g.cabinet.name() };
    if reason == hero.state {
        reason.clear();
    }
    // (The picture alone: there is no room for art beside it here.)
    hero.bezel = None;
    let view = GameView {
        kicker: format!("{} · {} cabinet", super::wall::facts(info.game), kind),
        title: g.title.to_string(),
        state: hero.state.clone(),
        actions,
        reason,
        version,
        note,
        tabs: TABS.iter().map(|t| Tab::new(t)).collect(),
        tab,
        shelf: shelf(tab, info, now, saves),
        hero,
        from,
        covered: false,
    };
    Screen { layout: Screens::Game(Box::new(view)), over: None }
}

impl Launcher {
    /// One frame of the game's page (input withheld while something lies over
    /// it: `blocked`). `navs` are the pad's presses, or the keyboard's
    /// (`from_keys`).
    pub(super) fn game_frame(
        &mut self,
        ctx: &egui::Context,
        view: &View,
        navs: Vec<Nav>,
        from_keys: bool,
        blocked: bool,
        clicks: &mut Vec<Click>,
    ) {
        let (Some(card), Some(game)) = (self.cur, self.version()) else { return };
        self.channel_art(ctx);
        let Some(mut page) = self.page.take() else { return };
        // The second press of a double click that opened the page plays.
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
        // (Where it grows from, as it was on the frame that opened it.)
        if !std::mem::replace(&mut page.placed, true) {
            let (full, s) = (ctx.content_rect(), crate::theme::scale(ctx));
            page.from = match self.mode {
                ViewMode::Wall => self.front.chosen_tile(),
                _ => Some(crate::kit::front::picture_rect(crate::kit::marquee::pane(full, s), CHANNEL_SHAPE)),
            };
        }
        // Saves and About are tabs of the page.
        let level = page.level;
        let mut seek = page.seek.take();
        match level {
            Level::Saves => (page.tab, page.level) = (SAVES, Level::Main),
            Level::About => (page.tab, page.level) = (ABOUT, Level::Main),
            Level::Version => {
                page.level = Level::Main;
                seek = Some("version".to_string());
            }
            _ => {}
        }
        let info = self.page_info(ctx, &mut page, card, game);
        // A place that can't be loaded starts on its card, not on Play.
        if seek.as_deref() == Some("saves") {
            page.tab = SAVES;
            let from = self.places.get(game.id).map(|p| p.from);
            seek = page.saves.iter().position(|i| Some(i.from) == from).map(|i| format!("save{i}"));
        }
        if let Some(target) = seek {
            self.panel.focus(&target);
        }
        page.pending = None;
        for (i, item) in page.saves.iter().enumerate() {
            if let Some(thumb) = &item.thumb {
                self.panel.set_picture(PICTURE + i as u64, thumb.id());
            }
        }
        let hero = self.channel_data(ctx, view);
        let now = Now {
            place: self.places.get(game.id).copied(),
            picture: view.picture,
            no_preview: view.no_preview,
            bezel: self.covers.bezel(game).is_some(),
        };
        let mut screen = screen(page.tab, &info, &now, &page.saves, hero, page.from);
        // Playing together lies over the page, which stays as it was.
        if page.level == Level::Together {
            if let Screens::Game(g) = &mut screen.layout {
                g.covered = true;
            }
            self.backing.set_source(if self.pad_used { Source::Pad } else { Source::Keys });
            self.backing.show(ctx, &screen, &Input::default());
            screen = together(&info, &self.player_name);
            // (A pad is told why A does nothing on the name.)
            let on_name = self.pad_used && self.panel.focused_row(&screen) == Some("name");
            if let (true, Screens::Side(panel)) = (on_name, &mut screen.layout) {
                panel.version = NEEDS_KEYBOARD.into();
            }
        }
        let typing = ctx.egui_wants_keyboard_input();
        let mut pad = Vec::new();
        let cont = view.cont.is_some_and(|c| c.game.id == game.id && c.from != Start::New);
        for nav in navs.into_iter().filter(|_| !blocked) {
            match nav {
                Nav::Start | Nav::Settings if !typing => clicks.push(Click::Settings),
                // Y on a game's page continues that game, never another.
                Nav::Continue if cont => clicks.push(Click::Continue),
                Nav::Start | Nav::Settings | Nav::Continue => {}
                other => pad.push((other, false)),
            }
        }
        self.panel.set_source(if self.pad_used { Source::Pad } else { Source::Keys });
        // (Under the menu it is seen and takes nothing.)
        let input = Input { pad: &pad, from_keys, ..Input::default() };
        let events = self.panel.show(ctx, &screen, &input).events;
        for event in events.into_iter().filter(|_| !blocked) {
            match event {
                Event::Back | Event::Close => clicks.push(Click::PageBack),
                Event::SubTab(i) => page.tab = i,
                Event::Slot(id) => {
                    let item = slot(&page.saves, &id).filter(|item| item.info.as_ref().is_some_and(|i| i.loads));
                    clicks.extend(item.map(|item| Click::Load(item.from)));
                }
                Event::Set(id, Value::Index(i)) if id == "version" => {
                    clicks.extend(info.versions.get(i).map(|&v| Click::SetVersion(v)));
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
        self.page = Some(page);
    }
}

/// The save behind the card `id`.
fn slot<'a>(saves: &'a [SaveItem], id: &str) -> Option<&'a SaveItem> {
    saves.get(id.strip_prefix("save")?.parse::<usize>().ok()?)
}

/// What a button's or a row's A does.
fn activated(id: &str) -> Option<Click> {
    Some(match id {
        "continue" => Click::Resume,
        "play" => Click::Play,
        "players" => Click::Players,
        "together" => Click::Enter(Level::Together),
        "settings" | "picture" | "controls" | "bezel" => Click::GameSettings,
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
    fn a_game_with_nothing_saved_has_no_continue_button() {
        let mut r = rig("stcc");
        r.cont = continuing("stcc", Start::New);
        r.press(1, Nav::Saves);
        assert!(r.l.panel.painted("Play") && !r.l.panel.painted("Continue"));
        r.press(1, Nav::Continue);
        assert!(r.played().is_empty());
    }

    #[test]
    fn the_press_that_opens_the_page_does_nothing_on_it() {
        let mut r = rig("stcc");
        r.frame(&[Nav::Saves], Vec::new());
        r.frame(&[Nav::Accept], Vec::new());
        assert_eq!(level(&r), Some(Level::Main));
        assert!(r.played().is_empty());
    }

    #[test]
    fn the_page_from_the_wall_has_the_preview_and_goes_back_to_the_wall() {
        let mut r = rig("stcc");
        r.l.set_mode(ViewMode::Wall);
        r.frame(&[], Vec::new());
        r.press(1, Nav::Saves);
        assert!(r.l.page.is_some() && r.l.wants_preview());
        // It grows from the tile the player was on.
        assert!(r.l.page.as_ref().unwrap().from.is_some_and(|f| f.width() < f.height()));
        r.press(1, Nav::Back);
        assert!(r.l.page.is_none() && !r.l.wants_preview());
        assert_eq!((r.l.mode, r.selected()), (ViewMode::Wall, "stcc"));
    }

    #[test]
    fn a_pad_goes_past_the_name_and_is_told_it_needs_a_keyboard() {
        let mut r = rig("stcc");
        r.l.open_page(Level::Together, false);
        r.frame(&[], Vec::new());
        // Up from the first row is round to the last: the name.
        r.press(1, Nav::Up);
        assert!(r.l.panel.painted(NEEDS_KEYBOARD) && r.l.panel.painted("Your name"), "{:?}", r.texts());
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
    fn every_action_the_shelf_s_tabs_and_the_way_back() {
        let mut r = rig("stcc");
        r.press(1, Nav::Saves);
        for text in
            ["Play", "Play together", "Game settings", "Saves", "Controls", "About", "Extras", "The only version."]
        {
            assert!(r.l.panel.painted(text), "{text}: {:?}", r.texts());
        }
        // LB and RB turn the shelf, not the places, and stop at its ends.
        r.press(1, Nav::PrevGroup);
        assert_eq!(r.l.page.as_ref().unwrap().tab, SAVES);
        r.press(2, Nav::NextGroup);
        assert_eq!(r.l.page.as_ref().unwrap().tab, ABOUT);
        assert!(r.l.panel.painted("Board") && r.l.panel.painted_part("car and gearbox select"), "{:?}", r.texts());
        assert_eq!(r.l.mode, ViewMode::Channels);
        r.actions.clear();
        r.press(2, Nav::Right).press(1, Nav::Accept);
        assert!(matches!(r.actions[..], [Action::GameSettings]), "{}", r.actions.len());
        // Play together lies over the page; B goes back to it, then out.
        r.press(1, Nav::Left).press(1, Nav::Accept);
        assert_eq!(level(&r), Some(Level::Together));
        r.press(1, Nav::Back);
        assert_eq!(level(&r), Some(Level::Main));
        r.press(1, Nav::Back);
        assert_eq!(level(&r), None);
    }

    #[test]
    fn a_version_is_stepped_where_it_stands() {
        let mut r = Rig::new(&[], &[]);
        r.l.set_style(Style::Channels);
        r.l.set_games(&games(&["daytona", "daytonase", "daytonat"]), &["daytona".to_string()]);
        r.frame(&[], Vec::new());
        r.press(1, Nav::Saves).press(1, Nav::Down).press(1, Nav::Right);
        assert_eq!(level(&r), Some(Level::Main));
        assert_ne!(r.l.version().unwrap().id, "daytona");
        let first = r.l.version().unwrap().id;
        // (The focus stays on the stepper.)
        r.press(1, Nav::Right);
        assert_ne!(r.l.version().unwrap().id, first);
    }

    #[test]
    fn the_page_fits_at_three_window_shapes() {
        for size in [vec2(1280.0, 720.0), vec2(1024.0, 768.0), vec2(3440.0, 1440.0)] {
            let mut r = rig("stcc");
            r.size = size;
            r.l.places.insert("stcc", saved_place(Start::Resume, None));
            r.press(1, Nav::Saves);
            r.press(6, Nav::Right);
            let screen = Rect::from_min_size(egui::Pos2::ZERO, size);
            for text in ["Continue", "Play from the start", "Play together", "Game settings", "Extras"] {
                let at = r.l.panel.text_at(text).unwrap_or_else(|| panic!("{text} at {size:?}"));
                assert!(screen.contains_rect(at), "{text} {at:?} {size:?}");
            }
        }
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

    /// A game played from the page leaves a save: the page is read again,
    /// and A is on Continue, not on starting over.
    #[test]
    fn back_from_a_game_the_page_is_read_again() {
        // (A set no other test keeps saves for.)
        let _ = std::fs::remove_dir_all(saves::dir("skytargt"));
        let mut r = Rig::new(&[], &[]);
        r.l.set_style(Style::Channels);
        r.l.set_games(&games(&["skytargt", "hotd"]), &["skytargt".to_string()]);
        r.frame(&[], Vec::new());
        r.press(1, Nav::Saves);
        assert!(r.l.panel.painted_part("No saves yet"));
        std::fs::create_dir_all(saves::dir("skytargt")).unwrap();
        std::fs::write(saves::resume_file("skytargt"), b"state").unwrap();
        r.l.places.insert("skytargt", saved_place(Start::Resume, None));
        r.l.back_from_game();
        r.press(1, Nav::Up).press(1, Nav::Down).press(1, Nav::Up);
        assert!(r.l.panel.painted("Where you left off"), "{:?}", r.texts());
        r.l.back_from_game();
        r.press(1, Nav::Accept).press(1, Nav::Accept);
        assert_eq!(r.played().first(), Some(&("skytargt".to_string(), Start::Resume)));

        // A file that is no save says why on its card, and the state a fresh
        // run replaced is offered.
        std::fs::write(saves::before_file("skytargt"), b"state").unwrap();
        r.l.back_from_game();
        r.actions.clear();
        r.l.open_page(Level::Saves, false);
        r.press(1, Nav::Down).press(1, Nav::Up);
        assert!(r.l.panel.painted("Before that"), "{:?}", r.texts());
        std::fs::remove_dir_all(saves::dir("skytargt")).unwrap();
    }

    #[test]
    fn every_tab_fits_the_kit_s_limits() {
        let mut r = rig("stcc");
        r.l.open_page(Level::Main, false);
        r.frame(&[], Vec::new());
        let (card, game) = (r.l.cur.unwrap(), r.l.version().unwrap());
        let ctx = r.ctx.clone();
        let mut page = r.l.page.take().unwrap();
        let mut info = r.l.page_info(&ctx, &mut page, card, game);
        info.hosted = Some(("W".repeat(linknet::MAX_NAME), 1, 8));
        (info.links, info.link_ok, info.cabinet, info.on_screen) = (true, true, 2, 4);
        info.versions = SET.iter().map(|id| romset::games::find(id).unwrap()).collect();
        let now = Now {
            place: Some(saved_place(Start::Resume, None)),
            picture: "Arcade original",
            no_preview: None,
            bezel: true,
        };
        let view = tests_view();
        let mut screens = Vec::new();
        for tab in 0..TABS.len() {
            let hero = r.l.channel_data(&ctx, &view);
            screens.push(screen(tab, &info, &now, &[], hero, None));
        }
        screens.push(together(&info, ""));
        assert_eq!(limits::problems(&screens, &[]), Vec::<String>::new());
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
    fn a_game_gone_in_a_rescan_takes_its_page_with_it() {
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
