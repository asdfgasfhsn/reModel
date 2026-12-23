//! Writing a settings file by changing only the lines that changed: comments,
//! keys this version does not know, the order, the line ends and what someone
//! wrote by hand while the player ran all stay.

use super::{key_class, lines, Layer, GLOBAL_KEYS};
use crate::joy::devices::{remove_whole, write_whole};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

/// What each file held of the keys the player keeps there, as last read or
/// written: what differs from it now is what the player changed.
#[derive(Clone, Debug, Default)]
pub struct Kept {
    held: RefCell<BTreeMap<PathBuf, Layer>>,
    /// Why the last save failed, until one works; whether it was told.
    failed: RefCell<Option<(String, bool)>>,
}

/// (Not a part of the settings' values.)
impl PartialEq for Kept {
    fn eq(&self, _: &Kept) -> bool {
        true
    }
}

impl Kept {
    pub fn read(&self, path: &Path, held: Layer) {
        self.held.borrow_mut().insert(path.to_path_buf(), held);
    }

    pub fn held(&self, path: &Path) -> Option<Layer> {
        self.held.borrow().get(path).cloned()
    }

    pub fn forget(&self, path: &Path) {
        self.held.borrow_mut().remove(path);
    }

    /// A save nobody waits for ended: a failure is told once ([`Kept::untold`]).
    pub fn ended(&self, r: Result<()>) {
        let mut f = self.failed.borrow_mut();
        match r {
            Ok(()) => *f = None,
            Err(e) => {
                let e = e.to_string();
                if f.as_ref().is_none_or(|f| f.0 != e) {
                    *f = Some((e, false));
                }
            }
        }
    }

    /// A failure not told yet.
    pub fn untold(&self) -> Option<String> {
        let mut f = self.failed.borrow_mut();
        let (why, told) = f.as_mut().filter(|f| !f.1)?;
        *told = true;
        Some(why.clone())
    }

    /// Bring the file from what it held to `now`; the keys `named` are set (or
    /// go) whatever it was thought to hold. `whole` is its text when there is
    /// no file; `ours` tells a line the player wrote for itself: a file left
    /// with nothing else becomes `empty`, or goes if that is None.
    pub fn write(
        &self,
        path: &Path,
        now: &Layer,
        named: &[&str],
        whole: &str,
        ours: impl Fn(&str) -> bool,
        empty: Option<&str>,
    ) -> Result<()> {
        // The old CRT strength goes with the first write: what it said is in
        // `shader` by now.
        let mut now = now.clone();
        now.remove(super::CRT_KEY);
        let now = &now;
        let disk = read(path)?;
        let text = match &disk {
            None => whole.to_string(),
            Some(t) => {
                let was = self.held(path).unwrap_or_default();
                let keys = was.keys().map(String::as_str).chain(named.iter().copied());
                let gone = keys.filter(|k| !now.contains_key(*k)).map(|k| (k, None));
                let new = now.iter().filter(|(k, v)| was.get(*k) != Some(v) || named.contains(&k.as_str()));
                edit(t, gone.chain(new.map(|(k, v)| (k.as_str(), Some(v.as_str())))))
            }
        };
        let text = text.as_str();
        let bare = |l: &str| l.trim_start_matches('\u{feff}').trim().is_empty() || ours(l);
        let text = if now.is_empty() && text.lines().all(bare) { empty } else { Some(text) };
        match text {
            Some(t) if disk.as_deref() != Some(t) => write_whole(path, t)?,
            None if disk.is_some() => remove_whole(path)?,
            _ => {}
        }
        self.read(path, now.clone());
        Ok(())
    }
}

/// A file's text; None if there is none. One that is there and can't be read
/// is an error: writing over it would lose it.
pub fn read(path: &Path) -> Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::new(e.kind(), format!("{}: {e}", path.display()))),
    }
}

