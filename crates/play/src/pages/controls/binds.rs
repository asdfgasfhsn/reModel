//! The binding rows: each of the game's inputs, by its own name, and what a
//! device, the pad or the keyboard has for it.

use super::{save, toast, Controls, Listen, Outcome, View};
use crate::controls::PadStyle;
use crate::joy::{Cell, ClassSel, Joy, RoleRef, Scope, Target, Token};
use crate::kit::spec::{Control, Ends, Entry, Group, Listening, Row};
use romset::bindings::profile::{Side, Source};
use romset::bindings::{Accepts, Axis, Capture as Pressed, Input, Slot, Value, PLAYER_2, RESERVED_KEYS};
use romset::controls::RoleKind as K;
use romset::{Bindings, Cabinet, PadAxis, PadButton};

/// Rows in a group (`kit::limits`).
const GROUP: usize = crate::kit::limits::GROUP_ROWS;

/// The first sub-tab, by the game's kind of cabinet.
pub fn tab_name(kind: Option<Cabinet>) -> &'static str {
    match kind {
        Some(Cabinet::Driving) => "Wheel and pedals",
        Some(Cabinet::Handlebar) => "Handlebar",
        Some(Cabinet::RideOn) => "Board and skis",
        Some(Cabinet::Gun) => "Light guns",
        Some(Cabinet::TwinStick) => "Twin sticks",
        Some(Cabinet::StickAndButtons) => "Arcade sticks",
        Some(Cabinet::FlightStick) => "Flight stick",
        Some(Cabinet::Special) | None => "Other devices",
    }
}

/// The games something set for a kind is for.
pub fn games(kind: Option<Cabinet>) -> &'static str {
    match kind {
        Some(Cabinet::Driving) => "driving games",
        Some(Cabinet::Handlebar) => "handlebar games",
        Some(Cabinet::RideOn) => "ride-on games",
        Some(Cabinet::Gun) => "gun games",
        Some(Cabinet::TwinStick) => "twin stick games",
        Some(Cabinet::StickAndButtons) => "stick and button games",
        Some(Cabinet::FlightStick) => "flight games",
        Some(Cabinet::Special) | None => "games like this",
    }
}

/// Where a kind of cabinet is set, on one game's sheet.
pub fn kind_line(kind: Option<Cabinet>) -> String {
    let every = games(kind).strip_suffix('s').unwrap_or_default();
    match kind {
        Some(Cabinet::Special) => "For games like this: Settings > Controls".into(),
        Some(_) => format!("For every {every}: Settings > Controls"),
        None => "Only for this game.".into(),
    }
}

/// The group of what no cabinet's kind has.
const ONLY_HERE: &str = "Only in this game";

/// The group of what fires and reloads the gun a pad aims.
const PAD_GUN: &str = "The gun the pad aims";

/// The id of a tab's Reset row.
const RESET: &str = "reset-bindings";

/// The bindings of a tab, in words.
fn what(class: ClassSel, kind: Option<Cabinet>) -> &'static str {
    match (class, kind) {
        (ClassSel::Pad, _) => "pad bindings",
        (ClassSel::Keyboard, _) => "key bindings",
        (_, Some(Cabinet::Driving)) => "wheel and pedal bindings",
        (_, Some(Cabinet::Handlebar)) => "handlebar bindings",
        (_, Some(Cabinet::RideOn)) => "board and ski bindings",
        (_, Some(Cabinet::Gun)) => "light gun bindings",
        (_, Some(Cabinet::TwinStick)) => "twin stick bindings",
        (_, Some(Cabinet::StickAndButtons)) => "arcade stick bindings",
        (_, Some(Cabinet::FlightStick)) => "flight stick bindings",
        (_, Some(Cabinet::Special) | None) => "device bindings",
    }
}

/// Who a tab's Reset is for: "all driving games".
fn whose(kind: Option<Cabinet>) -> String {
    if kind.is_some() {
        format!("all {}", games(kind))
    } else {
        "this game".into()
    }
}

