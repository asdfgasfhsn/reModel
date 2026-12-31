//! The tuning: the wheel's, and what every pad has (steering feel, triggers
//! and sticks, rumble). Each row's id is its settings key. And the player's
//! own shortcuts, which are fixed.

use super::{devices, setup, toast, Controls, Outcome, Rumble, Sub, Try, View};
use crate::controls::{is_stick, Curve, PadStyle, Response};
use crate::ff;
use crate::joy::{Class, ClassSel, WheelTuning};
use crate::kit::spec::{Control, Ends, Entry, Group, Listening, Meter, Meters, Page, Preview, Row, Slider};
use crate::kit::Value;
use crate::settings::GameSettings;
use crate::sight::{Colour, Sights, SIZES};
use crate::steer::{Feel, Smoothing, MAX_RATE};
use romset::controls::RoleKind as K;
use romset::scopes::Scope;
use romset::{Cabinet, PadAxis, PadButton as P};
use std::time::Instant;

/// Every setting on the page.
pub const KEYS: [&str; 24] = [
    "steer_lock",
    "wheel_dead",
    "wheel_curve",
    "gear_lever",
    "steer_feel",
    "steer_dead",
    "steer_sens",
    "steer_curve",
    "steer_smooth",
    "steer_turn",
    "steer_back",
    "pedal_dead",
    "pedal_sens",
    "pedal_curve",
    "stick_dead",
    "stick_sens",
    "stick_curve",
    "stick_aim",
    "crosshair",
    "crosshair_size",
    "crosshair_1",
    "crosshair_2",
    "force_feedback",
    "ff_gain",
];

/// Give `to` all of `from`'s [`KEYS`].
pub fn lend(from: &GameSettings, to: &mut GameSettings) {
    (to.wheel, to.gear_gate, to.tuning) = (from.wheel, from.gear_gate, from.tuning);
    (to.stick_point, to.sights) = (from.stick_point, from.sights);
    (to.force_feedback, to.ff_gain) = (from.force_feedback, from.ff_gain);
}

/// The wheel's own turn: not told, one step under the least (`Joy::set_rotation`).
const NO_TURN: f32 = 60.0;

fn slider(min: f32, max: f32, step: f32, value: f32, unit: &str, stop: Option<&str>) -> Control {
    let named_stop = stop.map(String::from);
    Control::Slider(Slider { min, max, step, value, decimals: 0, unit: unit.into(), named_stop })
}

fn curve(id: &str, name: &str, c: Curve) -> Row {
    let names: Vec<&str> = Curve::ALL.iter().map(|c| c.label()).collect();
    Row::stepper(id, name, &names, Curve::ALL.iter().position(|x| *x == c).unwrap_or(0)).help(
        "Fine and Gentle make small movements count for less, for a steadier hand. Quick makes them count for more.",
    )
}

fn dead(id: &str, name: &str, value: u8, help: &str) -> Row {
    Row::new(id, name, slider(0.0, Response::MAX_DEAD as f32, 1.0, value as f32, "%", None)).help(help)
}

fn response(prefix: &str, name: &str, r: Response, help: &str) -> Vec<Row> {
    let (from, to) = (*Response::SENS.start() as f32, *Response::SENS.end() as f32);
    vec![
        dead(&format!("{prefix}_dead"), &format!("{name} dead zone"), r.dead, help),
        Row::new(
            &format!("{prefix}_sens"),
            &format!("{name} sensitivity"),
            slider(from, to, 5.0, r.sens as f32, "%", None),
        )
        .help("Over 100% reaches full before the end of the travel. Under 100% never reaches it."),
        curve(&format!("{prefix}_curve"), &format!("{name} curve"), r.curve),
    ]
}

/// The keys that switch full screen (`crate::fullscreen_key`).
const FULLSCREEN: &str = if cfg!(target_os = "macos") { "Ctrl+Cmd+F / F11" } else { "F11" };

