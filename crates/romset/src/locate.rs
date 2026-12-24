//! Finding a chip by what it is (its SHA-1), wherever the ROM folder keeps it:
//! in a zip or 7z under any member name, loose under any file name, in any
//! subfolder. A manifest's chip name is where [`crate::RomSet`] looks first;
//! this is what it falls back to when the name finds nothing or finds a
//! different dump.
//!
//! The folder is walked once (zips by their central directory alone), the
//! files are narrowed to the ones of the chip's size, and those are hashed
//! until one matches. A hash costs a read and a decompression, so every one
//! computed goes in a [`HashCache`], on disk between runs, keyed by what
//! says the file is unchanged (path, size, modification time, and for a zip
//! member its CRC-32). Two members with the same CRC-32 and size are
//! taken to be the same bytes when only the cache is asked; a chip picked
//! by content is always read and hashed again before it is used.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use crate::archive::{Archive, EXTENSIONS};
use crate::sha1::sha1_hex;
use crate::RomFile;

/// Archive files (zip or 7z) larger than this are not ROM sets (no Model 2 set's zip is a
/// tenth of it): an emulator's download bundling whole sets is skipped
/// unread rather than searched.
const MAX_ZIP: u64 = 128 << 20;
/// How deep below the ROM folder files are looked for.
const MAX_DEPTH: usize = 4;

/// SHA-1s computed before, by the file's identity (see the module comment).
/// Lives in a text file of `key<TAB>sha1` lines; with no file it is a plain
/// in-memory memo.
pub struct HashCache {
    path: Option<PathBuf>,
    map: HashMap<String, String>,
    used: HashSet<String>,
    dirty: bool,
}

/// More entries than this on disk and a save keeps only what the run used.
const KEEP: usize = 50_000;

impl HashCache {
    /// No file: remembers for this run only.
    pub fn memory() -> Self {
        HashCache { path: None, map: HashMap::new(), used: HashSet::new(), dirty: false }
    }

    /// The cache kept in `path` (read now, written by [`HashCache::save`]).
    pub fn at(path: &Path) -> Self {
        let mut c = HashCache { path: Some(path.to_path_buf()), ..Self::memory() };
        if let Ok(text) = fs::read_to_string(path) {
            for line in text.lines() {
                if let Some((k, v)) = line.split_once('\t') {
                    c.map.insert(k.to_string(), v.to_string());
                }
            }
        }
        c
    }

    /// The user's cache: `$REMODEL_ROM_CACHE` (a file; `off` for none), else
    /// `cache/rom-sha1.tsv` in `$RECOMPLAUNCHER_DATA` when RecompLauncher
    /// started us, else `remodel/rom-sha1.tsv` under `$XDG_CACHE_HOME` or `~/.cache`.
    pub fn user() -> Self {
        match std::env::var("REMODEL_ROM_CACHE") {
            Ok(p) if p == "off" => return Self::memory(),
            Ok(p) if !p.is_empty() => return Self::at(Path::new(&p)),
            _ => {}
        }
        // Started by RecompLauncher: its data folder's `cache`, which its
        // backups leave out.
        if let Some(d) = std::env::var_os("RECOMPLAUNCHER_DATA").filter(|v| !v.is_empty()) {
            return Self::at(&Path::new(&d).join("cache").join("rom-sha1.tsv"));
        }
        let base = std::env::var_os("XDG_CACHE_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".cache")));
        match base {
            Some(b) => Self::at(&b.join("remodel").join("rom-sha1.tsv")),
            None => Self::memory(),
        }
    }

    /// Where the folder index is kept beside this cache (none for a memory-only cache).
    fn index_path(&self) -> Option<PathBuf> {
        let p = self.path.as_ref()?;
        let mut name = p.file_name()?.to_os_string();
        name.push(".index");
        Some(p.with_file_name(name))
    }

    /// How many hashes it holds.
    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    fn get(&mut self, key: &str) -> Option<String> {
        let v = self.map.get(key)?.clone();
        self.used.insert(key.to_string());
        Some(v)
    }

    fn put(&mut self, key: String, sha1: String) {
        if key.contains(['\t', '\n']) {
            return;
        }
        self.used.insert(key.clone());
        if self.map.insert(key, sha1.clone()).as_ref() != Some(&sha1) {
            self.dirty = true;
        }
    }

    /// Write the cache back if this run added to it. Failing to is harmless.
    pub fn save(&mut self) {
        let Some(path) = self.path.clone().filter(|_| self.dirty) else { return };
        if self.map.len() > KEEP {
            let used = &self.used;
            self.map.retain(|k, _| used.contains(k));
        }
        let mut lines: Vec<String> = self.map.iter().map(|(k, v)| format!("{k}\t{v}\n")).collect();
        lines.sort();
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let tmp = temporary(&path);
        if fs::write(&tmp, lines.concat()).is_ok() && fs::rename(&tmp, &path).is_ok() {
            self.dirty = false;
        } else {
            let _ = fs::remove_file(&tmp);
        }
    }
}

#[derive(Clone)]
enum Loc {
    File { path: PathBuf, stamp: String },
    Member { zip: Arc<LazyArchive>, name: String, crc: Option<u32> },
}

/// Somewhere a chip's bytes could be: a file, or a member of a zip.
#[derive(Clone)]
pub(crate) struct Candidate {
    loc: Loc,
    pub size: u64,
}

/// An archive known by its path and stamp, opened (its directory read) only when a member
/// is read, so an index loaded from the index cache opens nothing.
pub(crate) struct LazyArchive {
    path: Option<PathBuf>,
    stamp: String,
    inner: OnceLock<Option<Arc<Archive>>>,
}

impl LazyArchive {
    /// `z`, already open, under `stamp` (the walk's own: the stamp comes from one source).
    fn opened_as(z: &Arc<Archive>, path: PathBuf, stamp: String) -> Arc<LazyArchive> {
        let inner = OnceLock::new();
        let _ = inner.set(Some(z.clone()));
        Arc::new(LazyArchive { path: Some(path), stamp, inner })
    }

