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

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    pub name: String,
    /// The player's choice of class.
    pub class: Option<Class>,
    /// Degrees from lock to lock, as set in the wheel's own software.
    pub rotation: Option<u16>,
    pub axes: BTreeMap<Element, AxisCal>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeviceFile {
    pub models: BTreeMap<Model, Known>,
}

/// Degrees a wheel can be said to turn.
pub const ROTATION: std::ops::RangeInclusive<u16> = 90..=2520;

/// The system a file's first `os = ` line names, if it has one.
pub fn file_os(text: &str) -> Option<&str> {
    text.lines().find_map(|l| l.trim().strip_prefix("os")?.trim_start().strip_prefix('=')).map(str::trim)
}

impl DeviceFile {
    /// Read the file's text (from this system); lines that don't parse are
    /// ignored.
    pub fn parse(text: &str) -> DeviceFile {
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
        let mut s = format!("os = {os}\n");
        for (m, k) in &self.models {
            s += &format!("\n[{m}]\nname = {}\n", k.name.replace(['\n', '\r'], " "));
            if let Some(c) = k.class {
                s += &format!("class = {}\n", c.name());
            }
            if let Some(r) = k.rotation {
                s += &format!("rotation = {r}\n");
            }
            for (e, c) in &k.axes {
                s += &format!("{e} = {}\n", c.text());
            }
        }
        s
    }
}

/// Replace `path` whole: a stop part way leaves the old file.
pub fn write_whole(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let part = path.with_extension("txt.part");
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
        let text = "os = linux\n\n[0eb7:6204]\nname = Test Pedals\na0 = pedal rest=-1.000 full=0.960 noise=0.0060\n\n[346e:0004]\nname = Test Wheel\nclass = device\nrotation = 540\na0 = steer min=-1.000 max=1.000 centre=0.010 noise=0.0040\n";
        let f = DeviceFile::parse(text);
        assert_eq!(f.models.len(), 2);
        assert_eq!(f.text("linux"), text);
        assert_eq!(file_os(text), Some("linux"));
        assert_eq!(file_os("[346e:0004]\n"), None);
        let odd = text.replace(
            "rotation = 540",
            "rotation = 5\nb3 = pedal rest=0 full=1\nfoo = bar\n[zz]\na1 = pedal rest=0 full=1\n[346e:0004]",
        );
        let f = DeviceFile::parse(&odd);
        let k = &f.models[&Model::Usb(0x346e, 4)];
        assert_eq!((f.models.len(), k.rotation, k.axes.len(), k.class), (2, None, 1, Some(Class::Named)));
    }
}
