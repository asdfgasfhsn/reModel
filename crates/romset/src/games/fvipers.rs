use super::rom;
use crate::controls::button;
use crate::controls::{role, RoleKind as K};
use crate::{Board, Controls, Game, PadButton, Role};

/// Fighting Vipers (Japan), Model 2B-CRX: Sega's, uploading `indy500`'s
/// geometrizer program and a copro program of its own, which writes parts
/// of the display list into buffer RAM. Pairs are listed low half-word
/// first: program `.15/.16` then `.13/.14` (128 KB chips); main data
/// `.11/.12`, `.9/.10`; the 1 MB pairs `.7/.8` and `.5/.6` in the second
/// data bank (the SHARC programs are in `.7/.8`); polygons `.17/.21`,
/// `.18/.22`, `.19/.23`, 2 MB chips packed every 4 MB; textures `.27/.25`,
/// `.28/.26` in 8 MB slots; copro data `.29/.30` (`schamp`'s chips). Its
/// textures go to the upper half of each texture RAM bank (docs/games/fvipers.md).
pub static FVIPERS: Game = Game {
    id: "fvipers",
    title: "Fighting Vipers",
    year: 1995,
    genre: "Fighting",
    kind: crate::Kind::Fighting,
    cabinet: crate::Cabinet::StickAndButtons,
    board: Board::Model2B,
    // The attract demo: Bahn squaring up to Honey on the rooftop.
    attract_frame: 3400,
    scenes: &[],
    input_lag: 1,
    run_ahead_max: 1,
    hud_windows: &[],
    hud_element_windows: &[],
    // The sky panoramas (docs/games/fvipers.md, "Wide views: the sky"): 16 sectors a stage, chosen by
    // the stage records in the second data bank.
    sky: Some(&crate::SkySpec {
        map: 2,
        slots: &[],
        sectors: 16,
        first_row: 0,
        layout: crate::SkyLayout::Stages { records: 0x06ce_3600, count: 16, ids: 0x0645_0300 },
    }),
    controls: CONTROLS,
    drive_board: None,
    force_feedback: None,
    link_board: None,
    parent: None,
    backup_ram: &[],
    protection: None,
    dropouts: &[],
    // It uploads its textures to 0x11100000 and 0x11300000 only.
    texture_ram_mirrored: true,
    shading: crate::Shading::DEFAULT,
    recommended: crate::Recommended { shading: true, ..crate::Recommended::DEFAULT },
    // The wait for the next frame: polls a work RAM byte (0x500000) until an
    // interrupt handler changes it (docs/games/fvipers.md).
    idle_loops: &[crate::IdleLoop { start: 0x118dc, end: 0x118e8 }],
    // In 8 MB slots the second and third polygon pairs' fighters draw as
    // shards; packed textures draw Bahn's coat wrong.
    packed: &[Role::Polygons],
    last_main_pair_window: 0,
    // A coin-start run's `make sound` averages -32 dBFS RMS (peak -12), with
    // the games here that play at 0 dB (docs/hw/sound.md §6).
    volume_db: 0.0,
    files: &[
        rom("epr-18606d.15", 0x20000, "d10355198a3f62b503701f44dc49bfe018c787d1", Role::Program),
        rom("epr-18607d.16", 0x20000, "656e25a6389f04f7fb9099f0b41fb03fa645a2f0", Role::Program),
        rom("epr-18604d.13", 0x20000, "52b6ae90231d40a3ece133debaeb210fc36c6fcb", Role::Program),
        rom("epr-18605d.14", 0x20000, "3e0da0eaf1f98dbbd4ca5f78c04052b347b234b2", Role::Program),
        rom("mpr-18614.11", 0x400000, "49c80b11b207cba4ec10fbb7cc140f3a5b039e82", Role::MainData),
        rom("mpr-18615.12", 0x400000, "59e5b6378404e10ace4f3675428d61d3ae9d1963", Role::MainData),
        rom("mpr-18612.9", 0x400000, "89b56dd2f350edd093dc06f4cc258652c26b1d45", Role::MainData),
        rom("mpr-18613.10", 0x400000, "e16d5de2a00670aba4fbe0dc88ccf317de9842be", Role::MainData),
        rom("epr-18610d.7", 0x80000, "8d7b362a8fd9d63f5cea2f3fab97e5fe3fa30d87", Role::MainDataHigh),
        rom("epr-18611d.8", 0x80000, "c962805f03e2503dd1671ba3e906c6e306a92e48", Role::MainDataHigh),
        rom("epr-18608d.5", 0x80000, "97ce5faf9719cb02dd3a15d47245cc4634f08fcb", Role::MainDataHigh),
        rom("epr-18609d.6", 0x80000, "94c85a656c86bc4880db6bff2ef795ec30f62f39", Role::MainDataHigh),
        rom("mpr-18622.29", 0x200000, "9914be9925b86af6af670745b5eba3a9e4f24af9", Role::CoproData),
        rom("mpr-18623.30", 0x200000, "a6f0f589ad174a34493ee24dc0cb509ead3aed70", Role::CoproData),
        rom("mpr-18616.17", 0x200000, "1a33c48f99eed20da4b622219d21ec5995acc9aa", Role::Polygons),
        rom("mpr-18619.21", 0x200000, "f79ae0a7b966ddb0948b464d233845d4f362a2e7", Role::Polygons),
        rom("mpr-18617.18", 0x200000, "f20a545148f2a1d6f4f1c897f1ed82ad17429dce", Role::Polygons),
        rom("mpr-18620.22", 0x200000, "30a1ef1e309a163b2d8756810fc33debf069141c", Role::Polygons),
        rom("mpr-18618.19", 0x200000, "67818ec4185da17f1549fb3a125cade267a46a48", Role::Polygons),
        rom("mpr-18621.23", 0x200000, "38d7019afcef6dbe292354d717fd49da511cbc2b", Role::Polygons),
        rom("mpr-18626.27", 0x200000, "d8fb4bbbdc00303330047be380a79da7838d4fd5", Role::Textures),
        rom("mpr-18624.25", 0x200000, "5b6d2d17609ae741546d99d40f575bb24d62b5d3", Role::Textures),
        rom("mpr-18627.28", 0x200000, "8b6e5e1342f98c9c6f2f7d61e843275d244f331a", Role::Textures),
        rom("mpr-18625.26", 0x200000, "b09a682eff7e835ff8c33aaece12f3727a91dd5e", Role::Textures),
        rom("epr-18628.31", 0x80000, "d8bd1485273652d7c2a303bbdcdf607d3b530283", Role::AudioCpu),
        rom("mpr-18629.32", 0x200000, "f6d2552ffc5473836aafb06735b62f65ef8f5ef5", Role::Samples),
        rom("mpr-18630.33", 0x200000, "7e7ffbb4ec080a0815c6ca49b9d8efe1f676203b", Role::Samples),
        rom("mpr-18631.34", 0x200000, "055ac989eafb81749326520d0be264f7a984c627", Role::Samples),
        rom("mpr-18632.35", 0x200000, "9e9523b7c2bc50f869d062f80955da1281951299", Role::Samples),
    ],
};

