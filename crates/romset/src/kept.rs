//! The operator settings a game keeps outside its EEPROM, which the player
//! keeps between sessions in a file of their own next to `eeprom.bin`.
//!
//! On the original Model 2 board (`daytona`, `desert`) the settings are a
//! 128-byte record on the I/O board; `vcop` on the same board never writes
//! that record back, only the battery-backed SRAM (below). On other boards a
//! few games keep them in the SRAM at `0x1D00000` (16 KB, all of it kept:
//! the cabinet's battery keeps all of it). `docs/play.md`, "Operator
//! (test) menu".

use crate::{Board, Game, SettingsStore};

/// The SRAM's size in bytes (`Model2Bus` maps 16 KB at `0x1D00000`).
pub const SRAM_BYTES: usize = 0x4000;

/// The I/O board record's size in bytes.
pub const IO_BYTES: usize = 128;

/// Titles whose operator settings are in the backup SRAM (the EEPROM holds
/// none of them, or not all: `sgt24h`'s coin settings). Every title here
/// was seen to write its test-menu settings there and to read them back from
/// `sram.bin` alone (`docs/games/<set>.md`, "Settings persistence").
const SRAM_TITLES: &[&str] = &["vcop2", "vf2", "fvipers", "schamp", "vstriker", "von", "sgt24h"];

/// Titles on the original Model 2 board that change only the backup SRAM
/// and never write the I/O board's record back (`vcop`: it issues the
/// board's load command at power-on and its per-frame command, never the
/// save command, and nothing at `0x1C00200`; `daytona` and `desert` do save
/// it), so the record never changes and only the SRAM holds what the test
/// menu set (`docs/games/vcop.md`, issue #19).
const MODEL2_SRAM_TITLES: &[&str] = &["vcop"];

/// Where a game's settings that aren't in the EEPROM are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    /// The I/O board's 128-byte record (`io-settings.bin`).
    IoBoard,
    /// The backup SRAM (`sram.bin`).
    BackupRam,
}

impl Kept {
    /// The game's store, if it keeps settings outside the EEPROM.
    pub fn of(game: &Game) -> Option<Kept> {
        if game.board == Board::Model2 {
            let sram = MODEL2_SRAM_TITLES.contains(&crate::variants::title_of(game.id));
            return Some(if sram { Kept::BackupRam } else { Kept::IoBoard });
        }
        SRAM_TITLES.contains(&crate::variants::title_of(game.id)).then_some(Kept::BackupRam)
    }

    /// The file's name in the set's data folder.
    pub fn file(self) -> &'static str {
        match self {
            Kept::IoBoard => "io-settings.bin",
            Kept::BackupRam => "sram.bin",
        }
    }

    /// The store the file is loaded into and dumped from.
    pub fn store(self) -> SettingsStore {
        match self {
            Kept::IoBoard => SettingsStore::IoBoard,
            Kept::BackupRam => SettingsStore::BackupRam,
        }
    }

    /// The file's size in bytes.
    pub fn size(self) -> usize {
        match self {
            Kept::IoBoard => IO_BYTES,
            Kept::BackupRam => SRAM_BYTES,
        }
    }

    /// Whether `image` is a file this store can take: its size, and, for a
    /// game whose record the manifest describes (`daytona`, `von`), the
    /// record's checksum as the game itself checks it. A game rejects a
    /// record that fails the checksum and starts from its defaults, so
    /// refusing it here changes nothing the game would have kept.
    pub fn check(self, game: &Game, image: &[u8]) -> Result<(), String> {
        if image.len() != self.size() {
            return Err(format!("{} bytes, not {}", image.len(), self.size()));
        }
        if let Some(play) = crate::games::link_play(game.id).filter(|p| p.settings.store == self.store()) {
            let n = play.settings.size.min(image.len());
            if n == play.settings.size {
                play.settings.crc.check(&image[..n])?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games;

    #[test]
    fn the_games_that_keep_settings_off_the_eeprom() {
        let kept = |id: &str| Kept::of(games::find(id).unwrap());
        for id in ["daytona", "desert"] {
            assert_eq!(kept(id), Some(Kept::IoBoard), "{id}");
        }
        // `vcop` (and its clone) writes only the SRAM: issue #19.
        for id in ["vcop", "vcopa"] {
            assert_eq!(kept(id), Some(Kept::BackupRam), "{id}");
        }
        for id in ["vcop2", "vf2", "fvipers", "schamp", "vstriker", "von", "sgt24h"] {
            assert_eq!(kept(id), Some(Kept::BackupRam), "{id}");
        }
    }

    /// Every title's store as the settings audit observed it.
    #[test]
    fn every_game_has_the_store_observed() {
        let sram = ["vcop", "vcop2", "vf2", "fvipers", "schamp", "vstriker", "von", "sgt24h"];
        let io = ["daytona", "desert"];
        for g in games::ALL {
            let t = crate::variants::title_of(g.id);
            let want = if sram.contains(&t) {
                Some(Kept::BackupRam)
            } else if io.contains(&t) {
                Some(Kept::IoBoard)
            } else {
                None
            };
            assert_eq!(Kept::of(g), want, "{}", g.id);
        }
        for id in ["topskatr", "skisuprg", "stcc", "segawski", "waverunr", "overrev", "hotd", "bel", "srallyc"] {
            assert_eq!(Kept::of(games::find(id).unwrap()), None, "{id}");
        }
    }

    #[test]
    fn a_file_of_the_wrong_size_or_sum_is_refused() {
        let daytona = games::find("daytona").unwrap();
        let play = games::link_play("daytona").unwrap();
        let good = play.settings.image(None, play.role_off, play.settings.record[play.role_off], &[]);
        assert_eq!(Kept::IoBoard.check(daytona, &good), Ok(()));
        assert!(Kept::IoBoard.check(daytona, &good[..100]).is_err());
        let mut bad = good.clone();
        bad[0x20] ^= 1;
        assert!(Kept::IoBoard.check(daytona, &bad).is_err());
        let vf2 = games::find("vf2").unwrap();
        assert!(Kept::BackupRam.check(vf2, &vec![0xff; SRAM_BYTES]).is_ok());
        assert!(Kept::BackupRam.check(vf2, &[0xff; 100]).is_err());
    }
}