/// What a row sets.
#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    /// An input, or one end of it (its keys).
    Role(RoleRef, Side),
    /// A slot no cabinet names: a gun's reload, the pad's crosshair.
    Slot(Slot),
}

/// A row's options (Y or O), in the order shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opt {
    Flip,
    Add,
    Clear,
    Default,
    /// No device does this, and none is missed.
    Without,
}

impl Opt {
    fn label(self) -> &'static str {
        match self {
            Opt::Flip => "Flip the direction",
            Opt::Add => "Add another",
            Opt::Clear => "Clear",
            Opt::Default => "Back to default",
            Opt::Without => "No device for this",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Bind {
    pub id: String,
    pub name: String,
    pub class: ClassSel,
    pub analog: bool,
    two_way: bool,
    at: At,
    group: String,
    /// The profile of the game's kind has it.
    shared: bool,
    cell: Cell,
    /// In this class the game says something of its own, or its kind does.
    mine: bool,
    kinds: bool,
    /// The game the page is over: whatever is set here is its alone.
    here: Option<String>,
    /// The keys and pad buttons it shares with others: "Also Hold".
    also: Option<String>,
}

fn prefix(class: ClassSel) -> &'static str {
    match class {
        ClassSel::Named => "device.",
        ClassSel::Pad => "pad.",
        ClassSel::Keyboard => "key.",
    }
}

/// Whether `id` is a binding row's of this class.
pub fn is(id: &str, class: ClassSel) -> bool {
    id.starts_with(prefix(class))
}

fn group(role: RoleRef, two: bool) -> String {
    let Some((player, kind)) = role.role() else { return ONLY_HERE.into() };
    let whose = |what: &str| {
        if two {
            format!("Player {player} {what}")
        } else {
            format!("{}{}", what[..1].to_uppercase(), &what[1..])
        }
    };
    match kind {
        K::Steer | K::Gas | K::Brake | K::ShiftUp | K::ShiftDown => "Driving".into(),
        K::Gear(_) | K::Neutral => "Gear lever".into(),
        K::NextView | K::View(_) => "Views".into(),
        K::Lever(_) | K::StickX | K::StickY | K::Action(_) => whose("stick"),
        K::Button(_) => whose("buttons"),
        K::LeftLever(_) | K::LeftButton(_) => "Left stick".into(),
        K::RightLever(_) | K::RightButton(_) => "Right stick".into(),
        K::Trigger => whose("gun"),
        K::Coin | K::Start | K::Service | K::Test => "Cabinet".into(),
        K::Aim | K::Axis(_) | K::Roll | K::Pitch => ONLY_HERE.into(),
    }
}

/// The game's slot of a role, or of one end of it.
fn slot(b: &Bindings, role: RoleRef, side: Side) -> Option<Slot> {
    Some(match (Joy::slot(b, role)?, side) {
        (Slot::Axis(i), Side::Neg) => Slot::Neg(i),
        (Slot::Axis(i), Side::Pos) => Slot::Pos(i),
        (s, _) => s,
    })
}

/// An input's name: the game's own, but where that is only its number or
/// axis ("Coin2", "Stickx") what every game calls it.
fn name(role: RoleRef, game: Option<String>, label: &str) -> String {
    let plain = matches!(role.role(), Some((_, K::Coin | K::Start | K::Service | K::Test | K::StickX | K::StickY)));
    // (The group's heading says whose it is.)
    match game {
        Some(l) if !plain => l.trim_end_matches(PLAYER_2).to_string(),
        // With no game: what every driving game calls it.
        None if matches!(role.role(), Some((_, K::Steer))) => "Wheel".into(),
        _ => label.trim_start_matches("Player 2: ").to_string(),
    }
}

/// One end of an analog on the keyboard: "Wheel left", "Gas".
fn end(role: RoleRef, side: Side, two_way: bool, name: &str, label: String) -> String {
    let way = match (role.role().map(|r| r.1), side) {
        (Some(K::Steer), Side::Neg) => "left",
        (Some(K::Steer), Side::Pos) => "right",
        (Some(K::StickX), Side::Neg) => return "Stick left".into(),
        (Some(K::StickX), Side::Pos) => return "Stick right".into(),
        (Some(K::StickY), Side::Neg) => return "Stick up".into(),
        (Some(K::StickY), Side::Pos) => return "Stick down".into(),
        (_, Side::Pos) if !two_way => return name.into(),
        _ => return label,
    };
    format!("{name} {way}")
}

/// "RT, left stick": a pad's cell in the words of the pad in use.
fn pad_text(cell: &Cell, style: PadStyle) -> String {
    let word = |t: &String| match (Input::parse(t), Axis::parse(t)) {
        (Some(Input::Pad(p)), _) => style.name(p).to_string(),
        (_, Some(a)) if a.invert => format!("{} (inverted)", style.axis_name(a.axis)),
        (_, Some(a)) => style.axis_name(a.axis).to_string(),
        _ => t.clone(),
    };
    cell.tokens.iter().map(word).collect::<Vec<_>>().join(", ")
}

/// Every row of a class, in the order shown.
pub fn rows(v: &View, class: ClassSel) -> Vec<Bind> {
    let b = &*v.b;
    let all = v.joy.bindings(b);
    let two = all.iter().any(|r| r.in_game && r.role.role().is_some_and(|r| r.0 == 2));
    let mut out: Vec<Bind> = Vec::new();
    // With no game only what every game of the kind has.
    let known = |role: RoleRef| v.game.is_some() || role.role().is_some();
    let bind = |role: RoleRef, side: Side, analog, name: String, cell: Cell| Bind {
        id: format!("{}{}", prefix(class), slot(b, role, side).map_or(String::new(), |s| b.slot_name(s))),
        name,
        class,
        analog,
        two_way: Joy::two_way(b, role),
        at: At::Role(role, side),
        group: group(role, two),
        shared: v.joy.shared(b, role),
        cell,
        mine: slot(b, role, side).is_some_and(|s| Joy::own_of(class, b, s)),
        kinds: v.joy.kind_has(class, b, role, side),
        here: v.game.map(str::to_string),
        also: None,
    };
    if class == ClassSel::Keyboard {
        for k in v.joy.keys(b).into_iter().filter(|k| known(k.role)) {
            let two = Joy::two_way(b, k.role);
            // (A pedal's other end is no press; only what is set there shows.)
            if k.side == Side::Neg && !two && k.cell.tokens.is_empty() {
                continue;
            }
            let row = all.iter().find(|r| r.role == k.role);
            let game = row.and_then(|r| r.game_label.clone()).filter(|_| v.game.is_some());
            let name = name(k.role, game, row.map_or("", |r| &r.label));
            let name = if k.side == Side::Button { name } else { end(k.role, k.side, two, &name, k.label) };
            out.push(bind(k.role, k.side, false, name, k.cell));
        }
    } else {
        for r in all.into_iter().filter(|r| r.in_game && known(r.role)) {
            let name = name(r.role, r.game_label.filter(|_| v.game.is_some()), &r.label);
            let cell = match class {
                ClassSel::Named => r.named,
                _ => Cell { text: pad_text(&r.pad, v.pad.style), ..r.pad },
            };
            out.push(bind(r.role, Side::Button, r.analog, name, cell));
        }
    }
    // (Both of a pad's sticks aim a Model 3 gun, as they do a Model 2 one.)
    if class == ClassSel::Pad && b.controls().aims_dials() {
        out.retain(|r| !matches!(r.at, At::Role(role, _) if role.role().is_some_and(|r| r.1 == K::Aim)));
    }
    // The pad aims a gun with its sticks, whichever player's it is, and fires
    // and reloads it with its own two inputs. A player's trigger with no pad
    // button besides would read as if the pad did not fire.
    let guns = b.controls().guns;
    let aims = class == ClassSel::Pad && !guns.is_empty() && !b.controls().gun_has_stick(0);
    let fires = |s: Slot| match s {
        Slot::Reload(_) => true,
        Slot::Button(i) => {
            let n = b.controls().buttons[i].name;
            guns.iter().any(|g| g.trigger == n || g.reload == romset::Reload::Button(n))
        }
        _ => false,
    };
    if aims && v.game.is_some() {
        out.retain(|r| !r.cell.tokens.is_empty() || !r.slot(b).is_some_and(fires));
    }
    // A gun's reload and the pad's crosshair.
    for (slot, value) in b.slots().iter().filter(|_| class != ClassSel::Named && v.game.is_some()) {
        let own = b.accepts(*slot) == Accepts::Pad;
        if !(own && aims || matches!(slot, Slot::Reload(_))) {
            continue;
        }
        let key = class == ClassSel::Keyboard;
        let mine: Vec<&Input> = value.inputs().iter().filter(|i| matches!(i, Input::Key(_)) == key).collect();
        let mut cell = Cell {
            tokens: mine.iter().map(|i| i.token()).collect(),
            text: mine.iter().map(|i| i.text()).collect::<Vec<_>>().join(", "),
            from: b.source(*slot),
            connected: true,
        };
        if !key {
            cell.text = pad_text(&cell, v.pad.style);
        }
        if aims && !own && cell.tokens.is_empty() {
            continue;
        }
        let name = match slot {
            Slot::PadFire => b.controls().button(guns[0].trigger).map_or("Trigger".into(), |t| t.label()),
            Slot::PadReload => guns[0].reload_label(b.controls()),
            s => b.label(*s),
        };
        out.push(Bind {
            id: format!("{}{}", prefix(class), b.slot_name(*slot)),
            name,
            class,
            analog: false,
            two_way: false,
            at: At::Slot(*slot),
            group: if own { PAD_GUN } else { "Reload" }.into(),
            shared: false,
            cell,
            mine: Joy::own_of(class, b, *slot),
            kinds: false,
            here: v.game.map(str::to_string),
            also: None,
        });
    }
    // By how often they are used: what plays the game, then the cabinet's.
    out.sort_by_key(|r| {
        let role = if let At::Role(r, _) = r.at { r.role().map(|r| r.1) } else { None };
        match role {
            _ if r.group == PAD_GUN => 0,
            Some(K::Start) => 3,
            Some(K::Coin) => 4,
            Some(K::Service | K::Test) => 5,
            _ if r.group == ONLY_HERE => 2,
            _ => 1,
        }
    });
    // Two rows of a group never read the same.
    for i in 0..out.len() {
        let same = |o: &Bind| o.group == out[i].group && o.name == out[i].name;
        if out[i].second() && out.iter().filter(|o| same(o)).count() > 1 {
            out[i].name = out[i].said();
        }
    }
    if class != ClassSel::Named {
        let shared = b.conflicts();
        for r in &mut out {
            let Some(slot) = r.slot(b) else { continue };
            let with = shared.iter().filter(|c| c.slots.contains(&slot) && r.cell.tokens.contains(&c.input.token()));
            let mut names: Vec<String> = Vec::new();
            for s in with.flat_map(|c| &c.slots).filter(|s| **s != slot) {
                if !names.contains(&b.label(*s)) {
                    names.push(b.label(*s));
                }
            }
            r.also = (!names.is_empty()).then(|| format!("Also {}: both get it.", names.join(", ")));
        }
    }
    out
}

impl Bind {
    /// The game's own slot.
    fn slot(&self, b: &Bindings) -> Option<Slot> {
        match self.at {
            At::Slot(s) => Some(s),
            At::Role(r, side) => slot(b, r, side),
        }
    }

