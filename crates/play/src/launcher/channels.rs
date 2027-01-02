//! The Channels launcher: one game's preview over the whole window, and the
//! Wall of every game ([`super::wall`]). The focus is the selected game, so
//! no filter, view or return from a game can lose it. The kit draws both
//! views (`kit::front`).

// (A set of either board: `kit::spec::Entry` is a row of the kit.)
use super::covers::Want;
use super::*;
use crate::kit::front::{self, Body, Cap, Channel, Event, Front, Hint as Entry, Item, LeftOff, Live};
use crate::kit::marquee;
use romset::catalogue::Entry as Set;
use romset::VariantKind;

/// A channel's picture, preview and cover alike: the original 4:3, the bezel
/// beside it, whatever the game's own picture settings, so nothing moves when
/// the preview starts.
pub(super) const CHANNEL_SHAPE: f32 = 4.0 / 3.0;

/// A channel's bar and title fade this long after the last press or
/// movement, over [`FADE`].
const LEFT_ALONE: f32 = 5.0;
const FADE: f32 = 0.3;

/// What to say of a ROM file that cannot be read, from the loader's own
/// words (`path: what`); None for any other trouble.
pub fn broken_file(why: &str) -> Option<String> {
    // "CHIP: not in DIR/SET/, DIR/SET.zip, …": the set, not the chip (the
    // log has that).
    if let Some((_, places)) = why.split_once(": not in ") {
        let zip = places.split(", ").find(|p| p.ends_with(".zip"))?;
        let name = std::path::Path::new(zip).file_name()?.to_string_lossy();
        return Some(format!("{name} is missing files"));
    }
    let mut parts = why.split(": ");
    let file = parts.find(|p| p.ends_with(".zip") || p.ends_with(".7z"))?;
    let broken = ["not a zip archive", "not a 7z archive", "damaged", "truncated", "bad central directory"];
    if !parts.any(|p| broken.iter().any(|b| p.starts_with(b))) {
        return None;
    }
    let name = std::path::Path::new(file).file_name()?.to_string_lossy();
    let kind = if name.ends_with(".7z") { "7z" } else { "zip" };
    Some(format!("{name} is damaged or is not a {kind} file"))
}

/// What is in front of the player, after the facts.
fn cabinet_words(cabinet: romset::Cabinet) -> Option<&'static str> {
    use romset::Cabinet as C;
    Some(match cabinet {
        C::Driving => "Wheel and pedals",
        C::Handlebar => "Handlebars",
        C::RideOn => "A board or skis you ride",
        C::Gun => "Light guns",
        C::TwinStick => "Two levers",
        C::StickAndButtons => "A lever and buttons",
        C::FlightStick => "Flight stick",
        C::Special => return None,
    })
}

/// How long a note stays in the header.
const NOTE: std::time::Duration = std::time::Duration::from_secs(4);

impl Launcher {
    /// Where the preview is drawn, for its size.
    pub fn hero(&self, l: &Layout) -> Rect {
        if self.page.is_some() {
            crate::kit::game::hero(l.screen, crate::theme::scale_for(l.screen.height()))
        } else if self.mode == ViewMode::Channels {
            let s = crate::theme::scale_for(l.screen.height());
            front::picture_rect(crate::kit::marquee::pane(l.screen, s), CHANNEL_SHAPE)
        } else {
            l.hero()
        }
    }

    /// The card `by` places from the selected one, round the list.
    fn neighbour(&self, by: i32) -> Option<Set> {
        let n = self.every.len() as i32;
        let cur = self.cur?;
        let at = self.every.iter().position(|g| g.id == cur.id)? as i32;
        Some(self.every[(at + by).rem_euclid(n) as usize])
    }

    /// The covers the screen needs: the channel's and its neighbours' in
    /// full, and a small copy of every card, the nearest first.
    pub(super) fn channel_art(&mut self, ctx: &egui::Context) {
        let Some(card) = self.cur else { return };
        let shown = |card: Set| library::chosen_version(card, &self.versions_of(card), &self.chosen);
        let mut full = vec![shown(card)];
        for other in [1, -1].into_iter().filter_map(|by| self.neighbour(by)) {
            let other = shown(other);
            if !full.iter().any(|g| g.id == other.id) {
                full.push(other);
            }
        }
        let at = self.cards.iter().position(|c| c.id == card.id).unwrap_or(0);
        let mut cards: Vec<(usize, Set)> = self.cards.iter().copied().enumerate().collect();
        cards.sort_by_key(|(i, _)| i.abs_diff(at));
        let cards: Vec<Set> = cards.into_iter().map(|c| c.1).collect();
        let picture = self.pictures.get(shown(card).id).map(|p| p.as_path());
        let want = Want { full: &full, cards: &cards, picture };
        self.covers.frame(ctx, want, &mut self.posters, &mut self.blurs);
    }

