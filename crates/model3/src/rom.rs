//! Reading a Model 3 set from its archive (a zip or a 7z), by socket.
//!
//! A chip's file name ends in the board socket it sits in (`.17`, or
//! `.17a` for a revised chip), and that is what the loader goes by. Each
//! set's chips are listed (names, sizes and CRC-32s,
//! `romset::games::model3::files`), and [`Set::open`] finds those in the
//! set's zip and its parents' first, by CRC (then in the zips of the other
//! sets of its title, for other dumps that keep a version's chips
//! under another name: `family`), so the loader sees only them;
//! a set without a list is read from every chip in its zips, and one with
//! two chips for a socket there (two program versions in one archive) is
//! refused.
//!
//! The chips sit in fours on a 64-bit data bus (`interleave`): the program
//! in sockets 17 to 20, and up to four groups of data ROMs in sockets 1 to
//! 16 (docs/hw/model3.md).

use romset::archive::Archive;
use romset::games::model3::Chip as ListedChip;
use romset::zip::{Member, Zip};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The sockets of the PowerPC program, least significant 16 bits first.
pub const PROGRAM_SOCKETS: [u32; 4] = [17, 18, 19, 20];

/// The sockets of the data ROM's four groups, each least significant 16
/// bits first; the groups follow one another in the data ROM's space.
pub const DATA_SOCKETS: [[u32; 4]; 4] = [[1, 2, 3, 4], [5, 6, 7, 8], [9, 10, 11, 12], [13, 14, 15, 16]];
/// The sockets of the model ROM, which the 3D hardware reads and the
/// processor cannot: eight pairs, each the low 16 bits of a word and then
/// the high (`model_words`).
pub const MODEL_SOCKETS: [u32; 16] = [26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41];
/// A data ROM chip, and a group of four as the CPU reads it.
pub const DATA_CHIP: usize = 4 << 20;
pub const DATA_GROUP: usize = 4 * DATA_CHIP;
/// `daytona2` has chips twice the size in its first eight sockets: a
/// group of those is twice a group, and the groups are then that far
/// apart (`Roms::data_stride`).
pub const DATA_CHIP_BIG: usize = 2 * DATA_CHIP;
/// `harley` has chips half the size in its last four sockets: a group
/// of 8 MB, which the model shows twice in the group's 16 MB (the
/// game asks for the second: bank 7).
pub const DATA_CHIP_SMALL: usize = DATA_CHIP / 2;
/// The sizes a data chip can be, the usual one first.
pub const DATA_CHIPS: [usize; 3] = [DATA_CHIP, DATA_CHIP_BIG, DATA_CHIP_SMALL];

/// The most a program can be: the window it shares with the data ROM.
pub const MAX_PROGRAM: usize = 8 << 20;

/// One chip as dumped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chip {
    pub name: String,
    pub data: Vec<u8>,
}

/// A set's zip (and the zips of the sets it borrows chips from).
pub struct Set {
    pub name: String,
    zips: Vec<(String, Archive)>,
    /// Whether the first of `zips` is the set's own (a merged set's chips
    /// can all be in a parent's zip, with none of its own).
    own: bool,
    /// The chips the set's list names ([`romset::games::model3::files`]),
    /// where [`Set::open`] found them; None for a set without a list,
    /// whose chips are looked for by socket in every zip.
    picked: Option<Vec<Listed>>,
    /// Chips the check found that are not the listed dump, used anyway.
    pub warnings: Vec<String>,
    /// The chips read for the machine, as (zip, member) (`make m3-manifest`).
    used: Mutex<Vec<(usize, String)>>,
}

/// A chip as the loader looks for it: the zip and member it is read from,
/// the name it goes by (whose extension is its socket) and the set that
/// name is of (`PLACED`).
#[derive(Clone, Debug)]
struct Listed {
    zip: usize,
    member: String,
    name: String,
    set: String,
    size: u64,
}

/// The socket a chip's name gives: the digits its extension starts with
/// (`epr-19227a.17` and `epr-20092a.17a` are both socket 17).
pub fn socket(name: &str) -> Option<u32> {
    let ext = name.rsplit_once('.')?.1;
    let digits: String = ext.chars().take_while(char::is_ascii_digit).collect();
    let rest = &ext[digits.len()..];
    if digits.is_empty() || rest.len() > 1 || !rest.chars().all(|c| c.is_ascii_lowercase()) {
        return None;
    }
    digits.parse().ok()
}

