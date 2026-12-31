//! Who plays: the one place that answers "which player does this device
//! play, in this game, now?" ([`Players::plays`]; docs/play.md, "Players").
//! One cabinet, split screen, guns, twin sticks and wheels all ask it.
//!
//! * **Just you** (nothing set, the default): the mouse, the keyboard and
//!   every controller are player 1.
//! * **Players set**: up to two on one cabinet, four in split screen, each with
//!   their own devices. A device in none of them does nothing in the game.
//!   It lasts until reModel closes.
//! * **Kept**: the same, saved in `players.txt` for a cabinet kind or for every
//!   game; the narrower wins, and what was set in this run wins over both.
//!
//! Of the devices of one player, sticks, pedals and aim come from the one
//! last used on purpose ([`Players::in_charge`]). Nothing moves a device from
//! one player to another but [`Players::join`], [`Players::take_out`],
//! [`Players::swap`], [`Players::start_again`] and [`Players::keep`].
//!
//! The model is generic over the controller's id (gilrs' `GamepadId` in the
//! player) and takes the time from its caller, so it tests without a device.

pub mod wiring;

use crate::joy::place::Place;
use romset::Cabinet;
use std::time::{Duration, Instant};

/// The most players: the most machines on one screen.
pub const MAX: usize = 4;

/// How long a player's lamp stays lit after one of their devices was used.
pub const LAMP: Duration = Duration::from_millis(250);

/// How far a stick or trigger goes to count as used on purpose: half way.
/// A worn stick drifts to about a quarter.
pub const AXIS: f32 = 0.5;
/// And for how long: a knock or a spike is over sooner.
pub const AXIS_HOLD: Duration = Duration::from_millis(100);
/// How far the mouse travels, in pixels, to count as used on purpose: more
/// than a bump of the desk moves it.
pub const MOUSE_PX: f64 = 40.0;
/// And for how long it has been moving.
pub const MOUSE_HOLD: Duration = Duration::from_millis(100);
/// A mouse still for this long begins its travel anew.
pub const MOUSE_STILL: Duration = Duration::from_millis(250);

/// The longest a note of a new controller stays up: the next waits it out.
const NOTE_GAP: Duration = Duration::from_secs(8);

/// How long both shoulder buttons are held together to join.
pub const SHOULDERS_HOLD: Duration = Duration::from_millis(250);
/// Two controllers reporting one press this close together are one controller
/// seen twice (a Steam Input virtual pad beside the real one).
pub const DOUBLED: Duration = Duration::from_millis(50);

/// A controller as remembered between runs: gilrs' name and UUID, its own
/// serial number if it has one, and where it is plugged in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PadKey {
    pub name: String,
    pub uuid: String,
    pub serial: Option<Place>,
    pub place: Option<Place>,
}

impl PadKey {
    /// A controller of the same model.
    fn like(&self, o: &PadKey) -> bool {
        self.name == o.name && self.uuid == o.uuid
    }
}

/// A device that can be a player's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who<I> {
    /// The mouse and the keyboard, which are one player's.
    Desk,
    /// A gamepad, wheel, stick, pedals: whatever gilrs gives an id.
    Pad(I),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Ident {
    Desk,
    Pad(PadKey),
}

/// One device of a player: what it is, and the one connected now that it is.
#[derive(Clone, Debug)]
struct Alt<I> {
    ident: Ident,
    id: Option<I>,
    /// Controllers of its model seen while its own was here: spares, none of
    /// which takes its place for being one of its model.
    spares: Vec<(I, PadKey)>,
}

impl<I: Copy + PartialEq> Alt<I> {
    fn here(&self) -> bool {
        self.ident == Ident::Desk || self.id.is_some()
    }

    fn is(&self, who: Who<I>) -> bool {
        match who {
            Who::Desk => self.ident == Ident::Desk,
            Who::Pad(id) => self.id == Some(id),
        }
    }
}

/// A player's devices. Each part is needed (a wheel, its pedals); the devices
/// within one part are the same one seen twice, and any of them will do.
#[derive(Clone, Debug)]
struct Player<I> {
    parts: Vec<Vec<Alt<I>>>,
}

impl<I: Copy + PartialEq> Player<I> {
    fn has(&self, who: Who<I>) -> bool {
        self.parts.iter().flatten().any(|a| a.is(who))
    }

    fn whole(&self) -> bool {
        self.parts.iter().all(|p| p.iter().any(Alt::here))
    }
}

type Lineup<I> = [Option<Player<I>>; MAX];

fn none<I>() -> Lineup<I> {
    [None, None, None, None]
}

fn anyone_in<I>(l: &Lineup<I>) -> bool {
    l.iter().any(Option::is_some)
}

/// Which of the connected controllers a lost one can be.
#[derive(Clone, Copy, PartialEq)]
enum Rule {
    /// The one with its serial number.
    Serial,
    /// The one of its model in its place.
    Place,
    /// The one of its model.
    Model,
}

impl Rule {
    fn fits(self, kept: &PadKey, there: &PadKey) -> bool {
        kept.like(there)
            && match self {
                Rule::Serial => kept.serial.is_some() && kept.serial == there.serial,
                // (Two serial numbers that differ are two controllers.)
                Rule::Place => {
                    kept.place.is_some()
                        && kept.place == there.place
                        && (kept.serial.is_none() || there.serial.is_none() || kept.serial == there.serial)
                }
                Rule::Model => kept.serial.is_none() || there.serial.is_none() || kept.serial == there.serial,
            }
    }
}

/// The players of `l` this game takes who have lost a device.
fn lost<I: Copy + PartialEq>(l: Option<&Lineup<I>>, ctx: &Ctx<I>) -> Vec<usize> {
    let Some(l) = l else { return Vec::new() };
    let gone = |p: &usize| l[*p].as_ref().is_some_and(|p| !p.whole());
    (0..ctx.players.min(MAX)).filter(gone).collect()
}

/// A controller connected now.
#[derive(Clone, Debug)]
struct Live<I> {
    id: I,
    key: PadKey,
    /// "Wired", "Wireless · 80%": a line under the name.
    detail: String,
    /// Not a gamepad (a wheel, pedals: `joy`).
    named: bool,
}

/// Who plays, as every row that opens Players says it.
pub fn words(players: usize) -> String {
    match players {
        0 | 1 => "Just you".into(),
        n => format!("{n} players"),
    }
}

