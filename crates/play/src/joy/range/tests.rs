use super::super::tests::Rig;
use super::super::*;
use super::{near_cabinet, From};
use romset::bindings::RESERVED_KEYS;
use romset::Cabinet;
use std::path::PathBuf;

const D: Id = 4;
const G29: (u16, u16) = (0x046d, 0xc24f);

struct Sys(PathBuf);

impl Drop for Sys {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Sys {
    fn new(name: &str) -> Sys {
        let root = std::env::temp_dir().join(format!("remodel-range-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Sys(root)
    }
    fn put(&self, n: u16, usb: (u16, u16), range: &str) {
        let dir = self.0.join(format!("sys/class/input/event{n}/device"));
        for (f, t) in [
            ("id/vendor", format!("{:04x}", usb.0)),
            ("id/product", format!("{:04x}", usb.1)),
            ("device/range", range.to_string()),
        ] {
            std::fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap();
            std::fs::write(dir.join(f), t + "\n").unwrap();
        }
    }
}

/// A wheel measured from end to end, steering every driving game.
fn steering() -> (Rig, JoyToken) {
    let mut r = Rig::new();
    let key = r.plug_usb(D, G29, "G29", &[(Element::axis(0), 0.0)]);
    let cal = cal::AxisCal::new(cal::Range::Steer { min: -1.0, max: 1.0, centre: 0.0 }, 0.0);
    r.j.known(key).axes.insert(Element::axis(0), cal);
    let token = JoyToken { device: key, element: Element::axis(0), part: Part::Whole };
    let at = Target { role: RoleRef::Role(RoleKind::Steer), scope: Scope::Kind };
    r.j.bind(&at, Token::Joy(token), How::default(), &mut r.b).unwrap();
    (r, token)
}

/// The range reaches `steer_lock` in every driving game: 135 degrees each
/// side is full lock, whatever the wheel can do beyond.
#[test]
fn the_range_reaches_full_lock_in_every_driving_game() {
    let (mut r, token) = steering();
    r.j.measured(token.device, &cal::Summary { rotation: Some(900), ..Default::default() });
    let games: Vec<_> = romset::games::ALL.iter().filter(|g| g.cabinet == Cabinet::Driving).collect();
    assert!(games.len() >= 6, "{}", games.len());
    for g in games {
        let b = Bindings::with_profile(&g.controls, r.j.profile(g.cabinet), "", RESERVED_KEYS);
        let i = g.controls.analogs.iter().position(|a| a.steering).unwrap_or_else(|| panic!("{} steers", g.id));
        let t = *b.joy_for(Slot::Axis(i)).first().unwrap_or_else(|| panic!("{} is steered by it", g.id));
        let mut at = |degrees: f32, lock: u16| {
            r.set(D, Element::axis(0), degrees / 450.0);
            let wheel = WheelTuning { lock, ..Default::default() };
            r.j.axis(&t, b.controls().axis_use(i), wheel, Tuning::default())
        };
        assert!((at(134.0, 270) - 134.0 / 135.0).abs() < 1e-3, "{}", g.id);
        assert_eq!((at(136.0, 270), at(-300.0, 270)), (1.0, -1.0), "{}", g.id);
        assert!((at(90.0, 360) - 0.5).abs() < 1e-3, "{}: the player's own lock", g.id);
    }
}

#[test]
fn a_wheel_near_the_cabinets_turn_is_not_scaled() {
    assert!(near_cabinet(243) && near_cabinet(297) && !near_cabinet(242) && !near_cabinet(298));
    let (mut r, token) = steering();
    r.j.set_rotation(token.device, Some(290)).unwrap();
    r.set(D, Element::axis(0), 0.5);
    let v = r.j.axis(&token, AxisUse::Steering, WheelTuning::default(), Tuning::default());
    assert_eq!(v, 0.5);
}

#[test]
fn the_drivers_word_goes_first_and_is_read_when_it_may_have_changed() {
    let sys = Sys::new("driver");
    let (mut r, token) = steering();
    let key = token.device;
    r.j.set_rotation(key, Some(540)).unwrap();
    assert_eq!(r.j.range_of(key), Some((540, From::Typed)));
    r.j.ranges.root = Some(sys.0.clone());
    sys.put(3, G29, "900");
    // Plugged in.
    r.unplug(D);
    r.plug_usb(D, G29, "G29", &[(Element::axis(0), 0.0)]);
    assert_eq!(r.j.range_of(key), Some((900, From::Driver)));
    // A game starts.
    sys.put(3, G29, "270");
    let b = Bindings::defaults(&romset::games::DAYTONA.controls);
    r.j.game_changed(&b);
    assert_eq!(r.j.range_of(key), Some((270, From::Driver)));
    // Another device's, nonsense, or two that differ: what was kept.
    for (n, usb, text) in [(3, G29, "0"), (3, (1, 2), "900"), (3, G29, "x")] {
        sys.put(n, usb, text);
        r.j.read_ranges();
        assert_eq!(r.j.range_of(key), Some((540, From::Typed)), "{text}");
    }
    sys.put(3, G29, "900");
    sys.put(4, G29, "270");
    r.j.read_ranges();
    assert_eq!(r.j.range_of(key), Some((540, From::Typed)));
    // Nothing was written there.
    let left = std::fs::read_to_string(sys.0.join("sys/class/input/event3/device/device/range")).unwrap();
    assert_eq!(left, "900\n");
}

/// A range typed in, as in files from before it was measured, steers but
/// does not count for force; measured, it does, and is kept as such.
#[test]
fn only_a_range_read_or_measured_counts_for_force() {
    let (mut r, token) = steering();
    let key = token.device;
    let force = |r: &Rig| r.j.wheel_of(&token).unwrap().1.rotation;
    r.j.set_rotation(key, Some(900)).unwrap();
    assert_eq!((r.j.turns(key.model), force(&r)), (Some(900), None));
    r.j.measured(key, &cal::Summary { rotation: Some(900), ..Default::default() });
    assert_eq!(force(&r), Some(900));
    let text = r.j.file.text(r.j.os);
    assert!(text.contains("rotation = 900\nrotation_measured = yes\n"), "{text}");
    let back = DeviceFile::parse(&text, r.j.os).models[&key.model].clone();
    assert!(back.measured && back.rotation == Some(900));
    // The same number again changes nothing; another is only typed.
    r.j.set_rotation(key, Some(900)).unwrap();
    assert_eq!(force(&r), Some(900));
    r.j.set_rotation(key, Some(540)).unwrap();
    assert_eq!(force(&r), None);
}

/// A wheel that had force before this: asked for the step, once a run, and
/// its test is kept.
#[test]
fn a_wheel_that_had_force_is_asked_for_the_step() {
    let (mut r, token) = steering();
    let key = token.device;
    let saved = crate::wheel_force::Saved { on: true, tested: true, ..Default::default() };
    let look = |r: &Rig| r.j.wheel_of(&token).unwrap().1;
    let s = look(&r);
    assert_eq!(r.j.ask_range(&s), None, "it had none");
    r.j.set_wheel(key, saved).unwrap();
    let s = look(&r);
    assert!(r.j.ask_range(&s).unwrap().contains("how far your wheel turns"));
    assert_eq!(r.j.ask_range(&s), None, "once");
    r.j.measured(key, &cal::Summary { rotation: Some(900), ..Default::default() });
    assert_eq!(r.j.wheel_saved(key), saved);
    assert!(!crate::wheel_force::range_unknown(&look(&r)));
}