    fn opened(z: &Arc<Archive>) -> Arc<LazyArchive> {
        let inner = OnceLock::new();
        let _ = inner.set(Some(z.clone()));
        Arc::new(LazyArchive { path: z.path().map(Path::to_path_buf), stamp: z.stamp().to_string(), inner })
    }

    fn unopened(path: PathBuf, stamp: String) -> Arc<LazyArchive> {
        Arc::new(LazyArchive { path: Some(path), stamp, inner: OnceLock::new() })
    }

    fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    fn stamp(&self) -> &str {
        &self.stamp
    }

    fn get(&self) -> Option<&Arc<Archive>> {
        self.inner.get_or_init(|| Archive::open(self.path.as_deref()?).ok().map(Arc::new)).as_ref()
    }

    fn read(&self, name: &str) -> Option<Result<Vec<u8>, String>> {
        self.get()?.read(name)
    }

    fn block_mates(&self, name: &str) -> Vec<crate::zip::Member> {
        self.get().map(|a| a.block_mates(name)).unwrap_or_default()
    }
}

fn member_key(zip: &LazyArchive, name: &str, crc: Option<u32>) -> String {
    format!(
        "z|{}|{}|{name}|{}",
        zip.path().map_or(String::new(), |p| p.display().to_string()),
        zip.stamp(),
        crc.map_or("none".to_string(), |c| format!("{c:08x}"))
    )
}

fn file_stamp(m: &fs::Metadata) -> String {
    let mtime =
        m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
    format!("{}:{mtime}", m.len())
}

impl Candidate {
    pub fn file(path: PathBuf) -> Option<Candidate> {
        let m = fs::metadata(&path).ok().filter(|m| m.is_file())?;
        Some(Candidate { size: m.len(), loc: Loc::File { stamp: file_stamp(&m), path } })
    }

    /// Member `name` (as [`Archive::read`] finds it) of `zip`.
    pub fn member(zip: &Arc<Archive>, name: &str) -> Option<Candidate> {
        let m = zip.member(name)?;
        Some(Candidate {
            size: m.size,
            loc: Loc::Member { zip: LazyArchive::opened(zip), name: m.name, crc: m.has_crc.then_some(m.crc) },
        })
    }

    /// An archive member's CRC-32 from the archive's directory (a file has none to hand).
    pub fn listed_crc32(&self) -> Option<u32> {
        match &self.loc {
            Loc::Member { crc, .. } => *crc,
            Loc::File { .. } => None,
        }
    }

