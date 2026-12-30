//! Screen filters: how the screen shows the finished picture
//! (docs/enhancements.md, "Screen filters"). The values of each built-in are
//! here and nowhere else; the passes are `screen.rs` and `screen.wgsl`.

/// A built-in screen filter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Filter {
    #[default]
    Off,
    ArcadeCrt,
    StudioCrt,
    Lines,
    Pixels,
}

/// The phosphor mask of a CRT filter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mask {
    #[default]
    None,
    Slot,
    Grille,
    Dots,
}

impl Mask {
    pub const ALL: [Mask; 4] = [Mask::None, Mask::Slot, Mask::Grille, Mask::Dots];

    /// The name in settings files.
    pub fn name(self) -> &'static str {
        match self {
            Mask::None => "none",
            Mask::Slot => "slot",
            Mask::Grille => "grille",
            Mask::Dots => "dots",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Mask::None => "None",
            Mask::Slot => "Slot",
            Mask::Grille => "Grille",
            Mask::Dots => "Dots",
        }
    }

    pub fn parse(s: &str) -> Option<Mask> {
        Mask::ALL.into_iter().find(|m| m.name() == s)
    }
}

/// Everything a CRT filter is made of. The first four are the player's to
/// change (0 to 100 and the mask); the rest belong to the filter.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tube {
    pub scanlines: u8,
    pub mask: Mask,
    pub curve: u8,
    pub glow: u8,
    /// How far bright lines spread (1: they merge).
    pub width: f32,
    /// Blur along a line, 1 = one game pixel.
    pub soften: f32,
    pub mask_strength: f32,
    /// The corners' radius with the curve flat, as a share of the height.
    pub corner: f32,
    pub vignette: f32,
}

/// The corners' radius a curve of 100% adds (the corners round with it).
pub(crate) const CORNER_PER_CURVE: f32 = 0.075;

const ARCADE: Tube = Tube {
    scanlines: 80,
    mask: Mask::Slot,
    curve: 40,
    glow: 30,
    width: 0.60,
    soften: 0.60,
    mask_strength: 0.45,
    corner: 0.0,
    vignette: 0.25,
};

const STUDIO: Tube = Tube {
    scanlines: 85,
    mask: Mask::Grille,
    curve: 0,
    glow: 10,
    width: 0.55,
    soften: 0.15,
    mask_strength: 0.30,
    corner: 0.010,
    vignette: 0.0,
};

const LINES: Tube = Tube {
    scanlines: 50,
    mask: Mask::None,
    curve: 0,
    glow: 0,
    width: 0.85,
    soften: 0.0,
    // Only when a mask is chosen by hand.
    mask_strength: 0.30,
    corner: 0.0,
    vignette: 0.0,
};

impl Filter {
    pub const ALL: [Filter; 5] = [Filter::Off, Filter::ArcadeCrt, Filter::StudioCrt, Filter::Lines, Filter::Pixels];

    /// The name in settings files and for `--shader`.
    pub fn name(self) -> &'static str {
        match self {
            Filter::Off => "off",
            Filter::ArcadeCrt => "arcade-crt",
            Filter::StudioCrt => "studio-crt",
            Filter::Lines => "lines-only",
            Filter::Pixels => "game-pixels",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Filter::Off => "Off",
            Filter::ArcadeCrt => "Arcade CRT",
            Filter::StudioCrt => "Studio CRT",
            Filter::Lines => "Lines only",
            Filter::Pixels => "Game pixels",
        }
    }

    pub fn parse(s: &str) -> Option<Filter> {
        Filter::ALL.into_iter().find(|f| f.name() == s)
    }

    /// The CRT filters' values; None for Off and Game pixels, which have
    /// none.
    pub(crate) fn tube(self) -> Option<&'static Tube> {
        match self {
            Filter::ArcadeCrt => Some(&ARCADE),
            Filter::StudioCrt => Some(&STUDIO),
            Filter::Lines => Some(&LINES),
            Filter::Off | Filter::Pixels => None,
        }
    }
}

/// The filter as drawn: which one, and the values the player may change
/// (unused by Off and Game pixels, and 0 there).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ScreenFilter {
    pub filter: Filter,
    /// How dark the gap between two lines is, 0 to 100.
    pub scanlines: u8,
    pub mask: Mask,
    /// How far the picture bulges, 0 (flat) to 100.
    pub curve: u8,
    /// Light spread in the glass, 0 to 100.
    pub glow: u8,
    /// Flat with square corners, whatever the tube's shape (a light gun's
    /// border stands against the picture's edge).
    pub square: bool,
}

impl ScreenFilter {
    pub const OFF: ScreenFilter =
        ScreenFilter { filter: Filter::Off, scanlines: 0, mask: Mask::None, curve: 0, glow: 0, square: false };

    /// `filter` with its own values.
    pub fn of(filter: Filter) -> ScreenFilter {
        match filter.tube() {
            Some(t) => {
                let (scanlines, mask, curve, glow) = (t.scanlines, t.mask, t.curve, t.glow);
                ScreenFilter { filter, scanlines, mask, curve, glow, square: false }
            }
            None => ScreenFilter { filter, ..ScreenFilter::OFF },
        }
    }

    pub fn is_off(&self) -> bool {
        self.filter == Filter::Off
    }

    /// The tube's shape as drawn (`curve.wgsl`): the curve, 0 to 1, and the
    /// corners' radius as a share of the height. (0, 0) without a tube.
    pub fn curve_and_corner(&self) -> (f32, f32) {
        let Some(t) = self.filter.tube().filter(|_| !self.square) else { return (0.0, 0.0) };
        let curve = self.curve.min(100) as f32 / 100.0;
        (curve, t.corner + CORNER_PER_CURVE * curve)
    }
}