    /// It was changed, for this game or its kind, and can go back. (A device's
    /// binding for the kind is no change: there is nothing under it.)
    pub fn changed(&self) -> bool {
        self.mine || self.kinds && self.class != ClassSel::Named
    }

    /// The line is the game's own.
    pub fn mine(&self) -> bool {
        self.mine
    }

    /// Give the game reModel's default here as its own line, where the kind
    /// of cabinet says otherwise: the kind's line stays.
    pub fn take_default(&self, v: &mut View) {
        if let Some(s) = self.slot(v.b) {
            let plain = Bindings::defaults(v.b.controls());
            v.joy.own_default(self.class, s, v.b, &plain);
        }
    }

    /// Where: "Driving games".
    pub fn where_set(&self, kind: Option<Cabinet>) -> String {
        if self.mine {
            return "this game's own binding".into();
        }
        format!("the binding for {}", games(kind))
    }

    /// Another row has one of its inputs too.
    pub fn shares(&self) -> bool {
        self.also.is_some()
    }

    /// Player 2's.
    fn second(&self) -> bool {
        matches!(self.at, At::Role(r, _) if r.role().is_some_and(|r| r.0 == 2))
    }

    /// Its name away from its group's heading: "Punch (player 2)".
    pub fn said(&self) -> String {
        if self.second() && !self.name.ends_with(PLAYER_2) {
            format!("{}{PLAYER_2}", self.name)
        } else {
            self.name.clone()
        }
    }