/// Chips whose file names do not end in their sockets, by set: the four
/// of `dirtdvlsa` have no socket at all (their numbers run on as its
/// fellows' do, `epr-21062a.17` to `epr-21065a.20`), `ecap`'s are
/// `qq.ic13` to `qq.ic20`, and `fvipers2`'s four sample chips have no
/// socket either (`mpr-20576` to `mpr-20579`, after its data chips
/// `mpr-20575.16`: 22 to 25 in the order of their numbers, as most sets'
/// with four, and a sample runs on from the end of `mpr-20576` into
/// `mpr-20578`, the next in its bank; docs/games/fvipers2.md, "Sound").
/// `ecap`'s `qq.ic21` is
/// not placed: it is no 68000 program (no vectors at its start), and the
/// sound program is `eca`'s (docs/games/eca.md).
const PLACED: [(&str, &str, u32); 16] = [
    ("dirtdvlsa", "epr-21058a", 17),
    ("dirtdvlsa", "epr-21059a", 18),
    ("dirtdvlsa", "epr-21060a", 19),
    ("dirtdvlsa", "epr-21061a", 20),
    ("ecap", "qq.ic13", 13),
    ("ecap", "qq.ic14", 14),
    ("ecap", "qq.ic15", 15),
    ("ecap", "qq.ic16", 16),
    ("ecap", "qq.ic17", 17),
    ("ecap", "qq.ic18", 18),
    ("ecap", "qq.ic19", 19),
    ("ecap", "qq.ic20", 20),
    ("fvipers2", "mpr-20576", 22),
    ("fvipers2", "mpr-20577", 23),
    ("fvipers2", "mpr-20578", 24),
    ("fvipers2", "mpr-20579", 25),
];

/// The socket of chip `name` in the zip of `set`.
fn socket_in(set: &str, name: &str) -> Option<u32> {
    socket(name).or_else(|| PLACED.iter().find(|p| (p.0, p.1) == (set, name)).map(|p| p.2))
}

/// Which of two chips for one socket a set has, where its zip or its
/// parent's holds two: `eca.zip` has two programs, its own and the one
/// whose first and last chips are `ecau`'s. `ecaj` has a first and a last
/// of its own and shares the middle two with `ecau`.
const CHOSEN: [(&str, &[&str]); 3] = [
    ("eca", &["epr-22903.17", "epr-22904.18", "epr-22905.19", "epr-22906.20"]),
    ("ecau", &["epr-22896.18", "epr-22897.19"]),
    ("ecaj", &["epr-22896.18", "epr-22897.19"]),
];

/// The folders a Model 3 set's archive is looked for in: the ROM folder, as a Model 2
/// set's is, and its `model3` folder. That second folder is the only difference from a
/// Model 2 set's search, and it stays: Model 3 sets were kept apart in `rom/model3/` from
/// the start (the two boards' sets share names with nothing, but a mixed folder of some
/// seventy archives was hard to keep), and existing setups rely on it.
fn folders(dir: &Path) -> [PathBuf; 2] {
    [dir.to_path_buf(), dir.join("model3")]
}

/// Where `set`'s archive is: `<set>.zip` or `<set>.7z` as a Model 2 set's is found
/// ([`romset::archive::find`]), in `dir` or its `model3` folder.
pub fn find(dir: &Path, set: &str) -> Option<PathBuf> {
    folders(dir).iter().find_map(|d| romset::archive::find(d, set))
}

/// The message for a set whose archive is in neither place [`find`] looks.
fn nowhere(dir: &Path, set: &str) -> String {
    let [a, b] = folders(dir);
    let exts: Vec<String> = romset::archive::EXTENSIONS.iter().map(|x| format!("{set}.{x}")).collect();
    format!("no {} in {} or {}", exts.join(" or "), a.display(), b.display())
}

/// The file name of a set's archive, for messages (`vf3a.zip`, `vf3a.7z`).
fn file_of(set: &str, archive: &Archive) -> String {
    archive.path().and_then(|p| p.file_name()).map_or(format!("{set}.zip"), |n| n.to_string_lossy().into_owned())
}

/// A file name without its folder, as a chip's name is compared.
fn bare(name: &str) -> String {
    name.rsplit('/').next().unwrap_or(name).to_ascii_lowercase()
}

