//! Made-up sample screens. None of it is a real game, device or setting.

use super::super::front::{Body, Cap, Channel, Front, Hint as FrontHint, Item, LeftOff, Wall};
use super::super::keyboard::Board;
use super::super::poster::Tile;
use super::super::spec::*;
use super::super::{parts, rows, steps, Press, Source};
use super::{Scene, PICTURE};
use crate::launcher::Nav;
use egui::{Id, TextureId};

const GAME: &str = "Sample Racer";

fn scene(name: &str, layout: Layout) -> Scene {
    Scene {
        name: name.into(),
        screen: Screen { layout, over: None },
        focus: None,
        source: Source::Pad,
        armed: None,
        typing: None,
        board: None,
        open: None,
        toasts: Vec::new(),
        pad: None,
        figure: None,
        front: None,
        art: Vec::new(),
    }
}

impl Scene {
    fn on(mut self, row: &str) -> Scene {
        self.focus = Some(rows::row_id(row, false));
        self
    }

    fn at(mut self, id: Id) -> Scene {
        self.focus = Some(id);
        self
    }

    fn keys(mut self) -> Scene {
        self.source = Source::Keys;
        self
    }

    fn over(mut self, over: Over) -> Scene {
        self.screen.over = Some(over);
        self
    }
}

fn entries(rows: Vec<Row>) -> Vec<Entry> {
    rows.into_iter().map(Entry::Row).collect()
}

fn group(title: &str, rows: Vec<Row>) -> Group {
    Group::new(title, entries(rows))
}

const SECTIONS: [&str; 7] = ["Picture", "Screen", "Controls", "Sound", "Speed and input lag", "Game", "System"];

fn sections(attention: Option<u32>) -> Vec<Tab> {
    let mut tabs: Vec<Tab> = SECTIONS.iter().map(|s| Tab::new(s)).collect();
    tabs[2].attention = attention;
    tabs
}

fn page(section: usize, groups: Vec<Group>) -> Page {
    Page {
        heading: "Settings".into(),
        sections: sections(None),
        section,
        who: GAME.into(),
        groups,
        preview: Some(Preview {
            picture: Some(PICTURE),
            caption: "The game as it is now.".into(),
            ..Preview::default()
        }),
        ..Page::default()
    }
}

fn slider(value: f32, min: f32, max: f32, step: f32, decimals: usize, unit: &str) -> Slider {
    Slider { min, max, step, value, decimals, unit: unit.into(), named_stop: None }
}

fn brightness(id: &str, name: &str, value: f32) -> Row {
    Row::new(id, name, Control::Slider(slider(value, -50.0, 50.0, 5.0, 0, "")))
        .saved_per_game()
        .help("How light the whole picture is. Leave it at 0 unless your screen is very dark or very bright.")
}

fn presets() -> Row {
    Row::stepper("style", "Picture style", &["Arcade original", "Sharp", "Smooth modern", "Comic", "Custom"], 2)
        .saved_per_game()
        .help("A starting point for the whole picture. Each one sets several rows of Fine tuning at once.")
}

fn black_level() -> Row {
    let mut row =
        Row::stepper("black", "Black level", &["As the game", "Deeper", "Deepest"], 1).changed("This game").help(
            "How dark black is. As the game leaves it alone. Deeper and Deepest make the darkest greys darker. \
             Use them if black looks grey on your screen.",
        );
    row.pattern = Some("Turn down until the two darkest steps just merge.".into());
    row.scope_line = Some("Changed for this game. Other games use As the game.".into());
    row
}

fn picture_page() -> Page {
    page(
        0,
        vec![
            group(
                "Style",
                vec![
                    presets(),
                    Row::switch("compare", "Compare", ["Off", "On"], 0)
                        .help("Split the picture between the style and the original."),
                ],
            ),
            group(
                "Light",
                vec![brightness("bright", "Brightness", 0.0), brightness("gamma", "Gamma", -10.0), black_level()],
            ),
            group(
                "Detail",
                vec![Row::link("fine", "Fine tuning", "Rendering, texture pack, comic look")
                    .help("Every part of the picture on its own.")],
            ),
        ],
    )
}