    pub fn group(&self) -> &str {
        &self.group
    }

    pub fn tokens(&self) -> &[String] {
        &self.cell.tokens
    }

    /// The input it is, if a cabinet's kind has it.
    pub fn kind(&self) -> Option<K> {
        if let At::Role(r, _) = self.at {
            r.role().map(|r| r.1)
        } else {
            None
        }
    }

    /// One of a gear lever's.
    pub fn is_gear(&self) -> bool {
        matches!(self.at, At::Role(RoleRef::Role(K::Gear(_) | K::Neutral), _))
    }

    /// Where a change goes. Over a game: that game alone. Else every game of
    /// the kind, unless the kind has no such input.
    pub fn target(&self) -> Option<Target> {
        let At::Role(role, _) = self.at else { return None };
        // (The game's line hides the kind's, for keys and pad buttons alike.)
        let kinds = self.shared && self.here.is_none() && self.cell.from != Source::Game;
        let scope = if kinds { Scope::Kind } else { Scope::Game };
        Some(Target { role, scope })
    }

    /// A wheel or pedal nothing was said of yet.
    pub fn missing(&self) -> bool {
        let drives = matches!(self.at, At::Role(RoleRef::Role(K::Steer | K::Gas | K::Brake), _));
        self.class == ClassSel::Named && drives && self.cell.tokens.is_empty() && self.cell.from == Source::Manifest
    }