/// Find each of `files` (set `set`'s list) in `zips`: by its size and the
/// CRC-32 its zip records, in the zip of the set it is listed from first
/// and then in any of the others, whatever it is called there (a merged
/// zip holds its clones' chips, a split set's are in its own and its
/// parents', a non-merged set has them all). A chip of the listed name
/// and size but another CRC is used, with a warning (as a Model 2 chip
/// with another SHA-1 is); one of another size is an error, as is a chip
/// found nowhere, which names the zip to add when that zip is not there
/// (`absent`). The chips found, and the warnings.
fn check(
    dir: &Path,
    set: &str,
    zips: &[(String, Archive)],
    absent: &[&str],
    files: &[ListedChip],
) -> Result<(Vec<Listed>, Vec<String>), String> {
    let lists: Vec<Vec<Member>> = zips.iter().map(|(_, z)| z.members()).collect();
    let (mut picked, mut warnings, mut wrong, mut missing) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for c in files {
        let name = c.name.to_ascii_lowercase();
        let mut order: Vec<usize> = (0..zips.len()).collect();
        order.sort_by_key(|&k| zips[k].0 != c.from);
        let take = |k: usize, m: &Member| Listed {
            zip: k,
            member: m.name.clone(),
            name: c.name.to_string(),
            set: c.from.to_string(),
            size: m.size,
        };
        let by_crc = order.iter().find_map(|&k| {
            let same = lists[k].iter().filter(|m| m.crc == c.crc && m.size == u64::from(c.size));
            same.min_by_key(|m| bare(&m.name) != name).map(|m| (k, m))
        });
        if let Some((k, m)) = by_crc {
            if let Some(why) = romset::games::model3::suspect(set, c.name) {
                warnings.push(format!(
                    "{set}: {}'s {} (crc32 {:08x}) is the listed dump, but that is thought a bad one: {why}",
                    file_of(&zips[k].0, &zips[k].1),
                    m.name,
                    m.crc
                ));
            }
            picked.push(take(k, m));
            continue;
        }
        let by_name = order.iter().find_map(|&k| lists[k].iter().find(|m| bare(&m.name) == name).map(|m| (k, m)));
        match by_name {
            Some((k, m)) if m.size != u64::from(c.size) => wrong.push(format!(
                "{}'s {} is {:#x} bytes, where chip {} is {:#x} (crc32 {:08x})",
                file_of(&zips[k].0, &zips[k].1),
                m.name,
                m.size,
                c.name,
                c.size,
                c.crc
            )),
            Some((k, m)) => {
                // A known other dump of the chip says why it is not the
                // listed one (`romset::games::model3::OTHER_DUMPS`).
                let known = romset::games::model3::other_dump(set, c.name, m.crc)
                    .map_or(String::new(), |(_, why)| format!(", a known other dump: {why}"));
                warnings.push(format!(
                    "{set}: {}'s {} has crc32 {:08x}, not the listed {:08x}, and no zip of the set has that{known}; using it anyway",
                    file_of(&zips[k].0, &zips[k].1), m.name, m.crc, c.crc
                ));
                picked.push(take(k, m));
            }
            None => missing.push(c),
        }
    }
    let mut problems = Vec::new();
    let gone: Vec<&str> = absent.iter().copied().filter(|z| missing.iter().any(|c| c.from == *z)).collect();
    for z in &gone {
        let n = missing.iter().filter(|c| c.from == *z).count();
        let are = if n == 1 { "is" } else { "are" };
        problems.push(if *z == set {
            format!("{} ({n} of its chips {are} in no other zip)", nowhere(dir, z))
        } else {
            format!("{n} of its chips {are} {z}'s, and there is {}: add {z}.zip", nowhere(dir, z))
        });
    }
    let rest: Vec<&&ListedChip> = missing.iter().filter(|c| !gone.contains(&c.from)).collect();
    if !rest.is_empty() {
        let shown: Vec<String> =
            rest.iter().take(4).map(|c| format!("{} ({:#x} bytes, crc32 {:08x})", c.name, c.size, c.crc)).collect();
        let more = if rest.len() > 4 { format!(" and {} more", rest.len() - 4) } else { String::new() };
        let looked: Vec<String> = zips.iter().map(|(z, a)| file_of(z, a)).collect();
        let chips = if rest.len() == 1 { "chip" } else { "chips" };
        problems.push(format!("{} {chips} in none of {}: {}{more}", rest.len(), looked.join(", "), shown.join(", ")));
    }
    problems.extend(wrong);
    if problems.is_empty() {
        Ok((picked, warnings))
    } else {
        Err(format!("{set}: {}", problems.join("; ")))
    }
}

/// The zips in `dir` of the other sets of `set`'s title (the title and
/// its versions, `romset::games::model3::SETS`) that are not among
/// `opened`, in the table's order ([`Set::open_with`]'s second look).
fn family(dir: &Path, set: &str, opened: &[(String, Archive)]) -> Result<Vec<(String, Archive)>, String> {
    let Some(title) = romset::games::model3::title_of(set) else { return Ok(Vec::new()) };
    let mut more = Vec::new();
    for e in romset::games::model3::SETS.iter().filter(|e| e.parent.unwrap_or(e.id) == title) {
        if opened.iter().any(|z| z.0 == e.id) {
            continue;
        }
        if let Some(path) = find(dir, e.id) {
            more.push((e.id.to_string(), Archive::open(&path)?));
        }
    }
    Ok(more)
}

impl Set {
    /// Open `set`'s zip under `dir`, and those of `parents` (the sets it
    /// borrows the chips it lacks from, nearest first) and of any other
    /// set its list ([`romset::games::model3::files`]) has chips from,
    /// and check them against the list (`check`): an error if a chip is
    /// missing or of the wrong size, a warning on stderr if one has
    /// another CRC. A set without a list is opened unchecked.
    pub fn open(dir: &Path, set: &str, parents: &[String]) -> Result<Set, String> {
        let s = Set::open_with(dir, set, parents, romset::games::model3::files(set))?;
        for w in &s.warnings {
            eprintln!("warning: {w}");
        }
        Ok(s)
    }

