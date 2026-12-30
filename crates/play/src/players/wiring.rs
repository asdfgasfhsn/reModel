//! What controllers say, told to the model (`players`): the player's event
//! loop hands each event here, so what it does is tested without a device.

use super::{presses, Ctx, PadKey, Players, Shoulders, Who};
use crate::launcher::{Nav, PlayersScreen};
use gilrs::Button;
use romset::bindings::joy::{Element, JoyToken};
use romset::bindings::{Bindings, Slot};
use romset::{Cabinet, PadButton};
use std::time::Instant;

/// One thing a controller said.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PadEv {
    Down(Button),
    Up(Button),
    /// An axis (or an analog trigger), by a code of the caller's.
    Axis(u32, f32),
    Here,
    Gone,
}

impl PadEv {
    pub fn of(e: &gilrs::EventType) -> Option<PadEv> {
        use gilrs::EventType as E;
        Some(match *e {
            E::ButtonPressed(b, _) => PadEv::Down(b),
            E::ButtonReleased(b, _) => PadEv::Up(b),
            E::AxisChanged(a, v, _) => PadEv::Axis(a as u32, v),
            E::ButtonChanged(b @ (Button::LeftTrigger2 | Button::RightTrigger2), v, _) => {
                PadEv::Axis(100 + b as u32, v)
            }
            E::Connected => PadEv::Here,
            E::Disconnected => PadEv::Gone,
            _ => return None,
        })
    }
}

/// Controller `id` said `ev`; `named`: it is read as a named device now.
/// `describe`: its key and line of detail, asked when it is new. Returns the
/// players who have lost a device by it.
pub fn seen<I: Copy + PartialEq>(
    who: &mut Players<I>,
    id: I,
    ev: PadEv,
    named: bool,
    describe: impl FnOnce() -> (PadKey, String),
    ctx: &Ctx<I>,
    now: Instant,
) -> Vec<usize> {
    if ev == PadEv::Gone {
        let before = who.missing(ctx);
        who.unplug(id);
        return who.missing(ctx).into_iter().filter(|p| !before.contains(p)).collect();
    }
    if ev == PadEv::Here || !who.knows(id) {
        let (key, detail) = describe();
        who.sight(id, key, detail, named);
    }
    who.set_named(id, named);
    match ev {
        // (Steam takes the guide button for itself: a pad it shows twice
        // would part over it.)
        PadEv::Down(b) if b != Button::Mode => who.press(Who::Pad(id), now),
        PadEv::Axis(code, v) => who.axis(id, code, v, now),
        _ => {}
    }
    Vec::new()
}

/// Whether a controller is set up as the game's gun (`bindings` name it for a
/// gun's trigger), and if so whether `button` is the one that fires. `mine`:
/// the token is this controller's; `down`: a named device's element is held.
pub fn gun_fire(
    bindings: &Bindings,
    button: Button,
    mine: impl Fn(&JoyToken) -> bool,
    down: impl Fn(&JoyToken) -> bool,
) -> Option<bool> {
    let c = bindings.controls();
    let fires = |name| c.guns.iter().any(|g| g.trigger == name);
    let buttons = c.buttons.iter().enumerate().filter(|(_, b)| fires(b.name));
    let tokens: Vec<&JoyToken> =
        buttons.flat_map(|(i, _)| bindings.joy_for(Slot::Button(i))).filter(|t| mine(t)).collect();
    let pad = PadButton::ALL.into_iter().find(|&p| crate::controls::button(p) == button).map(Element::of_pad_button);
    let fired = |t: &&JoyToken| if t.element.is_pad() { Some(t.element) == pad } else { down(t) };
    (!tokens.is_empty()).then(|| tokens.iter().any(fired))
}