/// A key the player reads from some settings file.
fn known(key: &str) -> bool {
    key_class(key).is_some() || GLOBAL_KEYS.contains(&key) || key.starts_with("version.")
}

/// `text` with each key set to a value, or (None) without it. A key given
/// twice: the last one counts, so that is the one changed. A new one goes
/// after the last line with a key the player knows, or before the first
/// `[section]`: a section another program keeps there is not the player's.
fn edit<'a>(text: &str, changes: impl Iterator<Item = (&'a str, Option<&'a str>)>) -> String {
    let key = |l: &str| lines(l).next().map(|(k, _)| k.to_string());
    let (mark, body) = text.strip_prefix('\u{feff}').map_or(("", text), |t| ("\u{feff}", t));
    let mut all: Vec<String> = body.split_inclusive('\n').map(String::from).collect();
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    for (k, v) in changes {
        let is = |l: &String| key(l).as_deref() == Some(k);
        let Some(v) = v else {
            all.retain(|l| !is(l));
            continue;
        };
        let Some(l) = all.iter_mut().rev().find(|l| is(l)) else {
            let after = all.iter().rposition(|l| key(l).is_some_and(|k| known(&k))).map(|i| i + 1);
            let section = || all.iter().position(|l| l.trim_start().starts_with('['));
            let at = after.or_else(section).unwrap_or(all.len());
            if let Some(l) = at.checked_sub(1).map(|i| &mut all[i]).filter(|l| !l.ends_with('\n')) {
                *l += end;
            }
            all.insert(at, format!("{k} = {v}{end}"));
            continue;
        };
        if lines(l).next().is_some_and(|(_, was)| was == v) {
            continue;
        }
        let (head, tail) = l.split_once('=').expect("it has a key");
        let space = if tail.starts_with([' ', '\t']) { " " } else { "" };
        let stop = &tail[tail.trim_end_matches(['\r', '\n']).len()..];
        *l = format!("{head}={space}{v}{stop}");
    }
    mark.to_string() + &all.concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_lines_that_change_change() {
        let text = "\u{feff}# mine\r\naa=4\r\n[picture]\r\n; note\r\nfuture_key = 7\r\naa = \"2\"\r\n  depth = true";
        let set = |c: &[(&str, Option<&str>)]| edit(text, c.iter().copied());
        assert_eq!(set(&[]), text);
        assert_eq!(set(&[("aa", Some("2")), ("depth", Some("true"))]), text, "as it is already");
        assert_eq!(set(&[("aa", Some("8"))]), text.replace("aa = \"2\"", "aa = 8"), "the one that counts");
        assert_eq!(set(&[("aa", None)]), text.replace("aa=4\r\n", "").replace("aa = \"2\"\r\n", ""), "all of them");
        assert_eq!(set(&[("bloom", Some("on"))]), format!("{text}\r\nbloom = on\r\n"));
        assert_eq!(edit("\u{feff}aa=1\n", [("aa", None), ("depth", Some("on"))].into_iter()), "\u{feff}depth = on\n");
        assert_eq!(edit("aa=1\n", [("aa", Some("2"))].into_iter()), "aa=2\n");
        assert_eq!(edit("", [("aa", Some("2"))].into_iter()), "aa = 2\n");
        // Never into a section of another program's.
        let one = |t: &str| edit(t, [("aa", Some("2"))].into_iter());
        assert_eq!(one("# n\n[theirs]\nx = 1\n"), "# n\naa = 2\n[theirs]\nx = 1\n");
        assert_eq!(one("rom = r\n\n[theirs]\nx = 1\n"), "rom = r\naa = 2\n\n[theirs]\nx = 1\n");
        assert_eq!(one("\u{feff}[theirs]\nx = 1"), "\u{feff}aa = 2\n[theirs]\nx = 1");
        assert_eq!(
            one("[Settings]\ndepth = true\n[theirs]\nx = 1"),
            "[Settings]\ndepth = true\naa = 2\n[theirs]\nx = 1"
        );
    }
}