    /// [`Set::open`] against the list `files`, or unchecked with None:
    /// every chip of the zips, found by socket (`make m3-manifest`).
    pub fn open_with(dir: &Path, set: &str, parents: &[String], files: Option<&[ListedChip]>) -> Result<Set, String> {
        let mut names: Vec<&str> = std::iter::once(set).chain(parents.iter().map(String::as_str)).collect();
        for c in files.into_iter().flatten() {
            if !names.contains(&c.from) {
                names.push(c.from);
            }
        }
        let (mut zips, mut absent) = (Vec::new(), Vec::new());
        for name in names {
            match find(dir, name) {
                Some(path) => zips.push((name.to_string(), Archive::open(&path)?)),
                None => absent.push(name),
            }
        }
        let Some(files) = files else {
            return match absent.first() {
                Some(name) => Err(nowhere(dir, name)),
                None => Ok(Set::from_archives(set, zips)),
            };
        };
        let (picked, warnings) = match check(dir, set, &zips, &absent, files) {
            Ok(found) => found,
            Err(first) => {
                // Other dumps of the sets keep a version's chips
                // under another of its title's names: a merged zip holds
                // its clones' programs, and a zip can be named for the
                // version it holds (one `scud.zip` holds `scuda`'s
                // program; one `vf3.zip` holds `vf3d`'s, one `harley.zip`
                // `harleyb`'s). A chip is found by its CRC and size, so
                // a chip in any zip of the title is the listed dump: when
                // the set's own zips and its borrows' lack some, the other
                // zips of its title are looked in too, after them (so the
                // chips already found stay where they were). The error is
                // then the second check's: what is in none of them.
                let more = family(dir, set, &zips)?;
                if more.is_empty() {
                    return Err(first);
                }
                zips.extend(more);
                check(dir, set, &zips, &absent, files)?
            }
        };
        let own = zips.first().is_some_and(|z| z.0 == set);
        Ok(Set { name: set.to_string(), zips, own, picked: Some(picked), warnings, used: Default::default() })
    }

    /// A set from zips in memory (tests).
    pub fn from_zips(name: &str, zips: Vec<(String, Zip)>) -> Set {
        Set::from_archives(name, zips.into_iter().map(|(n, z)| (n, Archive::Zip(z))).collect())
    }

    /// A set from its archives, unchecked.
    fn from_archives(name: &str, zips: Vec<(String, Archive)>) -> Set {
        Set { name: name.to_string(), zips, own: true, picked: None, warnings: Vec::new(), used: Default::default() }
    }

    /// Every chip the set's own zip lists: socket, name and size, by socket.
    pub fn chips(&self) -> Vec<(u32, String, u64)> {
        let Some((set, zip)) = self.zips.first().filter(|_| self.own) else { return Vec::new() };
        let mut v: Vec<_> =
            zip.members().into_iter().filter_map(|m| socket_in(set, &m.name).map(|s| (s, m.name, m.size))).collect();
        v.sort();
        v
    }

    /// The chips the loader may take, in the order to look: the listed
    /// ones where the check found them, else each zip's, nearest first.
    fn groups(&self) -> Vec<Vec<Listed>> {
        if let Some(picked) = &self.picked {
            return vec![picked.clone()];
        }
        let each = |(k, (set, zip)): (usize, &(String, Archive))| {
            let listed =
                |m: Member| Listed { zip: k, member: m.name.clone(), name: m.name, set: set.clone(), size: m.size };
            zip.members().into_iter().map(listed).collect()
        };
        self.zips.iter().enumerate().map(each).collect()
    }

    fn read(&self, m: &Listed) -> Result<Vec<u8>, String> {
        let (set, zip) = &self.zips[m.zip];
        zip.read(&m.member).ok_or_else(|| format!("{set}: {} is gone", m.member))?
    }

    /// `m`, read for the machine.
    fn take(&self, m: &Listed) -> Result<Chip, String> {
        let data = self.read(m)?;
        self.used.lock().unwrap_or_else(|e| e.into_inner()).push((m.zip, m.member.clone()));
        Ok(Chip { name: m.name.clone(), data })
    }

    /// The chips read so far (as [`Roms::load`], [`sound`] and [`music`]
    /// take them): the set whose zip each is in and its member there, by
    /// zip and then socket (`make m3-manifest` lists them).
    pub fn used(&self) -> Vec<(String, Member)> {
        let mut used = self.used.lock().unwrap_or_else(|e| e.into_inner()).clone();
        used.sort();
        used.dedup();
        let mut out: Vec<(usize, Option<u32>, String, Member)> = used
            .into_iter()
            .filter_map(|(k, name)| {
                let (set, zip) = &self.zips[k];
                Some((k, socket_in(set, &name), set.clone(), zip.member(&name)?))
            })
            .collect();
        out.sort_by(|a, b| (a.0, a.1, &a.3.name).cmp(&(b.0, b.1, &b.3.name)));
        out.into_iter().map(|(_, _, set, m)| (set, m)).collect()
    }

