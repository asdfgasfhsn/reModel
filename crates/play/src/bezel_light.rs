//! Bezel lighting (docs/bezels-reference.md, "Bezel lighting"): the strengths each level
//! gives the surround pass's lighting effects (`surround_light.wgsl`), and
//! which level is in force. No GPU in this file.
//!
//! The effects are all drawn from the surround's small copy of the picture,
//! which is eased and change-capped (`surround::ease_params`: the flash
//! limit), so none of them can change faster than the spill can; the
//! strengths here only scale how much of that change reaches the frame, and
//! the room light's whole range is a fraction of the frame's brightness.

use crate::bezel_frame::Lighting;

/// What one level asks of the pass.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Strengths {
    /// The picture's edge colour falling on the frame near the window.
    pub glow: f32,
    /// A blurred, mirrored picture on the frame's glossy parts.
    pub reflection: f32,
    /// A static soft highlight across the glass.
    pub glare: f32,
    /// The frame's overall brightness following the picture's mean.
    pub room: f32,
    /// The frame's lip darkening the picture's edge.
    pub shadow: f32,
    /// The picture's edge colour on the wall beside the frame, on a dark
    /// fill (a wide display): the screen lighting a dim room.
    pub wall: f32,
}

impl Strengths {
    pub const NONE: Strengths = Strengths { glow: 0.0, reflection: 0.0, glare: 0.0, room: 0.0, shadow: 0.0, wall: 0.0 };

    /// The pass's parameters: `lit` (glow, reflection, glare, room), `lit2` (shadow, the dark fill's width (set by the pass), the wall glow).
    pub fn params(&self) -> ([f32; 4], [f32; 4]) {
        ([self.glow, self.reflection, self.glare, self.room], [self.shadow, 0.0, self.wall, 0.0])
    }
}

/// The strengths of a level (Off: none, and no lighting is drawn at all).
pub fn strengths(level: Lighting) -> Strengths {
    match level {
        Lighting::Off => Strengths::NONE,
        // Glow and shadow, and a little of the room light: no glare, no reflection.
        Lighting::Subtle => Strengths { glow: 0.45, reflection: 0.0, glare: 0.0, room: 0.30, shadow: 0.28, wall: 0.18 },
        // All five, moderate.
        Lighting::Cabinet => {
            Strengths { glow: 0.80, reflection: 0.20, glare: 0.10, room: 0.60, shadow: 0.38, wall: 0.38 }
        }
        // A dark room, everything up.
        Lighting::Showroom => {
            Strengths { glow: 1.25, reflection: 0.38, glare: 0.18, room: 1.0, shadow: 0.50, wall: 0.62 }
        }
    }
}

/// The level in force: the player's pick, else the frame's suggestion, else
/// Subtle. Nothing is lit when `lit` is false (no art or strips are drawn, or
/// the picture cannot be copied for the glow).
pub fn effective(picked: Option<Lighting>, suggested: Option<Lighting>, lit: bool) -> Lighting {
    if !lit {
        return Lighting::Off;
    }
    picked.or(suggested).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_grow_and_off_is_nothing() {
        assert_eq!(strengths(Lighting::Off), Strengths::NONE);
        let all: Vec<Strengths> = Lighting::ALL.iter().map(|l| strengths(*l)).collect();
        for w in all.windows(2) {
            let (a, b) = (w[0], w[1]);
            assert!(b.glow > a.glow && b.room > a.room && b.shadow > a.shadow && b.wall > a.wall);
            assert!(b.reflection >= a.reflection && b.glare >= a.glare);
        }
        // Subtle has no glare or reflection (some find them in the way).
        let s = strengths(Lighting::Subtle);
        assert_eq!((s.glare, s.reflection), (0.0, 0.0));
    }

    #[test]
    fn the_players_pick_beats_the_frames_suggestion() {
        assert_eq!(effective(None, None, true), Lighting::Subtle);
        assert_eq!(effective(None, Some(Lighting::Cabinet), true), Lighting::Cabinet);
        assert_eq!(effective(Some(Lighting::Off), Some(Lighting::Cabinet), true), Lighting::Off);
        assert_eq!(effective(Some(Lighting::Showroom), None, false), Lighting::Off);
    }
}
