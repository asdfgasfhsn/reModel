//! `remodel bezel check PATH [--game SET]`: a bezel frame and its sidecar
//! read by the player's own code (`crates/bezel`), and what is wrong with
//! them said (docs/bezel-art.md, "Check it"). No ROM, no GPU. Exit 0: no
//! errors; 1: a frame has errors; 2: the command was misused.
//!
//! `remodel bezel import PATH ...` converts a RetroArch overlay the user
//! has into a frame (docs/bezels.md, "Bring a RetroArch overlay"); the same
//! exit codes (1: nothing written or the result has errors).

use std::path::PathBuf;
use std::process::ExitCode;

/// Exit 2: the command was used wrongly (exit 1 stays for a frame with errors).
fn misuse() -> ExitCode {
    ExitCode::from(2)
}

const USAGE: &str = "usage: remodel bezel check PATH [--game SET]\n       remodel bezel signals SET\n       remodel bezel import PATH [--game SET | --name NAME] [--out DIR] [--force] [--dry-run] [--fit-4x3]\n                            [--screen WxH] [--viewport X,Y,W,H]";

pub fn main(global_game: Option<&str>, args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("check") => check(global_game, &args[1..]),
        Some("signals") => signals(global_game, &args[1..]),
        Some("import") => import(global_game, &args[1..]),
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
    let table = romset::games::signals::parse(romset::games::signals_text(&romset::scopes::GameKey::of(game)))
        .unwrap_or_default();
    for n in table.provided() {
        println!("{n}");
    }
    ExitCode::SUCCESS
}

/// `import PATH [options]`: see `bezel::import`.
fn import(global_game: Option<&str>, args: &[String]) -> ExitCode {
    let mut o = bezel::import::Options { game: global_game.map(str::to_string), ..Default::default() };
    let mut out: Option<PathBuf> = None;
    let mut src: Option<PathBuf> = None;
    let mut it = args.iter();
    let want = |what: &str| eprintln!("error: {what}\n{USAGE}");
    while let Some(a) = it.next() {
        match a.as_str() {
            "--game" | "--name" | "--out" | "--screen" | "--viewport" => {
                let Some(v) = it.next() else {
                    want(&format!("{a} wants a value"));
                    return misuse();
                };
                match a.as_str() {
                    "--game" => o.game = Some(v.clone()),
                    "--name" => o.name = Some(v.clone()),
                    "--out" => out = Some(PathBuf::from(v)),
                    "--screen" => {
                        let n: Vec<usize> = v.split(['x', 'X']).filter_map(|p| p.trim().parse().ok()).collect();
                        if n.len() != 2 || n.contains(&0) {
                            want("--screen wants WIDTHxHEIGHT, e.g. 1920x1080");
                            return misuse();
                        }
                        o.screen = Some([n[0], n[1]]);
                    }
                    _ => {
                        let n: Vec<f64> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
                        if n.len() != 4
                            || v.split(',').count() != 4
                            || n[2] <= 0.0
                            || n[3] <= 0.0
                            || n.iter().any(|p| !p.is_finite())
                        {
                            want("--viewport wants X,Y,WIDTH,HEIGHT in screen pixels");
                            return misuse();
                        }
                        o.viewport = Some([n[0], n[1], n[2], n[3]]);
                    }
                }
            }
            "--force" => o.force = true,
            "--dry-run" => o.dry_run = true,
            "--fit-4x3" => o.fit_4x3 = true,
            p if !p.starts_with("--") && src.is_none() => src = Some(PathBuf::from(p)),
            _ => {
                want(&format!("unexpected `{a}`"));
                return misuse();
            }
        }
    }
    let Some(src) = src else {
        eprintln!("{USAGE}");
        return misuse();
    };
    if o.game.is_some() && o.name.is_some() {
        want("--game and --name both name the output: give one");
        return misuse();
    }
    let named = out.is_some();
    o.out = out.unwrap_or_else(|| crate::scene::data_dir().join("bezels"));
    // Said before anything is written: the default is the real bezels folder.
    println!(
        "output folder: {}{}",
        std::path::absolute(&o.out).unwrap_or_else(|_| o.out.clone()).display(),
        if named { "" } else { " (the bezels folder of the data folder; --out DIR writes elsewhere)" }
    );
    match bezel::import::import(&src, &o) {
        Ok(r) => {
            for n in &r.notes {
                println!("{n}");
            }
            println!(
                "window: x {}, y {}, {}x{} in a {}x{} image",
                r.window[0], r.window[1], r.window[2], r.window[3], r.size[0], r.size[1]
            );
            match r.report {
                Some(rep) => {
                    println!("{}", r.png.display());
                    print!("{}", rep.render());
                    if rep.errors() > 0 {
                        return ExitCode::FAILURE;
                    }
                }
                None => println!("(dry run: nothing written)"),
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
