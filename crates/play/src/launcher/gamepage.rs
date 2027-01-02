//! A game's page in Channels (X, "Game page"): the kit's game page, its
//! picture grown from the channel or tile the player came from. The levels
//! and the way back are [`page`]'s: playing together lies over the page, the
//! rest is on it.

// (A set of either board: `kit::spec::Entry` is a row of the kit.)
use super::channels::CHANNEL_SHAPE;
use super::covershelf::{self, CoverShelf};
use super::page::{GamePage, Info, Level};
use super::*;
use crate::controls::PadStyle;
use crate::figure::{Art, Figure, Mark, Part};
use crate::kit::front::Channel;
use crate::kit::marquee;
use crate::kit::motion::Pace;
use crate::kit::spec::{Entry, GameAction, GameView, Row, Screen, Shelf, SidePanel, Slot, Tab};
use crate::kit::{Event, Input, Layout as Screens, Source, Value};
use romset::catalogue::Entry as Set;
use romset::{PadButton, VariantKind};

/// The kit's picture handles for the slots' thumbnails start here.
const PICTURE: u64 = 100;

/// The shelf's tabs, in order.
const TABS: [&str; 4] = ["Saves", "Controls", "About", "Cover"];
const SAVES: usize = 0;
const CONTROLS: usize = 1;
#[cfg(test)]
const ABOUT: usize = 2;
const COVER: usize = 3;

const NO_SAVES: &str = "Quick save from the pause menu while you play, and the moment shows up here as a \
                        picture. reModel also keeps your place when you leave a game.";

/// What the page says that is not the game's: the preview, where the player
/// stands.
struct Now<'a> {
    /// Where this version can be picked up.
    place: Option<Place>,
    no_preview: Option<&'a str>,
    /// The Cover tab's row.
    covers: Shelf,
    played: Option<crate::playtime::Record>,
    /// Where Back goes: "Games", "Together".
    home: &'static str,
    /// Who plays this version.
    players: crate::players::Summary,
}

fn act(id: &str, name: &str) -> Row {
    Row::action(id, name, "", false)
}

fn actions(info: &Info, now: &Now) -> (Vec<GameAction>, String) {
    let broken = now.no_preview.and_then(channels::broken_file);
    let one = |id: &str, label: &str| GameAction { id: id.into(), label: label.into(), off: false };
    let mut out = Vec::new();
    let mut reason = String::new();
    // Only a damaged archive is sure not to start: chips said to be missing
    // may be found in another, so Play stays.
    let damaged = broken.as_ref().filter(|why| !why.ends_with("missing files"));
    let place = now.place.filter(|_| damaged.is_none());
    if let Some(p) = place {
        let mut a = one("continue", "Continue");
        // Nor with the game's files unreadable (greyed, not gone: the
        // place is still there once they are back).
        a.off = p.why_not.is_some() || broken.is_some();
        reason = p.why_not.unwrap_or_default().to_string();
        out.push(a);
    }
    let mut play = one("play", if place.is_some() { "Play from the start" } else { "Play" });
    if let Some(why) = &broken {
        play.off = damaged.is_some();
        reason = format!("Can't start: {why}.");
    }
    out.push(play);
    // (One button about other people: a linked game asks how many first, one
    // cabinet has nothing to ask.)
    if info.cabinet > 1 && !info.links {
        out.push(one("players", "Play together"));
    }
    if info.links {
        let mut a = one("together", "Play together");
        a.off = !info.link_ok;
        if a.off && reason.is_empty() {
            reason = "This version can't be linked.".into();
        }
        out.push(a);
    }
    out.push(one("settings", "Game settings"));
    (out, reason)
}

/// The version's name, with what sets it apart.
fn version_name(g: &Set) -> String {
    let mut name = library::version_label(g);
    match romset::variants::get(g.id).map(|v| v.kind) {
        Some(VariantKind::Hack) => name += " · Hack",
        Some(VariantKind::Prototype) => name += " · Prototype",
        _ => {}
    }
    name
}

/// The version's stepper and "1 of 6", or the one there is.
fn version(info: &Info) -> (Option<Row>, String) {
    let n = info.versions.len();
    if n < 2 {
        return (None, version_name(&info.game));
    }
    let at = info.versions.iter().position(|g| g.id == info.game.id).unwrap_or(0);
    let names: Vec<String> = info.versions.iter().map(version_name).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut row = Row::stepper("version", "Version", &names, at);
    row.accept_hint = Some("Next version".to_string());
    (Some(row), format!("{} of {n}", at + 1))
}