/// The player's own shortcuts: what, the key, the pad's buttons, help.
const FIXED: [(&str, &str, &[P], &str); 9] = [
    ("Esc menu", "Esc", &[P::Select, P::Start], "Pause the game and open the menu."),
    ("Quick save", "F5", &[P::Select, P::RightShoulder], "Save the game as it is now."),
    ("Quick load", "F9", &[P::Select, P::LeftShoulder], "Go back to the last quick save."),
    ("Photo mode", "F8", &[P::Select, P::North], "Stop the game and look around for a picture."),
    ("Compare steering", "F6", &[P::Select, P::East], "Switch between your steering feel and Direct, to compare them."),
    ("Performance overlay", "F7", &[], "Show how fast the game runs."),
    ("Service and Test", "F1 / F2", &[], "The cabinet's own service and test buttons."),
    ("Operator menu", "", &[P::Select, P::West], "The cabinet's own settings."),
    ("Full screen", FULLSCREEN, &[], "Fill the screen, or go back to a window."),
];

pub fn shortcuts(style: PadStyle) -> Vec<Group> {
    let row = |(name, key, pad, help): &(&str, &str, &[P], &str)| {
        let pad = pad.iter().map(|b| style.name(*b)).collect::<Vec<_>>().join(" + ");
        // (Pressed again to confirm: it ends the game.)
        let pad = if *name == "Operator menu" { format!("{pad} twice") } else { pad };
        let value = [*key, pad.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ·  ");
        Entry::Row(Row::info(&format!("fixed-{name}"), name, &value).help(help))
    };
    vec![
        Group::new("In a game", FIXED[..5].iter().map(row).collect()),
        Group::new("More", FIXED[5..].iter().map(row).collect()),
    ]
}

fn upper(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// The settings' text for a row's new value.
fn text(id: &str, value: &Value) -> Option<String> {
    let name = |all: &[&str], i: usize| all.get(i).map(|s| s.to_string());
    match (id, value) {
        ("steer_feel", Value::Index(i)) => Feel::ALL.get(*i).map(|f| f.name().into()),
        ("steer_smooth", Value::Index(i)) => Smoothing::ALL.get(*i).map(|s| s.name().into()),
        ("gear_lever", Value::Index(i)) => name(&["latch", "gate"], *i),
        ("stick_aim", Value::Index(i)) => name(&["move", "point"], *i),
        ("crosshair", Value::Index(i)) => name(&["false", "true"], *i),
        ("crosshair_1" | "crosshair_2", Value::Index(i)) => Colour::ALL.get(*i).map(|c| c.name().into()),
        ("force_feedback", Value::Index(i)) => name(&[ff::Mode::Off.name(), ff::Mode::Rumble.name()], *i),
        ("ff_gain", Value::Number(n)) if *n < 1.0 => Some("auto".into()),
        (id, Value::Index(i)) if id.ends_with("_curve") => Curve::ALL.get(*i).map(|c| c.name().into()),
        (_, Value::Number(n)) => Some(format!("{}", n.round() as i32)),
        _ => None,
    }
}

/// The crosshairs' settings.
const SIGHTS: [&str; 4] = ["crosshair", "crosshair_size", "crosshair_1", "crosshair_2"];

/// The rows of the crosshairs sticks aim. `own`: the game's own stand in for
/// them ([`own_sights`]).
fn sight_rows(s: &Sights, own: bool) -> Vec<Row> {
    let (from, to) = (f32::from(*SIZES.start()), f32::from(*SIZES.end()));
    let names = Colour::ALL.map(Colour::label);
    let colour = |id: &str, n: usize| {
        let at = Colour::ALL.iter().position(|c| *c == s.colours[n]).unwrap_or(0);
        let help = format!("The colour of player {}'s crosshair. The black outline stays.", n + 1);
        let row = Row::stepper(id, &format!("Player {} colour", n + 1), &names, at);
        row.swatch(s.colours[n].ink()).help(&help)
    };
    let size = Row::new("crosshair_size", "Crosshair size", slider(from, to, 25.0, f32::from(s.size), "%", None))
        .help("Shown here as large as it is in a game.");
    let look = [size, colour("crosshair_1", 0), colour("crosshair_2", 1)];
    let look = look.map(|r| if s.on { r } else { r.unavailable("Crosshair is off") });
    let on = Row::switch("crosshair", "Crosshair", ["Off", "On"], s.on as usize).help(
        "Drawn where a stick aims. Turn it off to aim down the gun itself. A crosshair the game draws is not changed.",
    );
    let rows = [vec![on], look.to_vec()].concat();
    if !own {
        return rows;
    }
    rows.into_iter().map(|r| r.unavailable("With players set, this game's own crosshairs are used")).collect()
}

/// With players set, a game that draws its own crosshairs gets no others.
fn own_sights(v: &View) -> bool {
    v.game.is_some() && v.players_set && v.b.controls().draws_own_sight()
}

/// Whether the game reads a trigger, and a stick that does not steer.
fn shaped(v: &View) -> (bool, bool) {
    let c = v.b.controls();
    let axes = || c.analogs.iter().enumerate().map(|(i, a)| (v.b.axis(i).axis, a.steering));
    let triggers = axes().any(|a| matches!(a.0, PadAxis::LeftTrigger | PadAxis::RightTrigger));
    // (A gun is aimed with one.)
    (triggers, !c.guns.is_empty() || axes().any(|a| is_stick(a.0) && !a.1))
}

/// Whether the page is for guns a stick aims a crosshair at: the game's, or
/// with no game the gun games' (their stand-in may be `rchase2`).
pub(super) fn stick_gun(v: &View) -> bool {
    match v.game {
        Some(_) => v.b.controls().stick_aims_gun(),
        None => v.b.kind() == Some(Cabinet::Gun),
    }
}

/// The Rumble page's Status row: what it reads, and why or where to.
fn rumble_status(r: &Rumble, on: bool) -> (String, String) {
    let status = |value: &str, why: String| (value.to_string(), why);
    if r.never {
        let why = "Rumble is not available on macOS yet: the controller library has no rumble there.";
        return status("Not on macOS", why.into());
    }
    if let Some((title, false)) = &r.sends {
        let why = format!(
            "There is no rumble in {title} yet, so there is nothing to feel. The setting applies to the games that \
             have it."
        );
        return status("Nothing to rumble", why);
    }
    let sends = r.sends.as_ref().map(|(t, _)| format!("{t} sends force feedback. ")).unwrap_or_default();
    let Some(name) = &r.pad else {
        let why = "No connected controller can rumble (a keyboard, or a pad without motors). Connect one and it is \
                   used at once.";
        return status("No pad can rumble", format!("{}{why}", if on { sends } else { String::new() }));
    };
    if !on {
        return status("Rumble is off", format!("{name} can rumble: use Test to feel it."));
    }
    let who = r.player.map_or_else(|| "last used".to_string(), |n| format!("player {n}"));
    (format!("{name} ({who})"), format!("{sends}Rumble goes to {name} ({who})."))
}

fn steerers(v: &View) -> Vec<romset::bindings::joy::JoyToken> {
    let rows = v.joy.bindings(v.b);
    let steer = rows.iter().find(|r| r.role == crate::joy::RoleRef::Role(K::Steer));
    let tokens = steer.iter().flat_map(|s| &s.named.tokens);
    tokens.filter_map(|t| romset::bindings::joy::JoyToken::parse(t)).collect()
}

/// What steers: of several wheels the first connected one, as for force.
pub(super) fn steering(v: &View) -> Option<romset::bindings::joy::JoyToken> {
    let all = steerers(v);
    all.iter().find(|t| v.joy.wheel_of(t).is_some()).or(all.first()).copied()
}

/// What steers on this device.
pub(super) fn steering_on(v: &View, key: romset::bindings::joy::DeviceKey) -> Option<romset::bindings::joy::JoyToken> {
    steerers(v).into_iter().find(|t| t.device == key)
}

impl Controls {
    /// Say nothing of a setting any more where it is set.
    pub(super) fn unset(&mut self, id: &str) -> Vec<Outcome> {
        let Some((key, place)) = self.places.get_key_value(id) else { return Vec::new() };
        let same = |k: &&'static str| self.places.get(k).is_some_and(|p| p.scope == place.scope);
        let mut keys = vec![*key];
        // (Custom took its rates along.)
        if *key == "steer_feel" {
            keys.extend(["steer_turn", "steer_back"].into_iter().filter(|k| same(k)));
        }
        if self.of_game {
            use Scope::{BoardFamily, BoardRevision, Cabinet};
            match place.scope {
                Scope::Game(_) => {}
                Cabinet(_) | BoardRevision(_) | BoardFamily(_) => {
                    let what = "Settings' value, for this game only";
                    return vec![Outcome::Own(keys), toast("own", "Saved:", what)];
                }
                _ => return Vec::new(),
            }
        }
        let what = match place.scope {
            Scope::Game(_) => "this game's own setting".into(),
            Scope::Cabinet(kind) => format!("the setting for {}", super::binds::games(Some(kind))),
            _ => format!("the setting for: {}", place.label),
        };
        vec![Outcome::Drop(place.scope, keys), toast("removed", "Removed:", what)]
    }

    /// A row marked as set for this game, or its kind, and one that can be.
    fn kept(&self, r: Row) -> Row {
        match self.places.get(r.id.as_str()) {
            Some(place) => {
                let mut r = r.changed(&place.label);
                if self.of_game && !matches!(place.scope, Scope::Game(_)) {
                    r.takes = Some("Use Settings' value here".into());
                }
                r
            }
            None => r.saved_per_game(),
        }
    }

    pub(super) fn pad_links(&self, v: &View) -> Vec<Entry> {
        let t = &v.settings.tuning;
        let rumble = match (v.rumble.never, v.settings.force_feedback) {
            (true, _) => "Not on macOS",
            (_, ff::Mode::Rumble) => "On",
            (_, ff::Mode::Off) => "Off",
        };
        // Only what this game has a use for.
        let steered = v.b.controls().analogs.iter().any(|a| a.steering);
        let (triggers, sticks) = shaped(v);
        let rows = [
            Row::link("steering", "Steering feel", t.feel.label())
                .help("How a stick steers: as it is, or like a wheel that has to be turned."),
            Row::link("response", "Triggers and sticks", "").help(if stick_gun(v) {
                "How a stick aims a gun, and the dead zones, sensitivity and curves of sticks and triggers."
            } else {
                "Dead zones, sensitivity and curves of the triggers, and of sticks that aim or fly."
            }),
            Row::link("rumble", "Rumble", rumble).help("The game's force feedback, felt in the pad."),
        ];
        // (Rumble where it can't work too: its page says why.)
        let use_of = [steered, triggers || sticks, true];
        let mut out: Vec<Entry> = rows.into_iter().zip(use_of).filter(|r| r.1).map(|r| Entry::Row(r.0)).collect();
        // (Some wheels pose as gamepads.)
        if v.b.kind() == Some(romset::Cabinet::Driving) && v.pad.connected {
            out.push(Entry::Row(
                Row::link(super::devices::THIS, "This is a wheel", "")
                    .help("A wheel or pedals that show up as a gamepad: set them up as what they are."),
            ));
        }
        out
    }

    /// The crosshairs' rows are on the page and one has focus: it shows how
    /// they look, over the game's picture if a game's settings are open.
    pub fn shows_sights(&self, focused: Option<&str>) -> bool {
        self.sub == Some(Sub::Response) && focused.is_some_and(|f| SIGHTS.contains(&f))
    }

    /// The page under a link.
    pub(super) fn sub_page(&self, sub: Sub, v: &View, p: &mut Page) {
        let group = |title: &str, rows: Vec<Row>| {
            Group::new(title, rows.into_iter().map(|r| Entry::Row(self.kept(r))).collect())
        };
        let s = &*v.settings;
        let title = match sub {
            Sub::Waiting | Sub::Ignored => {
                self.cards_page(sub == Sub::Ignored, v, p);
                if sub == Sub::Ignored {
                    "Ignored devices"
                } else {
                    "Devices to set up"
                }
            }
            Sub::What => {
                self.what_page(v, p);
                "What is it?"
            }
            Sub::Found => {
                self.found_page(v, p);
                "Set up"
            }
            Sub::Every => {
                self.every_page(v, p);
                "Wheel or pedals"
            }
            Sub::Wheel => {
                let (from, to) = (*WheelTuning::LOCK.start() as f32, *WheelTuning::LOCK.end() as f32);
                p.groups.push(group(
                    "Steering",
                    vec![
                        Row::new("steer_lock", "Full lock at", slider(from, to, 10.0, s.wheel.lock as f32, "°", None))
                            .help("How far you turn the wheel, from one side to the other, for the car's full lock. The arcade wheels turned about 270°, we think. It needs the wheel's own turn, below."),
                        dead("wheel_dead", "Wheel dead zone", s.wheel.dead, "How far the wheel turns before the car does. Leave it at 0 unless the car pulls to one side."),
                        curve("wheel_curve", "Wheel curve", s.wheel.curve),
                    ],
                ));
                if let Some((key, turn)) = self.wheel(v) {
                    let turn = turn.map_or(NO_TURN, f32::from);
                    let row = Row::new("rotation", "Your wheel turns", slider(NO_TURN, 2520.0, 30.0, turn, "°", Some("Not set")))
                        .every_game()
                        .help("From one side to the other, as set in the wheel's own software. Without it the wheel's whole turn is the car's. A number set here steers, but wheel force needs it measured.");
                    // (What the driver says goes before what is typed.)
                    let read = matches!(v.joy.range_of(key), Some((_, crate::joy::range::From::Driver)));
                    let row = if read { row.unavailable("Read from its driver") } else { row };
                    let range = super::wheel_setup::range_link(v, key);
                    p.groups.push(Group::new("The wheel itself", vec![Entry::Row(range), Entry::Row(row)]));
                }
                p.groups.push(group(
                    "Gear lever",
                    vec![Row::switch("gear_lever", "Between gears", ["Stays in gear", "Neutral"], s.gear_gate as usize)
                        .help("Neutral is for a real H gate: with no gear held, the car is in neutral. Stays in gear is for buttons: the last gear pressed stays.")],
                ));
                self.try_device(v, p);
                p.meters = self.device_meters(v);
                "Wheel tuning"
            }
            Sub::Steering => {
                let t = s.tuning;
                let feels: Vec<&str> = Feel::ALL.iter().map(|f| f.label()).collect();
                let at = Feel::ALL.iter().position(|f| *f == t.feel).unwrap_or(0);
                p.groups.push(group(
                    "Feel",
                    vec![Row::stepper("steer_feel", "Steering feel", &feels, at).help(&t.feel.help())],
                ));
                let mut rows = response(
                    "steer",
                    "Steering",
                    t.steer,
                    "Nothing is read inside it. A small one keeps the car straight.",
                );
                let smooth: Vec<&str> = Smoothing::ALL.iter().map(|m| m.label()).collect();
                let at = Smoothing::ALL.iter().position(|m| *m == t.smooth).unwrap_or(0);
                rows.push(
                    Row::stepper("steer_smooth", "Smoothing", &smooth, at)
                        .help("Calms a shaky stick. Stronger adds a little lag."),
                );
                let rate = |id: &str, name: &str, n: u8, help: &str| {
                    Row::new(id, name, slider(0.0, MAX_RATE as f32, 1.0, n as f32, "frames", Some("No limit")))
                        .help(help)
                };
                let mut rates = vec![
                    rate("steer_turn", "Turn in", t.turn, "How long a full turn takes, from the middle to full lock."),
                    rate("steer_back", "Return", t.back, "How long the way back takes, from full lock to the middle."),
                ];
                let fixed = matches!(t.feel, Feel::Smooth | Feel::Arcade);
                for r in rows.iter_mut().chain(&mut rates) {
                    let rate = matches!(r.id.as_str(), "steer_turn" | "steer_back");
                    if fixed || rate && t.feel != Feel::Custom {
                        *r = std::mem::take(r).unavailable(&format!("Set by {}", t.feel.label()));
                    }
                }
                p.groups.push(group("Fine tuning", rows.into_iter().chain(rates).collect()));
                self.try_pad(v, p);
                p.meters = self.pad_meters(v, Some(true));
                "Steering feel"
            }
            Sub::Response => {
                let t = s.tuning;
                let (triggers, sticks) = shaped(v);
                let help = "Nothing is read inside it. Useful if a trigger never quite lets go.";
                if triggers {
                    p.groups.push(group("Triggers", response("pedal", "Trigger", t.pedal, help)));
                }
                let help = "Nothing is read inside it. Past it the reading rises smoothly.";
                let gun = stick_gun(v);
                if gun {
                    let choices = ["Moves crosshair", "Points"];
                    let row = Row::switch("stick_aim", "Stick aim", choices, s.stick_point as usize).help(
                        "Moves crosshair: push the stick to move it, and it stays where you leave it. Points: the \
                         crosshair goes where the stick points, for a light gun that shows up as a gamepad. No dead \
                         zone or curve.",
                    );
                    let own = own_sights(v);
                    p.groups.push(group("Light gun", [vec![row], sight_rows(&s.sights, own)].concat()));
                    // (On greys with no game running. None at 4:3, where
                    // the list would move as the focus does.)
                    if !own && self.shows_sights(v.focused) {
                        let picture = v.game.filter(|_| v.running).map(|_| crate::pages::LIVE);
                        let sights = Some(s.sights).filter(|x| x.on);
                        if picture.is_some() || sights.is_some() {
                            p.preview = Some(Preview { picture, sights, ..Preview::default() });
                        }
                    }
                }
                if sticks {
                    let mut rows = response("stick", "Stick", t.stick, help);
                    if gun && s.stick_point {
                        rows = rows.into_iter().map(|r| r.unavailable("The stick points")).collect();
                    }
                    p.groups.push(group("Sticks that aim", rows));
                }
                self.try_pad(v, p);
                p.meters = self.pad_meters(v, Some(false));
                p.meters_folded = p.preview.is_some() && self.trying.is_none();
                "Triggers and sticks"
            }
            Sub::Force => {
                let offer = self.offer.clone().unwrap_or(crate::wheel_force::Offer::Ready(None));
                self.force_page(&offer, v, p);
                "Wheel force"
            }
            Sub::Rumble => {
                let on = s.force_feedback == ff::Mode::Rumble;
                let gain = slider(0.0, 100.0, 10.0, s.ff_gain.unwrap_or(0) as f32, "%", Some("Auto"));
                let pad = v.rumble.pad.as_deref();
                let rows = [
                    (
                        Row::switch("force_feedback", "Rumble", ["Off", "On"], on as usize)
                            .help("Turns the game's hits and rough ground into rumble."),
                        None,
                    ),
                    (
                        Row::new("ff_gain", "Strength", gain)
                            .help("Auto suits most pads. Turn it down if a game shakes too hard."),
                        (!on).then_some("Rumble is off"),
                    ),
                ];
                let row = |(r, why): (Row, Option<&str>)| match why {
                    Some(why) => r.unavailable(why),
                    None => r,
                };
                p.groups.push(group("Rumble", rows.into_iter().map(row).collect()));
                let value = if v.rumble.testing { "Rumbling…" } else { pad.unwrap_or("") };
                let test = Row::action("rumble-test", "Test", value, false)
                    .help("Half a second at the strength chosen, with Rumble off too.");
                if v.rumble.never {
                    p.groups.clear();
                }
                let (value, why) = rumble_status(&v.rumble, on);
                let status = Row::info("rumble-status", "Status", &value).help(&why);
                p.groups.push(Group::new("Where it goes", vec![Entry::Row(status)]));
                if pad.is_some() && !v.rumble.never {
                    p.groups.push(Group::new("Try it", vec![Entry::Row(test)]));
                }
                "Rumble"
            }
        };
        p.sub_page = Some(title.into());
    }

    /// "Try the pad" (or the device): waiting as a row waits for an input,
    /// but with nothing to take, until B is held or Esc.
    pub(super) fn try_row(&self, class: ClassSel, v: &View) -> Row {
        let pad = class == ClassSel::Pad;
        let (id, name) = if pad { ("try-pad", "Try the pad") } else { ("try-device", "Try the device") };
        let on = self.trying.as_ref().is_some_and(|t| (*t == Try::Pad) == pad);
        let b = v.pad.style.name(P::East);
        // (A wheel may be there with no pad to hold a B on.)
        let hold = v.pad.connected;
        if !on {
            let what = if pad { "the sticks, triggers and buttons" } else { "the wheel, pedals and buttons" };
            let help = format!(
                "See what {what} send. Until it ends, nothing on a controller moves the menu; it ends by itself \
                 after 30 seconds of nothing."
            );
            return Row::action(id, name, "", false).help(&help);
        }
        // (The pad's middle button, by its maker's name for it.)
        let guide = if v.pad.style == PadStyle::SideBySide { "PS" } else { "Guide" };
        let prompt = if hold { format!("Hold {b} to end") } else { "Esc to end".into() };
        let help = if hold {
            format!(
                "Move and press anything. Hold {b} for a second or press {guide} to end; so does 30 seconds of nothing."
            )
        } else {
            "Move and press anything. Esc on the keyboard ends it, as does 30 seconds of nothing.".into()
        };
        let listening = Some(Listening { prompt, ends_with: Ends::Never, hold_back: hold });
        let control = Control::Binding { input: String::new(), gone: false, listening, options: Vec::new() };
        Row::new(id, name, control).help(&help)
    }

    fn try_pad(&self, v: &View, p: &mut Page) {
        if v.pad.connected {
            p.groups.push(Group::new("Try it", vec![Entry::Row(self.try_row(ClassSel::Pad, v))]));
        }
    }

    /// Where there are a named device's meters.
    pub(super) fn try_device(&self, v: &View, p: &mut Page) {
        // (Sticks that are gamepads move the page: there is nothing to try.)
        let named = v.joy.devices(Some(v.b)).into_iter().any(|d| d.connected && d.class == Class::Named);
        if named && devices::meters(v).is_some() {
            p.groups.push(Group::new("Try it", vec![Entry::Row(self.try_row(ClassSel::Named, v))]));
        }
    }

    /// The devices' meters; while they are tried, with all that is moved or
    /// pressed that no input has.
    pub(super) fn device_meters(&self, v: &View) -> Option<Meters> {
        let mut m = devices::meters(v)?;
        if let Some(Try::Devices(keys)) = &self.trying {
            devices::add_unbound(v, keys, &mut m.meters);
        }
        Some(m)
    }

    /// The connected wheel the game steers with, and its own turn.
    fn wheel(&self, v: &View) -> Option<(romset::bindings::joy::DeviceKey, Option<u16>)> {
        let token = steering(v)?;
        let known = v.joy.devices(Some(v.b)).into_iter().find(|d| d.key == token.device && d.class == Class::Named)?;
        setup::steers(v.b.kind()).then_some((known.key, known.rotation))
    }

    /// A row was set.
    pub(super) fn set(&mut self, id: &str, value: &Value, v: &mut View) -> Vec<Outcome> {
        if let ("rotation", Value::Number(n)) = (id, value) {
            let Some((key, _)) = self.wheel(v) else { return Vec::new() };
            let turn = (*n > NO_TURN).then_some(*n as u16);
            return match v.joy.set_rotation(key, turn) {
                Ok(()) => vec![Outcome::SaveDevices],
                Err(e) => vec![toast("device", "Failed:", e.to_string())],
            };
        }
        let Some(key) = KEYS.into_iter().find(|k| *k == id) else {
            return vec![Outcome::Pass(crate::kit::Event::Set(id.into(), value.clone()))];
        };
        if let ("steer_feel", Value::Index(i)) = (id, value) {
            let Some(feel) = Feel::ALL.get(*i) else { return Vec::new() };
            v.settings.tuning.set_feel(*feel);
            // Custom starts from the preset's rates: they are the player's now.
            let rates = *feel == Feel::Custom;
            return vec![Outcome::Keep(if rates { vec![key, "steer_turn", "steer_back"] } else { vec![key] })];
        }
        match text(id, value) {
            Some(t) if v.settings.set(key, &t) => vec![Outcome::Keep(vec![key])],
            _ => Vec::new(),
        }
    }

    /// The steering filter, as the game would run it: 60 steps a second, a
    /// few at most.
    pub(super) fn step_filter(&mut self, v: &View) {
        if !v.pad.connected || self.tab != super::PAD {
            self.filter.reset();
            (self.stepped, self.smoothed) = (None, [0.0; 8]);
            return;
        }
        let since = |t: Instant| v.now.saturating_duration_since(t).as_secs_f32() * 60.0;
        let steps = self.stepped.map_or(1.0, since).round().min(4.0) as u32;
        if steps > 0 {
            self.stepped = Some(v.now);
        }
        for _ in 0..steps {
            self.smoothed = self.filter.step(Some(&v.pad.axes), v.settings.tuning);
        }
    }

    /// What the pad's sticks and triggers do, and what the game gets of it;
    /// `steering`: only the ones that steer, or only the others. None with no
    /// pad.
    pub(super) fn pad_meters(&self, v: &View, steering: Option<bool>) -> Option<Meters> {
        if !v.pad.connected {
            return None;
        }
        let c = v.b.controls();
        let t = v.settings.tuning;
        let shaping = t.shaping();
        // Tried, the pad shows all of itself.
        let tried = self.trying == Some(Try::Pad);
        let steering = steering.filter(|_| !tried);
        let mut out = Vec::new();
        let mut shown = Vec::new();
        for (i, analog) in c.analogs.iter().enumerate() {
            let a = v.b.axis(i);
            if a.axis == PadAxis::None || steering.is_some_and(|s| s != (analog.steering && is_stick(a.axis))) {
                continue;
            }
            shown.push(a.axis);
            let two = c.axis_use(i).two_way();
            let raw = a.read(|x| v.pad.axis(x));
            let at = PadAxis::ALL.iter().position(|x| *x == a.axis).unwrap_or(0);
            let got = if !(analog.steering && is_stick(a.axis)) {
                t.for_axis(a.axis, false).apply(raw)
            } else if t.feel == Feel::Direct && t.smooth == Smoothing::Off {
                shaping.response.apply(raw)
            } else {
                let got = a.read(|_| self.smoothed[at]);
                if shaping.skip {
                    romset::controls::past_dead(analog.game_dead, analog.span, got)
                } else {
                    got
                }
            };
            let focused = v.focused.is_some_and(|f| super::binds::is(f, ClassSel::Pad) && f.ends_with(analog.name));
            // (Tried, only the steering is also said as the game gets it:
            // every axis of the pad has to fit.)
            let of = if tried && !(analog.steering && is_stick(a.axis)) { 1 } else { 2 };
            for (label, value) in [(analog.label(), raw), ("Game gets".into(), got)].into_iter().take(of) {
                let reading = if two { format!("{:+.0}%", value * 100.0) } else { format!("{:.0}%", value * 100.0) };
                out.push(Meter { label, value, centred: two, reading, watched: focused });
            }
        }
        if tried {
            use PadAxis as A;
            let rest = [A::LeftStickX, A::LeftStickY, A::LeftTrigger, A::RightTrigger, A::RightStickX, A::RightStickY];
            let has = |a: PadAxis| {
                shown.contains(&a) || matches!(a, A::LeftTrigger | A::RightTrigger) && shown.contains(&A::Triggers)
            };
            for a in rest.into_iter().filter(|a| !has(*a)) {
                let value = v.pad.axis(a);
                let centred = !matches!(a, A::LeftTrigger | A::RightTrigger);
                let reading =
                    if centred { format!("{:+.0}%", value * 100.0) } else { format!("{:.0}%", value * 100.0) };
                out.push(Meter { label: upper(a.label()), value, centred, reading, watched: false });
            }
        } else if out.is_empty() {
            // Buttons only, or a gun: the sticks as they are.
            for a in [PadAxis::LeftStickX, PadAxis::LeftStickY, PadAxis::RightStickX, PadAxis::RightStickY] {
                let value = v.pad.axis(a);
                out.push(Meter {
                    label: upper(a.label()),
                    value,
                    centred: true,
                    reading: String::new(),
                    watched: false,
                });
            }
        }
        out.truncate(8);
        Some(Meters { title: "What the pad sends now".into(), meters: out })
    }
}

#[cfg(test)]
mod rumble_tests {
    use super::*;

    fn rumble(pad: bool, player: Option<usize>, sends: Option<bool>) -> Rumble {
        Rumble {
            pad: pad.then(|| "Sample pad".to_string()),
            player,
            sends: sends.map(|s| ("Sega Rally".to_string(), s)),
            ..Default::default()
        }
    }

    #[test]
    fn the_status_says_which_pad_gets_it() {
        let (value, why) = rumble_status(&rumble(true, Some(1), Some(true)), true);
        assert_eq!(value, "Sample pad (player 1)");
        assert_eq!(why, "Sega Rally sends force feedback. Rumble goes to Sample pad (player 1).");
        // The pad is the last one used when no seat has it.
        assert_eq!(rumble_status(&rumble(true, None, Some(true)), true).0, "Sample pad (last used)");
        // With no game, the pad part alone.
        assert_eq!(rumble_status(&rumble(true, Some(1), None), true).1, "Rumble goes to Sample pad (player 1).");
        let (value, why) = rumble_status(&rumble(true, Some(1), Some(true)), false);
        assert_eq!(value, "Rumble is off");
        assert!(why.contains("use Test"), "{why}");
    }

    #[test]
    fn the_status_says_why_it_will_not_work() {
        for on in [false, true] {
            let (value, why) = rumble_status(&rumble(true, Some(1), Some(false)), on);
            assert_eq!(value, "Nothing to rumble");
            assert!(why.starts_with("There is no rumble in Sega Rally yet"), "{why}");
        }
        let (value, why) = rumble_status(&rumble(false, None, Some(true)), true);
        assert_eq!(value, "No pad can rumble");
        assert!(why.contains("No connected controller can rumble"), "{why}");
        let mac = Rumble { never: true, ..rumble(true, Some(1), Some(true)) };
        let (value, why) = rumble_status(&mac, true);
        assert_eq!(value, "Not on macOS");
        assert!(why.starts_with("Rumble is not available on macOS"), "{why}");
    }
}
