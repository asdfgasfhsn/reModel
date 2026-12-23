//! What the start page and the folder chooser read, each on a thread of its
//! own, so that a sleeping or network drive never stops the window: the scan
//! of the ROM folder, a folder's listing and a count of what looks like
//! games in one.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The most folders a listing shows, and entries a count looks at.
pub const MOST_FOLDERS: usize = 500;
const MOST_ENTRIES: usize = 5000;

/// Work on a thread of its own, told to stop when this is dropped. A thread
/// that is stuck on a drive is left behind.
pub struct Job<T> {
    rx: Receiver<T>,
    stop: Arc<AtomicBool>,
}

impl<T: Send + 'static> Job<T> {
    pub fn start(run: impl FnOnce(&Sender<T>, &AtomicBool) + Send + 'static) -> Job<T> {
        let (tx, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        // (With no thread the channel is closed, and the job reads as over.)
        let _ = std::thread::Builder::new().name("folders".into()).spawn(move || run(&tx, &flag));
        Job { rx, stop }
    }

    /// The next thing it sent; Err once it has ended and nothing is left.
    pub fn poll(&self) -> Result<Option<T>, ()> {
        match self.rx.try_recv() {
            Ok(v) => Ok(Some(v)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(()),
        }
    }
}

impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// What a scan of a ROM folder found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub root: PathBuf,
    pub sets: Vec<String>,
    pub files: usize,
    /// The folder is there and can be listed.
    pub readable: bool,
}

/// Scan `root` here and now: None once `watch` stops it.
pub fn scan_now(root: &Path, watch: &mut romset::Watch) -> Option<Found> {
    let started = Instant::now();
    let readable = fs::read_dir(root).is_ok();
    let done = romset::sets_with_clones_watched(root, watch)?;
    eprintln!("scan: {} sets in {:.2?} ({})", done.sets.len(), started.elapsed(), root.display());
    Some(Found { root: root.to_path_buf(), sets: done.sets, files: done.files, readable })
}

enum ScanMsg {
    At { done: usize, total: usize, file: String },
    Done(Found),
}

/// A scan on its own thread. Dropping it stops it.
pub struct Scan {
    pub root: PathBuf,
    job: Job<ScanMsg>,
    pub started: Instant,
    pub done: usize,
    pub total: usize,
    pub file: String,
}

impl Scan {
    pub fn start(root: PathBuf) -> Scan {
        let at = root.clone();
        // For pictures and tests of the progress: this long before each file.
        let delay = std::env::var("REMODEL_TEST_SCAN_DELAY_MS").ok().and_then(|v| v.parse().ok());
        let job = Job::start(move |tx, stop| {
            let found = scan_now(&at, &mut |p| {
                if let Some(ms) = delay {
                    std::thread::sleep(Duration::from_millis(ms));
                }
                let _ = tx.send(ScanMsg::At { done: p.done, total: p.total, file: p.file.to_string() });
                !stop.load(Ordering::Relaxed)
            });
            if let Some(found) = found {
                let _ = tx.send(ScanMsg::Done(found));
            }
        });
        Scan { root, job, started: Instant::now(), done: 0, total: 0, file: String::new() }
    }

    /// Take what it has sent: Some(Ok) once it is over, Some(Err) if it died.
    pub fn poll(&mut self) -> Option<Result<Found, ()>> {
        loop {
            match self.job.poll() {
                Ok(Some(ScanMsg::At { done, total, file })) => (self.done, self.total, self.file) = (done, total, file),
                Ok(Some(ScanMsg::Done(found))) => return Some(Ok(found)),
                Ok(None) => return None,
                Err(()) => return Some(Err(())),
            }
        }
    }
}

/// What one folder holds, by its names alone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Count {
    /// The titles named by a zip, a 7z or a folder, in the games' order.
    pub games: Vec<&'static str>,
    pub files: usize,
    pub folders: usize,
    /// There is more than was looked at.
    pub more: bool,
    pub readable: bool,
}

fn hidden(e: &fs::DirEntry) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const HIDDEN: u32 = 2;
        if e.metadata().is_ok_and(|m| m.file_attributes() & HIDDEN != 0) {
            return true;
        }
    }
    e.file_name().to_string_lossy().starts_with('.')
}

