//! The Model 3 sets' controls as players bind them: each game's manifest
//! ([`Controls`], the same form as a Model 2 game's), its default keys and
//! pad inputs, which the player plays by and its Controls page shows and
//! remaps (`romset::Bindings`, whose files keep only the changes from
//! these). [`of`] gives a set's.
//!
//! What the board reads each control as (which switch or dial) is the
//! board model's (`model3::controls`, by the names here): a Model 3 board's
//! inputs are not a Model 2 I/O chip's ports and ADC channels, so `port`,
//! `bit` and `channel` are 0 throughout and say nothing. A manifest names
//! a control as the board model does, with these besides:
//!
//! - a button for each switch, and for a pedal other than a driving
//!   game's two (a dial that only goes one way: its keys and pad buttons
//!   press it in);
//! - an analog for each wheel, dial and gun's aim: a stick's axis, and
//!   keys for each way; and for a driving game's accelerator and brake,
//!   as Model 2's `daytona` has them: a trigger's axis and a key that
//!   presses the pedal in, so that a control profile's `gas` and `brake`
//!   (a wheel's pedals, set up once for every driving game) are theirs;
//! - `NAME.p2` for a control whose keys are the second player's
//!   (`start.p2`); any other control's keys are the first player's, and
//!   its pad inputs the pad's own player's (the coin chute's are the first
//!   player's: one chute does for both);
//! - `gearup` and `geardown` for a gear lever's steps, and `gear1` to
//!   `gear4` and `neutral` for its places ([`LEVER`]: an H gate's, a
//!   shifter's buttons, and keys). A game
//!   with shift buttons of its own and a lever besides (`eca`'s GEAR
//!   LEVER setting) has the places alone ([`H_GATE`]).
//!
//! The mouse's bindings (a gun's aim, its buttons) are the player's and
//! are not remapped: the buttons' labels name them.
//!
//! Each manifest lists its controls' roles (`Controls::roles`, as a
//! Model 2 game's: what a control profile binds by) where the names do not
//! give them away; the cabinet kind they are held to is its title's
//! (`super::model3`, `cabinet_tests`).
//!
//! Every set's defaults are pinned by the player's
//! `every_sets_default_controls_are_as_they_were`
//! (`crates/play/golden/model3-default-controls.txt`).

use crate::controls::button as io_button;
use crate::controls::{role, Dir, RoleKind as K};
use crate::{AnalogInput, ButtonInput, Controls, KeyRamp, PadAxis, PadButton, Shifter};
use PadButton::*;

/// How keys and pad buttons move a Model 3 wheel, dial or pedal: out to
/// full and back in 8 frames, as a hand would (a gun's aim goes where it
/// is held at once).
pub const KEY_RAMP: KeyRamp = KeyRamp { attack: 8, release: 8 };

/// The driving games' gear lever: its steps up and down move it a place,
/// and a place's own button puts it there (an H gate's: a shifter's).
pub const LEVER: Shifter =
    Shifter { gears: &["gear1", "gear2", "gear3", "gear4"], neutral: "neutral", up: "gearup", down: "geardown" };

/// `eca`'s lever: the places alone. Its SHIFT UP and SHIFT DOWN are
/// buttons the game reads as they are pressed (GEAR LEVER UP/DOWN), on the
/// same switches as the 3rd and 4th places (4-SPEED): as steps of a lever
/// they would be held in a place and read as a shift held down.
pub const H_GATE: Shifter =
    Shifter { gears: &["gear1", "gear2", "gear3", "gear4"], neutral: "neutral", up: "", down: "" };

const fn button(name: &'static str, keys: &'static [&'static str], pad: &'static [PadButton]) -> ButtonInput {
    io_button(name, 0, 0, keys, pad)
}

const fn analog(
    name: &'static str,
    axis: PadAxis,
    keys: [&'static [&'static str]; 2],
    key_ramp: Option<KeyRamp>,
    steering: bool,
) -> AnalogInput {
    AnalogInput {
        name,
        channel: 0,
        centre: 0x80,
        span: 0x7f,
        axis,
        keys_neg: keys[0],
        keys_pos: keys[1],
        pad_neg: &[],
        pad_pos: &[],
        key_ramp,
        steering,
        game_dead: None,
    }
}