    /// The chips read so far, as a report gives a set's chips (the Model 2
    /// player's `RomSet::sources_text`, in its layout): a line naming the
    /// set, a summary, then each chip's name, SHA-1 (read again from its
    /// zip), CRC-32, how it checks against the set's list and where it is
    /// (`zip:member`). The Model 3 lists ([`romset::games::model3::files`])
    /// have each chip's CRC-32 and size, of the dumps the sets were made
    /// from, so a chip is "the listed dump" or not; no SHA-1 to check.
    pub fn sources_text(&self, title: &str, borrows: &[String]) -> String {
        let mut s = format!("{} ({title})", self.name);
        if !borrows.is_empty() {
            s.push_str(&format!(", borrowing from {}", borrows.join(", ")));
        }
        s.push('\n');
        let files = romset::games::model3::files(&self.name);
        let zips: std::collections::BTreeMap<&str, &Archive> = self.zips.iter().map(|(n, z)| (n.as_str(), z)).collect();
        let used = self.used();
        let (mut lines, mut odd, mut unchecked, mut moved) = (Vec::new(), 0, 0, 0);
        for (set, m) in &used {
            let zip = zips[set.as_str()];
            let sha1 = zip.read(&m.name).and_then(Result::ok).map_or("?".repeat(40), |d| romset::sha1_hex(&d));
            let name = bare(&m.name);
            let listed = files.map(|f| {
                let same = |c: &&ListedChip| c.crc == m.crc && u64::from(c.size) == m.size;
                match f.iter().find(same) {
                    Some(c) if c.name.eq_ignore_ascii_case(&name) => "the listed dump".to_string(),
                    Some(c) => {
                        moved += 1;
                        format!("the listed dump of {}, found by content", c.name)
                    }
                    None => {
                        odd += 1;
                        match f.iter().find(|c| c.name.eq_ignore_ascii_case(&name)) {
                            Some(c) => format!("NOT the listed dump (expected crc32 {:08x})", c.crc),
                            None => "NOT a listed chip".to_string(),
                        }
                    }
                }
            });
            let how = listed.unwrap_or_else(|| {
                unchecked += 1;
                "no list to check".to_string()
            });
            let at = zip.path().map_or_else(|| file_of(set, zip), |p| p.display().to_string());
            lines.push((m.name.clone(), sha1, m.crc, how, format!("{at}:{}", m.name)));
        }
        let n = used.len();
        let mut parts = vec![format!("{n} chips")];
        if odd == 0 && unchecked == 0 {
            parts.push("all the listed dumps (checked by crc32 and size)".into());
        } else {
            parts.push(format!("{} the listed dumps", n - odd - unchecked));
        }
        if odd > 0 {
            parts.push(format!("{odd} NOT the listed dump"));
        }
        if unchecked > 0 {
            parts.push(format!("{unchecked} unchecked (the set has no list)"));
        }
        if moved > 0 {
            parts.push(format!("{moved} found by content under another name"));
        }
        let mut from: Vec<String> = used.iter().map(|(set, _)| file_of(set, zips[set.as_str()])).collect();
        from.dedup();
        s.push_str(&format!("  {}; from {}\n", parts.join(", "), from.join(", ")));
        let w = lines.iter().map(|l| l.0.len()).max().unwrap_or(0);
        for (name, sha1, crc, how, at) in lines {
            s.push_str(&format!("  {name:<w$}  sha1 {sha1} crc32 {crc:08x}  {how}  {at}\n"));
        }
        s
    }

    /// The chip in socket `socket_no` of `size` bytes (any size if None):
    /// the set's own, else the nearest parent's; None if no zip has one.
    /// A zip that holds its parent's chips beside its own (`srally2p`)
    /// has two for a socket: the one a parent's zip also has, by name,
    /// is the parent's. A chip of MPEG music is never meant where there
    /// is another (`music` asks for those). An error if that leaves two.
    /// A set with a list has only its listed chips to choose from.
    pub fn find_chip(&self, socket_no: u32, size: Option<u64>) -> Result<Option<Chip>, String> {
        let groups = self.groups();
        for (k, group) in groups.iter().enumerate() {
            let mut found: Vec<&Listed> = group
                .iter()
                .filter(|m| socket_in(&m.set, &m.name) == Some(socket_no) && size.is_none_or(|s| s == m.size))
                .collect();
            if found.len() > 1 {
                let later = || groups[k + 1..].iter().flatten();
                found.retain(|m| !later().any(|p| p.name == m.name && p.size == m.size));
            }
            if let (2.., Some((_, names))) = (found.len(), CHOSEN.iter().find(|c| c.0 == self.name)) {
                found.retain(|m| names.contains(&m.name.as_str()));
            }
            if found.len() > 1 {
                // `swtrilgy`'s music board numbers its sockets as the main
                // and the sound board do.
                found.retain(|m| !self.read(m).is_ok_and(|d| holds_mpeg(&d)));
            }
            match found.as_slice() {
                [] => continue,
                [m] => return self.take(m).map(Some),
                many => {
                    let names: Vec<&str> = many.iter().map(|m| m.name.as_str()).collect();
                    return Err(format!(
                        "{}: socket {socket_no} has {} chips ({}); name the set whose chips some of them are after it, or list the set's chips (`make m3-manifest`)",
                        self.zips[many[0].zip].0,
                        many.len(),
                        names.join(", ")
                    ));
                }
            }
        }
        Ok(None)
    }

