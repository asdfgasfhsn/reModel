//! What the start page and the folder chooser read, each on a thread of its
//! own, so that a sleeping or network drive never stops the window: the scan
//! of the ROM folder, a folder's listing and a count of what looks like
//! games in one.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::time::Instant;

/// The most folders a listing shows, and entries a count looks at.
pub const MOST_FOLDERS: usize = 500;
const MOST_ENTRIES: usize = 5000;
/// How much further a longer folder is read, for folders only.
const MOST_PAST: usize = 50_000;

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
    /// There is nothing at all in it.
    pub empty: bool,
    /// The system refused it.
    pub denied: bool,
}

/// What to do about a refusal, on a Mac.
pub fn allow(denied: bool) -> &'static str {
    match denied && cfg!(target_os = "macos") {
        true => " Allow it in System Settings > Privacy & Security > Files and Folders.",
        false => "",
    }
}

fn refused(dir: &std::io::Result<fs::ReadDir>) -> bool {
    dir.as_ref().is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied)
}

/// Whether two paths are one folder, however each is spelled.
fn same(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let id = |p: &Path| fs::metadata(p).map(|m| (m.dev(), m.ino())).ok();
        if id(a).is_some_and(|a| Some(a) == id(b)) {
            return true;
        }
    }
    a == b
}

/// Folders of `home` a Mac asks the user about before a program may look in
/// them.
fn guarded(path: &Path, home: &Path) -> bool {
    ["Desktop", "Documents", "Downloads"].iter().any(|n| same(path, &home.join(n)))
}

/// Whether the folders in `dir` are drives.
fn holds_drives(dir: &Path) -> bool {
    let is = |d: &Path, roots: &[&str]| roots.iter().any(|r| same(d, Path::new(r)));
    is(dir, &["/Volumes", "/media", "/mnt", "/run/media"])
        || dir.parent().is_some_and(|p| is(p, &["/media", "/run/media"]))
}

/// The count of each of `dir`'s `folders`, for the chooser: a drive, and a
/// folder the user would be asked about, is not looked in until it is opened.
pub fn counted_in<'a>(dir: &Path, stop: &'a AtomicBool) -> impl Fn(&Path) -> Count + 'a {
    let drives = holds_drives(dir);
    let home = dirs::home_dir().filter(|_| cfg!(target_os = "macos"));
    move |path| match drives || home.as_ref().is_some_and(|h| guarded(path, h)) {
        true => Count { readable: true, unopened: true, ..Count::default() },
        false => list(path, stop).here,
    }
}

