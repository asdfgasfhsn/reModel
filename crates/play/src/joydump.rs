//! `--joy-dump [SECS]`: list the devices gilrs sees and print every raw
//! event with its native code and value, for SECS seconds, with no game
//! and no window. For a wheel or any device the player cannot bind: what
//! it sends is what a bug report needs (docs/play.md, "Controller check").

use crate::inputcheck::{self, InputLog, PadSnap};
use std::time::{Duration, Instant};

/// The seconds `--joy-dump` runs for when it is given none.
pub const DEFAULT_SECS: u64 = 20;

/// The time `--joy-dump`'s argument asks for: a whole number of seconds,
/// 1 to 3600.
pub fn parse_secs(v: &str) -> Result<u64, String> {
    v.parse::<u64>()
        .ok()
        .filter(|n| (1..=3600).contains(n))
        .ok_or_else(|| "--joy-dump takes a number of seconds, 1 to 3600".to_string())
}

/// The device list's lines: one identity line per device.
pub fn device_lines(pads: &[PadSnap]) -> Vec<String> {
    let mut v = Vec::new();
    if pads.is_empty() {
        v.push("no controller found".to_string());
    }
    for p in pads {
        v.push(format!(
            "{}: usb {}, uuid {}, mapping {}, {} elements",
            p.name,
            if p.usb.is_empty() { "unknown" } else { &p.usb },
            p.id,
            p.mapping,
            p.elems.len()
        ));
    }
    v
}

/// How the player reads a device by itself: "NAME: class pad" or "device".
fn class_line(p: &gilrs::Gamepad) -> String {
    format!("{}: class {}", p.name(), crate::joy::source::class_of(p).name())
}

/// A line for each usb id more than one device has.
pub fn shared_usb(pads: &[PadSnap]) -> Vec<String> {
    let mut ids: Vec<&str> = pads.iter().map(|p| p.usb.as_str()).filter(|u| !u.is_empty()).collect();
    ids.sort_unstable();
    let count = |u: &str| pads.iter().filter(|p| p.usb == u).count();
    let mut out: Vec<String> = ids
        .iter()
        .filter(|u| count(u) > 1)
        .map(|u| format!("note: {} devices share {u}: two of one model, or one device in parts", count(u)))
        .collect();
    out.dedup();
    out
}

/// Run the dump; the process exit code.
pub fn run(secs: u64) -> i32 {
    // Unfiltered: what is printed is what the player reads a wheel by.
    let mut g = match crate::joy::source::builder().build() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("joy-dump: no controller library: {e}");
            return 1;
        }
    };
    let pads: Vec<PadSnap> = g.gamepads().map(|(_, p)| PadSnap::of(&p)).collect();
    println!("joy-dump: {} controller(s); every raw event for {secs} s (move and press everything)", pads.len());
    // Whose element numbers these are: `--joy-replay` needs it.
    println!("os = {}", romset::bindings::joy::this_os());
    for l in device_lines(&pads) {
        println!("  {l}");
    }
    g.gamepads().for_each(|(_, p)| println!("  {}", class_line(&p)));
    shared_usb(&pads).iter().for_each(|l| println!("  {l}"));
    let mut log = InputLog::counting();
    let start = Instant::now();
    let end = start + Duration::from_secs(secs);
    loop {
        let now = Instant::now();
        if now >= end {
            break;
        }
        let Some(ev) = g.next_event_blocking(Some((end - now).min(Duration::from_millis(250)))) else {
            continue;
        };
        g.update(&ev);
        let now = Instant::now();
        let p = g.gamepad(ev.id);
        let t = now.saturating_duration_since(start).as_secs_f64();
        if let Some(l) = inputcheck::event_line(t, p.name(), &ev.event) {
            println!("{l}");
        }
        if ev.event == gilrs::EventType::Connected {
            // (After its "connected" line: before it, it would be one more device.)
            device_lines(&[PadSnap::of(&p)]).iter().for_each(|l| println!("  {l}"));
            println!("  {}", class_line(&p));
        }
        log.pad_event(p.name(), &PadSnap::of(&p).id, &ev.event, now);
    }
    log.set_pads(g.gamepads().map(|(_, p)| PadSnap::of(&p)).collect());
    println!("\n{}", log.raw_text());
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seconds_are_a_plain_number() {
        assert_eq!(parse_secs("20"), Ok(20));
        assert!(parse_secs("0").is_err());
        assert!(parse_secs("x").is_err());
        assert!(parse_secs("99999").is_err());
    }

    #[test]
    fn devices_with_one_usb_id_are_noted() {
        let p = |usb: &str| PadSnap {
            name: "Base".into(),
            id: String::new(),
            usb: usb.into(),
            mapping: String::new(),
            elems: Vec::new(),
        };
        let l = shared_usb(&[p("1209:0001"), p(""), p("1209:0001"), p("1209:0002"), p("")]);
        assert_eq!(l, ["note: 2 devices share 1209:0001: two of one model, or one device in parts"]);
    }

    #[test]
    fn each_device_is_one_line_and_none_is_said() {
        assert_eq!(device_lines(&[]), vec!["no controller found"]);
        let p = PadSnap {
            name: "MOZA R5".into(),
            id: "ab".into(),
            usb: "346e:0004".into(),
            mapping: "driver default (no SDL mapping)".into(),
            elems: vec![(1, true, 0.0)],
        };
        assert_eq!(
            device_lines(&[p]),
            vec!["MOZA R5: usb 346e:0004, uuid ab, mapping driver default (no SDL mapping), 1 elements"]
        );
    }
}