    /// Where it is, for messages: the file, or `zip:member`.
    pub fn label(&self) -> String {
        match &self.loc {
            Loc::File { path, .. } => path.display().to_string(),
            Loc::Member { zip, name, .. } => match zip.path() {
                Some(p) => format!("{}:{name}", p.display()),
                None => name.clone(),
            },
        }
    }

    fn key(&self) -> String {
        match &self.loc {
            Loc::File { path, stamp } => format!("f|{}|{stamp}", path.display()),
            Loc::Member { zip, name, crc } => member_key(zip, name, *crc),
        }
    }

    pub fn read(&self) -> Result<Vec<u8>, String> {
        match &self.loc {
            Loc::File { path, .. } => fs::read(path).map_err(|e| format!("{}: {e}", path.display())),
            Loc::Member { zip, name, .. } => {
                zip.read(name).unwrap_or_else(|| Err(format!("{name}: not in the archive")))
            }
        }
    }

    /// Its SHA-1: from the cache if it knows this file (or, for a member, one with the
    /// same CRC-32 and size), else computed and remembered.
    pub fn sha1(&self, cache: &mut HashCache) -> Result<String, String> {
        let key = self.key();
        if let Some(h) = cache.get(&key) {
            return Ok(h);
        }
        let same = match &self.loc {
            Loc::Member { crc: Some(crc), .. } => Some(format!("c|{crc:08x}|{}", self.size)),
            Loc::Member { crc: None, .. } => None,
            Loc::File { .. } => None,
        };
        if let Some(h) = same.as_deref().and_then(|k| cache.get(k)) {
            cache.put(key, h.clone());
            return Ok(h);
        }
        let h = sha1_hex(&self.read()?);
        cache.put(key, h.clone());
        if let Some(k) = same {
            cache.put(k, h.clone());
        }
        // A solid block was just decoded for this member: hash its other members now, while
        // they are in memory, so probes for chips of other sizes do not decode it again.
        if let Loc::Member { zip, name, .. } = &self.loc {
            for m in zip.block_mates(name) {
                let crc = m.has_crc.then_some(m.crc);
                let mk = member_key(zip, &m.name, crc);
                if m.name == *name || m.size == 0 || cache.get(&mk).is_some() {
                    continue;
                }
                if let Some(Ok(data)) = zip.read(&m.name) {
                    let mh = sha1_hex(&data);
                    cache.put(mk, mh.clone());
                    if let Some(c) = crc {
                        cache.put(format!("c|{c:08x}|{}", m.size), mh);
                    }
                }
            }
        }
        Ok(h)
    }
}

/// A name to write `path`'s next contents under, this save's own: a scan
/// stopped and the one after it may both be saving.
fn temporary(path: &Path) -> PathBuf {
    static SAVES: AtomicUsize = AtomicUsize::new(0);
    let n = SAVES.fetch_add(1, Ordering::Relaxed);
    path.with_extension(format!("tmp{}-{n}", std::process::id()))
}

/// Version of the index cache's format; another version's file is ignored.
const INDEX_VERSION: u32 = 1;

/// One archive's directory as the index cache keeps it.
#[derive(Clone)]
struct CachedArchive {
    stamp: String,
    members: Vec<(String, u64, Option<u32>)>,
}

/// The directories of the archives under the ROM folders walked before, by path, each valid
/// while the archive's size and modification time are what they were. A file that cannot be
/// read, is of another version or is malformed in any line is no cache at all.
#[derive(Default)]
struct IndexCache {
    path: Option<PathBuf>,
    archives: HashMap<String, CachedArchive>,
}

impl IndexCache {
    fn load(path: Option<PathBuf>) -> IndexCache {
        let archives = path.as_deref().and_then(|p| fs::read_to_string(p).ok()).and_then(|t| Self::parse(&t));
        IndexCache { path, archives: archives.unwrap_or_default() }
    }