/// Scan `root` here and now: None once `watch` stops it.
pub fn scan_now(root: &Path, watch: &mut romset::Watch) -> Option<Found> {
    let started = Instant::now();
    let dir = fs::read_dir(root);
    let readable = dir.is_ok();
    let empty = dir.is_ok_and(|mut d| d.next().is_none());
    let done = romset::sets_with_clones_watched(root, watch)?;
    // (Asked again: it may have gone while it was scanned.)
    let after = fs::read_dir(root);
    let (readable, denied) = (readable && after.is_ok(), refused(&after));
    eprintln!("scan: {} sets in {:.2?} ({})", done.sets.len(), started.elapsed(), root.display());
    Some(Found { root: root.to_path_buf(), sets: done.sets, files: done.files, readable, empty, denied })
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
        let delay = crate::test_ms("REMODEL_TEST_SCAN_DELAY_MS");
        let job = Job::start(move |tx, stop| {
            let found = scan_now(&at, &mut |p| {
                if let Some(each) = delay {
                    std::thread::sleep(each);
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
    pub denied: bool,
    /// Not looked in.
    pub unopened: bool,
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
    let name = e.file_name();
    let name = name.to_string_lossy();
    // (A Mac's applications are folders too.)
    name.starts_with('.') || (cfg!(target_os = "macos") && name.ends_with(".app"))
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

/// A folder's own folders, by name, and its count.
#[derive(Clone, Debug, Default)]
pub struct Listing {
    pub dirs: Vec<(String, PathBuf)>,
    pub here: Count,
    /// There are more folders than are listed.
    pub more: bool,
}

/// Read `dir`, looking no deeper.
pub fn list(dir: &Path, stop: &AtomicBool) -> Listing {
    let mut l = Listing::default();
    let entries = fs::read_dir(dir);
    l.here.denied = refused(&entries);
    let Ok(entries) = entries else { return l };
    l.here.readable = true;
    let mut named = Vec::new();
    let mut entries = entries.flatten();
    let folder = |e: &fs::DirEntry| !hidden(e) && is_dir(e) == Some(true);
    let mut left_out = false;
    for (n, e) in entries.by_ref().enumerate() {
        if n >= MOST_ENTRIES || stop.load(Ordering::Relaxed) {
            l.here.more = true;
            left_out = folder(&e) || entries.take(MOST_PAST).any(|e| stop.load(Ordering::Relaxed) || folder(&e));
            break;
        }
        let Some(dir) = (!hidden(&e)).then(|| is_dir(&e)).flatten() else { continue };
        let name = e.file_name();
        named.extend(name.to_str().and_then(|n| title_named(n, dir)));
        if dir {
            l.here.folders += 1;
            l.dirs.push((name.to_string_lossy().into_owned(), e.path()));
        } else {
            l.here.files += 1;
        }
    }
    // (A full set is longer than is read: the known names are asked for.)
    if l.here.more {
        let ids = romset::games::ALL
            .iter()
            .flat_map(|g| std::iter::once(g.id).chain(romset::variants::of(g.id).filter(|v| v.plays).map(|v| v.id)));
        for id in ids.take_while(|_| !stop.load(Ordering::Relaxed)) {
            let zipped = ["zip", "7z"].iter().any(|x| dir.join(format!("{id}.{x}")).is_file());
            if zipped || dir.join(id).is_dir() {
                named.extend(title_named(id, true));
            }
        }
    }
    l.here.games = romset::games::ALL.iter().filter(|g| named.contains(&g.id)).map(|g| g.id).collect();
    l.dirs.sort_by_cached_key(|d| (d.0.to_lowercase(), d.0.clone()));
    l.more = left_out || l.dirs.len() > MOST_FOLDERS;
    l.dirs.truncate(MOST_FOLDERS);
    l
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
    // By the names and kinds the folder itself holds, never a question to a
    // drive: a Mac asks the user before a program may touch a network one. (Its
    // start-up disk is a link to `/` there: not a drive to choose.)
    let dirs = |p: &Path| {
        let all = fs::read_dir(p).into_iter().flatten().flatten();
        let real = all.filter(|e| !hidden(e) && e.file_type().is_ok_and(|k| k.is_dir()));
        let mut v: Vec<_> = real.map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())).collect();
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
    // (Asked of the system, not of the drives: a disconnected one, or an empty
    // card reader, would hold the rest back or bring up a box.)
    #[cfg(windows)]
    {
        // SAFETY: takes nothing and returns a bit for each letter in use.
        let letters = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() };
        for (i, letter) in ('A'..='Z').enumerate() {
            if letters & (1 << i) != 0 {
                out.push(place(&format!("Drive {letter}:"), PathBuf::from(format!("{letter}:\\"))));
            }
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
/// characters, cut from the front at a separator where one serves.
pub fn shown(path: &Path, max: usize) -> String {
    let home = dirs::home_dir().filter(|h| h.parent().is_some());
    let text = match home.and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
        None => path.display().to_string(),
    };
    let chars: Vec<char> = text.chars().collect();
    match chars.len() > max {
        true => {
            let tail = &chars[chars.len() + 1 - max..];
            // (A separator at the very end leaves nothing to show.)
            let at = tail[..tail.len() - 1].iter().position(|&c| std::path::is_separator(c)).unwrap_or(0);
            format!("…{}", tail[at..].iter().collect::<String>())
        }
        false => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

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
        let c = list(&root, &AtomicBool::new(false)).here;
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
        assert_eq!(list(&root.join("gone"), &stop).here, Count::default());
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
            let c = list(&root, &AtomicBool::new(false)).here;
            assert!(!c.readable && c.denied);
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
        assert_eq!(
            found,
            Found {
                root: b.clone(),
                sets: romset::sets_with_clones(&b),
                files: 1,
                readable: true,
                empty: false,
                denied: false
            }
        );
        assert_eq!((scan.done, scan.total), (1, 1), "the last word is the check, all files read");
        fs::remove_dir_all(&a).unwrap();
        fs::remove_dir_all(&b).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_guarded_folder_and_a_drive_are_known_however_they_are_spelled() {
        use std::os::unix::fs::symlink;
        let root = tmp("same");
        fs::create_dir_all(root.join("home/Desktop")).unwrap();
        fs::create_dir_all(root.join("home/Games")).unwrap();
        symlink(root.join("home"), root.join("other")).unwrap();
        assert!(guarded(&root.join("other/Desktop"), &root.join("home")));
        assert!(!guarded(&root.join("home/Games"), &root.join("home")));
        for d in ["/Volumes", "/mnt", "/media/you", "/run/media/you"] {
            assert!(holds_drives(Path::new(d)), "{d}");
        }
        assert!(!holds_drives(&root) && !holds_drives(Path::new("/mnt/disk")));
        // A link to `/` is no drive.
        symlink("/", root.join("home/disk")).unwrap();
        let mut out = Vec::new();
        mounted(&root.join("home"), "", &mut out);
        assert_eq!(out.iter().map(|p| p.value.as_str()).collect::<Vec<_>>(), ["Desktop", "Games"]);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn more_is_said_only_when_folders_were_left_out() {
        let root = tmp("many");
        for i in 0..=MOST_ENTRIES {
            fs::write(root.join(i.to_string()), b"").unwrap();
        }
        let stop = AtomicBool::new(false);
        assert!(!list(&root, &stop).more);
        // A set past what is read is still found by its name. (Whatever the
        // order of the entries, one more than is read leaves one out.)
        for f in ["daytona.zip", "vf2.7z"] {
            fs::write(root.join(f), b"").unwrap();
        }
        let mut games = list(&root, &stop).here.games;
        games.sort_unstable();
        assert_eq!(games, ["daytona", "vf2"]);
        // Within the first of them or past them: listed, or said.
        fs::create_dir(root.join("folder")).unwrap();
        let l = list(&root, &stop);
        assert_eq!(l.dirs.is_empty(), l.more);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn long_paths_are_cut_from_the_front() {
        assert_eq!(shown(Path::new("/abc/defgh"), 7), "…/defgh");
        assert_eq!(shown(Path::new("/abc"), 7), "/abc");
        // A separator at the end is no place to cut.
        assert_eq!(shown(Path::new("/abcdef/ghijklmnop/"), 8), "…klmnop/");
        // Not through the middle of a folder's name.
        assert_eq!(shown(Path::new("/abcdef/ghi/jk"), 10), "…/ghi/jk");
        if let Some(home) = dirs::home_dir() {
            assert_eq!(shown(&home, 20), "~");
        }
    }
}
