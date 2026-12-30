//! `<data>/devices.txt`: what is known of each device model, for every game:
//! its class if the player chose one, how far the wheel turns, and each
//! axis' calibration.
//!
//! ```text
//! os = windows
//!
//! [1209:0001]
//! name = Example Wheel
//! rotation = 540
//! units = 2:00c0ffee00c0ffee 1:-
//! a0 = steer min=-1.000 max=1.000 centre=0.000 noise=0.0040
//! ```

use super::cal::AxisCal;
use super::place::{Place, Unit};
use super::Class;
use romset::bindings::joy::{Element, ElementKind, Model};
use std::collections::BTreeMap;
use std::fs::{File, OpenOptions, Permissions};
use std::io::{Error, ErrorKind, Result, Seek, Write};
use std::path::Path;

/// Whether the player has been told of a model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Told {
    #[default]
    No,
    /// By a version with no page to set it up on: worth saying once more
    /// where there is one.
    Early,
    Yes,
}

impl Told {
    fn name(self) -> &'static str {
        match self {
            Told::No => "no",
            Told::Early => "early",
            Told::Yes => "yes",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    pub name: String,
    /// The player's choice of class.
    pub class: Option<Class>,
    /// Degrees from lock to lock, as set in the wheel's own software.
    pub rotation: Option<u16>,
    /// `rotation` was measured, not typed in.
    pub measured: bool,
    /// The player wants nothing of it: no notice, no use.
    pub ignored: bool,
    /// The player has been told of it.
    pub told: Told,
    /// Its force feedback settings (`wheel_force`).
    pub wheel: crate::wheel_force::Saved,
    pub axes: BTreeMap<Element, AxisCal>,
    /// Which of several is which, in the order they came: each one's number
    /// (`joy:VID:PID#2`) and where it was.
    pub units: Vec<Unit>,
}

fn units(v: &str) -> Vec<Unit> {
    let mut out: Vec<Unit> = Vec::new();
    for (n, at) in v.split_whitespace().filter_map(|u| u.split_once(':')) {
        let Some(n) = n.parse().ok().filter(|n| *n > 0 && !out.iter().any(|o| o.0 == *n)) else { continue };
        out.push((n, Place::from_str_radix(at, 16).ok()));
    }
    out
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeviceFile {
    pub models: BTreeMap<Model, Known>,
    /// The other systems' sections as they are, by system (empty: the file
    /// did not say).
    pub others: Vec<(String, String)>,
}

/// Degrees a wheel can be said to turn.
pub const ROTATION: std::ops::RangeInclusive<u16> = 90..=2520;

/// The system a file's first `os = ` line names, if it has one.
pub fn file_os(text: &str) -> Option<&str> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .find_map(|l| l.trim().strip_prefix("os")?.trim_start().strip_prefix('='))
        .map(str::trim)
}

impl DeviceFile {
    /// Read the file's text on the system `here`: its own section, with
    /// lines that don't parse ignored; the others are kept as they are.
    pub fn parse(text: &str, here: &str) -> DeviceFile {
        let (mut own, mut os) = (String::new(), String::new());
        let mut others: Vec<(String, String)> = Vec::new();
        for line in text.trim_start_matches('\u{feff}').lines() {
            if let Some(o) = file_os(line) {
                os = o.to_ascii_lowercase();
                continue;
            }
            if os == here {
                own += &format!("{line}\n");
            } else if let Some(o) = others.iter_mut().find(|o| o.0 == os) {
                o.1 += &format!("{line}\n");
            } else if !line.trim().is_empty() {
                others.push((os.clone(), format!("{line}\n")));
            }
        }
        DeviceFile { others, ..DeviceFile::parse_own(&own) }
    }

    /// `theirs` (the file as someone else left it) with what this one
    /// changed since `base` on top.
    pub fn merged(&self, base: &DeviceFile, theirs: &DeviceFile) -> DeviceFile {
        fn pick<T: Clone + PartialEq>(ours: &T, base: &T, theirs: &mut T) {
            if ours != base {
                *theirs = ours.clone();
            }
        }
        let (mut out, none) = (theirs.clone(), Known::default());
        for (m, a) in &self.models {
            let b = base.models.get(m).unwrap_or(&none);
            if a == b {
                continue;
            }
            let t = out.models.entry(*m).or_default();
            let mut turn = (t.rotation, t.measured);
            pick(&a.name, &b.name, &mut t.name);
            pick(&a.class, &b.class, &mut t.class);
            pick(&(a.rotation, a.measured), &(b.rotation, b.measured), &mut turn);
            (t.rotation, t.measured) = turn;
            pick(&a.ignored, &b.ignored, &mut t.ignored);
            pick(&a.told, &b.told, &mut t.told);
            pick(&a.wheel, &b.wheel, &mut t.wheel);
            pick(&a.units, &b.units, &mut t.units);
            for (e, c) in a.axes.iter().filter(|(e, c)| b.axes.get(e) != Some(c)) {
                t.axes.insert(*e, *c);
            }
        }
        out
    }

