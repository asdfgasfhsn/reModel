//! `remodel bezel check PATH [--game SET]`: a bezel frame and its sidecar
//! read by the player's own code (`crates/bezel`), and what is wrong with
//! them said (docs/bezel-art.md, "Check it"). With `--placement WxH` it
//! prints instead, as JSON, where the player draws the frame, picture, lamps
//! and images in a window of that size (`bezel::layout`, the player's own
//! layout code). No ROM, no GPU. Exit 0: no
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

const USAGE: &str = "usage: remodel bezel check PATH [--game SET] [--placement WxH [--aspect fit|4:3|16:9|N] [--wide made|stretch|frame|hide]]\n       remodel bezel signals SET\n       remodel bezel import PATH [--game SET | --name NAME] [--out DIR] [--force] [--dry-run] [--fit-4x3]\n                            [--screen WxH] [--viewport X,Y,W,H]";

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
    let (mut screen, mut aspect, mut wide) = (None, None::<String>, None::<String>);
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
            "--placement" | "--aspect" | "--wide" => {
                let Some(v) = it.next() else {
                    eprintln!("error: {a} wants a value\n{USAGE}");
                    return misuse();
                };
                match a.as_str() {
                    "--placement" => match parse_size(v) {
                        Some(sz) => screen = Some(sz),
                        None => {
                            eprintln!("error: --placement wants WIDTHxHEIGHT, e.g. 1920x1080\n{USAGE}");
                            return misuse();
                        }
                    },
                    "--aspect" => aspect = Some(v.clone()),
                    _ => wide = Some(v.clone()),
                }
            }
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
    if screen.is_none() && (aspect.is_some() || wide.is_some()) {
        eprintln!("error: --aspect and --wide go with --placement WxH\n{USAGE}");
        return misuse();
    }
    if let Some(sz) = screen {
        if paths.len() != 1 {
            eprintln!("error: --placement takes one frame\n{USAGE}");
            return misuse();
        }
        return match placement_json(&paths[0], sz, aspect.as_deref(), wide.as_deref()) {
            Ok(j) => {
                println!("{j}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                misuse()
            }
        };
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

fn parse_size(v: &str) -> Option<[u32; 2]> {
    let n: Vec<u32> = v.split(['x', 'X']).filter_map(|p| p.trim().parse().ok()).collect();
    (n.len() == 2 && v.split(['x', 'X']).count() == 2 && !n.contains(&0)).then(|| [n[0], n[1]])
}

/// Where the player draws `frame` in a `size` window, as JSON (all in window pixels): the
/// frame's outer rectangle, the game picture, each lamp and image (a lamp the picture
/// overlaps is cut as the player cuts it). `aspect` is the player's Aspect row: `fit` (the
/// window's shape within the views the player has), `4:3`, `16:9`, or a number. Wings and the
/// marquee are not laid out here (`wings` says when the frame has them and the picture is
/// held to the stretch limit, where the player would draw them): a lamp on a wing is listed
/// in `wing_boxes` and not placed.
fn placement_json(
    frame: &std::path::Path,
    size: [u32; 2],
    aspect: Option<&str>,
    wide: Option<&str>,
) -> Result<String, String> {
    use bezel::layout::{fit_for, layout, outside, picture_top, Fit, Wide, PARKED, PICTURE_ASPECTS as AS};
    use serde_json::{json, Map, Value};
    let (art, side) = bezel::frame::load_art(frame)?;
    let (w, h) = (size[0] as f32, size[1] as f32);
    let window = w / h;
    let pa = match aspect.unwrap_or("fit") {
        "fit" => window.clamp(AS.0, AS.1),
        "4:3" => AS.0,
        "16:9" => window.clamp(AS.0, (16.0f32 / 9.0).min(AS.1)),
        n => n
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.1 && *v < 20.0)
            .ok_or("--aspect wants fit, 4:3, 16:9 or a number")?,
    };
    let wide = match wide {
        None => Wide::default(),
        Some(v) => Wide::parse(v).ok_or("--wide wants made, stretch, frame or hide")?,
    };
    let rect = |r: [f32; 4]| json!({ "x": round2(r[0]), "y": round2(r[1]), "w": round2(r[2]), "h": round2(r[3]) });
    let mut o = Map::new();
    o.insert("screen".into(), json!({ "w": size[0], "h": size[1] }));
    o.insert("picture_aspect".into(), json!(round2(pa)));
    o.insert("wide".into(), json!(wide.name()));
    let Some((fit, aspect)) = fit_for(&art.win, side.stretch, wide, pa) else {
        o.insert("fit".into(), Value::Null);
        return Ok(Value::Object(o).to_string());
    };
    let fit_name = match fit {
        Fit::Made => "made",
        Fit::Stretch => "stretch",
        Fit::Procedural => "plain",
    };
    o.insert("fit".into(), json!(fit_name));
    o.insert("capped".into(), json!(aspect < pa - 1e-3));
    let l = layout(&art, fit, w, h, aspect);
    let pic = picture_top(&art, fit, size[0], size[1], aspect, 0.0).map(|v| v as f32);
    o.insert("frame".into(), rect(l.fr));
    o.insert("picture".into(), rect(pic));
    let mut wing_boxes = Vec::new();
    let mut put = |boxes: &[(String, [f32; 4], Option<usize>)], cut: bool| {
        let mut out = Map::new();
        let art_boxes: Vec<[f32; 4]> = boxes.iter().filter(|b| b.2.is_none()).map(|b| b.1).collect();
        let placed = if fit == Fit::Procedural { Vec::new() } else { l.place(art.size, &art_boxes) };
        let mut it = placed.into_iter();
        for (name, _, wing) in boxes {
            if wing.is_some() {
                wing_boxes.push(name.clone());
            } else if let Some(r) = it.next() {
                let r = if cut { outside(r, pic) } else { r };
                if r != PARKED {
                    out.insert(name.clone(), rect(r));
                }
            }
        }
        Value::Object(out)
    };
    let lamps: Vec<_> = side.spec.lamps.iter().map(|l| (l.name.clone(), l.rect, l.wing)).collect();
    let images: Vec<_> = side.spec.images.iter().map(|i| (i.name.clone(), i.rect, i.wing)).collect();
    let (lamps, images) = (put(&lamps, true), put(&images, false));
    o.insert("lamps".into(), lamps);
    o.insert("images".into(), images);
    o.insert("wing_boxes".into(), json!(wing_boxes));
    o.insert(
        "wings".into(),
        json!(aspect < pa - 1e-3 && (side.wings.iter().any(|w| w.is_some()) || side.marquee.is_some())),
    );
    Ok(Value::Object(o).to_string())
}

fn round2(v: f32) -> f64 {
    (v as f64 * 100.0).round() / 100.0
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A 400x300 frame with a 4:3 window (100,50,200x150) and two lamps beside it, in a scratch folder.
    fn frame(name: &str, txt: &str) -> PathBuf {
        let d =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/test-bezel-placement").join(name);
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut px = vec![255u8; 400 * 300 * 4];
        for y in 50..200 {
            for x in 100..300 {
                px[(y * 400 + x) * 4 + 3] = 0;
            }
        }
        let p = d.join("f.png");
        std::fs::write(&p, png::encode_rgba(400, 300, &px)).unwrap();
        std::fs::write(d.join("f.txt"), txt).unwrap();
        p
    }

    fn json(p: &std::path::Path, size: [u32; 2], aspect: Option<&str>, wide: Option<&str>) -> serde_json::Value {
        serde_json::from_str(&placement_json(p, size, aspect, wide).unwrap()).unwrap()
    }

    const TXT: &str = "window = 100,50,200,150\nlamp = a 10,60,20,40 #ff0000\nlamp = b 370,60,20,40 #ff0000\nlamp = hid 150,100,10,10 #ff0000\n";

    #[test]
    fn a_frame_in_a_window_of_its_own_shape_is_scaled_and_centred() {
        let p = frame("made", TXT);
        let j = json(&p, [800, 600], Some("4:3"), None);
        assert_eq!(j["fit"], "made");
        assert_eq!(j["frame"], serde_json::json!({ "x": 0.0, "y": 0.0, "w": 800.0, "h": 600.0 }));
        assert_eq!(j["picture"], serde_json::json!({ "x": 200.0, "y": 100.0, "w": 400.0, "h": 300.0 }));
        assert_eq!(j["lamps"]["a"], serde_json::json!({ "x": 20.0, "y": 120.0, "w": 40.0, "h": 80.0 }));
        // A lamp inside the picture is not drawn.
        assert!(j["lamps"].get("hid").is_none());
    }

    #[test]
    fn a_wide_picture_stretches_the_frame_or_gets_a_plain_one_or_none() {
        let p = frame("wide", TXT);
        let s = json(&p, [1920, 1080], None, Some("stretch"));
        assert_eq!(s["fit"], "stretch");
        assert_eq!(s["capped"], false);
        assert!(s["picture"]["w"].as_f64().unwrap() / s["picture"]["h"].as_f64().unwrap() > 1.7);
        let plain = json(&p, [1920, 1080], None, Some("frame"));
        assert_eq!(plain["fit"], "plain");
        assert_eq!(plain["lamps"], serde_json::json!({}));
        assert!(json(&p, [1920, 1080], None, Some("hide"))["fit"].is_null());
        // Past the limit the picture is held to it.
        assert_eq!(json(&p, [3840, 1080], None, Some("stretch"))["capped"], true);
    }

    #[test]
    fn bad_options_are_refused() {
        let p = frame("bad", TXT);
        assert!(placement_json(&p, [800, 600], Some("wide"), None).is_err());
        assert!(placement_json(&p, [800, 600], None, Some("zoom")).is_err());
        assert_eq!(parse_size("1920x1080"), Some([1920, 1080]));
        assert_eq!(parse_size("1920"), None);
        assert_eq!(parse_size("0x5"), None);
        assert_eq!(parse_size("1x2x3"), None);
    }
}