/// The eight rows.
fn samples() -> Vec<(&'static str, Row)> {
    let binding = Control::Binding {
        input: "Axis 2 · Sample pedals".into(),
        gone: false,
        listening: None,
        options: vec!["Flip the direction".into(), "Add another".into(), "Clear".into(), "Reset to default".into()],
    };
    let volume = slider(-6.0, -30.0, 12.0, 3.0, 0, "dB");
    vec![
        ("stepper", Row::stepper("r", "Edge smoothing", &["Off", "4x", "8x"], 1).help("Smooths jagged edges.")),
        (
            "switch",
            Row::switch("r", "Depth cueing", ["Native", "Game's chip"], 0)
                .help("Who works out the fading with distance."),
        ),
        ("slider", Row::new("r", "Music volume", Control::Slider(volume)).help("How loud the music is.")),
        (
            "list",
            Row::list(
                "r",
                "Cabinet frame",
                &["Built-in: driving", "Built-in: plain", "Night", "Workshop", "Wood", "Steel", "None", "Auto"],
                0,
            )
            .help("The art round the picture."),
        ),
        ("link", Row::link("r", "Steering and rumble", "Full lock 270°").help("How the wheel and the motors behave.")),
        ("binding", Row::new("r", "Accelerate", binding).help("The pedal or button that drives the car forward.")),
        (
            "text",
            Row::text("r", "Screenshots folder", "/home/player/Pictures/sample").help("Where photos are written."),
        ),
        ("info", Row::info("r", "Graphics card", "Sample GPU (Vulkan)").help("The card the picture is drawn on.")),
    ]
}

/// One row type in each of its states, the second focused.
fn states(kind: &str, sample: &Row) -> Vec<Group> {
    let as_row = |id: &str, name: &str| {
        let mut r = sample.clone();
        r.id = id.into();
        r.name = name.into();
        r
    };
    let slot = as_row("same", "Fullscreen overlay");
    let mut out = vec![group(
        kind,
        vec![
            as_row("normal", &sample.name).saved_per_game(),
            as_row("focused", &sample.name).saved_per_game(),
            as_row("changed", &sample.name).changed("This game"),
            slot.every_game(),
            as_row("off", &sample.name).unavailable("Only with a second screen"),
        ],
    )];
    if kind == "slider" {
        let mut s = slider(0.0, 0.0, 100.0, 10.0, 0, "%");
        s.named_stop = Some("Auto".into());
        out.push(group("Named stop", vec![Row::new("stop", "Glow strength", Control::Slider(s))]));
    }
    if kind == "link" {
        out.push(group(
            "More",
            vec![
                Row::action("act", "Reset game", "", true).help("Starts the game again from power on."),
                Row::new(
                    "attention",
                    "Devices",
                    Control::Link {
                        value: "device to set up".into(),
                        chevron: true,
                        confirm: false,
                        attention: Some(1),
                    },
                ),
                Row::action("keyed", "Quick save", "F5", false),
            ],
        ));
    }
    if kind == "binding" {
        let gone =
            Control::Binding {
                input: "Button 4 · Old stick".into(), gone: true, listening: None, options: Vec::new()
            };
        let unset = Control::Binding { input: String::new(), gone: false, listening: None, options: Vec::new() };
        out.push(group("Not there", vec![Row::new("gone", "Change view", gone), Row::new("unset", "Coin", unset)]));
    }
    out
}

fn waiting() -> Vec<Scene> {
    let listening = |hold_back| Control::Binding {
        input: "Axis 3 · Sample pedals".into(),
        gone: false,
        listening: Some(Listening {
            prompt: "Press the pedal fully…".into(),
            ends_with: Ends::PedalOrButton,
            hold_back,
        }),
        options: Vec::new(),
    };
    let rows = vec![
        Row::new("brake", "Brake", listening(true)).help("Press the brake all the way down, then let go."),
        Row::action("reset", "Reset game", "", true).help("Starts the game again from power on."),
        Row::text("folder", "Screenshots folder", "/home/player/Pictures"),
    ];
    let calm: Vec<Row> = rows
        .iter()
        .cloned()
        .map(|mut r| {
            if let Control::Binding { listening, .. } = &mut r.control {
                *listening = None;
            }
            r
        })
        .collect();
    let listen = scene("wait-listening", Layout::Page(page(2, vec![group("Driving", rows)]))).on("brake");
    let mut armed = scene("wait-armed", Layout::Page(page(5, vec![group("Game", calm.clone())]))).on("reset");
    armed.armed = Some("reset".into());
    let mut typing = scene("wait-typing", Layout::Page(page(6, vec![group("Folders", calm)]))).on("folder").keys();
    typing.typing = Some(("folder".into(), "/home/player/Pictures/sample".into()));
    vec![listen, armed, typing]
}

fn meters() -> Meters {
    let m = |label: &str, value, centred, reading: &str, watched| Meter {
        label: label.into(),
        value,
        centred,
        reading: reading.into(),
        watched,
    };
    Meters {
        title: "What the devices send now".into(),
        meters: vec![
            m("Wheel", 0.24, true, "+24%", false),
            m("Game gets", 0.8, true, "+80%", false),
            m("Gas", 0.35, false, "35%", false),
            m("Brake", 0.6, false, "moving", true),
        ],
    }
}

