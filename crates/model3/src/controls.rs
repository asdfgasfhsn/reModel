//! The controls a person plays each game with, by name: which switch or
//! dial each is, as the games' own input tests name them (each game's
//! doc in docs/games/ has its table). For a player; `keys` is the
//! scripts'.

use crate::inputs::{self, Inputs};

/// What a control is on the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A switch, or what a lever's place closes of them: which byte of
    /// them (as `keys::Key::Held`) and its bits.
    Switch(usize, u8),
    /// A pedal on a dial: its value let go and pressed down.
    Pedal(usize, u8, u8),
    /// A wheel (or a lever, a stick) on a dial, centred at rest: how its
    /// dial follows it, -1 at its left to 1 at its right ([`Sight`];
    /// mostly [`centred`]).
    Wheel(usize, Sight),
    /// Where a gun points, across or down, on a dial, and how the dial's
    /// value follows the picture ([`Sight`]).
    Aim(usize, Sight),
}

/// How a dial follows its control: a gun's across (or down) the picture,
/// a wheel's from its left to its right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sight {
    /// In a line: the value at the middle of the picture and how much
    /// more at its right (or bottom) edge (`lostwsga`'s guns).
    Line(u8, u8),
    /// The values at 17 points evenly spaced from the picture's left (or
    /// top) edge to its right (or bottom) one, in a line between them:
    /// for a gun whose mark does not move in step with its dial
    /// (`oceanhun`'s mounts, [`OCEAN_ACROSS`]).
    Curve(&'static [u8; 17]),
    /// In two lines: the value at the left (or top) end, in the middle
    /// and at the right (or bottom) end, for a control whose cabinet
    /// calibrates the two halves apart (`skichamp`'s VOLUME SETTING). An
    /// end below the middle on the right turns the control round.
    Span(u8, u8, u8),
}

/// A dial centred on 0x80, `reach` either side of it.
pub const fn centred(reach: u8) -> Sight {
    Sight::Line(0x80, reach)
}

impl Sight {
    /// The dial's value for `amount`, -1 the picture's left or top edge to
    /// 1 its right or bottom.
    pub fn dial(self, amount: f32) -> u8 {
        let a = amount.clamp(-1.0, 1.0);
        match self {
            Sight::Line(middle, reach) => (f32::from(middle) + f32::from(reach) * a).round() as u8,
            Sight::Curve(t) => {
                let at = (a + 1.0) * 8.0;
                let i = (at.floor() as usize).min(15);
                let (v0, v1) = (f32::from(t[i]), f32::from(t[i + 1]));
                (v0 + (v1 - v0) * (at - i as f32)).round() as u8
            }
            Sight::Span(low, middle, high) => {
                let end = if a < 0.0 { low } else { high };
                let m = f32::from(middle);
                (m + (f32::from(end) - m) * a.abs()).round() as u8
            }
        }
    }

