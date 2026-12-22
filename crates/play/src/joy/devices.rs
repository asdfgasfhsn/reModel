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
//! a0 = steer min=-1.000 max=1.000 centre=0.000 noise=0.0040
//! ```

use super::cal::AxisCal;
use super::Class;
use romset::bindings::joy::{Element, ElementKind, Model};
use std::collections::BTreeMap;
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
    /// The player wants nothing of it: no notice, no use.
    pub ignored: bool,
    /// The player has been told of it.
    pub told: Told,
    pub axes: BTreeMap<Element, AxisCal>,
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
            pick(&a.name, &b.name, &mut t.name);
            pick(&a.class, &b.class, &mut t.class);
            pick(&a.rotation, &b.rotation, &mut t.rotation);
            pick(&a.ignored, &b.ignored, &mut t.ignored);
            pick(&a.told, &b.told, &mut t.told);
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
                "ignored" => known.ignored = v == "yes",
                "seen" => known.told = [Told::Early, Told::Yes].into_iter().find(|t| t.name() == v).unwrap_or_default(),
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
            }
            if k.ignored {
                s += "ignored = yes\n";
            }
            if k.told != Told::No {
                s += &format!("seen = {}\n", k.told.name());
            }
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
/// at once each write a part file of their own.)
pub fn write_whole(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let part = path.with_extension(format!("{}.part", std::process::id()));
    std::fs::write(&part, text)?;
    std::fs::rename(&part, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