fn info(name: &str, kind: &str, used: &str, state: DeviceState) -> DeviceInfo {
    DeviceInfo { name: name.into(), kind: kind.into(), used_for: used.into(), state }
}

fn devices() -> Vec<(&'static str, DeviceInfo)> {
    vec![
        ("new", info("Sample wheel", "Wheel · 1 axis, 24 buttons", "", DeviceState::NotSetUp)),
        ("part", info("Sample pedals", "Pedals · 3 axes", "Gas", DeviceState::Partly("Brake: not found yet".into()))),
        (
            "ready",
            info(
                "Sample wheel",
                "Wheel · 1 axis, 24 buttons",
                "Steering, gears, start",
                DeviceState::Ready("Ready · 900°".into()),
            ),
        ),
        ("away", info("Sample shifter", "Shifter · 7 buttons", "Gears", DeviceState::NotConnected)),
        ("ignored", info("Sample button box", "Buttons · 16", "", DeviceState::Ignored)),
        (
            "other",
            info(
                "Sample wheel",
                "Wheel · 1 axis, 24 buttons",
                "",
                DeviceState::OtherGame("Set up for driving games.".into()),
            ),
        ),
        ("unknown", info("Unknown controller · 3 axes, 12 buttons", "USB device", "", DeviceState::Unknown)),
    ]
}

fn binding(id: &str, name: &str, input: &str) -> Row {
    let control = Control::Binding {
        input: input.into(),
        gone: false,
        listening: None,
        options: vec!["Flip the direction".into(), "Add another".into(), "Clear".into()],
    };
    Row::new(id, name, control).help("What drives this input of the game.")
}

fn controls_page(cards: &[&str]) -> Page {
    let mut entries_: Vec<Entry> = devices()
        .into_iter()
        .filter(|(id, _)| cards.contains(id))
        .map(|(id, info)| Entry::Device(Device { id: id.into(), info }))
        .collect();
    let mut groups = vec![Group { title: None, entries: std::mem::take(&mut entries_) }];
    groups.push(group(
        "This device",
        vec![
            Row::link("tuning", "Wheel tuning", "Full lock 270°").help("How far the wheel turns the car."),
            Row::link("calibrate", "Calibrate", "Calibrated").help("Measure the wheel and pedals again."),
            Row::link("check", "Controller check", ""),
        ],
    ));
    groups.push(group(
        "Driving",
        vec![binding("steer", "Steering", "Axis 1 · Sample wheel"), binding("gas", "Gas", "Axis 1 · Sample pedals")],
    ));
    let mut p = page(2, groups);
    p.sections = sections(Some(1));
    p.stage = true;
    p.preview = None;
    p.meters = Some(meters());
    // The detail side shows the devices whose cards are not in the list.
    p.devices = devices()
        .into_iter()
        .filter(|d| matches!(d.0, "ready" | "away") && !cards.contains(&d.0))
        .map(|d| d.1)
        .collect();
    p.sub_tabs = ["Wheel and pedals", "Pad", "Keyboard", "Shortcuts"].iter().map(|s| Tab::new(s)).collect();
    p.sub_tabs[0].attention = Some(1);
    p
}

fn side(heading: &str, blocks: Vec<Vec<Entry>>) -> Layout {
    let back = if heading == "Paused" { BackTo::Resume } else { BackTo::Back };
    let version = "reModel 0.0.0".into();
    Layout::Side(SidePanel { game: GAME.into(), heading: heading.into(), blocks, version, back, lead: String::new() })
}

fn esc() -> Layout {
    let act = |id: &str, name: &str, value: &str| Row::action(id, name, value, false);
    let volume = slider(0.0, -30.0, 12.0, 3.0, 0, "dB");
    side(
        "Paused",
        vec![
            entries(vec![
                act("resume", "Resume", "Esc"),
                act("qsave", "Quick save", "F5"),
                act("qload", "Quick load", "F9"),
                Row::link("slots", "Save slots", "3 used"),
            ]),
            entries(vec![
                act("photo", "Photo mode", "F8"),
                Row::new("volume", "Volume", Control::Slider(volume)),
                Row::link("settings", "Game settings", ""),
            ]),
            entries(vec![
                Row::link("system", "Settings", ""),
                Row::link("help", "Help", ""),
                act("games", "Back to games", ""),
                act("quit", "Quit", ""),
            ]),
        ],
    )
}

fn save_slots() -> Layout {
    let slot = |n: usize, saved: Option<[&str; 2]>| {
        Entry::Slot(Slot {
            id: format!("slot{n}"),
            name: format!("Slot {n}"),
            saved: saved.map(|s| s.map(String::from)),
            picture: saved.map(|_| PICTURE),
            accept: None,
        })
    };
    side(
        "Save slots",
        vec![vec![
            slot(1, Some(["Today, 14:32", "reModel 0.0.0"])),
            slot(2, Some(["Yesterday, 09:05", "reModel 0.0.0"])),
            slot(3, None),
            slot(4, None),
        ]],
    )
}