    fn parse_own(text: &str) -> DeviceFile {
        let mut f = DeviceFile::default();
        let mut at: Option<Model> = None;
        for line in text.lines().map(str::trim).filter(|l| !l.starts_with('#')) {
            if let Some(m) = line.strip_prefix('[') {
                at = m.strip_suffix(']').and_then(Model::parse);
                if let Some(m) = at {
                    f.models.entry(m).or_default();
                }
                continue;
            }
            let (Some(m), Some((k, v))) = (at, line.split_once('=')) else { continue };
            let (known, k, v) = (f.models.entry(m).or_default(), k.trim(), v.trim());
            match k {
                "name" => known.name = v.to_string(),
                "class" => known.class = Class::parse(v),
                "rotation" => known.rotation = v.parse().ok().filter(|r| ROTATION.contains(r)),
                "rotation_measured" => known.measured = v == "yes",
                "units" => known.units = units(v),
                "ignored" => known.ignored = v == "yes",
                "seen" => known.told = [Told::Early, Told::Yes].into_iter().find(|t| t.name() == v).unwrap_or_default(),
                k if known.wheel.parse(k, v) => {}
                k => {
                    let axis = Element::parse(k).filter(|e| e.kind == ElementKind::Axis);
                    if let (Some(e), Some(c)) = (axis, AxisCal::parse(v)) {
                        known.axes.insert(e, c);
                    }
                }
            }
        }
        f
    }

    pub fn text(&self, os: &str) -> String {
        // (What names no system goes first: under an `os = ` it would be its.)
        let mut s: String = self.others.iter().filter(|o| o.0.is_empty()).map(|o| o.1.as_str()).collect();
        if self.models.is_empty() && !self.others.is_empty() {
            return self.others_after(s);
        }
        s += &format!("os = {os}\n");
        for (m, k) in &self.models {
            s += &format!("\n[{m}]\nname = {}\n", k.name.replace(['\n', '\r'], " "));
            if let Some(c) = k.class {
                s += &format!("class = {}\n", c.name());
            }
            if let Some(r) = k.rotation {
                s += &format!("rotation = {r}\n");
                if k.measured {
                    s += "rotation_measured = yes\n";
                }
            }
            if k.ignored {
                s += "ignored = yes\n";
            }
            if k.told != Told::No {
                s += &format!("seen = {}\n", k.told.name());
            }
            if !k.units.is_empty() {
                let one = |u: &Unit| format!("{}:{}", u.0, u.1.map_or("-".into(), |p| format!("{p:016x}")));
                s += &format!("units = {}\n", k.units.iter().map(one).collect::<Vec<_>>().join(" "));
            }
            s += &k.wheel.text();
            for (e, c) in &k.axes {
                s += &format!("{e} = {}\n", c.text());
            }
        }
        self.others_after(s)
    }

