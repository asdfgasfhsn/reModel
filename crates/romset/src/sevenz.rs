//! Reading ROM sets from 7z archives (MAME and FBNeo users keep their sets
//! that way). The format and its codecs come from the `sevenz-rust2` crate
//! (pure Rust, Apache-2.0: LZMA, LZMA2, PPMd, BZip2, Deflate, the BCJ/BCJ2/delta
//! filters); this module is the part the rest of reModel sees: the member
//! list from the archive's header alone, and a member's bytes on request.
//!
//! A solid 7z packs many members into one compressed block that can only be
//! decoded from its start. Loading a set reads every chip of it, so a decoded
//! block is kept (all its members) in one process-wide cache, least recently
//! used first out, under a total budget of [`BUDGET`] bytes whatever number of
//! archives were touched; a set load or a folder scan clears what it kept
//! ([`clear_cache_under`]). Archives themselves hold no decoded data. A block
//! larger than the budget is not kept: it is decoded again for each member
//! read (slow but bounded).

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use sevenz_rust2::{Archive, BlockDecoder, Password};

use crate::zip::Member;

/// The most decoded data the cache keeps, in bytes, over all archives.
const BUDGET: usize = 256 << 20;
/// Dictionary/model memory one decoder may ask for, in KiB (7-Zip's presets
/// stay far below it); an archive wanting more is refused.
const MEMORY_KB: usize = 256 << 10;
/// The largest member read: no Model 2 chip is a tenth of it. A bigger one
/// (another system's disc image) is listed but not read.
const MAX_MEMBER: u64 = 128 << 20;

struct Entry {
    name: String,
    size: u64,
    crc: Option<u32>,
    /// Index into the archive's files.
    file: usize,
    /// The compressed block holding it (None: it has no data, an empty file).
    block: Option<usize>,
}

/// A block's members: file index and contents.
type Files = Vec<(usize, Vec<u8>)>;

/// One decoded block: the contents of its members, by file index.
struct Kept {
    path: PathBuf,
    stamp: String,
    block: usize,
    bytes: usize,
    files: Files,
}

/// Decoded blocks, least recently used first, within a budget.
struct BlockCache {
    budget: usize,
    items: Vec<Kept>,
}

impl BlockCache {
    const fn new(budget: usize) -> Self {
        BlockCache { budget, items: Vec::new() }
    }

    fn total(&self) -> usize {
        self.items.iter().map(|k| k.bytes).sum()
    }

    /// Member `file` of the kept block, which becomes the most recently used.
    fn get(&mut self, path: &Path, stamp: &str, block: usize, file: usize) -> Option<Vec<u8>> {
        let i = self.items.iter().position(|k| k.block == block && k.stamp == stamp && k.path == path)?;
        let k = self.items.remove(i);
        let data = k.files.iter().find(|(f, _)| *f == file).map(|(_, b)| b.clone());
        self.items.push(k);
        data
    }

    /// Keep `k`, dropping the least recently used until it fits; a block over the budget is not kept.
    fn put(&mut self, k: Kept) {
        if k.bytes > self.budget {
            return;
        }
        self.items.retain(|o| !(o.block == k.block && o.stamp == k.stamp && o.path == k.path));
        while self.total() + k.bytes > self.budget {
            self.items.remove(0);
        }
        self.items.push(k);
    }
}

static CACHE: Mutex<BlockCache> = Mutex::new(BlockCache::new(BUDGET));

fn cache() -> std::sync::MutexGuard<'static, BlockCache> {
    CACHE.lock().unwrap_or_else(|p| p.into_inner())
}