fn cheats() -> Layout {
    let cheat = |id: &str, name: &str, on| Row::switch(id, name, ["Off", "On"], on);
    side(
        "Cheats",
        vec![entries(vec![
            cheat("time", "Freeze timer", 1),
            cheat("car", "Extra car", 0),
            cheat("lap", "All laps", 0),
        ])],
    )
}

fn dock_cells() -> Vec<Row> {
    let mut cells = vec![brightness("bright", "Brightness", 0.0), brightness("gamma", "Gamma", -10.0), black_level()];
    for c in &mut cells {
        c.help = "A made-up line about what this setting does.".into();
    }
    cells
}

fn dock(cells: Vec<Row>, pattern: bool, tab: usize, hidden: bool) -> Layout {
    let tabs = ["Look", "Light", "Shape", "Frame", "Rendering"];
    Layout::Dock(Dock {
        scope: format!("{GAME} · kept for this game"),
        scope_narrow: "Kept for this game".into(),
        tabs: tabs.iter().map(|s| s.to_string()).collect(),
        tab,
        cells,
        pattern: pattern.then(|| "Turn Black level down until the two darkest steps just merge.".into()),
        triggers: Some("Compare".into()),
        sweeps: true,
        back: if hidden { "Back to the menu" } else { "Back" }.into(),
        note: GAME.into(),
        hidden,
        ..Dock::default()
    })
}

fn rendering_cells() -> Vec<Row> {
    let s = |id: &str, name: &str, choices: &[&str], at| {
        let mut row = Row::stepper(id, name, choices, at).saved_per_game();
        row.help = "A made-up line about what this setting does.".into();
        row
    };
    vec![
        s("res", "Render resolution", &["Screen", "75%"], 0),
        s("shimmer", "Depth buffer", &["Off", "On"], 1),
        s("edges", "Edge smoothing", &["Off", "4x", "8x"], 1).changed("This game"),
        s("lighting", "Shading", &["Flat", "Smooth"], 1),
        s("glow", "Bloom", &["Off", "Light"], 0).unavailable("Needs Sharp"),
        s("mask", "Mask", &["None", "Slot", "Grille"], 0),
    ]
}

fn step_names() -> Vec<String> {
    ["Hands off", "Wheel", "Pedals", "Buttons", "Hands off"].map(String::from).to_vec()
}

fn calibrate() -> Layout {
    let m = |label: &str, value, centred, reading: &str, watched| Meter {
        label: label.into(),
        value,
        centred,
        reading: reading.into(),
        watched,
    };
    let found = Group::new(
        "Found so far",
        entries(vec![
            Row::info("s1", "Hands off", "4 axes at rest"),
            Row::info("s2", "Wheel", "full left to full right"),
            Row::info("s3", "Gas", "found, full travel"),
            Row::info("s4", "Brake", "waiting"),
        ]),
    );
    Layout::Steps(Steps {
        answers: false,
        warn: false,
        heading: "Set up".into(),
        steps: step_names(),
        at: 2,
        who: "Sample wheel · Sample pedals".into(),
        prompt: "Press the gas to the floor, then let go".into(),
        lead: "Then do the same with the brake. Each pedal is found by which one moves.".into(),
        columns: vec![
            vec![StepBlock::Meters(Meters {
                title: "What the devices send now".into(),
                meters: vec![
                    m("Wheel · Axis 1", 0.01, true, "centre +0.01", false),
                    m("Pedals · Axis 1", 0.7, false, "moving: the gas", true),
                    m("Pedals · Axis 2", 0.0, false, "at rest", false),
                ],
            })],
            vec![StepBlock::Rows(found)],
        ],
        buttons: ["Next", "Skip pedals", "Start again"].map(String::from).to_vec(),
        back: StepBack::PreviousStep,
        note: "This step moves on by itself when both pedals are found. Leaving now keeps the wheel and the gas."
            .into(),
        ..Steps::default()
    })
}