    /// The chip of `size` bytes whose name ends in `ending`: the set's
    /// own, else the nearest parent's.
    fn chip_ending(&self, ending: &str, size: u64) -> Result<Option<Chip>, String> {
        for group in self.groups() {
            if let Some(m) = group.iter().find(|m| m.size == size && m.name.ends_with(ending)) {
                return self.take(m).map(Some);
            }
        }
        Ok(None)
    }

    /// The chip in socket `socket_no` that holds MPEG music: the set's
    /// own, else the nearest parent's.
    fn mpeg_chip(&self, socket_no: u32) -> Result<Option<Chip>, String> {
        for group in self.groups() {
            for m in group.iter().filter(|m| socket(&m.name) == Some(socket_no)) {
                if holds_mpeg(&self.read(m)?) {
                    return self.take(m).map(Some);
                }
            }
        }
        Ok(None)
    }

    /// As [`Set::find_chip`], an error if there is none.
    pub fn chip(&self, socket_no: u32, size: Option<u64>) -> Result<Chip, String> {
        self.find_chip(socket_no, size)?.ok_or_else(|| format!("{}: no chip for socket {socket_no}", self.name))
    }

    /// The four program chips, in `PROGRAM_SOCKETS` order, all one size.
    pub fn program_chips(&self) -> Result<[Chip; 4], String> {
        let mut chips = Vec::new();
        for s in PROGRAM_SOCKETS {
            chips.push(self.chip(s, None)?);
        }
        let size = chips[0].data.len();
        if size == 0 || !size.is_power_of_two() || chips.iter().any(|c| c.data.len() != size) {
            let sizes: BTreeMap<&str, usize> = chips.iter().map(|c| (c.name.as_str(), c.data.len())).collect();
            return Err(format!("{}: the program chips are not one power-of-two size: {sizes:?}", self.name));
        }
        Ok(chips.try_into().expect("four sockets"))
    }
}

/// Whether a chip holds MPEG-1 Layer II music, by the data alone:
/// somewhere in it sixteen frame headers follow each other, each where
/// the one before says its frame ends. Of the 1,108 different chips of
/// the sets in `rom/model3/` only the music boards' twenty do.
pub fn holds_mpeg(data: &[u8]) -> bool {
    let next = |at: usize| Some(at + mpeg::Header::parse(data.get(at..)?)?.frame_len());
    (0..data.len().saturating_sub(3)).any(|at| data[at] == 0xff && (0..16).try_fold(at, |at, _| next(at)).is_some())
}

/// Four chips as the CPU reads them. They are 16 bits wide and side by
/// side on the 64-bit data bus: the last of `chips` (socket 20 of the
/// program's, socket 4 of the first data group's) holds the most
/// significant 16 bits of each 64-bit word and the first the least, and a
/// dump keeps a chip's 16-bit word low byte first (docs/hw/model3.md).
pub fn interleave(chips: &[Chip; 4]) -> Vec<u8> {
    let words = chips[0].data.len() / 2;
    let mut image = Vec::with_capacity(words * 8);
    for w in 0..words {
        for chip in chips.iter().rev() {
            image.push(chip.data[2 * w + 1]);
            image.push(chip.data[2 * w]);
        }
    }
    image
}

/// The model ROM's sixteen chips as its 32-bit words in address order.
/// A pair of chips makes words, low 16 bits in the first chip, and the
/// eight pairs take the words in turn: word `n` is word `n / 8` of pair
/// `n % 8`. Found from `vf3a`: every link to a model in its scene then
/// lands on a model (docs/hw/model3.md).
pub fn model_words(chips: &[Chip; 16]) -> Vec<u32> {
    let each = chips[0].data.len() / 2;
    let mut words = Vec::with_capacity(each * 8);
    for w in 0..each {
        for [low, high] in chips.as_chunks::<2>().0 {
            let half = |c: &Chip| u32::from(u16::from_le_bytes([c.data[2 * w], c.data[2 * w + 1]]));
            words.push(half(high) << 16 | half(low));
        }
    }
    words
}

/// A set's ROMs as the CPU reads them, and the model ROM. The chips'
/// bytes are shared: a clone is another machine's view of the same ROMs
/// (run-ahead's second machine, `runahead`), not a copy of them.
#[derive(Clone)]
pub struct Roms {
    /// The set's name (`scud`; empty for ROMs a test made): what the
    /// board's controls are read as, for the bezel surround (`signals`).
    pub set: String,
    /// The program: it ends at the top of the address space.
    pub program: Arc<Vec<u8>>,
    /// The data ROM's groups (`DATA_SOCKETS`), `DATA_GROUP` bytes each;
    /// None for a group the set has no chips for.
    pub data: [Option<Arc<Vec<u8>>>; 4],
    /// The model ROM's words (`model_words`); None for a set without
    /// sixteen chips of one size in its sockets.
    pub models: Option<Arc<Vec<u32>>>,
    /// The chips used, by socket.
    pub names: BTreeMap<u32, String>,
    /// The set's board gives each data group 32 MB whatever its chips
    /// (`WIDE_SETS`).
    pub wide: bool,
    /// The set's cabinet has a drive board that the model stands in for
    /// with a loopback (`LOOPBACK_SETS`, `inputs::Inputs::loopback`).
    pub loopback: bool,
    /// The set's lever pushes back, and its board has to answer
    /// (`LEVER_SETS`).
    pub lever: bool,
    /// The set checks an I/O board that answers what it is sent on
    /// the switch ports (`IO_LOOP_SETS`).
    pub io_loop: bool,
}