/// A driving game's wheel: the steering feel's.
const fn wheel(keys: [&'static [&'static str]; 2]) -> AnalogInput {
    analog("wheel", PadAxis::LeftStickX, keys, Some(KEY_RAMP), true)
}

/// A driving game's pedal: a trigger's axis, and a key that presses it
/// in over [`KEY_RAMP`] (as before, when it was a button).
const fn pedal(name: &'static str, axis: PadAxis, key: &'static [&'static str]) -> AnalogInput {
    analog(name, axis, [&[], key], Some(KEY_RAMP), false)
}

/// Any other dial on a stick (a ski's, a rod's, a yoke's).
const fn dial(name: &'static str, axis: PadAxis, keys: [&'static [&'static str]; 2]) -> AnalogInput {
    analog(name, axis, keys, Some(KEY_RAMP), false)
}

/// A gun's aim, across or down: where the stick (or the mouse) points.
const fn aim(name: &'static str, axis: PadAxis) -> AnalogInput {
    analog(name, axis, [&[], &[]], None, false)
}

// The cabinet's switches, which every game has.
const COIN: ButtonInput = button("coin", &["KeyC", "Digit5"], &[Select]);
const START: ButtonInput = button("start", &["Enter", "Digit1"], &[Start]);
const START_P2: ButtonInput = button("start.p2", &["Digit2"], &[]).labelled("Start (player 2)");
const SERVICE: ButtonInput = button("service", &["F1"], &[]);
const TEST: ButtonInput = button("test", &["F2"], &[]);

// A four-way stick: the arrows, the pad's d-pad and its left stick.
const UP: ButtonInput = button("up", &["ArrowUp"], &[DPadUp, LeftStickUp]);
const DOWN: ButtonInput = button("down", &["ArrowDown"], &[DPadDown, LeftStickDown]);
const LEFT: ButtonInput = button("left", &["ArrowLeft"], &[DPadLeft, LeftStickLeft]);
const RIGHT: ButtonInput = button("right", &["ArrowRight"], &[DPadRight, LeftStickRight]);

// The driving games' pedals, views and gear steps or shift buttons, on the
// keys Model 2's racers have them on.
const ACCELERATOR: AnalogInput = pedal("accelerator", PadAxis::RightTrigger, &["ArrowUp"]);
const BRAKE: AnalogInput = pedal("brake", PadAxis::LeftTrigger, &["ArrowDown"]);
const VIEW1: ButtonInput = button("view1", &["KeyV"], &[South]).labelled("View 1");
const VIEW2: ButtonInput = button("view2", &["KeyB"], &[East]).labelled("View 2");
const VIEW3: ButtonInput = button("view3", &["KeyN"], &[West]).labelled("View 3");
const VIEW4: ButtonInput = button("view4", &["KeyM"], &[North]).labelled("View 4");
const GEARDOWN: ButtonInput = button("geardown", &["KeyZ"], &[LeftShoulder]).labelled("Gear down");
const GEARUP: ButtonInput = button("gearup", &["KeyA"], &[RightShoulder]).labelled("Gear up");
const SHIFTDOWN: ButtonInput = button("shiftdown", &["KeyZ"], &[LeftShoulder]).labelled("Gear down");
const SHIFTUP: ButtonInput = button("shiftup", &["KeyA"], &[RightShoulder]).labelled("Gear up");
// An H gate's places, on the keys Model 2's `daytona` has them on. (On a pad
// the steps alone.)
const GEAR1: ButtonInput = button("gear1", &["KeyQ"], &[]).labelled("Gear 1");
const GEAR2: ButtonInput = button("gear2", &["KeyW"], &[]).labelled("Gear 2");
const GEAR3: ButtonInput = button("gear3", &["KeyE"], &[]).labelled("Gear 3");
const GEAR4: ButtonInput = button("gear4", &["KeyR"], &[]).labelled("Gear 4");
const NEUTRAL: ButtonInput = button("neutral", &["KeyX"], &[]).labelled("Neutral");
// `eca`'s, with no key: two of them are its shift buttons' switches.
const PLACE1: ButtonInput = button("gear1", &[], &[]).labelled("Gear 1");
const PLACE2: ButtonInput = button("gear2", &[], &[]).labelled("Gear 2");
const PLACE3: ButtonInput = button("gear3", &[], &[]).labelled("Gear 3");
const PLACE4: ButtonInput = button("gear4", &[], &[]).labelled("Gear 4");
const NO_PLACE: ButtonInput = button("neutral", &[], &[]).labelled("Neutral");
const ARROWS: [&[&str]; 2] = [&["ArrowLeft"], &["ArrowRight"]];

const fn game(buttons: &'static [ButtonInput], analogs: &'static [AnalogInput]) -> Controls {
    Controls { buttons, analogs, guns: &[], shifter: None, coin_start: "", roles: &[], view_cycle: None }
}

/// Only the cabinet's switches: a set the player knows no controls of.
const CABINET: Controls = Controls {
    roles: &[role("coin", 1, K::Coin), role("start.p2", 2, K::Start)],
    ..game(&[COIN, START, START_P2, SERVICE, TEST], &[])
};

/// `vf3a`'s: a stick and four buttons, as Model 2's `vf2`.
const VF3: Controls = Controls {
    roles: &[
        role("coin", 1, K::Coin),
        role("start.p2", 2, K::Start),
        role("punch", 1, K::Button(1)),
        role("kick", 1, K::Button(2)),
        role("guard", 1, K::Button(3)),
        role("escape", 1, K::Button(4)),
    ],
    ..game(
        &[
            COIN,
            START,
            START_P2,
            SERVICE,
            TEST,
            UP,
            DOWN,
            LEFT,
            RIGHT,
            button("punch", &["KeyX"], &[South]),
            button("kick", &["KeyV"], &[East]),
            button("guard", &["KeyZ"], &[West]),
            button("escape", &["KeyA"], &[North]),
        ],
        &[],
    )
};

/// `fvipers2`'s: `vf3a`'s without the fourth button.
const FVIPERS2: Controls = Controls {
    roles: &[
        role("coin", 1, K::Coin),
        role("start.p2", 2, K::Start),
        role("punch", 1, K::Button(1)),
        role("kick", 1, K::Button(2)),
        role("guard", 1, K::Button(3)),
    ],
    ..game(
        &[
            COIN,
            START,
            START_P2,
            SERVICE,
            TEST,
            UP,
            DOWN,
            LEFT,
            RIGHT,
            button("punch", &["KeyX"], &[South]),
            button("kick", &["KeyV"], &[East]),
            button("guard", &["KeyZ"], &[West]),
        ],
        &[],
    )
};

/// `vs2`'s: a stick and three buttons.
const VS2: Controls = Controls {
    roles: &[
        role("coin", 1, K::Coin),
        role("start.p2", 2, K::Start),
        role("shortpass", 1, K::Button(1)),
        role("longpass", 1, K::Button(2)),
        role("shoot", 1, K::Button(3)),
    ],
    ..game(
        &[
            COIN,
            START,
            START_P2,
            SERVICE,
            TEST,
            UP,
            DOWN,
            LEFT,
            RIGHT,
            button("shortpass", &["KeyZ"], &[South]).labelled("Short pass"),
            button("longpass", &["KeyX"], &[West]).labelled("Long pass"),
            button("shoot", &["KeyV"], &[East]),
        ],
        &[],
    )
};

/// `spikeout`'s: as a fighter's, and as Model 2's `dynamcop` (its jump
/// on Z).
const SPIKEOUT: Controls = Controls {
    roles: &[
        role("coin", 1, K::Coin),
        role("start.p2", 2, K::Start),
        role("beat", 1, K::Button(1)),
        role("charge", 1, K::Button(2)),
        role("jump", 1, K::Button(3)),
        role("shift", 1, K::Button(4)),
    ],
    ..game(
        &[
            COIN,
            START,
            START_P2,
            SERVICE,
            TEST,
            UP,
            DOWN,
            LEFT,
            RIGHT,
            button("beat", &["KeyX"], &[South]),
            button("charge", &["KeyV"], &[East]),
            button("jump", &["KeyZ"], &[West]),
            button("shift", &["KeyA"], &[North]),
        ],
        &[],
    )
};

/// `scud`'s and `daytona2`'s: a wheel, pedals, four views and a gear
/// lever.
const SCUD: Controls = Controls {
    roles: &[
        role("coin", 1, K::Coin),
        role("start.p2", 2, K::Start),
        role("accelerator", 1, K::Gas),
        role("brake", 1, K::Brake),
        role("view1", 1, K::View(1)),
        role("view2", 1, K::View(2)),
        role("view3", 1, K::View(3)),
        role("view4", 1, K::View(4)),
    ],
    shifter: Some(LEVER),
    ..game(
        &[
            COIN, START, START_P2, SERVICE, TEST, VIEW1, VIEW2, VIEW3, VIEW4, GEARDOWN, GEARUP, GEAR1, GEAR2, GEAR3,
            GEAR4, NEUTRAL,
        ],
        &[wheel(ARROWS), ACCELERATOR, BRAKE],
    )
};

/// `srally2`'s: one view, a gear lever and a handbrake.
const SRALLY2: Controls = Controls {
    roles: &[
        role("coin", 1, K::Coin),
        role("start.p2", 2, K::Start),
        role("accelerator", 1, K::Gas),
        role("brake", 1, K::Brake),
        role("view1", 1, K::View(1)),
        role("handbrake", 1, K::Action(1)),
    ],
    shifter: Some(LEVER),
    ..game(
        &[
            COIN,
            START,
            START_P2,
            SERVICE,
            TEST,
            VIEW1,
            GEARDOWN,
            GEARUP,
            button("handbrake", &["Space"], &[East]),
            GEAR1,
            GEAR2,
            GEAR3,
            GEAR4,
            NEUTRAL,
        ],
        &[wheel(ARROWS), ACCELERATOR, BRAKE],
    )
};

/// `harley`'s: handlebars as a wheel, shift buttons, a rear brake and
/// the music button.
const HARLEY: Controls = Controls {
    roles: &[
        role("coin", 1, K::Coin),
        role("start.p2", 2, K::Start),
        role("accelerator", 1, K::Gas),
        role("brake", 1, K::Brake),
        role("view1", 1, K::View(1)),
        role("shiftdown", 1, K::ShiftDown),
        role("shiftup", 1, K::ShiftUp),
        role("rearbrake", 1, K::Action(1)),
        role("music", 1, K::Action(2)),
    ],
    ..game(
        &[
            COIN,
            START,
            START_P2,
            SERVICE,
            TEST,
            VIEW1,
            SHIFTDOWN,
            SHIFTUP,
            button("rearbrake", &["Space"], &[East]).labelled("Rear brake"),
            button("music", &["KeyM"], &[West]),
        ],
        &[wheel(ARROWS), ACCELERATOR, BRAKE],
    )
};

/// `lemans24`'s: four views and shift buttons.
const LEMANS24: Controls = Controls {
    roles: &[
        role("coin", 1, K::Coin),
        role("start.p2", 2, K::Start),
        role("accelerator", 1, K::Gas),
        role("brake", 1, K::Brake),
        role("view1", 1, K::View(1)),
        role("view2", 1, K::View(2)),
        role("view3", 1, K::View(3)),
        role("view4", 1, K::View(4)),
        role("shiftdown", 1, K::ShiftDown),
        role("shiftup", 1, K::ShiftUp),
    ],
    ..game(
        &[COIN, START, START_P2, SERVICE, TEST, VIEW1, VIEW2, VIEW3, VIEW4, SHIFTDOWN, SHIFTUP],
        &[wheel(ARROWS), ACCELERATOR, BRAKE],
    )
};

/// `dirtdvls`'s: one view and shift buttons.
const DIRTDVLS: Controls = Controls {
    roles: &[
        role("coin", 1, K::Coin),
        role("start.p2", 2, K::Start),
        role("accelerator", 1, K::Gas),
        role("brake", 1, K::Brake),
        role("view1", 1, K::View(1)),
        role("shiftdown", 1, K::ShiftDown),
        role("shiftup", 1, K::ShiftUp),
    ],
    ..game(&[COIN, START, START_P2, SERVICE, TEST, VIEW1, SHIFTDOWN, SHIFTUP], &[wheel(ARROWS), ACCELERATOR, BRAKE])
};

/// `eca`'s: `dirtdvls`'s, and an H gate's places for its GEAR LEVER
/// 4-SPEED (docs/games/eca.md, "Controls"), with no key or pad button.
const ECA: Controls = Controls {
    roles: DIRTDVLS.roles,
    shifter: Some(H_GATE),
    ..game(
        &[COIN, START, START_P2, SERVICE, TEST, VIEW1, SHIFTDOWN, SHIFTUP, PLACE1, PLACE2, PLACE3, PLACE4, NO_PLACE],
        &[wheel(ARROWS), ACCELERATOR, BRAKE],
    )
};

/// `lostwsga`'s gun: the mouse aims it and the pad's left stick; its
/// trigger, and the shot off the screen. The keys and pad buttons are a
/// Model 2 gun game's (`vcop`: Space and R; `bindings::PAD_GUN_FIRE` and
/// `PAD_GUN_RELOAD`), so a gun plays the same on either board.
const LOSTWSGA: Controls = Controls {
    roles: &[
        role("coin", 1, K::Coin),
        role("start.p2", 2, K::Start),
        role("aimx", 1, K::Aim),
        role("aimy", 1, K::Aim),
        role("trigger", 1, K::Trigger),
        role("reload", 1, K::Action(1)),
    ],
    ..game(
        &[
            COIN,
            START,
            START_P2,
            SERVICE,
            TEST,
            button("trigger", &["Space"], &[RightTrigger, South]).labelled("Trigger"),
            button("reload", &["KeyR"], &[LeftTrigger, East]).labelled("Reload"),
        ],
        &[aim("aimx", PadAxis::LeftStickX), aim("aimy", PadAxis::LeftStickY)],
    )
};

/// `oceanhun`'s mounted guns, each with a left and a right shot.
const OCEANHUN: Controls = Controls {
    roles: &[
        role("coin", 1, K::Coin),
        role("start.p2", 2, K::Start),
        role("aimx", 1, K::Aim),
        role("aimy", 1, K::Aim),
        role("leftshot", 1, K::Trigger),
        role("rightshot", 1, K::Action(1)),
    ],
    ..game(
        &[
            COIN,
            START,
            START_P2,
            SERVICE,
            TEST,
            button("leftshot", &["KeyZ"], &[LeftTrigger, West]).labelled("Left shot"),
            button("rightshot", &["KeyX"], &[RightTrigger, East]).labelled("Right shot"),
        ],
        &[aim("aimx", PadAxis::LeftStickX), aim("aimy", PadAxis::LeftStickY)],
    )
};

/// `lamachin`'s mounted guns, a trigger each.
const LAMACHIN: Controls = Controls {
    roles: &[
        role("coin", 1, K::Coin),
        role("start.p2", 2, K::Start),
        role("aimx", 1, K::Aim),
        role("aimy", 1, K::Aim),
        role("trigger", 1, K::Trigger),
    ],
    ..game(
        &[COIN, START, START_P2, SERVICE, TEST, button("trigger", &[], &[South]).labelled("Trigger")],
        &[aim("aimx", PadAxis::LeftStickX), aim("aimy", PadAxis::LeftStickY)],
    )
};

/// The yoke's lever, as Model 2's `skytargt`'s stick: the arrows and the
/// d-pad move it at once (no ramp: it aims a sight, and a ramp would lag
/// it), the left stick as it is held. Low is left and up, by the game's
/// sight (`docs/games/swtrilgy.md`, "Controls").
const YOKE_X: AnalogInput = AnalogInput {
    pad_neg: &[DPadLeft],
    pad_pos: &[DPadRight],
    ..analog("stickx", PadAxis::LeftStickX, ARROWS, None, false)
};
const YOKE_Y: AnalogInput = AnalogInput {
    pad_neg: &[DPadUp],
    pad_pos: &[DPadDown],
    ..analog("sticky", PadAxis::LeftStickY, [&["ArrowUp"], &["ArrowDown"]], None, false)
};

/// `swtrilgy`'s yoke: its lever, its triggers (FIRE) and its two buttons
/// (EVENT), as Model 2's `skytargt`'s stick. One plays: no second start.
const SWTRILGY: Controls = Controls {
    roles: &[
        role("coin", 1, K::Coin),
        role("stickx", 1, K::StickX),
        role("sticky", 1, K::StickY),
        role("fire0", 1, K::Action(1)),
        role("fire1", 1, K::Action(2)),
        role("event0", 1, K::Action(3)),
        role("event1", 1, K::Action(4)),
    ],
    ..game(
        &[
            COIN,
            START,
            SERVICE,
            TEST,
            button("fire0", &["KeyX", "Space"], &[South, RightTrigger]).labelled("Fire 0"),
            button("fire1", &["KeyZ"], &[East, LeftTrigger]).labelled("Fire 1"),
            button("event0", &["KeyA"], &[West]).labelled("Event 0"),
            button("event1", &["KeyS"], &[North]).labelled("Event 1"),
        ],
        &[YOKE_X, YOKE_Y],
    )
};

/// `von2`'s two levers, as Model 2's `von`: the left on W A S D with Q
/// its shot and E its turbo, the right on the arrows with . and /; on a
/// pad the two sticks, the shoulders the shots and the triggers the
/// turbos.
const VON2: Controls = Controls {
    roles: &[
        role("coin", 1, K::Coin),
        role("start.p2", 2, K::Start),
        role("up", 1, K::LeftLever(Dir::Up)),
        role("down", 1, K::LeftLever(Dir::Down)),
        role("left", 1, K::LeftLever(Dir::Left)),
        role("right", 1, K::LeftLever(Dir::Right)),
        role("shot", 1, K::LeftButton(1)),
        role("turbo", 1, K::LeftButton(2)),
        role("rup", 1, K::RightLever(Dir::Up)),
        role("rdown", 1, K::RightLever(Dir::Down)),
        role("rleft", 1, K::RightLever(Dir::Left)),
        role("rright", 1, K::RightLever(Dir::Right)),
        role("rshot", 1, K::RightButton(1)),
        role("rturbo", 1, K::RightButton(2)),
    ],
    ..game(
        &[
            COIN,
            START,
            START_P2,
            SERVICE,
            TEST,
            button("up", &["KeyW"], &[DPadUp, LeftStickUp]),
            button("down", &["KeyS"], &[DPadDown, LeftStickDown]),
            button("left", &["KeyA"], &[DPadLeft, LeftStickLeft]),
            button("right", &["KeyD"], &[DPadRight, LeftStickRight]),
            button("shot", &["KeyQ"], &[LeftShoulder, West]),
            button("turbo", &["KeyE"], &[LeftTrigger, South]),
            button("rup", &["ArrowUp"], &[RightStickUp]).labelled("Right lever up"),
            button("rdown", &["ArrowDown"], &[RightStickDown]).labelled("Right lever down"),
            button("rleft", &["ArrowLeft"], &[RightStickLeft]).labelled("Right lever left"),
            button("rright", &["ArrowRight"], &[RightStickRight]).labelled("Right lever right"),
            button("rshot", &["Period"], &[RightShoulder, East]).labelled("Right lever shot"),
            button("rturbo", &["Slash"], &[RightTrigger, North]).labelled("Right lever turbo"),
        ],
        &[],
    )
};

/// `magtruck`'s lever, pushed (held, and pumped by pressing again), and
/// its foot pedal.
const MAGTRUCK: Controls = Controls {
    roles: &[
        role("coin", 1, K::Coin),
        role("start.p2", 2, K::Start),
        role("lever", 1, K::Action(1)),
        role("pedal", 1, K::Action(2)),
    ],
    ..game(
        &[
            COIN,
            START,
            START_P2,
            SERVICE,
            TEST,
            button("lever", &["ArrowUp"], &[RightTrigger, LeftStickUp]),
            button("pedal", &["Space"], &[South]),
        ],
        &[],
    )
};

/// `skichamp`'s: the skis' two dials, the poles, the select buttons (the
/// cabinet's start is its third; its second start is the left pole).
const SKICHAMP: Controls = Controls {
    roles: &[
        role("coin", 1, K::Coin),
        role("incline", 1, K::Axis(1)),
        role("swing", 1, K::Axis(2)),
        role("poleleft", 1, K::Action(1)),
        role("poleright", 1, K::Action(2)),
        role("select1", 1, K::Action(3)),
        role("select2", 1, K::Action(4)),
    ],
    ..game(
        &[
            COIN,
            START,
            SERVICE,
            TEST,
            button("poleleft", &["KeyZ"], &[LeftTrigger, LeftShoulder]).labelled("Left pole"),
            button("poleright", &["KeyX"], &[RightTrigger, RightShoulder]).labelled("Right pole"),
            button("select1", &["KeyQ"], &[West]).labelled("Select 1"),
            button("select2", &["KeyW"], &[North]).labelled("Select 2"),
        ],
        // Both sensors on the one stick and the arrows, as `skisuprg`'s
        // edge and swing: each turns the skier its own way round, so one
        // stick carves with both (`model3::controls` turns swing round).
        &[dial("incline", PadAxis::LeftStickX, ARROWS), dial("swing", PadAxis::LeftStickX, ARROWS)],
    )
};

/// `bass`'s rod on the arrows and the left stick (up raises it: raised
/// sharply as a bass bites, it sets the hook), its panel's stick on W A S
/// D and the right stick, the reel turned at a steady pace while Space or
/// the right trigger is held (`model3::controls`: each set's calibration).
const BASS: Controls = Controls {
    roles: &[
        role("coin", 1, K::Coin),
        role("start.p2", 2, K::Start),
        role("rodx", 1, K::Axis(1)),
        role("rody", 1, K::Axis(2)),
        role("stickx", 1, K::StickX),
        role("sticky", 1, K::StickY),
        role("reel", 1, K::Action(1)),
        role("cast", 1, K::Action(2)),
        role("select", 1, K::Action(3)),
    ],
    ..game(
        &[
            COIN,
            START,
            START_P2,
            SERVICE,
            TEST,
            button("reel", &["Space"], &[RightTrigger]),
            button("cast", &["KeyX"], &[South]),
            button("select", &["KeyZ"], &[East]),
        ],
        &[
            dial("rodx", PadAxis::LeftStickX, ARROWS),
            dial("rody", PadAxis::LeftStickY, [&["ArrowUp"], &["ArrowDown"]]),
            dial("stickx", PadAxis::RightStickX, [&["KeyA"], &["KeyD"]]),
            dial("sticky", PadAxis::RightStickY, [&["KeyW"], &["KeyS"]]),
        ],
    )
};

/// Each game's controls, by the title its sets are versions of
/// ([`super::model3::title_of`]).
static GAMES: &[(&str, &Controls)] = &[
    ("vf3a", &VF3),
    ("fvipers2", &FVIPERS2),
    ("vs2", &VS2),
    ("spikeout", &SPIKEOUT),
    ("scud", &SCUD),
    ("daytona2", &SCUD),
    ("srally2", &SRALLY2),
    ("harley", &HARLEY),
    ("lemans24", &LEMANS24),
    ("dirtdvls", &DIRTDVLS),
    ("eca", &ECA),
    ("lostwsga", &LOSTWSGA),
    ("oceanhun", &OCEANHUN),
    ("lamachin", &LAMACHIN),
    ("swtrilgy", &SWTRILGY),
    ("von2", &VON2),
    ("magtruck", &MAGTRUCK),
    ("skichamp", &SKICHAMP),
    ("bass", &BASS),
];

/// The kind of cabinet whose controls `c` are: the kind of the titles
/// that have them (`super::model3`), if they agree. None for the
/// cabinet's switches alone, which no title has.
pub fn kind_of(c: &'static Controls) -> Option<crate::Cabinet> {
    let titles = GAMES.iter().filter(|(_, g)| std::ptr::eq(*g, c));
    let mut kinds = titles.filter_map(|(id, _)| super::model3::SETS.iter().find(|e| e.id == *id)).map(|e| e.cabinet);
    let first = kinds.next()?;
    kinds.all(|k| k == first).then_some(first)
}

/// Set `set`'s controls: its game's (the cabinet's switches alone for a
/// set the launcher does not list).
pub fn of(set: &str) -> &'static Controls {
    super::model3::title_of(set).and_then(|t| GAMES.iter().find(|(id, _)| *id == t)).map_or(&CABINET, |(_, c)| *c)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every title the launcher lists has controls of its own, and every
    /// manifest's names are apart and its keys on one control each (a
    /// wheel's two ways apart).
    #[test]
    fn every_title_has_its_controls() {
        for e in super::super::model3::SETS.iter().filter(|e| e.parent.is_none()) {
            assert!(GAMES.iter().any(|(id, _)| *id == e.id), "{}", e.id);
        }
        for (id, c) in GAMES {
            let mut names: Vec<&str> =
                c.buttons.iter().map(|b| b.name).chain(c.analogs.iter().map(|a| a.name)).collect();
            let n = names.len();
            names.sort();
            names.dedup();
            assert_eq!(names.len(), n, "{id}: a name twice");
            // Two analogs on one axis with the same keys are a pair the
            // player moves together (`skichamp`'s incline and swing, as
            // Model 2's `skisuprg`): their keys count once.
            let paired = |i: usize| {
                let a = &c.analogs[i];
                c.analogs[..i].iter().any(|b| {
                    b.axis == a.axis && b.axis != PadAxis::None && b.keys_neg == a.keys_neg && b.keys_pos == a.keys_pos
                })
            };
            let mut keys: Vec<&str> = c
                .buttons
                .iter()
                .flat_map(|b| b.keys.iter())
                .chain(
                    (0..c.analogs.len())
                        .filter(|&i| !paired(i))
                        .flat_map(|i| c.analogs[i].keys_neg.iter().chain(c.analogs[i].keys_pos.iter())),
                )
                .copied()
                .collect();
            let n = keys.len();
            keys.sort();
            keys.dedup();
            assert_eq!(keys.len(), n, "{id}: a key on two controls");
            if let Some(s) = &c.shifter {
                // A lever of places alone ([`H_GATE`]) has no steps.
                let steps = [s.up, s.down].into_iter().filter(|n| !n.is_empty()).count();
                assert!(steps == 0 || c.button(s.up).is_some() && c.button(s.down).is_some(), "{id}");
                assert!(s.gears.iter().chain([&s.neutral]).all(|g| c.button(g).is_some()), "{id}: the lever's places");
            }
        }
        assert_eq!(of("nothing").buttons.len(), 5);
        assert!(std::ptr::eq(of("dayto2pe"), of("scudplus")));
    }

    /// A player's line for a driving game's pedal from when it was a
    /// button (before 0.30) binds what presses the pedal in, and is
    /// written back in the analog's form.
    #[test]
    fn a_pedal_line_from_when_pedals_were_buttons_still_binds() {
        use crate::bindings::{Input, Slot, RESERVED_KEYS};
        let c = of("daytona2");
        let b = crate::Bindings::with_overrides(c, "accelerator = KeyX pad:RightTrigger\n", RESERVED_KEYS);
        let i = c.analogs.iter().position(|a| a.name == "accelerator").unwrap();
        let want = [Input::Key("KeyX".into()), Input::Pad(RightTrigger)];
        assert_eq!(b.get(Slot::Pos(i)).unwrap().inputs(), want);
        assert_eq!(b.overrides(), "accelerator+ = KeyX pad:RightTrigger\n");
        // The kind of cabinet each manifest is held to.
        assert_eq!(kind_of(of("daytona2")), Some(crate::Cabinet::Driving));
        assert_eq!(kind_of(of("eca")), Some(crate::Cabinet::Driving));
        assert_eq!(kind_of(of("harley")), Some(crate::Cabinet::Handlebar));
        assert_eq!(kind_of(&CABINET), None);
    }
}
