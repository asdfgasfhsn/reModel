//! A ROM set named by its file on the command line (`remodel-play
//! roms/daytona.zip`), as front ends start games and a file manager opens
//! them: its name is the game, its folder the ROM folder for this run.

use std::path::{Path, PathBuf};

/// The folder and the set of `path`, a set's zip, 7z or folder.
pub fn set(path: &Path) -> Result<(PathBuf, String), String> {
    let shown = path.display();
    let path = std::path::absolute(path).map_err(|e| format!("{shown}: {e}"))?;
    let dir = path.is_dir();
    if !dir && !path.exists() {
        return Err(format!("no file {shown} (an option starts with --)"));
    }
    let archive = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip") || e.eq_ignore_ascii_case("7z"));
    if !dir && !archive {
        return Err(format!("{shown}: a game opens from its set's .zip, .7z or folder"));
    }
    let name = if dir { path.file_name() } else { path.file_stem() };
    let name = name.map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    // Either board's set (`--game` takes both): a Model 3 set looks in the
    // folder and its `model3` folder, so its zip may be in either.
    let id = romset::games::find(&name).map(|g| g.id).ok().or_else(|| romset::catalogue::model3(&name).map(|e| e.id));
    match (id, path.parent()) {
        (Some(id), Some(folder)) => Ok((folder.to_path_buf(), id.to_string())),
        _ if dir => Err(format!("{shown}: no game has that folder's name; for a folder of games use --rom {shown}")),
        _ => Err(format!("{shown}: no game has that name; a set goes by its short name, such as daytona.zip")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sets_file_or_folder_is_its_game_and_the_folder_it_is_in() {
        let dir = std::env::temp_dir().join(format!("remodel-opened-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("vf2")).unwrap();
        for f in ["daytona.zip", "Sfight.7Z", "readme.txt", "holiday.zip", "scud.zip"] {
            std::fs::write(dir.join(f), b"").unwrap();
        }
        let of = |f: &str| set(&dir.join(f));
        let is = |id: &str| Ok((dir.clone(), id.to_string()));
        assert_eq!(of("daytona.zip"), is("daytona"));
        assert_eq!(of("Sfight.7Z"), is("sfight"), "a version, whatever the case");
        assert_eq!(of("vf2"), is("vf2"), "a folder");
        assert_eq!(of("scud.zip"), is("scud"), "a Model 3 set");
        assert!(of("gone.zip").unwrap_err().contains("no file"));
        assert!(of("readme.txt").unwrap_err().contains(".zip, .7z or folder"));
        assert!(of("holiday.zip").unwrap_err().contains("daytona.zip"));
        assert!(set(&dir).unwrap_err().contains("--rom"), "a folder of games");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