/// Sets with chips of the usual size on the board that has its data
/// groups 32 MB apart. A game knows its board from a table of its own
/// (`dayto2pe`'s is at `0x000E_9D20`, read at `0x3278`), which the
/// model has no way to find in a program, so the sets are named.
pub const WIDE_SETS: [&str; 1] = ["dayto2pe"];

/// Sets whose start-up checks an I/O board of their own, which gives
/// back on the switch ports a pattern made from the byte the game
/// sends (`inputs::Inputs::io_loop`). `bass` has no such check.
pub const IO_LOOP_SETS: [&str; 2] = ["getbass", "bassdx"];

/// Sets whose files name the program's two middle chips the wrong way
/// round. `skichamp`'s reset vector is code only with its `.19` before
/// its `.18` (`lis r13, 0x1f; addi r13, r13, -0x8000; lis r29, ...`),
/// which is also the order of the numbers on the chips.
pub const SWAPPED_SETS: [&str; 1] = ["skichamp"];

/// Sets that stop at a check of their drive board unless it answers: the
/// model has no drive board and answers for one (`inputs::Inputs::loopback`).
pub const LOOPBACK_SETS: [&str; 4] = ["eca", "ecau", "ecaj", "ecap"];

/// Sets that wait for the board of their feedback lever at start-up
/// (`inputs::Lever`). `swtrilgyp` waits too and then goes on without it.
pub const LEVER_SETS: [&str; 2] = ["swtrilgy", "swtrilgya"];

impl Roms {
    pub fn load(set: &Set) -> Result<Roms, String> {
        let mut program = set.program_chips()?;
        if SWAPPED_SETS.contains(&set.name.as_str()) {
            program.swap(1, 2);
        }
        let mut names: BTreeMap<u32, String> =
            PROGRAM_SOCKETS.iter().zip(&program).map(|(s, c)| (*s, c.name.clone())).collect();
        let mut data = [None, None, None, None];
        for (group, sockets) in DATA_SOCKETS.iter().enumerate() {
            let mut chips = Vec::new();
            for s in sockets {
                let mut chip = None;
                for size in DATA_CHIPS {
                    if chip.is_none() {
                        chip = set.find_chip(*s, Some(size as u64))?;
                    }
                }
                if let Some(c) = chip {
                    names.insert(*s, c.name.clone());
                    chips.push(c);
                }
            }
            match <[Chip; 4]>::try_from(chips) {
                Ok(four) if four.iter().all(|c| c.data.len() == four[0].data.len()) => {
                    data[group] = Some(Arc::new(interleave(&four)))
                }
                Ok(_) => {
                    return Err(format!("{}: sockets {}-{} hold chips of two sizes", set.name, sockets[0], sockets[3]))
                }
                Err(some) if some.is_empty() => {}
                Err(some) => {
                    return Err(format!(
                        "{}: sockets {}-{} hold {} of four chips ({} MB, or twice or half that)",
                        set.name,
                        sockets[0],
                        sockets[3],
                        some.len(),
                        DATA_CHIP >> 20
                    ))
                }
            }
        }
        let mut chips = Vec::new();
        for s in MODEL_SOCKETS {
            chips.extend(set.find_chip(s, None)?);
        }
        let models = match <[Chip; 16]>::try_from(chips) {
            Ok(all) if all.iter().all(|c| c.data.len() == all[0].data.len()) => {
                names.extend(MODEL_SOCKETS.iter().zip(&all).map(|(s, c)| (*s, c.name.clone())));
                Some(Arc::new(model_words(&all)))
            }
            _ => None,
        };
        let program = Arc::new(interleave(&program));
        if program.len() > MAX_PROGRAM {
            return Err(format!(
                "{}: a {} MB program is more than the {} MB below the top of memory it can sit in",
                set.name,
                program.len() >> 20,
                MAX_PROGRAM >> 20
            ));
        }
        let is_of = |sets: &[&str]| sets.contains(&set.name.as_str());
        let (wide, loopback, lever, io_loop) =
            (is_of(&WIDE_SETS), is_of(&LOOPBACK_SETS), is_of(&LEVER_SETS), is_of(&IO_LOOP_SETS));
        Ok(Roms { set: set.name.clone(), program, data, models, names, wide, loopback, lever, io_loop })
    }

    /// ROMs with this program and no data ROM (tests).
    /// How far apart the data ROM's groups are in its space: a group's
    /// size, or twice that for a set with any group of the bigger
    /// chips. `daytona2`'s bank routine (`0x3310`) makes its register's
    /// value as four times the group and the 8 MB piece of it, where
    /// the games with the smaller chips have twice the group: its
    /// board gives each group 32 MB.
    pub fn data_stride(&self) -> usize {
        let most = self.data.iter().flatten().map(|d| d.len()).max().unwrap_or(0);
        most.max(if self.wide { 2 * DATA_GROUP } else { DATA_GROUP })
    }