    fn parse(text: &str) -> Option<HashMap<String, CachedArchive>> {
        // A file cut off mid-line (the writer ends every line with a newline) is no cache.
        if !text.ends_with('\n') {
            return None;
        }
        let mut lines = text.lines();
        if lines.next()? != format!("remodel-rom-index\t{INDEX_VERSION}") {
            return None;
        }
        let mut out = HashMap::new();
        while let Some(head) = lines.next() {
            let mut f = head.split('\t');
            if f.next()? != "A" {
                return None;
            }
            let (path, stamp) = (f.next()?.to_string(), f.next()?.to_string());
            let n: usize = f.next()?.parse().ok()?;
            if f.next().is_some() {
                return None;
            }
            let mut members = Vec::with_capacity(n.min(10_000));
            for _ in 0..n {
                let mut f = lines.next()?.split('\t');
                if f.next()? != "M" {
                    return None;
                }
                let name = f.next()?.to_string();
                let size = f.next()?.parse().ok()?;
                let crc = match f.next()? {
                    "-" => None,
                    c => Some(u32::from_str_radix(c, 16).ok()?),
                };
                if f.next().is_some() {
                    return None;
                }
                members.push((name, size, crc));
            }
            out.insert(path, CachedArchive { stamp, members });
        }
        Some(out)
    }

    /// Write `seen` (the archives walked under `root`) and what the file held for other folders.
    fn save(&self, root: &Path, seen: &HashMap<String, CachedArchive>) {
        let Some(path) = &self.path else { return };
        let mut all: Vec<(&String, &CachedArchive)> = seen.iter().collect();
        all.extend(self.archives.iter().filter(|(k, _)| !Path::new(k.as_str()).starts_with(root)));
        all.sort_by(|a, b| a.0.cmp(b.0));
        let mut text = format!("remodel-rom-index\t{INDEX_VERSION}\n");
        for (k, a) in all {
            text.push_str(&format!("A\t{k}\t{}\t{}\n", a.stamp, a.members.len()));
            for (name, size, crc) in &a.members {
                match crc {
                    Some(c) => text.push_str(&format!("M\t{name}\t{size}\t{c:08x}\n")),
                    None => text.push_str(&format!("M\t{name}\t{size}\t-\n")),
                }
            }
        }
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let tmp = temporary(path);
        if fs::write(&tmp, text).is_err() || fs::rename(&tmp, path).is_err() {
            let _ = fs::remove_file(&tmp);
        }
    }
}

/// Where a scan of a ROM folder has got to ([`crate::sets_with_clones_watched`]).
#[derive(Clone, Copy, Debug)]
pub struct ScanAt<'a> {
    /// Files read so far, of `total` (0 while the folders are still being listed).
    pub done: usize,
    pub total: usize,
    /// The file about to be read, or what is being checked.
    pub file: &'a str,
}

/// Told where a scan is; false stops it.
pub type Watch<'a> = dyn FnMut(ScanAt) -> bool + 'a;

/// Every file under a ROM folder (and every member of its zips), by size.
struct Index {
    by_size: HashMap<u64, Vec<Candidate>>,
    /// The archives walked, for the index cache.
    seen: HashMap<String, CachedArchive>,
    /// How many archives were opened (not taken from the cache).
    opened: usize,
    /// How many archives were taken from the cache.
    cached: usize,
    /// Whether `seen` holds an archive the cache file does not.
    new_entries: bool,
    /// How many files the folders hold (hidden ones and the like left out).
    files: usize,
    /// The working folder, to make cache keys absolute when the ROM folder was given relative.
    cwd: Option<PathBuf>,
}

impl Index {
    /// The index, and whether it is whole: `watch` may stop it.
    fn scan(root: &Path, cache: &IndexCache, watch: &mut Watch) -> (Index, bool) {
        let cwd = if root.is_absolute() { None } else { std::env::current_dir().ok() };
        let mut index = Index {
            by_size: HashMap::new(),
            seen: HashMap::new(),
            opened: 0,
            cached: 0,
            new_entries: false,
            files: 0,
            cwd,
        };
        // Listed first, so that the progress has its total.
        let mut files = Vec::new();
        if list(root, 0, &mut files, watch).is_none() {
            return (index, false);
        }
        index.files = files.len();
        for (done, (p, m)) in files.into_iter().enumerate() {
            let file = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            if !watch(ScanAt { done, total: index.files, file }) {
                return (index, false);
            }
            index.add(p, &m, cache);
        }
        (index, true)
    }

