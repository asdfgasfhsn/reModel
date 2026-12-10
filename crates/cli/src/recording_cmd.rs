//! `remodel recording info|from-tour|to-tour` and `remodel replay FILE`
//! (docs/replay.md): a session as a `.rmrec` text file, and its exact
//! replay: no window, no GPU, the recorded input bytes frame by frame,
//! every recorded state hash checked.

use crate::tour;
use model2::recording::{Length, Recording};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage:
  remodel recording info FILE
  remodel --game G recording from-tour TOUR [--tours FILE]... [--file FILE] [--hash HEX]
  remodel --game G --input SCRIPT recording from-tour --frames N|--steps N [--name NAME] [--file FILE] [--hash HEX]
  remodel recording to-tour FILE [--label NAME] [--file FILE]
  remodel replay FILE [--rom DIR]";

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("error: {msg}");
    ExitCode::FAILURE
}

pub fn read(path: &Path) -> Result<Recording, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Recording::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn build_line() -> String {
    format!("remodel {}", remodel_version::VERSION)
}

pub fn main(o: &crate::Opts) -> ExitCode {
    let mut args = o.args[1..].to_vec();
    let verb = if args.is_empty() { String::new() } else { args.remove(0) };
    match verb.as_str() {
        "info" => match args.as_slice() {
            [f] => match read(Path::new(f)) {
                Ok(r) => {
                    print!("{}", r.info());
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            },
            _ => {
                eprintln!("{USAGE}");
                ExitCode::FAILURE
            }
        },
        "from-tour" => from_tour(o, args),
        "to-tour" => to_tour(args),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::FAILURE
        }
    }
}

fn from_tour(o: &crate::Opts, mut args: Vec<String>) -> ExitCode {
    let out = tour::take_opt(&mut args, "--file").map(PathBuf::from);
    let hash = tour::take_opt(&mut args, "--hash");
    let name = tour::take_opt(&mut args, "--name");
    let frames = tour::take_opt(&mut args, "--frames");
    let steps = tour::take_opt(&mut args, "--steps");
    let mut tours = Vec::new();
    while let Some(t) = tour::take_opt(&mut args, "--tours") {
        tours.push(PathBuf::from(t));
    }
    let game = match romset::games::find(&o.game_id) {
        Ok(g) => g,
        Err(e) => return fail(e),
    };
    let num = |s: &str| s.parse::<u64>().ok().filter(|&n| n > 0);
    let (label, script, length) = match (args.as_slice(), &o.input) {
        ([label], None) => {
            let tours = match tour::load_paths(game, &tours) {
                Ok(t) => t,
                Err(e) => return fail(e),
            };
            let Some(t) = tours.iter().find(|t| t.label == *label) else {
                let all: Vec<&str> = tours.iter().map(|t| t.label.as_str()).collect();
                return fail(format!("no tour {label} for {}{}", game.id, tour::near(label, &all)));
            };
            let (script, poked) = match tour::build_script(game, &tours, label) {
                Ok(s) => s,
                Err(e) => return fail(e),
            };
            if poked {
                return fail(format!("tour {label} pokes RAM (a cheat): a recording holds input bytes only"));
            }
            if !t.marks.is_empty() {
                eprintln!("note: the tour's marks are not part of a recording");
            }
            let length = match t.length {
                tour::Length::Frames(n) => Length::Frames(n),
                tour::Length::Steps(n) => Length::Steps(n),
            };
            (label.clone(), script, length)
        }
        ([], Some(input)) => {
            let script = match model2::input::InputScript::parse(input, &game.controls) {
                Ok(s) => s,
                Err(e) => return fail(format!("--input: {e}")),
            };
            let length = match (frames.as_deref().map(num), steps.as_deref().map(num)) {
                (Some(Some(n)), None) => Length::Frames(n),
                (None, Some(Some(n))) => Length::Steps(n),
                _ => return fail("with --input, give the length as --frames N or --steps N"),
            };
            (name.unwrap_or_else(|| "recorded".into()), script, length)
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    let mut r = match Recording::from_script(game.id, &build_line(), &game.controls, &script, length) {
        Ok(r) => r,
        Err(e) => return fail(e),
    };
    if let Some(h) = hash {
        let h = match u64::from_str_radix(h.trim(), 16) {
            Ok(h) => h,
            Err(_) => return fail("--hash wants a state hash in hex"),
        };
        if let Some(e) = r.end.as_mut() {
            e.hash = Some(h);
        }
    }
    let path =
        out.unwrap_or_else(|| PathBuf::from("out").join(game.id).join("recordings").join(format!("{label}.rmrec")));
    if let Some(d) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        let _ = std::fs::create_dir_all(d);
    }
    if let Err(e) = std::fs::write(&path, r.text()) {
        return fail(format!("{}: {e}", path.display()));
    }
    println!("recording     {} ({} frames, {} input changes)", path.display(), r.frames(), r.inputs.len());
    ExitCode::SUCCESS
}

fn to_tour(mut args: Vec<String>) -> ExitCode {
    let label = tour::take_opt(&mut args, "--label");
    let out = tour::take_opt(&mut args, "--file").map(PathBuf::from);
    let [file] = args.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let rec = match read(Path::new(file)) {
        Ok(r) => r,
        Err(e) => return fail(e),
    };
    let game = match romset::games::find(&rec.game) {
        Ok(g) => g,
        Err(e) => return fail(format!("{file}: {e}")),
    };
    let label = label.unwrap_or_else(|| {
        Path::new(file)
            .file_stem()
            .map_or("recorded".into(), |s| s.to_string_lossy().into_owned())
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
            .collect()
    });
    let (line, guns) = match rec.to_tour(&label, &game.controls) {
        Ok(t) => t,
        Err(e) => return fail(format!("{file}: {e}")),
    };
    if guns {
        eprintln!("note: this game has a light gun: the tour line holds its buttons, not its aim");
    }
    match out {
        Some(p) => {
            let text = format!(
                "# From a recording by `remodel recording to-tour` ({}); run with\n# remodel --game {} tour run {label} --tours {}\n{line}\n",
                rec.game,
                rec.game,
                p.display()
            );
            if let Err(e) = std::fs::write(&p, text) {
                return fail(format!("{}: {e}", p.display()));
            }
            println!("tour          {}", p.display());
        }
        None => println!("{line}"),
    }
    ExitCode::SUCCESS
}
