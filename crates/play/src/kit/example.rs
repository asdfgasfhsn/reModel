//! The page of docs/ui-kit.md, compiled and run.

use crate::kit::spec::*;
use crate::kit::{Event, Input, Kit, Layout, Screen, Toast, Value};

struct Sound {
    music: f32,
    mute: bool,
    output: usize,
}

fn screen(s: &Sound) -> Screen {
    let volume = Slider { min: 0.0, max: 100.0, step: 5.0, value: s.music, unit: "%".into(), ..Slider::default() };
    let rows = vec![
        Entry::Row(
            Row::new("music", "Music volume", Control::Slider(volume))
                .saved_per_game()
                .help("How loud the game's music is."),
        ),
        Entry::Row(Row::switch("mute", "Mute", ["Off", "On"], s.mute as usize).every_game().help("No sound at all.")),
        Entry::Row(
            Row::stepper("output", "Output", &["Stereo", "Mono", "Swapped"], s.output)
                .saved_per_game()
                .help("Which speaker gets what."),
        ),
    ];
    let page = Page {
        heading: "Settings".into(),
        sections: vec![Tab::new("Picture"), Tab::new("Sound")],
        section: 1,
        who: "Every game".into(),
        groups: vec![Group::new("Volume", rows)],
        ..Page::default()
    };
    Screen { layout: Layout::Page(page), over: None }
}

/// One frame; false: leave the page.
fn frame(kit: &mut Kit, ctx: &egui::Context, s: &mut Sound, pad: &[(crate::launcher::Nav, bool)]) -> bool {
    let shown = screen(s);
    let input = Input { pad, ..Input::default() };
    for event in kit.show(ctx, &shown, &input).events {
        match event {
            Event::Set(id, Value::Number(v)) if id == "music" => s.music = v,
            Event::Set(id, Value::Index(i)) if id == "mute" => s.mute = i == 1,
            Event::Set(id, Value::Index(i)) if id == "output" => s.output = i,
            Event::Remove(id) => {
                let toast = Toast { id: "saved".into(), word: "Removed".into(), text: id, button: Some("Undo".into()) };
                kit.toast(ctx, toast);
            }
            Event::Back => return false,
            _ => {}
        }
    }
    true
}

#[test]
fn the_documented_page_is_this_one_and_keeps_the_limits() {
    let doc = include_str!("../../../../docs/ui-kit.md");
    let code = include_str!("example.rs");
    let from = code.find("use crate").unwrap_or_default();
    let to = code.find("\n#[test]").unwrap_or_default();
    assert!(doc.contains(&code[from..to]), "docs/ui-kit.md and kit/example.rs differ");
    let mut s = Sound { music: 50.0, mute: false, output: 0 };
    assert_eq!(crate::kit::limits::problems(&[screen(&s)], &[]), Vec::<String>::new());
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    let mut kit = Kit::default();
    let mut shown = false;
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| shown = frame(&mut kit, ui.ctx(), &mut s, &[]));
    out.textures_delta.clear();
    assert!(shown);
}