    fn add(&mut self, p: PathBuf, m: &fs::Metadata, cache: &IndexCache) {
        if p.extension().is_some_and(|e| EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x))) {
            if m.len() <= MAX_ZIP {
                self.add_archive_file(p, m, cache);
            }
        } else if m.is_file() {
            let c = Candidate { size: m.len(), loc: Loc::File { stamp: file_stamp(m), path: p } };
            self.by_size.entry(c.size).or_default().push(c);
        }
    }

    fn add_archive(&mut self, z: &Arc<LazyArchive>, members: &[(String, u64, Option<u32>)]) {
        for (name, size, crc) in members {
            let loc = Loc::Member { zip: z.clone(), name: name.clone(), crc: *crc };
            self.by_size.entry(*size).or_default().push(Candidate { size: *size, loc });
        }
    }

    fn add_archive_file(&mut self, p: PathBuf, m: &fs::Metadata, cache: &IndexCache) {
        let stamp = file_stamp(m);
        // Only a path that survives the cache's text format is kept in it, as an absolute one.
        let abs = match &self.cwd {
            Some(c) => c.join(&p),
            None => p.clone(),
        };
        // (One spelling: Windows takes both slashes, and a folder may be given with either.)
        let abs: PathBuf = abs.components().collect();
        let key = abs.to_str().filter(|k| !k.contains(['\t', '\n'])).map(str::to_string);
        if let Some(key) = &key {
            if let Some(c) = cache.archives.get(key).filter(|c| c.stamp == stamp) {
                let z = LazyArchive::unopened(p, stamp.clone());
                self.add_archive(&z, &c.members);
                self.seen.insert(key.clone(), CachedArchive { stamp, members: c.members.clone() });
                self.cached += 1;
                return;
            }
        }
        self.opened += 1;
        // An archive that fails to open is not remembered: the failure may be temporary.
        let Ok(z) = Archive::open(&p) else { return };
        let z = Arc::new(z);
        let members: Vec<_> =
            z.members().into_iter().map(|mem| (mem.name, mem.size, mem.has_crc.then_some(mem.crc))).collect();
        // The archive is open already: keep it for reads rather than open it again.
        self.add_archive(&LazyArchive::opened_as(&z, p, stamp.clone()), &members);
        if let Some(key) = key {
            if !members.iter().any(|(n, _, _)| n.contains(['\t', '\n'])) {
                self.seen.insert(key, CachedArchive { stamp, members });
                self.new_entries = true;
            }
        }
    }
}

/// The files under `dir`, in path order, onto `out`. None: stopped by `watch`.
fn list(dir: &Path, depth: usize, out: &mut Vec<(PathBuf, fs::Metadata)>, watch: &mut Watch) -> Option<()> {
    let file = dir.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    if !watch(ScanAt { done: 0, total: 0, file }) {
        return None;
    }
    let Ok(rd) = fs::read_dir(dir) else { return Some(()) };
    // (The entry's own metadata where it is not a link: no second call per file.)
    let mut entries: Vec<(PathBuf, Option<fs::Metadata>)> = rd
        .flatten()
        .map(|e| {
            let m = match e.metadata() {
                Ok(m) if !m.file_type().is_symlink() => Some(m),
                _ => fs::metadata(e.path()).ok(),
            };
            (e.path(), m)
        })
        .collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    for (p, m) in entries {
        // (Hidden files, and the m2emu emulator download: never read, whatever its size.)
        let hidden = p
            .file_name()
            .and_then(|n| n.to_str())
            .is_none_or(|n| n.starts_with('.') || n.to_ascii_lowercase().starts_with("m2emu"));
        let Some(m) = m else { continue };
        if hidden {
            continue;
        }
        if !m.is_dir() {
            out.push((p, m));
        } else if depth < MAX_DEPTH {
            list(&p, depth + 1, out, watch)?;
        }
    }
    Some(())
}

/// Finds chips under one ROM folder by content. The folder is walked the first time it is asked.
pub(crate) struct Locator {
    root: PathBuf,
    index: Option<Index>,
    /// Where the folder index is kept between runs, if anywhere.
    cache_file: Option<PathBuf>,
}

impl Locator {
    pub fn new(root: &Path) -> Self {
        Locator { root: root.to_path_buf(), index: None, cache_file: None }
    }

    /// A locator that keeps its folder index beside `cache`'s file, so the next run opens
    /// only the archives that changed.
    pub fn cached(root: &Path, cache: &HashCache) -> Self {
        Locator { cache_file: cache.index_path(), ..Self::new(root) }
    }