/// The kinds of cabinet, as a setup kept for one is called.
pub fn kind_name(kind: Cabinet) -> &'static str {
    match kind {
        Cabinet::Driving => "Driving games",
        Cabinet::Handlebar => "Handlebar games",
        Cabinet::RideOn => "Ride-on games",
        Cabinet::Gun => "Light gun games",
        Cabinet::TwinStick => "Twin stick games",
        Cabinet::StickAndButtons => "Stick games",
        Cabinet::FlightStick => "Flight games",
        Cabinet::Special => "Other games",
    }
}

/// Who plays, for a row with room to say it: `short` where `value` does not
/// fit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub value: String,
    pub short: String,
}

/// A controller that is here, as a page lists it.
#[derive(Clone, Debug)]
pub struct Device<I> {
    pub id: I,
    /// Its name, numbered if another has it too.
    pub name: String,
    pub model: String,
    pub uuid: String,
    pub detail: String,
    pub named: bool,
}

/// What a question is asked about: the game, as it is being played.
#[derive(Clone, Copy, Debug)]
pub struct Ctx<'a, I> {
    pub kind: Cabinet,
    /// How many players it takes: a cabinet's one or two, or the machines on
    /// the screen.
    pub players: usize,
    /// Devices that were set up together in this game's controls (a wheel and
    /// its pedals, two sticks as twin sticks): each list is one player's.
    pub rigs: &'a [Vec<I>],
    /// Gamepads the game's controls name (`joy::Joy::claims`): their sticks are
    /// read by what names them.
    pub claimed: &'a [I],
    /// The players set apply here. Not in a preview or a scripted run: there
    /// everything is player 1.
    pub applies: bool,
}

/// Where a setup is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// The kind of cabinet of the game asked about.
    Kind,
    Every,
}

pub struct Players<I> {
    live: Vec<Live<I>>,
    /// What was set in this run (empty: just you, by choice). None: nothing was.
    session: Option<Lineup<I>>,
    kinds: Vec<(Cabinet, Lineup<I>)>,
    every: Option<Lineup<I>>,
    /// The game started without its one player's device: everything plays.
    anyone: bool,
    /// It was so when the game started, which was said then.
    absent: bool,
    /// While who plays is being set: what was set before, to go back to.
    setting: Option<(Option<Lineup<I>>, bool)>,
    /// When a new controller was last told of: those just after are it too.
    noted: Option<Instant>,
    /// The mouse and keyboard are kept out (`--link-keyboard off`).
    desk_off: bool,
    /// Devices by when they were last used on purpose, the latest last.
    recent: Vec<Who<I>>,
    used: Vec<(Who<I>, Instant)>,
    /// Sticks and triggers that are far enough over: which, since when, and
    /// whether that has counted.
    pushed: Vec<(I, u32, Instant, bool)>,
    /// The mouse's travel: from where and when, and when it last moved.
    travel: Option<((f64, f64), Instant, Instant)>,
    /// The last press to join: by whom, what, when, and whether it put its
    /// controller in.
    last_join: Option<(I, u32, Instant, bool)>,
    /// The controller chosen to rumble when nothing is set, and the very one
    /// chosen in this run.
    rumble: Option<PadKey>,
    rumble_id: Option<I>,
    dirty: bool,
    /// Every controller seen this run, and those just come that nothing has
    /// been said of yet.
    seen: Vec<PadKey>,
    arrived: Vec<I>,
}

impl<I> Default for Players<I> {
    fn default() -> Self {
        Players {
            live: Vec::new(),
            session: None,
            kinds: Vec::new(),
            every: None,
            anyone: false,
            absent: false,
            setting: None,
            noted: None,
            desk_off: false,
            recent: Vec::new(),
            used: Vec::new(),
            pushed: Vec::new(),
            travel: None,
            last_join: None,
            rumble: None,
            rumble_id: None,
            dirty: false,
            seen: Vec::new(),
            arrived: Vec::new(),
        }
    }
}

impl<I: Copy + PartialEq> Players<I> {
    // The controllers that are here.

    /// A controller the model has seen: connected, its name and a line of
    /// detail. One that a player is missing is theirs again.
    pub fn sight(&mut self, id: I, key: PadKey, detail: String, named: bool) {
        self.sight_all(vec![(id, key, detail, named)]);
    }

    /// Several at once (those there at the start): none of them is given a
    /// place until all are known.
    pub fn sight_all(&mut self, pads: Vec<(I, PadKey, String, bool)>) {
        let mut new = false;
        for (id, key, detail, named) in pads {
            match self.live.iter_mut().find(|l| l.id == id) {
                Some(l) => (l.detail, l.named) = (detail, named),
                None => {
                    // (On another port it is the one seen before, unless
                    // that one is still here.)
                    let known = self.seen.iter().any(|k| {
                        let same = k.like(&key) && k.serial == key.serial;
                        same && (k.serial.is_some() || k.place == key.place || !self.live.iter().any(|l| l.key == *k))
                    });
                    if !self.seen.contains(&key) {
                        self.seen.push(key.clone());
                    }
                    if !known {
                        self.arrived.push(id);
                    }
                    self.live.push(Live { id, key, detail, named });
                    new = true;
                }
            }
        }
        if new {
            self.resolve();
            self.note_spares();
        }
    }

    /// The controllers there at the start are no news.
    pub fn settle_arrivals(&mut self) {
        self.arrived.clear();
    }

    pub fn has_arrivals(&self) -> bool {
        !self.arrived.is_empty()
    }

    /// As if the last note had been said `by` ago.
    #[cfg(test)]
    pub fn age_note(&mut self, by: Duration) {
        self.noted = self.noted.and_then(|t| t.checked_sub(by));
    }

    /// Drop the new named devices that `skip` says are told of otherwise (a
    /// wheel not set up yet).
    pub fn pass_over(&mut self, mut skip: impl FnMut(I) -> bool) {
        let live = &self.live;
        self.arrived.retain(|&id| !(live.iter().any(|l| l.id == id && l.named) && skip(id)));
    }

    /// The next new controller, each told of once: never one that is a
    /// player's, set or kept, and never one already unplugged again. Those
    /// that came with it wait until its note has had its time.
    pub fn arrivals(&mut self, now: Instant) -> Vec<Device<I>> {
        let theirs: Vec<I> = self.alts().filter_map(|a| a.id).collect();
        let live = &self.live;
        self.arrived.retain(|id| !theirs.contains(id) && live.iter().any(|l| l.id == *id));
        if self.noted.is_some_and(|t| now.saturating_duration_since(t) < NOTE_GAP) {
            return Vec::new();
        }
        let next = self.connected().into_iter().find(|d| self.arrived.contains(&d.id));
        if let Some(d) = &next {
            self.arrived.retain(|&id| id != d.id);
            self.noted = Some(now);
        }
        next.into_iter().collect()
    }

