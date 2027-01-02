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

const USAGE: &str = "usage: remodel bezel check PATH [--game SET] [--placement WxH [--aspect fit|4:3|16:9|N] [--wide follow|made|frame|hide] [--fill auto|dark|spill|wings]]\n       remodel bezel signals SET\n       remodel bezel import PATH [--game SET | --name NAME] [--out DIR] [--force] [--dry-run] [--fit-4x3]\n                            [--screen WxH] [--viewport X,Y,W,H]";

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
    let mut game = None::<String>;
    let (mut size, mut aspect, mut wide, mut fill) = (None, None::<String>, None::<String>, None::<String>);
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
            "--placement" | "--aspect" | "--wide" | "--fill" => {
                let Some(v) = it.next() else {
                    eprintln!("error: {a} wants a value\n{USAGE}");
                    return misuse();
                };
                match a.as_str() {
                    "--placement" => match parse_size(v) {
                        Some(sz) => size = Some(sz),
                        None => {
                            eprintln!("error: --placement wants WIDTHxHEIGHT, e.g. 1920x1080\n{USAGE}");
                            return misuse();
                        }
                    },
                    "--aspect" => aspect = Some(v.clone()),
                    "--wide" => wide = Some(v.clone()),
                    _ => fill = Some(v.clone()),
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
    let Some(size) = size else {
        if aspect.is_some() || wide.is_some() || fill.is_some() {
            eprintln!("error: --aspect, --wide and --fill go with --placement WxH\n{USAGE}");
            return misuse();
        }
        let game = game.or_else(|| global_game.map(str::to_string));
        let mut failed = false;
        for p in &paths {
            let r = bezel::check::check(p, game.as_deref());
            println!("{}", p.display());
            print!("{}", r.render());
            failed |= r.errors() > 0;
        }
        return if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS };
    };
    if paths.len() != 1 {
        eprintln!("error: --placement takes one frame\n{USAGE}");
        return misuse();
    }
    if game.is_some() {
        eprintln!("error: --game has no use with --placement (a frame's layout does not depend on the game)\n{USAGE}");
        return misuse();
    }
    // Every option is validated before the frame is read.
    let opts = match Placement::parse(size, aspect.as_deref(), wide.as_deref(), fill.as_deref()) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("error: {e}\n{USAGE}");
            return misuse();
        }
    };
    match placement_json(&paths[0], &opts) {
        Ok(j) => {
            println!("{j}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn parse_size(v: &str) -> Option<[u32; 2]> {
    let n: Vec<u32> = v.split(['x', 'X']).filter_map(|p| p.trim().parse().ok()).collect();
    (n.len() == 2 && v.split(['x', 'X']).count() == 2 && !n.contains(&0)).then(|| [n[0], n[1]])
}

/// What `--placement` is asked: the window, and the player's rows that shape the layout.
struct Placement {
    size: [u32; 2],
    /// The Aspect row: a rule, or a number (not clamped to the player's range).
    aspect: Result<bezel::layout::AspectRule, f32>,
    wide: bezel::layout::Wide,
    /// The Side fill row (None is Auto).
    fill: Option<bezel::sidecar::Fill>,
}

impl Placement {
    fn parse(
        size: [u32; 2],
        aspect: Option<&str>,
        wide: Option<&str>,
        fill: Option<&str>,
    ) -> Result<Placement, String> {
        use bezel::layout::{AspectRule, Wide};
        let aspect = match aspect.unwrap_or("fit") {
            "fit" => Ok(AspectRule::Fit),
            "4:3" => Ok(AspectRule::Four3),
            "16:9" => Ok(AspectRule::Wide169),
            n => Err(n
                .parse::<f32>()
                .ok()
                .filter(|v| v.is_finite() && *v > 0.1 && *v < 20.0)
                .ok_or("--aspect wants fit, 4:3, 16:9 or a number")?),
        };
        let wide = match wide {
            None => Wide::default(),
            Some(v) => Wide::parse(v).ok_or("--wide wants follow, made, frame or hide (stretch reads as follow)")?,
        };
        // The player's `bezel_fill` values (`glow` is the Side fill row's label for `spill`).
        let fill = match fill.unwrap_or("auto") {
            "auto" => None,
            "glow" => Some(bezel::sidecar::Fill::Spill),
            v => Some(bezel::sidecar::Fill::parse(v).ok_or("--fill wants auto, dark, spill (glow) or wings")?),
        };
        Ok(Placement { size, aspect, wide, fill })
    }
}

/// Where the player draws `frame` (the image, or its `.txt`) in a window, as JSON (all in window
/// pixels): the frame's outer rectangle, the game picture, each lamp and image (a lamp the picture
/// overlaps is cut as the player cuts it). The marquee's offset is the player's (`top`); the
/// wings and the marquee are not drawn into rectangles: `wings` and `marquee` say when the
/// player would draw them, and a lamp or image on a wing is listed in `wing_boxes`, not placed.
fn placement_json(frame: &std::path::Path, o: &Placement) -> Result<String, String> {
    use bezel::layout::{
        asks_to_fill, fit_follow, held_short, layout_top, marquee_top, outside, picture_top, wings_drawn, Fit, PARKED,
    };
    use bezel::sidecar::Fill;
    use serde_json::{json, Map, Value};
    let frame = if frame.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt")) {
        bezel::names::EXTENSIONS
            .iter()
            .map(|e| frame.with_extension(e))
            .find(|p| p.is_file())
            .ok_or_else(|| format!("{}: no png, webp, jpg or jpeg with this name beside it", frame.display()))?
    } else {
        frame.to_path_buf()
    };
    let (art, side, _) = bezel::frame::load_art_notes(&frame)?;
    let dir = frame.parent().unwrap_or(std::path::Path::new("."));
    let (w, h) = (o.size[0] as f32, o.size[1] as f32);
    let window = w / h;
    let (lo, hi) = bezel::layout::PICTURE_ASPECTS;
    let pa = match o.aspect {
        Ok(rule) => rule.picture(window, lo, hi),
        Err(n) => n,
    };
    let rect = |r: [f32; 4]| json!({ "x": round2(r[0]), "y": round2(r[1]), "w": round2(r[2]), "h": round2(r[3]) });
    let mut j = Map::new();
    j.insert("screen".into(), json!({ "w": o.size[0], "h": o.size[1] }));
    j.insert("picture_aspect".into(), json!(round2(pa)));
    j.insert("wide".into(), json!(o.wide.name()));
    let solve = matches!(o.aspect, Ok(bezel::layout::AspectRule::Fit));
    let Some((fit, aspect, asked)) = fit_follow(&art, o.wide, pa, solve, (o.size[0], o.size[1])) else {
        j.insert("fit".into(), Value::Null);
        return Ok(Value::Object(j).to_string());
    };
    let fit_name = match fit {
        Fit::Made => "made",
        Fit::Procedural => "plain",
        Fit::Follow => "follow",
    };
    j.insert("fit".into(), json!(fit_name));
    let capped = held_short(&art, aspect, asked);
    j.insert("capped".into(), json!(capped));

    // The wings and the marquee, as the player loads them (same files, shape checks and scaling).
    let wing_loaded =
        side.wings.iter().flatten().any(|wg| bezel::frame::load_extra(dir, &wg.file, bezel::frame::WING_SHAPE).is_ok());
    let marquee = side
        .marquee
        .as_deref()
        .and_then(|m| bezel::frame::load_extra(dir, m, bezel::frame::MARQUEE_SHAPE).ok())
        .map(|(p, _)| p.size);
    let fill_wings = Fill::resolve(o.fill, side.wide, wing_loaded, false) == Fill::Wings;
    let wings = fill_wings && wings_drawn(&art, fit, o.size[0], o.size[1], aspect, capped);
    let fills = asks_to_fill(pa, solve, (o.size[0], o.size[1]));
    let top = marquee_top(&art, fit, (o.size[0], o.size[1]), aspect, capped, fills, fill_wings, marquee);
    j.insert("wings".into(), json!(wings));
    j.insert("marquee".into(), json!(top >= 1.0));
    j.insert("top".into(), json!(top));

    let l = layout_top(&art, fit, w, h, aspect, top);
    let pic = picture_top(&art, fit, o.size[0], o.size[1], aspect, top).map(|v| v as f32);
    if fit == Fit::Follow {
        // How the window was widened: the art pixels added, the scale, and each row's pieces
        // (window x to art x; a column that runs backwards is a folded span).
        let (aw, ah) = (art.size[0] as f32, art.size[1] as f32);
        let e = (aspect * (art.win.y1 - art.win.y0) - (art.win.x1 - art.win.x0)).round();
        let rows: Vec<Value> = l
            .follow
            .iter()
            .map(|r| {
                json!({
                    "y": [round2(r.y[0]), round2(r.y[1])],
                    "art_y": [round2(r.v[0] * ah), round2(r.v[1] * ah)],
                    "edges": r.x.iter().zip(&r.u).map(|(x, u)| json!([round2(*x), round2(*u * aw)])).collect::<Vec<_>>(),
                })
            })
            .collect();
        j.insert(
            "extension".into(),
            json!({ "art_px": e, "scale": round2(l.fr[3] / ah), "window_shape": round2(aspect), "rows": rows }),
        );
    }
    j.insert("frame".into(), rect(l.fr));
    j.insert("picture".into(), rect(pic));
    let mut wing_boxes = Vec::new();
    let mut put = |boxes: &[(String, [f32; 4], Option<usize>)], cut: bool, images: bool| {
        let mut out = Map::new();
        let art_boxes: Vec<[f32; 4]> = boxes.iter().filter(|b| b.2.is_none()).map(|b| b.1).collect();
        let placed = if fit == Fit::Procedural {
            Vec::new()
        } else if images {
            l.place_images(art.size, &art_boxes)
        } else {
            l.place(art.size, &art_boxes)
        };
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
    let (lamps, images) = (put(&lamps, true, false), put(&images, false, true));
    j.insert("lamps".into(), lamps);
    j.insert("images".into(), images);
    j.insert("wing_boxes".into(), json!(wing_boxes));
    Ok(Value::Object(j).to_string())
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
    // A Model 2 game or variant, or a Model 3 set (`GameKey::of_set`).
    let key = match romset::games::find(set) {
        Ok(g) => romset::scopes::GameKey::of(g),
        Err(e) => match romset::scopes::GameKey::of_set(set) {
            Some(k) => k,
            None => {
                eprintln!("error: {e}");
                return misuse();
            }
        },
    };
    let table = romset::games::signals::parse(romset::games::signals_text(&key)).unwrap_or_default();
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

    /// A scratch folder that is removed when the test ends.
    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A 400x300 frame with a 4:3 window (100,50,200x150), its sidecar `txt`, and a wing
    /// (`Wing.png`, 60x360) and a marquee (`Sign.png`, 1000x100) beside it.
    fn frame(name: &str, txt: &str) -> (Dir, PathBuf) {
        frame_of(name, txt, (400, 300), (100, 50))
    }

    /// `frame` with art of `size` and its 200x150 window at `at`.
    fn frame_of(name: &str, txt: &str, size: (usize, usize), at: (usize, usize)) -> (Dir, PathBuf) {
        let ((w, h), (x0, y0)) = (size, at);
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../out/scratch/test-bezel-placement")
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut px = vec![255u8; w * h * 4];
        for y in y0..y0 + 150 {
            for x in x0..x0 + 200 {
                px[(y * w + x) * 4 + 3] = 0;
            }
        }
        let p = d.join("f.png");
        std::fs::write(&p, png::encode_rgba(w, h, &px)).unwrap();
        std::fs::write(d.join("f.txt"), txt).unwrap();
        std::fs::write(d.join("Wing.png"), png::encode_rgba(60, 360, &vec![200u8; 60 * 360 * 4])).unwrap();
        std::fs::write(d.join("Sign.png"), png::encode_rgba(1000, 100, &vec![200u8; 1000 * 100 * 4])).unwrap();
        (Dir(d), p)
    }

    fn opts(size: [u32; 2], aspect: Option<&str>, wide: Option<&str>, fill: Option<&str>) -> Placement {
        Placement::parse(size, aspect, wide, fill).unwrap()
    }

    fn json(p: &std::path::Path, size: [u32; 2], aspect: Option<&str>, wide: Option<&str>) -> serde_json::Value {
        json_fill(p, size, aspect, wide, None)
    }

    fn json_fill(
        p: &std::path::Path,
        size: [u32; 2],
        aspect: Option<&str>,
        wide: Option<&str>,
        fill: Option<&str>,
    ) -> serde_json::Value {
        serde_json::from_str(&placement_json(p, &opts(size, aspect, wide, fill)).unwrap()).unwrap()
    }

    const TXT: &str = "window = 100,50,200,150\nlamp = a 10,60,20,40 #ff0000\nlamp = b 370,60,20,40 #ff0000\nlamp = hid 150,100,10,10 #ff0000\n";

    /// A frame one art pixel short of the shape asked for is not held at a limit.
    #[test]
    fn a_width_about_a_pixel_short_is_not_capped() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/bezels/frames/vf2.webp");
        let j = json(&p, [1920, 1080], Some("16:9"), None);
        assert_eq!((j["fit"].as_str(), j["capped"].as_bool()), (Some("follow"), Some(false)), "{}", j["extension"]);
        let j = json(&p, [5120, 1440], Some("3.5555"), None);
        assert_eq!(j["capped"].as_bool(), Some(true), "32:9 is past the folds");
    }

    #[test]
    fn a_frame_in_a_window_of_its_own_shape_is_scaled_and_centred() {
        let (_d, p) = frame("made", TXT);
        let j = json(&p, [800, 600], Some("4:3"), None);
        assert_eq!(j["fit"], "made");
        assert_eq!(j["frame"], serde_json::json!({ "x": 0.0, "y": 0.0, "w": 800.0, "h": 600.0 }));
        assert_eq!(j["picture"], serde_json::json!({ "x": 200.0, "y": 100.0, "w": 400.0, "h": 300.0 }));
        assert_eq!(j["lamps"]["a"], serde_json::json!({ "x": 20.0, "y": 120.0, "w": 40.0, "h": 80.0 }));
        // A lamp inside the picture is not drawn.
        assert!(j["lamps"].get("hid").is_none());
        assert_eq!(
            (j["wings"].as_bool(), j["marquee"].as_bool(), j["top"].as_f64()),
            (Some(false), Some(false), Some(0.0))
        );
    }

    #[test]
    fn a_wide_picture_stretches_the_frame_or_gets_a_plain_one_or_none() {
        let (_d, p) = frame("wide", TXT);
        // The retired `stretch` is read as `follow`: a frame with no spans is drawn as made.
        let s = json(&p, [1920, 1080], None, Some("stretch"));
        assert_eq!(s["fit"], json(&p, [1920, 1080], None, Some("follow"))["fit"]);
        let plain = json(&p, [1920, 1080], None, Some("frame"));
        assert_eq!(plain["fit"], "plain");
        assert_eq!(plain["lamps"], serde_json::json!({}));
        assert!(json(&p, [1920, 1080], None, Some("hide"))["fit"].is_null());
    }

    #[test]
    fn the_marquee_offset_is_the_players() {
        let txt = format!("{TXT}wide = wings\nwing = both Wing.png\nmarquee = Sign.png\n");
        let (_d, p) = frame("marquee", &txt);
        let j = json(&p, [3840, 1080], Some("16:9"), Some("made"));
        assert_eq!(
            (j["capped"].as_bool(), j["wings"].as_bool(), j["marquee"].as_bool()),
            (Some(true), Some(true), Some(true))
        );
        // The player's rule: the lesser of 12% of the height and 0.6 of the frame's width over
        // the sign's shape (10:1), whole pixels, with the frame laid out in what is left below.
        let (art, _, _) = bezel::frame::load_art_notes(&p).unwrap();
        let (fit, aspect) = bezel::layout::fit_for(&art.win, bezel::layout::Wide::AsMade, 16.0 / 9.0).unwrap();
        let fr_w = bezel::layout::layout(&art, fit, 3840.0, 1080.0, aspect).fr[2];
        let want = (1080.0f32 * 0.12).min(fr_w * 0.6 / 10.0).floor();
        assert!(want >= 1.0);
        assert_eq!(j["top"].as_f64(), Some(want as f64));
        assert_eq!(j["frame"]["y"].as_f64(), Some(want as f64));
        assert_eq!(j["frame"]["h"].as_f64(), Some(1080.0 - want as f64));
    }

    /// Where the picture is asked to fill the window a marquee takes nothing from it: the
    /// frame and the picture are where they are without one.
    #[test]
    fn a_marquee_never_shrinks_a_picture_asked_to_fill_the_window() {
        let txt = format!("{TXT}wide = wings\nwing = both Wing.png\n");
        let (_d, plain) = frame("fill-plain", &txt);
        let (_e, sign) = frame("fill-sign", &format!("{txt}marquee = Sign.png\n"));
        for (size, aspect) in [([1920, 1080], None), ([3840, 1080], None), ([1920, 1080], Some("16:9"))] {
            for wide in ["follow", "made"] {
                let (a, b) = (json(&plain, size, aspect, Some(wide)), json(&sign, size, aspect, Some(wide)));
                assert_eq!(b["capped"].as_bool(), Some(true), "{size:?} {wide}");
                assert_eq!((&a["frame"], &a["picture"]), (&b["frame"], &b["picture"]), "{size:?} {wide}");
                assert_eq!(b["marquee"].as_bool(), Some(false), "{size:?} {wide}");
            }
        }
        // 16:9 art with a 4:3 window.
        let txt = "window = 100,35,200,150\nwide = wings\nwing = both Wing.png\n";
        let (_f, plain) = frame_of("fill-plain-169", txt, (400, 225), (100, 35));
        let (_g, sign) = frame_of("fill-sign-169", &format!("{txt}marquee = Sign.png\n"), (400, 225), (100, 35));
        let size_of = |j: &serde_json::Value| (j["picture"]["w"].clone(), j["picture"]["h"].clone());
        // A 3:2 window is taller than the frame: the room is there, so the sign is drawn, and
        // nothing gets smaller.
        let (a, b) = (json(&plain, [1500, 1000], None, None), json(&sign, [1500, 1000], None, None));
        assert_eq!((b["marquee"].as_bool(), b["top"].as_f64()), (Some(true), Some(90.0)));
        assert_eq!(size_of(&a), size_of(&b));
        // 16:9 in a window a little wider: all but filled, so a pixel of width does not bring a
        // sign and a smaller picture. A much wider one does.
        for size in [[1920, 1080], [1921, 1080], [1922, 1080], [1920, 1040]] {
            let (a, b) = (json(&plain, size, Some("16:9"), None), json(&sign, size, Some("16:9"), None));
            assert_eq!((b["marquee"].as_bool(), &a["picture"]), (Some(false), &b["picture"]), "{size:?}");
        }
        assert_eq!(json(&sign, [2560, 1080], Some("16:9"), None)["marquee"].as_bool(), Some(true));
    }

    #[test]
    fn the_wings_flag_follows_the_players_rule() {
        let wings = |txt: &str, size: [u32; 2], shape: &str, fill: Option<&str>| {
            let (_d, p) = frame("wings", txt);
            // 4:3 in a wider window: not held to a cap, so only the room at the sides counts.
            let j = json_fill(&p, size, Some(shape), None, fill);
            (j["wings"].as_bool().unwrap(), j["marquee"].as_bool().unwrap())
        };
        let base = format!("{TXT}wing = both Wing.png\nmarquee = Sign.png\n");
        // Declared, but the sidecar's `wide` is dark: not wings. The player's choice beats it.
        let dark = format!("{base}wide = dark\n");
        assert_eq!(wings(&dark, [3840, 1080], "16:9", None), (false, false));
        assert_eq!(wings(&dark, [3840, 1080], "16:9", Some("wings")), (true, true));
        // Filling the window: the wings, but no marquee, which would shrink the picture.
        assert_eq!(wings(&dark, [3840, 1080], "fit", Some("wings")), (true, false));
        // A marquee without wings: nothing is drawn.
        let none = format!("{TXT}marquee = Sign.png\nwide = wings\n");
        assert_eq!(wings(&none, [3840, 1080], "16:9", None), (false, false));
        // A wing that fails the shape check does not count either.
        let bad = format!("{TXT}wing = both Sign.png\nwide = wings\n");
        assert_eq!(wings(&bad, [3840, 1080], "16:9", None), (false, false));
        // Not capped: wings need 5% of the width free each side (12.5% here, short of the
        // marquee's 20%); a window with 2% each side has none.
        let w = format!("{base}wide = wings\n");
        assert_eq!(wings(&w, [1920, 1080], "4:3", None), (true, false));
        assert_eq!(wings(&w, [1500, 1080], "4:3", None), (false, false));
        // Glow is the player's `spill`.
        assert!(Placement::parse([1, 1], None, None, Some("glow")).is_ok());
    }

    #[test]
    fn a_txt_path_is_resolved_and_bad_options_are_refused() {
        let (_d, p) = frame("bad", TXT);
        let t = serde_json::from_str::<serde_json::Value>(
            &placement_json(&p.with_extension("txt"), &opts([800, 600], Some("4:3"), None, None)).unwrap(),
        )
        .unwrap();
        assert_eq!(t["fit"], "made");
        assert!(placement_json(&p.with_extension("nope"), &opts([800, 600], None, None, None)).is_err());
        assert!(Placement::parse([800, 600], Some("wide"), None, None).is_err());
        assert!(Placement::parse([800, 600], None, Some("zoom"), None).is_err());
        assert!(Placement::parse([800, 600], None, None, Some("bright")).is_err());
        assert_eq!(parse_size("1920x1080"), Some([1920, 1080]));
        assert_eq!(parse_size("1920"), None);
        assert_eq!(parse_size("0x5"), None);
        assert_eq!(parse_size("1x2x3"), None);
        // Misuse is exit 2, before the frame is read; an unreadable frame is exit 1.
        let a = |v: &[&str]| format!("{:?}", check(None, &v.iter().map(|s| s.to_string()).collect::<Vec<_>>()));
        let (two, one) = (format!("{:?}", ExitCode::from(2)), format!("{:?}", ExitCode::FAILURE));
        assert_eq!(a(&["x.png", "--placement", "800x600", "--fill", "bright"]), two);
        assert_eq!(a(&["x.png", "--placement", "800x600", "--game", "hotd"]), two);
        assert_eq!(a(&["x.png", "--fill", "dark"]), two);
        assert_eq!(a(&["missing.png", "--placement", "800x600"]), one);
    }
}