    /// One frame of Channels or the Wall: the presses (none while something
    /// lies over it), then the picture of what they left. `join`: View was
    /// pressed.
    pub(super) fn front_frame(
        &mut self,
        ctx: &egui::Context,
        view: &View,
        navs: Vec<Nav>,
        join: bool,
        clicks: &mut Vec<Click>,
    ) {
        let blocked = view.menu_open || self.net_page.is_some();
        let links = !self.together && self.cur.is_some_and(|c| crate::link::title_links(c.id));
        if !blocked {
            let key = |k: egui::Key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
            if links && key(egui::Key::L) {
                clicks.push(Click::OpenAt(page::Level::Together));
            }
            if !self.together && self.cur.is_some_and(|c| self.versions_of(c).len() > 1) && key(egui::Key::V) {
                clicks.push(Click::OpenAt(page::Level::Version));
            }
            let join_key = !self.lan_hosts.is_empty() && key(egui::Key::J);
            let z = |i: &mut egui::InputState| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z);
            if self.newcomer().is_some() && ctx.input_mut(z) {
                clicks.push(Click::Players);
            }
            // (F is the Library's filter; the pad's View too, where there is one.)
            let filter = self.view_filters() && (join || key(egui::Key::F));
            if filter {
                self.turn_filter_panel();
            }
            let join = join && !filter;
            if self.together {
                // (There the lit host is the one meant.)
                if (join || join_key) && self.together_lit().is_some() {
                    clicks.push(Click::TogetherChoose(self.together_cursor()));
                }
            } else if (join || join_key) && !self.lan_hosts.is_empty() {
                clicks.push(Click::LanJoin);
            } else if join && links {
                clicks.push(Click::OpenAt(page::Level::Together));
            }
        }
        for nav in navs {
            self.front_nav(nav, clicks);
        }
        if !self.view_filters() {
            self.filter_panel = None;
        }
        // (Again, for what the presses moved to: its cover, this frame.)
        self.channel_art(ctx);
        if self.together {
            self.together_settle();
        }
        let front = self.front_data(ctx, view);
        let events = self.front.front(ctx, &front, self.pad_used);
        for event in events {
            if let Event::Packed { cols, first_row } = event {
                self.packed = (cols, first_row);
                continue;
            }
            // (The header stays in reach while Settings lies under it.)
            if blocked {
                if let (Event::Place(i), true) = (event, self.settings_open && self.net_page.is_none()) {
                    clicks.extend(Section::ALL.get(i).map(|&s| Click::Place(s)));
                }
                continue;
            }
            match event {
                // (The note's own hint, clicked.)
                Event::Press(Nav::View) if self.newcomer().is_some() => clicks.push(Click::Players),
                Event::Press(nav) => self.front_nav(nav, clicks),
                Event::Place(i) => clicks.extend(Section::ALL.get(i).map(|&s| Click::Place(s))),
                Event::Filter(i) => {
                    if let Some(&f) = self.chips.get(i) {
                        self.set_filter(f);
                    }
                }
                Event::FilterPanel => self.turn_filter_panel(),
                Event::Board(i) => {
                    self.filter_panel = Some(i);
                    self.toggle_board(i);
                }
                Event::NoBoards => self.no_boards(),
                Event::Tile(i) | Event::Play(i) => {
                    if let Some(&game) = self.grid.get(i) {
                        self.select(game);
                        if matches!(event, Event::Play(_)) {
                            clicks.push(Click::PlayCard(game));
                        }
                    }
                }
                Event::Banner => clicks.push(Click::LanJoin),
                Event::ToastButton => clicks.push(Click::Players),
                Event::Row(row, col) => clicks.push(Click::TogetherRow((row, col))),
                Event::Scroll(row, turned) => clicks.push(Click::TogetherScroll(row, turned)),
                Event::Packed { .. } => {}
            }
        }
    }

    fn front_nav(&mut self, nav: Nav, clicks: &mut Vec<Click>) {
        let wall = self.mode == ViewMode::Wall;
        match nav {
            Nav::Start | Nav::Settings => clicks.push(Click::Settings),
            Nav::PrevGroup => self.turn(-1, clicks),
            Nav::NextGroup => self.turn(1, clicks),
            Nav::Continue => clicks.push(Click::Continue),
            Nav::Back if self.together => self.set_mode(ViewMode::Channels),
            _ if self.together => match nav {
                Nav::Accept => clicks.push(Click::TogetherChoose(self.together_cursor())),
                _ => self.together_move(nav),
            },
            // The Filter panel has the arrows, A, X and B while it is open.
            Nav::Up | Nav::Down if self.filter_panel.is_some() => {
                let last = self.boards.len().saturating_sub(1);
                self.filter_panel =
                    self.filter_panel.map(|i| if nav == Nav::Up { i.saturating_sub(1) } else { (i + 1).min(last) });
            }
            Nav::Accept if self.filter_panel.is_some() => {
                self.filter_panel.into_iter().for_each(|i| self.toggle_board(i))
            }
            Nav::Saves if self.filter_panel.is_some() => self.no_boards(),
            Nav::Back if self.filter_panel.is_some() => self.filter_panel = None,
            Nav::Left | Nav::Right if self.filter_panel.is_some() => {}
            // (A filter that leaves nothing leaves nothing to start.)
            Nav::Accept | Nav::Saves if wall && self.grid.is_empty() => {}
            // A plays and X opens the game's page, in both views.
            Nav::Accept => clicks.extend(self.cur.map(Click::PlayCard)),
            Nav::Saves => clicks.extend(self.cur.map(Click::OpenCard)),
            // (The filter is the Wall's: Channels shows no sign of it.)
            Nav::Back if wall && self.filtering() => self.show_all(),
            Nav::Back => clicks.push(Click::Quit),
            Nav::PrevFilter if wall => self.cycle_filter(-1),
            Nav::NextFilter if wall => self.cycle_filter(1),
            Nav::Left | Nav::Right | Nav::Up | Nav::Down if wall => self.wall_move(nav),
            Nav::Left => self.step(-1),
            Nav::Right => self.step(1),
            Nav::Up => self.step_version(-1, clicks),
            Nav::Down => self.step_version(1, clicks),
            _ => {}
        }
    }

    /// The selected title's version `by` places on, round the list.
    fn step_version(&mut self, by: i32, clicks: &mut Vec<Click>) {
        let Some(card) = self.cur else { return };
        let versions = self.versions_of(card);
        let n = versions.len() as i32;
        let chosen = self.version().map(|g| g.id);
        let at = versions.iter().position(|g| Some(g.id) == chosen).unwrap_or(0) as i32;
        if n > 1 {
            clicks.push(Click::SetVersion(versions[(at + by).rem_euclid(n) as usize]));
        }
    }

    /// Note a press or a movement; how much of a channel's bar and title
    /// shows.
    fn shown(&mut self, ctx: &egui::Context, view: &View) -> f32 {
        // (Time under the menu does not count.)
        if view.menu_open || view.resting {
            self.touched = Instant::now();
            return 1.0;
        }
        let idle = self.touched.elapsed().as_secs_f32();
        if idle < LEFT_ALONE {
            ctx.request_repaint_after(std::time::Duration::from_secs_f32(LEFT_ALONE - idle));
        }
        (1.0 - (idle - LEFT_ALONE) / FADE).clamp(0.0, 1.0)
    }

    /// The bar and title are part way gone.
    pub(super) fn fading(&self) -> bool {
        let idle = self.touched.elapsed().as_secs_f32();
        self.mode == ViewMode::Channels && (LEFT_ALONE..LEFT_ALONE + FADE).contains(&idle)
    }

    /// Whether the picture now drawn gets light round it.
    pub fn lights_the_picture(&self) -> bool {
        self.mode == ViewMode::Channels && !self.together
    }

    /// What the preview window shows of the chosen game while its preview is
    /// on the way: the game, its poster and the poster with its title on (a
    /// player's own cover: the same twice). None where no window is up.
    pub fn window_art(&self) -> Option<(Set, egui::TextureId, egui::TextureId)> {
        let up = self.mode == ViewMode::Channels && !self.together || self.page.is_some();
        let card = self.cur.filter(|_| up)?;
        let item = self.item(card);
        Some((self.version()?, item.poster?, item.titled.or(item.poster)?))
    }

    /// What stands `by` places from the chosen game.
    fn item(&self, card: Set) -> Item {
        let game = library::chosen_version(card, &self.versions_of(card), &self.chosen);
        let cover = self.poster_of(&card, &game);
        let stand_in = cover.is_none() && self.covers.bare(game.id);
        // (A version's own cover is shown as it is: the lettered poster of
        // its title must not stand in for it.)
        let titled = self.covers.titled(game.id).or_else(|| self.posters.get(game.id));
        let titled = titled.or_else(|| self.covers.tile_titled(card.id));
        Item {
            titled: titled.or(cover).map(|t| t.id()),
            set: game.id,
            title: card.title.to_string(),
            poster: cover.or_else(|| self.covers.placeholder().filter(|_| stand_in)).map(|t| t.id()),
            blur: self.blurs.get(game.id).or_else(|| self.blurs.get(card.id)).map(|t| t.id()),
            stand_in,
        }
    }

    /// The poster of `card` at the version `game`, its title not on it (the
    /// stand-in in the screen); with `titled::bake` the one place posters are
    /// looked up (a version may have a cover where its title has none).
    fn poster_of(&self, card: &Set, game: &Set) -> Option<&egui::TextureHandle> {
        self.posters.get(game.id).or_else(|| self.covers.tile(card.id).flatten())
    }

    /// The row: the chosen game and those beside it, none twice.
    fn row(&self) -> Vec<(i32, Item)> {
        let n = self.every.len() as i32;
        let (before, after) = (((n - 1) / 2).min(4), (n / 2).min(4));
        (-before..=after).filter_map(|by| Some((by, self.item(self.neighbour(by)?)))).collect()
    }

    /// Right of the title: where the chosen version was left.
    fn left_off(&self, card: Set, game: Set) -> LeftOff {
        let versions = self.versions_of(card);
        let picture = self.pictures.get(game.id).and_then(|p| self.covers.picture(p)).map(|t| t.id());
        let version = if versions.len() > 1 { library::version_label(&game) } else { String::new() };
        let from = |at: SystemTime, head: String| {
            let mut line = crate::saves::day_and_time(at);
            if !version.is_empty() {
                line = format!("{line} · {version}");
            }
            LeftOff { head, line, picture }
        };
        let said = |head: &str| LeftOff { head: head.into(), ..LeftOff::default() };
        match (self.place(), self.resumed_at(game.id)) {
            (Some(p), _) => match (p.why_not, p.from) {
                (Some(why), _) => from(p.at, why.to_string()),
                (None, Start::Resume) => from(p.at, format!("You left off {}", age(p.at))),
                // (A save was made then; the player did not leave then.)
                (None, Start::Slot(0)) => from(p.at, format!("Quick save, {}", age(p.at))),
                (None, Start::Slot(n)) => from(p.at, format!("Slot {n} saved {}", age(p.at))),
                (None, _) => from(p.at, format!("Saved {}", age(p.at))),
            },
            (None, Some(t)) => from(t, format!("You left off {}", age(t))),
            _ if versions.iter().any(|v| self.places.contains_key(v.id)) => said("No saved place for this version"),
            // (Never played, or played with nothing to say of when: nothing
            // is said, here or on the game's page.)
            _ => LeftOff::default(),
        }
    }

    pub(super) fn channel_data(&mut self, ctx: &egui::Context, view: &View) -> Channel {
        let (Some(card), Some(game)) = (self.cur, self.version()) else { unreachable!("no games") };
        let versions = self.versions_of(card);
        // Only this game's preview is its live one: the last one is still
        // fading out, on the screen it has turned away into.
        let shown_live = view.preview.map(|p| {
            let [x, y, w, h] = p.picture;
            let uv = Rect::from_min_size(pos2(x, y), vec2(w, h));
            Live { set: p.set, texture: p.texture, uv, alpha: p.alpha, light: p.light }
        });
        let playing = shown_live.filter(|p| p.set == game.id);
        let live = playing;
        let gone = shown_live.filter(|p| p.set != game.id);
        let window = view.window.filter(|w| w.set == game.id);
        let busy = view.progress.filter(|_| live.is_none() && view.no_preview.is_none());
        // (Left alone, the title stays while something is being waited for.)
        if busy.is_some() {
            self.touched = Instant::now();
        }
        let shown = self.shown(ctx, view);
        let state = match view.no_preview {
            Some(why) => match broken_file(why) {
                Some(broken) => format!("Can't start: {broken}"),
                None => format!("No preview: {why}"),
            },
            None if view.resting && playing.is_some() => "Preview resting. Any button wakes it.".into(),
            None => String::new(),
        };
        let version = (versions.len() > 1).then(|| {
            let at = versions.iter().position(|g| g.id == game.id).unwrap_or(0);
            let mut name = library::version_label(&game);
            match romset::variants::get(game.id).map(|v| v.kind) {
                Some(VariantKind::Hack) => name += " · Hack",
                Some(VariantKind::Prototype) => name += " · Prototype",
                _ => {}
            }
            (format!("{} of {}", at + 1, versions.len()), name)
        });
        let mut facts = super::wall::facts(&game);
        if let Some(cabinet) = cabinet_words(game.cabinet) {
            facts = format!("{facts} · {cabinet}");
        }
        Channel {
            aspect: CHANNEL_SHAPE,
            live,
            gone,
            window,
            no_preview: view.no_preview.is_some(),
            row: self.row(),
            turn: self.turned,
            progress: busy,
            title: card.title.to_string(),
            facts,
            state,
            left_off: Some(self.left_off(card, game)),
            version,
            drawing: self.covers.drawing(game.id),
            shown,
            away: self.picture_away(ctx),
        }
    }

    fn hints(&self, view: &View) -> Vec<Entry> {
        let wall = self.mode == ViewMode::Wall;
        let pad = self.pad_used;
        let either = |p: Cap, k: &'static str| if pad { p } else { Cap::Key(k) };
        let entry = |cap, what: &str, press| Entry { cap, what: what.to_string(), spare: false, press };
        // What only says how to move goes first when the bar is full.
        let moving = |cap, what| Entry { spare: true, ..entry(cap, what, Nav::Right) };
        let mut out = Vec::new();
        let settings = match self.waiting {
            Some(1) => "1 device to set up".to_string(),
            Some(n) => format!("{n} devices to set up"),
            None => "Settings".into(),
        };
        if self.together {
            out.push(moving(either(Cap::Key("D-pad"), "Arrows"), "Move"));
            let (row, col) = self.together_cursor();
            let what = match row {
                0 => self.lan_hosts.get(col).map(|f| format!("Join {}", f.name)),

                1 => Some("Host".to_string()),
                _ => self.together_data().shelves[1]
                    .items
                    .get(col)
                    .map(|i| if i.detail == "Split screen" { "Play split" } else { "Play" }.to_string()),
            };
            if let Some(what) = what {
                out.push(entry(either(Cap::A, "Enter"), &what, Nav::Accept));
            }
            if let Some(c) = view.cont {
                out.push(entry(either(Cap::Y, "C"), &format!("Continue {}", c.game.title), Nav::Continue));
            }
            out.push(entry(either(Cap::Key("Start"), "Tab"), &settings, Nav::Settings));
            out.push(entry(either(Cap::B, "Esc"), marquee::SHOWCASE, Nav::Back));
            return out;
        }
        if wall && self.filter_panel.is_some() {
            out.push(moving(either(Cap::Key("D-pad"), "Arrows"), "Move"));
            out.push(entry(either(Cap::A, "Enter"), "Tick", Nav::Accept));
            if !self.boards_on.is_empty() {
                out.push(entry(either(Cap::X, "S"), "Every board", Nav::Saves));
            }
            out.push(entry(either(Cap::B, "Esc"), "Close", Nav::Back));
            return out;
        }
        // (With one game there is nowhere to go.)
        if wall && self.grid.len() > 1 {
            out.push(moving(either(Cap::Key("D-pad"), "Arrows"), "Move"));
        } else if !wall {
            if self.every.len() > 1 {
                out.push(moving(Cap::Arrows, "Game"));
            }
            if self.cur.is_some_and(|c| self.versions_of(c).len() > 1) {
                out.push(Entry { press: Nav::Down, ..moving(Cap::UpDown, "Version") });
            }
        }
        // What A does with this version: start it, or (a place that can't be
        // loaded) open the panel, which X then needn't say again.
        let place = self.place();
        let blocked = place.is_some_and(|p| p.why_not.is_some() || view.no_preview.and_then(broken_file).is_some());
        let a = if blocked { "Game page" } else { "Play" };
        let none = wall && self.grid.is_empty();
        if !none {
            out.push(entry(either(Cap::A, "Enter"), a, Nav::Accept));
        }
        if !blocked && !none {
            out.push(entry(either(Cap::X, "S"), "Game page", Nav::Saves));
        }
        // (Not where it would only open the panel, as A does.)
        let no_use = |c: &Continue| blocked && self.version().is_some_and(|g| g.id == c.game.id);
        if let Some(c) = view.cont.filter(|c| !no_use(c)) {
            // (Another version of this title: by its own name.)
            let here = self.cur.is_some_and(|card| library::is_version_of(c.game.id, &card));
            let other = here && self.version().is_some_and(|g| g.id != c.game.id);
            let name = if other { library::version_label(&c.game) } else { c.game.title.to_string() };
            out.push(entry(either(Cap::Y, "C"), &format!("Continue {name}"), Nav::Continue));
        }
        out.push(entry(either(Cap::Key("Start"), "Tab"), &settings, Nav::Settings));
        let back = if wall && self.filtering() { "All games" } else { "Quit" };
        out.push(entry(either(Cap::B, "Esc"), back, Nav::Back));
        out
    }

    /// What the frame shows.
    pub(super) fn front_data(&mut self, ctx: &egui::Context, view: &View) -> Front {
        let tall = (marquee::LOGO_H * crate::theme::scale(ctx) * ctx.pixels_per_point()).round().max(1.0) as usize;
        let logo = self.logo_at(ctx, tall).map(|t| (t.id(), t.size()[0] as f32 / t.size()[1].max(1) as f32));
        let (shown, of) = self.counts();
        let place = self.section().index();
        let body_of = |launcher: &mut Launcher, ctx, i| match Section::ALL[i] {
            Section::Channels => Body::Channel(Box::new(launcher.channel_data(ctx, view))),
            Section::Wall => Body::Wall(launcher.wall_data(ctx)),
            Section::Together => Body::Together(launcher.together_data()),
            Section::Settings => Body::Settings,
        };
        // (The places beside are only seen while one slides to another.)
        let still = self.front.marquee_rests_at(ctx, place);
        let beside = (0..Section::ALL.len())
            .filter(|&i| !still && i != place)
            .map(|i| {
                let mut body = body_of(self, ctx, i);
                // (A channel seen at the side has no title to read.)
                if let Body::Channel(c) = &mut body {
                    c.shown = 0.0;
                }
                (i, body)
            })
            .collect();
        let body = body_of(self, ctx, place);
        let at = self.cur.and_then(|c| self.every.iter().position(|g| g.id == c.id)).map_or(1, |i| i + 1);
        let who = match (Section::ALL[place], shown == of) {
            (Section::Together | Section::Settings, _) => String::new(),
            (Section::Wall, true) => format!("{of} game{}", if of == 1 { "" } else { "s" }),
            (Section::Wall, false) => format!("{shown} of {of} games"),
            (Section::Channels, _) => format!("{at} of {of}"),
        };
        let pad = self.pad_used;
        // (Together shows its hosts itself.)
        let lobby = self.net_page.is_some();
        let banner = self.lan_hosts.first().filter(|_| !self.together && !lobby).map(|f| {
            let title = romset::catalogue::find(&f.game).map_or_else(|| f.game.clone(), |g| g.title.to_string());
            // (On the Library the pad's View filters.)
            if pad && self.view_filters() {
                return format!("{} is hosting {title} · join under Together", f.name);
            }
            format!(
                "{} is hosting {title} · {} to join",
                f.name,
                if pad { crate::controls::pad_in_use().key_cap("View") } else { "J" }
            )
        });
        // What has just been said stands in the header's right for a while.
        let note = self.note.clone().filter(|(_, at)| at.elapsed() < NOTE);
        if let Some((_, at)) = &note {
            ctx.request_repaint_after(NOTE.saturating_sub(at.elapsed()));
        }
        let noted = note.is_some();
        // (The lobby's panel lies over the header's right: nothing is said
        // under it.)
        let (who, banner) = match note {
            _ if lobby => (String::new(), None),
            Some((text, _)) => (text, None),
            None => (who, banner),
        };
        let toast = self.newcomer().cloned();
        let mut hints = self.hints(view);
        // (A pad's View only where it has no other job; Ctrl+Z always has none.)
        if toast.is_some() && (!self.pad_used || self.view_free(view)) {
            let cap = crate::kit::hints::undo_cap(self.pad_used);
            hints.push(Entry { cap, what: crate::kit::PLAYERS_OFFER.into(), spare: false, press: Nav::View });
        }
        Front {
            toast,
            logo,
            place,
            who,
            banner,
            hints,
            filtered: (shown != of && self.mode == ViewMode::Wall) || noted,
            // (The lobby lies over it: one hint bar, and the panel's.)
            covered: view.menu_open || self.net_page.is_some(),
            dim: self.net_page.is_some(),
            body,
            beside,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{continuing, games, Rig, SET};
    use super::*;
    use crate::theme;

    /// The Channels launcher over `ids`, drawn headless.
    /// With the game's files missing its saved place is not offered: the
    /// hint says Game page, and A opens it without starting anything.
    #[test]
    fn missing_files_never_start_a_saved_place() {
        let mut r = rig(&["stcc"], &[]);
        r.l.places.insert("stcc", super::super::tests::saved_place(Start::Resume, None));
        let mut view = tests_view(&r);
        view.no_preview = Some("a.63: not in stcc/, stcc.zip, stcc.7z or ");
        let words: Vec<String> = r.l.hints(&view).into_iter().map(|h| h.what).collect();
        assert!(words.iter().any(|w| w == "Game page") && !words.iter().any(|w| w == "Continue"), "{words:?}");
        let card = r.l.cur.unwrap();
        let mut actions = Vec::new();
        r.l.play_card(card, view.no_preview, &mut actions);
        assert!(r.l.page.is_some() && !actions.iter().any(|a| matches!(a, Action::Play { .. })));
        // On the page Continue is greyed and the focus is not on it, nor on
        // Play from the start: A starts nothing.
        let ctx = r.ctx.clone();
        for navs in [vec![], vec![], vec![], vec![Nav::Accept]] {
            let mut out = Vec::new();
            let mut full = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, r.size)),
                    ..Default::default()
                },
                |ui| out = r.l.ui(ui.ctx(), navs.clone(), &view),
            );
            full.textures_delta.clear();
            assert!(!out.iter().any(|a| matches!(a, Action::Play { .. })));
        }
        assert!(r.l.panel.on_action_or_nothing("settings"));
    }

    /// The host's lobby lies over the header's right: nothing is said under
    /// it, neither another host's banner nor a note, and our own open lobby
    /// is not offered back to us.
    #[test]
    fn nothing_is_said_under_the_lobby_s_panel() {
        let mut r = rig(&["stcc"], &[]);
        let ctx = r.ctx.clone();
        let cfg = linknet::Config {
            game: "stcc".into(),
            rom_hash: 1,
            version: env!("CARGO_PKG_VERSION").into(),
            name: "Player".into(),
            block: 448,
            max_hosts: 2,
            fps: model2::pacing::FPS,
            faults: linknet::Faults::default(),
            timeout: std::time::Duration::from_secs(1),
            check_every: 10,
        };
        let host = linknet::Host::bind(cfg.clone(), "127.0.0.1:0".parse().unwrap()).unwrap();
        let port = host.local_addr().port();
        let found = |addr: String| linknet::Found {
            addr: addr.parse().unwrap(),
            game: "stcc".into(),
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
        };
        r.l.lan_hosts = vec![found("192.168.1.20:47890".into())];
        let view = tests_view(&r);
        assert!(r.l.front_data(&ctx, &view).banner.is_some());
        let game = r.l.version().unwrap();
        r.l.show_net(crate::netpage::NetPage::host(crate::netpage::NetGame::of(&game), cfg, host, 0));
        r.l.say("Sam is hosting".to_string());
        let front = r.l.front_data(&ctx, &view);
        assert_eq!((front.banner, front.who), (None, String::new()));
        r.l.hear(vec![found(format!("127.0.0.1:{port}"))], &ctx);
        assert!(r.l.lan_hosts.is_empty(), "our own");
    }

    /// From Together a game is hosted at once, with no page to name yourself
    /// on: the lobby has the row, and the pad reaches it from Start.
    #[test]
    fn the_host_is_renamed_in_the_lobby_with_a_pad() {
        let mut r = rig(&SET, &["stcc"]);
        r.l.open_together();
        settle(&mut r);
        let game = r.l.version().unwrap();
        let cfg = linknet::Config {
            game: "stcc".into(),
            rom_hash: 1,
            version: "0".into(),
            name: "Sam".into(),
            block: 448,
            max_hosts: 2,
            fps: model2::pacing::FPS,
            faults: linknet::Faults::default(),
            timeout: std::time::Duration::from_secs(1),
            check_every: 10,
        };
        let host = linknet::Host::bind(cfg.clone(), "127.0.0.1:0".parse().unwrap()).unwrap();
        r.l.show_net(crate::netpage::NetPage::host(crate::netpage::NetGame::of(&game), cfg, host, 0));
        settle(&mut r);
        r.actions.clear();
        r.press(1, Nav::Up).press(1, Nav::Accept);
        assert!(r.l.net_page.as_ref().unwrap().keyboard_up(&r.ctx), "{:?}", r.texts());
        // The first letter replaces the old name; Start is Done and leaves the lobby open.
        r.press(1, Nav::Accept).press(1, Nav::Start);
        let named = |a: &Action| matches!(a, Action::SetPlayerName(n) if n == "Q");
        assert!(r.actions.iter().any(named), "{:?}", r.texts());
        assert_eq!(r.l.player_name, "Q");
        let page = r.l.net_page.as_ref().unwrap();
        assert_eq!(page.cfg.name, "Q");
        assert!(page.hosted().is_some() && !page.keyboard_up(&r.ctx));
    }

    /// The first time, with nothing played, the Wall opens. A view kept
    /// from before is opened as it was, played or not.
    #[test]
    fn a_kept_view_is_not_overridden_when_nothing_was_played() {
        for (kept, opens) in [(false, ViewMode::Wall), (true, ViewMode::Channels)] {
            let mut r = Rig::new(&[], &[]);
            r.l.mode = ViewMode::Channels;
            r.l.view_kept = kept;
            r.l.set_games(&games(&SET), &[]);
            assert_eq!(r.l.mode, opens, "kept: {kept}");
        }
    }

    fn rig(ids: &[&str], recent: &[&str]) -> Rig {
        // As the player starts: what the scan finds.
        let mut r = Rig::new(&[], &[]);
        let recent: Vec<String> = recent.iter().map(|s| s.to_string()).collect();
        r.l.set_games(&games(ids), &recent);
        settle(&mut r);
        r
    }

    fn settle(r: &mut Rig) {
        // (Long enough for the places to have slid.)
        for _ in 0..5 {
            r.frame(&[], Vec::new());
        }
        r.actions.clear();
    }

    fn wall(ids: &[&str], recent: &[&str]) -> Rig {
        let mut r = rig(ids, recent);
        r.l.set_mode(ViewMode::Wall);
        settle(&mut r);
        r
    }

    fn all_games() -> Vec<&'static str> {
        romset::games::ALL.iter().map(|g| g.id).collect()
    }

    /// The selected game is one the view lists.
    fn focused(r: &Rig) -> bool {
        r.l.index().is_some()
    }

    #[test]
    fn a_version_s_own_cover_stands_in_place_of_the_lettered_poster() {
        let mut r = rig(&["daytona", "daytonase"], &["daytona"]);
        let version = romset::catalogue::find("daytonase").unwrap();
        let view = tests_view(&r);
        r.l.apply(Click::SetVersion(version), &view, &mut r.actions);
        settle(&mut r);
        let card = r.l.cur.unwrap();
        // (The covers are decoded on a thread of their own.)
        for _ in 0..3000 {
            if r.l.covers.tile_titled(card.id).is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            r.frame(&[], Vec::new());
        }
        assert!(r.l.covers.tile_titled(card.id).is_some(), "the premise: the title has a lettered poster");
        // As a cover of the player's own comes: no title baked for it.
        let theirs = r.ctx.load_texture("theirs", egui::ColorImage::example(), egui::TextureOptions::LINEAR);
        r.l.posters.insert(version.id.to_string(), theirs.clone());
        r.l.covers.untitle(version.id);
        assert_eq!(r.l.item(card).titled, Some(theirs.id()));
    }

    #[test]
    fn the_places_beside_are_built_only_during_a_slide() {
        let mut r = rig(&SET, &["stcc"]);
        let view = tests_view(&r);
        let ctx = r.ctx.clone();
        assert!(r.l.front_data(&ctx, &view).beside.is_empty(), "at rest");
        r.l.set_mode(ViewMode::Wall);
        assert!(!r.l.front_data(&ctx, &view).beside.is_empty(), "the first frame of a slide");
        settle(&mut r);
        for _ in 0..20 {
            r.frame(&[], Vec::new());
        }
        assert!(r.l.front_data(&ctx, &view).beside.is_empty(), "arrived");
    }

    #[test]
    fn what_is_in_front_changes_with_the_game_and_its_page() {
        let mut r = rig(&SET, &["stcc"]);
        let first = r.l.in_front();
        r.press(1, Nav::Saves);
        let page = r.l.in_front();
        r.press(1, Nav::Back).press(1, Nav::Right);
        assert!(first != page && first != r.l.in_front());
    }

    #[test]
    fn the_title_block_keeps_the_frame_s_edges() {
        let mut r = rig(&SET, &["stcc"]);
        for id in SET {
            r.l.places.insert(id, crate::launcher::tests::saved_place(Start::Resume, None));
        }
        r.press(1, Nav::Right);
        for size in [egui::vec2(1280.0, 720.0), egui::vec2(3440.0, 1440.0)] {
            r.size = size;
            settle(&mut r);
            let screen = Rect::from_min_size(egui::Pos2::ZERO, size);
            let (_, right) = crate::kit::front::frame(screen, theme::scale_for(size.y));
            let said = r.l.front.inked("You left off");
            let end = said.unwrap().right();
            assert!((end - right).abs() < 3.0, "{size:?}: {end} for {right}");
        }
    }

    #[test]
    fn under_the_lobby_there_is_no_second_hint_bar() {
        let mut r = rig(&SET, &["stcc"]);
        r.l.open_together();
        settle(&mut r);
        assert!(r.l.front.painted("Host"));
        let game = romset::catalogue::find("daytona").unwrap();
        let cfg = linknet::Config {
            game: "daytona".into(),
            rom_hash: 0,
            version: String::new(),
            name: "Sam".into(),
            block: 0x1000,
            max_hosts: 8,
            fps: 57.5,
            faults: Default::default(),
            timeout: std::time::Duration::from_secs(5),
            check_every: 0,
        };
        r.l.show_net(crate::netpage::NetPage::pick(crate::netpage::NetGame::of(&game), cfg, String::new(), Vec::new()));
        settle(&mut r);
        assert!(!r.l.front.painted("Host"), "{:?}", r.texts());
    }

    #[test]
    fn host_in_together_goes_straight_to_the_lobby() {
        let mut r = rig(&SET, &["stcc"]);
        r.l.open_together();
        settle(&mut r);
        let view = tests_view(&r);
        let mut actions = Vec::new();
        // (The host shelf: the second band.)
        r.l.together_choose((1, 0), &view, &mut actions);
        assert!(matches!(actions.first(), Some(Action::NetHost { .. })), "{}", actions.len());
        assert!(r.l.page.is_none() && r.l.section() == Section::Together);
    }

    #[test]
    fn a_save_is_not_called_where_you_left_off() {
        let mut r = rig(&SET, &["stcc"]);
        r.l.places.insert("stcc", crate::launcher::tests::saved_place(Start::Slot(0), None));
        settle(&mut r);
        assert!(r.l.front.painted_part("Quick save, "), "{:?}", r.texts());
        assert!(!r.l.front.painted_part("You left off"));
    }

    #[test]
    fn one_game_asks_for_no_moves_and_no_filters() {
        let ids = all_games();
        let r = wall(&ids[..1], &[]);
        assert!(!r.l.front.painted("Move") && !r.l.front.painted("All"), "{:?}", r.texts());
    }

    #[test]
    fn a_wall_of_a_few_starts_where_a_full_one_does() {
        let ids = all_games();
        let top = |n: usize| {
            let r = wall(&ids[..n], &[]);
            let all = r.l.front.tiles();
            all[..all.len() - 1].iter().map(|t| t.top()).fold(f32::MAX, f32::min)
        };
        assert!((top(3) - top(ids.len())).abs() < 0.5, "{} {}", top(3), top(ids.len()));
    }

    #[test]
    fn a_step_says_nothing_of_the_game_before() {
        let mut r = rig(&SET, &["stcc"]);
        let ctx = r.ctx.clone();
        r.press(1, Nav::Right);
        let view = tests_view(&r);
        let said = r.l.channel_data(&ctx, &view).left_off.unwrap();
        assert_eq!((said.head.as_str(), said.line.as_str(), said.picture), ("", "", None));
        // (Nothing is said of a game never played.)
        settle(&mut r);
        assert!(!r.l.front.painted("Not played yet"), "{:?}", r.texts());
        // And the kit's layer for pages is ready before one is opened.
        assert!(egui::AreaState::load(&ctx, egui::Id::unique("kit")).is_some());
    }

    #[test]
    fn going_to_settings_keeps_the_place_left_in_view() {
        let mut r = rig(&SET, &["stcc"]);
        let (view, ctx) = (tests_view(&r), r.ctx.clone());
        r.l.settings_open = true;
        let beside: Vec<usize> = r.l.front_data(&ctx, &view).beside.iter().map(|b| b.0).collect();
        assert!(beside.contains(&Section::Channels.index()), "{beside:?}");
    }

    #[test]
    fn back_from_the_page_the_picture_is_in_one_place() {
        let mut r = rig(&SET, &["stcc"]);
        let (view, ctx) = (tests_view(&r), r.ctx.clone());
        r.press(1, Nav::Saves).press(1, Nav::Back);
        assert!(r.l.channel_data(&ctx, &view).away, "on its way back: the channel's screen is empty");
        assert!(r.l.wall_data(&ctx).away);
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(!r.l.channel_data(&ctx, &view).away, "landed");
    }

    #[test]
    fn channels_is_the_first_view_on_the_last_game_played_and_a_to_z() {
        let r = rig(&SET, &["stcc", "hotd"]);
        assert_eq!((r.l.mode, r.selected()), (ViewMode::Channels, "stcc"));
        let titles: Vec<&str> = r.l.grid.iter().map(|g| g.title).collect();
        let mut sorted = titles.clone();
        sorted.sort_unstable();
        assert_eq!(titles, sorted);
        assert!(r.l.wants_preview());
    }

    #[test]
    fn x_opens_the_game_page_and_back_returns_to_the_same_view_and_game() {
        for view in [ViewMode::Channels, ViewMode::Wall] {
            let mut r = rig(&SET, &["stcc"]);
            r.l.set_mode(view);
            settle(&mut r);
            r.press(1, Nav::Saves);
            assert_eq!(r.l.page.as_ref().map(|p| p.level), Some(page::Level::Main), "{view:?}");
            r.press(1, Nav::Back);
            assert!(r.l.page.is_none());
            assert_eq!((r.l.mode, r.selected()), (view, "stcc"));
            assert!(!r.l.animating(), "nothing left waiting");
        }
    }

    #[test]
    fn the_wall_moves_by_its_rows_and_stops_at_the_edges() {
        let ids = all_games();
        let mut r = wall(&ids, &[]);
        assert_eq!(r.l.mode, ViewMode::Wall);
        assert!(!r.l.wants_preview(), "the Wall runs no preview");
        let (cols, n) = (r.l.packed.0, r.l.grid.len());
        assert!(cols > 1 && n > cols, "{cols} of {n}");
        r.press(n, Nav::Up).press(n, Nav::Left);
        assert_eq!(r.l.index(), Some(0));
        r.press(n, Nav::Right);
        assert_eq!(r.l.index(), Some(cols - 1), "the row's end, not the next row");
        r.press(1, Nav::Down);
        assert_eq!(r.l.index(), Some((2 * cols - 1).min(n - 1)));
        r.press(n, Nav::Down).press(n, Nav::Right);
        assert_eq!(r.l.index(), Some(n - 1), "a short last row ends the way down and right");
        r.press(1, Nav::Down);
        assert_eq!(r.l.index(), Some(n - 1));
    }

    #[test]
    fn a_plays_and_x_opens_the_page_in_both_views() {
        for view in [ViewMode::Channels, ViewMode::Wall] {
            let mut r = rig(&SET, &["stcc"]);
            r.l.set_mode(view);
            settle(&mut r);
            r.press(1, Nav::Right);
            let game = r.selected();
            r.press(1, Nav::Accept);
            assert_eq!(r.played(), [(game.to_string(), Start::New)], "{view:?}");
            r.press(1, Nav::Saves);
            assert!(r.l.page.is_some(), "{view:?}");
        }
    }

    fn click(r: &mut Rig, at: egui::Pos2) {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        r.frame(&[], vec![egui::Event::PointerMoved(at), button(true)]);
        r.frame(&[], vec![button(false)]);
    }

    #[test]
    fn a_click_chooses_a_tile_and_one_on_the_chosen_tile_plays() {
        let mut r = wall(&SET, &["stcc"]);
        let was = r.l.cur.unwrap().id;
        // The last tile drawn is the focused one, over its neighbours.
        let all = r.l.front.tiles();
        let at = all[all.len() - 2].center();
        click(&mut r, at);
        assert_ne!(r.l.cur.unwrap().id, was);
        assert!(r.played().is_empty());
        // Again, well after (no double click needed): it has the focus now.
        r.frame(&[], Vec::new());
        r.time += 2.0;
        click(&mut r, at);
        assert_eq!(r.played().len(), 1);
    }

    #[test]
    fn b_leaves_a_filter_on_the_wall_before_it_asks_to_quit() {
        let mut r = rig(&SET, &["stcc"]);
        r.l.set_mode(ViewMode::Wall);
        r.l.set_filter(Filter::Kind(romset::Kind::Racing));
        settle(&mut r);
        assert!(r.l.front.painted("All games"));
        r.press(1, Nav::Back);
        assert_eq!(r.l.filter, Filter::All);
        assert!(r.actions.is_empty(), "{} actions", r.actions.len());
    }

    /// The filter is the Wall's: Channels has every game, says nothing of
    /// it, and B there goes straight to quitting.
    #[test]
    fn channels_has_every_game_whatever_the_filter_is() {
        let mut r = rig(&SET, &["stcc"]);
        let all = r.l.every.len();
        r.l.set_mode(ViewMode::Wall);
        r.l.set_filter(Filter::Kind(romset::Kind::Racing));
        assert!(r.l.grid.len() < all);
        r.l.set_mode(ViewMode::Channels);
        settle(&mut r);
        let ctx = r.ctx.clone();
        let view = tests_view(&r);
        let front = r.l.front_data(&ctx, &view);
        assert!(front.who.ends_with(&format!(" of {all}")) && !front.filtered, "{}", front.who);
        assert!(!r.l.front.painted("All games"));
        let first = r.l.cur.unwrap().id;
        r.press(all, Nav::Right);
        assert_eq!(r.l.cur.unwrap().id, first, "round every game");
        r.press(1, Nav::Back);
        assert!(matches!(r.actions[..], [Action::AskQuit]));
        assert_eq!(r.l.filter, Filter::Kind(romset::Kind::Racing), "kept for the Wall");
        // Nor does a filter that matches nothing.
        r.l.filter = Filter::Recent;
        r.l.recent.clear();
        r.l.relist();
        assert!(r.l.grid.is_empty());
        r.press(1, Nav::Right);
        assert!(r.l.index().is_some());
    }

    /// To a Wall that lacks the chosen game: the next by title stands in and
    /// the header says which; back unmoved, Channels has its own again.
    #[test]
    fn a_wall_without_the_chosen_game_says_what_it_chose() {
        let mut r = rig(&SET, &[]);
        r.l.set_mode(ViewMode::Channels);
        r.l.set_filter(Filter::Kind(romset::Kind::Racing));
        r.l.select_set("vf2");
        settle(&mut r);
        r.press(1, Nav::NextGroup);
        assert_eq!(r.l.mode, ViewMode::Wall);
        let chose = r.l.cur.unwrap();
        assert_eq!(chose.kind, romset::Kind::Racing);
        let note = r.l.note.clone().unwrap().0;
        assert!(note.contains(chose.title) && note.contains("Virtua Fighter 2"), "{note}");
        r.press(1, Nav::PrevGroup);
        assert_eq!(r.selected(), "vf2");
        // Moved on the Wall, the choice goes with the player.
        r.press(1, Nav::NextGroup);
        r.press(1, Nav::Left).press(1, Nav::Right).press(1, Nav::Left);
        let there = r.l.cur.unwrap().id;
        r.press(1, Nav::PrevGroup);
        if there != chose.id {
            assert_eq!(r.l.cur.unwrap().id, there);
        }
    }

    #[test]
    fn the_preview_s_progress_and_a_broken_file_are_said_in_the_title_block() {
        let mut r = rig(&SET, &["stcc"]);
        let ctx = r.ctx.clone();
        let mut view = tests_view(&r);
        view.progress = Some(0.66);
        let data = r.l.channel_data(&ctx, &view);
        assert_eq!((data.progress, data.state.as_str()), (Some(0.66), ""), "a line under the screen, no words");
        view.no_preview = Some("stcc.zip: not a zip archive");
        assert_eq!(r.l.channel_data(&ctx, &view).state, "Can't start: stcc.zip is damaged or is not a zip file");
        view.no_preview = Some("the game stopped (Halted)");
        assert_eq!(r.l.channel_data(&ctx, &view).state, "No preview: the game stopped (Halted)");
        assert_eq!(
            broken_file("vf2.7z: mpr-1.bin: damaged (checksum mismatch)").as_deref(),
            Some("vf2.7z is damaged or is not a 7z file")
        );
        assert_eq!(broken_file("vf2.zip: chips missing"), None);
        let missing = "opr-14747.63: not in daytona/, daytona.zip, daytona.7z or ";
        assert_eq!(broken_file(missing).as_deref(), Some("daytona.zip is missing files"));
    }

    #[test]
    fn the_first_column_stands_on_the_frames_left_edge() {
        let ids = all_games();
        for size in [egui::vec2(1280.0, 720.0), egui::vec2(1024.0, 768.0), egui::vec2(3440.0, 1440.0)] {
            for n in [1, 3, 8, 9, ids.len()] {
                let mut r = wall(&ids[..n], &[]);
                r.size = size;
                r.press(1, Nav::Up);
                let screen = Rect::from_min_size(egui::Pos2::ZERO, size);
                let (left, right) = crate::kit::front::frame(screen, theme::scale_for(size.y));
                // (The chosen tile grows about its middle, into the margin.)
                let margin = crate::kit::poster::FOCUS_MORE / 2.0 * theme::scale_for(size.y);
                let all = r.l.front.tiles();
                let (chosen, resting) = all.split_last().unwrap();
                assert!(chosen.left() >= left - margin - 0.5, "{size:?} {n}");
                assert!(chosen.right() <= right + margin + 0.5, "{size:?} {n}");
                if let Some(rest) = resting.first() {
                    let own = chosen.center().x - rest.width() / 2.0;
                    let first = resting.iter().map(|t| t.left()).fold(own, f32::min);
                    assert!((first - left).abs() < 0.5, "{size:?} {n}: {first} for {left}");
                }
                if n == ids.len() {
                    let end = resting.iter().map(|t| t.right()).fold(0.0, f32::max);
                    assert!((end - right).abs() < 1.0, "{size:?} {n}: {end} for {right}");
                }
            }
        }
    }

    #[test]
    fn a_new_library_opens_on_the_wall_and_a_played_one_on_its_channel() {
        assert_eq!(rig(&SET, &[]).l.mode, ViewMode::Wall);
        assert_eq!(rig(&SET, &["hotd"]).l.mode, ViewMode::Channels);
        // A later scan does not move the view.
        let mut r = rig(&SET, &[]);
        r.l.set_mode(ViewMode::Channels);
        r.l.set_games(&games(&SET), &[]);
        assert_eq!(r.l.mode, ViewMode::Channels);
    }

    #[test]
    fn a_game_is_previewed_at_4_3_on_its_channel_and_on_its_page() {
        let mut r = rig(&SET, &["stcc"]);
        for size in [egui::vec2(1280.0, 720.0), egui::vec2(1024.0, 768.0), egui::vec2(3440.0, 1440.0)] {
            let l = layout(Rect::from_min_size(egui::Pos2::ZERO, size));
            let hero = r.l.hero(&l);
            assert!((hero.width() / hero.height() - CHANNEL_SHAPE).abs() < 0.001, "{size:?}");
            assert!(l.screen.expand(0.5).contains_rect(hero));
            // The page has it at the top left.
            r.l.open_page(page::Level::Main);
            let on_page = r.l.hero(&l);
            assert!((on_page.width() / on_page.height() - CHANNEL_SHAPE).abs() < 0.001, "{size:?}");
            assert!(l.screen.contains_rect(on_page), "{size:?}");
            assert!(on_page.left() < hero.left(), "{size:?}");
            assert!(r.l.wants_preview());
            r.l.page = None;
        }
    }

    #[test]
    fn flicking_leaves_no_time_for_a_preview_to_start() {
        let mut r = rig(&SET, &["stcc"]);
        for _ in 0..SET.len() {
            r.press(1, Nav::Right);
            // (A preview starts after SETTLE on one game; a held pad repeats
            // well inside it.)
            assert!(r.l.selected_at.elapsed() < SETTLE);
        }
    }

    #[test]
    fn a_game_and_back_returns_to_the_same_view_filter_and_game() {
        for view in [ViewMode::Channels, ViewMode::Wall] {
            let mut r = rig(&SET, &["stcc"]);
            r.l.set_mode(view);
            r.l.set_filter(Filter::Kind(romset::Kind::Racing));
            r.press(1, Nav::Right);
            let game = r.selected();
            // As `open_launcher` does after playing it.
            r.l.set_games(&games(&SET), &[game.to_string(), "stcc".to_string()]);
            r.l.select_set(game);
            settle(&mut r);
            assert_eq!((r.l.mode, r.l.filter, r.selected()), (view, Filter::Kind(romset::Kind::Racing), game));
        }
    }

    #[test]
    fn a_channel_steps_games_and_versions_round() {
        let mut r = rig(&["daytona", "daytonase", "hotd", "vf2"], &["daytona"]);
        let (n, first) = (r.l.every.len(), r.l.cur.unwrap().id);
        r.press(n, Nav::Right);
        assert_eq!(r.l.cur.unwrap().id, first);
        r.press(1, Nav::Left).press(1, Nav::Right);
        assert_eq!(r.l.cur.unwrap().id, first);
        let version = r.selected();
        r.press(1, Nav::Down);
        assert_ne!(r.selected(), version);
        r.press(1, Nav::Up);
        assert_eq!(r.selected(), version);
    }

    #[test]
    fn a_channel_left_alone_fades_its_bar_and_any_press_brings_it_back() {
        let mut r = rig(&SET, &["stcc"]);
        r.l.touched = Instant::now() - std::time::Duration::from_secs(60);
        r.frame(&[], Vec::new());
        assert!(!r.l.animating());
        assert_eq!(r.l.shown(&r.ctx, &tests_view(&r)), 0.0);
        r.press(1, Nav::Right);
        assert_eq!(r.l.shown(&r.ctx, &tests_view(&r)), 1.0);
    }

    /// What a frame of the places costs the CPU at 1080p, sliding and at
    /// rest: `cargo test -p remodel-play places_frame_cost -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement, not a check"]
    fn places_frame_cost() {
        let ids = all_games();
        let mut r = rig(&ids, &["stcc"]);
        r.size = egui::vec2(1920.0, 1080.0);
        settle(&mut r);
        for (what, nav) in [("at rest", None), ("sliding", Some(()))] {
            let mut ms = Vec::new();
            for i in 0..240 {
                // A turn every 8 frames keeps the row moving.
                let press = match (nav, i % 16) {
                    (Some(()), 0) => vec![Nav::NextGroup],
                    (Some(()), 8) => vec![Nav::PrevGroup],
                    _ => Vec::new(),
                };
                r.time -= 0.084;
                let start = Instant::now();
                r.frame(&press, Vec::new());
                let shapes = std::mem::take(&mut r.shapes);
                let n = r.ctx.tessellate(shapes, 1.0).len();
                ms.push(start.elapsed().as_secs_f64() * 1000.0);
                assert!(n > 0);
            }
            ms.sort_by(f64::total_cmp);
            println!("{what}: median {:.2} ms, 99th {:.2} ms, worst {:.2} ms", ms[120], ms[237], ms[239]);
        }
        // A game's page, its shelf turning.
        r.press(1, Nav::Saves);
        let mut ms = Vec::new();
        for i in 0..240 {
            let press =
                if i % 8 == 0 { vec![if i % 64 < 32 { Nav::NextGroup } else { Nav::PrevGroup }] } else { Vec::new() };
            let start = Instant::now();
            r.frame(&press, Vec::new());
            let shapes = std::mem::take(&mut r.shapes);
            let n = r.ctx.tessellate(shapes, 1.0).len();
            ms.push(start.elapsed().as_secs_f64() * 1000.0);
            assert!(n > 0);
        }
        ms.sort_by(f64::total_cmp);
        println!("game page: median {:.2} ms, 99th {:.2} ms, worst {:.2} ms", ms[120], ms[237], ms[239]);
    }

    #[test]
    fn lb_and_rb_walk_the_places_and_stop_at_the_ends() {
        let mut r = rig(&SET, &["stcc"]);
        r.press(1, Nav::PrevGroup);
        assert_eq!(r.l.section(), Section::Channels);
        for to in [Section::Wall, Section::Together] {
            r.press(1, Nav::NextGroup);
            assert_eq!(r.l.section(), to);
        }
        assert!(!r.l.wants_preview());
        assert!(r.l.front.painted("Host a game"));
        // Settings is asked for, and the place behind it is kept.
        r.press(1, Nav::NextGroup);
        assert!(r.actions.iter().any(|a| matches!(a, Action::Settings)));
        assert_eq!(r.l.section(), Section::Together);
        // B from Together goes to Channels, and asks to quit only from there.
        r.actions.clear();
        r.press(1, Nav::Back);
        assert_eq!(r.l.section(), Section::Channels);
        assert!(r.actions.is_empty());
    }

    #[test]
    fn a_plate_is_clicked_to_and_the_empty_edge_beside_is_not() {
        let mut r = rig(&SET, &["stcc"]);
        let full = Rect::from_min_size(egui::Pos2::ZERO, r.size);
        let s = crate::theme::scale(&r.ctx);
        let pane = crate::kit::marquee::pane(full, s);
        click(&mut r, egui::pos2((pane.right() + full.right()) / 2.0, pane.center().y));
        assert_eq!(r.l.section(), Section::Channels, "nothing is drawn there at rest");
        settle(&mut r);
        let plate = r.l.front.text_at("Together").expect("its plate").center();
        click(&mut r, plate);
        assert_eq!(r.l.section(), Section::Together);
    }

    #[test]
    fn filters_and_views_never_lose_the_focus() {
        let ids = all_games();
        let mut r = wall(&ids, &["vf2"]);
        for _ in 0..r.l.chips.len() * 2 {
            r.press(1, Nav::NextFilter);
            assert!(focused(&r), "{:?}", r.l.filter);
            r.press(1, Nav::Right);
            r.press(1, Nav::PrevGroup);
            assert!(focused(&r) && r.l.mode == ViewMode::Channels, "{:?}", r.l.filter);
            r.press(1, Nav::Right);
            assert!(focused(&r));
            r.press(1, Nav::NextGroup);
            assert!(focused(&r) && r.l.mode == ViewMode::Wall);
        }
        // The game keeps the focus across a filter that has it.
        r.l.set_filter(Filter::All);
        r.l.select_set("srallyc");
        r.l.set_filter(Filter::Kind(romset::Kind::Racing));
        assert_eq!(r.selected(), "srallyc");
        // And coming back to the Wall from a game the filter does not have
        // shows all.
        r.l.set_games(&games(&ids), &["vf2".to_string()]);
        r.l.select_set("vf2");
        settle(&mut r);
        assert_eq!((r.selected(), r.l.filter), ("vf2", Filter::All));
        assert!(focused(&r));
    }

    /// Boards are ticked in the Filter panel, with a kind or without: View
    /// (F) opens it, and B shuts it, then clears the filter, then quits.
    #[test]
    fn the_filter_panel_ticks_boards() {
        let mut r = wall(&["hotd", "srallyc", "vcop", "scud", "vf3a"], &[]);
        r.press(1, Nav::View);
        assert_eq!(r.l.filter_panel, Some(0));
        r.press(1, Nav::Down).press(1, Nav::Down).press(1, Nav::Accept);
        assert_eq!((r.l.filter_panel, r.l.counts()), (Some(1), (2, 5)));
        assert!(r.actions.is_empty(), "A ticks, it does not play");
        assert!(focused(&r));
        // With a kind: one game; with one it has none of: none, and A starts nothing.
        r.l.set_filter(Filter::Kind(romset::Kind::Racing));
        assert_eq!((r.selected(), r.l.counts().0), ("scud", 1));
        assert_eq!(r.l.filter_said(), "Racing, Model 3");
        r.l.set_filter(Filter::Kind(romset::Kind::Shooting));
        r.press(1, Nav::Back);
        assert_eq!((r.l.filter_panel, r.l.counts().0), (None, 0));
        r.press(1, Nav::Accept).press(1, Nav::Saves);
        assert!(r.actions.is_empty() && r.l.page.is_none());
        r.press(1, Nav::Back);
        assert_eq!(r.l.counts(), (5, 5));
        // The keys, and both ticked is every game.
        r.key(egui::Key::F);
        r.press(1, Nav::Accept).press(1, Nav::Down).press(1, Nav::Accept);
        assert_eq!(r.l.counts(), (5, 5));
        r.press(1, Nav::Saves);
        assert!(r.l.boards_on.is_empty());
        r.key(egui::Key::F);
        assert_eq!(r.l.filter_panel, None);
        // One board alone: nothing to filter by.
        let mut r = wall(&SET, &[]);
        r.key(egui::Key::F);
        assert_eq!(r.l.filter_panel, None);
    }

    #[test]
    fn b_leaves_a_filter_before_it_asks_to_quit() {
        let mut r = wall(&SET, &[]);
        let asked = |r: &Rig| r.actions.iter().filter(|a| matches!(a, Action::AskQuit)).count();
        r.press(1, Nav::NextFilter);
        assert_ne!(r.l.filter, Filter::All);
        r.press(1, Nav::Back);
        assert_eq!((r.l.filter, asked(&r)), (Filter::All, 0));
        r.press(1, Nav::Back);
        assert_eq!(asked(&r), 1);
    }

    #[test]
    fn the_keys_and_the_pad_reach_settings_continue_and_the_other_view() {
        let mut r = wall(&SET, &["stcc"]);
        r.cont = continuing("stcc", Start::Resume);
        r.press(1, Nav::Continue);
        assert_eq!(r.played(), [("stcc".to_string(), Start::Resume)]);
        r.actions.clear();
        r.press(1, Nav::Settings);
        assert!(matches!(r.actions[..], [Action::Settings]));
        r.key(egui::Key::Q);
        assert_eq!(r.l.mode, ViewMode::Channels);
        r.key(egui::Key::E);
        assert_eq!(r.l.mode, ViewMode::Wall);
        r.actions.clear();
        r.key(egui::Key::Enter);
        assert_eq!(r.played().len(), 1);
        // Behind the menu nothing moves.
        let game = r.selected();
        r.menu_open = true;
        r.press(2, Nav::Right);
        assert_eq!(r.selected(), game);
    }

    #[test]
    fn the_hint_bar_keeps_the_buttons_and_the_way_back() {
        let mut r = wall(&SET, &["stcc"]);
        r.cont = continuing("stcc", Start::Resume);
        r.frame(&[], Vec::new());
        // All of them at 4:3 too, the way back included.
        for size in [r.size, egui::vec2(1024.0, 768.0)] {
            r.size = size;
            r.frame(&[], Vec::new());
            r.frame(&[], Vec::new());
            for view in [ViewMode::Wall, ViewMode::Channels] {
                r.l.set_mode(view);
                r.frame(&[], Vec::new());
                r.frame(&[], Vec::new());
                for what in ["Play", "Game page", "Continue Sega Touring Car Championship", "Settings", "Quit"] {
                    assert!(r.l.front.painted(what), "{size:?} {view:?} {what}");
                }
            }
        }
    }

    fn tests_view(r: &Rig) -> View<'static> {
        View {
            preview: None,
            progress: None,
            no_preview: None,
            window: None,
            cont: r.cont,
            menu_open: false,
            capturing: false,
            menu_owns_keys: false,
            resting: false,
            players: Default::default(),
        }
    }

    fn turn(r: &mut Rig, turns: usize, points: f32) {
        let at = egui::pos2(r.size.x / 2.0, r.size.y / 2.0);
        r.frame(&[], vec![egui::Event::PointerMoved(at)]);
        for _ in 0..turns {
            let wheel = egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, points),
                phase: egui::TouchPhase::Move,
                modifiers: egui::Modifiers::NONE,
                source: egui::MouseWheelSource::Unknown,
            };
            r.frame(&[], vec![wheel]);
        }
        r.frame(&[], Vec::new());
    }

    /// A trackpad's many small turns are a notch between them, not one each.
    #[test]
    fn a_trackpad_steps_once_for_each_notch() {
        let mut r = rig(&SET, &["stcc"]);
        let was = r.l.index().unwrap();
        turn(&mut r, 5, -8.0);
        assert_eq!(r.l.index().unwrap(), (was + 1) % SET.len());
        turn(&mut r, 3, 8.0);
        assert_eq!(r.l.index().unwrap(), (was + 1) % SET.len(), "not yet a notch back");
        let ids = all_games();
        let mut r = wall(&ids, &[]);
        // (Small, so that there are rows to scroll.)
        r.size = egui::vec2(640.0, 480.0);
        r.press(1, Nav::Up);
        let was = r.l.index().unwrap();
        turn(&mut r, 5, -8.0);
        assert_eq!(r.l.index().unwrap(), was + r.l.packed.0);
    }

    #[test]
    fn back_from_a_game_the_title_and_bar_are_there() {
        let mut r = rig(&SET, &["stcc"]);
        let ctx = r.ctx.clone();
        r.l.touched = std::time::Instant::now() - std::time::Duration::from_secs(60);
        r.l.back_from_game();
        let view = tests_view(&r);
        assert_eq!(r.l.channel_data(&ctx, &view).shown, 1.0);
    }

    /// A version with a cover of its own where its title has none shows it.
    #[test]
    fn a_cover_only_the_chosen_version_has_is_shown() {
        let mut r = rig(&["daytona", "daytonase"], &["daytonase"]);
        let ctx = r.ctx.clone();
        // (Any picture will do for a cover.)
        let tex = r.l.logo(&ctx).expect("the logo").clone();
        r.l.select_set("daytonase");
        r.l.covers.say_bare("daytona");
        r.l.posters.insert("daytonase".into(), tex);
        let view = tests_view(&r);
        let data = r.l.channel_data(&ctx, &view);
        let chosen = &data.row.iter().find(|i| i.0 == 0).expect("the chosen").1;
        assert!(chosen.poster.is_some() && !chosen.stand_in);
    }

    /// The hint bar's words.
    fn bar(r: &mut Rig) -> Vec<String> {
        r.frame(&[], Vec::new());
        let view = tests_view(r);
        r.l.hints(&view).into_iter().map(|h| h.what).collect()
    }

    fn has(bar: &[String], word: &str) -> bool {
        bar.iter().any(|w| w == word)
    }

    #[test]
    fn a_starts_afresh_and_y_continues() {
        // Where the frame the tests use keeps its saves: two games with a
        // place, a third with only another version's.
        let dir = std::env::temp_dir().join(format!("remodel-places-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let save = |set: &str, file: &str, head: &str| {
            std::fs::create_dir_all(dir.join(set)).unwrap();
            std::fs::write(dir.join(set).join(file), head).unwrap();
        };
        save("stcc", "quick.save", "REMODEL-SAVE-4\n");
        save("daytonase", "resume.save", "REMODEL-SAVE-4\n");
        save("vf2", "resume.save", "REMODEL-SAVE-99\nmade-by 9.9.9\n");
        let ids = ["daytona", "daytonase", "hotd", "stcc", "vf2"];
        for view in [ViewMode::Channels, ViewMode::Wall] {
            let mut r = rig(&ids, &[]);
            r.l.set_mode(view);
            r.l.read_places(|set| dir.join(set));
            let go_to = |r: &mut Rig, set: &str| {
                r.l.select_set(set);
                r.frame(&[], Vec::new());
                r.actions.clear();
            };
            // A place to go back to, and A still starts afresh, as with none.
            go_to(&mut r, "stcc");
            assert!(has(&bar(&mut r), "Play") && !has(&bar(&mut r), "Continue"), "{view:?}");
            r.press(1, Nav::Accept);
            assert_eq!(r.played(), [("stcc".to_string(), Start::New)], "{view:?}");
            // The last game played: Y says so, on that game too, and goes there.
            r.cont = continuing("stcc", Start::Slot(0));
            assert!(has(&bar(&mut r), "Continue Sega Touring Car Championship"), "{:?}", bar(&mut r));
            r.actions.clear();
            r.press(1, Nav::Continue);
            assert_eq!(r.played(), [("stcc".to_string(), Start::Slot(0))], "{view:?}");
            // The game's page has its place first.
            go_to(&mut r, "stcc");
            r.press(1, Nav::Saves).press(1, Nav::Accept);
            assert_eq!(r.played(), [("stcc".to_string(), Start::Slot(0))], "{view:?}");
            r.l.page = None;
            go_to(&mut r, "hotd");
            assert!(has(&bar(&mut r), "Play") && bar(&mut r).iter().any(|w| w.starts_with("Continue ")));
            r.press(1, Nav::Accept);
            assert_eq!(r.played(), [("hotd".to_string(), Start::New)], "{view:?}");
            r.cont = None;
            // Another version's place is not this one's.
            go_to(&mut r, "daytona");
            assert!(has(&bar(&mut r), "Play"), "{:?}", bar(&mut r));
            r.press(1, Nav::Accept);
            assert_eq!(r.played(), [("daytona".to_string(), Start::New)], "{view:?}");
            go_to(&mut r, "daytonase");
            assert!(has(&bar(&mut r), "Play"));
            r.press(1, Nav::Accept);
            assert_eq!(r.played(), [("daytonase".to_string(), Start::New)], "{view:?}");

            // One that can't be loaded: A says why, and a second A neither
            // starts over it.
            go_to(&mut r, "vf2");
            let words = bar(&mut r);
            assert!(
                !has(&words, "Play")
                    && !has(&words, "Continue")
                    && words.iter().filter(|w| *w == "Game page").count() == 1
            );
            r.press(1, Nav::Accept);
            assert!(r.l.page.is_some() && r.played().is_empty(), "{view:?}");
            assert!(r.l.panel.painted("Can't load: needs a newer reModel."), "{:?}", r.texts());
            r.press(1, Nav::Accept);
            assert!(r.played().is_empty(), "{view:?}");
            // Starting over is there to be chosen.
            r.l.page = None;
            r.l.open_page(super::super::page::Level::Main);
            r.frame(&[], Vec::new());
            r.l.panel.focus("play");
            r.frame(&[], Vec::new());
            r.press(1, Nav::Accept);
            assert_eq!(r.played(), [("vf2".to_string(), Start::New)], "{view:?}");
            r.actions.clear();
            r.l.page = None;
            // Y does not load it either.
            r.cont = continuing("vf2", Start::Resume);
            assert!(!bar(&mut r).iter().any(|w| w.starts_with("Continue")), "{:?}", bar(&mut r));
            r.press(1, Nav::Continue);
            assert!(r.played().is_empty() && r.l.page.is_some(), "{view:?}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