    /// What a game says of a new controller, if it is worth saying: with one
    /// player and just you it plays, and there is nothing to do.
    pub fn arrival_note(&self, name: &str, ctx: &Ctx<I>) -> Option<String> {
        let what = if self.count_in(ctx) > 0 {
            "It is not playing: pause and choose Players."
        } else if ctx.players > 1 {
            "For a second player, pause and choose Players."
        } else {
            return None;
        };
        Some(format!("New controller: {name}. {what}"))
    }

    pub fn knows(&self, id: I) -> bool {
        self.live.iter().any(|l| l.id == id)
    }

    /// Whether controller `id` is read as a named device now (a game's or a
    /// wheel's), which can change while it is connected.
    pub fn set_named(&mut self, id: I, named: bool) {
        if let Some(l) = self.live.iter_mut().find(|l| l.id == id) {
            l.named = named;
        }
    }

    /// Remember which controllers are spares to a player's own that is here.
    fn note_spares(&mut self) {
        let live: Vec<(I, PadKey)> = self.live.iter().map(|l| (l.id, l.key.clone())).collect();
        for a in self.alts() {
            let Ident::Pad(key) = &a.ident else { continue };
            let Some(own) = a.id else { continue };
            for (id, other) in &live {
                if *id != own && other.like(key) && !a.spares.iter().any(|s| s.0 == *id && s.1 == *other) {
                    a.spares.push((*id, other.clone()));
                }
            }
        }
    }

    /// A controller went away. Its player keeps the place for it, and nothing
    /// that is there already is given it.
    pub fn unplug(&mut self, id: I) {
        self.note_spares();
        self.live.retain(|l| l.id != id);
        self.recent.retain(|w| *w != Who::Pad(id));
        self.pushed.retain(|p| p.0 != id);
        self.used.retain(|u| u.0 != Who::Pad(id));
        for a in self.alts() {
            if a.id == Some(id) {
                a.id = None;
            }
        }
    }

    /// How many gamepads are connected.
    #[cfg(test)]
    pub fn pads(&self) -> usize {
        self.live.iter().filter(|l| !l.named).count()
    }

    fn lineups(&mut self) -> impl Iterator<Item = &mut Lineup<I>> {
        // (And what Back would put back: a controller comes and goes for it too.)
        let back = self.setting.iter_mut().flat_map(|s| s.0.iter_mut());
        let kept = self.kinds.iter_mut().map(|k| &mut k.1).chain(self.every.iter_mut());
        self.session.iter_mut().chain(back).chain(kept)
    }

    fn alts(&mut self) -> impl Iterator<Item = &mut Alt<I>> {
        self.lineups().flat_map(|l| l.iter_mut().flatten()).flat_map(|p| p.parts.iter_mut().flatten())
    }

    /// Give the devices that are waited for to the controllers that are here:
    /// by serial number; else the one in the same place; else the only one of
    /// its model. Each only where there is no doubt, and only when a game
    /// begins or a controller arrives.
    fn resolve(&mut self) {
        let live = std::mem::take(&mut self.live);
        let mut moved = false;
        for l in self.lineups() {
            let mut alts: Vec<&mut Alt<I>> =
                l.iter_mut().flatten().flat_map(|p| p.parts.iter_mut().flatten()).collect();
            for rule in [Rule::Serial, Rule::Place, Rule::Model] {
                for i in 0..alts.len() {
                    let Ident::Pad(key) = alts[i].ident.clone() else { continue };
                    if alts[i].id.is_some() {
                        continue;
                    }
                    // The controllers it could be, and how many others wait for those.
                    let could = |k: &PadKey, d: &Live<I>| rule.fits(k, &d.key);
                    let mut there = live.iter().filter(|d| could(&key, d));
                    let (Some(d), None) = (there.next(), there.next()) else { continue };
                    let wanted = |a: &&&mut Alt<I>| a.id.is_none() && matches!(&a.ident, Ident::Pad(k) if could(k, d));
                    let taken = alts.iter().any(|a| a.id == Some(d.id));
                    // (By its id, or by what tells it apart: gilrs gives
                    // ids again.)
                    let same = |a: Option<Place>, b: Option<Place>| a.is_some() && a == b;
                    let spare = rule == Rule::Model
                        && alts[i]
                            .spares
                            .iter()
                            .any(|(id, k)| *id == d.id || same(k.serial, d.key.serial) || same(k.place, d.key.place));
                    if taken || spare || alts.iter().filter(wanted).count() != 1 {
                        continue;
                    }
                    alts[i].id = Some(d.id);
                    let now =
                        PadKey { serial: d.key.serial.or(key.serial), place: d.key.place.or(key.place), ..key.clone() };
                    moved |= now != key;
                    alts[i].ident = Ident::Pad(now);
                }
            }
        }
        self.live = live;
        self.dirty |= moved && (self.every.is_some() || !self.kinds.is_empty());
    }

    // The question.

    /// What has been set or kept for this game, whether or not it applies.
    fn source(&self, ctx: &Ctx<I>) -> Option<&Lineup<I>> {
        if !ctx.applies {
            return None;
        }
        let kept = || self.kinds.iter().find(|k| k.0 == ctx.kind).map(|k| &k.1).or(self.every.as_ref());
        self.session.as_ref().or_else(kept).filter(|l| anyone_in(l))
    }

    /// The players set for this game: those it takes. None of them: just you.
    fn set_lineup(&self, ctx: &Ctx<I>) -> Option<&Lineup<I>> {
        let n = ctx.players.min(MAX);
        self.source(ctx).filter(|l| !self.anyone && l[..n].iter().any(Option::is_some))
    }

    /// Those in force now.
    fn lineup(&self, ctx: &Ctx<I>) -> Option<&Lineup<I>> {
        self.set_lineup(ctx)
    }

    /// The game is over: what it fell back to ends with it.
    pub fn end_game(&mut self) {
        (self.anyone, self.absent) = (false, false);
    }

    /// Whether players are set here; else it is just you.
    pub fn is_set(&self, ctx: &Ctx<I>) -> bool {
        self.lineup(ctx).is_some()
    }

    /// The player (0 for the first) `who` plays in this game now; None: the
    /// device does nothing in it.
    pub fn plays(&self, who: Who<I>, ctx: &Ctx<I>) -> Option<usize> {
        if who == Who::Desk && self.desk_off {
            return None;
        }
        let Some(l) = self.lineup(ctx) else { return Some(0) };
        let direct = |w: Who<I>| l.iter().position(|p| p.as_ref().is_some_and(|p| p.has(w)));
        let at = direct(who).or_else(|| {
            // Set up together with a device that is in.
            let Who::Pad(id) = who else { return None };
            ctx.rigs.iter().filter(|r| r.contains(&id)).flatten().find_map(|&m| direct(Who::Pad(m)))
        });
        at.filter(|&p| p < ctx.players)
    }

