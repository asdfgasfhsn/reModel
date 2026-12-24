//! Where the programs keep their data (saves, EEPROMs, settings, scene
//! copies): one rule for the player and the command line, so both find the
//! same folder.
//!
//! `RECOMPLAUNCHER_DATA`, then a `data/` folder beside `portable.txt`, then
//! `out/` in a source tree, then the platform's own folder.

use std::path::{Path, PathBuf};

/// The folder RecompLauncher gave, from the value of `RECOMPLAUNCHER_DATA`
/// (none when unset or empty).
pub fn launcher_folder(var: Option<std::ffi::OsString>) -> Option<PathBuf> {
    var.filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Why the data folder is where it is (shown in the startup log line).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DataWhy {
    Launcher,
    Portable(PathBuf),
    /// `portable.txt` was found but its `data/` folder can't be made or
    /// written: the platform folder is used, with this message.
    PortableFailed(String),
    SourceTree,
    Platform,
}

impl DataWhy {
    /// The reason, as the startup line says it.
    pub fn text(&self) -> String {
        match self {
            DataWhy::Launcher => "RECOMPLAUNCHER_DATA".into(),
            DataWhy::Portable(_) => "portable: portable.txt beside the executable".into(),
            DataWhy::PortableFailed(e) => format!("platform folder; PORTABLE MODE FAILED: {e}"),
            DataWhy::SourceTree => "source tree out/".into(),
            DataWhy::Platform => "platform data folder".into(),
        }
    }
}

/// What deciding the data folder looks at; tests give their own.
pub struct DataEnv {
    /// `RECOMPLAUNCHER_DATA`.
    launcher: Option<std::ffi::OsString>,
    /// The player's executable, symlinks resolved.
    exe: Option<PathBuf>,
    /// `APPIMAGE`: the .AppImage file (the executable is in a read-only mount).
    appimage: Option<std::ffi::OsString>,
    has_out: bool,
    platform: PathBuf,
}

/// The folder `portable.txt` is looked for in: beside the .AppImage file
/// when running from one, beside `X.app` for `X.app/Contents/MacOS/exe`,
/// else beside the executable.
pub fn portable_base(exe: Option<&Path>, appimage: Option<&std::ffi::OsString>) -> Option<PathBuf> {
    if let Some(a) = appimage.filter(|a| !a.is_empty()) {
        return Path::new(a).parent().map(Path::to_path_buf).filter(|p| !p.as_os_str().is_empty());
    }
    let dir = exe?.parent()?;
    let name = |p: Option<&Path>| p.and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned());
    let contents = dir.parent();
    let app = contents.and_then(Path::parent);
    if name(Some(dir)).as_deref() == Some("MacOS")
        && name(contents).as_deref() == Some("Contents")
        && name(app).is_some_and(|n| n.ends_with(".app"))
    {
        return app.and_then(Path::parent).map(Path::to_path_buf);
    }
    Some(dir.to_path_buf())
}

/// The data folder and why: `RECOMPLAUNCHER_DATA`, then a `data/` folder
/// beside `portable.txt` (`is_file` looks for it, `make_dir` creates and
/// checks the folder), then `out/` in a source tree, then the platform's.
pub fn decide_data_dir(
    env: &DataEnv,
    is_file: impl Fn(&Path) -> bool,
    make_dir: impl Fn(&Path) -> Result<(), String>,
) -> (PathBuf, DataWhy) {
    if let Some(d) = launcher_folder(env.launcher.clone()) {
        return (d, DataWhy::Launcher);
    }
    let mut failed = None;
    if let Some(base) = portable_base(env.exe.as_deref(), env.appimage.as_ref()) {
        let marker = base.join("portable.txt");
        if is_file(&marker) {
            let data = base.join("data");
            match make_dir(&data) {
                Ok(()) => return (data, DataWhy::Portable(marker)),
                Err(e) => failed = Some(format!("{} can't be used ({e})", data.display())),
            }
        }
    }
    let (dir, why) = if env.has_out {
        (PathBuf::from("out"), DataWhy::SourceTree)
    } else {
        (env.platform.clone(), DataWhy::Platform)
    };
    (dir, failed.map_or(why, DataWhy::PortableFailed))
}

/// Make the folder if needed and check a file can be written in it.
pub fn writable_dir(d: &Path) -> Result<(), String> {
    std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    let probe = d.join(".write-test");
    std::fs::write(&probe, b"").map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&probe);
    Ok(())
}

/// The data folder RecompLauncher gave (`RECOMPLAUNCHER_DATA`), if any.
pub fn launcher_data() -> Option<PathBuf> {
    launcher_folder(std::env::var_os("RECOMPLAUNCHER_DATA"))
}