    /// The model ROM's words, if the set has them.
    pub fn models(&self) -> Option<&[u32]> {
        self.models.as_deref().map(Vec::as_slice)
    }

    pub fn program_only(program: Vec<u8>) -> Roms {
        Roms {
            set: String::new(),
            program: Arc::new(program),
            data: [None, None, None, None],
            models: None,
            names: BTreeMap::new(),
            wide: false,
            loopback: false,
            lever: false,
            io_loop: false,
        }
    }
}

/// The sound board's program (socket 21) and samples, as its 68000 reads
/// them: the files have each 16-bit word low byte first. The samples are
/// two banks of 8 MB, which the latch's bit 4 chooses between
/// (`sound::m3_board`): sockets 22 and 24 one after the other, then 23 and
/// 25 at `m3_board::BANK` on, each 4 MB in its place, what is between
/// chips `0xFF` and nothing after the last (docs/hw/model3.md, "The sound
/// board").
pub fn sound(set: &Set) -> Result<(Vec<u8>, Vec<u8>), String> {
    let swapped = |mut bytes: Vec<u8>| {
        for pair in bytes.as_chunks_mut::<2>().0 {
            pair.swap(0, 1);
        }
        bytes
    };
    let program = swapped(set.chip(21, None)?.data);
    let mut samples = Vec::new();
    for socket in [22, 24] {
        if let Some(chip) = set.find_chip(socket, None)? {
            samples.extend(swapped(chip.data));
        }
    }
    const HALF: usize = sound::m3_board::BANK as usize / 2;
    for (socket, at) in [(23, sound::m3_board::BANK as usize), (25, sound::m3_board::BANK as usize + HALF)] {
        if let Some(chip) = set.find_chip(socket, None)? {
            samples.resize(at, 0xff);
            samples.extend(swapped(chip.data));
        }
    }
    Ok((program, samples))
}

/// The size of a music board's program chip, and the sockets of its MPEG
/// chips, one after another in the decoder's space. `scud`'s board and
/// `srally2`'s share the numbers of the data ROM's sockets.
const MUSIC_PROGRAM: u64 = 128 << 10;
const MUSIC_SOCKETS: [u32; 4] = [57, 58, 59, 60];
/// `swtrilgy`'s, which share the numbers of the main program's chips and
/// the samples': told from those by what is in them (`holds_mpeg`).
const MUSIC_SHARED_SOCKETS: [u32; 4] = [18, 20, 22, 24];
/// The same on `daytona2`'s board, whose chips are named by `ic` numbers.
const MUSIC_IC_PROGRAM: &str = ".ic2";
const MUSIC_IC_SOCKETS: [&str; 4] = [".ic18", ".ic20", ".ic22", ".ic24"];

/// An MPEG music board's chips, as dumped.
#[derive(Debug, PartialEq, Eq)]
pub struct MusicChips {
    pub program: Vec<u8>,
    /// The MPEG chips, one after another.
    pub mpeg: Vec<u8>,
}

/// Whether `set` has a music board, by its zips' lists alone (no chip is
/// read): the program chip [`music`] looks for first.
pub fn has_music(set: &Set) -> bool {
    set.groups().iter().flatten().any(|m| {
        m.size == MUSIC_PROGRAM && (m.name.ends_with(MUSIC_IC_PROGRAM) || socket_in(&m.set, &m.name) == Some(2))
    })
}

/// The music board's chips, for a set that has one (docs/hw/model3.md,
/// "The music board").
pub fn music(set: &Set) -> Result<Option<MusicChips>, String> {
    let mut mpeg = Vec::new();
    if let Some(program) = set.chip_ending(MUSIC_IC_PROGRAM, MUSIC_PROGRAM)? {
        for ending in MUSIC_IC_SOCKETS {
            let size = DATA_CHIP as u64;
            mpeg.extend(set.chip_ending(ending, size)?.ok_or_else(|| format!("{}: no chip {ending}", set.name))?.data);
        }
        return Ok(Some(MusicChips { program: program.data, mpeg }));
    }
    let Some(program) = set.find_chip(2, Some(MUSIC_PROGRAM))? else { return Ok(None) };
    if set.find_chip(MUSIC_SOCKETS[0], None)?.is_some() {
        for socket in MUSIC_SOCKETS {
            mpeg.extend(set.chip(socket, None)?.data);
        }
    } else {
        for socket in MUSIC_SHARED_SOCKETS {
            let chip = set.mpeg_chip(socket)?;
            mpeg.extend(chip.ok_or_else(|| format!("{}: no chip of music for socket {socket}", set.name))?.data);
        }
    }
    Ok(Some(MusicChips { program: program.data, mpeg }))
}

#[cfg(test)]
#[path = "rom_check_tests.rs"]
mod check_tests;