    /// The connected controllers that play player `p`.
    pub fn pads_of(&self, p: usize, ctx: &Ctx<I>) -> Vec<I> {
        let plays = |l: &&Live<I>| self.plays(Who::Pad(l.id), ctx) == Some(p);
        self.live.iter().filter(plays).map(|l| l.id).collect()
    }

    /// A gamepad whose sticks are its own: not a wheel, not named by the game.
    fn ordinary(&self, who: Who<I>, ctx: &Ctx<I>) -> bool {
        match who {
            Who::Desk => true,
            Who::Pad(id) => !ctx.claimed.contains(&id) && self.live.iter().any(|l| l.id == id && !l.named),
        }
    }

    /// The device of player `p` used last on purpose, of those `fits`.
    fn latest(&self, p: usize, ctx: &Ctx<I>, fits: impl Fn(Who<I>) -> bool) -> Option<Who<I>> {
        let of = |w: &&Who<I>| fits(**w) && self.plays(**w, ctx) == Some(p) && self.ordinary(**w, ctx);
        self.recent.iter().rev().find(of).copied()
    }

    /// The controller that player `p`'s sticks, triggers and pedals are read
    /// from: the one used last on purpose, else the only one they have. The
    /// mouse and keyboard never take these.
    pub fn in_charge(&self, p: usize, ctx: &Ctx<I>) -> Option<Who<I>> {
        self.latest(p, ctx, |w| w != Who::Desk).or_else(|| {
            let mut pads = self.pads_of(p, ctx).into_iter().filter(|&id| self.ordinary(Who::Pad(id), ctx));
            match (pads.next(), pads.next()) {
                (Some(id), None) => Some(Who::Pad(id)),
                _ => None,
            }
        })
    }

    /// What aims player `p`'s gun: whichever of the mouse (moved or clicked)
    /// and their controllers was used last; before either, the mouse.
    pub fn aim(&self, p: usize, ctx: &Ctx<I>) -> Option<Who<I>> {
        let desk = (self.plays(Who::Desk, ctx) == Some(p)).then_some(Who::Desk);
        self.latest(p, ctx, |_| true).or(desk).or_else(|| self.in_charge(p, ctx))
    }

    // Use.

    fn take_over(&mut self, who: Who<I>, now: Instant) {
        self.recent.retain(|w| *w != who);
        self.recent.push(who);
        self.light(who, now);
    }

    fn light(&mut self, who: Who<I>, now: Instant) {
        self.used.retain(|u| u.0 != who);
        self.used.push((who, now));
    }

    /// A button or a game's key went down. A controller's takes charge of its
    /// player at once; a key takes nothing from anybody.
    pub fn press(&mut self, who: Who<I>, now: Instant) {
        match who {
            Who::Desk => self.light(who, now),
            Who::Pad(_) => self.take_over(who, now),
        }
    }

    /// A stick or trigger moved. It counts once it has been half way over for
    /// a moment ([`Players::tick`]).
    pub fn axis(&mut self, id: I, axis: u32, value: f32, now: Instant) {
        let at = self.pushed.iter().position(|p| p.0 == id && p.1 == axis);
        match (value.abs() >= AXIS, at) {
            (true, None) => self.pushed.push((id, axis, now, false)),
            (false, Some(i)) => {
                self.pushed.remove(i);
            }
            _ => {}
        }
        if value.abs() >= AXIS {
            self.light(Who::Pad(id), now);
        }
    }

    pub fn tick(&mut self, now: Instant) {
        let mut due = Vec::new();
        for p in &mut self.pushed {
            if !p.3 && now.saturating_duration_since(p.2) >= AXIS_HOLD {
                p.3 = true;
                due.push(p.0);
            }
        }
        due.into_iter().for_each(|id| self.take_over(Who::Pad(id), now));
    }

    /// The pointer moved, to `at` in pixels. A travel long and far enough
    /// puts the mouse in charge. It never changes who plays what.
    pub fn mouse_moved(&mut self, at: (f64, f64), now: Instant) {
        let still = |t: &((f64, f64), Instant, Instant)| now.saturating_duration_since(t.2) > MOUSE_STILL;
        let (from, since, _) = *self.travel.as_ref().filter(|t| !still(t)).unwrap_or(&(at, now, now));
        self.travel = Some((from, since, now));
        let far = (at.0 - from.0).hypot(at.1 - from.1) >= MOUSE_PX;
        if far && now.saturating_duration_since(since) >= MOUSE_HOLD {
            self.take_over(Who::Desk, now);
        }
    }

    pub fn click(&mut self, now: Instant) {
        self.take_over(Who::Desk, now);
    }

    /// Whether one of player `p`'s devices was used lately.
    pub fn lit(&self, p: usize, ctx: &Ctx<I>) -> bool {
        self.used.iter().any(|u| u.1.elapsed() < LAMP && self.plays(u.0, ctx) == Some(p))
    }

    // Setting who plays.

    /// The players as they are here, to change: from now on this run's own.
    fn edit(&mut self, ctx: &Ctx<I>) -> &mut Lineup<I> {
        let now = self.source(ctx).cloned().unwrap_or_else(none);
        self.anyone = false;
        self.session.insert(now)
    }

    fn alt(&self, who: Who<I>) -> Option<Alt<I>> {
        match who {
            Who::Desk => Some(Alt { ident: Ident::Desk, id: None, spares: Vec::new() }),
            Who::Pad(id) => {
                let l = self.live.iter().find(|l| l.id == id)?;
                Some(Alt { ident: Ident::Pad(l.key.clone()), id: Some(id), spares: Vec::new() })
            }
        }
    }

    fn seat_of(&self, who: Who<I>, ctx: &Ctx<I>) -> Option<usize> {
        self.source(ctx)?.iter().position(|p| p.as_ref().is_some_and(|p| p.has(who)))
    }

    /// The player `who` is set as here, if players are set at all.
    pub fn seat(&self, who: Who<I>, ctx: &Ctx<I>) -> Option<usize> {
        self.set_lineup(ctx).and_then(|_| self.plays(who, ctx))
    }

    // The Players page's two steps: setting, and back.