/// The data folder and why, from this process's environment: the variable,
/// the executable's place, whether `out/` is here, the platform's folder
/// (`XDG_DATA_HOME`, else `~/.local/share`, on Linux; Application Support on
/// macOS; the roaming AppData on Windows).
#[cfg(not(target_arch = "wasm32"))]
pub fn resolve() -> (PathBuf, DataWhy) {
    let env = DataEnv {
        launcher: std::env::var_os("RECOMPLAUNCHER_DATA"),
        exe: std::env::current_exe().ok().map(|e| e.canonicalize().unwrap_or(e)),
        appimage: std::env::var_os("APPIMAGE"),
        has_out: Path::new("out").is_dir(),
        platform: dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("remodel"),
    };
    decide_data_dir(&env, |p| p.is_file(), writable_dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(launcher: Option<&str>, exe: Option<&str>, appimage: Option<&str>, has_out: bool) -> DataEnv {
        DataEnv {
            launcher: launcher.map(Into::into),
            exe: exe.map(PathBuf::from),
            appimage: appimage.map(Into::into),
            has_out,
            platform: PathBuf::from("/home/u/.local/share/remodel"),
        }
    }

    /// Decide with `portable.txt` present in `marker_dirs` and `bad` unwritable.
    fn decide(e: &DataEnv, marker_dirs: &[&str], bad: &[&str]) -> (PathBuf, DataWhy) {
        decide_data_dir(
            e,
            |p| marker_dirs.iter().any(|d| Path::new(d).join("portable.txt") == p),
            |p| if bad.iter().any(|b| Path::new(b) == p) { Err("read-only".into()) } else { Ok(()) },
        )
    }

    #[test]
    fn launcher_folder_values() {
        assert_eq!(launcher_folder(Some("/g/data".into())), Some(PathBuf::from("/g/data")));
        assert_eq!(launcher_folder(Some("".into())), None);
        assert_eq!(launcher_folder(None), None);
    }

    /// RecompLauncher's folder, then portable, then `out/`, then the platform's.
    #[test]
    fn data_dir_precedence() {
        let exe = "/games/rm/remodel-play";
        let here = ["/games/rm"];
        for has_out in [true, false] {
            let (d, why) = decide(&env(Some("/g/data"), Some(exe), None, has_out), &here, &[]);
            assert_eq!((d, why), (PathBuf::from("/g/data"), DataWhy::Launcher));
            let (d, why) = decide(&env(None, Some(exe), None, has_out), &here, &[]);
            assert_eq!(d, PathBuf::from("/games/rm/data"));
            assert_eq!(why, DataWhy::Portable(PathBuf::from("/games/rm/portable.txt")));
            assert_eq!(why.text(), "portable: portable.txt beside the executable");
        }
        // An empty variable is none; no marker: out/, then the platform's.
        let (d, why) = decide(&env(Some(""), Some(exe), None, true), &[], &[]);
        assert_eq!((d, why), (PathBuf::from("out"), DataWhy::SourceTree));
        let (d, why) = decide(&env(None, Some(exe), None, false), &[], &[]);
        assert_eq!((d, why), (PathBuf::from("/home/u/.local/share/remodel"), DataWhy::Platform));
        // No executable path known: never portable.
        let (_, why) = decide(&env(None, None, None, false), &here, &[]);
        assert_eq!(why, DataWhy::Platform);
    }

    #[test]
    fn portable_base_per_platform() {
        let base = |exe: &str, ai: Option<&str>| {
            portable_base(Some(Path::new(exe)), ai.map(std::ffi::OsString::from).as_ref())
        };
        // Windows zip, plain Linux: beside the executable.
        assert_eq!(base("C:/Games/rm/remodel-play.exe", None), Some(PathBuf::from("C:/Games/rm")));
        // AppImage: beside the .AppImage file, not its read-only mount.
        assert_eq!(
            base("/tmp/.mount_abc/usr/bin/remodel-play", Some("/home/u/Apps/reModel.AppImage")),
            Some(PathBuf::from("/home/u/Apps"))
        );
        assert_eq!(base("/x/remodel-play", Some("")), Some(PathBuf::from("/x")));
        // macOS: beside the .app bundle.
        assert_eq!(
            base("/Applications/reModel.app/Contents/MacOS/remodel-play", None),
            Some(PathBuf::from("/Applications"))
        );
        // A folder that only looks like one: beside the executable.
        assert_eq!(base("/a/Contents/MacOS/remodel-play", None), Some(PathBuf::from("/a/Contents/MacOS")));
    }

    #[test]
    fn appimage_and_mac_markers_are_found_beside_the_bundle() {
        let e = env(None, Some("/tmp/.mount_x/usr/bin/remodel-play"), Some("/home/u/Apps/rm.AppImage"), false);
        let (d, _) = decide(&e, &["/home/u/Apps"], &[]);
        assert_eq!(d, PathBuf::from("/home/u/Apps/data"));
        // A marker in the read-only mount doesn't count.
        let (_, why) = decide(&e, &["/tmp/.mount_x/usr/bin"], &[]);
        assert_eq!(why, DataWhy::Platform);
        let e = env(None, Some("/Applications/reModel.app/Contents/MacOS/remodel-play"), None, false);
        let (d, _) = decide(&e, &["/Applications"], &[]);
        assert_eq!(d, PathBuf::from("/Applications/data"));
    }

    #[test]
    fn unwritable_portable_folder_falls_back() {
        let e = env(None, Some("/ro/remodel-play"), None, true);
        let (d, why) = decide(&e, &["/ro"], &["/ro/data"]);
        assert_eq!(d, PathBuf::from("out"));
        let data = Path::new("/ro").join("data").display().to_string();
        assert!(matches!(&why, DataWhy::PortableFailed(m) if m.contains(&data) && m.contains("read-only")));
        let e = env(None, Some("/ro/remodel-play"), None, false);
        let (d, why) = decide(&e, &["/ro"], &["/ro/data"]);
        assert_eq!(d, PathBuf::from("/home/u/.local/share/remodel"));
        assert!(why.text().contains("PORTABLE MODE FAILED"));
    }

    #[test]
    fn writable_dir_makes_and_checks() {
        let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/portable-test/data");
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
        assert!(writable_dir(&d).is_ok());
        assert!(d.is_dir() && !d.join(".write-test").exists());
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }
}