/// The dictionary (or model) memory block `block` asks its decoder for, in KiB: the largest of
/// its LZMA, LZMA2 and PPMd coders' (the other methods and filters need little).
fn dictionary_kb(archive: &Archive, block: usize) -> usize {
    use sevenz_rust2::EncoderMethod as M;
    archive.blocks[block]
        .coders
        .iter()
        .filter_map(|c| {
            let p = c.properties();
            let bytes = match c.encoder_method_id() {
                id if id == M::ID_LZMA2 => {
                    let b = *p.first()? as u32;
                    if b > 40 {
                        return None;
                    }
                    (2u64 | (b as u64 & 1)) << (b / 2 + 11)
                }
                id if id == M::ID_LZMA => u32::from_le_bytes(p.get(1..5)?.try_into().ok()?) as u64,
                id if id == M::ID_PPMD => u32::from_le_bytes(p.get(1..5)?.try_into().ok()?) as u64,
                _ => return None,
            };
            Some((bytes / 1024) as usize)
        })
        .max()
        .unwrap_or(0)
}

/// Threads one block decode may use: LZMA2 data packed in several independent chunks (as 7-Zip
/// does on a multi-core machine) decodes about that many times faster, each thread holding its own
/// dictionary, so as many as fit in [`MEMORY_KB`], at most 4. A decoder given a memory limit
/// decodes on one thread, so the limit is checked here, and given to the decoder only for one.
fn decode_threads(dict_kb: usize) -> u32 {
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    (cpus.min(MEMORY_KB / dict_kb.max(1)).max(1)) as u32
}

/// Whether blocks kept for `root` are held until a [`crate::BlockScope`] ends.
static HOLD: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub(crate) fn hold() {
    HOLD.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
}

pub(crate) fn unhold() {
    HOLD.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
}

pub(crate) fn held() -> bool {
    HOLD.load(std::sync::atomic::Ordering::SeqCst) > 0
}

/// Drop what the cache kept of the archives under `root` (a set load or scan
/// of that folder is over).
pub fn clear_cache_under(root: &Path) {
    cache().items.retain(|k| !k.path.starts_with(root));
}

/// Why `e` stopped a 7z read, in words for the person with the ROM folder.
fn describe(e: &sevenz_rust2::Error) -> String {
    use sevenz_rust2::Error as E;
    match e {
        E::PasswordRequired | E::MaybeBadPassword(_) => "encrypted (not supported)".into(),
        E::UnsupportedCompressionMethod(m) => format!("compression method {m} is not supported"),
        E::Unsupported(what) => format!("not supported: {what}"),
        E::MaxMemLimited { actaul_kb, .. } => {
            format!("needs {} MB of memory to decode, more than allowed", actaul_kb / 1024)
        }
        E::BadSignature(_) => "not a 7z archive".into(),
        // A checksum failed while reading a block: the crate wraps it in an I/O error.
        E::Io(io, _)
            if matches!(io.get_ref().and_then(|i| i.downcast_ref::<E>()), Some(E::ChecksumVerificationFailed)) =>
        {
            "damaged (checksum mismatch)".into()
        }
        E::ChecksumVerificationFailed | E::NextHeaderCrcMismatch => "damaged (checksum mismatch)".into(),
        other => format!("damaged or unreadable 7z archive ({other:?})"),
    }
}

pub struct SevenZ {
    path: PathBuf,
    stamp: String,
    archive: Archive,
    entries: Vec<Entry>,
}

/// Blocks decoded so far, by archive file (tests check a block is decoded once).
#[cfg(test)]
static DECODES: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

#[cfg(test)]
pub(crate) fn decodes_of(path: &Path) -> usize {
    DECODES.lock().unwrap_or_else(|p| p.into_inner()).iter().filter(|p| *p == path).count()
}

