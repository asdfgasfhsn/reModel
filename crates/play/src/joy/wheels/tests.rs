use super::*;
use std::collections::BTreeMap;

const SHOWN: usize = 40;

#[test]
fn ids_are_unique_and_every_fact_has_a_source() {
    let mut seen = BTreeMap::new();
    for k in TABLE {
        assert_eq!(seen.insert(k.usb, k.name), None, "{:04x}:{:04x} is there twice", k.usb.0, k.usb.1);
        assert!(!k.name.is_empty() && k.name.chars().count() <= SHOWN, "{}", k.name);
        // A drive type is stated with its source or not at all.
        let stated = !matches!(k.drive, Drive::None | Drive::Unknown);
        assert_eq!(stated, k.drive_from.is_some(), "{}", k.name);
        assert_eq!(k.drive == Drive::None, k.kind != Kind::Wheel, "{}", k.name);
        if let Some((degrees, _)) = k.turns {
            assert!(k.kind == Kind::Wheel && (90..=2700).contains(&degrees), "{}", k.name);
        }
        // An id says nothing of a wheel that is still asleep.
        assert!(!k.start_up || k.turns.is_none() && k.kind == Kind::Wheel, "{}", k.name);
        // Only what no program works with is in doubt.
        assert!(!k.loose || !k.id_from.in_use(), "{}", k.name);
    }
}

#[test]
fn the_start_up_ids_are_known_as_such() {
    for usb in
        [(0x046d, 0xc294), (0x046d, 0xc261), (0x046d, 0xc26d), (0x044f, 0xb65d), (0x044f, 0xb664), (0x044f, 0xb691)]
    {
        assert!(known(Some(usb)).is_some_and(|k| k.start_up), "{usb:04x?}");
    }
    assert!(!known(Some((0x046d, 0xc24f))).unwrap().start_up);
}

#[test]
fn a_device_is_named_by_both_its_ids() {
    assert_eq!(known(Some((0x046d, 0xc24f))).unwrap().name, "Logitech G29");
    // (Another maker's product of the same number, and none at all.)
    assert!(known(Some((0x045e, 0xc24f))).is_none());
    assert!(known(None).is_none());
    // An Xbox pad is no wheel; nor what stands in for any device.
    assert!(known(Some((0x045e, 0x028e))).is_none());
    assert!(known(Some((0x1234, 0xbead))).is_none());
}

#[test]
fn hobby_ids_give_a_name_and_no_offer() {
    let mmos = known(Some((0xf055, 0x0ffb))).unwrap();
    assert!(!mmos.offered());
    assert!(known(Some((0x346e, 0x0004))).unwrap().offered());
}