/// Two players, each with an 8-way stick and three buttons (punch, kick,
/// guard). Ports read active low; which bit is which comes from the game's
/// input test (docs/games/fvipers.md). One coin is one
/// credit.
const CONTROLS: Controls = Controls {
    buttons: &[
        button("coin1", 0, 0x01, &["KeyC", "Digit5"], &[PadButton::Select]).labelled("Coin"),
        button("coin2", 0, 0x02, &[], &[]),
        button("test", 0, 0x04, &[], &[]),
        button("service", 0, 0x08, &[], &[]),
        button("start", 0, 0x10, &["Enter", "Digit1"], &[PadButton::Start]).labelled("Start"),
        button("start2", 0, 0x20, &["Digit2"], &[]).labelled("Start 2"),
        button("punch", 1, 0x01, &["KeyX"], &[PadButton::South]).labelled("Punch"),
        button("kick", 1, 0x02, &["KeyV"], &[PadButton::East]).labelled("Kick"),
        button("guard", 1, 0x04, &["KeyZ"], &[PadButton::West]).labelled("Guard"),
        button("down", 1, 0x10, &["ArrowDown"], &[PadButton::DPadDown]).labelled("Down"),
        button("up", 1, 0x20, &["ArrowUp"], &[PadButton::DPadUp]).labelled("Up"),
        button("right", 1, 0x40, &["ArrowRight"], &[PadButton::DPadRight]).labelled("Right"),
        button("left", 1, 0x80, &["ArrowLeft"], &[PadButton::DPadLeft]).labelled("Left"),
        // Player 2: the same layout on the next port, unbound.
        button("punch2", 2, 0x01, &[], &[]),
        button("kick2", 2, 0x02, &[], &[]),
        button("guard2", 2, 0x04, &[], &[]),
        button("down2", 2, 0x10, &[], &[]),
        button("up2", 2, 0x20, &[], &[]),
        button("right2", 2, 0x40, &[], &[]),
        button("left2", 2, 0x80, &[], &[]),
    ],
    roles: &[
        // From the left. The owner's choice, as doa's hold, punch, kick; the
        // cabinet's panel is not confirmed.
        role("guard", 1, K::Button(1)),
        role("guard2", 2, K::Button(1)),
        role("punch", 1, K::Button(2)),
        role("punch2", 2, K::Button(2)),
        role("kick", 1, K::Button(3)),
        role("kick2", 2, K::Button(3)),
    ],
    analogs: &[],
    guns: &[],
    // One coin, start, then punch and kick every half second: that picks
    // the fighter under the cursor (Grace) and fights.
    shifter: None,
    view_cycle: None,
    coin_start: "coin1@1100-1104,start@1250-1254,punch@1400-99999/30,kick@1415-99999/30",
};