impl SevenZ {
    /// Open the archive at `path`: only its header is read.
    pub fn open(path: &Path) -> Result<SevenZ, String> {
        let err = |e: String| format!("{}: {e}", path.display());
        let mut f = File::open(path).map_err(|e| err(e.to_string()))?;
        let meta = f.metadata().map_err(|e| err(e.to_string()))?;
        let mtime =
            meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
        let archive =
            Archive::read_with_memory_limit(&mut f, &Password::empty(), MEMORY_KB).map_err(|e| err(describe(&e)))?;
        let mut entries = Vec::new();
        for (file, e) in archive.files.iter().enumerate() {
            if e.is_directory || e.is_anti_item {
                continue;
            }
            let block = archive.stream_map.file_block_index.get(file).copied().flatten();
            entries.push(Entry {
                name: e.name.replace('\\', "/"),
                size: e.size,
                crc: e.has_crc.then_some(e.crc as u32),
                file,
                block,
            });
        }
        Ok(SevenZ { path: path.to_path_buf(), stamp: format!("{}:{mtime}", meta.len()), archive, entries })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn stamp(&self) -> &str {
        &self.stamp
    }

    pub fn members(&self) -> Vec<Member> {
        self.entries.iter().map(Entry::member).collect()
    }

    fn entry(&self, name: &str) -> Option<&Entry> {
        crate::archive::pick_name(self.entries.iter().map(|e| e.name.as_str()), name).map(|i| &self.entries[i])
    }

    pub fn member(&self, name: &str) -> Option<Member> {
        self.entry(name).map(Entry::member)
    }

    /// The members that share `name`'s compressed block (itself included) when the block is small
    /// enough to be kept: reading one decodes them all, so a caller that wants them all asks here.
    pub fn block_mates(&self, name: &str) -> Vec<Member> {
        let Some(block) = self.entry(name).and_then(|e| e.block) else { return Vec::new() };
        if self.archive.blocks[block].get_unpack_size() > BUDGET as u64 {
            return Vec::new();
        }
        self.entries.iter().filter(|e| e.block == Some(block)).map(Entry::member).collect()
    }

    /// Decode `block`. Under the budget every member of it is kept; otherwise only `want`
    /// (a file index). Members over [`MAX_MEMBER`] are skipped.
    fn decode(&self, block: usize, want: usize) -> Result<Kept, String> {
        #[cfg(test)]
        DECODES.lock().unwrap_or_else(|p| p.into_inner()).push(self.path.clone());
        let err = |e: String| format!("{}: {e}", self.path.display());
        let keep_all = self.archive.blocks[block].get_unpack_size() <= BUDGET as u64;
        let run = |threads: u32| -> Result<(Files, usize), sevenz_rust2::Error> {
            let mut f = File::open(&self.path)?;
            let pass = Password::empty();
            let mut files = Vec::new();
            let mut bytes = 0;
            let mut at = self.archive.stream_map.block_first_file_index[block];
            BlockDecoder::new_with_memory_limit(
                threads,
                if threads > 1 { usize::MAX / 1024 } else { MEMORY_KB },
                block,
                &self.archive,
                &pass,
                &mut f,
            )
            .for_each_entries(&mut |e, r| {
                let file = at;
                at += 1;
                if e.has_stream && e.size > 0 && e.size <= MAX_MEMBER && (keep_all || file == want) {
                    // (Exact capacity: a grown buffer's spare room would count against the budget unseen.)
                    let mut buf = Vec::with_capacity(e.size as usize);
                    r.read_to_end(&mut buf)?;
                    bytes += buf.len();
                    files.push((file, buf));
                }
                Ok(keep_all || file != want)
            })?;
            Ok((files, bytes))
        };
        let dict = dictionary_kb(&self.archive, block);
        if dict > MEMORY_KB {
            return Err(err(format!("needs {} MB of memory to decode, more than allowed", dict / 1024)));
        }
        let (files, bytes) = run(decode_threads(dict)).map_err(|e| err(describe(&e)))?;
        Ok(Kept { path: self.path.clone(), stamp: self.stamp.clone(), block, bytes, files })
    }

    /// A member's contents by name (case-insensitive; a name with a folder names that
    /// folder's member, a bare name ignores folders), checked against its CRC-32.
    pub fn read(&self, name: &str) -> Option<Result<Vec<u8>, String>> {
        let e = self.entry(name)?;
        let read = || -> Result<Vec<u8>, String> {
            if e.size == 0 {
                return Ok(Vec::new());
            }
            let Some(block) = e.block else { return Ok(Vec::new()) };
            if e.size > MAX_MEMBER {
                return Err(format!(
                    "{}: {}: too large for a ROM chip ({} bytes)",
                    self.path.display(),
                    e.name,
                    e.size
                ));
            }
            if self.archive.is_file_encrypted(e.file) {
                return Err(format!("{}: {}: encrypted (not supported)", self.path.display(), e.name));
            }
            let hit = cache().get(&self.path, &self.stamp, block, e.file);
            let out =
                match hit {
                    Some(b) => b,
                    None => {
                        // (Decoded with the cache unlocked: a read of another archive does not wait for it.)
                        let k = self.decode(block, e.file)?;
                        let b =
                            k.files.iter().find(|(f, _)| *f == e.file).map(|(_, b)| b.clone()).ok_or_else(|| {
                                format!("{}: {}: not found in its block", self.path.display(), e.name)
                            })?;
                        cache().put(k);
                        b
                    }
                };
            if out.len() as u64 != e.size || e.crc.is_some_and(|c| png::crc32(&out) != c) {
                return Err(format!("{}: {}: CRC or size mismatch", self.path.display(), e.name));
            }
            Ok(out)
        };
        Some(read())
    }
}

impl Entry {
    fn member(&self) -> Member {
        Member { name: self.name.clone(), size: self.size, crc: self.crc.unwrap_or(0), has_crc: self.crc.is_some() }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use sevenz_rust2::{ArchiveEntry, ArchiveWriter, SourceReader};
    use std::io::Cursor;

    /// A 7z archive of `(name, body)` members: one solid block, or one block per member.
    pub(crate) fn sevenz_of(members: &[(&str, &[u8])], solid: bool) -> Vec<u8> {
        let mut w = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
        if solid {
            let entries = members.iter().map(|(n, _)| ArchiveEntry::new_file(n)).collect();
            let readers = members.iter().map(|(_, b)| SourceReader::new(Cursor::new(b.to_vec()))).collect();
            w.push_archive_entries(entries, readers).unwrap();
        } else {
            for (n, b) in members {
                w.push_archive_entry(ArchiveEntry::new_file(n), Some(Cursor::new(b.to_vec()))).unwrap();
            }
        }
        w.finish().unwrap().into_inner()
    }

    fn body(seed: u32, len: u32) -> Vec<u8> {
        (0..len).map(|i| (i.wrapping_mul(seed) % 251) as u8).collect()
    }

    fn write(name: &str, bytes: &[u8]) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("remodel-7z-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.7z");
        std::fs::write(&path, bytes).unwrap();
        (dir, path)
    }