/// Whether the entry is a folder (a link is what it points at); None for a
/// link that goes nowhere or round in a circle.
fn is_dir(e: &fs::DirEntry) -> Option<bool> {
    let kind = e.file_type().ok()?;
    match kind.is_symlink() {
        true => fs::metadata(e.path()).ok().map(|m| m.is_dir()),
        false => Some(kind.is_dir()),
    }
}

/// The title a file or folder of this name would be a set of.
fn title_named(name: &str, dir: bool) -> Option<&'static str> {
    let set = match dir {
        true => name,
        false => name.strip_suffix(".zip").or_else(|| name.strip_suffix(".7z"))?,
    };
    romset::games::playable(set).map(|g| romset::variants::title_of(g.id))
}

/// Count what `dir` holds, looking no deeper.
pub fn count(dir: &Path, stop: &AtomicBool) -> Count {
    let Ok(entries) = fs::read_dir(dir) else { return Count::default() };
    let mut c = Count { readable: true, ..Count::default() };
    let mut named = Vec::new();
    for (n, e) in entries.flatten().enumerate() {
        if n >= MOST_ENTRIES || stop.load(Ordering::Relaxed) {
            c.more = true;
            break;
        }
        let Some(dir) = (!hidden(&e)).then(|| is_dir(&e)).flatten() else { continue };
        match dir {
            true => c.folders += 1,
            false => c.files += 1,
        }
        named.extend(e.file_name().to_str().and_then(|n| title_named(n, dir)));
    }
    c.games = romset::games::ALL.iter().filter(|g| named.contains(&g.id)).map(|g| g.id).collect();
    c
}

/// A folder's own folders, by name, and its count.
#[derive(Clone, Debug, Default)]
pub struct Listing {
    pub dirs: Vec<(String, PathBuf)>,
    pub here: Count,
    /// There are more folders than are listed.
    pub more: bool,
}

pub fn list(dir: &Path, stop: &AtomicBool) -> Listing {
    let here = count(dir, stop);
    let mut dirs = Vec::new();
    let mut more = false;
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        if stop.load(Ordering::Relaxed) || dirs.len() >= MOST_ENTRIES {
            more = true;
            break;
        }
        if !hidden(&e) && is_dir(&e) == Some(true) {
            dirs.push((e.file_name().to_string_lossy().into_owned(), e.path()));
        }
    }
    dirs.sort_by_cached_key(|d| (d.0.to_lowercase(), d.0.clone()));
    more |= dirs.len() > MOST_FOLDERS;
    dirs.truncate(MOST_FOLDERS);
    Listing { dirs, here, more }
}

/// Somewhere to start from, whatever folder is listed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub name: String,
    /// A drive's own name.
    pub value: String,
    pub path: PathBuf,
}

/// The folders under `root`, and under the user's own folder there, as drives.
#[cfg(not(windows))]
fn mounted(root: &Path, user: &str, out: &mut Vec<Place>) {
    let dirs = |p: &Path| {
        let mut v: Vec<(String, PathBuf)> = fs::read_dir(p)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| !hidden(e) && is_dir(e) == Some(true))
            .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
            .collect();
        v.sort();
        v
    };
    for (name, path) in dirs(root) {
        let inside = match name == user {
            true => dirs(&path),
            false => vec![(name, path)],
        };
        out.extend(inside.into_iter().map(|(value, path)| Place { name: "Drive".into(), value, path }));
    }
}

/// Home, Downloads and the drives.
pub fn places() -> Vec<Place> {
    let place = |name: &str, path: PathBuf| Place { name: name.into(), value: String::new(), path };
    let mut out = Vec::new();
    out.extend(dirs::home_dir().map(|p| place("Home", p)));
    out.extend(dirs::download_dir().filter(|p| p.is_dir()).map(|p| place("Downloads", p)));
    #[cfg(windows)]
    for letter in 'A'..='Z' {
        let root = PathBuf::from(format!("{letter}:\\"));
        if fs::metadata(&root).is_ok() {
            out.push(place(&format!("Drive {letter}:"), root));
        }
    }
    #[cfg(target_os = "macos")]
    mounted(Path::new("/Volumes"), "", &mut out);
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let user = std::env::var("USER").unwrap_or_default();
        for root in ["/run/media", "/media", "/mnt"] {
            mounted(Path::new(root), &user, &mut out);
        }
    }
    out
}