/// Which way a wheel's press moves a box's focus: its paddles (`bindings`'
/// gear down and up, or what it calls its shoulders) left and right, any other
/// button (None) pressing what is lit. `mine`, `down`: as for [`gun_fire`].
pub fn wheel_move(
    bindings: &Bindings,
    button: Button,
    mine: impl Fn(&JoyToken) -> bool,
    down: impl Fn(&JoyToken) -> bool,
) -> Option<Nav> {
    let c = bindings.controls();
    let held = |name: &str| {
        let buttons = c.buttons.iter().enumerate().filter(|(_, b)| b.name == name);
        buttons.flat_map(|(i, _)| bindings.joy_for(Slot::Button(i))).any(|t| mine(t) && down(t))
    };
    let shift = c.shifter.as_ref();
    match button {
        Button::LeftTrigger | Button::DPadLeft => Some(Nav::Left),
        Button::RightTrigger | Button::DPadRight => Some(Nav::Right),
        _ if shift.is_some_and(|s| held(s.down)) => Some(Nav::Left),
        _ if shift.is_some_and(|s| held(s.up)) => Some(Nav::Right),
        _ => None,
    }
}

/// What `ev` of controller `id` does towards joining (`seated`: it is in).
/// Returns whether that was all it did, and the press it joins by at once: a
/// gun's fire button (`gun`: [`gun_fire`]), or a wheel's any button; the two
/// shoulder buttons only held together, or in a gun game Start held
/// ([`Shoulders::due`]).
#[allow(clippy::too_many_arguments)]
pub fn join_press<I: Copy + PartialEq>(
    shoulders: &mut Shoulders<I>,
    id: I,
    ev: PadEv,
    named: bool,
    gun: Option<bool>,
    kind: Cabinet,
    seated: bool,
    now: Instant,
) -> (bool, Option<u32>) {
    let shoulder = |b| matches!(b, Button::LeftTrigger | Button::RightTrigger);
    match ev {
        // A gun joins by the button that fires it.
        PadEv::Down(b) if gun == Some(true) => (false, Some(presses::BUTTON + b as u32)),
        PadEv::Down(b) if !named && shoulder(b) => {
            shoulders.button(id, b == Button::RightTrigger, true, now);
            (true, None)
        }
        PadEv::Up(b) if !named && shoulder(b) => {
            shoulders.button(id, b == Button::RightTrigger, false, now);
            (false, None)
        }
        // A gun read as a pad may have no two shoulders, and fire by an axis:
        // in a gun game Start held joins too. In, its Start is the screen's.
        PadEv::Down(Button::Start) if (!named || gun.is_some()) && kind == Cabinet::Gun && !seated => {
            shoulders.start(id, true, now);
            (true, None)
        }
        PadEv::Up(Button::Start) => {
            shoulders.start(id, false, now);
            (false, None)
        }
        // A wheel joins by any of its buttons.
        PadEv::Down(b) if named && gun.is_none() => (false, Some(presses::BUTTON + b as u32)),
        PadEv::Gone => {
            shoulders.forget(id);
            (false, None)
        }
        _ => (false, None),
    }
}

/// With the Players screen open, what `ev` of controller `id` does to who
/// plays. True: that was all it did (the screen is not worked by it).
#[allow(clippy::too_many_arguments)]
pub fn on_screen<I: Copy + PartialEq>(
    screen: &mut PlayersScreen,
    shoulders: &mut Shoulders<I>,
    who: &mut Players<I>,
    id: I,
    ev: PadEv,
    named: bool,
    gun: Option<bool>,
    ctx: &Ctx<I>,
    now: Instant,
) -> (bool, Option<usize>) {
    let seated = who.seat(Who::Pad(id), ctx).is_some();
    let (mut all, press) = join_press(shoulders, id, ev, named, gun, ctx.kind, seated, now);
    let mut done = None;
    if let Some(press) = press {
        done = screen.pad_press(id, press, who, ctx, now);
        all = done.is_some();
    }
    (all, done)
}

/// The controllers that have now held both shoulder buttons long enough, and
/// what that did (a gun's Start held counts as both). `ctx`: the screen's.
pub fn screen_tick<I: Copy + PartialEq>(
    screen: &mut PlayersScreen,
    shoulders: &mut Shoulders<I>,
    who: &mut Players<I>,
    ctx: &Ctx<I>,
    now: Instant,
) -> Vec<(I, usize)> {
    let due = shoulders.due(now).into_iter();
    due.filter_map(|(id, at, press)| screen.pad_press(id, press, who, ctx, at).map(|done| (id, done))).collect()
}
