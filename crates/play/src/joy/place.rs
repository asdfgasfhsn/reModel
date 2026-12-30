//! What tells one unit of a model from another between starts: where it is
//! plugged in, or its own number.
//!
//! - Linux: the port (`phys`) and the device's own number (`uniq`) that the
//!   kernel gives. A Bluetooth pad's `phys` is only the adapter's.
//! - Windows: `NonRoamableId`, which Windows documents as the same after a
//!   restart, another one in another port or for another program.
//! - macOS: the USB location. *Unconfirmed* for Bluetooth.
//!
//! gilrs reads the last two and does not hand them out, but its devices'
//! `Debug` text has them. Text that changes with a version of gilrs gives
//! no place, and which is which then goes by the order they came
//! ([`super::which`]).
//!
//! Only a hash is kept: the text can hold a serial number or an address.
//! None of it has been tried with real twins.

/// A hash of the place.
pub type Place = u64;

/// A unit's number (`joy:VID:PID#2`), and where it is or was.
pub type Unit = (u8, Option<Place>);

fn hash(text: &str) -> Place {
    linknet::fnv(linknet::FNV_START, text.as_bytes())
}

/// The value of the last `field: ` in a `Debug` text.
fn field<'a>(text: &'a str, field: &str) -> Option<&'a str> {
    let (_, rest) = text.rsplit_once(&format!(" {field}: "))?;
    match rest.strip_prefix('"') {
        Some(s) => s.split('"').next(),
        None => rest.split([',', ' ', '}']).next(),
    }
}

/// The place in a gilrs device's `Debug` text on `os`.
fn in_text(text: &str, os: &str) -> Option<Place> {
    let v = match os {
        "windows" => field(text, "non_roamable_id")?,
        "macos" => field(text, "location_id").filter(|v| v.parse::<u32>().is_ok_and(|n| n != 0))?,
        _ => return None,
    };
    (!v.is_empty()).then(|| hash(v))
}

/// The place from the kernel's `phys` and `uniq`.
fn in_sysfs(phys: &str, uniq: &str) -> Option<Place> {
    let (phys, uniq) = (phys.trim(), uniq.trim());
    (!phys.is_empty() || !uniq.is_empty()).then(|| hash(&format!("{phys}\n{uniq}")))
}

/// Gamepad `p`'s own number and the port it is in, apart. Only Linux tells
/// them apart; elsewhere the place stands for the port and there is no number.
pub fn serial_and_port(p: &gilrs::Gamepad) -> (Option<Place>, Option<Place>) {
    #[cfg(target_os = "linux")]
    {
        let (phys, uniq) = sysfs(p);
        let told = |s: &str| (!s.trim().is_empty()).then(|| hash(s.trim()));
        (told(&uniq), told(&phys))
    }
    #[cfg(not(target_os = "linux"))]
    (None, of(p))
}

/// The kernel's `phys` and `uniq` of `p`.
#[cfg(target_os = "linux")]
fn sysfs(p: &gilrs::Gamepad) -> (String, String) {
    use gilrs::LinuxGamepadExt;
    let dir = p.devpath().file_name().map(|n| std::path::Path::new("/sys/class/input").join(n).join("device"));
    let read = |f: &str| dir.as_ref().and_then(|d| std::fs::read_to_string(d.join(f)).ok()).unwrap_or_default();
    (read("phys"), read("uniq"))
}

/// Where gamepad `p` is; None: the system does not say.
pub fn of(p: &gilrs::Gamepad) -> Option<Place> {
    #[cfg(target_os = "linux")]
    {
        let (phys, uniq) = sysfs(p);
        in_sysfs(&phys, &uniq)
    }
    #[cfg(not(target_os = "linux"))]
    in_text(&format!("{p:?}"), romset::bindings::joy::this_os())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As gilrs-core 0.6.8 derives it, shortened, with made-up numbers.
    fn windows(id: &str) -> String {
        format!(
            "Gamepad {{ data: GamepadData {{ mapping: Mapping }}, inner: Gamepad {{ inner: Gamepad {{ id: 0, name: \
             \"Pad, location_id: 7\", raw_game_controller: RawGameController(IUnknown(0x1)), non_roamable_id: \
             \"{id}\", wgi_gamepad: None }} }} }}"
        )
    }

    #[test]
    fn the_place_is_read_from_what_each_system_gives() {
        let [a, b] = ["{wgi/nrid/example-1}", "{wgi/nrid/example-2}"].map(|i| in_text(&windows(i), "windows"));
        assert!(a.is_some() && b.is_some() && a != b);
        assert_eq!(a, Some(hash("{wgi/nrid/example-1}")));
        assert_eq!(in_text(&windows(""), "windows"), None);
        let mac = |n| format!("Gamepad {{ name: \"Pad\", entry_id: 4, location_id: {n}, page: 1, usage: 5 }}");
        assert_eq!(in_text(&mac(336592896), "macos"), Some(hash("336592896")));
        assert_eq!(in_text(&mac(0), "macos"), None);
        assert_eq!(in_text("Gamepad { renamed: 1 }", "windows"), None);
        assert_eq!(in_text("Gamepad { renamed: 1 }", "macos"), None);
        // Two Bluetooth pads have one adapter, two USB ones often no number.
        assert_ne!(in_sysfs("00:00:5e:00:53:01\n", "a\n"), in_sysfs("00:00:5e:00:53:01\n", "b\n"));
        assert_ne!(in_sysfs("usb-1/input0\n", "\n"), in_sysfs("usb-2/input0\n", "\n"));
        assert_eq!(in_sysfs("\n", ""), None);
    }
}
