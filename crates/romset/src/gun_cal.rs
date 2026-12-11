//! Factory gun calibration for the games that keep it in their EEPROM and
//! write none of their own.
//!
//! `bel` reads its guns' potentiometers through the GUN CALIBRATION values in
//! its EEPROM record. A blank EEPROM gets the game's default record with the
//! guns' stops left at `0xFF`, and the game then draws its crosshair pinned at
//! the lower-left corner whatever the guns read (`docs/games/bel.md`, "Gun
//! calibration"): a cabinet's operator calibrates in the test menu, a player
//! with a mouse never would. So the player starts such a game from a record
//! whose guns are calibrated to the full 0-255 range of the ADC, which is
//! what the manifest's gun ranges assume.

/// One game's record: where it sits in the EEPROM image, how it is summed and
/// which bytes are the guns' lower stops.
struct Record {
    game: &'static str,
    /// Bytes of one copy: the image holds the record twice, back to back.
    copy: usize,
    /// The record as the game writes it into a blank EEPROM, checksum word
    /// first (left 0 here, computed on use), the guns' stops calibrated.
    defaults: &'static [u8],
    /// The magic after the checksum word and the write counter: its offset
    /// and bytes.
    magic: (usize, &'static [u8]),
    /// The guns' lower stops (X, Y of each gun): `0xFF` in a record the game
    /// wrote itself, `0` once calibrated to the ADC's whole range.
    stops: std::ops::Range<usize>,
}

const RECORDS: &[Record] = &[Record {
    game: "bel",
    copy: 64,
    defaults: &[
        0x00, 0x00, 0x01, 0x00, b'L', b'M', b'C', b'!', 0, 0, 0, 1, 1, 1, 0, 1, 1, 0xff, 0xff, 1, 1, 1,
        0, // to 0x16
        0, 0, 0, 0, // the guns' lower stops
        0xff, 0xff, 0xff, 0xff, 0xff, 5, 5, 5, 5, 5, 5, 0, 0,
    ],
    magic: (4, b"LMC!"),
    stops: 23..27,
}];

impl Record {
    /// The checksum word: the 16-bit little-endian words after it, summed
    /// (confirmed against the game's own records, calibrated and not).
    fn sum(&self, copy: &[u8]) -> u16 {
        copy[2..self.defaults.len()]
            .chunks(2)
            .fold(0u16, |a, w| a.wrapping_add(u16::from_le_bytes([w[0], *w.get(1).unwrap_or(&0)])))
    }

    fn valid(&self, copy: &[u8]) -> bool {
        copy.len() >= self.defaults.len()
            && copy[self.magic.0..self.magic.0 + self.magic.1.len()] == *self.magic.1
            && u16::from_le_bytes([copy[0], copy[1]]) == self.sum(copy)
    }

    fn fix(&self, image: &mut [u8]) {
        for n in 0..image.len() / self.copy {
            let copy = &mut image[n * self.copy..(n + 1) * self.copy];
            let sum = self.sum(copy);
            copy[..2].copy_from_slice(&sum.to_le_bytes());
        }
    }
}

/// The EEPROM image a player's game should start from, when that is not
/// `own` (the player's `eeprom.bin`, `None` when there is none): the game's
/// defaults with its guns calibrated for a pointer, when it has none of its
/// own, and `own` with the guns calibrated when it holds the game's
/// uncalibrated stops. `None` where `own` is as it should be (a calibration
/// somebody made in the test menu is never touched) or the game has no such
/// record.
pub fn start_image(game: &str, own: Option<&[u8]>) -> Option<Vec<u8>> {
    let r = RECORDS.iter().find(|r| r.game == game)?;
    let fresh = || {
        let mut image = vec![0xff; 2 * r.copy];
        for n in 0..2 {
            image[n * r.copy..n * r.copy + r.defaults.len()].copy_from_slice(r.defaults);
        }
        r.fix(&mut image);
        image
    };
    let Some(own) = own.filter(|o| o.len() >= 2 * r.copy) else { return Some(fresh()) };
    if !r.valid(&own[..r.copy]) {
        // The game would discard it and write its defaults, calibration blank.
        return Some(fresh());
    }
    if own[r.stops.clone()].iter().any(|&b| b != 0xff) {
        return None;
    }
    let mut image = own.to_vec();
    for n in 0..2 {
        image[n * r.copy + r.stops.start..n * r.copy + r.stops.end].fill(0);
    }
    r.fix(&mut image);
    Some(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bel() -> &'static Record {
        &RECORDS[0]
    }

    #[test]
    fn a_missing_eeprom_starts_calibrated_in_both_copies() {
        let img = start_image("bel", None).unwrap();
        assert_eq!(img.len(), 128);
        assert_eq!(img[..64], img[64..]);
        assert!(bel().valid(&img[..64]));
        assert_eq!(&img[23..27], &[0, 0, 0, 0]);
        assert!(img[40..64].iter().all(|&b| b == 0xff));
    }

    #[test]
    fn the_checksum_is_the_one_the_game_wrote() {
        // The records the game itself saved (header words 0x819D blank,
        // 0x81A0 after GUN CALIBRATION to the full range, which also set
        // the flag byte at 0x26).
        let mut calibrated = start_image("bel", None).unwrap();
        calibrated[38] = 1;
        bel().fix(&mut calibrated);
        assert_eq!(&calibrated[..2], &[0xa0, 0x81]);
        let mut blank = start_image("bel", None).unwrap();
        blank[23..27].fill(0xff);
        bel().fix(&mut blank);
        assert_eq!(&blank[..2], &[0x9d, 0x81]);
    }

    #[test]
    fn an_uncalibrated_eeprom_is_calibrated_and_a_calibrated_one_left_alone() {
        let mut own = start_image("bel", None).unwrap();
        own[23..27].fill(0xff);
        own[64 + 23..64 + 27].fill(0xff);
        bel().fix(&mut own);
        let fixed = start_image("bel", Some(&own)).unwrap();
        assert_eq!(&fixed[23..27], &[0; 4]);
        assert_eq!(fixed[..64], fixed[64..]);
        assert!(bel().valid(&fixed[..64]));
        // What was calibrated (here, to other stops) stays.
        let mut theirs = fixed.clone();
        theirs[23] = 0x20;
        theirs[64 + 23] = 0x20;
        bel().fix(&mut theirs);
        assert_eq!(start_image("bel", Some(&theirs)), None);
        // So does the result of the rule itself.
        assert_eq!(start_image("bel", Some(&fixed)), None);
    }

    #[test]
    fn a_record_the_game_would_discard_is_replaced() {
        assert_eq!(start_image("bel", Some(&[0xff; 128])), start_image("bel", None));
        let mut bad = start_image("bel", None).unwrap();
        bad[30] ^= 1;
        assert_eq!(start_image("bel", Some(&bad)), start_image("bel", None));
    }

    #[test]
    fn other_games_are_not_touched() {
        assert_eq!(start_image("gunblade", None), None);
    }
}