fn report() -> Layout {
    let attach = Group::new(
        "Attach",
        entries(vec![
            Row::switch("log", "Session log", ["Off", "On"], 1),
            Row::switch("shot", "Screenshot", ["Off", "On"], 0),
            Row::link("check", "Controller check", ""),
        ]),
    );
    let lines: Vec<String> = (1..=20).map(|n| format!("Line {n:02}: sample entry from the made-up report.")).collect();
    Layout::Steps(Steps {
        answers: false,
        warn: false,
        heading: "Report a problem".into(),
        steps: ["What happened", "What to attach", "Send"].map(String::from).to_vec(),
        at: 1,
        who: GAME.into(),
        prompt: "What should the report hold?".into(),
        lead: "Nothing is sent from here. You see all of it before you copy it.".into(),
        columns: vec![
            vec![StepBlock::Rows(attach), StepBlock::Busy("Gathering the logs… 12 files".into())],
            vec![StepBlock::Text(TextBlock {
                id: "report".into(),
                title: "What the report holds".into(),
                lines: lines.into(),
            })],
        ],
        buttons: ["Next", "Cancel"].map(String::from).to_vec(),
        back: StepBack::PreviousStep,
        note: "Folders under your home are written as ~.".into(),
        ..Steps::default()
    })
}

fn save_for() -> Over {
    Over::List(List {
        start: None,
        title: "Save Black level: Deeper".into(),
        lead: "Where should it apply?".into(),
        items: vec![
            ListItem::Row(OverRow::switch("all", "All 6 changed rows on this page", ["Off", "On"], 0)),
            ListItem::Rule,
            ListItem::choice("This game", "Deeper now", false),
            ListItem::choice("Driving games (6)", "As the game now", false),
            ListItem::choice("Every game (31)", "As the game now", false),
            ListItem::Rule,
            ListItem::choice("Remove this game's own setting", "back to As the game", false),
        ],
        note: "Saving wider clears this game's own copy, so the change shows at once. 3 games keep their own setting."
            .into(),
        query: None,
    })
}

fn search() -> Over {
    Over::List(List {
        start: None,
        title: "Find a setting".into(),
        query: Some("smo".into()),
        items: vec![
            ListItem::choice("Edge smoothing", "Picture, Fine tuning", false),
            ListItem::choice("Picture style", "Picture", false),
            ListItem::choice("In-between frames", "Speed and input lag", false),
        ],
        ..List::default()
    })
}

fn question() -> Over {
    Over::Question(Question {
        title: "Factory settings?".into(),
        sentence: "The game's own settings go back to the factory's, and high scores and records are erased.".into(),
        buttons: ["Keep them".into(), "Erase and reset".into()],
        safe: 0,
        ..Question::default()
    })
}

/// Steps judged on the picture behind them, with a side-by-side choice.
fn over_picture(at: usize, busy: Option<&str>) -> Layout {
    let step = [
        ("Which picture do you want?", Row::switch("picture", "Picture", ["Clean", "Arcade monitor"], 0)),
        ("Do you want a bezel?", Row::switch("bezel", "Bezel", ["Off", "On"], 1)),
        ("Which screen shape?", Row::stepper("wide", "Screen shape", &["4:3", "16:9", "Fill the screen"], 2)),
    ];
    let (prompt, mut row) = step[at].clone();
    row.accept_hint = Some("Next".into());
    Layout::Steps(Steps {
        heading: "First look".into(),
        steps: ["Picture", "Bezel", "Screen shape"].map(String::from).to_vec(),
        at,
        who: "Every game".into(),
        prompt: prompt.into(),
        lead: "What this choice does. It can be changed later in Settings, Picture.".into(),
        columns: vec![vec![StepBlock::Choice(Box::new(row))]],
        buttons: vec!["Next".into(), "Back".into()],
        back: StepBack::PreviousStep,
        pointer_only: true,
        behind: Some(Behind { picture: Some(PICTURE), busy: busy.map(String::from) }),
        ..Steps::default()
    })
}

fn toast(word: &str, text: &str, button: Option<&str>) -> Toast {
    Toast { id: word.into(), word: word.into(), text: text.into(), button: button.map(String::from) }
}

/// The Controls section itself (`pages/controls`), on made-up devices.
fn controls() -> Vec<Scene> {
    use crate::pages::controls::scenes::{scenes, On};
    let of = |s: crate::pages::controls::scenes::PageScene| {
        let mut layout = s.screen.layout;
        if let Layout::Page(p) = &mut layout {
            (p.heading, p.sections, p.section) = ("Settings".into(), sections(None), 2);
            p.sections[2].attention = p.sub_tabs.first().and_then(|t| t.attention);
        }
        let mut out = scene(&s.name, layout);
        out.focus = Some(match &s.on {
            On::Row(id) => rows::row_id(id, false),
            On::Card(id, i) => parts::device_button_id(id, *i),
            On::Button(i) => steps::button_id(*i),
        });
        out.open = match s.on {
            On::Row(id) if s.options => Some((id, true)),
            _ => None,
        };
        out.screen.over = s.screen.over;
        out.figure = s.figure;
        out.toasts = s.toast.into_iter().collect();
        if s.keys {
            out = out.keys();
        }
        out
    };
    scenes().into_iter().map(of).collect()
}

