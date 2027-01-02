//! remodel-play-m3: a Model 3 set in the player's window, with no
//! launcher behind it (docs/hw/model3.md, "A window to play in"). This
//! binary runs `remodel-play --model3` from beside itself with the same
//! arguments, so scripts (`make m3-play`, `tools/hidden-play`) can start
//! it by its own name; the launcher plays a set in its own window, the
//! same code (`crates/play/src/m3.rs`), and starts no program.

use std::process::Command;

fn main() {
    let me = std::env::current_exe().unwrap_or_default();
    let play = me.with_file_name(format!("remodel-play{}", std::env::consts::EXE_SUFFIX));
    let mut cmd = Command::new(&play);
    cmd.arg("--model3").args(std::env::args_os().skip(1));
    #[cfg(unix)]
    {
        // The same process: its id, signals and memory cap stay the caller's.
        use std::os::unix::process::CommandExt;
        let e = cmd.exec();
        eprintln!("remodel-play-m3: {}: {e}", play.display());
        std::process::exit(2);
    }
    #[cfg(not(unix))]
    match cmd.status() {
        Ok(s) => std::process::exit(s.code().unwrap_or(1)),
        Err(e) => {
            eprintln!("remodel-play-m3: {}: {e}", play.display());
            std::process::exit(2);
        }
    }
}