/// `path` as it is shown: the home folder as `~`, and no longer than `max`
/// characters, cut from the front.
pub fn shown(path: &Path, max: usize) -> String {
    let home = dirs::home_dir().filter(|h| h.parent().is_some());
    let text = match home.and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
        None => path.display().to_string(),
    };
    let chars: Vec<char> = text.chars().collect();
    match chars.len() > max {
        true => format!("…{}", chars[chars.len() + 1 - max..].iter().collect::<String>()),
        false => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("remodel-folders-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_folder_is_counted_by_its_names() {
        let root = tmp("count");
        for f in ["vf2.zip", "daytona.7z", "daytonase.zip", "other.zip", "readme.txt", ".hidden.zip"] {
            fs::write(root.join(f), b"x").unwrap();
        }
        for d in ["topskatr", "saves", ".git"] {
            fs::create_dir(root.join(d)).unwrap();
        }
        let c = count(&root, &AtomicBool::new(false));
        assert_eq!((c.files, c.folders, c.readable, c.more), (5, 2, true, false));
        // A title once, whichever of its versions are there.
        let mut games = c.games.clone();
        games.sort_unstable();
        assert_eq!(games, ["daytona", "topskatr", "vf2"]);
        let l = list(&root, &AtomicBool::new(false));
        assert_eq!(l.dirs.iter().map(|d| d.0.as_str()).collect::<Vec<_>>(), ["saves", "topskatr"]);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_vanished_folder_and_a_looping_link_are_put_up_with() {
        let root = tmp("loop");
        let stop = AtomicBool::new(false);
        assert_eq!(count(&root.join("gone"), &stop), Count::default());
        assert!(!list(&root.join("gone"), &stop).here.readable);
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join("a"), root.join("b")).unwrap();
            std::os::unix::fs::symlink(root.join("b"), root.join("a")).unwrap();
            std::os::unix::fs::symlink(&root, root.join("round")).unwrap();
            let l = list(&root, &stop);
            assert_eq!(l.dirs.iter().map(|d| d.0.as_str()).collect::<Vec<_>>(), ["round"]);
        }
        fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_folder_says_so() {
        use std::os::unix::fs::PermissionsExt;
        let root = tmp("unreadable");
        fs::set_permissions(&root, fs::Permissions::from_mode(0o000)).unwrap();
        // (Root reads it all the same.)
        if fs::read_dir(&root).is_err() {
            assert!(!list(&root, &AtomicBool::new(false)).here.readable);
        }
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        fs::remove_dir_all(&root).unwrap();
    }

    fn end(s: &mut Scan) -> Result<Found, ()> {
        let from = Instant::now();
        loop {
            if let Some(out) = s.poll() {
                return out;
            }
            assert!(from.elapsed() < Duration::from_secs(20));
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn a_scan_replaced_by_another_stops_and_the_new_one_finds_what_a_direct_one_does() {
        let (a, b) = (tmp("scan-a"), tmp("scan-b"));
        for i in 0..40 {
            fs::write(a.join(format!("{i}.bin")), b"x").unwrap();
        }
        fs::write(b.join("x.bin"), b"x").unwrap();
        let mut scan = Scan::start(a.clone());
        let stop = scan.job.stop.clone();
        scan = Scan::start(b.clone());
        assert!(stop.load(Ordering::Relaxed), "the one replaced is told to stop");
        let found = end(&mut scan).unwrap();
        assert_eq!(found, Found { root: b.clone(), sets: romset::sets_with_clones(&b), files: 1, readable: true });
        assert_eq!((scan.done, scan.total), (1, 1), "the last word is the check, all files read");
        fs::remove_dir_all(&a).unwrap();
        fs::remove_dir_all(&b).unwrap();
    }

    #[test]
    fn long_paths_are_cut_from_the_front() {
        assert_eq!(shown(Path::new("/abc/defgh"), 7), "…/defgh");
        assert_eq!(shown(Path::new("/abc"), 7), "/abc");
        if let Some(home) = dirs::home_dir() {
            assert_eq!(shown(&home, 20), "~");
        }
    }
}