    /// Empty the players and wait for presses. Again, from the start.
    pub fn start_setting(&mut self) {
        if self.setting.is_none() {
            self.setting = Some((self.session.clone(), self.anyone));
        }
        self.start_again();
    }

    pub fn setting(&self) -> bool {
        self.setting.is_some()
    }

    /// Done setting: what is in stays (nobody: just you).
    pub fn end_setting(&mut self) {
        self.setting = None;
    }

    /// Left any way but Done: as it was before. True if it was setting.
    pub fn cancel_setting(&mut self) -> bool {
        let Some((session, anyone)) = self.setting.take() else { return false };
        (self.session, self.anyone) = (session, anyone);
        true
    }

    /// `who` asked to play (both shoulders, Space, a click, a trigger, a wheel
    /// button: `press` says which, so that one controller seen twice is known).
    /// A player who has lost a device is given this one instead; else the
    /// lowest free number. What was set up with it comes along. Returns the
    /// player it is in as now, None if the press changed nothing.
    pub fn join(&mut self, who: Who<I>, press: u32, ctx: &Ctx<I>, now: Instant) -> Option<usize> {
        if !ctx.applies || who == Who::Desk && self.desk_off {
            return None;
        }
        let new = self.alt(who)?;
        // After a fallback the screen shows nobody, and so nobody is in: who
        // joins then finds the players as set, itself among them or not.
        let revived = std::mem::take(&mut self.anyone);
        // The same press from another controller a moment ago.
        let twin = match (who, self.last_join) {
            (Who::Pad(id), Some((other, p, t, fresh)))
                if other != id && p == press && now.saturating_duration_since(t) <= DOUBLED =>
            {
                Some((other, fresh))
            }
            _ => None,
        };
        if let Who::Pad(id) = who {
            self.last_join = Some((id, press, now, false));
        }
        let joined = |me: &mut Self| {
            if let Some(last) = &mut me.last_join {
                last.3 = true;
            }
        };
        let at = self.seat_of(who, ctx).filter(|&p| p < ctx.players);
        if let Some((other, fresh)) = twin {
            let theirs = self.seat_of(Who::Pad(other), ctx);
            match (at, theirs) {
                (None, Some(to)) => {
                    self.edit_remove(who, ctx);
                    self.beside(Who::Pad(other), new, ctx);
                    return Some(to);
                }
                // The one already in pressed second: the newcomer, which that
                // same press has just put in, comes to it.
                (Some(to), from) if fresh && from != Some(to) => {
                    if let Some(moved) = self.alt(Who::Pad(other)) {
                        self.edit_remove(Who::Pad(other), ctx);
                        self.beside(who, moved, ctx);
                        return Some(to);
                    }
                }
                _ => {}
            }
        }
        if at.is_some() {
            return at.filter(|_| revived);
        }
        // What was set up together with it, and is in nobody's.
        let mut members = vec![new];
        if let Who::Pad(id) = who {
            let mates = ctx.rigs.iter().filter(|r| r.contains(&id)).flatten().filter(|&&m| m != id);
            members.extend(
                mates.filter(|&&m| self.seat_of(Who::Pad(m), ctx).is_none()).filter_map(|&m| self.alt(Who::Pad(m))),
            );
        }
        let lost = lost(self.source(ctx), ctx).first().copied();
        let free = || {
            let l = self.source(ctx);
            (0..ctx.players.min(MAX)).find(|&p| l.is_none_or(|l| l[p].is_none()))
        };
        let to = lost.or_else(free)?;
        self.edit_remove(who, ctx);
        let lineup = self.edit(ctx);
        let player = lineup[to].get_or_insert_with(|| Player { parts: Vec::new() });
        player.parts.retain(|p| p.iter().any(Alt::here));
        player.parts.extend(members.into_iter().map(|m| vec![m]));
        self.note_spares();
        joined(self);
        Some(to)
    }

    /// Put `alt` beside `other` in its player's part: the same device twice.
    fn beside(&mut self, other: Who<I>, alt: Alt<I>, ctx: &Ctx<I>) {
        let lineup = self.edit(ctx);
        let part = lineup.iter_mut().flatten().flat_map(|p| &mut p.parts).find(|p| p.iter().any(|a| a.is(other)));
        if let Some(part) = part {
            part.push(alt);
        }
    }

    /// `who` is in nobody's devices any more.
    fn edit_remove(&mut self, who: Who<I>, ctx: &Ctx<I>) {
        if self.seat_of(who, ctx).is_none() {
            return;
        }
        for seat in self.edit(ctx) {
            if let Some(p) = seat {
                p.parts.iter_mut().for_each(|part| part.retain(|a| !a.is(who)));
                p.parts.retain(|part| !part.is_empty());
                if p.parts.is_empty() {
                    *seat = None;
                }
            }
        }
    }

    /// Take player `p` out; the others keep their numbers. With nobody left it
    /// is just you again.
    pub fn take_out(&mut self, p: usize, ctx: &Ctx<I>) {
        if p < MAX && self.source(ctx).is_some_and(|l| l[p].is_some()) {
            self.edit(ctx)[p] = None;
        }
    }

    /// Players `a` and `b` change places (or `a` moves to `b`, which is free).
    /// False if neither is in, or a number is out of this game's.
    pub fn swap(&mut self, a: usize, b: usize, ctx: &Ctx<I>) -> bool {
        let n = ctx.players.min(MAX);
        if a >= n || b >= n || a == b || self.source(ctx).is_none_or(|l| l[a].is_none() && l[b].is_none()) {
            return false;
        }
        self.edit(ctx).swap(a, b);
        true
    }

    /// Nobody is in: joins begin with player 1, and left so, it is just you.
    pub fn start_again(&mut self) {
        self.session = Some(none());
        self.anyone = false;
        self.last_join = None;
    }

    // Kept.

    /// Where the setup in use here is kept, if it is a kept one.
    pub fn kept_as(&self, ctx: &Ctx<I>) -> Option<Scope> {
        if self.session.is_some() || self.lineup(ctx).is_none() {
            return None;
        }
        Some(if self.kinds.iter().any(|k| k.0 == ctx.kind) { Scope::Kind } else { Scope::Every })
    }