    /// Walk the folder now, telling `watch`: how many files it holds, or None once
    /// `watch` stops it (the archives read by then stay in the index cache).
    pub fn walk(&mut self, watch: &mut Watch) -> Option<usize> {
        if let Some(index) = &self.index {
            return Some(index.files);
        }
        let (root, file) = (&self.root, &self.cache_file);
        let cache = IndexCache::load(file.clone());
        let (mut index, whole) = Index::scan(root, &cache, watch);
        let abs = if root.is_absolute() { root.clone() } else { index.cwd.clone().unwrap_or_default().join(root) };
        // Rewritten only when an archive was added or one is gone.
        let before = cache.archives.keys().filter(|k| Path::new(k.as_str()).starts_with(&abs)).count();
        if !whole {
            if index.new_entries {
                // What the file had of the archives not reached stays.
                for (k, a) in cache.archives.iter().filter(|(k, _)| Path::new(k.as_str()).starts_with(&abs)) {
                    index.seen.entry(k.clone()).or_insert_with(|| a.clone());
                }
                cache.save(&abs, &index.seen);
            }
            return None;
        }
        if index.new_entries || index.seen.len() != before {
            cache.save(&abs, &index.seen);
        }
        Some(self.index.insert(index).files)
    }

    /// How many files the folder holds; 0 if nothing has had it walked.
    pub fn files(&self) -> usize {
        self.index.as_ref().map_or(0, |i| i.files)
    }

    fn index(&mut self) -> &Index {
        if self.index.is_none() {
            self.walk(&mut |_| true);
        }
        self.index.as_ref().expect("an unwatched walk is never stopped")
    }

    /// (archives opened, archives taken from the index cache) by the walk; for tests.
    #[cfg(test)]
    pub fn walk_stats(&mut self) -> (usize, usize) {
        let i = self.index();
        (i.opened, i.cached)
    }

    /// Every file and member indexed as `size label crc`, sorted; for tests.
    #[cfg(test)]
    pub fn listing(&mut self) -> Vec<String> {
        let mut v: Vec<String> = self
            .index()
            .by_size
            .values()
            .flatten()
            .map(|c| format!("{} {} {:?}", c.size, c.label(), c.listed_crc32()))
            .collect();
        v.sort();
        v
    }

    /// How many files and members have exactly `size` bytes.
    pub fn count(&mut self, size: usize) -> usize {
        self.index().by_size.get(&(size as u64)).map_or(0, Vec::len)
    }

    /// A file or member whose SHA-1 is `rom`'s. With `read`, its bytes too, read and hashed
    /// again (so a cached hash that was wrong cannot put a wrong chip in).
    pub fn find(&mut self, rom: &RomFile, cache: &mut HashCache, read: bool) -> Option<(Candidate, Vec<u8>)> {
        let cands = self.index().by_size.get(&(rom.size as u64))?.clone();
        // Members whose directory CRC-32 and size are the chip's come first, so the usual case
        // unpacks one member and not every member of that size. A scan (nothing to read) takes
        // such a member as it is; a load reads it and checks the SHA-1 as ever.
        let want_crc = crate::games::crc32_of(rom.sha1);
        if let Some(crc) = want_crc {
            for c in cands.iter().filter(|c| c.listed_crc32() == Some(crc)) {
                if !read {
                    return Some((c.clone(), Vec::new()));
                }
                if let Ok(data) = c.read() {
                    if sha1_hex(&data) == rom.sha1 {
                        return Some((c.clone(), data));
                    }
                }
            }
        }
        // A member whose directory CRC-32 is not the chip's cannot have its SHA-1 (an archive
        // whose bytes disagree with its directory is an error to read), so it is not unpacked
        // and hashed; only members and files with no CRC to compare are.
        for c in cands.into_iter().filter(|c| want_crc.is_none() || c.listed_crc32().is_none()) {
            if c.sha1(cache).is_ok_and(|h| h == rom.sha1) {
                if !read {
                    return Some((c, Vec::new()));
                }
                if let Ok(data) = c.read() {
                    if sha1_hex(&data) == rom.sha1 {
                        return Some((c, data));
                    }
                }
            }
        }
        None
    }
}
