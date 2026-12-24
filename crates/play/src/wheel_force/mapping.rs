//! `indy500`'s drive-board bytes as a push and a centring, frame by frame
//! (docs/force-feedback.md, sections 7.3 and 8).

use crate::ff::{SCRAPE_FRAMES, SCRAPE_PAUSE};
use romset::{FfKind, FfProtocol};

/// Centring is dropped after this many frames without a centring byte; frames
/// with a kick don't count.
const CENTRING_FRAMES: u32 = 8;
/// A scrape kicks most frames: after a second of it the kick is weakened, as
/// the rumble is.
const SCRAPE_LEVEL: f32 = 0.6;

#[derive(Default)]
pub struct Indy500 {
    push: f32,
    centring: f32,
    without: u32,
    /// Frames of the scrape so far, and frames since its last kick.
    scrape: u32,
    quiet: u32,
    /// Frames in a row with no byte at all.
    silent: u32,
}

impl Indy500 {
    /// One frame's bytes: the push (-1 left to 1 right) and the centring (0
    /// to 1) to hold.
    pub fn frame(&mut self, cmds: &[u8]) -> (f32, f32) {
        let decoded = cmds.iter().filter_map(|&c| FfProtocol::Indy500.decode(c));
        let (mut kick, mut center) = (None, None);
        for f in decoded {
            match f.kind {
                FfKind::Kick => kick = Some(f.signed()),
                FfKind::Center => center = Some(f.strength),
                _ => {}
            }
        }
        // A frame the game's byte missed keeps the push, one only.
        self.silent = if cmds.is_empty() { self.silent + 1 } else { 0 };
        if self.silent != 1 {
            self.push = kick.unwrap_or(0.0);
        }
        if let Some(c) = center {
            (self.centring, self.without) = (c, 0);
        } else if kick.is_none() {
            self.without = self.without.saturating_add(1);
            if self.without >= CENTRING_FRAMES {
                self.centring = 0.0;
            }
        }
        if kick.is_some_and(|k| k != 0.0) {
            (self.scrape, self.quiet) = (self.scrape.saturating_add(1), 0);
        } else {
            self.quiet = self.quiet.saturating_add(1);
            if self.quiet >= SCRAPE_PAUSE {
                self.scrape = 0;
            } else if self.scrape > 0 {
                self.scrape = self.scrape.saturating_add(1);
            }
        }
        let weak = if self.scrape >= SCRAPE_FRAMES { SCRAPE_LEVEL } else { 1.0 };
        (self.push * weak, self.centring)
    }
}
