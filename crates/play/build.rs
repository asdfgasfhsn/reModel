//! Embed the art: every `assets/bezels/<set>.webp` becomes an entry of
//! `BEZELS` (`bezel.rs`) and every `assets/posters/<set>.webp` one of
//! `POSTERS` (the launcher's cards, `art.rs`), so adding a game's art needs
//! no code.

use std::path::Path;

/// `assets/<dir>/*.webp` as a static table `name` of (set, bytes).
fn embed(dir: &str, name: &str, doc: &str) -> String {
    // The crate's folder now, not `env!`'s: that is fixed when the build
    // script is compiled, and a target folder shared between checkouts
    // keeps the script, so a checkout since removed embedded no art.
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let dir = Path::new(&manifest).join("../../assets").join(dir);
    println!("cargo:rerun-if-changed={}", dir.display());
    let read = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let mut entries: Vec<(String, String)> = read
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            if path.extension()? != "webp" {
                return None;
            }
            println!("cargo:rerun-if-changed={}", path.display());
            let set = path.file_stem()?.to_str()?.to_string();
            Some((set, path.canonicalize().ok()?.display().to_string()))
        })
        .collect();
    assert!(!entries.is_empty(), "{}: no .webp art", dir.display());
    entries.sort();
    let mut out = format!("/// {doc}\npub static {name}: &[(&str, &[u8])] = &[\n");
    for (set, path) in entries {
        out += &format!("    ({set:?}, include_bytes!({path:?})),\n");
    }
    out + "];\n"
}

/// `assets/bezels/frames/NAME.webp` with its `NAME.txt` sidecar as a static table `FRAMES` of
/// (name, art bytes, sidecar text): the player's built-in frames (`bezel_frame.rs`).
fn frames() -> String {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let dir = Path::new(&manifest).join("../../assets/bezels/frames");
    println!("cargo:rerun-if-changed={}", dir.display());
    let read = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let mut names: Vec<String> = read
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "webp"))
        .filter_map(|e| Some(e.path().file_stem()?.to_str()?.to_string()))
        .collect();
    names.sort();
    let mut out = String::from(
        "/// The built-in frames: (name, WebP art, sidecar text), from `assets/bezels/frames`.\n\
         pub static FRAMES: &[(&str, &[u8], &str)] = &[\n",
    );
    for n in names {
        let art = dir.join(format!("{n}.webp")).canonicalize().expect("frame art");
        let side = dir.join(format!("{n}.txt")).canonicalize().unwrap_or_else(|e| panic!("{n}.txt: {e}"));
        println!("cargo:rerun-if-changed={}", art.display());
        println!("cargo:rerun-if-changed={}", side.display());
        out += &format!(
            "    ({n:?}, include_bytes!({:?}), include_str!({:?})),\n",
            art.display().to_string(),
            side.display().to_string()
        );
    }
    out + "];\n"
}

/// The Three inks look's frames, `assets/looks/three-inks/bezels/NAME.webp`
/// with `NAME.txt` and the side panels `NAME-wing.webp`, as a static table
/// `INK_FRAMES` of (name, art, sidecar, wing).
fn ink_frames() -> String {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let dir = Path::new(&manifest).join("../../assets/looks/three-inks/bezels");
    println!("cargo:rerun-if-changed={}", dir.display());
    let read = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let mut names: Vec<String> = read
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "txt"))
        .filter_map(|e| Some(e.path().file_stem()?.to_str()?.to_string()))
        .collect();
    names.sort();
    let mut out = String::from(
        "/// The Three inks frames: (name, art, sidecar text, side panel).\n\
         pub static INK_FRAMES: &[(&str, &[u8], &str, &[u8])] = &[\n",
    );
    for n in names {
        let file = |name: String| {
            let path = dir.join(name);
            println!("cargo:rerun-if-changed={}", path.display());
            path.canonicalize().unwrap_or_else(|e| panic!("{}: {e}", path.display())).display().to_string()
        };
        out += &format!(
            "    ({n:?}, include_bytes!({:?}), include_str!({:?}), include_bytes!({:?})),\n",
            file(format!("{n}.webp")),
            file(format!("{n}.txt")),
            file(format!("{n}-wing.webp")),
        );
    }
    out + "];\n"
}

/// `assets/cabinets/<set>.cab.json` as a static table `CABINETS` of (set,
/// text): the launcher's cabinet drawings (`drawing.rs`).
fn cabinets() -> String {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let dir = Path::new(&manifest).join("../../assets/cabinets");
    println!("cargo:rerun-if-changed={}", dir.display());
    let read = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let mut entries: Vec<(String, String)> = read
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let set = path.file_name()?.to_str()?.strip_suffix(".cab.json")?.to_string();
            println!("cargo:rerun-if-changed={}", path.display());
            Some((set, path.canonicalize().ok()?.display().to_string()))
        })
        .collect();
    entries.sort();
    let mut out = String::from("/// The built-in cabinet drawings by set, from `assets/cabinets`.\n");
    out += "pub static CABINETS: &[(&str, &str)] = &[\n";
    for (set, path) in entries {
        out += &format!("    ({set:?}, include_str!({path:?})),\n");
    }
    out + "];\n"
}

fn main() {
    // The systems with wheel force: `wheel_force::supported`, and the tests
    // that need it live.
    println!("cargo:rustc-check-cfg=cfg(force_feedback)");
    if matches!(std::env::var("CARGO_CFG_TARGET_OS").as_deref(), Ok("linux" | "windows")) {
        println!("cargo:rustc-cfg=force_feedback");
    }
    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).to_path_buf();
    let bezels = embed("bezels", "BEZELS", "Bezel art by set name (WebP), from `assets/bezels`.");
    std::fs::write(out.join("bezels.rs"), bezels).unwrap();
    let posters = embed(
        "posters",
        "POSTERS",
        "Poster art by set name (WebP), from `assets/posters` (`placeholder` for games without one).",
    );
    std::fs::write(out.join("posters.rs"), posters).unwrap();
    let ink = embed(
        "looks/three-inks/posters",
        "INK_POSTERS",
        "The Three inks look's posters by set name, from `assets/looks/three-inks/posters`.",
    );
    std::fs::write(out.join("ink_posters.rs"), ink).unwrap();
    std::fs::write(out.join("frames.rs"), frames()).unwrap();
    std::fs::write(out.join("ink_frames.rs"), ink_frames()).unwrap();
    std::fs::write(out.join("cabinets.rs"), cabinets()).unwrap();
}