    /// Keep the players as they are here, for this kind of game or for every
    /// one; None: not kept (they stay until reModel closes, and what was kept
    /// for this game is dropped).
    pub fn keep(&mut self, to: Option<Scope>, ctx: &Ctx<I>) {
        let now = self.source(ctx).cloned().unwrap_or_else(none);
        let has_kind = self.kinds.iter().any(|k| k.0 == ctx.kind);
        match to {
            Some(scope) => {
                // (The narrower would win over what was just kept.)
                self.kinds.retain(|k| k.0 != ctx.kind);
                match scope {
                    Scope::Kind if anyone_in(&now) => self.kinds.push((ctx.kind, now)),
                    Scope::Kind => {}
                    Scope::Every => self.every = Some(now).filter(anyone_in),
                }
                self.session = None;
            }
            None => {
                if has_kind {
                    self.kinds.retain(|k| k.0 != ctx.kind);
                } else {
                    self.every = None;
                }
                self.session = Some(now);
            }
        }
        self.anyone = false;
        self.dirty = true;
    }

    // What the page lists.

    /// How many players are set here; none: just you.
    pub fn count_in(&self, ctx: &Ctx<I>) -> usize {
        self.set_lineup(ctx).map_or(0, |l| l.iter().take(ctx.players.min(MAX)).flatten().count())
    }

    /// Who plays this game, naming your device where it is just you: the one
    /// you set, else the one last used.
    pub fn summary(&self, ctx: &Ctx<I>) -> Summary {
        let n = self.count_in(ctx);
        let both = |v: String| Summary { short: v.clone(), value: v };
        if n > 1 {
            return both(words(n));
        }
        let pads = self.connected();
        let pad = |id| pads.iter().find(|d| Who::Pad(d.id) == id);
        let set = || (0..ctx.players).find_map(|p| self.describe(p, ctx)).map(|d| d.0);
        // (Touched, not in charge: a key takes nothing over, but is the hand.)
        let touched = self.used.last().map(|u| u.0);
        let (name, device) = match (n, touched) {
            (1, _) => {
                let name = set();
                let device = pads.iter().find(|d| Some(&d.name) == name.as_ref());
                (name, device)
            }
            (_, Some(who @ Who::Pad(_))) => (pad(who).map(|d| d.name.clone()), pad(who)),
            (_, Some(Who::Desk)) => (Some("Mouse and keyboard".into()), None),
            (_, None) => (None, None),
        };
        let Some(name) = name else { return both(words(0)) };
        let kind = match device {
            None if name == "Mouse and keyboard" => "keyboard",
            Some(d) if d.named && ctx.kind == Cabinet::Driving => "wheel",
            _ => "controller",
        };
        // (Said as words in a sentence.)
        let name = if name == "Mouse and keyboard" { "mouse and keyboard".to_string() } else { name };
        Summary { value: format!("{}, {name}", words(0)), short: format!("{}, {kind}", words(0)) }
    }

    /// Something is kept that applies to this game.
    pub fn has_kept(&self, ctx: &Ctx<I>) -> bool {
        self.every.is_some() || self.kinds.iter().any(|k| k.0 == ctx.kind)
    }

    /// A game started now would find none of its players whole, and so every
    /// device would play ([`Players::begin_game`]).
    pub fn would_fall_back(&self, ctx: &Ctx<I>) -> bool {
        let n = ctx.players.min(MAX);
        self.set_lineup(ctx).is_some_and(|l| !l[..n].iter().flatten().any(Player::whole))
    }

    /// The device last used on purpose.
    pub fn last_used(&self) -> Option<Who<I>> {
        self.recent.last().copied()
    }

    /// Whether `who` was used lately.
    pub fn used_lately(&self, who: Who<I>) -> bool {
        self.used.iter().any(|u| u.0 == who && u.1.elapsed() < LAMP)
    }

    /// The controllers that are here, in the order they came.
    pub fn connected(&self) -> Vec<Device<I>> {
        let device = |l: &Live<I>| Device {
            id: l.id,
            name: self.name_of(l),
            model: l.key.name.clone(),
            uuid: l.key.uuid.clone(),
            detail: l.detail.clone(),
            named: l.named,
        };
        self.live.iter().map(device).collect()
    }

    /// Its name; two of one name are "(1)" and "(2)".
    fn name_of(&self, of: &Live<I>) -> String {
        let same: Vec<I> = self.live.iter().filter(|l| l.key.name == of.key.name).map(|l| l.id).collect();
        match same.iter().position(|&id| id == of.id) {
            Some(i) if same.len() > 1 => format!("{} ({})", of.key.name, i + 1),
            _ => of.key.name.clone(),
        }
    }

    // Lost and returned.

    /// The players of this game who have lost a device.
    pub fn missing(&self, ctx: &Ctx<I>) -> Vec<usize> {
        lost(self.set_lineup(ctx), ctx)
    }

    /// The players a running game has lost: none in one that began without
    /// them.
    pub fn lost_now(&self, ctx: &Ctx<I>) -> Vec<usize> {
        if self.absent {
            return Vec::new();
        }
        self.missing(ctx)
    }

    /// Play on without those who are gone. Their places stay theirs; with
    /// nobody left whole, every device plays.
    pub fn play_on(&mut self, ctx: &Ctx<I>) {
        let n = ctx.players.min(MAX);
        if self.set_lineup(ctx).is_some_and(|l| !l[..n].iter().flatten().any(Player::whole)) {
            self.anyone = true;
        }
    }

    /// A game starts. If none of the players set for it has all their devices here,
    /// everything plays this time: returns the first one's device's name.
    pub fn begin_game(&mut self, ctx: &Ctx<I>) -> Option<String> {
        (self.anyone, self.absent) = (false, false);
        self.resolve();
        let n = ctx.players.min(MAX);
        let l = self.set_lineup(ctx)?;
        if l[..n].iter().flatten().any(Player::whole) {
            return None;
        }
        let first = l[..n].iter().flatten().next()?;
        let part = first.parts.iter().find(|p| !p.iter().any(Alt::here))?;
        let name = match &part.first()?.ident {
            Ident::Desk => "Keyboard".to_string(),
            Ident::Pad(key) => key.name.clone(),
        };
        (self.anyone, self.absent) = (true, true);
        Some(name)
    }

    /// What a game starting says of who plays it: nothing while it is just
    /// you, or while a player's device is away (that is said by itself).
    pub fn start_line(&self, ctx: &Ctx<I>) -> Option<String> {
        if self.count_in(ctx) == 0 || self.anyone || !self.missing(ctx).is_empty() {
            return None;
        }
        let player = |p: usize| {
            let name = self.describe(p, ctx)?.0;
            let name = if name == "Mouse and keyboard" { "mouse and keyboard".into() } else { name };
            Some(format!("Player {}: {name}.", p + 1))
        };
        let who: Vec<String> = (0..ctx.players.min(MAX)).filter_map(player).collect();
        let kept = match self.kept_as(ctx) {
            Some(Scope::Kind) => format!(" Kept for {}.", kind_name(ctx.kind).to_lowercase()),
            Some(Scope::Every) => " Kept for every game.".into(),
            None => String::new(),
        };
        Some(format!("{}{kept}", who.join(" ")))
    }

