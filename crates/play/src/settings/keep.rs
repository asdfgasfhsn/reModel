//! Writing a settings file by changing only the lines that changed: comments,
//! keys this version does not know, the order, the line ends and what someone
//! wrote by hand while the player ran all stay.

use super::{lines, Layer};
use crate::joy::devices::write_whole;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

/// What each file held of the keys the player keeps there, as last read or
/// written: what differs from it now is what the player changed.
#[derive(Clone, Debug, Default)]
pub struct Kept(RefCell<BTreeMap<PathBuf, Layer>>);

/// (Not a part of the settings' values.)
impl PartialEq for Kept {
    fn eq(&self, _: &Kept) -> bool {
        true
    }
}

impl Kept {
    pub fn read(&self, path: &Path, held: Layer) {
        self.0.borrow_mut().insert(path.to_path_buf(), held);
    }

    /// Bring the file from what it held to `now`. `whole` is its text when
    /// there is no file; `ours` tells a line the player wrote for itself: a
    /// file left with nothing else becomes `empty`, or goes if that is None.
    pub fn write(
        &self,
        path: &Path,
        now: &Layer,
        whole: &str,
        ours: impl Fn(&str) -> bool,
        empty: Option<&str>,
    ) -> Result<()> {
        let disk = read(path)?;
        let text = match &disk {
            None => whole.to_string(),
            Some(t) => {
                let kept = self.0.borrow();
                let none = Layer::new();
                let was = kept.get(path).unwrap_or(&none);
                let gone = was.keys().filter(|k| !now.contains_key(*k)).map(|k| (k.as_str(), None));
                let new = now.iter().filter(|(k, v)| was.get(*k) != Some(v));
                edit(t, gone.chain(new.map(|(k, v)| (k.as_str(), Some(v.as_str())))))
            }
        };
        let text = text.as_str();
        let bare = |l: &str| l.trim_start_matches('\u{feff}').trim().is_empty() || ours(l);
        let text = if now.is_empty() && text.lines().all(bare) { empty } else { Some(text) };
        match text {
            Some(t) if disk.as_deref() != Some(t) => write_whole(path, t)?,
            None if disk.is_some() => std::fs::remove_file(path)?,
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

/// `text` with each key set to a value, or (None) without it. A key given
/// twice: the last one counts, so that is the one changed.
fn edit<'a>(text: &str, changes: impl Iterator<Item = (&'a str, Option<&'a str>)>) -> String {
    let key = |l: &str| lines(l).next().map(|(k, _)| k.to_string());
    let mut all: Vec<String> = text.split_inclusive('\n').map(String::from).collect();
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    for (k, v) in changes {
        let is = |l: &String| key(l).as_deref() == Some(k);
        let Some(v) = v else {
            // (The first line's byte order mark is the file's.)
            let mark = all.first().is_some_and(|l| l.starts_with('\u{feff}') && is(l));
            all.retain(|l| !is(l));
            if mark {
                all.insert(0, "\u{feff}".into());
            }
            continue;
        };
        let Some(l) = all.iter_mut().rev().find(|l| is(l)) else {
            if let Some(l) = all.last_mut().filter(|l| !l.ends_with('\n') && *l != "\u{feff}") {
                *l += end;
            }
            all.push(format!("{k} = {v}{end}"));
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
    all.concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_lines_that_change_change() {
        let text = "\u{feff}# mine\r\naa=4\r\n[picture]\r\n; note\r\nfuture_key = 7\r\naa = \"2\"\r\n  crt = true";
        let set = |c: &[(&str, Option<&str>)]| edit(text, c.iter().copied());
        assert_eq!(set(&[]), text);
        assert_eq!(set(&[("aa", Some("2")), ("crt", Some("true"))]), text, "as it is already");
        assert_eq!(set(&[("aa", Some("8"))]), text.replace("aa = \"2\"", "aa = 8"), "the one that counts");
        assert_eq!(set(&[("aa", None)]), text.replace("aa=4\r\n", "").replace("aa = \"2\"\r\n", ""), "all of them");
        assert_eq!(set(&[("bloom", Some("on"))]), format!("{text}\r\nbloom = on\r\n"));
        assert_eq!(edit("\u{feff}aa=1\n", [("aa", None), ("crt", Some("on"))].into_iter()), "\u{feff}crt = on\n");
        assert_eq!(edit("aa=1\n", [("aa", Some("2"))].into_iter()), "aa=2\n");
        assert_eq!(edit("", [("aa", Some("2"))].into_iter()), "aa = 2\n");
    }
}