    pub fn options(&self) -> Vec<Opt> {
        let set = !self.cell.tokens.is_empty();
        // A pad's stick is one: another would take its place.
        let add = set && !(self.analog && self.class == ClassSel::Pad);
        let flip = set && self.analog && self.two_way;
        let default = self.changed();
        let without = self.missing();
        let all =
            [(Opt::Flip, flip), (Opt::Add, add), (Opt::Clear, set), (Opt::Default, default), (Opt::Without, without)];
        all.into_iter().filter(|o| o.1).map(|o| o.0).collect()
    }

    /// Do an option, all but [`Opt::Add`].
    pub fn act(&self, o: Opt, v: &mut View) {
        // Over a game, putting back what the kind set gives this game the
        // default as its own: the other games of the kind use the kind's line.
        if o == Opt::Default && self.here.is_some() && !self.mine {
            return self.take_default(v);
        }
        match (self.at, self.target()) {
            (At::Slot(s), _) => match o {
                Opt::Default => v.joy.reset_slot(self.class, s, v.b),
                Opt::Clear => self.keep(s, Vec::new(), v.b),
                Opt::Flip | Opt::Add | Opt::Without => {}
            },
            (At::Role(_, side), Some(at)) => match o {
                Opt::Flip => v.joy.flip(&at, self.class, v.b),
                Opt::Add => {}
                Opt::Clear if self.class == ClassSel::Keyboard => {
                    // (Refused only where there is no such input: no row either.)
                    let _ = v.joy.set_keys(&at, side, Some(Vec::new()), v.b);
                }
                Opt::Default if self.class == ClassSel::Keyboard => {
                    let _ = v.joy.set_keys(&at, side, None, v.b);
                }
                Opt::Clear | Opt::Without => v.joy.clear(&at, self.class, v.b),
                Opt::Default => v.joy.inherit(&at, self.class, v.b),
            },
            _ => {}
        }
    }