    fn others_after(&self, mut s: String) -> String {
        for (os, text) in self.others.iter().filter(|o| !o.0.is_empty()) {
            s += &format!("\nos = {os}\n\n{}\n", text.trim_matches('\n'));
        }
        s
    }
}

/// Replace `path` whole: a stop part way leaves the old file. (Two players
/// at once each write a part file of their own.) A link stays a link: the
/// file it names is the one replaced, with the permissions it had. One that
/// may not be written is an error, though its folder would allow replacing it.
pub fn write_whole(path: &Path, text: &str) -> Result<()> {
    write_by(path, text, |from, to| std::fs::rename(from, to))
}

/// Remove a file the player keeps; a link's file, and one that can't go
/// because it is a mount point, is left empty.
pub fn remove_whole(path: &Path) -> Result<()> {
    if std::fs::symlink_metadata(path)?.is_symlink() {
        return write_whole(path, "");
    }
    writable(path)?;
    match std::fs::remove_file(path) {
        Err(e) if e.kind() == ErrorKind::ResourceBusy => write_whole(path, ""),
        r => r,
    }
}

/// The permissions of a file that may be written; None: there is none.
fn writable(path: &Path) -> Result<Option<Permissions>> {
    let was = match std::fs::metadata(path) {
        Ok(m) => m.permissions(),
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(named(path, e)),
    };
    if was.readonly() {
        return Err(named(path, Error::new(ErrorKind::PermissionDenied, "it is read-only")));
    }
    OpenOptions::new().write(true).open(path).map_err(|e| named(path, e))?;
    Ok(Some(was))
}

fn named(path: &Path, e: Error) -> Error {
    Error::new(e.kind(), format!("{}: {e}", path.display()))
}

fn write_by(path: &Path, text: &str, rename: impl Fn(&Path, &Path) -> Result<()>) -> Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut to = path.to_path_buf();
    // (As many links as Linux follows.)
    for _ in 0..40 {
        match std::fs::read_link(&to) {
            Ok(next) => to = to.parent().unwrap_or(Path::new("")).join(next),
            Err(_) => break,
        }
    }
    let was = writable(&to)?;
    let part = to.with_extension(format!("{}.part", std::process::id()));
    let made = File::create(&part).and_then(|mut f| {
        if let Some(p) = &was {
            std::fs::set_permissions(&part, p.clone())?;
        }
        f.write_all(text.as_bytes())
    });
    let done = made.and_then(|_| rename(&part, &to));
    let Err(e) = done else { return Ok(()) };
    // A file mounted by itself can't be replaced, nor one whose folder may not
    // be written: only there is it written in place.
    use ErrorKind::{CrossesDevices, PermissionDenied, ReadOnlyFilesystem, ResourceBusy};
    let stuck = matches!(e.kind(), CrossesDevices | PermissionDenied | ReadOnlyFilesystem | ResourceBusy);
    let (r, whole) =
        if was.is_none() || !stuck { (Err(e), true) } else { write_over(&to, text.as_bytes(), |f, b| f.write_all(b)) };
    // (Kept if the file could not be put back: it is then the only whole one.)
    if whole {
        let _ = std::fs::remove_file(&part);
    }
    r.map_err(|e| named(&to, e))
}