/// Every scene.
pub fn scenes() -> Vec<Scene> {
    let mut out = controls();
    out.extend(launcher());
    out.extend(samples_of_everything());
    out.extend(players());
    out
}

fn samples_of_everything() -> Vec<Scene> {
    let mut out = vec![
        scene("page-picture", Layout::Page(picture_page())).on("black"),
        scene("page-presets", Layout::Page(picture_page())).on("style"),
        scene("start", Layout::Start(start_page(false))).on("choose"),
        scene("start-scan", Layout::Start(start_page(true))),
        scene("page-folders", Layout::Page(folders_page())).on("sets"),
        scene("page-keys", Layout::Page(picture_page())).on("black").keys(),
        scene("page-foot", Layout::Page(picture_page())).on("fine"),
    ];
    for (kind, sample) in samples() {
        let p = page(0, states(kind, &sample));
        out.push(scene(&format!("row-{kind}"), Layout::Page(p)).on("focused"));
    }
    let long = page(
        1,
        vec![group(
            "Longest names",
            vec![
                Row::switch("a", "Reduce flashing in bright scenes", ["Off", "On"], 0)
                    .unavailable("Only at the arcade's own speed"),
                Row::switch("b", "Variable refresh rate (VRR)", ["Off", "On"], 1).every_game(),
                Row::list("c", "Cabinet frame for wide screens", &["A frame with a very long name from the folder"], 0)
                    .changed("This game"),
                Row::link(
                    "d",
                    "Network and linked cabinets",
                    "Sample value long enough to be cut short with an ellipsis",
                ),
                Row::info("e", "Display", "Sample 34 inch ultrawide, 3440x1440 at 144 Hz").every_game(),
                Row::stepper("f", "HUD position on wide screens", &["Twenty characters ok", "Edges"], 0)
                    .changed("This game"),
            ],
        )],
    );
    out.push(scene("page-long", Layout::Page(long)).on("a"));
    let mut sub = picture_page();
    sub.sub_page = Some("Fine tuning".into());
    sub.groups = vec![group("Rendering", rendering_cells())];
    out.push(scene("page-sub", Layout::Page(sub)).on("edges"));
    out.extend(waiting());
    let p = controls_page(&["new"]);
    out.push(scene("controls", Layout::Page(p.clone())).at(parts::device_button_id("new", 0)));
    out.push(scene("controls-binding", Layout::Page(controls_page(&[]))).on("gas"));
    out.push(
        scene("devices-1", Layout::Page(controls_page(&["new", "part", "ready", "away"])))
            .at(parts::device_button_id("part", 0)),
    );
    out.push(
        scene("devices-2", Layout::Page(controls_page(&["ignored", "other", "unknown"])))
            .at(parts::device_button_id("unknown", 1)),
    );
    out.push(scene("side-esc", esc()).on("volume"));
    out.push(scene("side-slots", save_slots()).at(parts::slot_id("slot1")));
    out.push(scene("side-cheats", cheats()).on("time"));
    out.push(scene("dock-light", dock(dock_cells(), true, 1, false)).on("black"));
    out.push(scene("dock-rendering", dock(rendering_cells(), false, 4, false)).on("edges"));
    out.push(scene("dock-hidden", dock(Vec::new(), false, 1, true)).keys());
    let mut lists = dock_cells();
    lists.push(Row::list("res", "Render resolution", &["Screen", "a", "b", "c", "d", "e", "f"], 0));
    lists.push(presets());
    out.push(scene("dock-list", dock(lists, false, 1, false)).on("res"));
    out.push(scene("steps-calibrate", calibrate()).at(steps::button_id(0)));
    out.push(scene("steps-over", over_picture(0, None)).on("picture"));
    out.push(scene("steps-over-shape", over_picture(2, None)).on("wide"));
    out.push(scene("steps-over-wait", over_picture(0, Some("Loading the game"))).on("picture"));
    out.push(scene("steps-report", report()).on("log"));
    out.push(scene("steps-text", report()).at(steps::text_id("report")));
    out.push(scene("over-save-for", Layout::Page(picture_page())).on("black").over(save_for()));
    let mut list = scene("over-list", Layout::Page(page(0, states("list", &samples()[3].1)))).on("focused");
    list.open = Some(("focused".into(), false));
    out.push(list);
    let mut options = scene("over-options", Layout::Page(controls_page(&[]))).on("gas");
    options.open = Some(("gas".into(), true));
    out.push(options);
    out.push(scene("over-search", Layout::Page(picture_page())).on("black").keys().over(search()));
    out.push(scene("over-question", Layout::Page(picture_page())).on("black").over(question()));
    let mut toasts = scene("toasts", Layout::Page(picture_page())).on("black");
    toasts.toasts = vec![
        toast("Saved", "for Driving games (6). 3 games keep their own.", Some("Undo")),
        toast("New controller:", "Sample wheel needs setting up. Open Settings, then Controls.", None),
        toast("Failed:", "the folder could not be written.", None),
    ];
    out.push(toasts);
    out.extend(keyboards());
    out
}