/// "6 h 20 min", "45 min".
fn time_played(seconds: f64) -> String {
    let minutes = (seconds / 60.0) as u64;
    match (minutes / 60, minutes % 60) {
        (0, 0) => "Under a minute".into(),
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// "Last played today at 08:12".
fn last_played(at: SystemTime) -> String {
    let when = saves::day_and_time(at);
    let when = match when.rsplit_once(' ') {
        Some((day, time)) => format!("{day} at {time}"),
        None => when,
    };
    let when = when.replace("Today", "today").replace("Yesterday", "yesterday");
    format!("Last played {when}")
}

/// Where the player stands with this version: a line each, the headline
/// first; a line with nothing behind it is left out.
fn played(now: &Now, left_off: Option<&str>) -> Vec<String> {
    let mut out: Vec<String> = left_off.filter(|l| !l.is_empty()).map(str::to_string).into_iter().collect();
    if let Some(r) = now.played {
        out.extend(r.last.map(last_played));
        if r.seconds >= 60.0 {
            out.push(format!("{} played", time_played(r.seconds)));
        }
    }
    out
}

/// What is in front of the player, in a sentence.
fn played_with(cabinet: romset::Cabinet) -> Option<&'static str> {
    use romset::Cabinet as C;
    Some(match cabinet {
        C::Driving => "a wheel and pedals",
        C::Handlebar => "handlebars",
        C::RideOn => "a board or skis you ride",
        C::Gun => "light guns",
        C::TwinStick => "two levers",
        C::StickAndButtons => "a lever and buttons",
        C::FlightStick => "a flight stick",
        C::Special => return None,
    })
}

/// What a pad's inputs do in the game, the first player's.
fn pad_controls(game: &Set, style: PadStyle) -> Vec<(String, String)> {
    let c = &game.controls();
    let first = |name: &str| c.role_of(name).is_none_or(|r| r.player == 1);
    let mut out: Vec<(String, String)> = Vec::new();
    if !c.guns.is_empty() {
        out.push(("Mouse, touch or a stick".into(), "Aim".into()));
    }
    for a in c.analogs.iter().filter(|a| first(a.name)) {
        let axis = style.axis_name(a.axis);
        if !axis.is_empty() {
            let axis =
                axis.chars().next().map_or_else(String::new, |f| f.to_uppercase().to_string() + &axis[f.len_utf8()..]);
            out.push((axis, a.label()));
        }
    }
    for b in c.buttons.iter().filter(|b| first(b.name)) {
        if let Some(pad) = b.pad.first() {
            out.push((style.name(*pad).to_string(), b.label()));
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|(_, what)| seen.insert(what.clone()));
    out.truncate(12);
    out
}

/// The same, on a drawing of a pad of this style.
fn pad_figure(game: &Set, style: PadStyle) -> Figure {
    let c = &game.controls();
    let first = |name: &str| c.role_of(name).is_none_or(|r| r.player == 1);
    let mut marks: Vec<Mark> = Vec::new();
    let mut add = |part: PadButton, text: String| match marks.iter_mut().find(|m| m.part == Part::Pad(part)) {
        Some(m) if m.text.split(" / ").all(|t| t != text) => m.text = format!("{} / {text}", m.text),
        Some(_) => {}
        None => marks.push(Mark { part: Part::Pad(part), text, lit: false, set: true }),
    };
    if !c.guns.is_empty() {
        add(PadButton::LeftStick, "Aim".into());
    }
    for a in c.analogs.iter().filter(|a| first(a.name)) {
        for b in crate::figure::axis_buttons(a.axis) {
            add(*b, a.label());
        }
    }
    for b in c.buttons.iter().filter(|b| first(b.name)) {
        if let Some(pad) = b.pad.first() {
            add(*pad, b.label());
        }
    }
    Figure { art: Some(Art::pad(style)), marks, ..Figure::default() }
}

/// The saves as cards: when and which version; for one that can't be loaded,
/// why.
fn slot_entries(saves: &[SaveItem], version: &str, versions: bool) -> Vec<Entry> {
    let used = saves.iter().enumerate().filter_map(|(i, item)| {
        let info = item.info.as_ref()?;
        let mut line = saves::day_and_time(info.time);
        if versions {
            line = format!("{line} · {version}");
        }
        if !info.cheats.is_empty() {
            line = format!("{line} · {}", info.cheats.join(", "));
        }
        let broken = match (info.loads, &info.made_by) {
            (true, _) => String::new(),
            (false, Some(by)) => format!("Made by reModel {by}, which this version can't load."),
            (false, None) => "Not a save this version can read.".into(),
        };
        Some(Entry::Slot(Slot {
            id: format!("save{i}"),
            name: item.name.clone(),
            saved: Some([line, broken]),
            picture: item.thumb.as_ref().map(|_| PICTURE + i as u64),
            accept: Some(if item.from == Start::Resume { "Continue" } else { "Load" }),
        }))
    });
    used.collect()
}

fn shelf(tab: usize, info: &Info, now: &Now, saves: &[SaveItem]) -> Shelf {
    let row = |id: &str, name: &str| Entry::Row(Row::link(id, name, ""));
    match TABS.get(tab).copied() {
        Some("Saves") => {
            let entries = slot_entries(saves, &info.version_label, info.versions.len() > 1);
            if entries.is_empty() {
                Shelf { heading: "No saves yet".into(), lead: NO_SAVES.into(), ..Shelf::default() }
            } else {
                Shelf { entries, ..Shelf::default() }
            }
        }
        Some("Controls") => Shelf {
            lead: "On a gamepad, as the game comes.".into(),
            binds: pad_controls(&info.game, crate::controls::pad_in_use()),
            drawn: true,
            entries: vec![row("controls", "Change controls")],
            ..Shelf::default()
        },
        Some("About") => {
            let g = info.game;
            let with = played_with(g.cabinet).map_or_else(String::new, |w| format!(", played with {w}"));
            let kind = g.genre.to_lowercase();
            let board = g.board_name();
            // (Few Model 3 sets have their year noted yet.)
            let year = g.year.map_or_else(String::new, |y| format!("{y} "));
            let article = if year.is_empty() && kind.starts_with(['a', 'e', 'i', 'o', 'u']) { "An" } else { "A" };
            let mut lines = vec![format!("{article} {year}{kind} game on the {board} board{with}.")];
            if !g.ready {
                lines.push(super::EXPERIMENTAL_ABOUT.to_string());
            }
            lines.push(players(info));
            lines.extend(differs(info));
            let record = now.played.filter(|r| r.seconds >= 60.0);
            let figure = record.map(|r| (time_played(r.seconds), r.last.map_or_else(String::new, last_played)));
            Shelf { figure, lines, ..Shelf::default() }
        }
        _ => now.covers.clone(),
    }
}

/// How many can play, and how.
fn players(info: &Info) -> String {
    if info.links && info.link_ok {
        let all = info.machines.unwrap_or(2);
        format!("Up to {all} players over a network, or up to {} on this screen.", info.on_screen)
    } else if info.cabinet > 1 {
        format!("Up to {} players on one cabinet.", info.cabinet)
    } else {
        "For one player.".into()
    }
}

/// What a player would notice about a version other than the main one.
fn differs(info: &Info) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(v) = romset::variants::get(info.game.id) {
        out.push(
            match v.kind {
                VariantKind::Revision => "This version is another official revision.",
                VariantKind::Region => "This version was made for another market.",
                VariantKind::CrossBoard => "This version is the same game on another board.",
                VariantKind::Prototype => "This version is a prototype or location-test build, and may be unfinished.",
                VariantKind::Hack => "This version is a modified set, not an official release.",
            }
            .to_string(),
        );
    }
    out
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
    if let Some(h) = &info.hosted {
        let value = if h.open { format!("{} of {}", h.players, h.max) } else { super::page::Hosted::GONE.into() };
        net.push(named(Row::link("join hosted", &format!("Join {}'s game", h.name), &value)));
    }
    net.push(named(Row::link("host", "Host a network game", "")));
    net.push(named(Row::link("join", "Join a network game", "")));
    let name = if name.is_empty() { linknet::default_name() } else { name.to_string() };
    let row = Row::text("name", "Your name", &name).keyboard(linknet::MAX_NAME);
    let blocks = vec![here, net, vec![named(row)]];
    let panel = SidePanel {
        game: super::wall::facts(&info.game),
        heading: "Play together".into(),
        blocks: blocks.into_iter().filter(|b| !b.is_empty()).collect(),
        ..SidePanel::default()
    };
    Screen { layout: Screens::Side(panel), over: None }
}

/// What the page shows of the game besides what [`Info`] says.
struct Look {
    logo: Option<(egui::TextureId, f32)>,
    poster: Option<egui::TextureId>,
}

/// The page: `tab` of its shelf, `hero` in its picture, grown from `from`.
fn screen(
    tab: usize,
    info: &Info,
    now: &Now,
    saves: &[SaveItem],
    mut hero: Channel,
    look: Look,
    from: Option<Rect>,
) -> Screen {
    let (actions, mut reason) = actions(info, now);
    let (version, version_note) = version(info);
    let g = info.card;
    let cabinet = match g.cabinet {
        romset::Cabinet::Special => String::new(),
        c => format!("{} cabinet", c.name()),
    };
    // (A preview being made has its line along the picture; words here would
    // push the rest down and let it back.)
    let mut state = hero.state.clone();
    // Said once: a start that can't be made has its reason by the buttons.
    if reason.starts_with("Can't start") {
        state.clear();
    }
    if reason == state || hero.left_off.as_ref().is_some_and(|l| l.head == reason) {
        reason.clear();
    }
    let played = played(now, hero.left_off.as_ref().map(|l| l.head.as_str()));
    let facts = std::mem::take(&mut hero.facts);
    let view = GameView {
        home: now.home,
        logo: look.logo,
        title: g.title.to_string(),
        facts,
        state,
        actions,
        reason,
        version,
        version_note,
        players: Row::link("who", "Players", &now.players.value).help("Who plays, and which controller is whose."),
        players_short: now.players.short.clone(),
        played,
        tabs: TABS.iter().map(|t| Tab::new(t)).collect(),
        tab,
        shelf: shelf(tab, info, now, saves),
        hero,
        cabinet,
        poster: look.poster,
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
        // Choosing the cover is a page of its own, over this one.
        if let Some(cover) = &mut page.cover {
            let pad: Vec<(Nav, bool)> = navs.into_iter().filter(|_| !blocked).map(|n| (n, false)).collect();
            let hands = if self.pad_used { Source::Pad } else { Source::Keys };
            let done = cover.frame(ctx, &pad, from_keys, blocked, hands);
            if done.changed {
                self.cover_changed();
            }
            if done.close {
                page.cover = None;
                // (The row is read again, the focus on what is in use.)
                (page.covers, page.cover_seek) = (None, true);
            }
            self.page = Some(page);
            return;
        }
        // (Where it grows from, as it was on the frame that opened it.)
        if !std::mem::replace(&mut page.placed, true) {
            let (full, s) = (ctx.content_rect(), crate::theme::scale(ctx));
            page.from = match self.mode {
                ViewMode::Wall => self.front.tile(),
                _ => Some(crate::kit::front::picture_rect(crate::kit::marquee::pane(full, s), CHANNEL_SHAPE)),
            };
        }
        let mut seek = page.seek.take();
        if page.level == Level::Version {
            page.level = Level::Main;
            seek = Some("version".to_string());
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
        // With the files unreadable Continue is greyed: the focus leaves it,
        // and not for Play from the start.
        let broken = view.no_preview.and_then(channels::broken_file).is_some() && self.places.contains_key(game.id);
        if broken && !page.broken && self.panel.on_action_or_nothing("continue") {
            self.panel.focus("settings");
        }
        page.broken = broken;
        for (i, item) in page.saves.iter().enumerate() {
            if let Some(thumb) = &item.thumb {
                self.panel.set_picture(PICTURE + i as u64, thumb.id());
                // (The page behind a side panel is drawn by this one.)
                self.backing.set_picture(PICTURE + i as u64, thumb.id());
            }
        }
        let hero = self.channel_data(ctx, view);
        // The player has moved: the focus is theirs.
        if !navs.is_empty() {
            page.cover_seek &= !page.covers.as_ref().is_some_and(|c| !c.listed());
        }
        let covers = self.cover_row(ctx, &mut page, game);
        let now = Now {
            covers,
            place: self.places.get(game.id).copied(),
            no_preview: view.no_preview,
            played: self.played,
            home: if self.section() == super::Section::Together { "Together" } else { "Games" },
            players: view.players.clone(),
        };
        let tall = (marquee::LOGO_H * crate::theme::scale(ctx) * ctx.pixels_per_point()).round().max(1.0) as usize;
        let logo = self.logo_at(ctx, tall).map(|t| (t.id(), t.size()[0] as f32 / t.size()[1].max(1) as f32));
        // (The same order as the channel's: a version's own cover first.)
        let poster = self.covers.titled(game.id).or_else(|| self.posters.get(game.id));
        let poster = poster.or_else(|| self.covers.tile(card.id).flatten()).map(|t| t.id());
        let look = Look { logo, poster };
        let mut screen = screen(page.tab, &info, &now, &page.saves, hero, look, page.from);
        let pad = (page.tab == CONTROLS).then(|| pad_figure(&info.game, self.pad_style));
        self.panel.pad_drawing(ctx, pad.clone());
        self.backing.pad_drawing(ctx, pad);
        // Playing together lies over the page, which stays as it was.
        if page.level == Level::Together {
            if let Screens::Game(g) = &mut screen.layout {
                g.covered = true;
            }
            self.backing.set_source(if self.pad_used { Source::Pad } else { Source::Keys });
            self.backing.show(ctx, &screen, &Input { deaf: true, ..Input::default() });
            // (The lobby or the join page is a panel in the same place.)
            if self.net_page.is_some() {
                self.page = Some(page);
                return;
            }
            screen = together(&info, &self.player_name);
        }
        let typing = ctx.egui_wants_keyboard_input();
        let mut pad = Vec::new();
        // (As the page's own Continue: this version's place, whatever was played last.)
        let cont = self.places.get(game.id).is_some_and(|p| p.why_not.is_none());
        let on_screen = self.panel.keyboard_up(ctx);
        for nav in navs.into_iter().filter(|_| !blocked) {
            match nav {
                // (The on-screen keyboard takes every button: Start is its Done.)
                other if on_screen => pad.push((other, false)),
                Nav::Start | Nav::Settings if !typing => clicks.push(Click::Settings),
                // Y on the Cover tab is its "more".
                Nav::Continue if page.tab == COVER => pad.push((Nav::Continue, false)),
                // Y on a game's page continues that game, never another.
                Nav::Continue if cont => clicks.push(Click::Resume),
                Nav::Start | Nav::Settings | Nav::Continue => {}
                other => pad.push((other, false)),
            }
        }
        self.panel.set_source(if self.pad_used { Source::Pad } else { Source::Keys });
        match self.newcomer().cloned() {
            Some(toast) if !std::mem::replace(&mut self.newcomer_said, true) => self.panel.toast(ctx, toast),
            Some(_) => {}
            None => self.panel.dismiss(super::NEWCOMER),
        }
        // (Under the menu it is seen and takes nothing.)
        let input = Input { pad: &pad, from_keys, deaf: blocked, ..Input::default() };
        let events = self.panel.show(ctx, &screen, &input).events;
        for event in events.into_iter().filter(|_| !blocked) {
            match event {
                Event::Back | Event::Close => clicks.push(Click::PageBack),
                Event::ToastButton(id) if id == super::NEWCOMER => clicks.push(Click::Players),
                Event::Undo if self.newcomer().is_some() => clicks.push(Click::Players),
                Event::SubTab(i) => {
                    page.tab = i;
                    (page.covers, page.cover_seek) = (None, i == COVER);
                }
                Event::Slot(id) if id == covershelf::MORE => self.open_cover(&mut page, game),
                Event::Activate(id) if id == covershelf::MORE => self.open_cover(&mut page, game),
                Event::Slot(id) if page.tab == COVER => {
                    if page.covers.as_mut().is_some_and(|c| c.take(&id)) {
                        self.cover_changed();
                    }
                }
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

    /// The Cover tab's row for this frame: its pictures read and given to the
    /// kit, and the focus put where it belongs. Empty on another tab.
    fn cover_row(&mut self, ctx: &egui::Context, page: &mut GamePage, game: Set) -> Shelf {
        if page.tab != COVER {
            page.covers = None;
            return Shelf::default();
        }
        if page.covers.as_ref().is_none_or(|c| c.game.id != game.id) {
            let (dir, photos) = (self.covers_dir(), self.photo_dir.as_deref());
            page.covers = Some(Box::new(CoverShelf::new(game, dir, photos)));
        }
        let Some(covers) = &mut page.covers else { return Shelf::default() };
        covers.frame(ctx, self.panel.shelf_near());
        covers.give([&mut self.panel, &mut self.backing]);
        if page.cover_seek && covers.listed() {
            self.panel.focus(&covers.in_use_id());
            page.cover_seek = false;
        }
        covers.shelf()
    }

    /// Title and fit, and the lists: the Cover page over this one.
    fn open_cover(&mut self, page: &mut GamePage, game: Set) {
        let photos = self.photo_dir.as_deref();
        page.cover = Some(Box::new(super::coverpage::CoverPage::new(game, self.covers_dir(), photos)));
    }

    /// Whether the page's picture is still on its way back.
    pub(super) fn picture_away(&self, ctx: &egui::Context) -> bool {
        let travel = Pace::Shift.secs();
        self.page.is_none()
            && self.leaving.is_some_and(|since| since.elapsed().as_secs_f64() < travel)
            && !crate::kit::motion::reduced(ctx)
    }

    /// The page has closed: its picture goes back over what is there now.
    pub(super) fn draw_leaving(&mut self, ctx: &egui::Context, l: &Layout, view: &View) {
        let Some(since) = self.leaving else { return };
        let t = (since.elapsed().as_secs_f64() / Pace::Shift.secs()) as f32;
        if t >= 1.0 || self.page.is_some() || crate::kit::motion::reduced(ctx) {
            self.leaving = None;
            return;
        }
        let s = crate::theme::scale(ctx);
        let from = crate::kit::game::hero(ctx.content_rect(), s);
        let live = view.preview.filter(|p| Some(p.set) == self.selected().map(|g| g.id));
        let art = match live {
            Some(p) => {
                let [x, y, w, h] = p.picture;
                Some((p.texture, Rect::from_min_size(pos2(x, y), vec2(w, h)), None))
            }
            None => self.cover_art().map(|t| {
                let [w, h] = t.size();
                let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                (t.id(), whole, Some(w as f32 / h.max(1) as f32))
            }),
        };
        if let Some((texture, uv, aspect)) = art {
            crate::kit::game::leaving(ctx, texture, uv, aspect, (from, self.picture_at(l)), t);
        }
        ctx.request_repaint();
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
        "players" => Click::PlayTogether,
        "who" => Click::Players,
        "together" => Click::Enter(Level::Together),
        "settings" => Click::GameSettings,
        "controls" => Click::GameControls,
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
    fn the_drawn_pad_is_the_one_in_use() {
        let game = &romset::catalogue::find("daytona").unwrap();
        for style in [PadStyle::Offset, PadStyle::SideBySide, PadStyle::Offset] {
            assert_eq!(pad_figure(game, style).art, Some(Art::pad(style)));
        }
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
    fn y_continues_the_page_s_game_though_another_was_played_last() {
        let mut r = rig("stcc");
        r.l.places.insert("stcc", saved_place(Start::Resume, None));
        r.l.open_page(Level::Main);
        r.frame(&[], Vec::new());
        r.press(1, Nav::Continue);
        assert!(r.actions.iter().any(|a| matches!(a, Action::Play { set, from: Start::Resume } if set == "stcc")));
    }

    #[test]
    fn change_controls_opens_controls() {
        assert!(matches!(activated("controls"), Some(Click::GameControls)));
        assert!(matches!(activated("settings"), Some(Click::GameSettings)));
    }

    /// Playing together, the pad on "Your name", `name` there.
    fn on_the_name(name: &str) -> Rig {
        let mut r = rig("stcc");
        r.l.player_name = name.into();
        r.l.open_page(Level::Together);
        r.frame(&[], Vec::new());
        // Up from the first row is round to the last: the name.
        r.press(1, Nav::Up);
        r.actions.clear();
        r
    }

    /// The names asked to be kept.
    fn named(r: &Rig) -> Vec<String> {
        let name = |a: &Action| match a {
            Action::SetPlayerName(n) => Some(n.clone()),
            _ => None,
        };
        r.actions.iter().filter_map(name).collect()
    }

    fn walk(r: &mut Rig, navs: &[Nav]) {
        for &nav in navs {
            r.press(1, nav);
        }
    }

    #[test]
    fn a_pad_types_a_name_a_symbol_and_a_delete() {
        use Nav::{Accept as A, Down, Left, Right, Up};
        let mut r = on_the_name("Sam");
        r.press(1, A);
        assert_eq!(r.l.panel.typed(), Some("Sam"), "the sheet, with the old name");
        // From "q": down to "a", which is a capital by itself and replaces the old name.
        walk(&mut r, &[Down, A]);
        assert_eq!(r.l.panel.typed(), Some("A"));
        // "l", "e", "x".
        walk(&mut r, &[Left, Left, A, Up, Right, Right, Right, Right, A, Down, Down, Left, A]);
        assert_eq!(r.l.panel.typed(), Some("Alex"));
        // RB: the symbols; X takes the one just typed back.
        walk(&mut r, &[Nav::NextGroup, A]);
        assert_eq!(r.l.panel.typed(), Some("Alex?"));
        r.press(1, Nav::Saves);
        assert_eq!(r.l.panel.typed(), Some("Alex"));
        // "!" (down to the named keys, round to the top, one left), then Start.
        walk(&mut r, &[Down, Down, Left, A]);
        assert_eq!(r.l.panel.typed(), Some("Alex!"));
        assert!(named(&r).is_empty());
        r.press(1, Nav::Start);
        assert_eq!(r.l.panel.typed(), None);
        assert_eq!(named(&r), ["Alex!"]);
        assert_eq!(r.l.player_name, "Alex!");
        // Start was Done, not Settings, and the panel has its focus back.
        assert!(r.actions.iter().all(|a| matches!(a, Action::SetPlayerName(_))), "{}", r.actions.len());
        r.press(1, A);
        assert_eq!(r.l.panel.typed(), Some("Alex!"));
    }

    #[test]
    fn the_keys_named_on_the_sheet_work_from_their_keys_too() {
        use Nav::{Accept as A, Down, Right};
        let mut r = on_the_name("");
        r.press(1, A);
        // The named keys are under the last row of letters: Capitals, Space, Delete, the next page, Done.
        walk(&mut r, &[Nav::Continue, A]);
        // (Delete cleared the machine's name, so "q" is the first letter.)
        let start = r.l.panel.typed().unwrap().to_string();
        r.press(1, Nav::Saves).press(1, Nav::Saves);
        assert!(r.l.panel.typed().unwrap().len() < start.len());
        for _ in 0..linknet::MAX_NAME {
            r.press(1, Nav::Saves);
        }
        assert_eq!(r.l.panel.typed(), Some(""));
        // q, space, q: capitals after a space; LB turns that round.
        walk(&mut r, &[A, Nav::Continue, Nav::PrevGroup, A]);
        assert_eq!(r.l.panel.typed(), Some("Q q"));
        // Down to the named keys (under "q": Capitals), then each in turn.
        walk(&mut r, &[Down, Down, Down, A, Nav::Up, A, Down, Right, A, Right, A]);
        assert_eq!(r.l.panel.typed(), Some("Q qZ"), "Capitals, \"z\" above it, Space, Delete");
        walk(&mut r, &[Right, A]);
        assert!(r.l.panel.painted("!"), "the symbols: {:?}", r.texts());
        walk(&mut r, &[Right, A]);
        assert_eq!(r.l.panel.typed(), None, "Done");
        assert_eq!(named(&r), ["Q qZ"]);
    }

    #[test]
    fn back_keeps_the_old_name() {
        for back in [Nav::Back, Nav::View] {
            let mut r = on_the_name("Sam");
            r.press(1, Nav::Accept).press(1, Nav::Accept);
            assert_eq!(r.l.panel.typed(), Some("Q"));
            r.press(1, back);
            assert_eq!(r.l.panel.typed(), None);
            assert!(named(&r).is_empty() && r.l.player_name == "Sam");
            // Still playing together, on the name.
            assert_eq!(level(&r), Some(Level::Together), "{back:?}");
            r.press(1, Nav::Accept);
            assert_eq!(r.l.panel.typed(), Some("Sam"));
        }
    }

    #[test]
    fn an_emptied_name_is_saved_as_the_default() {
        let mut r = on_the_name("Sam");
        r.press(1, Nav::Accept).press(1, Nav::Saves);
        assert_eq!(r.l.panel.typed(), Some(""));
        r.press(1, Nav::Start);
        // The player keeps linknet's default for an empty one.
        assert_eq!(named(&r), [""]);
        assert!(r.l.panel.painted(&linknet::default_name()), "{:?}", r.texts());
    }

    #[test]
    fn a_real_keyboard_types_into_the_sheet() {
        let mut r = on_the_name("Sam");
        r.press(1, Nav::Accept);
        // Letters the launcher has keys for (s, c, q, e) and a space are text here.
        r.frame(&[], vec![egui::Event::Text("sc qe!".into())]);
        assert_eq!(r.l.panel.typed(), Some("sc qe!"));
        r.key(egui::Key::Backspace);
        r.key(egui::Key::Tab);
        r.frame(&[], vec![egui::Event::Paste("\tZoë\n".into())]);
        assert_eq!(r.l.panel.typed(), Some("sc qeZoë"));
        r.key(egui::Key::Enter);
        assert_eq!(r.l.panel.typed(), None);
        assert_eq!(named(&r), ["sc qeZoë"]);
        assert!(r.actions.iter().all(|a| matches!(a, Action::SetPlayerName(_))), "{}", r.actions.len());
        // And Esc is Back.
        let mut r = on_the_name("Sam");
        r.press(1, Nav::Accept);
        r.frame(&[], vec![egui::Event::Text("x".into())]);
        r.key(egui::Key::Escape);
        assert_eq!(r.l.panel.typed(), None);
        assert!(named(&r).is_empty() && r.l.player_name == "Sam");
        assert_eq!(level(&r), Some(Level::Together));
    }

    #[test]
    fn a_click_types_a_key_and_a_click_on_the_row_types_in_place() {
        let mut r = on_the_name("Sam");
        let click = |r: &mut Rig, text: &str| {
            let at = r.l.panel.text_at(text).unwrap_or_else(|| panic!("{text}: {:?}", r.texts())).center();
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            r.frame(&[], vec![egui::Event::PointerMoved(at)]);
            r.frame(&[], vec![button(true)]);
            r.frame(&[], vec![button(false)]);
            r.frame(&[], Vec::new());
        };
        r.press(1, Nav::Accept);
        click(&mut r, "W");
        click(&mut r, "Done");
        assert_eq!(named(&r), ["W"]);
        r.actions.clear();
        click(&mut r, "W");
        assert_eq!(r.l.panel.typed(), None, "no sheet for the mouse");
        assert!(r.l.panel.holds_keys() && r.ctx.egui_wants_keyboard_input(), "typing in the row");
    }

    #[test]
    fn a_keyboard_types_the_name() {
        let mut r = rig("stcc");
        r.l.open_page(Level::Together);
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
            ["Play", "Play together", "Game settings", "Saves", "Controls", "About", "Cover", "Version", "the only one"]
        {
            assert!(r.l.panel.painted(text), "{text}: {:?}", r.texts());
        }
        // LB and RB turn the shelf, not the places, and stop at its ends.
        r.press(1, Nav::PrevGroup);
        assert_eq!(r.l.page.as_ref().unwrap().tab, SAVES);
        r.press(2, Nav::NextGroup);
        assert_eq!(r.l.page.as_ref().unwrap().tab, ABOUT);
        assert!(
            r.l.panel.painted_part("on the Model 2C board") && r.l.panel.painted_part("over a network"),
            "{:?}",
            r.texts()
        );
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
    fn the_page_fits_at_every_window_shape() {
        for (w, h) in crate::stage::SHAPES {
            let size = vec2(w, h);
            let mut r = rig("stcc");
            r.size = size;
            r.l.places.insert("stcc", saved_place(Start::Resume, None));
            r.press(1, Nav::Saves);
            r.press(6, Nav::Right);
            let stage = crate::stage::of(size);
            for text in ["Continue", "Play from the start", "Play together", "Game settings", "Cover"] {
                let at = r.l.panel.text_at(text).unwrap_or_else(|| panic!("{text} at {size:?}"));
                assert!(stage.contains_rect(at), "{text} {at:?} {size:?}");
            }
            // The shelf is there under the picture, with room for its cards.
            let s = crate::theme::scale(&r.ctx);
            let hero = crate::kit::game::hero(stage, s);
            let room = stage.bottom() - (48.0 + 6.0) * s - (hero.bottom() + (14.0 + 46.0) * s);
            assert!(room >= 120.0 * s, "{size:?}: {room}");
        }
    }

    /// A window taller than the stage is laid out on a 4:3 part of it, where
    /// the title, the buttons and both rows are.
    #[test]
    fn a_tall_window_shows_the_title_and_the_players_row() {
        for size in [vec2(900.0, 1600.0), vec2(1080.0, 1920.0), vec2(800.0, 1280.0)] {
            let mut r = rig("vf2");
            r.size = size;
            r.press(1, Nav::Saves);
            let stage = crate::stage::of(size);
            for text in ["Virtua Fighter 2", "Play", "Play together", "Version", "Players", "Cover"] {
                let at = r.l.panel.text_at(text).unwrap_or_else(|| panic!("{text} at {size:?}"));
                assert!(stage.contains_rect(at), "{text} {at:?} {size:?}");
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

    /// A game never played has its empty saves said, and nothing more of it.
    #[test]
    fn a_game_never_played_is_not_told_so() {
        let mut r = Rig::new(&[], &[]);
        r.l.set_games(&games(&["skytargt", "hotd"]), &[]);
        r.frame(&[], Vec::new());
        r.press(1, Nav::Saves);
        assert!(r.l.panel.painted_part("Sky Target"), "{:?}", r.texts());
        assert!(!r.l.panel.painted_part("Not played"), "{:?}", r.texts());
    }

    /// A game played from the page leaves a save: the page is read again,
    /// and A is on Continue, not on starting over.
    #[test]
    fn back_from_a_game_the_page_is_read_again() {
        // (A set no other test keeps saves for.)
        let _ = std::fs::remove_dir_all(saves::dir("skytargt"));
        let mut r = Rig::new(&[], &[]);
        r.l.set_games(&games(&["skytargt", "hotd"]), &["skytargt".to_string()]);
        r.frame(&[], Vec::new());
        r.press(1, Nav::Saves);
        assert!(r.l.panel.painted_part("No saves yet"));
        std::fs::create_dir_all(saves::dir("skytargt")).unwrap();
        std::fs::write(saves::resume_file("skytargt"), b"state").unwrap();
        r.l.places.insert("skytargt", saved_place(Start::Resume, None));
        r.l.back_from_game();
        r.press(1, Nav::Up).press(1, Nav::Down).press(1, Nav::Up);
        assert!(r.l.panel.painted("Can't be loaded"), "{:?}", r.texts());
        r.l.back_from_game();
        r.press(1, Nav::Accept).press(1, Nav::Accept);
        assert_eq!(r.played().first(), Some(&("skytargt".to_string(), Start::Resume)));

        // A file that is no save says why on its card, and the state a fresh
        // run replaced is offered.
        std::fs::write(saves::before_file("skytargt"), b"state").unwrap();
        r.l.back_from_game();
        r.actions.clear();
        r.l.open_page(Level::Main);
        r.l.page.as_mut().unwrap().want("saves");
        r.press(1, Nav::Down).press(1, Nav::Up);
        assert!(r.l.panel.painted("2 saves") || r.l.panel.painted_part("of 2 saves"), "{:?}", r.texts());
        std::fs::remove_dir_all(saves::dir("skytargt")).unwrap();
    }

    /// A change of the cabinet's settings drops the place to Continue from:
    /// the page under the menu is read again, its card gone with the file.
    #[test]
    fn a_dropped_place_leaves_the_open_page() {
        let mut r = rig("stcc");
        r.press(1, Nav::Saves);
        assert!(r.l.page.as_ref().is_some_and(|p| p.saves_for.is_some()));
        r.l.read_places(|g| saves::dir(&format!("none-{g}")));
        let page = r.l.page.as_ref().unwrap();
        assert_eq!(page.saves_for, None);
    }

    #[test]
    fn every_tab_fits_the_kit_s_limits() {
        let mut r = rig("stcc");
        r.l.open_page(Level::Main);
        r.frame(&[], Vec::new());
        let (card, game) = (r.l.cur.unwrap(), r.l.version().unwrap());
        let ctx = r.ctx.clone();
        let mut page = r.l.page.take().unwrap();
        let mut info = r.l.page_info(&ctx, &mut page, card, game);
        let name = "W".repeat(linknet::MAX_NAME);
        info.hosted = Some(super::super::page::Hosted { name, players: 1, max: 8, open: true });
        (info.links, info.link_ok, info.cabinet, info.on_screen) = (true, true, 2, 4);
        info.versions = SET.iter().map(|id| romset::catalogue::find(id).unwrap()).collect();
        let now = Now {
            covers: CoverShelf::new(game, std::env::temp_dir().join("remodel-no-covers"), None).shelf(),
            place: Some(saved_place(Start::Resume, None)),
            no_preview: None,
            played: Some(crate::playtime::Record { last: Some(SystemTime::now()), seconds: 22_800.0 }),
            home: "Games",
            players: Default::default(),
        };
        let view = tests_view();
        let mut screens = Vec::new();
        for tab in 0..TABS.len() {
            let hero = r.l.channel_data(&ctx, &view);
            screens.push(screen(tab, &info, &now, &[], hero, Look { logo: None, poster: None }, None));
        }
        screens.push(together(&info, ""));
        assert_eq!(limits::problems(&screens, &[]), Vec::<String>::new());
    }

    /// Together's two ways in, and the banner's, each on its own row.
    #[test]
    fn back_names_the_place_it_goes_to() {
        let mut r = rig("stcc");
        r.press(1, Nav::Saves);
        assert!(r.l.panel.painted("Back to games"), "{:?}", r.texts());
        r.press(1, Nav::Back);
        r.l.open_together();
        r.frame(&[], Vec::new());
        r.l.open_page(Level::Main);
        r.frame(&[], Vec::new());
        r.frame(&[], Vec::new());
        assert!(r.l.panel.painted("Back to Together") && r.l.panel.painted("Together"), "{:?}", r.texts());
    }

    #[test]
    fn missing_chips_are_said_and_play_stays() {
        let mut r = rig("stcc");
        let (card, game) = (r.l.cur.unwrap(), r.l.version().unwrap());
        let ctx = r.ctx.clone();
        let mut page = r.l.page.take().unwrap_or_else(|| {
            r.l.open_page(Level::Main);
            r.l.page.take().unwrap()
        });
        let info = r.l.page_info(&ctx, &mut page, card, game);
        for (why, off) in [("a.63: not in stcc/, stcc.zip, stcc.7z or ", false), ("stcc.zip: not a zip archive", true)]
        {
            let now = Now {
                covers: Shelf::default(),
                place: None,
                no_preview: Some(why),
                played: None,
                home: "Games",
                players: Default::default(),
            };
            let (buttons, reason) = actions(&info, &now);
            assert_eq!(buttons.iter().find(|a| a.id == "play").unwrap().off, off, "{why}");
            assert!(reason.starts_with("Can't start: stcc.zip"), "{reason}");
        }
        // A saved place can't be gone on from without the files: it stays in
        // sight, greyed.
        let now = Now {
            place: Some(crate::launcher::tests::saved_place(Start::Resume, None)),
            no_preview: Some("a.63: not in stcc/, stcc.zip, stcc.7z or "),
            covers: Shelf::default(),
            played: None,
            home: "Games",
            players: Default::default(),
        };
        let (buttons, _) = actions(&info, &now);
        assert_eq!((buttons[0].id.as_str(), buttons[0].off), ("continue", true));
    }

    #[test]
    fn every_game_for_two_calls_it_playing_together() {
        let mut r = Rig::new(&[], &[]);
        r.l.set_games(&games(&["vf2"]), &[]);
        r.frame(&[], Vec::new());
        r.press(1, Nav::Saves);
        assert!(r.l.panel.painted("Play together") && r.l.panel.painted("Players"), "{:?}", r.texts());
    }

    /// Every game's page has the Players row under Version; A on it opens the
    /// page and Back finds the focus where it was. Play together is the one
    /// button about other people.
    #[test]
    fn every_page_has_a_players_row_and_one_button_about_others() {
        for (id, together) in [("vf2", true), ("topskatr", false), ("daytona", true)] {
            let mut r = Rig::new(&[], &[]);
            r.l.set_games(&games(&[id]), &[]);
            r.frame(&[], Vec::new());
            r.press(1, Nav::Saves);
            assert_eq!(r.l.panel.painted("Play together"), together, "{id}: {:?}", r.texts());
            assert!(r.l.panel.painted("Players"), "{id}: {:?}", r.texts());
            for _ in 0..3 {
                if r.l.panel.on_row("who") {
                    break;
                }
                r.press(1, Nav::Down);
            }
            assert!(r.l.panel.on_row("who"), "{id}");
            r.actions.clear();
            r.press(1, Nav::Accept);
            assert!(r.actions.iter().any(|a| matches!(a, Action::Players { link: None, .. })), "{id}");
            r.press(1, Nav::Down).press(1, Nav::Up);
            assert!(r.l.panel.on_row("who"), "{id}: up from the tabs");
        }
    }

    /// A new controller is told of over the launcher, front and page alike,
    /// and View or a click on the note opens Players.
    #[test]
    fn a_new_controllers_note_opens_players() {
        for page in [false, true] {
            for click in [false, true] {
                let mut r = Rig::new(&[], &[]);
                r.l.set_games(&games(&["vf2"]), &[]);
                r.frame(&[], Vec::new());
                if page {
                    r.press(1, Nav::Saves);
                }
                r.l.new_controller("DualSense");
                r.frame(&[], Vec::new());
                r.frame(&[], Vec::new());
                let kit = if page { &r.l.panel } else { &r.l.front };
                assert!(kit.painted_part("DualSense"), "{page}: {:?}", r.texts());
                assert!(kit.painted("Players"), "{page}");
                r.actions.clear();
                if click {
                    // (The button is the note's "Players", above the page's own row.)
                    let at = kit.text_at("Players").unwrap().center();
                    let button = |pressed| egui::Event::PointerButton {
                        pos: at,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    };
                    r.frame(&[], vec![egui::Event::PointerMoved(at), button(true)]);
                    r.frame(&[], vec![button(false)]);
                    r.frame(&[], Vec::new());
                } else if page {
                    // (On a page View is Back: the key is Ctrl+Z.)
                    let z = |pressed| egui::Event::Key {
                        key: egui::Key::Z,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: egui::Modifiers::COMMAND,
                    };
                    r.frame(&[], vec![z(true)]);
                    r.frame(&[], vec![z(false)]);
                } else {
                    r.press(1, Nav::View);
                }
                let opened = r.actions.iter().filter(|a| matches!(a, Action::Players { .. })).count();
                assert_eq!(opened, 1, "page {page}, click {click}");
                r.frame(&[], Vec::new());
                let kit = if page { &r.l.panel } else { &r.l.front };
                assert!(!kit.painted_part("DualSense"), "gone once taken");
            }
        }
    }

    fn ctrl_z(r: &mut Rig) {
        let z = |pressed| egui::Event::Key {
            key: egui::Key::Z,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        };
        r.frame(&[], vec![z(true)]);
        r.frame(&[], vec![z(false)]);
    }

    fn players_opened(r: &Rig) -> usize {
        r.actions.iter().filter(|a| matches!(a, Action::Players { .. })).count()
    }

    #[test]
    fn a_note_gone_by_opens_nothing() {
        let mut r = Rig::new(&[], &[]);
        r.l.set_games(&games(&["vf2"]), &[]);
        r.frame(&[], Vec::new());
        r.press(1, Nav::Saves);
        r.l.new_controller("DualSense");
        r.frame(&[], Vec::new());
        r.l.newcomer.as_mut().unwrap().1 = Instant::now() - std::time::Duration::from_secs(60);
        r.actions.clear();
        ctrl_z(&mut r);
        assert_eq!(players_opened(&r), 0);
    }

    /// While the note shows, View still joins and goes back where it does;
    /// the hint bar offers it for Players only where it does that.
    #[test]
    fn the_note_leaves_view_its_own_job() {
        // Home, on a game that links: View is Link play.
        let mut r = Rig::new(&[], &[]);
        r.l.set_games(&games(&["stcc"]), &[]);
        r.l.pad_used = true;
        r.frame(&[], Vec::new());
        r.l.new_controller("DualSense");
        r.frame(&[], Vec::new());
        r.frame(&[], Vec::new());
        let offers = |r: &Rig| r.texts().iter().filter(|t| t.0 == "Players").count();
        assert_eq!(offers(&r), 1, "the note's button, and no hint: {:?}", r.texts());
        r.actions.clear();
        r.press(1, Nav::View);
        assert_eq!(players_opened(&r), 0);
        assert!(r.l.page.is_some(), "Link play");
        // And on a page it is Back.
        r.frame(&[], Vec::new());
        assert_eq!(offers(&r), 2, "the button and the page's own row: {:?}", r.texts());
        r.press(1, Nav::View);
        assert_ne!(r.l.page.as_ref().map(|p| p.level), Some(Level::Together), "back");
        assert_eq!(players_opened(&r), 0);
    }

    #[test]
    fn a_way_into_playing_together_stands_on_its_row() {
        for row in ["host", "players2", "join hosted"] {
            let mut r = rig("stcc");
            r.l.lan_hosts = vec![hosting("stcc")];
            r.l.open_page(Level::Together);
            r.l.page.as_mut().unwrap().want(row);
            r.frame(&[], Vec::new());
            r.frame(&[], Vec::new());
            let (card, game) = (r.l.cur.unwrap(), r.l.version().unwrap());
            let ctx = r.ctx.clone();
            let mut page = r.l.page.take().unwrap();
            let info = r.l.page_info(&ctx, &mut page, card, game);
            assert_eq!(r.l.panel.focused_row(&together(&info, "")), Some(row));
        }
    }

    fn hosting(game: &str) -> linknet::Found {
        linknet::Found {
            addr: "192.168.1.20:47890".parse().unwrap(),
            game: game.into(),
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
        }
    }

    #[test]
    fn a_page_under_the_menu_takes_no_key_and_no_typing() {
        let mut r = rig("stcc");
        r.l.open_page(Level::Together);
        r.l.page.as_mut().unwrap().want("name");
        r.frame(&[], Vec::new());
        r.frame(&[], Vec::new());
        let at = r.l.panel.on();
        r.menu_open = true;
        r.key(egui::Key::ArrowUp);
        r.key(egui::Key::Enter);
        r.frame(&[], vec![egui::Event::Text("x".into())]);
        r.menu_open = false;
        r.frame(&[], Vec::new());
        assert_eq!(r.l.panel.on(), at);
        assert!(!r.ctx.egui_wants_keyboard_input() && r.l.player_name.is_empty());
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
        // From Channels the filter, which is the Wall's, is left alone.
        r.l.apply(Click::LanJoin, &tests_view(), &mut r.actions);
        assert_eq!((r.selected(), r.l.filter), ("vf2", Filter::Kind(romset::Kind::Racing)));
        // From the Wall it gives way.
        r.l.page = None;
        r.l.set_mode(ViewMode::Wall);
        r.l.set_filter(Filter::Kind(romset::Kind::Racing));
        r.l.apply(Click::LanJoin, &tests_view(), &mut r.actions);
        assert_eq!((r.selected(), r.l.filter), ("vf2", Filter::All));
        assert!(r.l.index().is_some());
    }

    pub(super) fn tests_view() -> View<'static> {
        View {
            preview: None,
            progress: None,
            no_preview: None,
            window: None,
            cont: None,
            menu_open: false,
            capturing: false,
            menu_owns_keys: false,
            resting: false,
            players: Default::default(),
        }
    }
}

#[cfg(test)]
mod cover_tests {
    use super::super::coverpage::drawn;
    use super::super::tests::{games, Rig, SET};
    use super::*;
    use crate::own_cover::{self, Choice, Source};

    /// On `stcc`'s page, the Cover tab, everything read; its covers folder
    /// has the drawn pictures `name` names.
    fn on_the_tab(name: &str, covers: &std::path::Path, photos: &std::path::Path) -> Rig {
        let mut r = Rig::new(&[], &[]);
        r.l.set_games(&games(&SET), &["stcc".to_string()]);
        r.l.covers.dir = Some(covers.to_path_buf());
        r.l.photo_dir = Some(photos.to_path_buf());
        r.frame(&[], Vec::new());
        r.press(1, Nav::Saves).press(3, Nav::NextGroup);
        settle(&mut r);
        assert!(r.l.panel.painted("Ours"), "{name}: {:?}", r.texts());
        r
    }

    fn settle(r: &mut Rig) {
        for _ in 0..3000 {
            r.frame(&[], Vec::new());
            let near = r.l.panel.shelf_near();
            let page = r.l.page.as_ref().unwrap();
            if !page.covers.as_ref().is_some_and(|c| c.waiting(near.clone())) {
                r.frame(&[], Vec::new());
                r.frame(&[], Vec::new());
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the covers never came");
    }

    fn press(r: &mut Rig, nav: Nav) {
        r.press(1, nav);
        settle(r);
    }

    fn choice(covers: &std::path::Path) -> Choice {
        own_cover::choice(&romset::catalogue::find("stcc").unwrap(), covers)
    }

    /// The focus starts on the cover in use; A puts the lit one on at once
    /// and the launcher reads it; ours is back the same way.
    #[test]
    fn a_cover_is_put_on_from_the_row() {
        let (covers, photos) = drawn::folders("row");
        // (The photos are Daytona's: these are this game's.)
        std::fs::copy(photos.join("daytona-0.png"), photos.join("stcc-0.png")).unwrap();
        let mut r = on_the_tab("row", &covers, &photos.join("."));
        for text in ["In use", "Yours", "Photo", "Use this cover", "More, title and fit"] {
            assert!(r.l.panel.painted(text), "{text}: {:?}", r.texts());
        }
        let before = r.l.covers.changes();
        press(&mut r, Nav::Right);
        press(&mut r, Nav::Accept);
        let Source::File(file) = choice(&covers).source else { panic!("{:?}", choice(&covers)) };
        assert_eq!(file.parent(), Some(std::path::Path::new("")), "a name in the folder");
        assert!(r.l.covers.changes() > before);
        // Coming back to the tab, the focus is on it, and A changes nothing.
        press(&mut r, Nav::PrevGroup);
        press(&mut r, Nav::NextGroup);
        let changes = r.l.covers.changes();
        press(&mut r, Nav::Accept);
        assert_eq!(r.l.covers.changes(), changes);
        assert_eq!(choice(&covers).source, Source::File(file));
        press(&mut r, Nav::Left);
        press(&mut r, Nav::Accept);
        assert_eq!(choice(&covers).source, Source::Named);
        let _ = std::fs::remove_dir_all(covers.parent().unwrap());
    }

    /// Y, or the last tile, is the Cover page; B comes back to the row.
    #[test]
    fn y_and_the_last_tile_open_the_cover_page() {
        let (covers, photos) = drawn::folders("more");
        let mut r = on_the_tab("more", &covers, &photos);
        press(&mut r, Nav::Continue);
        assert!(r.l.page.as_ref().unwrap().cover.is_some(), "Y");
        assert!(r.played().is_empty(), "Y does not continue a game here");
        r.press(1, Nav::Back);
        settle(&mut r);
        assert!(r.l.page.as_ref().unwrap().cover.is_none());
        r.press(9, Nav::Right);
        settle(&mut r);
        press(&mut r, Nav::Accept);
        assert!(r.l.page.as_ref().unwrap().cover.is_some(), "the tile: {:?}", r.texts());
        let _ = std::fs::remove_dir_all(covers.parent().unwrap());
    }

    #[test]
    fn a_click_puts_a_cover_on() {
        let (covers, photos) = drawn::folders("click");
        let mut r = on_the_tab("click", &covers, &photos);
        let at = r.l.panel.text_at("Yours").unwrap();
        // (The picture stands at the left of its words.)
        let at = at.left_center() - vec2(30.0 * crate::theme::scale(&r.ctx), 0.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        r.frame(&[], vec![egui::Event::PointerMoved(at)]);
        r.frame(&[], vec![button(true)]);
        r.frame(&[], vec![button(false)]);
        settle(&mut r);
        assert!(matches!(choice(&covers).source, Source::File(_)), "{:?}", choice(&covers));
        let _ = std::fs::remove_dir_all(covers.parent().unwrap());
    }

    #[test]
    fn nothing_of_the_player_s_says_where_to_put_it() {
        let (covers, photos) = drawn::folders("bare");
        std::fs::remove_dir_all(&covers).unwrap();
        std::fs::remove_dir_all(&photos).unwrap();
        let r = on_the_tab("bare", &covers, &photos);
        assert!(r.l.panel.painted_part("To use your own, put pictures in"), "{:?}", r.texts());
        assert!(r.l.panel.painted("In use") && r.l.panel.painted("More,"));
    }

    #[test]
    fn a_missing_and_a_broken_picture_are_said_and_ours_shows() {
        let game = romset::catalogue::find("stcc").unwrap();
        let (covers, photos) = drawn::folders("gone");
        let chosen = |name: &str| Choice { source: Source::File(name.into()), ..Choice::default() };
        own_cover::set(&game, &covers, chosen("gone.png")).unwrap();
        let r = on_the_tab("gone", &covers, &photos);
        assert!(r.l.panel.painted("Your picture is missing: gone.png"), "{:?}", r.texts());
        std::fs::write(covers.join("broken.png"), b"not a picture").unwrap();
        own_cover::set(&game, &covers, chosen("broken.png")).unwrap();
        let mut r = on_the_tab("broken", &covers, &photos);
        assert!(r.l.panel.painted("Your picture can't be read: broken.png"), "{:?}", r.texts());
        assert!(r.l.panel.painted("Can't be"));
        // Ours is in use and has the focus.
        let before = r.l.covers.changes();
        press(&mut r, Nav::Accept);
        assert_eq!(r.l.covers.changes(), before + 1, "ours chosen: the broken one is dropped");
        assert!(!r.l.panel.painted_part("can't be read"), "{:?}", r.texts());
        let _ = std::fs::remove_dir_all(covers.parent().unwrap());
    }

    #[test]
    fn the_tab_says_why_a_choice_can_t_be_kept() {
        let (covers, photos) = drawn::folders("unread");
        std::fs::write(covers.join("choices.txt"), b"caf\xe9\n").unwrap();
        let mut r = on_the_tab("unread", &covers, &photos);
        assert!(r.l.panel.painted_part("an't read covers/choices.txt"), "{:?}", r.texts());
        press(&mut r, Nav::Right);
        press(&mut r, Nav::Accept);
        assert!(r.l.panel.painted_part("That could not be kept: can't read"), "{:?}", r.texts());
        assert_eq!(std::fs::read(covers.join("choices.txt")).unwrap(), b"caf\xe9\n");
        let _ = std::fs::remove_dir_all(covers.parent().unwrap());
    }

    /// Hundreds of files: the row is up at once and only those near the view
    /// are read.
    #[test]
    fn hundreds_of_pictures_are_read_only_near_the_view() {
        let (covers, photos) = drawn::folders("many");
        for i in 0..400 {
            std::fs::write(covers.join(format!("p{i:03}.png")), png::encode_rgba(4, 6, &[99; 96])).unwrap();
        }
        let mut r = on_the_tab("many", &covers, &photos);
        let near = r.l.panel.shelf_near();
        assert!(near.len() < 30, "{near:?}");
        assert!(r.l.panel.painted("402 covers") || r.l.panel.painted_part("of 40"), "{:?}", r.texts());
        for _ in 0..40 {
            press(&mut r, Nav::Right);
        }
        let near = r.l.panel.shelf_near();
        assert!(near.contains(&40) && near.len() < 30, "{near:?}");
        assert!(r.l.panel.painted_part("41 of "), "{:?}", r.texts());
        let _ = std::fs::remove_dir_all(covers.parent().unwrap());
    }
}

/// The Cover tab's states for the gallery, over a drawn covers folder.
#[cfg(test)]
pub fn samples() -> Vec<super::coverpage::Sample> {
    use super::coverpage::drawn;
    use crate::own_cover::{self, Choice, Source};
    let game = romset::catalogue::find("daytona").expect("in the list");
    let mut r = super::tests::Rig::new(&[], &[]);
    r.l.set_games(&super::tests::games(&super::tests::SET), &["daytona".to_string()]);
    r.frame(&[], Vec::new());
    r.l.open_page(Level::Main);
    r.frame(&[], Vec::new());
    let ctx = r.ctx.clone();
    let mut page = r.l.page.take().expect("just opened");
    let (card, version) = (r.l.cur.expect("a game"), r.l.version().expect("a version"));
    let mut info = r.l.page_info(&ctx, &mut page, card, version);
    (info.links, info.cabinet) = (true, 2);
    let view = tests::tests_view();
    let state = |r: &mut super::tests::Rig,
                 info: &Info,
                 name: &str,
                 covers: &std::path::Path,
                 photos: &std::path::Path,
                 choice: Choice,
                 read: bool| {
        own_cover::set(&game, covers, choice).expect("kept");
        let mut shelf = CoverShelf::new(game, covers.to_path_buf(), Some(photos));
        if read {
            shelf.settle(&ctx, 0..12);
        }
        let now = Now {
            covers: shelf.shelf(),
            place: Some(super::tests::saved_place(Start::Resume, None)),
            no_preview: None,
            played: None,
            home: "Games",
            players: Default::default(),
        };
        let hero = r.l.channel_data(&ctx, &view);
        let mut screen = screen(COVER, info, &now, &[], hero, Look { logo: None, poster: None }, None);
        if let Screens::Game(g) = &mut screen.layout {
            g.title = "Sample Racer".into();
        }
        (name.to_string(), screen, shelf.art())
    };
    let chosen = |name: &str| Choice { source: Source::File(name.into()), ..Choice::default() };
    let (covers, photos) = drawn::folders("tab");
    // (A title over one of them.)
    let titled = Choice { title: true, ..chosen("tall-flyer.png") };
    let mut out = vec![
        state(&mut r, &info, "cover-tab", &covers, &photos, Choice::default(), true),
        state(&mut r, &info, "cover-tab-theirs", &covers, &photos, titled, true),
        state(&mut r, &info, "cover-tab-missing", &covers, &photos, chosen("gone.png"), true),
        state(&mut r, &info, "cover-tab-reading", &covers, &photos, Choice::default(), false),
    ];
    std::fs::write(covers.join("torn.png"), b"not a picture").expect("written");
    out.push(state(&mut r, &info, "cover-tab-broken", &covers, &photos, chosen("torn.png"), true));
    let (bare, none) = drawn::folders("tab-bare");
    for dir in [&bare, &none] {
        for f in std::fs::read_dir(dir).expect("made").flatten() {
            std::fs::remove_file(f.path()).expect("removed");
        }
    }
    out.push(state(&mut r, &info, "cover-tab-bare", &bare, &none, Choice::default(), true));
    // The page itself, with who plays under its version.
    for (name, cabinet, links, value) in [
        ("players-page-one", 1, false, "Just you, DualShock 4"),
        ("players-page-two", 2, false, "2 players"),
        ("players-page-linked", 1, true, "Just you, mouse and keyboard"),
        ("players-page-new-controller", 2, false, "Just you, Xbox Wireless Controller"),
    ] {
        (info.cabinet, info.links, info.link_ok) = (cabinet, links, links);
        let now = Now {
            covers: Shelf::default(),
            place: None,
            no_preview: None,
            played: Some(crate::playtime::Record { last: Some(SystemTime::now()), seconds: 22_800.0 }),
            home: "Games",
            players: crate::players::Summary { value: value.into(), short: "Just you, controller".into() },
        };
        let hero = r.l.channel_data(&ctx, &view);
        let screen = screen(0, &info, &now, &[], hero, Look { logo: None, poster: None }, None);
        out.push((name.to_string(), screen, Vec::new()));
    }
    out
}
