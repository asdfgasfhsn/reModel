//! `recomplauncher.json` (the repo root, shipped in every release: docs/play.md,
//! "RecompLauncher") against the games the player supports. Its `games` list
//! is made from `romset`, never typed: `make launcher-json` rewrites it,
//! this test fails when it is stale.

use serde_json::{json, Value};
use std::path::PathBuf;

fn file() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../recomplauncher.json")
}

/// A title's tile: its set id (what `--game` takes; a version is chosen in
/// the player), and what it keeps per set, its versions' too.
fn games() -> Vec<Value> {
    let model2 = romset::games::ALL.iter().map(|g| {
        let sets = std::iter::once(g.id).chain(romset::variants::of(g.id).map(|v| v.id));
        let saves: Vec<String> = sets
            .flat_map(|s| {
                ["saves", "eeprom.bin", "io-settings.bin", "sram.bin", "controls.txt", "settings.txt"]
                    .map(|f| format!("{{data}}/{s}/{f}"))
            })
            .collect();
        // (Play opens the game itself: `--game` asks nothing on the way.)
        json!({ "id": g.id, "name": g.title, "args": ["--game", g.id], "saves": saves, "opens": "game" })
    });
    // (The experimental titles are for who turned them on in reModel's own launcher.)
    let sets = romset::games::model3::SETS;
    let model3 = sets.iter().filter(|e| e.parent.is_none() && e.ready).map(|t| {
        let versions = sets.iter().filter(|e| e.parent == Some(t.id) && e.ready).map(|e| e.id);
        let saves: Vec<String> = std::iter::once(t.id)
            .chain(versions)
            .flat_map(|s| {
                let kept = format!("{s}.kept");
                ["saves", &kept, "controls.txt", "settings.txt"].map(|f| format!("{{data}}/model3/{s}/{f}"))
            })
            .collect();
        json!({ "id": t.id, "name": t.title, "args": ["--game", t.id], "saves": saves, "opens": "game" })
    });
    model2.chain(model3).collect()
}

#[test]
fn the_games_list_is_the_titles() {
    let path = file();
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let want = games();
    if std::env::var_os("UPDATE_LAUNCHER_JSON").is_some() {
        v["games"] = Value::Array(want);
        std::fs::write(&path, serde_json::to_string_pretty(&v).unwrap() + "\n").unwrap();
        return;
    }
    assert_eq!(v["games"], Value::Array(want), "recomplauncher.json's games are stale: run `make launcher-json`");
}

/// What the file promises RecompLauncher's schema and docs: ids of 1 to 16
/// of a-z0-9, at most 512 games, a program for each system, no `dumps`.
#[test]
fn the_file_keeps_the_launchers_rules() {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(file()).unwrap()).unwrap();
    assert_eq!(v["format"], 1);
    let games = v["games"].as_array().unwrap();
    assert!((2..=512).contains(&games.len()), "RecompLauncher takes 2 to 512 games in a release: {}", games.len());
    for g in games {
        let id = g["id"].as_str().unwrap();
        assert!(
            (1..=16).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()),
            "{id}"
        );
    }
    let programs: Vec<&str> = v["start"]["program"].as_array().unwrap().iter().map(|p| p.as_str().unwrap()).collect();
    for system in [".exe", ".app", ".AppImage"] {
        assert!(programs.iter().any(|p| p.ends_with(system)), "no {system} program");
    }
    assert!(programs.contains(&"remodel-play"), "no Linux tarball program");
    let full = v["settings"][0]["defaults"]["fullscreen"].as_str().unwrap();
    assert_eq!(full, crate::settings::Settings::default().fullscreen.to_string(), "a new install's window");
    assert!(!v.to_string().contains("\"dumps\""), "arcade sets aren't in Redump or No-Intro: no dumps");
}

/// The Model 3 titles the player's launcher lists by default are there, and no
/// experimental one.
#[test]
fn the_file_has_the_ready_model3_titles() {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(file()).unwrap()).unwrap();
    let ids: Vec<&str> = v["games"].as_array().unwrap().iter().map(|g| g["id"].as_str().unwrap()).collect();
    for e in romset::games::model3::SETS {
        assert_eq!(ids.contains(&e.id), e.parent.is_none() && e.ready, "{}", e.id);
    }
}

/// The settings rows write keys the player reads, their defaults are a new
/// install's, and a file the launcher creates says so.
#[test]
fn the_settings_rows_are_the_players() {
    use crate::settings::GameSettings;
    let v: Value = serde_json::from_str(&std::fs::read_to_string(file()).unwrap()).unwrap();
    assert_eq!(v["config"][0]["new"]["created_by"], "recomplauncher");
    let rows = v["settings"].as_array().unwrap();
    let ids: Vec<&str> = rows.iter().map(|r| r["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["fullscreen", "picture", "bezel", "shape"]);
    let new = GameSettings::default();
    for row in &rows[1..] {
        for (key, default) in row["defaults"].as_object().unwrap() {
            assert_eq!(default.as_str().unwrap(), new.get(key), "{key}");
            for choice in row["choices"].as_array().unwrap() {
                let value = choice["set"][key].as_str().unwrap();
                let mut set = new.clone();
                assert!(set.set(key, value), "{key} = {value}");
                assert_eq!(set.get(key), value, "{key}");
            }
        }
    }
}