/// Write over a file that is there, never emptying it first; if that fails
/// (a full disk) put back what it held. Also whether the file is whole now,
/// the new or the old.
fn write_over(to: &Path, new: &[u8], write: impl Fn(&mut File, &[u8]) -> Result<()>) -> (Result<()>, bool) {
    let open = || Ok((std::fs::read(to)?, OpenOptions::new().write(true).open(to)?));
    let (old, mut f) = match open() {
        Ok(x) => x,
        Err(e) => return (Err(e), true),
    };
    let Err(e) = write(&mut f, new).and_then(|_| f.set_len(new.len() as u64)) else { return (Ok(()), true) };
    let back = f.rewind().and_then(|_| f.write_all(&old)).and_then(|_| f.set_len(old.len() as u64));
    (Err(e), back.is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch").join(name);
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_read_only_file_is_refused_and_a_mounted_one_written_in_place() {
        let d = folder("write-whole");
        let f = d.join("a.txt");
        write_whole(&f, "one").unwrap();
        let read = || std::fs::read_to_string(&f).unwrap();
        for kind in [ErrorKind::ResourceBusy, ErrorKind::CrossesDevices] {
            write_by(&f, "two\n", |_, _| Err(kind.into())).unwrap();
            assert_eq!(read(), "two\n");
        }
        // The disk is full part way: what was there is there again.
        let full = |f: &mut File, b: &[u8]| {
            f.write_all(&b[..b.len() / 2])?;
            Err(ErrorKind::StorageFull.into())
        };
        let (r, whole) = write_over(&f, b"much longer than it was", full);
        assert!(r.is_err() && whole);
        assert_eq!(read(), "two\n");
        assert!(write_by(&f, "three", |_, _| Err(ErrorKind::StorageFull.into())).is_err());
        assert!(write_by(&d.join("new.txt"), "x", |_, _| Err(ErrorKind::ResourceBusy.into())).is_err());
        let open = std::fs::metadata(&f).unwrap().permissions();
        let mut shut = open.clone();
        shut.set_readonly(true);
        std::fs::set_permissions(&f, shut).unwrap();
        assert_eq!(write_whole(&f, "three").unwrap_err().kind(), ErrorKind::PermissionDenied);
        assert!(remove_whole(&f).is_err());
        assert_eq!(read(), "two\n");
        std::fs::set_permissions(&f, open).unwrap();
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "no part file is left");
        remove_whole(&f).unwrap();
        assert!(!f.exists());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_link_stays_a_link_and_the_permissions_stay() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let d = folder("write-whole-links");
        let mode = |p: &Path, m: u32| std::fs::set_permissions(p, Permissions::from_mode(m)).unwrap();
        std::fs::create_dir_all(d.join("dots")).unwrap();
        std::fs::write(d.join("dots/real.txt"), "old").unwrap();
        mode(&d.join("dots/real.txt"), 0o600);
        symlink("dots/real.txt", d.join("mid.txt")).unwrap();
        symlink("mid.txt", d.join("a.txt")).unwrap();
        symlink("dots/none.txt", d.join("new.txt")).unwrap();
        for (link, real) in [("a.txt", "dots/real.txt"), ("new.txt", "dots/none.txt")] {
            write_whole(&d.join(link), "now").unwrap();
            assert!(d.join(link).is_symlink() && !d.join(real).is_symlink());
            assert_eq!(std::fs::read_to_string(d.join(real)).unwrap(), "now");
        }
        assert_eq!(std::fs::metadata(d.join("dots/real.txt")).unwrap().permissions().mode() & 0o777, 0o600);
        // A folder that may not be written, with a file that may.
        mode(&d.join("dots"), 0o555);
        let r = write_whole(&d.join("a.txt"), "in place");
        mode(&d.join("dots"), 0o755);
        r.unwrap();
        assert_eq!(std::fs::read_to_string(d.join("dots/real.txt")).unwrap(), "in place");
        remove_whole(&d.join("a.txt")).unwrap();
        assert!(d.join("a.txt").is_symlink());
        assert_eq!(std::fs::read_to_string(d.join("dots/real.txt")).unwrap(), "");
        symlink("loop.txt", d.join("loop.txt")).unwrap();
        assert!(write_whole(&d.join("loop.txt"), "x").is_err());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_file_round_trips_and_skips_what_it_cannot_read() {
        let text = "os = linux\n\n[0eb7:6204]\nname = Test Pedals\na0 = pedal rest=-1.000 full=0.960 noise=0.0060\n\n[346e:0004]\nname = Test Wheel\nclass = device\nrotation = 540\nignored = yes\nseen = yes\na0 = steer min=-1.000 max=1.000 centre=0.010 noise=0.0040\n";
        let f = DeviceFile::parse(text, "linux");
        assert_eq!(f.models.len(), 2);
        assert_eq!(f.text("linux"), text);
        assert_eq!(file_os(text), Some("linux"));
        assert_eq!(file_os("[346e:0004]\n"), None);
        let f = DeviceFile::parse("os = Windows\n[346e:0004]\nname = R5\n", "windows");
        assert_eq!((f.models.len(), f.others.len()), (1, 0), "written by hand, with a capital");
        let odd = text.replace(
            "rotation = 540",
            "rotation = 5\nb3 = pedal rest=0 full=1\nfoo = bar\n[zz]\na1 = pedal rest=0 full=1\n[346e:0004]",
        );
        let f = DeviceFile::parse(&odd, "linux");
        let k = &f.models[&Model::Usb(0x346e, 4)];
        assert_eq!((f.models.len(), k.rotation, k.axes.len(), k.class), (2, None, 1, Some(Class::Named)));
    }

    #[test]
    fn each_system_has_its_section() {
        let part = |r: u16| format!("[346e:0004]\nname = Wheel\nrotation = {r}\n");
        let text =
            format!("\u{feff}os = windows\n\n{}\nos = linux\n\n{}\nos = macos\n\n{}", part(540), part(900), part(270));
        let m = Model::Usb(0x346e, 4);
        let mut f = DeviceFile::parse(&text, "linux");
        assert_eq!((f.models[&m].rotation, f.others.len()), (Some(900), 2));
        f.models.get_mut(&m).unwrap().rotation = Some(1080);
        let saved = f.text("linux");
        for (os, r) in [("windows", 540), ("linux", 1080), ("macos", 270)] {
            assert_eq!(DeviceFile::parse(&saved, os).models[&m].rotation, Some(r), "{os}: {saved}");
        }
        assert_eq!(DeviceFile::parse(&saved, "linux").text("linux"), saved, "steady");
    }
}