    /// Put `mine` in a slot in place of its keys (or its pad buttons).
    fn keep(&self, s: Slot, mine: Vec<Input>, b: &mut Bindings) {
        let key = self.class == ClassSel::Keyboard;
        let now = b.get(s).map(|v| v.inputs().to_vec()).unwrap_or_default();
        let rest: Vec<Input> = now.into_iter().filter(|i| matches!(i, Input::Key(_)) != key).collect();
        // Keys first, as everywhere.
        let all = if key { [mine, rest].concat() } else { [rest, mine].concat() };
        b.set(s, Value::Inputs(all));
    }

    /// Set the row to a key or a pad's input; false: it is no answer.
    pub fn put(&self, c: &Pressed, add: bool, v: &mut View) -> Result<bool, String> {
        if let Pressed::Key(k) = c {
            if RESERVED_KEYS.contains(&k.as_str()) {
                return Err(format!("reModel uses {} itself: pick another", Input::Key(k.clone()).text()));
            }
        }
        let trigger = |b: &PadButton| match b {
            PadButton::LeftTrigger => Some(PadAxis::LeftTrigger),
            PadButton::RightTrigger => Some(PadAxis::RightTrigger),
            _ => None,
        };
        let input = match c {
            Pressed::Key(k) => Input::Key(k.clone()),
            Pressed::Axis(axis, negative) if self.analog => {
                return self.put_axis(Axis { axis: *axis, invert: *negative }, v);
            }
            Pressed::Button(b) if self.analog => match trigger(b) {
                Some(axis) => return self.put_axis(Axis { axis, invert: false }, v),
                None => return Err("this one takes a stick or a trigger".into()),
            },
            Pressed::Button(b) => Input::Pad(*b),
            Pressed::Axis(a, negative) => match (PadButton::stick_dir(*a, *negative), self.slot(v.b)) {
                (Some(b), Some(s)) if v.b.accepts(s) == Accepts::Inputs => Input::Pad(b),
                _ => return Ok(false),
            },
        };
        let had = self.cell.tokens.iter().filter_map(|t| Input::parse(t)).filter(|i| add && *i != input);
        let all: Vec<Input> = had.chain([input.clone()]).collect();
        match (self.at, self.target()) {
            (At::Slot(s), _) => self.keep(s, all, v.b),
            (At::Role(_, side), Some(at)) if self.class == ClassSel::Keyboard => {
                let keys = all.into_iter().filter_map(|i| if let Input::Key(k) = i { Some(k) } else { None });
                v.joy.set_keys(&at, side, Some(keys.collect()), v.b).map_err(|e| e.to_string())?;
            }
            (_, Some(at)) => self.bind(&at, Token::Input(input), add, v)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn put_axis(&self, a: Axis, v: &mut View) -> Result<bool, String> {
        let Some(at) = self.target() else { return Ok(false) };
        self.bind(&at, Token::PadAxis(a), false, v)?;
        Ok(true)
    }

    fn bind(&self, at: &Target, token: Token, add: bool, v: &mut View) -> Result<(), String> {
        use crate::joy::{How, Refused};
        v.joy.bind(at, token, How { take: false, add }, v.b).map_err(|e| match e {
            Refused::No(e) => e.to_string(),
            Refused::Conflict { text, .. } => text,
        })
    }

    /// "Z is also Hold": what else has the input just set.
    pub fn also(&self, c: &Pressed, b: &Bindings) -> Option<String> {
        let input = match c {
            Pressed::Key(k) => Input::Key(k.clone()),
            Pressed::Button(p) => Input::Pad(*p),
            Pressed::Axis(..) => return None,
        };
        let slot = self.slot(b)?;
        let c = b.conflicts_of(slot).into_iter().find(|c| c.input == input)?;
        let with: Vec<String> = c.slots.iter().filter(|s| **s != slot).map(|s| b.label(*s)).collect();
        (!with.is_empty()).then(|| format!("{} is also {}", input.text(), with.join(", ")))
    }

    fn listening(&self, l: &Listen, kind: Option<Cabinet>) -> Listening {
        let car = kind == Some(Cabinet::Driving);
        let prompt = match (self.class, l.let_go, l.again) {
            (ClassSel::Keyboard, ..) => "Press a key…",
            (ClassSel::Pad, ..) if self.analog && self.two_way => "Push the stick right or down…",
            (ClassSel::Pad, ..) if self.analog => "Pull a trigger…",
            (ClassSel::Pad, ..) => "Press a button…",
            (_, _, true) => "Once more, and let go…",
            (_, true, _) => "Now let go…",
            _ => match self.at {
                At::Role(RoleRef::Role(K::Steer), _) if car => "Turn the wheel right…",
                _ if self.analog && self.two_way => "Push it right or down…",
                _ if self.analog && car => "Press the pedal fully…",
                _ if self.analog => "Move it fully…",
                _ => "Press the button…",
            },
        };
        let ends_with = match self.class {
            ClassSel::Keyboard => Ends::AnyKey,
            ClassSel::Pad => Ends::ButtonOrStick,
            ClassSel::Named if self.analog && !self.two_way => Ends::PedalOrButton,
            ClassSel::Named => Ends::AnyInput,
        };
        Listening { prompt: prompt.into(), ends_with, hold_back: self.class != ClassSel::Keyboard }
    }

    fn show(&self, listen: Option<&Listen>, kind: Option<Cabinet>, pointing: bool) -> Row {
        let listening = listen.filter(|l| l.row.id == self.id).map(|l| self.listening(l, kind));
        let input = if self.cell.tokens.is_empty() {
            if self.class == ClassSel::Named && self.cell.from != Source::Manifest { "No device" } else { "Not set" }
                .into()
        } else {
            self.cell.text.clone()
        };
        let options = self.options().iter().map(|o| o.label().to_string()).collect();
        let mut row =
            Row::new(&self.id, &self.name, Control::Binding { input, gone: !self.cell.connected, listening, options });
        let help = match self.class {
            ClassSel::Named if self.analog && self.two_way => {
                "Choose it, then turn or push it to the right. If it then goes the wrong way, flip the direction."
            }
            ClassSel::Named if self.analog && kind == Some(Cabinet::Driving) => {
                "Choose it, then press the pedal to the floor and let go."
            }
            ClassSel::Named if self.analog => "Choose it, then move it as far as it goes and let go.",
            ClassSel::Named => "Choose it, then press the button or move the lever on your device.",
            ClassSel::Pad if self.analog => "Choose it, then move the stick or trigger that should do this.",
            ClassSel::Pad => "Choose it, then press the button that should do this.",
            ClassSel::Keyboard => "Choose it, then press the key that should do this.",
        };
        row.help = help.into();
        if pointing && self.class == ClassSel::Pad {
            row.help.push_str(" The left stick can't be bound while it points a gun.");
        }
        let place = match self.target().map(|t| t.scope) {
            Some(Scope::Kind) => format!("Set here, it is for all {}.", games(kind)),
            _ => "Only for this game.".into(),
        };
        row.scope_line = Some(self.also.iter().cloned().chain([place]).collect::<Vec<_>>().join(" "));
        row.changed = self.changed().then(|| match &self.here {
            Some(game) if self.mine => format!("Only for {game}"),
            _ if self.mine => "This game".into(),
            _ => capital(games(kind)),
        });
        // (Over a game X never follows the kind's line away: it says so.)
        row.takes = self.here.as_ref().filter(|_| row.changed.is_some()).map(|_| "Back to default".into());
        row
    }
}

fn capital(s: &str) -> String {
    format!("{}{}", s[..1].to_uppercase(), &s[1..])
}

/// The first row no device does anything for yet, of those `of` takes.
pub fn first_unset(v: &View, of: impl Fn(&Bind) -> bool) -> Option<String> {
    let unset = |r: &Bind| r.cell.tokens.is_empty() && r.cell.from == Source::Manifest;
    rows(v, ClassSel::Named).into_iter().find(|r| unset(r) && of(r)).map(|r| r.id)
}

pub fn reset_group(class: ClassSel, v: &View) -> Group {
    Group::new("Start over", vec![Entry::Row(reset_row(class, v))])
}

fn reset_id(class: ClassSel) -> String {
    format!("{RESET}-{}", prefix(class).trim_end_matches('.'))
}

/// The row that puts a tab's bindings back, last on it.
fn reset_row(class: ClassSel, v: &View) -> Row {
    let kind = v.b.kind();
    let stays = match class {
        ClassSel::Named => "The devices' calibration and the wheel tuning stay.",
        ClassSel::Pad => "Steering feel, dead zones and rumble stay.",
        ClassSel::Keyboard => "The pad and other devices stay as they are.",
    };
    let name = format!("Reset {}", what(class, kind));
    if let Some(game) = v.game {
        return reset_here(class, v, game, &name, stays);
    }
    let mut help = format!("Puts the {} for {} back to their defaults. {stays}", what(class, kind), whose(kind));
    if class == ClassSel::Named && super::sticks::set(v) {
        help = super::sticks::RESET_HELP.into();
    }
    let row = Row::action(&reset_id(class), &name, &format!("For {}", whose(kind)), true).help(&help);
    match v.joy.changed_of(class, v.b) {
        (false, false) => row.unavailable("Nothing to reset"),
        _ => row,
    }
}

/// [`reset_row`] over a game: it changes that game alone. A device's bindings
/// follow the kind's again; pad and key bindings are the defaults.
fn reset_here(class: ClassSel, v: &View, game: &str, name: &str, stays: &str) -> Row {
    let kind = v.b.kind();
    let what = what(class, kind);
    let help = match kind {
        Some(_) if class == ClassSel::Named => {
            format!("{game} follows the {what} set for all {} again. {stays}", games(kind))
        }
        Some(_) => format!("Gives {game} reModel's default {what}. Other {} keep theirs. {stays}", games(kind)),
        None => format!("Puts {game}'s {what} back to their defaults. {stays}"),
    };
    let row = Row::action(&reset_id(class), name, &format!("Only for {game}"), true).help(&help);
    let kinds = class != ClassSel::Named && rows(v, class).iter().any(|r| r.kinds);
    if kinds || v.joy.changed_of(class, v.b).1 {
        row
    } else {
        row.unavailable("Nothing to reset")
    }
}

impl Controls {
    /// The binding rows of a class, in groups the kit's limits allow.
    pub(super) fn bind_groups(&self, class: ClassSel, v: &View) -> Vec<Group> {
        let listen = self.listen.as_ref().filter(|_| self.ask.is_none());
        let pointing = v.running && v.settings.stick_point && super::tune::stick_gun(v);
        let mut groups: Vec<(String, Vec<Entry>)> = Vec::new();
        for r in rows(v, class) {
            let row = Entry::Row(r.show(listen, v.b.kind(), pointing));
            match groups.iter_mut().find(|g| g.0 == r.group) {
                Some(g) => g.1.push(row),
                None => groups.push((r.group.clone(), vec![row])),
            }
        }
        let mut out = Vec::new();
        for (title, rows) in groups {
            // A longer group goes on under no heading.
            for (i, part) in rows.chunks(GROUP).enumerate() {
                out.push(Group::new(if i == 0 { &title } else { "" }, part.to_vec()));
            }
        }
        out
    }

    /// A tab's Reset was confirmed (`id`: another row's is not ours).
    pub(super) fn reset(&mut self, id: &str, v: &mut View) -> Option<Vec<Outcome>> {
        let class = [ClassSel::Named, ClassSel::Pad, ClassSel::Keyboard].into_iter().find(|c| reset_id(*c) == id)?;
        let game = v.game.map(str::to_string);
        if game.is_some() {
            v.joy.reset_game(class, v.b);
            if class != ClassSel::Named {
                for r in rows(v, class).into_iter().filter(|r| r.kinds) {
                    r.take_default(v);
                }
            }
        } else {
            v.joy.reset_class(class, v.b);
        }
        let mut out = save(v);
        let kind = v.b.kind();
        let who = game.map_or_else(|| format!("for {}", whose(kind)), |g| format!("only for {g}"));
        out.push(toast("reset", "Reset", format!("{}, {who}", what(class, kind))));
        Some(out)
    }
}