    /// What applies here comes from a kept setup, not from this run.
    pub fn is_from_kept(&self, ctx: &Ctx<I>) -> bool {
        self.session.is_none() && self.has_kept(ctx)
    }

    /// The name and a line of detail of player `p`'s devices: the one that has
    /// gone if one has, else the first, with what came with it.
    pub fn describe(&self, p: usize, ctx: &Ctx<I>) -> Option<(String, String)> {
        let player = self.lineup(ctx)?.get(p)?.as_ref()?;
        let gone = player.parts.iter().find(|part| !part.iter().any(Alt::here));
        let part = gone.or_else(|| player.parts.first())?;
        let alt = part.iter().find(|a| a.here()).or_else(|| part.first())?;
        let name_of = |a: &Alt<I>| match &a.ident {
            Ident::Desk => "Mouse and keyboard".to_string(),
            Ident::Pad(key) => {
                let here = self.live.iter().find(|l| Some(l.id) == a.id);
                here.map_or_else(|| key.name.clone(), |l| self.name_of(l))
            }
        };
        let detail = match &alt.ident {
            Ident::Desk => "One player has both".to_string(),
            Ident::Pad(_) => {
                let here = self.live.iter().find(|l| Some(l.id) == alt.id);
                here.map_or("Not connected".to_string(), |l| l.detail.clone())
            }
        };
        let with: Vec<String> = if gone.is_none() {
            player.parts.iter().skip(1).filter_map(|part| part.first()).map(name_of).collect()
        } else {
            Vec::new()
        };
        let detail = if with.is_empty() { detail } else { format!("With {}", with.join(" and ")) };
        Some((name_of(alt), detail))
    }

    /// The controller of player `p`'s that is here, for its picture.
    pub fn device_of(&self, p: usize, ctx: &Ctx<I>) -> Option<Who<I>> {
        let player = self.lineup(ctx)?.get(p)?.as_ref()?;
        let alt = player.parts.first()?.iter().find(|a| a.here()).or_else(|| player.parts.first()?.first())?;
        match &alt.ident {
            Ident::Desk => Some(Who::Desk),
            Ident::Pad(_) => alt.id.map(Who::Pad),
        }
    }

    /// Let the mouse and keyboard play, or not (`--link-keyboard off`). Not
    /// remembered.
    pub fn set_desk(&mut self, on: bool) {
        self.desk_off = !on;
    }

    pub fn desk_on(&self) -> bool {
        !self.desk_off
    }

    // Rumble.

    /// Choose `id` as the controller that rumbles when nothing is set. It
    /// changes nobody's player. False if it is the one already, or not known.
    pub fn choose_rumble(&mut self, id: I) -> bool {
        if self.rumble_pad() == Some(id) {
            return false;
        }
        let Some(l) = self.live.iter().find(|l| l.id == id) else { return false };
        self.rumble = Some(l.key.clone());
        self.rumble_id = Some(id);
        self.dirty = true;
        true
    }

    /// Rumble follows the controller in use again.
    pub fn clear_rumble(&mut self) {
        self.dirty |= self.rumble.is_some();
        (self.rumble, self.rumble_id) = (None, None);
    }

    pub fn rumble_chosen(&self) -> bool {
        self.rumble.is_some()
    }

    /// The chosen controller, if it is connected: the very one chosen, else
    /// the one where it was, else one of its model.
    pub fn rumble_pad(&self) -> Option<I> {
        let key = self.rumble.as_ref()?;
        let find = |f: &dyn Fn(&Live<I>) -> bool| self.live.iter().find(|l| f(l)).map(|l| l.id);
        find(&|l| Some(l.id) == self.rumble_id && l.key.like(key))
            .or_else(|| find(&|l| l.key == *key))
            .or_else(|| find(&|l| l.key.like(key)))
    }

    /// The controller that gets the game's rumble: with players set, player
    /// 1's own; else the chosen one, else `in_use`.
    pub fn rumble_for(&self, ctx: &Ctx<I>, in_use: Option<I>) -> Option<I> {
        if !self.is_set(ctx) {
            return self.rumble_pad().or(in_use);
        }
        match self.in_charge(0, ctx) {
            Some(Who::Pad(id)) => Some(id),
            _ => self.pads_of(0, ctx).first().copied(),
        }
    }

    // The file.

    /// As kept in `players.txt`: a section for each scope, a line a device
    /// (`also`: the same one seen twice), and the rumble's controller.
    pub fn to_text(&self) -> String {
        let place = |p: Option<Place>| p.map_or("-".to_string(), |p| format!("{p:016x}"));
        let section = |title: String, l: &Lineup<I>| {
            let mut t = format!("[{title}]\n");
            for (n, p) in l.iter().enumerate() {
                for part in p.iter().flat_map(|p| &p.parts) {
                    for (i, a) in part.iter().enumerate() {
                        let also = if i > 0 { "also" } else { "has" };
                        match &a.ident {
                            Ident::Desk => t += &format!("{} {also} desk\n", n + 1),
                            Ident::Pad(k) => {
                                let (serial, port) = (place(k.serial), place(k.place));
                                t += &format!("{} {also} pad {} {serial} {port} {}\n", n + 1, k.uuid, k.name)
                            }
                        }
                    }
                }
            }
            t
        };
        let mut t = String::new();
        if let Some(k) = &self.rumble {
            t += &format!("rumble {} {} {} {}\n", k.uuid, place(k.serial), place(k.place), k.name);
        }
        if let Some(l) = &self.every {
            t += &section("every".to_string(), l);
        }
        for (kind, l) in &self.kinds {
            t += &section(format!("kind {}", kind.slug()), l);
        }
        t
    }

