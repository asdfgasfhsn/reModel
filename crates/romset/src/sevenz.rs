//! Reading ROM sets from 7z archives (MAME and FBNeo users keep their sets
//! that way). The format and its codecs come from the `sevenz-rust2` crate
//! (pure Rust, Apache-2.0: LZMA, LZMA2, PPMd, BZip2, Deflate, the BCJ/BCJ2/delta
//! filters); this module is the part the rest of reModel sees: the member list
//! from the archive's header alone, and a member's bytes on request.
//!
//! A solid archive packs many members into one compressed block that can only
//! be decoded from its start. Loading a set reads every chip of it, so the
//! block is decoded once, all of its members kept, and the next read of that
//! block is served from memory. Only one block is kept at a time, and only if
//! its unpacked size is at most [`CACHE_MAX`]; a larger block is decoded again
//! for every member read (slow but bounded). The cache goes with the archive,
//! which a set load drops when it finishes.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use sevenz_rust2::{Archive, BlockDecoder, Password};

use crate::zip::Member;

/// The largest unpacked block kept in memory for later reads.
const CACHE_MAX: u64 = 512 << 20;
/// Dictionary/model memory one decoder may ask for, in KiB (7-Zip's own
/// presets stay far below it); an archive wanting more is refused.
const MEMORY_KB: usize = 1 << 20;

struct Entry {
    name: String,
    size: u64,
    crc: u32,
    /// Index into the archive's files.
    file: usize,
    /// The compressed block holding it (None: it has no data, an empty file).
    block: Option<usize>,
}

/// One decoded block: the contents of its members, by file index.
struct Decoded {
    block: usize,
    files: Vec<(usize, Vec<u8>)>,
}

pub struct SevenZ {
    path: PathBuf,
    stamp: String,
    archive: Archive,
    entries: Vec<Entry>,
    cache: Mutex<Option<Decoded>>,
    /// How many blocks were decoded (a test checks a solid block is decoded once).
    #[cfg(test)]
    decodes: std::sync::atomic::AtomicUsize,
}

impl SevenZ {
    /// Open the archive at `path`: only its header is read.
    pub fn open(path: &Path) -> Result<SevenZ, String> {
        let err = |e: String| format!("{}: {e}", path.display());
        let mut f = File::open(path).map_err(|e| err(e.to_string()))?;
        let meta = f.metadata().map_err(|e| err(e.to_string()))?;
        let mtime =
            meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
        let archive = Archive::read_with_memory_limit(&mut f, &Password::empty(), MEMORY_KB).map_err(|e| {
            err(format!("not a readable 7z archive (damaged, encrypted or an unsupported method): {e}"))
        })?;
        let mut entries = Vec::new();
        for (file, e) in archive.files.iter().enumerate() {
            if e.is_directory || e.is_anti_item {
                continue;
            }
            // A zip's `crc` is 0 for an empty member too; 7z lists no CRC for one.
            let crc = if e.has_crc { e.crc as u32 } else { 0 };
            let block = archive.stream_map.file_block_index.get(file).copied().flatten();
            entries.push(Entry { name: e.name.replace('\\', "/"), size: e.size, crc, file, block });
        }
        Ok(SevenZ {
            path: path.to_path_buf(),
            stamp: format!("{}:{mtime}", meta.len()),
            archive,
            entries,
            cache: Mutex::new(None),
            #[cfg(test)]
            decodes: Default::default(),
        })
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

    /// Decode `block`. Under [`CACHE_MAX`] every member of it is kept (and returned as `Decoded`);
    /// otherwise only `want`, the file index asked for.
    fn decode(&self, block: usize, want: usize) -> Result<Decoded, String> {
        #[cfg(test)]
        self.decodes.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let err = |e: String| format!("{}: {e}", self.path.display());
        let mut f = File::open(&self.path).map_err(|e| err(e.to_string()))?;
        let keep_all = self.archive.blocks[block].get_unpack_size() <= CACHE_MAX;
        let first = self.archive.stream_map.block_first_file_index[block];
        let pass = Password::empty();
        let dec = BlockDecoder::new_with_memory_limit(1, MEMORY_KB, block, &self.archive, &pass, &mut f);
        let mut files = Vec::new();
        let mut at = first;
        dec.for_each_entries(&mut |e, r| {
            let file = at;
            at += 1;
            if e.has_stream && (keep_all || file == want) {
                let mut buf = Vec::new();
                r.read_to_end(&mut buf)?;
                files.push((file, buf));
            }
            Ok(keep_all || file != want)
        })
        .map_err(|e| err(format!("damaged 7z archive: {e}")))?;
        Ok(Decoded { block, files })
    }

    /// A member's contents by name (case-insensitive; a name with a folder names that
    /// folder's member, a bare name ignores folders), checked against its CRC-32.
    pub fn read(&self, name: &str) -> Option<Result<Vec<u8>, String>> {
        let e = self.entry(name)?;
        let read = || -> Result<Vec<u8>, String> {
            let Some(block) = e.block else { return Ok(Vec::new()) };
            let find = |d: &Decoded| d.files.iter().find(|(f, _)| *f == e.file).map(|(_, b)| b.clone());
            let mut cache = self.cache.lock().unwrap_or_else(|p| p.into_inner());
            let hit = cache.as_ref().filter(|d| d.block == block).and_then(find);
            let out = match hit {
                Some(b) => b,
                None => {
                    // (A new block replaces the kept one: one block's worth of memory at most.)
                    *cache = None;
                    let d = self.decode(block, e.file)?;
                    let b = find(&d).ok_or_else(|| format!("{}: not found in its block", e.name))?;
                    if self.archive.blocks[block].get_unpack_size() <= CACHE_MAX {
                        *cache = Some(d);
                    }
                    b
                }
            };
            if out.len() as u64 != e.size || (e.crc != 0 && png::crc32(&out) != e.crc) {
                return Err(format!("{}: CRC or size mismatch", e.name));
            }
            Ok(out)
        };
        Some(read())
    }
}

impl Entry {
    fn member(&self) -> Member {
        Member { name: self.name.clone(), size: self.size, crc: self.crc }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use sevenz_rust2::{ArchiveEntry, ArchiveWriter, SourceReader};
    use std::io::Cursor;
    use std::sync::atomic::Ordering;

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
        assert_eq!(z.decodes.load(Ordering::Relaxed), 1);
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
        assert!(e.contains("t.7z") || e.contains("mismatch"), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
