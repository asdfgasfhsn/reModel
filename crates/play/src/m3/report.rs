//! A Model 3 set's Report a problem: the Model 2 player's (docs/play.md,
//! "Report a problem"; `crate::report`, `crate::menu`'s report pages), the
//! same pages, kinds, files and form. What only the session knows goes
//! into the report's facts as a Model 2 game's does: the set and its
//! title, the save states loaded, the run's pacing (the lines the end of a
//! run prints, [`Session::run_text`]) and the picture when the report was
//! opened ([`Session::played`]); the chips, their SHA-1 and CRC-32 and how
//! they check against the set's list ([`sources`]). The player
//! (`main.rs`, `report_tick`) refreshes them while the pages are open, as
//! over a Model 2 game. No ROM data goes in: the chips' names and hashes.

use super::Session;
use crate::report;

/// The chips the set was read from, as a report lists them
/// (`report::Facts::roms`), made on a thread of its own: their SHA-1 reads
/// each chip again from its zip, which the game's start does not wait for.
pub(super) fn sources(set: model3::rom::Set, borrows: Vec<String>) {
    let title = romset::catalogue::display_name(&set.name);
    let _ = std::thread::Builder::new().name("m3 report".into()).spawn(move || {
        let text = set.sources_text(&title, &borrows);
        report::facts().roms = Some((set.name.clone(), text));
    });
}

impl Session {
    /// The menu's report pages are open (the player refreshes the facts).
    pub fn reporting(&self) -> bool {
        self.menu.reporting()
    }

    /// What a report says of this session (`report::Played`): the set,
    /// the save states loaded, the cheats on now and this session (labels),
    /// the run so far; the picture is `before`'s, taken when the report was
    /// opened.
    pub fn played(&self, before: Option<report::Played>) -> report::Played {
        let set = self.set().to_string();
        let mut pacing = self.run_text().join("\n");
        pacing.push('\n');
        if let Some(l) = &self.perf.log {
            pacing.push('\n');
            pacing.push_str(&l.late_text());
        }
        let defs = romset::pokes::m3_cheats(&set);
        let labels = |names: &[String]| crate::cheats::rows(&defs, &romset::pokes::holds(&defs, names));
        let (on, ever) = {
            let c = self.shared.cheats.lock().unwrap();
            (c.on.clone(), c.ever.clone())
        };
        let cheats_on = labels(&on).into_iter().filter(|r| r.on).map(|r| r.label).collect();
        let cheats_ever = labels(&ever).into_iter().filter(|r| r.on).map(|r| r.label).collect();
        report::Played {
            title: romset::catalogue::display_name(&set),
            states: self.shared.states.lock().unwrap().clone(),
            pacing,
            net: self.shared.net.lock().unwrap().text.as_ref().map(|t| t.1.clone()),
            frame: before.filter(|p| p.game == set).and_then(|p| p.frame),
            game: set,
            kept: self.args.kept.clone(),
            cheats_on,
            cheats_ever,
        }
    }

    /// The picture now as a report's `frame.png`: 640 by 480, as the
    /// window shows it without the menu (or the screen filter, as a save's
    /// thumbnail); None with no picture yet.
    pub fn report_frame_png(&mut self) -> Option<Vec<u8>> {
        let (w, h, rgb) = self.picture_at(640, 480, None, self.small_look()).ok()?;
        Some(::png::encode_rgb(w as usize, h as usize, &rgb))
    }
}