    /// The kept setups as read (nobody connected yet). Lines that mean nothing
    /// are passed over.
    pub fn from_text(text: &str) -> Self {
        let key = |s: &str| {
            let mut w = s.splitn(4, ' ');
            let (uuid, serial, place, name) = (w.next()?, w.next()?, w.next()?, w.next()?);
            let hex = |s| Place::from_str_radix(s, 16).ok();
            Some(PadKey { name: name.to_string(), uuid: uuid.to_string(), serial: hex(serial), place: hex(place) })
        };
        let mut me = Players::default();
        // The section being read: None: none; Some(None): every game.
        let mut at: Option<Option<Cabinet>> = None;
        let mut lineup: Lineup<I> = none();
        let close = |me: &mut Self, at: Option<Option<Cabinet>>, l: &mut Lineup<I>| {
            let l = std::mem::replace(l, none());
            match at {
                Some(None) if anyone_in(&l) => me.every = Some(l),
                Some(Some(kind)) if anyone_in(&l) => me.kinds.push((kind, l)),
                _ => {}
            }
        };
        for line in text.lines() {
            if let Some(title) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                close(&mut me, at, &mut lineup);
                at = match title.strip_prefix("kind ") {
                    Some(k) => Cabinet::ALL.into_iter().find(|c| c.slug() == k).map(Some),
                    None => (title == "every").then_some(None),
                };
                continue;
            }
            if let Some(rest) = line.strip_prefix("rumble ") {
                me.rumble = key(rest);
                continue;
            }
            let mut w = line.splitn(3, ' ');
            let (Some(n), Some(how), Some(what)) = (w.next(), w.next(), w.next()) else { continue };
            let Some(n) = n.parse::<usize>().ok().filter(|n| (1..=MAX).contains(n)) else { continue };
            let ident = match what.strip_prefix("pad ") {
                Some(rest) => key(rest).map(Ident::Pad),
                None => (what == "desk").then_some(Ident::Desk),
            };
            let Some(ident) = ident else { continue };
            let player = lineup[n - 1].get_or_insert_with(|| Player { parts: Vec::new() });
            let alt = Alt { ident, id: None, spares: Vec::new() };
            match player.parts.last_mut().filter(|_| how == "also") {
                Some(part) => part.push(alt),
                None => player.parts.push(vec![alt]),
            }
        }
        close(&mut me, at, &mut lineup);
        me
    }

    /// Changed since last asked (to be saved).
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }
}

/// What a press to join was ([`Players::join`]'s `press`).
pub mod presses {
    pub const SHOULDERS: u32 = 1;
    pub const SPACE: u32 = 2;
    pub const START: u32 = 4;
    pub const CLICK: u32 = 3;
    /// Any one button (a wheel's, a gun's trigger): this plus its number.
    pub const BUTTON: u32 = 16;
}

/// Watches gamepads for the gestures that are held to join: both shoulder
/// buttons together, or (a gun) Start.
pub struct Shoulders<I> {
    held: Vec<(I, Held)>,
}

#[derive(Clone, Copy, Default)]
struct Held {
    shoulders: [bool; 2],
    start: bool,
    /// Since when a gesture has been held, and whether that has been told.
    since: Option<Instant>,
    told: bool,
}

impl<I> Default for Shoulders<I> {
    fn default() -> Self {
        Shoulders { held: Vec::new() }
    }
}

impl<I: Copy + PartialEq> Shoulders<I> {
    /// Pad `id` is gone.
    pub fn forget(&mut self, id: I) {
        self.held.retain(|h| h.0 != id);
    }

    pub fn clear(&mut self) {
        self.held.clear();
    }

    /// A shoulder button (`right`: which) of pad `id` went down or up.
    pub fn button(&mut self, id: I, right: bool, down: bool, now: Instant) {
        self.set(id, now, |h| h.shoulders[usize::from(right)] = down);
    }

    /// A gun's Start went down or up.
    pub fn start(&mut self, id: I, down: bool, now: Instant) {
        self.set(id, now, |h| h.start = down);
    }

    fn set(&mut self, id: I, now: Instant, change: impl FnOnce(&mut Held)) {
        let i = match self.held.iter().position(|h| h.0 == id) {
            Some(i) => i,
            None => {
                self.held.push((id, Held::default()));
                self.held.len() - 1
            }
        };
        let h = &mut self.held[i].1;
        change(h);
        if h.start || h.shoulders == [true; 2] {
            h.since.get_or_insert(now);
        } else {
            (h.since, h.told) = (None, false);
        }
    }

    /// The pads that have now held a gesture long enough, each told once, with
    /// when that was and which press it is ([`presses`]).
    pub fn due(&mut self, now: Instant) -> Vec<(I, Instant, u32)> {
        let mut due = Vec::new();
        for (id, h) in &mut self.held {
            if let Some(at) = h.since.map(|t| t + SHOULDERS_HOLD).filter(|&at| !h.told && now >= at) {
                h.told = true;
                let press = if h.shoulders == [true; 2] { presses::SHOULDERS } else { presses::START };
                due.push((*id, at, press));
            }
        }
        due.sort_by_key(|d| d.1);
        due
    }
}

impl<I: Copy + PartialEq> Players<I> {
    /// As [`Players::load`], from `path`.
    fn load_from(path: &std::path::Path) -> Self {
        std::fs::read_to_string(path).map(|t| Self::from_text(&t)).unwrap_or_default()
    }

    /// Write what has changed to `path`.
    fn save_to(&mut self, path: &std::path::Path) {
        if self.take_dirty() {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Err(e) = write_whole(path, &self.to_text()) {
                eprintln!("players       could not save {}: {e}", path.display());
            }
        }
    }
}

impl Players<gilrs::GamepadId> {
    fn file() -> std::path::PathBuf {
        crate::settings::data_dir().join("players.txt")
    }

    pub fn load() -> Self {
        Self::load_from(&Self::file())
    }

    pub fn save(&mut self) {
        self.save_to(&Self::file());
    }
}

/// Write `text` to `path` all or nothing: to a file beside it, then moved over.
fn write_whole(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    let beside = path.with_extension("tmp");
    std::fs::write(&beside, text)?;
    std::fs::rename(&beside, path)
}

/// A gamepad's UUID as lower-case hex (what saved device keys hold).
pub fn uuid_hex(p: &gilrs::Gamepad) -> String {
    p.uuid().iter().map(|b| format!("{b:02x}")).collect()
}

/// A gamepad's key: gilrs' name and UUID, its serial number, and where it is.
pub fn pad_key(p: &gilrs::Gamepad) -> PadKey {
    let (serial, place) = crate::joy::place::serial_and_port(p);
    PadKey { name: p.name().to_string(), uuid: uuid_hex(p), serial, place }
}

/// A line of detail under a gamepad's name: how it is connected, and its charge.
pub fn pad_detail(p: &gilrs::Gamepad) -> String {
    use gilrs::PowerInfo;
    match p.power_info() {
        PowerInfo::Wired => "Wired".to_string(),
        PowerInfo::Discharging(pc) | PowerInfo::Charging(pc) => format!("Wireless · {pc}%"),
        PowerInfo::Charged => "Wireless · charged".to_string(),
        PowerInfo::Unknown => "Gamepad".to_string(),
    }
}

#[cfg(test)]
mod tests;