/// The on-screen keyboard over a side panel: its three pages, the old name
/// selected, capitals pressed and a name at the limit.
fn keyboards() -> Vec<Scene> {
    let up = |name: &str, page: usize, text: &str, selected: bool, shift: bool| {
        let row = Row::text("name", "Your name", "Sample").keyboard(16);
        let panel = SidePanel {
            game: GAME.into(),
            heading: "Play together".into(),
            blocks: vec![entries(vec![Row::link("host", "Host a network game", "")]), entries(vec![row])],
            ..SidePanel::default()
        };
        let mut s = scene(name, Layout::Side(panel)).on("name");
        let mut board = Board::new("name", "Your name", text, 16);
        (board.page, board.selected, board.shift) = (page, selected, shift);
        s.board = Some(board);
        s
    };
    vec![
        up("keyboard-letters", 0, "Alex", false, false),
        up("keyboard-capitals", 0, "Sample", true, false),
        up("keyboard-symbols", 1, "Alex ", false, false),
        up("keyboard-accents", 2, "Zoë", false, true),
        up("keyboard-full", 0, "WWWWWWWWWWWWWWWW", false, false).keys(),
    ]
}

fn start_page(scanning: bool) -> StartPage {
    let rows = match scanning {
        true => Vec::new(),
        false => entries(vec![
            Row::link("choose", "Choose folder", "").help(""),
            Row::link("again", "Look again", "~/games").help(""),
            Row::link("quit", "Quit", "").help(""),
        ]),
    };
    StartPage {
        logo: Some(PICTURE),
        open: !scanning,
        heading: if scanning { "Looking for games" } else { "Where are your games?" }.into(),
        lead: vec![("In ".into(), false), ("/home/you/games".into(), true)],
        rows,
        progress: scanning.then(|| Progress {
            fraction: 0.6,
            count: "File 39 of 63".into(),
            note: "Reading sample.zip".into(),
        }),
        back: if scanning { "Stop" } else { "Quit" }.into(),
    }
}

fn folders_page() -> Page {
    let rows = vec![
        Row::link("up", "Up to /home/you", "").help("This folder."),
        Row::link("sets", "sets", "looks like 31 games").help("Looks like 31 games: Sample Racer and 30 more."),
    ];
    Page {
        heading: "Choose the folder".into(),
        groups: vec![group("/home/you/games", rows), group("Places", vec![Row::link("home", "Home", "")])],
        actions: vec![(Press::SaveFor, "Use this folder".into()), (Press::Extra, "Type a path".into())],
        ..Page::default()
    }
}

/// The launcher's views, on made-up games.
fn launcher() -> Vec<Scene> {
    let of = |name: &str, front: fn(TextureId) -> Front| {
        let mut s = scene(name, Layout::Under);
        s.front = Some(front);
        s
    };
    vec![
        of("launcher-channel", |t| channel(t, true, "Sample Racer", None)),
        of("launcher-channel-preparing", |t| channel(t, true, "Sample Racer", Some(0.4))),
        of("launcher-channel-no-artwork", |t| {
            channel(t, false, "Sample Speedway Championship: The Very Long Twin Edition", None)
        }),
        of("launcher-wall-100", |t| wall(t, 100, 100, 0)),
        of("launcher-wall-filtered", |t| wall(t, 27, 100, 2)),
        of("launcher-wall-board", |t| boards(wall(t, 14, 100, 2), None)),
        of("launcher-wall-panel", |t| boards(wall(t, 14, 100, 2), Some(1))),
        of("launcher-wall-8", |t| wall(t, 8, 8, 0)),
        of("launcher-wall-3", |t| wall(t, 3, 3, 0)),
        of("launcher-wall-1", |t| wall(t, 1, 1, 0)),
        of("launcher-wall-scrolling", |t| wall(t, 400, 400, 0)),
        of("launcher-players-new-controller", |t| {
            let mut front = channel(t, true, "Sample Racer", None);
            front.toast = Some(new_controller());
            let cap = super::super::hints::undo_cap(true);
            front.hints.push(FrontHint { cap, what: "Players".into(), spare: false, press: Nav::View });
            front
        }),
    ]
}

/// The note of a controller that has come.
pub(super) fn new_controller() -> Toast {
    Toast {
        id: "new-controller".into(),
        word: "New controller:".into(),
        text: "DualSense".into(),
        button: Some(super::super::hints::PLAYERS.into()),
    }
}