    /// The amount a dial's value `v` stands for ([`Sight::dial`] the other
    /// way round), held to -1 to 1.
    pub fn amount(self, v: u8) -> f32 {
        let v = f32::from(v);
        match self {
            Sight::Line(middle, reach) => ((v - f32::from(middle)) / f32::from(reach.max(1))).clamp(-1.0, 1.0),
            Sight::Curve(t) => {
                for i in 0..16 {
                    let (v0, v1) = (f32::from(t[i]), f32::from(t[i + 1]));
                    if v0 != v1 && (v0.min(v1)..=v0.max(v1)).contains(&v) {
                        return (i as f32 + (v - v0) / (v1 - v0)) / 8.0 - 1.0;
                    }
                }
                // Past either end: the nearer edge.
                if (v - f32::from(t[0])).abs() < (v - f32::from(t[16])).abs() {
                    -1.0
                } else {
                    1.0
                }
            }
            Sight::Span(low, middle, high) => {
                let m = f32::from(middle);
                // The half the value is on: the end on the same side of
                // the middle.
                let (end, sign) = if (v - m) * (f32::from(low) - m) > 0.0 { (low, -1.0) } else { (high, 1.0) };
                let reach = f32::from(end) - m;
                if reach == 0.0 {
                    0.0
                } else {
                    (sign * (v - m) / reach).clamp(-1.0, 1.0)
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Control {
    pub name: &'static str,
    /// Whose it is: 1 or 2 (1 for what the players share).
    pub player: u8,
    pub kind: Kind,
}

const fn control(name: &'static str, player: u8, kind: Kind) -> Control {
    Control { name, player, kind }
}

/// A switch among the players' own: the first's byte or the second's.
const fn switch(name: &'static str, player: u8, bits: u8) -> Control {
    control(name, player, Kind::Switch(1 + player as usize, bits))
}

/// The cabinet's own switches, which every game has.
const CABINET: [Control; 5] = [
    control("coin", 1, Kind::Switch(0, inputs::COIN_1)),
    control("start", 1, Kind::Switch(0, inputs::START_1)),
    control("start", 2, Kind::Switch(0, inputs::START_2)),
    control("service", 1, Kind::Switch(0, inputs::SERVICE)),
    control("test", 1, Kind::Switch(0, inputs::TEST)),
];

const fn stick(player: u8) -> [Control; 4] {
    [
        switch("down", player, 0x10),
        switch("up", player, 0x20),
        switch("right", player, 0x40),
        switch("left", player, 0x80),
    ]
}

/// A player's three buttons (`vf3a` has a fourth).
const fn buttons(player: u8, names: [&'static str; 3]) -> [Control; 3] {
    [switch(names[0], player, 0x01), switch(names[1], player, 0x02), switch(names[2], player, 0x04)]
}

const FIGHTER: [&str; 3] = ["punch", "kick", "guard"];
/// `spikeout`'s four buttons, as its INPUT TEST names them: bits 0 to 3.
const BRAWLER: [&str; 4] = ["beat", "charge", "shift", "jump"];
/// `von2`'s two levers, each with a trigger and a turbo button (bits 0
/// and 1; 2 and 3 light nothing in its INPUT TEST), on the players'
/// two bytes.
const fn lever(player: u8) -> [Control; 6] {
    let [down, up, right, left] = stick(player);
    [switch("shot", player, 0x01), switch("turbo", player, 0x02), down, up, right, left]
}
const STRIKER: [&str; 3] = ["longpass", "shoot", "shortpass"];

/// The places of the driving games' gear lever (neutral closes none).
const GEARS: [Control; 4] =
    [switch("gear1", 1, 0x50), switch("gear2", 1, 0x60), switch("gear3", 1, 0x10), switch("gear4", 1, 0x20)];

const VIEWS: [Control; 4] =
    [switch("view1", 1, 0x01), switch("view2", 1, 0x02), switch("view3", 1, 0x04), switch("view4", 1, 0x08)];

/// A wheel, how far it goes either way, and two pedals.
const fn driver(turn: u8, let_go: u8, down: u8) -> [Control; 3] {
    [
        control("wheel", 1, Kind::Wheel(0, centred(turn))),
        control("accelerator", 1, Kind::Pedal(1, let_go, down)),
        control("brake", 1, Kind::Pedal(2, let_go, down)),
    ]
}

/// A gun: `lostwsga`'s, whose picture is 496 by 384 points of 2.455 and
/// 1.795 a step of its dials (docs/games/lostwsga.md). Both switches at
/// once are a shot off the screen, which reloads.
const fn gun(player: u8, dial: usize, across: u8, down: u8) -> [Control; 4] {
    [
        control("aimx", player, Kind::Aim(dial, Sight::Line(across, 101))),
        control("aimy", player, Kind::Aim(dial + 1, Sight::Line(down, 107))),
        switch("trigger", player, 0x01),
        switch("reload", player, 0x03),
    ]
}

/// The right lever's controls, named apart from the left's.
const RIGHT_LEVER: [&str; 6] = ["rshot", "rturbo", "rdown", "rup", "rright", "rleft"];
fn lever_index(name: &str) -> usize {
    ["shot", "turbo", "down", "up", "right", "left"].iter().position(|&n| n == name).expect("a lever's")
}

/// A gun on a mount that turns (`oceanhun`, `lamachin`): across on dial
/// `player - 1`, up and down on dial `player + 1`, by their input tests.
/// `lamachin`'s middle and reach are not from the game: its middle is
/// taken as 0x80.
const fn mounted(player: u8) -> [Control; 2] {
    let dial = player as usize - 1;
    let line = Sight::Line(0x80, 0x7f);
    [control("aimx", player, Kind::Aim(dial, line)), control("aimy", player, Kind::Aim(dial + 2, line))]
}

/// `oceanhun`'s mounts: where each one's mark is for its dials, measured
/// in the picture (docs/games/oceanhun.md, "The mounts' aim"), as a new
/// cabinet has them (its VOLUME ADJUSTMENTS never saved: the game takes
/// 0x40 to 0xC0 of each dial, and holds the mark at the end of that).
/// Across, player 1's mark moves less a step on the left of the picture
/// than on the right, and player 2's the other way round: each mount
/// looks from its own side. Up and down is the same for both, the dial's
/// higher values up. These are the dial's values at 17 points across
/// (down) the picture, worked out from the marks measured.
pub const OCEAN_ACROSS: [[u8; 17]; 2] = [
    [0x40, 0x40, 0x4b, 0x57, 0x62, 0x6e, 0x7a, 0x84, 0x8f, 0x99, 0xa2, 0xaa, 0xb1, 0xb8, 0xbe, 0xc0, 0xc0],
    [0x40, 0x40, 0x42, 0x48, 0x4f, 0x56, 0x5e, 0x67, 0x71, 0x7c, 0x86, 0x92, 0x9e, 0xa9, 0xb5, 0xc0, 0xc0],
];
/// `oceanhun`'s mounts up and down ([`OCEAN_ACROSS`]).
pub const OCEAN_DOWN: [u8; 17] =
    [0xc0, 0xc0, 0xc0, 0xb8, 0xaf, 0xa6, 0x9d, 0x93, 0x88, 0x7d, 0x72, 0x66, 0x5a, 0x4f, 0x43, 0x40, 0x40];

const fn ocean(player: u8) -> [Control; 2] {
    let dial = player as usize - 1;
    [
        control("aimx", player, Kind::Aim(dial, Sight::Curve(&OCEAN_ACROSS[dial]))),
        control("aimy", player, Kind::Aim(dial + 2, Sight::Curve(&OCEAN_DOWN))),
    ]
}

/// The controls of the set `set` (its title's, `romset::games::model3::
/// title_of`: the sets of a game share them), the cabinet's first; the
/// cabinet's alone for a set the launcher does not list. The names are
/// the ones players bind (`romset::games::model3_controls`).
pub fn of(set: &str) -> Vec<Control> {
    let title = romset::games::model3::title_of(set).unwrap_or("");
    let is = |titles: &[&str]| titles.contains(&title);
    let two = |names| [1, 2].into_iter().flat_map(move |p| buttons(p, names).into_iter().chain(stick(p)));
    let mut all = CABINET.to_vec();
    if is(&["vf3a"]) {
        all.extend(two(FIGHTER));
        all.extend([1, 2].map(|p| switch("escape", p, 0x08)));
    } else if is(&["fvipers2"]) {
        all.extend(two(FIGHTER));
    } else if is(&["vs2"]) {
        all.extend(two(STRIKER));
    } else if is(&["scud"]) {
        // The pedals as its scripts work them.
        all.extend(driver(127, 0x30, 0xc0).iter().chain(&VIEWS).chain(&GEARS));
    } else if is(&["daytona2"]) {
        all.extend(driver(127, 0x00, 0xff).iter().chain(&VIEWS).chain(&GEARS));
    } else if is(&["srally2"]) {
        // The ranges its input test prints beside them.
        all.extend(driver(0x50, 0x30, 0xc0).iter().chain(&GEARS));
        all.extend([switch("view1", 1, 0x01), switch("handbrake", 1, 0x02)]);
    } else if is(&["harley"]) {
        all.extend(driver(127, 0x00, 0xff));
        all.push(control("rearbrake", 1, Kind::Pedal(3, 0x00, 0xff)));
        all.extend([switch("music", 1, 0x01), switch("view1", 1, 0x02)]);
        all.extend([switch("shiftdown", 1, 0x10), switch("shiftup", 1, 0x20)]);
    } else if is(&["spikeout"]) {
        all.extend(BRAWLER.iter().enumerate().map(|(k, &name)| switch(name, 1, 1 << k)).chain(stick(1)));
    } else if is(&["von2"]) {
        // The left lever is the first byte, the right the second; one
        // player works both.
        let right = lever(2).map(|c| Control { name: RIGHT_LEVER[lever_index(c.name)], player: 1, ..c });
        all.extend(lever(1).iter().chain(&right));
    } else if is(&["skichamp"]) {
        // Its INPUT TEST: the cabinet's start is SELECT 3 and its second
        // start POLE-LEFT; SELECT 1 and 2 are the cabinet's bits 6 and
        // 7. The dials' reach is its VOLUME SETTING's on a new cabinet:
        // INCLINING from 5F to A6 and SWING from 3C to D0, both 88 at
        // rest. The two turn the skier in opposite senses (scripted runs,
        // 2026-12-30: incline up and swing down carve right), as
        // `skisuprg`'s edge and swing do; right on both is a right turn.
        all.retain(|c| (c.name, c.player) != ("start", 2));
        all.extend([
            control("poleleft", 1, Kind::Switch(0, inputs::START_2)),
            control("select1", 1, Kind::Switch(0, 0x40)),
            control("select2", 1, Kind::Switch(0, 0x80)),
            switch("poleright", 1, 0x01),
            control("incline", 1, Kind::Wheel(0, Sight::Span(0x5f, 0x88, 0xa6))),
            control("swing", 1, Kind::Wheel(1, Sight::Span(0xd0, 0x88, 0x3c))),
        ]);
    } else if is(&["magtruck"]) {
        // Two players, each a foot pedal and a lever (a dial its INPUT
        // TEST shows as a number from 0; its range is not known).
        for p in [1, 2] {
            all.extend([switch("pedal", p, 0x01), control("lever", p, Kind::Pedal(p as usize - 1, 0x00, 0xff))]);
        }
    } else if is(&["bass"]) {
        // The rod and its reel on dials, and the panel's stick: by its
        // INPUT TEST. Where each rests and how far it goes are a new
        // cabinet's calibration (its VOLUME SETTING, kept in the settings
        // record at 0x26-0x37 in the game's order; the three sets' factory
        // record holds the same values), read from the game's code and
        // its runs (docs/games/bass.md, "Controls"):
        // - ROD Y, the rod raised and lowered: 0x7A down to 0xE8 up, rest
        //   0xB1. The game takes a value outside that as all the way down,
        //   so the rod never goes past it. Raising it sharply as a bass
        //   bites sets the hook.
        // - ROD X: 0x0C right to 0x98 left, rest 0x52 (the game's "rod to
        //   the right" eases when it reads low).
        // - The reel's speed is how far the dial is past its neutral,
        //   5/8 of the difference (below it the reel turns backwards,
        //   which the game says on the screen): at rest it is still. The
        //   neutral is 0x75 in `bass`, the record's middle of the reel's
        //   range; `getbass` and `bassdx` take another byte of the record
        //   (0x80) for it, by their code. Pressed all the way it reels at
        //   39, a steady pace bass take (by script `bass` hooked and
        //   landed bass at 31 and 39, and at 46 and over none bit in
        //   eight casts; `getbass` landed one at 32 and at 39), since a
        //   key or a button held is the reel turned all the way; a
        //   trigger is any pace up to it.
        // - The stick (lure choice, where to cast) on dials 4 and 5,
        //   from the calibrated middle (0x80, 0x85) to past the game's
        //   thresholds each way (halfway to the record's ends, 0x22-0xDF
        //   and the like): which way is up is unconfirmed, kept as it was
        //   (down and right read high).
        // CAST and SELECT are bits 0 and 1 of the first player's byte in
        // `bass`, 4 and 5 in `getbass` and `bassdx`, whose own I/O board
        // has them (`inputs::ROD_HIGH`; their INPUT TEST).
        let own_board = crate::rom::IO_LOOP_SETS.contains(&set);
        let (cast, select) = if own_board { (0x10, 0x20) } else { (0x01, 0x02) };
        let reel = if own_board { Kind::Pedal(3, 0x80, 0xbf) } else { Kind::Pedal(3, 0x75, 0xb4) };
        all.extend([switch("cast", 1, cast), switch("select", 1, select)]);
        all.extend([
            // The rod's and the stick's own calibration, as their cabinet
            // sets it (docs/games/bass.md): the rod's dials read lower turned
            // right or down, so their right end is below their rest.
            control("rody", 1, Kind::Wheel(0, Sight::Span(0xe8, 0xb1, 0x7a))),
            control("rodx", 1, Kind::Wheel(1, Sight::Span(0x98, 0x52, 0x0c))),
            control("reel", 1, reel),
            control("sticky", 1, Kind::Wheel(4, centred(0x7f))),
            control("stickx", 1, Kind::Wheel(5, Sight::Line(0x85, 0x5a))),
        ]);
    } else if is(&["lemans24"]) {
        // Its INPUT TEST names the four buttons BUTTON 1 to 4 and the
        // two after them UP and DOWN; the program has VIEW1 to VIEW4.
        all.extend(driver(127, 0x00, 0xff).iter().chain(&VIEWS));
        all.extend([switch("shiftup", 1, 0x10), switch("shiftdown", 1, 0x20)]);
    } else if is(&["dirtdvls"]) {
        // Its INPUT TEST: VIEW, UP and DOWN, STEERING, GAS and BRAKE.
        all.extend(driver(127, 0x00, 0xff));
        all.extend([switch("view1", 1, 0x01), switch("shiftup", 1, 0x10), switch("shiftdown", 1, 0x20)]);
    } else if is(&["eca"]) {
        // Its INPUT TEST: VIEW CHANGE, SHIFT UP and SHIFT DOWN. The dials
        // go through the game's own calibration (docs/games/eca.md,
        // "Controls"): the wheel is full left at 0x40 and full right at
        // 0xC0, a pedal let go at 0x40 and down at 0xC0, so the ranges
        // here are those and a stick's or trigger's whole travel is used
        // (the other racers' ranges are their input tests'; this is the
        // same rule, the range the game reads).
        all.extend(driver(0x40, 0x40, 0xc0));
        all.extend([switch("view1", 1, 0x01), switch("shiftup", 1, 0x10), switch("shiftdown", 1, 0x20)]);
        // GEAR LEVER 4-SPEED reads an H gate's places on the same switches
        // as `daytona2`'s (its INPUT TEST's SHIFT row, and the manual
        // gearbox's gear in a case, 2026-12-31): the 3rd and 4th are SHIFT
        // UP's and SHIFT DOWN's.
        all.extend(GEARS);
    } else if is(&["swtrilgy"]) {
        // Its input test's X and Y, the yoke's two buttons on either
        // side (EVENT) and its two triggers (FIRE). One plays, so no
        // second start.
        all.retain(|c| (c.name, c.player) != ("start", 2));
        all.extend([
            control("stickx", 1, Kind::Wheel(1, centred(127))),
            control("sticky", 1, Kind::Wheel(0, centred(127))),
        ]);
        all.extend([switch("event0", 1, 0x01), switch("event1", 1, 0x02)]);
        all.extend([switch("fire0", 1, 0x20), switch("fire1", 1, 0x10)]);
    } else if is(&["oceanhun"]) {
        for p in [1, 2] {
            all.extend(ocean(p));
            all.extend([switch("leftshot", p, 0x01), switch("rightshot", p, 0x02)]);
        }
    } else if is(&["lamachin"]) {
        for p in [1, 2] {
            all.extend(mounted(p));
            all.push(switch("trigger", p, 0x01));
        }
    } else if is(&["lostwsga"]) {
        all.extend(gun(1, 0, 0x76, 0x6e).iter().chain(&gun(2, 2, 0x7b, 0x6c)));
    }
    all
}

/// Put a control where a person has it: `amount` 0 for let go to 1 for
/// held or pressed down; for a wheel -1 hard left to 1 hard right; for a
/// gun -1 the picture's left or top edge to 1 its right or bottom.
pub fn set(inputs: &mut Inputs, control: &Control, amount: f32) {
    match control.kind {
        Kind::Switch(byte, bits) => {
            let held =
                [&mut inputs.cabinet, &mut inputs.board, &mut inputs.first, &mut inputs.second, &mut inputs.dips];
            if let Some(byte) = held.into_iter().nth(byte) {
                *byte = if amount >= 0.5 { *byte | bits } else { *byte & !bits };
            }
        }
        Kind::Pedal(dial, let_go, down) => {
            let (a, b) = (f32::from(let_go), f32::from(down));
            inputs.dials[dial] = (a + (b - a) * amount.clamp(0.0, 1.0)).round() as u8;
        }
        Kind::Wheel(dial, sight) | Kind::Aim(dial, sight) => inputs.dials[dial] = sight.dial(amount),
    }
}

/// The dials as nobody touching them leaves them.
pub fn at_rest(inputs: &mut Inputs, controls: &[Control]) {
    for c in controls.iter().filter(|c| !matches!(c.kind, Kind::Switch(..))) {
        set(inputs, c, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_game_has_the_cabinets_switches_and_its_own() {
        let names = |set| of(set).iter().map(|c| c.name).collect::<Vec<_>>();
        assert_eq!(names("nothing"), ["coin", "start", "start", "service", "test"]);
        assert!(names("vf3tb").contains(&"escape") && !names("fvipers2o").contains(&"escape"));
        assert!(names("scudplus").contains(&"wheel") && names("srally2x").contains(&"handbrake"));
        assert!(names("vs299b").contains(&"shortpass") && names("dayto2pe").contains(&"gear4"));
        assert!(names("dirtdvlsj").contains(&"shiftdown") && names("ecap").contains(&"view1"));
        assert!(names("harleya").contains(&"shiftup") && names("lostwsgo").contains(&"reload"));
        assert!(names("spikeofe").contains(&"jump") && names("von254g").contains(&"rturbo"));
        assert!(names("getbass").contains(&"reel") && names("skichamp").iter().filter(|&&n| n == "start").count() == 1);
        assert!(names("swtrilgyp").contains(&"fire1") && names("oceanhun").contains(&"rightshot"));
        // No two of a game's controls are the same switches or dial, or
        // one player's by the same name.
        for set in [
            "vf3a", "fvipers2", "vs2", "scudj", "srally2", "daytona2", "harley", "lostwsga", "spikeout", "von2",
            "skichamp", "magtruck", "bass", "lemans24", "dirtdvls", "eca", "swtrilgy", "oceanhun", "lamachin",
        ] {
            let controls = of(set);
            assert!(controls.len() > CABINET.len(), "{set}");
            for (k, a) in controls.iter().enumerate() {
                let place = |c: &Control| match c.kind {
                    Kind::Switch(byte, bits) => (0, byte, bits),
                    Kind::Pedal(d, ..) | Kind::Wheel(d, ..) | Kind::Aim(d, ..) => (1, d, 0),
                };
                // `eca`'s shift buttons and its lever's 3rd and 4th places
                // are the same switches, which its GEAR LEVER setting reads
                // one way or the other.
                let lever = |c: &Control| c.name.starts_with("gear");
                let shift = |c: &Control| c.name.starts_with("shift");
                let one_wire = |b: &Control| set == "eca" && (lever(a) && shift(b) || shift(a) && lever(b));
                let apart =
                    |b: &Control| (place(b) != place(a) || one_wire(b)) && (b.name, b.player) != (a.name, a.player);
                assert!(controls[..k].iter().all(apart), "{set}: {}", a.name);
            }
        }
    }

    /// `eca`'s H gate: GEAR LEVER 4-SPEED's places on `daytona2`'s
    /// switches, its 3rd and 4th SHIFT UP's and SHIFT DOWN's (its INPUT
    /// TEST, 2026-12-31), in every version.
    #[test]
    fn ecas_gate_shares_the_shift_buttons_switches() {
        for id in ["eca", "ecau", "ecaj", "ecap"] {
            let all = of(id);
            let by = |name: &str| *all.iter().find(|c| (c.name, c.player) == (name, 1)).unwrap();
            for (gear, bits) in [("gear1", 0x50), ("gear2", 0x60), ("gear3", 0x10), ("gear4", 0x20)] {
                let mut inputs = Inputs::default();
                at_rest(&mut inputs, &all);
                set(&mut inputs, &by(gear), 1.0);
                assert_eq!(inputs.first, bits, "{id}: {gear}");
            }
            let mut inputs = Inputs::default();
            at_rest(&mut inputs, &all);
            set(&mut inputs, &by("shiftup"), 1.0);
            assert_eq!(inputs.first, 0x10, "{id}");
        }
    }

    /// `lostwsga`'s gun from corner to corner, and each player's switches
    /// on a port of their own.
    #[test]
    fn a_gun_points_over_the_whole_picture() {
        let mut inputs = Inputs::default();
        let all = of("lostwsga");
        let by = |name: &str, player| *all.iter().find(|c| (c.name, c.player) == (name, player)).unwrap();
        at_rest(&mut inputs, &all);
        assert_eq!(inputs.dials[..4], [0x76, 0x6e, 0x7b, 0x6c]);
        set(&mut inputs, &by("aimx", 1), -1.0);
        set(&mut inputs, &by("aimy", 1), 1.0);
        assert_eq!(inputs.dials[..4], [17, 217, 0x7b, 0x6c]);
        set(&mut inputs, &by("reload", 1), 1.0);
        set(&mut inputs, &by("trigger", 2), 1.0);
        assert_eq!((inputs.first, inputs.second), (0x03, 0x01));
    }

    /// `oceanhun`'s mounts: the picture's middle is each one's measured
    /// middle, its edges the ends of the dial's range, player 2's across
    /// player 1's mirrored, and a dial's value reads back as where it was put.
    #[test]
    fn a_mounts_mark_follows_the_picture() {
        let mut inputs = Inputs::default();
        let all = of("oceanhuna");
        let by = |name: &str, player| *all.iter().find(|c| (c.name, c.player) == (name, player)).unwrap();
        at_rest(&mut inputs, &all);
        assert_eq!(inputs.dials[..4], [0x8f, 0x71, 0x88, 0x88]);
        set(&mut inputs, &by("aimx", 1), -1.0);
        set(&mut inputs, &by("aimy", 1), -1.0);
        set(&mut inputs, &by("aimx", 2), 1.0);
        set(&mut inputs, &by("aimy", 2), 1.0);
        assert_eq!(inputs.dials[..4], [0x40, 0xc0, 0xc0, 0x40]);
        set(&mut inputs, &by("aimx", 1), 0.5625);
        assert_eq!(inputs.dials[0], 0xb5, "half way from 0xb1 to 0xb8");
        for a in [-0.75, -0.3, 0.0, 0.4, 0.75] {
            for (name, player) in [("aimx", 1), ("aimx", 2), ("aimy", 1)] {
                let c = by(name, player);
                set(&mut inputs, &c, a);
                let Kind::Aim(dial, sight) = c.kind else { unreachable!() };
                let back = crate::signals::amount(&inputs, &c);
                assert!((back - a).abs() < 0.07, "{name} {player} {a}: {back}");
                assert_eq!(sight.dial(back), inputs.dials[dial]);
            }
        }
        let p2 = OCEAN_ACROSS[1];
        assert!(OCEAN_ACROSS[0].iter().rev().zip(p2).all(|(a, b)| 0x100 - u16::from(*a) == u16::from(b)));
    }

    #[test]
    fn a_control_goes_where_it_is_put() {
        let mut inputs = Inputs::default();
        let scud = of("scudj");
        let by = |name: &str| *scud.iter().find(|c| c.name == name).unwrap();
        at_rest(&mut inputs, &scud);
        assert_eq!(inputs.dials[..3], [0x80, 0x30, 0x30]);
        set(&mut inputs, &by("wheel"), -1.0);
        set(&mut inputs, &by("accelerator"), 1.0);
        set(&mut inputs, &by("brake"), 0.5);
        assert_eq!(inputs.dials[..3], [0x01, 0xc0, 0x78]);
        set(&mut inputs, &by("wheel"), 3.0);
        assert_eq!(inputs.dials[0], 0xff);
        set(&mut inputs, &by("coin"), 1.0);
        set(&mut inputs, &by("view2"), 1.0);
        assert_eq!((inputs.cabinet, inputs.first), (inputs::COIN_1, 0x02));
        set(&mut inputs, &by("coin"), 0.0);
        assert_eq!((inputs.cabinet, inputs.first), (0, 0x02));
    }
}
