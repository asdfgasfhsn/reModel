//! `remodel bezel check PATH [--game SET]`: a bezel frame and its sidecar
//! read by the player's own code (`crates/bezel`), and what is wrong with
//! them said (docs/bezel-art.md, "Check it"). No ROM, no GPU. Exit 0: no
//! errors; 1: a frame has errors; 2: the command was misused.

use std::path::PathBuf;
use std::process::ExitCode;

/// Exit 2: the command was used wrongly (exit 1 stays for a frame with errors).
fn misuse() -> ExitCode {
    ExitCode::from(2)
}

const USAGE: &str = "usage: remodel bezel check PATH [--game SET]\n       remodel bezel signals SET";

pub fn main(global_game: Option<&str>, args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("check") => check(global_game, &args[1..]),
        Some("signals") => signals(global_game, &args[1..]),
        _ => {
            eprintln!("{USAGE}");
            misuse()
        }
    }
}

fn check(global_game: Option<&str>, args: &[String]) -> ExitCode {
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut game = global_game.map(str::to_string);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--game" => match it.next() {
                Some(g) => game = Some(g.clone()),
                None => {
                    eprintln!("error: --game wants a set name\n{USAGE}");
                    return misuse();
                }
            },
            p if !p.starts_with("--") => paths.push(PathBuf::from(p)),
            _ => {
                eprintln!("error: unexpected `{a}`\n{USAGE}");
                return misuse();
            }
        }
    }
    if paths.is_empty() {
        eprintln!("{USAGE}");
        return misuse();
    }
    let mut failed = false;
    for p in &paths {
        let r = bezel::check::check(p, game.as_deref());
        println!("{}", p.display());
        print!("{}", r.render());
        failed |= r.errors() > 0;
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// `signals SET`: one line a signal the game's table provides (the controls'
/// `input.*` are in every game and not listed), for the frame tools.
fn signals(global_game: Option<&str>, args: &[String]) -> ExitCode {
    let Some(set) = args.first().map(String::as_str).or(global_game) else {
        eprintln!("{USAGE}");
        return misuse();
    };
    let game = match romset::games::find(set) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("error: {e}");
            return misuse();
        }
    };
    let table = romset::games::signals::parse(romset::games::signals_text(game)).unwrap_or_default();
    for n in table.provided() {
        println!("{n}");
    }
    ExitCode::SUCCESS
}