    #[test]
    fn lists_and_reads_members_solid_or_not() {
        let (a, b, c) = (body(7, 3000), body(11, 70_000), Vec::new());
        let members: [(&str, &[u8]); 3] = [("a.bin", &a), ("sub/B.bin", &b), ("empty", &c)];
        for solid in [true, false] {
            let (dir, path) = write("list", &sevenz_of(&members, solid));
            let z = SevenZ::open(&path).unwrap();
            let listed: Vec<_> = z.members().into_iter().map(|m| (m.name, m.size, m.crc)).collect();
            assert_eq!(
                listed,
                [
                    ("a.bin".into(), 3000, png::crc32(&a)),
                    ("sub/B.bin".into(), 70_000, png::crc32(&b)),
                    ("empty".into(), 0, 0)
                ]
            );
            assert!(!z.stamp().is_empty());
            assert_eq!(z.read("b.bin").unwrap().unwrap(), b, "bare, any case, folder ignored");
            assert_eq!(z.read("a.bin").unwrap().unwrap(), a);
            assert_eq!(z.read("sub/b.bin").unwrap().unwrap(), b);
            assert!(z.read("empty").unwrap().unwrap().is_empty());
            assert!(z.read("missing").is_none());
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[test]
    fn a_solid_block_is_decoded_once_for_all_its_members() {
        let chips: Vec<Vec<u8>> = (1..=6).map(|i| body(i * 13, 40_000)).collect();
        let names: Vec<String> = (0..6).map(|i| format!("chip{i}")).collect();
        let members: Vec<(&str, &[u8])> =
            names.iter().map(|n| n.as_str()).zip(chips.iter().map(|c| c.as_slice())).collect();
        let (dir, path) = write("solid", &sevenz_of(&members, true));
        let z = SevenZ::open(&path).unwrap();
        assert!(z.archive.is_solid);
        // Out of order, and twice.
        for i in [4, 0, 5, 2, 1, 3, 4] {
            assert_eq!(z.read(&names[i]).unwrap().unwrap(), chips[i]);
        }
        assert_eq!(decodes_of(&path), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_damaged_archive_is_an_error_naming_the_file() {
        let a = body(5, 20_000);
        let good = sevenz_of(&[("a", &a), ("b", &body(9, 20_000))], true);
        // Not 7z at all.
        let (dir, path) = write("junk", b"this is not an archive, just text");
        let e = SevenZ::open(&path).err().unwrap();
        assert!(e.contains("t.7z") && e.contains("7z"), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
        // Cut short.
        let (dir, path) = write("cut", &good[..good.len() / 2]);
        assert!(SevenZ::open(&path).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
        // A flipped byte in the packed data: opens (the header is intact) but a read says so.
        let mut bad = good.clone();
        bad[40] ^= 0x55;
        let (dir, path) = write("flip", &bad);
        let z = SevenZ::open(&path).unwrap();
        let e = z.read("a").unwrap().expect_err("a damaged block is not read");
        assert!(e.contains("t.7z") && e.contains("damaged"), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
        // Stored (uncompressed) data with a flipped byte: the CRC catches it, and the message says so.
        let mut w = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
        w.set_content_methods(vec![sevenz_rust2::EncoderMethod::COPY.into()]);
        w.push_archive_entry(ArchiveEntry::new_file("a"), Some(Cursor::new(a.clone()))).unwrap();
        let mut stored = w.finish().unwrap().into_inner();
        stored[100] ^= 0x55;
        let (dir, path) = write("flipcopy", &stored);
        let e = SevenZ::open(&path).unwrap().read("a").unwrap().expect_err("a damaged chip is not read");
        assert!(e.ends_with("damaged (checksum mismatch)"), "{e}");
        assert!(e.contains("t.7z"), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_cache_keeps_to_its_budget_and_drops_the_least_recently_used() {
        let kept = |n: usize, block: usize| Kept {
            path: format!("/x/{n}.7z").into(),
            stamp: String::new(),
            block,
            bytes: 100,
            files: vec![(0, vec![n as u8; 100])],
        };
        let mut c = BlockCache::new(350);
        for n in 0..20 {
            c.put(kept(n, 0));
            assert!(c.total() <= 350);
        }
        assert_eq!(c.items.len(), 3, "only the last three of twenty archives' blocks");
        // A read refreshes: touching the oldest kept one saves it from the next eviction.
        let oldest = c.items[0].path.clone();
        assert!(c.get(&oldest, "", 0, 0).is_some());
        c.put(kept(99, 0));
        assert!(c.get(&oldest, "", 0, 0).is_some());
        assert_eq!(c.items.len(), 3);
        c.put(Kept { bytes: 351, ..kept(98, 0) });
        assert_eq!(c.items.len(), 3, "a block over the budget is not kept");
    }

    #[test]
    fn many_archives_keep_the_cache_bounded_and_a_load_clears_its_own() {
        let dir = std::env::temp_dir().join(format!("remodel-7z-many-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..12u32 {
            let m = body(i + 3, 50_000);
            std::fs::write(dir.join(format!("{i}.7z")), sevenz_of(&[("a", &m), ("b", &m)], true)).unwrap();
        }
        for i in 0..12 {
            let z = SevenZ::open(&dir.join(format!("{i}.7z"))).unwrap();
            z.read("a").unwrap().unwrap();
            assert!(cache().total() <= BUDGET);
        }
        assert!(cache().items.iter().any(|k| k.path.starts_with(&dir)));
        clear_cache_under(&dir);
        assert!(!cache().items.iter().any(|k| k.path.starts_with(&dir)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Several solid blocks in one archive (7-Zip's `-ms=e` or a size-limited solid block).
    fn multi_block(blocks: &[Vec<(&str, Vec<u8>)>]) -> Vec<u8> {
        let mut w = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
        for b in blocks {
            let entries = b.iter().map(|(n, _)| ArchiveEntry::new_file(n)).collect();
            let readers = b.iter().map(|(_, d)| SourceReader::new(Cursor::new(d.clone()))).collect();
            w.push_archive_entries(entries, readers).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn chips_in_alternating_blocks_decode_each_block_once() {
        let blocks: Vec<Vec<(&str, Vec<u8>)>> = vec![
            vec![("a0", body(3, 30_000)), ("a1", body(5, 30_000))],
            vec![("b0", body(7, 30_000)), ("b1", body(9, 30_000))],
            vec![("c0", body(11, 30_000)), ("c1", body(13, 30_000))],
        ];
        let (dir, path) = write("multi", &multi_block(&blocks));
        let z = SevenZ::open(&path).unwrap();
        for n in ["a0", "b0", "c0", "a1", "b1", "c1", "c0", "a0"] {
            let want = blocks.iter().flatten().find(|(m, _)| *m == n).unwrap();
            assert_eq!(z.read(n).unwrap().unwrap(), want.1);
        }
        assert_eq!(decodes_of(&path), 3);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_empty_member_inside_a_solid_block_reads_as_empty() {
        let a = body(3, 1000);
        let b = body(5, 1000);
        let members: [(&str, &[u8]); 3] = [("a", &a), ("empty", &[]), ("b", &b)];
        let (dir, path) = write("emptysolid", &sevenz_of(&members, true));
        let z = SevenZ::open(&path).unwrap();
        assert!(z.read("empty").unwrap().unwrap().is_empty());
        assert_eq!(z.read("b").unwrap().unwrap(), b);
        assert_eq!(z.read("a").unwrap().unwrap(), a);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The bytes the fixtures in `testdata/` were made from (synthetic, x86-like: a call opcode every 16 bytes).
    fn fixture_body(n: usize) -> Vec<u8> {
        let mut v: Vec<u8> = (0..n).map(|i| ((i * i * 7 + i / 3) & 255) as u8).collect();
        for i in (0..n.saturating_sub(5)).step_by(16) {
            v[i] = 0xE8;
        }
        v
    }

    /// Archives made by 7-Zip itself (26.03, from synthetic bytes) with each method: read and CRC-checked.
    #[test]
    fn archives_made_by_7_zip_with_each_method_are_read() {
        let (x, y) = (fixture_body(6000), fixture_body(3000));
        let files: [(&str, &[u8]); 7] = [
            ("lzma", &include_bytes!("../testdata/lzma.7z")[..]),
            ("ppmd", &include_bytes!("../testdata/ppmd.7z")[..]),
            ("bcj2", &include_bytes!("../testdata/bcj2.7z")[..]),
            ("bcj", &include_bytes!("../testdata/bcj.7z")[..]),
            ("bzip2", &include_bytes!("../testdata/bzip2.7z")[..]),
            ("deflate", &include_bytes!("../testdata/deflate.7z")[..]),
            ("delta", &include_bytes!("../testdata/delta.7z")[..]),
        ];
        for (name, bytes) in files {
            let (dir, path) = write(&format!("fx-{name}"), bytes);
            let z = SevenZ::open(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(z.read("x.bin").unwrap().unwrap_or_else(|e| panic!("{name}: {e}")), x, "{name}");
            assert_eq!(z.read("y.bin").unwrap().unwrap_or_else(|e| panic!("{name}: {e}")), y, "{name}");
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[test]
    fn an_encrypted_archive_says_so() {
        let (dir, path) = write("fx-enc", include_bytes!("../testdata/encrypted.7z"));
        let msg = match SevenZ::open(&path) {
            Err(e) => e,
            Ok(z) => z.read("x.bin").unwrap().unwrap_err(),
        };
        assert!(msg.contains("encrypted"), "{msg}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