fn front(tab: usize, who: String, body: Body) -> Front {
    let hint = |cap, what: &str| FrontHint { cap, what: what.into(), spare: false, press: Nav::Accept };
    let mut hints = vec![
        hint(Cap::Key("D-pad"), "Move"),
        hint(Cap::A, "Play"),
        hint(Cap::X, "More"),
        hint(Cap::Y, "Continue Sample Racer"),
        hint(Cap::Key("Start"), "Settings"),
        hint(Cap::B, "Quit"),
    ];
    hints[0].spare = true;
    let beside = Vec::new();
    Front {
        toast: None,
        logo: None,
        place: tab,
        who,
        filtered: false,
        banner: None,
        hints,
        covered: false,
        dim: false,
        body,
        beside,
    }
}

/// The Library with boards to filter by, the second ticked.
fn boards(mut front: Front, panel: Option<usize>) -> Front {
    if let Body::Wall(w) = &mut front.body {
        let board = |(i, games)| crate::kit::front::Board { name: format!("Model {}", i + 2), games, on: i == 1 };
        w.boards = [13, 14].into_iter().enumerate().map(board).collect();
        w.panel = panel;
    }
    front
}

/// Every third game has no cover.
fn wall(picture: TextureId, shown: usize, of: usize, filter: usize) -> Front {
    let tile = |i: usize| match i % 3 {
        2 => Tile { art: Some(picture), title: Some(format!("Sample Speedway Championship {i}")), note: "1996".into() },
        _ => Tile { art: Some(picture), ..Tile::default() },
    };
    let who = match shown == of {
        true => format!("{of} game{}", if of == 1 { "" } else { "s" }),
        false => format!("{shown} of {of} games"),
    };
    let wall = Wall {
        filters: ["All", "Recent", "Racing", "Fighting", "Shooting", "Sports"].map(String::from).into(),
        filter,
        tiles: (0..shown).map(tile).collect(),
        cursor: 2.min(shown - 1),
        line: ("Sample Speedway Championship".into(), "Model 2A · 1996 · Racing · 3 versions".into()),
        first_row: 0,
        away: false,
        boards: Vec::new(),
        panel: None,
    };
    front(1, who, Body::Wall(wall))
}

fn channel(picture: TextureId, art: bool, title: &str, busy: Option<f32>) -> Front {
    let item = |title: &str| Item {
        set: "sample",
        title: title.into(),
        poster: art.then_some(picture),
        titled: art.then_some(picture),
        blur: art.then_some(picture),
        stand_in: !art,
    };
    let channel = Channel {
        aspect: 4.0 / 3.0,
        row: vec![(-1, item("Sample Fighter")), (0, item(title)), (1, item("Sample Gunner"))],
        progress: busy,
        title: title.into(),
        facts: "Model 2A · 1996 · Racing · Wheel and pedals".into(),
        left_off: Some(LeftOff {
            head: "You left off 2 hours ago".into(),
            line: "Today 14:02 · Revision B".into(),
            picture: Some(picture),
        }),
        version: Some(("1 of 3".into(), "Revision B · Prototype".into())),
        shown: 1.0,
        ..Channel::default()
    };
    front(0, "3 of 96".into(), Body::Channel(Box::new(channel)))
}

/// The Players page as the screen itself says it, in each state.
fn players() -> Vec<Scene> {
    let seats = |(name, screen): (&str, Screen)| {
        let mut s = scene(name, screen.layout);
        s.screen.over = screen.over;
        s.focus = Some(super::super::seats::go_id());
        s.pad = crate::launcher::players_sample_pad(name);
        s
    };
    let mut out: Vec<Scene> = crate::launcher::players_samples().into_iter().map(seats).collect();
    // The box over a game that has lost a controller, gone and back.
    for (name, back) in [("players-lost", false), ("players-lost-back", true)] {
        let now = std::time::Instant::now();
        let mut lost = crate::lost::LostBox::new(vec![1], vec!["DualShock 4".into()], now);
        if back {
            lost.update(Vec::new(), Vec::new(), now);
        }
        let screen = lost.screen("L1 and R1");
        let mut s = scene(name, screen.layout);
        s.screen.over = screen.over;
        s.pad = crate::launcher::players_sample_pad("players-ps-");
        out.push(s);
    }
    // The corner notices of a game, as the menu words them.
    for (name, text) in [
        ("players-notice-new-controller", "New controller: DualSense. For a second player, pause and choose Players."),
        ("players-notice-start", "Player 1: mouse and keyboard. Player 2: DualShock 4. Kept for light gun games."),
    ] {
        let mut s = scene(name, Layout::Under);
        s.toasts = vec![Toast { id: name.into(), word: String::new(), text: text.into(), button: None }];
        out.push(s);
    }
    out
}
