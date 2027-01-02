//! Settings kept between runs, and where the player keeps its files.
//!
//! Run from the reModel source tree (an `out/` directory in the current
//! directory), files go under `out/` next to the other per-game output;
//! otherwise in the platform's data folder: `$XDG_DATA_HOME/remodel`
//! (`~/.local/share/remodel`) on Linux, `~/Library/Application
//! Support/remodel` on macOS, `%APPDATA%\remodel` on Windows.
//!
//! A game's settings ([`GameSettings`]: sound mix, display, speed, smooth
//! motion, run-ahead, anti-aliasing, temporal anti-aliasing and its
//! stipple, depth buffer, smooth shading, its crease angle and finer
//! levels, texture
//! pack and its filtering, material maps and their rule, geometrizer, and
//! the picture preset that sets many of them) come in layers, lowest first: the
//! built-in defaults, the defaults for all games (`play-settings.txt`), the
//! game's board family, board revision and cabinet kind
//! (`scopes/<name>.txt`: `romset::scopes`), the game's own
//! (`<set>/settings.txt`) and the command line (this run only). The browser
//! build (`crates/web/settings.js`) keeps the two middle ones only. A layer
//! keeps only what it sets, so changing the defaults for all games reaches
//! every game that hasn't set its own.

use crate::controls::{Curve, Response, Tuning};
use model2::enhance::TexFilter;
use romset::bindings::profile::Profile;
use romset::scopes::Scope;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

mod keep;
pub mod scoped;

/// The picture presets, shown to players as picture styles (`Preset::label`):
/// a choice of the rows that change how the game looks (and, with Enhanced,
/// moves). Custom is any other combination.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Preset {
    /// Everything that changes the picture off: the arcade look.
    #[default]
    Original,
    /// 4x multisampling and mipmapped texture filtering only.
    Sharp,
    /// Shown as "Smooth modern". Per game (`romset::Recommended`): what its
    /// documentation says is right for it, with smooth motion and
    /// run-ahead. Kept in files as `enhanced`.
    Enhanced,
    /// Sharp, smooth-lit and drawn as a comic: ink outlines, toon lighting
    /// in bands and halftone dots in the shadows (`model2::look`, the
    /// default look, or the texture pack's `look.txt`).
    Comic,
    Custom,
}

impl Preset {
    /// Every preset, in the order the menu offers them.
    pub const ALL: [Preset; 5] = [Preset::Original, Preset::Sharp, Preset::Enhanced, Preset::Comic, Preset::Custom];

    /// The style's name for players ("Smooth modern" for Enhanced).
    pub fn label(self) -> &'static str {
        match self {
            Preset::Original => "Arcade original",
            Preset::Sharp => "Sharp",
            Preset::Enhanced => "Smooth modern",
            Preset::Comic => "Comic",
            Preset::Custom => "Custom",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Preset::Original => "original",
            Preset::Sharp => "sharp",
            Preset::Enhanced => "enhanced",
            Preset::Comic => "comic",
            Preset::Custom => "custom",
        }
    }

    pub fn parse(s: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.name() == s)
    }
}

/// The rows a preset describes the picture by: a preset matches when all
/// of them are what it sets. Changing one of them under a preset makes it
/// Custom. (The texture pack is not one: it is the player's own, and a
/// style neither turns it off nor becomes Custom by it.)
pub const PICTURE_KEYS: [&str; 14] = [
    "aa",
    "temporal",
    "stipple",
    "depth",
    "shading",
    "crease",
    "shading_fine",
    "shading_balance",
    "tex_filter",
    "materials",
    "materials_relief",
    "bloom",
    "look",
    "look_tuning",
];

/// The rows choosing a preset sets: the picture's, smooth motion and
/// run-ahead (the last two don't count against a preset matching).
pub const PRESET_KEYS: [&str; 16] = [
    "aa",
    "temporal",
    "stipple",
    "depth",
    "shading",
    "crease",
    "shading_fine",
    "shading_balance",
    "tex_filter",
    "materials",
    "materials_relief",
    "bloom",
    "look",
    "look_tuning",
    "smooth",
    "run_ahead",
];

/// The Aspect row: the shape the game's picture is drawn at in a window
/// (docs/bezels-reference.md, "Picture shapes and ultra-wide displays"). Kept
/// in the `wide` key: `true` is Fit, `false` is 4:3 (as in every earlier
/// build) and `16:9` is the newer choice. A 0.21.x build does not know `16:9`,
/// logs the line and ignores it, so it uses the value from the layer below (a
/// scope, the all-games settings or the default, which is Fit).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Aspect {
    /// The window's own shape, from 4:3 to 32:9: the game drawn wider than its frame.
    #[default]
    Fit,
    /// The original 4:3.
    Four3,
    /// The window's own shape up to 16:9; a wider window has the picture at 16:9, centred,
    /// with the sides drawn as beside a 4:3 picture.
    Wide169,
}

impl Aspect {
    /// The value in the settings files (`wide = ...`) and `--aspect`'s argument.
    pub fn name(self) -> &'static str {
        match self {
            Aspect::Fit => "true",
            Aspect::Four3 => "false",
            Aspect::Wide169 => "16:9",
        }
    }

    /// `true`/`false` (and `fit`, `4:3`) as the files and `--aspect` write them, and `16:9`.
    pub fn parse(v: &str) -> Option<Aspect> {
        match v.trim() {
            "true" | "fit" => Some(Aspect::Fit),
            "false" | "4:3" => Some(Aspect::Four3),
            "16:9" => Some(Aspect::Wide169),
            _ => None,
        }
    }

    /// The game is drawn wider than 4:3 for some windows (the HUD position row applies).
    pub fn wide(self) -> bool {
        self != Aspect::Four3
    }

    /// The shape of the picture in a window of shape `window` (width over height):
    /// `lo` to `hi` is the widest the game's view goes (4:3 to 32:9).
    pub fn picture(self, window: f32, lo: f32, hi: f32) -> f32 {
        match self {
            Aspect::Fit => bezel::layout::AspectRule::Fit,
            Aspect::Four3 => bezel::layout::AspectRule::Four3,
            Aspect::Wide169 => bezel::layout::AspectRule::Wide169,
        }
        .picture(window, lo, hi)
    }
}

/// The Picture page's bezel rows: the frame (or the cabinet's art), what to
/// do when the picture is shaped unlike it, the edge glow and the lighting.
/// The player's, whatever the style.
pub const BEZEL_KEYS: [&str; 6] = ["bezel", "bezel_frame", "bezel_wide", "bezel_fill", "edge_glow", "lighting"];

/// The rows that are the player's, whatever the style: the render
/// resolution (what the GPU can do) and the Picture page's Screen section,
/// brightness, gamma and black level (`gpu::Quality`). Not in
/// `PICTURE_KEYS` or `PRESET_KEYS`: changing them leaves the style as it
/// is, and choosing a style leaves them.
pub const SCREEN_KEYS: [&str; 4] = ["render", "brightness", "gamma", "black_level"];

/// A `gamma` setting: 0.80 to 1.40 in steps of 0.05, as hundredths.
pub fn parse_gamma(v: &str) -> Option<u8> {
    let x = v.trim().parse::<f32>().ok()?;
    let n = (x * 100.0).round();
    ((80.0..=140.0).contains(&n) && n as i32 % 5 == 0 && (x * 100.0 - n).abs() < 0.01).then_some(n as u8)
}

/// The screen filter's keys: `shader` (which one), then each CRT filter's
/// controls, kept when another filter is chosen and back. Saved as one thing
/// by the Screen filter row.
macro_rules! filter_keys {
    ($name:literal) => {
        [
            concat!("shader.", $name, ".scanlines"),
            concat!("shader.", $name, ".mask"),
            concat!("shader.", $name, ".curve"),
            concat!("shader.", $name, ".glow"),
        ]
    };
}

/// The filters with controls, and the keys of each: scanlines, mask, curve,
/// screen glow.
pub const TUNED_FILTERS: [(gpu::Filter, [&str; 4]); 3] = [
    (gpu::Filter::ArcadeCrt, filter_keys!("arcade-crt")),
    (gpu::Filter::StudioCrt, filter_keys!("studio-crt")),
    (gpu::Filter::Lines, filter_keys!("lines-only")),
];

/// `shader` and the keys of `filter`'s controls: what the Screen filter row
/// stands for while `filter` is chosen.
pub fn filter_row_keys(filter: gpu::Filter) -> &'static [&'static str] {
    static ROWS: std::sync::OnceLock<Vec<(gpu::Filter, Vec<&'static str>)>> = std::sync::OnceLock::new();
    let rows = ROWS.get_or_init(|| {
        let keys = |k: &[&'static str; 4]| std::iter::once("shader").chain(*k).collect();
        TUNED_FILTERS.iter().map(|(f, k)| (*f, keys(k))).collect()
    });
    rows.iter().find(|r| r.0 == filter).map_or(&["shader"], |r| r.1.as_slice())
}

/// The key of control `n` (0 to 3) of `filter`, if it has controls.
pub fn filter_key(filter: gpu::Filter, n: usize) -> Option<&'static [&'static str]> {
    filter_row_keys(filter).get(1 + n..2 + n)
}

/// Which filter and which control `key` is.
fn filter_control(key: &str) -> Option<(usize, usize)> {
    TUNED_FILTERS.iter().enumerate().find_map(|(f, t)| t.1.iter().position(|k| *k == key).map(|n| (f, n)))
}

/// What the player changed of one CRT filter (scanlines, mask as its place
/// in `gpu::Mask::ALL`, curve, glow); None: the filter's own.
pub type FilterTuning = [Option<u8>; 4];

fn tuning_get(t: &FilterTuning, n: usize) -> String {
    match t[n] {
        None => "auto".to_string(),
        Some(m) if n == 1 => gpu::Mask::ALL[m as usize].name().to_string(),
        Some(v) => v.to_string(),
    }
}

fn tuning_set(t: &mut FilterTuning, n: usize, v: &str) -> bool {
    let v = v.trim();
    let value = match n {
        1 => gpu::Mask::parse(v).map(|m| m as u8),
        _ => v.parse::<u8>().ok().filter(|n| *n <= 100),
    };
    let ok = v == "auto" || value.is_some();
    if ok {
        t[n] = value;
    }
    ok
}

/// A whole number within `range`.
fn percent_in(v: &str, range: std::ops::RangeInclusive<u8>) -> Option<u8> {
    v.trim().parse().ok().filter(|n| range.contains(n))
}

/// A game aimed at the screen with a light gun.
pub fn light_guns(game: &romset::Game) -> bool {
    !game.controls.guns.is_empty()
}

/// The settings a game is played with.
#[derive(Clone, Debug, PartialEq)]
pub struct GameSettings {
    /// The picture preset. The rows it sets are kept in the fields below;
    /// a preset is stored as itself, not as its rows (`Settings::edit`).
    pub preset: Preset,
    /// Mix in dB: sound board (effects, announcer), music board.
    pub sfx_db: f32,
    pub music_db: f32,
    pub hud_edges: bool,
    /// The picture's shape: fit the window (the game wider than its 4:3
    /// frame), 4:3 (with the bezel beside it if `bezel`) or 16:9 (key `wide`).
    pub aspect: Aspect,
    /// The game's bezel: the player's frame (`bezel_frame`) or the built-in
    /// art beside a 4:3 picture in a wider window. False: none (Off).
    pub bezel: bool,
    /// The frame the player picked, a file name in the bezels folder; empty
    /// for Auto (the lookup by set, kind, board).
    pub bezel_frame: String,
    /// What a frame does for a picture shaped unlike its window.
    pub bezel_wide: crate::bezel_frame::Wide,
    /// What fills the sides of an ultra-wide display beside a frame held at
    /// its stretch limit; None: the frame's own `wide`, else the default.
    pub bezel_fill: Option<crate::bezel_frame::Fill>,
    /// Edge glow: the game's own picture carried outwards (the spill, and
    /// the streaks a frame's sidecar adds), behind any frame.
    pub edge_glow: crate::surround::Glow,
    /// How strongly the frame is lit by the picture; None: the frame's own
    /// suggestion (its sidecar), else Subtle (`bezel_light`).
    pub lighting: Option<crate::bezel_frame::Lighting>,
    pub exact: bool,
    /// Smooth motion (`model2::smooth`; the native geometrizer only).
    pub smooth: bool,
    /// Frames shown ahead of the game (`model2::runahead`), 0 for none.
    pub run_ahead: u32,
    /// Anti-aliasing: samples a pixel (multisampling), 0 for none; 4 or 8,
    /// the GPU's own limit applying (docs/enhancements.md).
    pub aa: u32,
    /// Temporal anti-aliasing (`gpu::Quality::temporal`). Needs the native
    /// geometrizer (motion data comes from smooth motion's recording);
    /// multisampling is off while it's on. Older files and flags set it
    /// with a render scale as one value (`temporal = 67`): that is `render`
    /// as well now.
    pub temporal: bool,
    /// How many pixels the 3D layer is drawn with (`gpu::Quality::render`),
    /// with temporal smoothing or without.
    pub render: gpu::RenderRes,
    /// With temporal on: keep the games' checkerboard (screen door)
    /// translucency as a pattern, rather than an even 50% blend.
    pub stipple_keep: bool,
    /// Depth buffer for the 3D layer instead of the game's draw order.
    pub depth: bool,
    /// Smooth shading (`gpu::Quality::shading`, `model2::light`): flat
    /// (the game's own, one brightness a polygon), vertex or pixel (drawn
    /// as vertex with the chip geometrizer). Not forced off by the chip:
    /// it works from the polygon stream alone.
    pub shading: gpu::Shading,
    /// Smooth shading's crease angle in degrees (faces meeting at more
    /// keep a hard edge; 0: nothing smoothed), or `gpu::CREASE_AUTO`: the
    /// game's own (`romset::Shading::crease`). By flag or file only.
    pub crease: u8,
    /// Smooth shading's finer levels (`gpu::Quality::shading_fine`): a lit
    /// pixel blends the two colour columns around its brightness instead
    /// of the game's 64 levels (no banding on large smooth surfaces).
    pub shading_fine: bool,
    /// Smooth shading's brightness balance (`gpu::Quality::shading_balance`,
    /// on by default): one brightness offset per smooth surface keeps its
    /// mean the game's; off, bumpy surfaces come out brighter.
    pub shading_balance: bool,
    /// Draw the game's texture pack (`<data dir>/<set>/texpack/`, or
    /// `--texture-pack`) over its own textures.
    pub pack: bool,
    /// Filtering of texture pack images: off, mipmaps, or mipmaps with
    /// anisotropic filtering (no effect without a pack).
    pub tex_filter: TexFilter,
    /// Material maps (`gpu::Quality::materials`, off by default): the
    /// pack's normal maps change the brightness of surfaces the game lit
    /// with the exact lighting layer. Needs the texture pack on (and one
    /// with maps) and the native geometrizer; independent of `shading`.
    pub materials: bool,
    /// How material maps change brightness (`gpu::Relief`): relief at a
    /// strength (2 by default), or the faithful rule (`off`).
    pub materials_relief: gpu::Relief,
    /// Bloom (`gpu::Quality::bloom`): strength in percent, 0 for none. The
    /// bright parts of the 3D layer glow; GPU only, never part of a preset
    /// but Original's "off".
    pub bloom: u8,
    /// The screen filter (`gpu::Quality::filter`): a pass over the finished
    /// picture; GPU only. Not part of a style.
    pub shader: gpu::Filter,
    /// The controls changed by hand, of each of [`TUNED_FILTERS`].
    pub shader_tuning: [FilterTuning; 3],
    /// The Screen section (`gpu::Quality::brightness`): -5 to 5, 0 the
    /// default.
    pub brightness: i8,
    /// Gamma in hundredths (`gpu::Quality::gamma`): 80 to 140 in steps of
    /// 5, 100 the default.
    pub gamma: u8,
    /// Black level (`gpu::Quality::black_level`): 0, 32 or 64.
    pub black_level: u8,
    /// Take the floor off the 3D colours that the game's own tables sit on
    /// (`gpu::Quality::table_black`), where they are a clean ramp over one.
    /// On by default; off is the tables as they are. Not part of a style.
    pub table_black: bool,
    /// Show a light-gun game's white flash on a shot, as the arcade does
    /// (`romset::games::trigger_flash`; `Model2Bus::hide_trigger_flash`). Not
    /// part of a style.
    pub trigger_flash: bool,
    /// A white border round a light-gun game's picture with black outside it,
    /// for camera guns (`gunborder`); its width in percent of the window's
    /// height and its brightness in percent of white. Not part of a style.
    pub gun_border: bool,
    pub gun_border_width: u8,
    pub gun_border_light: u8,
    /// Panels beside a game's own border in a wide picture, for the games
    /// that have them (`model2::panels`). Off, such a game is 4:3 unless its
    /// own settings say otherwise. Not part of a style.
    pub side_panels: bool,
    /// The look (`model2::look`, `gpu::Renderer::set_look`): ink outlines,
    /// toon lighting and halftone, from the texture pack's `look.txt` when
    /// the pack is on and has one, else `<data dir>/<set>/look.txt`, else
    /// the built-in Comic defaults. GPU only.
    pub look: bool,
    /// The look's parameters changed in the Advanced page (`name=value`
    /// over the look file's): the look is tuned live and the changes are
    /// kept; a file edit keeps showing through the parameters not changed.
    pub look_tuning: std::collections::BTreeMap<String, String>,
    /// The geometrizer on its chip (the game's own program) rather than
    /// the native implementation. Applies when the game starts.
    pub geo_chip: bool,
    /// Observe the game into the catalogue as it is played
    /// (`model2::catalogue`, docs/play.md "Catalogue"): applies when the
    /// game starts. Never part of a preset.
    pub catalogue: bool,
    /// Link play (same screen, docs/play.md): how the views are laid out in
    /// the window, and what the machines' sound does.
    pub link_layout: crate::link::Layout,
    pub link_audio: crate::link::Audio,
    /// Which views draw the texture pack in link play (needs the pack on).
    pub link_pack: crate::link::PackViews,
    /// The game's own FREE PLAY coin setting (docs/play.md, "Free play"): applies
    /// when the game starts, for the games that have it.
    pub free_play: crate::link::FreePlay,
    /// The input delay D of a network game this machine hosts (docs/play.md, "Network link
    /// play"): 0 follows the network (Automatic), 1 to 6 pins it. Takes effect when the
    /// host starts the game; a joiner takes the host's.
    pub net_delay: u8,
    /// The dead zone, sensitivity and curve of the sticks and of the
    /// triggers (the Controls page). The defaults read as they always did.
    pub tuning: Tuning,
    /// A wheel's tuning (`wheel_dead`, `wheel_curve`, `steer_lock`).
    pub wheel: crate::joy::WheelTuning,
    /// `stick_aim = point`: a gamepad's stick points a light gun's
    /// crosshair (it is where the stick is); `move`: the stick moves it.
    pub stick_point: bool,
    /// The crosshairs drawn where sticks aim guns (`crosshair`,
    /// `crosshair_size`, `crosshair_1`, `crosshair_2`).
    pub sights: crate::sight::Sights,
    /// `gear_lever = gate`: a real H gate, in neutral when no gear is held
    /// (`latch`: a gear pressed stays in).
    pub gear_gate: bool,
    /// Controller rumble from the game's force feedback commands (off by
    /// default; docs/force-feedback.md) and its strength in percent
    /// (`None`: by the controller's family, `ff::FAMILY_GAINS`).
    pub force_feedback: crate::ff::Mode,
    pub ff_gain: Option<u8>,
}

impl Default for GameSettings {
    fn default() -> Self {
        GameSettings {
            preset: Preset::Original,
            sfx_db: model2::audio::DEFAULT_MIX.0,
            music_db: model2::audio::DEFAULT_MIX.1,
            hud_edges: true,
            aspect: Aspect::Fit,
            bezel: true,
            bezel_frame: String::new(),
            bezel_wide: Default::default(),
            bezel_fill: None,
            edge_glow: Default::default(),
            lighting: None,
            exact: false,
            smooth: false,
            run_ahead: 0,
            aa: 0,
            temporal: false,
            render: gpu::RenderRes::Screen,
            stipple_keep: false,
            depth: false,
            shading: gpu::Shading::Flat,
            crease: gpu::CREASE_AUTO,
            shading_fine: false,
            shading_balance: true,
            pack: false,
            tex_filter: TexFilter::Off,
            materials: false,
            materials_relief: gpu::Relief::default(),
            bloom: 0,
            shader: gpu::Filter::Off,
            shader_tuning: Default::default(),
            brightness: 0,
            gamma: 100,
            black_level: 0,
            table_black: true,
            trigger_flash: true,
            gun_border: false,
            gun_border_width: 2,
            gun_border_light: 100,
            side_panels: true,
            look: false,
            look_tuning: Default::default(),
            geo_chip: false,
            catalogue: false,
            link_layout: Default::default(),
            link_pack: Default::default(),
            link_audio: Default::default(),
            free_play: Default::default(),
            net_delay: 0,
            tuning: Tuning::default(),
            wheel: Default::default(),
            stick_point: false,
            sights: crate::sight::Sights::default(),
            gear_gate: false,
            force_feedback: Default::default(),
            ff_gain: None,
        }
    }
}

/// Every game setting's key, in the order the panels show them.
pub const KEYS: [&str; 83] = [
    "preset",
    "wide",
    "bezel",
    "bezel_frame",
    "bezel_wide",
    "bezel_fill",
    "edge_glow",
    "lighting",
    "hud_edges",
    "exact",
    "smooth",
    "run_ahead",
    "aa",
    "render",
    "temporal",
    "stipple",
    "depth",
    "shading",
    "crease",
    "shading_fine",
    "shading_balance",
    "pack",
    "tex_filter",
    "materials",
    "materials_relief",
    "bloom",
    "shader",
    "shader.arcade-crt.scanlines",
    "shader.arcade-crt.mask",
    "shader.arcade-crt.curve",
    "shader.arcade-crt.glow",
    "shader.studio-crt.scanlines",
    "shader.studio-crt.mask",
    "shader.studio-crt.curve",
    "shader.studio-crt.glow",
    "shader.lines-only.scanlines",
    "shader.lines-only.mask",
    "shader.lines-only.curve",
    "shader.lines-only.glow",
    "brightness",
    "gamma",
    "black_level",
    "table_black",
    "trigger_flash",
    "gun_border",
    "gun_border_width",
    "gun_border_light",
    "side_panels",
    "look",
    "look_tuning",
    "sfx_db",
    "music_db",
    "geo",
    "catalogue",
    "link_layout",
    "link_audio",
    "link_pack",
    "free_play",
    "net_delay",
    "stick_dead",
    "stick_sens",
    "stick_curve",
    "pedal_dead",
    "pedal_sens",
    "pedal_curve",
    "steer_dead",
    "steer_sens",
    "steer_curve",
    "steer_smooth",
    "steer_feel",
    "steer_turn",
    "steer_back",
    "wheel_dead",
    "wheel_curve",
    "steer_lock",
    "gear_lever",
    "stick_aim",
    "crosshair",
    "crosshair_size",
    "crosshair_1",
    "crosshair_2",
    "force_feedback",
    "ff_gain",
];

/// The anti-aliasing levels (samples a pixel; 0 is off).
pub const AA_LEVELS: [u32; 3] = [0, 4, 8];

/// The texture filter settings (label, value), most anisotropy last.
const TEX_FILTERS: [(&str, &str); 6] =
    [("Off", "off"), ("Mip", "mip"), ("2x", "2"), ("4x", "4"), ("8x", "8"), ("16x", "16")];

/// The texture filter settings a GPU allowing anisotropic filtering up to
/// `max_anisotropy` times (`gpu::max_anisotropy`) can use.
pub fn tex_filters(max_anisotropy: u8) -> &'static [(&'static str, &'static str)] {
    let n = TEX_FILTERS.iter().take_while(|f| f.1.parse::<u8>().map_or(true, |n| n <= max_anisotropy)).count();
    &TEX_FILTERS[..n]
}

/// Most frames the player runs ahead.
pub const MAX_RUN_AHEAD: u32 = 3;

impl GameSettings {
    /// What is drawn round the picture, the frame (Frame not Off) and the
    /// edge glow (`surround::Mode`), when the frame in use does
    /// (`frame_layers`) or does not declare surround layers: Edge glow Auto
    /// follows it.
    pub fn surround_for(&self, frame_layers: bool) -> crate::surround::Mode {
        crate::surround::Mode::of(self.bezel, self.edge_glow.on(frame_layers))
    }

    /// Setting `key` as text (as the files keep it).
    pub fn get(&self, key: &str) -> String {
        match key {
            "preset" => self.preset.name().to_string(),
            "sfx_db" => self.sfx_db.to_string(),
            "music_db" => self.music_db.to_string(),
            "hud_edges" => self.hud_edges.to_string(),
            "wide" => self.aspect.name().to_string(),
            "bezel" => self.bezel.to_string(),
            "bezel_frame" => self.bezel_frame.clone(),
            "bezel_wide" => self.bezel_wide.name().to_string(),
            "bezel_fill" => self.bezel_fill.map_or("auto", crate::bezel_frame::Fill::name).to_string(),
            "edge_glow" => self.edge_glow.name().to_string(),
            "lighting" => self.lighting.map_or("auto", crate::bezel_frame::Lighting::name).to_string(),
            "exact" => self.exact.to_string(),
            "smooth" => self.smooth.to_string(),
            "run_ahead" => self.run_ahead.to_string(),
            "aa" => self.aa.to_string(),
            "render" => self.render.name(),
            "temporal" => if self.temporal { "on" } else { "off" }.to_string(),
            "stipple" => if self.stipple_keep { "keep" } else { "blend" }.to_string(),
            "depth" => self.depth.to_string(),
            "shading" => self.shading.name().to_string(),
            "crease" => match self.crease {
                gpu::CREASE_AUTO => "auto".to_string(),
                n => n.to_string(),
            },
            "shading_fine" => self.shading_fine.to_string(),
            "shading_balance" => self.shading_balance.to_string(),
            "pack" => self.pack.to_string(),
            "tex_filter" => self.tex_filter.to_string(),
            "materials" => self.materials.to_string(),
            "materials_relief" => self.materials_relief.name(),
            "bloom" => match self.bloom {
                0 => "off".to_string(),
                n => n.to_string(),
            },
            "shader" => self.shader.name().to_string(),
            "brightness" => self.brightness.to_string(),
            "gamma" => format!("{:.2}", self.gamma as f32 / 100.0),
            "black_level" => self.black_level.to_string(),
            "table_black" => self.table_black.to_string(),
            "trigger_flash" => self.trigger_flash.to_string(),
            "gun_border" => self.gun_border.to_string(),
            "gun_border_width" => self.gun_border_width.to_string(),
            "gun_border_light" => self.gun_border_light.to_string(),
            "side_panels" => self.side_panels.to_string(),
            "look" => self.look.to_string(),
            "look_tuning" => self.look_tuning.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(","),
            "geo" => if self.geo_chip { "chip" } else { "native" }.to_string(),
            "catalogue" => self.catalogue.to_string(),
            "link_layout" => self.link_layout.name().to_string(),
            "link_audio" => self.link_audio.name().to_string(),
            "link_pack" => self.link_pack.name(),
            "free_play" => self.free_play.name().to_string(),
            "net_delay" => match self.net_delay {
                0 => "auto".to_string(),
                n => n.to_string(),
            },
            "stick_dead" => self.tuning.stick.dead.to_string(),
            "stick_sens" => self.tuning.stick.sens.to_string(),
            "stick_curve" => self.tuning.stick.curve.name().to_string(),
            "pedal_dead" => self.tuning.pedal.dead.to_string(),
            "pedal_sens" => self.tuning.pedal.sens.to_string(),
            "pedal_curve" => self.tuning.pedal.curve.name().to_string(),
            "steer_dead" => self.tuning.steer.dead.to_string(),
            "steer_sens" => self.tuning.steer.sens.to_string(),
            "steer_curve" => self.tuning.steer.curve.name().to_string(),
            "steer_smooth" => self.tuning.smooth.name().to_string(),
            "steer_feel" => self.tuning.feel.name().to_string(),
            "steer_turn" => self.tuning.turn.to_string(),
            "wheel_dead" => self.wheel.dead.to_string(),
            "wheel_curve" => self.wheel.curve.name().to_string(),
            "steer_lock" => self.wheel.lock.to_string(),
            "gear_lever" => if self.gear_gate { "gate" } else { "latch" }.to_string(),
            "steer_back" => self.tuning.back.to_string(),
            "stick_aim" => if self.stick_point { "point" } else { "move" }.to_string(),
            "crosshair" => self.sights.on.to_string(),
            "crosshair_size" => self.sights.size.to_string(),
            "crosshair_1" => self.sights.colours[0].name().to_string(),
            "crosshair_2" => self.sights.colours[1].name().to_string(),
            "force_feedback" => self.force_feedback.name().to_string(),
            "ff_gain" => self.ff_gain.map_or("auto".to_string(), |n| n.to_string()),
            _ => filter_control(key).map_or_else(String::new, |(f, n)| tuning_get(&self.shader_tuning[f], n)),
        }
    }

    /// Set `key` from text; false (and unchanged) if it isn't a setting or
    /// the value doesn't parse.
    pub fn set(&mut self, key: &str, v: &str) -> bool {
        let flag = |v: &str| match v {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        };
        let dead = |v: &str| v.parse::<u8>().ok().filter(|n| *n <= Response::MAX_DEAD);
        let sens = |v: &str| v.parse::<u8>().ok().filter(|n| Response::SENS.contains(n));
        let rate = |v: &str| v.parse::<u8>().ok().filter(|n| *n <= crate::steer::MAX_RATE);
        let db = |v: &str| v.parse::<f32>().ok().filter(|x| x.is_finite()).map(|x| x.clamp(-40.0, 24.0));
        match key {
            "preset" => Preset::parse(v).map(|p| self.preset = p).is_some(),
            "sfx_db" => db(v).map(|x| self.sfx_db = x).is_some(),
            "music_db" => db(v).map(|x| self.music_db = x).is_some(),
            "hud_edges" => flag(v).map(|x| self.hud_edges = x).is_some(),
            "wide" => Aspect::parse(v).map(|x| self.aspect = x).is_some(),
            // `on` and `auto` are the Auto row, `off` the Off row.
            "bezel" => match v {
                "true" | "on" | "auto" => {
                    self.bezel = true;
                    true
                }
                "false" | "off" => {
                    self.bezel = false;
                    true
                }
                _ => false,
            },
            "bezel_frame" => {
                let ok = v.trim().is_empty() || crate::bezel_frame::pick_ok(v.trim());
                if ok {
                    self.bezel_frame = v.trim().to_string();
                }
                ok
            }
            "bezel_wide" => crate::bezel_frame::Wide::parse(v).map(|w| self.bezel_wide = w).is_some(),
            "bezel_fill" => match v.trim() {
                "auto" => {
                    self.bezel_fill = None;
                    true
                }
                v => crate::bezel_frame::Fill::parse(v).map(|f| self.bezel_fill = Some(f)).is_some(),
            },
            "edge_glow" => crate::surround::Glow::parse(v).map(|x| self.edge_glow = x).is_some(),
            "lighting" => match v.trim() {
                "auto" => {
                    self.lighting = None;
                    true
                }
                v => crate::bezel_frame::Lighting::parse(v).map(|l| self.lighting = Some(l)).is_some(),
            },
            "exact" => flag(v).map(|x| self.exact = x).is_some(),
            "smooth" => flag(v).map(|x| self.smooth = x).is_some(),
            "run_ahead" => v.parse::<u32>().ok().filter(|n| *n <= MAX_RUN_AHEAD).map(|n| self.run_ahead = n).is_some(),
            "aa" => v.parse::<u32>().ok().filter(|n| AA_LEVELS.contains(n)).map(|n| self.aa = n).is_some(),
            "render" => gpu::RenderRes::parse(v).map(|r| self.render = r).is_some(),
            // The older form: on or off, and with a number the render scale
            // as well (`temporal = 67`; `taa` and 100 are the screen's own).
            "temporal" => gpu::Quality::parse_temporal(v)
                .map(|n| {
                    self.temporal = n > 0;
                    match (v, n) {
                        ("on", _) | (_, 0) => {}
                        (_, 100) => self.render = gpu::RenderRes::Screen,
                        (_, n) => self.render = gpu::RenderRes::Percent(n),
                    }
                })
                .is_some(),
            "stipple" => gpu::Stipple::parse(v).map(|s| self.stipple_keep = s == gpu::Stipple::Keep).is_some(),
            "depth" => flag(v).map(|x| self.depth = x).is_some(),
            "shading" => gpu::Shading::parse(v).map(|x| self.shading = x).is_some(),
            "crease" => model2::light::parse_crease(v).map(|n| self.crease = n).is_some(),
            "shading_fine" => flag(v).map(|x| self.shading_fine = x).is_some(),
            "shading_balance" => flag(v).map(|x| self.shading_balance = x).is_some(),
            "pack" => flag(v).map(|x| self.pack = x).is_some(),
            "tex_filter" => TexFilter::parse(v).map(|f| self.tex_filter = f).is_some(),
            "materials" => flag(v).map(|x| self.materials = x).is_some(),
            "materials_relief" => gpu::Relief::parse(v).map(|r| self.materials_relief = r).is_some(),
            "bloom" => gpu::Quality::parse_bloom(v).map(|n| self.bloom = n).is_some(),
            "shader" => gpu::Filter::parse(v).map(|f| self.shader = f).is_some(),
            "brightness" => {
                v.trim().parse::<i8>().ok().filter(|n| (-5..=5).contains(n)).map(|n| self.brightness = n).is_some()
            }
            "gamma" => parse_gamma(v).map(|n| self.gamma = n).is_some(),
            "black_level" => v
                .trim()
                .parse::<u8>()
                .ok()
                .filter(|n| gpu::BLACK_LEVELS.contains(n))
                .map(|n| self.black_level = n)
                .is_some(),
            "table_black" => flag(v).map(|x| self.table_black = x).is_some(),
            "trigger_flash" => flag(v).map(|x| self.trigger_flash = x).is_some(),
            "gun_border" => flag(v).map(|x| self.gun_border = x).is_some(),
            "gun_border_width" => percent_in(v, crate::gunborder::WIDTHS).map(|n| self.gun_border_width = n).is_some(),
            "gun_border_light" => percent_in(v, crate::gunborder::LIGHTS).map(|n| self.gun_border_light = n).is_some(),
            "side_panels" => flag(v).map(|x| self.side_panels = x).is_some(),
            "look" => flag(v).map(|x| self.look = x).is_some(),
            "catalogue" => flag(v).map(|x| self.catalogue = x).is_some(),
            "link_layout" => crate::link::Layout::parse(v).map(|x| self.link_layout = x).is_some(),
            "link_audio" => crate::link::Audio::parse(v).map(|x| self.link_audio = x).is_some(),
            "link_pack" => crate::link::PackViews::parse(v).map(|x| self.link_pack = x).is_some(),
            "free_play" => crate::link::FreePlay::parse(v).map(|x| self.free_play = x).is_some(),
            "net_delay" => match v.trim().to_lowercase().as_str() {
                "auto" | "automatic" => {
                    self.net_delay = 0;
                    true
                }
                t => t.parse::<u8>().ok().filter(|n| (1..=6).contains(n)).map(|n| self.net_delay = n).is_some(),
            },
            "look_tuning" => {
                // Each `name=value` must be one the look takes (tried on
                // the default look), so a typo in the file is refused.
                let mut look = model2::look::Look::default();
                let mut out = std::collections::BTreeMap::new();
                for part in v.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                    let Some((k, x)) = part.split_once('=') else { return false };
                    if look.params.set(k.trim(), x.trim()).is_err() {
                        return false;
                    }
                    out.insert(k.trim().to_string(), x.trim().to_string());
                }
                self.look_tuning = out;
                true
            }
            "stick_dead" => dead(v).map(|n| self.tuning.stick.dead = n).is_some(),
            "stick_sens" => sens(v).map(|n| self.tuning.stick.sens = n).is_some(),
            "stick_curve" => Curve::parse(v).map(|c| self.tuning.stick.curve = c).is_some(),
            "pedal_dead" => dead(v).map(|n| self.tuning.pedal.dead = n).is_some(),
            "pedal_sens" => sens(v).map(|n| self.tuning.pedal.sens = n).is_some(),
            "pedal_curve" => Curve::parse(v).map(|c| self.tuning.pedal.curve = c).is_some(),
            "steer_dead" => dead(v).map(|n| self.tuning.steer.dead = n).is_some(),
            "steer_sens" => sens(v).map(|n| self.tuning.steer.sens = n).is_some(),
            "steer_curve" => Curve::parse(v).map(|c| self.tuning.steer.curve = c).is_some(),
            "steer_smooth" => crate::steer::Smoothing::parse(v).map(|c| self.tuning.smooth = c).is_some(),
            "steer_feel" => crate::steer::Feel::parse(v).map(|c| self.tuning.feel = c).is_some(),
            "wheel_dead" => dead(v).map(|n| self.wheel.dead = n).is_some(),
            "wheel_curve" => Curve::parse(v).map(|c| self.wheel.curve = c).is_some(),
            "steer_lock" => {
                let n = v.parse::<u16>().ok().filter(|n| crate::joy::WheelTuning::LOCK.contains(n));
                n.map(|n| self.wheel.lock = n).is_some()
            }
            "gear_lever" => match v {
                "latch" => {
                    self.gear_gate = false;
                    true
                }
                "gate" => {
                    self.gear_gate = true;
                    true
                }
                _ => false,
            },
            "stick_aim" => match v {
                "move" | "point" => {
                    self.stick_point = v == "point";
                    true
                }
                _ => false,
            },
            "crosshair" => flag(v).map(|x| self.sights.on = x).is_some(),
            "crosshair_size" => {
                let size = v.trim().parse().ok().filter(|n| crate::sight::SIZES.contains(n));
                size.map(|n| self.sights.size = n).is_some()
            }
            "crosshair_1" => crate::sight::Colour::parse(v).map(|c| self.sights.colours[0] = c).is_some(),
            "crosshair_2" => crate::sight::Colour::parse(v).map(|c| self.sights.colours[1] = c).is_some(),
            "steer_turn" => rate(v).map(|n| self.tuning.turn = n).is_some(),
            "steer_back" => rate(v).map(|n| self.tuning.back = n).is_some(),
            "force_feedback" => crate::ff::Mode::parse(v).map(|m| self.force_feedback = m).is_some(),
            "ff_gain" => match v.trim().to_lowercase().as_str() {
                "auto" => {
                    self.ff_gain = None;
                    true
                }
                t => t.parse::<u8>().ok().filter(|n| *n <= 100).map(|n| self.ff_gain = Some(n)).is_some(),
            },
            "geo" => match model2::geo::GeoMode::parse(v) {
                Some(model2::geo::GeoMode::Chip) => {
                    self.geo_chip = true;
                    true
                }
                Some(model2::geo::GeoMode::Native) => {
                    self.geo_chip = false;
                    true
                }
                _ => false,
            },
            _ => filter_control(key).is_some_and(|(f, n)| tuning_set(&mut self.shader_tuning[f], n, v)),
        }
    }

    /// [`GameSettings::quality`] for `game`: a light-gun game's picture stays
    /// flat (the aim does not follow a curve).
    pub fn quality_for(&self, supported: bool, game: &romset::Game) -> gpu::Quality {
        let mut q = self.quality(supported);
        if light_guns(game) {
            q.filter.curve = 0;
        }
        q
    }

    /// The screen filter as drawn: the chosen one, with its own values where
    /// none was changed by hand.
    pub fn screen_filter(&self) -> gpu::ScreenFilter {
        let mut f = gpu::ScreenFilter::of(self.shader);
        if let Some(n) = TUNED_FILTERS.iter().position(|t| t.0 == self.shader) {
            let t = &self.shader_tuning[n];
            f.scanlines = t[0].unwrap_or(f.scanlines);
            f.mask = t[1].map_or(f.mask, |m| gpu::Mask::ALL[m as usize]);
            f.curve = t[2].unwrap_or(f.curve);
            f.glow = t[3].unwrap_or(f.glow);
        }
        f
    }

    /// Choose preset `p`: set the rows it describes (all of them, smooth
    /// motion and run-ahead too) for `game` (Enhanced is per game). Custom
    /// keeps the rows as they are.
    pub fn apply_preset(&mut self, p: Preset, game: Option<&romset::Game>) {
        self.preset = p;
        if p == Preset::Custom {
            return;
        }
        let base = GameSettings::default();
        for k in PRESET_KEYS {
            self.set(k, &base.get(k));
        }
        if p == Preset::Original {
            return;
        }
        self.aa = 4;
        self.tex_filter = TexFilter::Mip;
        if p == Preset::Comic {
            // The toon bands light smooth-shaded polygons.
            self.shading = gpu::Shading::Vertex;
            self.look = true;
        }
        if p == Preset::Enhanced {
            let rec = game.map_or(romset::Recommended::DEFAULT, |g| g.recommended);
            self.temporal = rec.temporal;
            self.depth = rec.depth;
            self.shading = if rec.shading { gpu::Shading::Vertex } else { gpu::Shading::Flat };
            self.smooth = true;
            self.run_ahead = game.map_or(0, |g| g.run_ahead_recommended() as u32);
        }
    }

    /// Whether the picture rows are what preset `p` sets for `game`.
    pub fn picture_is(&self, p: Preset, game: Option<&romset::Game>) -> bool {
        let mut want = self.clone();
        want.apply_preset(p, game);
        PICTURE_KEYS.iter().all(|k| want.get(k) == self.get(k))
    }

    /// These settings, with a preset whose rows no longer all match
    /// changed to Custom (the rows win).
    pub fn settled(mut self, game: Option<&romset::Game>) -> GameSettings {
        if self.preset != Preset::Custom && !self.picture_is(self.preset, game) {
            self.preset = Preset::Custom;
        }
        self
    }

    pub fn geo_mode(&self) -> model2::geo::GeoMode {
        if self.geo_chip {
            model2::geo::GeoMode::Chip
        } else {
            model2::geo::GeoMode::Native
        }
    }

    /// Smooth motion as it runs: it needs the native geometrizer.
    pub fn smooth_on(&self) -> bool {
        self.smooth && !self.geo_chip
    }

    /// Temporal anti-aliasing as it runs: it needs the native geometrizer
    /// (its motion data is smooth motion's). The GPU may still not have it
    /// (`gpu::temporal_supported`).
    pub fn temporal_on(&self) -> bool {
        self.temporal && !self.geo_chip
    }

    /// The temporal upscaler's share of the screen's size in percent, for
    /// the renderer's `temporal` (100 at the screen's own size; a board
    /// multiple's size depends on the view, which the renderer works out
    /// from `render`).
    fn temporal_percent(&self) -> u8 {
        match self.render {
            gpu::RenderRes::Percent(n) => n,
            _ => 100,
        }
    }

    /// Smooth motion's recording: for its in-betweens, or for temporal
    /// anti-aliasing's motion data (in-betweens are drawn only with
    /// `smooth_on`).
    pub fn motion_on(&self) -> bool {
        self.smooth_on() || self.temporal_on()
    }

    /// Smooth shading's side channel (`Geometrizer::set_light`): wanted
    /// whenever shading can light anything (the game's own lighting per
    /// polygon for the exact layer, block facts with the chip).
    pub fn light_on(&self) -> bool {
        gpu::Quality::shading_lit(self.shading, self.crease)
    }

    /// Material maps as asked for: on, with the texture pack on. Whether
    /// they show depends on the pack having maps and on the exact
    /// lighting layer (the native geometrizer), which the renderer finds
    /// out frame by frame (`gpu::PackStats::lamped`).
    pub fn materials_on(&self) -> bool {
        self.materials && self.pack
    }

    /// The geometrizer's lighting side channel (`Geometrizer::set_light`):
    /// for smooth shading, or for material maps (their lamps come from it,
    /// with shading flat too).
    pub fn side_channel_on(&self) -> bool {
        self.light_on() || self.materials_on() || self.catalogue
    }

    /// The renderer's quality for these settings (`supported`: the GPU
    /// has temporal anti-aliasing's 16-bit float targets, which bloom
    /// needs too). Multisampling is asked for as set; the
    /// renderer turns it off while temporal is on.
    pub fn quality(&self, supported: bool) -> gpu::Quality {
        gpu::Quality {
            msaa: self.aa,
            depth: self.depth,
            tex_filter: self.tex_filter,
            temporal: if self.temporal_on() && supported { self.temporal_percent() } else { 0 },
            render: self.render,
            stipple: if self.stipple_keep { gpu::Stipple::Keep } else { gpu::Stipple::Blend },
            shading: self.shading,
            crease: self.crease,
            shading_fine: self.shading_fine,
            shading_balance: self.shading_balance,
            materials: self.materials_on(),
            materials_relief: self.materials_relief,
            bloom: if supported { self.bloom } else { 0 },
            filter: self.screen_filter(),
            brightness: self.brightness,
            gamma: self.gamma,
            black_level: self.black_level,
            table_black: self.table_black,
        }
    }

    /// The look drawn: the base look (`base`, the file's or the built-in
    /// Comic defaults) with this game's tuning over it, or None with the
    /// look off.
    pub fn effective_look(&self, base: &model2::look::Look) -> Option<model2::look::Look> {
        self.look.then(|| {
            let mut l = base.clone();
            for (k, v) in &self.look_tuning {
                let _ = l.params.set(k, v);
            }
            l
        })
    }
}

/// One layer of game settings: the keys it sets, as text.
pub type Layer = BTreeMap<String, String>;

/// Where a game setting's value came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The built-in value: no layer set it.
    Default,
    /// `play-settings.txt`: the default scope.
    AllGames,
    /// `scopes/board-<family>.txt`.
    BoardFamily,
    /// `scopes/board-<revision>.txt`.
    BoardRevision,
    /// `scopes/kind-<cabinet>.txt`.
    Cabinet,
    /// `<set>/settings.txt`.
    Game,
    CommandLine,
}

impl Source {
    /// The scope's name for `game` (`built-in`, `default`, `board-model2`,
    /// `board-model2a`, `kind-driving`, the set's id, `command line`): what
    /// the log line and the report say a value came from.
    pub fn scope_name(self, game: Option<&'static romset::Game>) -> String {
        use romset::scopes::Scope;
        let of = |f: fn(&'static romset::Game) -> Scope| game.map_or_else(|| "?".to_string(), |g| f(g).name());
        match self {
            Source::Default => "built-in".into(),
            Source::AllGames => Scope::Default.name(),
            Source::BoardFamily => of(|g| Scope::BoardFamily(g.board.family())),
            Source::BoardRevision => of(|g| Scope::BoardRevision(g.board)),
            Source::Cabinet => of(|g| Scope::Cabinet(g.cabinet)),
            Source::Game => game.map_or_else(|| "this game".to_string(), |g| g.id.to_string()),
            Source::CommandLine => "command line".into(),
        }
    }

    /// [`Source::scope_name`] for `set`, a game's set or a Model 3 set's
    /// place (`model3/SET`), whichever board it is for ([`scope_chain`]).
    pub fn scope_name_of(self, set: &str) -> String {
        let chain = scope_chain(set);
        let find =
            |f: fn(&Scope) -> bool| chain.iter().find(|sc| f(sc)).map_or_else(|| "?".to_string(), |sc| sc.name());
        match self {
            Source::BoardFamily => find(|sc| matches!(sc, Scope::BoardFamily(_))),
            Source::BoardRevision => find(|sc| matches!(sc, Scope::BoardRevision(_))),
            Source::Cabinet => find(|sc| matches!(sc, Scope::Cabinet(_))),
            Source::Game if !chain.is_empty() => set.to_string(),
            src => src.scope_name(None),
        }
    }
}

/// The scopes `set`'s settings are looked up in, most specific first: a
/// Model 2 game's or variant's (`romset::scopes::chain`), or for a Model 3
/// set's place (`model3/SET`) that set's (`romset::scopes::chain_of`: its
/// cabinet kind and board family), so both boards' sets resolve through
/// the one chain. Its own scope goes by its place, as its file does. Empty
/// for a set the catalogue does not know.
pub(crate) fn scope_chain(set: &str) -> Vec<Scope> {
    let Some(m3) = set.strip_prefix("model3/") else {
        return romset::games::find(set).map(romset::scopes::chain).unwrap_or_default();
    };
    let mut chain = romset::catalogue::model3(m3).and_then(|e| romset::scopes::chain_of(e.id)).unwrap_or_default();
    if let Some(own) = chain.iter_mut().find(|sc| matches!(sc, Scope::Game(_))) {
        *own = Scope::Game(model3_places().iter().find(|p| p[7..] == *m3).expect("a set's place"));
    }
    chain
}

/// Every Model 3 set's place in the settings (`model3/SET`).
fn model3_places() -> &'static [String] {
    static ALL: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| romset::games::model3::SETS.iter().map(|e| format!("model3/{}", e.id)).collect())
}

/// `set`'s own scope, whichever board it is for.
pub(crate) fn own_scope(set: &str) -> Option<Scope> {
    scope_chain(set).into_iter().find(|sc| matches!(sc, Scope::Game(_)))
}

/// How far a game setting may be set along the scope chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyClass {
    /// At every scope.
    Scoped,
    /// At the default, kind and game scopes, not a board's: a control panel
    /// does not change with the board behind it.
    NoBoard,
}

/// Keys of [`KEYS`] kept to [`KeyClass::NoBoard`]: the control panel's own
/// tuning that a board scope does not own.
const NO_BOARD_KEYS: [&str; 2] = ["steer_lock", "gear_lever"];

/// Keys of `play-settings.txt` that hold one value for the whole player
/// (not game settings, and no scope's but the default file's): a scope file
/// that has one has it ignored. (`version.<title>` keys likewise.)
pub const GLOBAL_KEYS: [&str; 23] = [
    "written_by",
    "created_by",
    "first_look",
    "player_name",
    "scope",
    "show_hacks",
    "rom",
    "game",
    "recent",
    "fullscreen",
    "view",
    "launcher",
    "launcher_look",
    "horizon",
    "motion",
    "startup",
    "menu_sounds",
    "overlay",
    "overlay_corner",
    "vrr",
    "gpu_backend",
    "packs_root",
    "photos_root",
];

/// The class of game setting `key`, or None if it is not one.
pub fn key_class(key: &str) -> Option<KeyClass> {
    if NO_BOARD_KEYS.contains(&key) {
        Some(KeyClass::NoBoard)
    } else if KEYS.contains(&key) {
        Some(KeyClass::Scoped)
    } else {
        None
    }
}

/// The settings kept between runs (`play-settings.txt`) and this run's
/// command-line overrides.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub rom: PathBuf,
    /// The last game played.
    pub game: String,
    /// Games played, most recent first.
    pub recent: Vec<String>,
    pub fullscreen: bool,
    /// The performance overlay (`overlay`, `overlay_corner`): player-wide.
    pub overlay: crate::overlay::Setting,
    /// Variable refresh (`vrr`): player-wide. Presents only when a new game
    /// frame exists, for a G-Sync or FreeSync display. Off by default.
    pub vrr: bool,
    /// The graphics API (`gpu_backend`; none: automatic). `--gpu-backend`
    /// and `WGPU_BACKEND` come first; a start that died in the driver
    /// saves the one that worked (docs/play.md, "Startup crash").
    pub gpu_backend: Option<crate::gpustart::Backend>,
    /// The launcher's view (one game or all of them), kept for next time.
    pub launcher_view: Option<crate::library::ViewMode>,
    /// The launcher's and menus' look (`launcher_look = default|three-inks`): System
    /// settings.
    pub look: crate::look::Look,
    /// Whether the launcher's horizon moves (`horizon = moving|still|off`):
    /// System settings.
    pub horizon: crate::horizon::Setting,
    /// Whether the menus move (`motion = system|full|reduced`): System settings.
    pub motion: crate::kit::motion::Choice,
    /// Whether a start covers the board's own screens (`startup =
    /// covered|shown`): System settings.
    pub startup: crate::starting::Setting,
    /// Whether the launcher and menus make their sounds (`menu_sounds =
    /// false` turns them off).
    pub menu_sounds: bool,
    /// The launcher lists the experimental games too (`experimental`,
    /// System settings' "Show experimental games"): the Model 3 sets not
    /// ready for release (`romset::catalogue::Entry::ready`). Off by default.
    pub experimental: bool,
    /// Where texture packs are kept, as `<root>/<set>/texpack/` (else
    /// `<data dir>/<set>/texpack/`): System settings, Folders.
    pub packs_root: Option<PathBuf>,
    /// Where photos go, as `<root>/<set>/` (else the pictures folder's
    /// `reModel/<set>/`).
    pub photos_root: Option<PathBuf>,
    /// The name shown to other players in network link play (docs/play.md).
    pub player_name: String,
    /// The version of each title the launcher shows (title to set id), kept
    /// per title (`version.<title> = <set>`).
    pub versions: BTreeMap<String, String>,
    /// The defaults for all games.
    pub defaults: Layer,
    /// Each game's own settings, read when first needed.
    games: BTreeMap<String, Layer>,
    /// The board family, board revision and cabinet kind scopes' settings
    /// (`scopes/<name>.txt`), by scope name, read when first needed.
    scopes: BTreeMap<String, Layer>,
    /// The command line's, for this run only (never saved).
    pub cli: Layer,
    /// Nothing is written to the settings files (`--stress-settings`, whose
    /// changes are not the player's): [`Settings::save`] and the game's own
    /// file both skip.
    pub no_write: bool,
    /// A slider is being dragged: what an edit changes is written once it is
    /// let go ([`Settings::hold_writes`]).
    holding: bool,
    /// Held back: the defaults for all games, and each game's own settings
    /// as they were before.
    held_all: bool,
    held_games: BTreeMap<String, Layer>,
    /// What the files held when read or last written.
    kept: keep::Kept,
    /// The folder the files are in, for tests; None: the data folder.
    root: Option<PathBuf>,
    /// There was no settings file: this is a first start.
    pub fresh: bool,
    /// The version that made the file (`created_by`), written once; none: an
    /// older file, so an upgrade. `recomplauncher`: RecompLauncher made it
    /// before the player's first run.
    pub created_by: Option<String>,
    /// What became of the first look (`first_look`): [`FIRST_LOOK_DONE`]
    /// once shown or skipped, [`FIRST_LOOK_TOLD`] after a direct start's
    /// notice.
    pub first_look: Option<String>,
    /// The file's `written_by` as it was read (each save writes this
    /// version's).
    pub written_by: Option<String>,
    /// The folder of a game opened by its file, used in this run, and the
    /// player's own, which stays the one saved.
    opened: Option<(PathBuf, PathBuf)>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            rom: default_rom(),
            game: "topskatr".into(),
            recent: Vec::new(),
            fullscreen: true,
            fresh: false,
            created_by: None,
            first_look: None,
            written_by: None,
            opened: None,
            overlay: Default::default(),
            vrr: false,
            gpu_backend: None,
            launcher_view: Default::default(),
            look: Default::default(),
            horizon: Default::default(),
            motion: Default::default(),
            startup: Default::default(),
            menu_sounds: true,
            experimental: false,
            packs_root: None,
            photos_root: None,
            player_name: linknet::default_name(),
            versions: BTreeMap::new(),
            defaults: Layer::new(),
            games: BTreeMap::new(),
            scopes: BTreeMap::new(),
            cli: Layer::new(),
            no_write: false,
            holding: false,
            held_all: false,
            held_games: BTreeMap::new(),
            kept: Default::default(),
            root: None,
        }
    }
}

pub const FIRST_LOOK_DONE: &str = "done";
pub const FIRST_LOOK_TOLD: &str = "told";

/// Most games kept in `Settings::recent`.
const RECENT: usize = 32;

/// The ROM folder until one is chosen: `rom` in the source tree (or
/// wherever there's a `rom/` folder), else `roms` beside the settings.
pub fn default_rom() -> PathBuf {
    if confined_data().is_none() && (Path::new("rom").is_dir() || Path::new("out").is_dir()) {
        PathBuf::from("rom")
    } else {
        data_dir().join("roms")
    }
}

/// The data folder RecompLauncher gave (`RECOMPLAUNCHER_DATA`): the one
/// place everything the player writes goes then (docs/play.md, "Files").
pub fn launcher_data() -> Option<PathBuf> {
    romset::datadir::launcher_data()
}

/// Where caches go (what can always be made again): `<data>/cache` under
/// RecompLauncher, which leaves that folder out of its backups.
pub fn launcher_cache() -> Option<PathBuf> {
    confined_data().map(|d| d.join("cache"))
}

use romset::datadir::DataWhy;

static DATA: std::sync::OnceLock<(PathBuf, DataWhy)> = std::sync::OnceLock::new();

/// In tests a folder of the run's own, not there until a test writes to it:
/// they must neither see the settings of whoever runs them nor change them.
#[cfg(test)]
fn resolved() -> &'static (PathBuf, DataWhy) {
    DATA.get_or_init(|| {
        // (A test that runs itself as the player names the folder.)
        if let Some(named) = std::env::var_os("REMODEL_TEST_DATA") {
            return (named.into(), DataWhy::Platform);
        }
        let scratch = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch");
        (scratch.join(format!("play-test-data-{}", std::process::id())), DataWhy::Platform)
    })
}

#[cfg(not(test))]
fn resolved() -> &'static (PathBuf, DataWhy) {
    DATA.get_or_init(|| {
        let r = romset::datadir::resolve();
        if let DataWhy::PortableFailed(e) = &r.1 {
            // (Without the user's name: `--gun-dump`'s output is for posting.)
            let text = format!("warning: portable.txt found but {e}; using {} instead", r.0.display());
            eprintln!("{}", crate::report::Redactor::current().apply(&text));
        }
        r
    })
}

/// Where saves, EEPROMs and settings go.
pub fn data_dir() -> PathBuf {
    resolved().0.clone()
}

/// Why `data_dir` is where it is.
pub fn data_why() -> DataWhy {
    resolved().1.clone()
}

/// The data folder is the one a player plays with by default (`out/` in a
/// source tree, or the platform's own with no `XDG_DATA_HOME` to move it):
/// what a live replay (`--replay`), which changes and saves settings,
/// refuses to run in unless told.
pub fn is_users_data() -> bool {
    match data_why() {
        DataWhy::SourceTree => true,
        DataWhy::Platform | DataWhy::PortableFailed(_) => std::env::var_os("XDG_DATA_HOME").is_none(),
        DataWhy::Launcher | DataWhy::Portable(_) => false,
    }
}

/// Portable mode: `portable.txt` found and its `data/` folder usable.
pub fn portable() -> bool {
    matches!(resolved().1, DataWhy::Portable(_))
}

/// A folder everything is kept in: RecompLauncher's or the portable one.
/// Photos and caches go inside it, not to the user's pictures and cache
/// folders.
pub fn confined_data() -> Option<PathBuf> {
    launcher_data().or_else(|| portable().then(data_dir))
}

fn path() -> PathBuf {
    data_dir().join("play-settings.txt")
}

/// The texture packs' and photos' folders the player chose (`None`: where
/// they have always been).
static ROOTS: std::sync::Mutex<(Option<PathBuf>, Option<PathBuf>)> = std::sync::Mutex::new((None, None));

/// The folder holding each game's texture pack folder, if one was chosen:
/// a game's is `<root>/<set>/texpack/`.
pub fn packs_root() -> Option<PathBuf> {
    // Under RecompLauncher everything is in its data folder.
    if launcher_data().is_some() {
        return None;
    }
    ROOTS.lock().unwrap_or_else(|e| e.into_inner()).0.clone()
}

/// The folder holding each game's photos, if one was chosen: a game's are
/// in `<root>/<set>/`.
pub fn photos_root() -> Option<PathBuf> {
    if launcher_data().is_some() {
        return None;
    }
    ROOTS.lock().unwrap_or_else(|e| e.into_inner()).1.clone()
}

/// For the log: the settings `set` plays with that aren't the built-in
/// defaults, each with where it came from, and the files read.
pub fn describe(set: &str, v: &GameSettings, sources: &[Source; KEYS.len()]) -> String {
    let from = |src: Source| match src {
        Source::AllGames => "all games".to_string(),
        Source::Game => "this game".to_string(),
        src => src.scope_name_of(set),
    };
    let set_here: Vec<String> = KEYS
        .iter()
        .zip(sources)
        .filter(|(_, src)| **src != Source::Default)
        .map(|(k, src)| format!("{k} {} ({})", v.get(k), from(*src)))
        .collect();
    let list =
        if set_here.is_empty() { "all defaults".to_string() } else { set_here.join(", ") + "; the rest default" };
    let file = |p: PathBuf| format!("{}{}", p.display(), if p.exists() { "" } else { " (none)" });
    // The scope files besides the two always named: only those that exist.
    let extra: Vec<String> = scope_chain(set)
        .into_iter()
        .filter(|sc| matches!(sc, Scope::BoardFamily(_) | Scope::BoardRevision(_) | Scope::Cabinet(_)))
        .map(|sc| scope_path(&sc.name()))
        .filter(|p| p.exists())
        .map(|p| p.display().to_string())
        .collect();
    let extra = if extra.is_empty() { String::new() } else { format!(", {}", extra.join(", ")) };
    format!("{set}: {list}; files {}, {}{extra}", file(path()), file(game_path(set)))
}

/// `<data dir>/scopes/<name>.txt`: a board family's, board revision's or
/// cabinet kind's settings (`board-model2`, `board-model2a`, `kind-driving`).
fn scope_path(name: &str) -> PathBuf {
    data_dir().join("scopes").join(format!("{name}.txt"))
}

fn game_path(set: &str) -> PathBuf {
    data_dir().join(set).join("settings.txt")
}

/// The set a variant inherits its settings and controls from: its parent
/// title (None for a title, or an unknown set). A Model 3 set's place
/// (`model3/SET`) has its title's (`model3/PARENT`), as its bindings do.
fn parent_of(set: &str) -> Option<String> {
    if let Some(m3) = set.strip_prefix("model3/") {
        return romset::catalogue::model3(m3).and_then(|e| e.parent).map(|p| format!("model3/{p}"));
    }
    romset::games::find(set).ok().and_then(|g| g.parent).map(String::from)
}

/// `<root>/<set>/<file>`, or the parent's while the set's own doesn't exist.
fn read_path_in(root: &Path, set: &str, parent: Option<&str>, file: &str) -> PathBuf {
    let own = root.join(set).join(file);
    match parent {
        Some(p) if !own.exists() => root.join(p).join(file),
        _ => own,
    }
}

/// `key = value` lines (blank lines, `#` and `;` comments and `[section]`
/// headers skipped). A file another program rewrote reads the same: a byte
/// order mark, CRLF line ends, no spaces around `=`, a value in quotes and
/// `True` for `true` are all taken (RecompLauncher keeps settings as an INI
/// file; docs/play.md, "RecompLauncher"). A key given twice: the last wins.
/// A setting's on/off word: true, 1, yes or on; false, 0, no or off (any
/// case); None for anything else.
pub fn parse_bool(v: &str) -> Option<bool> {
    match v.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// `v` as written after "=": in quotes of its own where the reader would
/// take `v`'s for quotes round it (a name in quote marks).
fn quoted(v: &str) -> std::borrow::Cow<'_, str> {
    match v.as_bytes() {
        [q @ (b'"' | b'\''), .., e] if q == e => format!("\"{v}\"").into(),
        _ => v.into(),
    }
}

fn lines(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.strip_prefix('\u{feff}')
        .unwrap_or(text)
        .lines()
        .map(str::trim_start)
        .filter(|l| !l.starts_with(['#', ';', '[']))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| {
            let v = v.trim();
            let v = match v.as_bytes() {
                [q @ (b'"' | b'\''), .., e] if q == e && v.len() >= 2 => v[1..v.len() - 1].trim(),
                _ => v,
            };
            let v = match v {
                _ if v.eq_ignore_ascii_case("true") => "true",
                _ if v.eq_ignore_ascii_case("false") => "false",
                _ => v,
            };
            (k.trim(), v)
        })
}

/// The game settings among `lines` (read from `file`) that parse. A
/// setting whose value doesn't is left out, so it takes its default, with
/// a warning.
fn layer<'a>(file: &Path, lines: impl Iterator<Item = (&'a str, &'a str)>) -> Layer {
    let mut out = Layer::new();
    for (k, v) in lines {
        if says_something(k, v) {
            out.insert(k.to_string(), v.to_string());
        } else if KEYS.contains(&k) || k == CRT_KEY {
            eprintln!("warning: {}: `{k} = {v}` is not a value {k} takes; ignored", file.display());
        }
    }
    migrate_temporal(&mut out);
    migrate_crt(&mut out);
    out
}

/// The CRT look's key in files from before the screen filters.
pub(crate) const CRT_KEY: &str = "crt";
/// The CRT style's name in them.
const CRT_STYLE: &str = "crt";

/// What an old `crt` value reads as.
fn crt_filter(v: &str) -> Option<gpu::Filter> {
    gpu::Quality::parse_bloom(v).map(|n| if n > 0 { gpu::Filter::ArcadeCrt } else { gpu::Filter::Off })
}

/// A file line that says something: a setting, or an old one still read.
fn says_something(k: &str, v: &str) -> bool {
    GameSettings::default().set(k, v) || (k == CRT_KEY && crt_filter(v).is_some()) || (k == "preset" && v == CRT_STYLE)
}

/// Files from before the screen filters had a CRT style (`preset = crt`) and
/// a CRT strength (`crt = off` or 1 to 100). The style is Sharp with the
/// Arcade CRT filter; a strength is that filter and no strength. A `shader`
/// line of the layer's own wins. A `crt` line stays, in the file too, while
/// the layer's filter is the one it reads as: it says the filter is the old
/// look's ([`old_filter`]) until the player chooses one there.
pub fn migrate_crt(layer: &mut Layer) {
    if layer.get("preset").is_some_and(|p| p == CRT_STYLE) {
        layer.insert("preset".into(), Preset::Sharp.name().into());
        if !layer.contains_key("shader") {
            layer.entry(CRT_KEY.into()).or_insert_with(|| "60".into());
        }
    }
    if let Some(f) = layer.get(CRT_KEY).and_then(|v| crt_filter(v)) {
        layer.entry("shader".into()).or_insert_with(|| f.name().into());
    }
}

/// Whether `layer`'s filter is the old CRT look's. It was a row of the
/// picture styles, so a style chosen over it took it off: a layer above with
/// a style of its own and no filter line reads as Off.
fn old_filter(layer: &Layer) -> bool {
    let shader = layer.get("shader").and_then(|v| gpu::Filter::parse(v));
    shader.is_some() && layer.get(CRT_KEY).and_then(|v| crt_filter(v)) == shader
}

/// The settings in a file's text as they are written there, of those the
/// player reads from it (`takes`): what [`keep::Kept`] compares with.
fn held(text: &str, takes: impl Fn(&str) -> bool) -> Layer {
    let good = lines(text).filter(|(k, v)| (takes(k) || *k == CRT_KEY) && says_something(k, v));
    good.map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// Files from before the render resolution kept it in `temporal` (`taa`,
/// 100 or a percentage from 50 to 99, which also meant on): read as
/// `temporal = on` and `render` with the same value, unless the layer has
/// its own `render`. (Within one layer a `render` applies first and the
/// old form after it, so the old file means what it did.)
pub fn migrate_temporal(layer: &mut Layer) {
    let Some(old) = layer.get("temporal").cloned() else { return };
    let n = match old.as_str() {
        "on" | "off" | "0" => return,
        _ => gpu::Quality::parse_temporal(&old).filter(|n| *n > 0),
    };
    let Some(n) = n else { return };
    layer.insert("temporal".into(), "on".into());
    layer.entry("render".into()).or_insert_with(|| if n == 100 { "screen".into() } else { n.to_string() });
}

/// Whether a scope file for `src` may set `key`.
fn scope_takes(src: Source, key: &str) -> bool {
    let board = matches!(src, Source::BoardFamily | Source::BoardRevision);
    key_class(key).is_some_and(|c| !(board && c == KeyClass::NoBoard))
}

/// A board family, board revision or cabinet kind scope file's settings:
/// those of [`KEYS`] it may set. A key its scope's class does not accept
/// (a board's [`KeyClass::NoBoard`] key) or a player-wide one is ignored,
/// with a warning.
fn scope_from_text(file: &Path, text: &str, src: Source) -> Layer {
    let board = matches!(src, Source::BoardFamily | Source::BoardRevision);
    let mut kept = Vec::new();
    for (k, v) in lines(text) {
        if k == CRT_KEY {
            kept.push((k, v));
            continue;
        }
        let refused =
            (board && key_class(k) == Some(KeyClass::NoBoard)) || GLOBAL_KEYS.contains(&k) || k.starts_with("version.");
        if refused {
            eprintln!("warning: {}: `{k}` can't be set for a scope like this; ignored", file.display());
        } else if !KEYS.contains(&k) {
            eprintln!("warning: {}: `{k}` is not a game setting; ignored", file.display());
        } else {
            kept.push((k, v));
        }
    }
    layer(file, kept.into_iter())
}

/// Write a settings file whole or not at all (`saves::write_whole`), so a
/// crash or a full disk never leaves half a file.
#[cfg(test)]
fn write(path: &Path, text: &str) {
    if let Err(e) = crate::saves::write_whole(path, text.as_bytes()) {
        eprintln!("{}: can't keep the settings: {e}", path.display());
    }
}

/// A settings or controls file's text, with any bytes that are not UTF-8
/// replaced (so the lines that read are kept, not the whole file dropped
/// and written over); empty if there is none.
fn read_text(path: &Path) -> String {
    std::fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

/// The format of a game's `settings.txt` and `controls.txt`: `key = value`
/// lines, `#` comments. Every later reModel reads every earlier file:
/// a key is never given another meaning (an old form is read as it was,
/// as `migrate_temporal` does), and one it does not know is passed over.
/// Bumped only if that ever cannot hold, with a conversion from this one.
pub const FILES_FORMAT: u32 = 1;

/// What a game's file says of itself after its first line's words: the
/// format and the reModel that wrote it (comments, for people and for a
/// later reModel; never read for the values).
fn written_by() -> String {
    format!("format {FILES_FORMAT}, written by reModel {}", remodel_version::VERSION.trim_start_matches('v'))
}

impl Settings {
    /// Some layer (all games, a game's own, the command line) asks for
    /// controller rumble by name: gilrs' force feedback thread is then
    /// started with the player. The default, which is on too, starts it with
    /// the first game that has rumble, so other games send a pad nothing.
    pub fn any_rumble(&mut self) -> bool {
        let on = |l: &Layer| {
            l.get("force_feedback").is_some_and(|v| crate::ff::Mode::parse(v) == Some(crate::ff::Mode::Rumble))
        };
        // Every board family, revision and kind scope any game is in, of
        // either board.
        let model3 = romset::games::model3::SETS.iter().filter_map(|e| romset::scopes::chain_of(e.id));
        for chain in romset::games::ALL.iter().map(|g| romset::scopes::chain(g)).chain(model3) {
            for sc in chain {
                let src = match sc {
                    Scope::BoardFamily(_) => Source::BoardFamily,
                    Scope::BoardRevision(_) => Source::BoardRevision,
                    Scope::Cabinet(_) => Source::Cabinet,
                    Scope::Default | Scope::Game(_) => continue,
                };
                self.scope_layer(&sc.name(), src);
            }
        }
        on(&self.defaults) || on(&self.cli) || self.games.values().any(on) || self.scopes.values().any(on)
    }

    /// Saved settings, or the defaults.
    pub fn load() -> Settings {
        let s = Settings::read_at(&path());
        s.use_folders();
        s
    }

    /// The settings `file` holds; it is not written.
    fn read_at(file: &Path) -> Settings {
        let read = std::fs::read(file);
        let fresh = read.as_ref().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
        // (Bytes that are not UTF-8 replaced: the lines that read are kept.)
        let text = read.map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let mut s = Settings::parse(&text);
        s.fresh = fresh;
        if fresh {
            s.created_by = Some(env!("CARGO_PKG_VERSION").to_string());
            s.written_by = s.created_by.clone();
        }
        s.kept.read(file, s.held(&text));
        s
    }

    /// Which versions the file says made and last wrote it, for the log and
    /// a report.
    pub fn made_by(&self) -> String {
        let of = |v: &Option<String>| v.clone().unwrap_or_else(|| "unknown".into());
        format!("written by {}, created by {}", of(&self.written_by), of(&self.created_by))
    }

    /// Make the folders chosen here (`packs_root`, `photos_root`) the ones
    /// [`packs_root`] and [`photos_root`] give.
    pub fn use_folders(&self) {
        *ROOTS.lock().unwrap_or_else(|e| e.into_inner()) = (self.packs_root.clone(), self.photos_root.clone());
    }

    fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        for (k, v) in lines(text) {
            match k {
                "rom" => s.rom = PathBuf::from(v),
                "game" => s.game = v.to_string(),
                "recent" => {
                    s.recent = v.split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()
                }
                "fullscreen" => s.fullscreen = parse_bool(v) == Some(true),
                "vrr" => s.vrr = parse_bool(v) == Some(true),
                "experimental" => s.experimental = parse_bool(v) == Some(true),
                "overlay" => s.overlay.mode = crate::overlay::Mode::parse(v).unwrap_or_default(),
                "overlay_corner" => s.overlay.corner = crate::overlay::Corner::parse(v).unwrap_or_default(),
                "gpu_backend" => s.gpu_backend = crate::gpustart::Backend::parse(v),
                // (The old launcher's grid opens the Library, its carousel Showcase.)
                "view" if v == "grid" => s.launcher_view = Some(crate::library::ViewMode::Wall),
                "view" => s.launcher_view = Some(crate::library::ViewMode::parse(v).unwrap_or_default()),
                // (The old choice of launcher: taken out by the next save.)
                "launcher" => {}
                "launcher_look" => s.look = crate::look::Look::parse(v).unwrap_or_default(),
                "horizon" => s.horizon = crate::horizon::Setting::parse(v).unwrap_or_default(),
                "motion" => s.motion = crate::kit::motion::Choice::parse(v).unwrap_or_default(),
                "startup" => s.startup = crate::starting::Setting::parse(v).unwrap_or_default(),
                "menu_sounds" => s.menu_sounds = v != "false",
                // (An old setting: the menus no longer have a scope switch.)
                "scope" => {}
                "packs_root" if !v.is_empty() => s.packs_root = Some(PathBuf::from(v)),
                "photos_root" if !v.is_empty() => s.photos_root = Some(PathBuf::from(v)),
                "player_name" => s.player_name = linknet::name_or_default(v),
                // (An old setting: every version is listed now.)
                "show_hacks" => {}
                // (Each save writes this version's.)
                "written_by" if !v.is_empty() => s.written_by = Some(v.to_string()),
                "created_by" if !v.is_empty() => s.created_by = Some(v.to_string()),
                "first_look" if !v.is_empty() => s.first_look = Some(v.to_string()),
                _ if k.starts_with("version.") && !v.is_empty() => {
                    s.versions.insert(k["version.".len()..].to_string(), v.to_string());
                }
                _ => {}
            }
        }
        // Game settings at the top level are the defaults for all games
        // (as every setting was before games had their own).
        s.defaults = layer(&path(), lines(text));
        s
    }

    /// What `play-settings.txt` with `text` holds of what [`text`](Self::text)
    /// writes: the player's own values as they were read, and the defaults for
    /// all games as they are written there.
    fn held(&self, text: &str) -> Layer {
        let mut out = self.entries();
        out.retain(|k, _| key_class(k).is_none());
        out.extend(held(text, |_| true));
        out
    }

    /// `folder` was chosen as the ROM folder: where it is the one of a game
    /// opened by its file, it is the player's own from now on.
    pub fn keep_opened(&mut self, folder: &Path) {
        if self.opened.is_some() && folder == self.rom {
            self.opened = None;
            self.save();
        }
    }

    /// Use `folder` for this run: a game was opened by its file there.
    pub fn open_rom(&mut self, folder: PathBuf) {
        let own = std::mem::replace(&mut self.rom, folder.clone());
        self.opened = Some((folder, own));
    }

    /// The ROM folder to save: another one chosen since counts.
    fn saved_rom(&self) -> &Path {
        match &self.opened {
            Some((opened, own)) if *opened == self.rom => own,
            _ => &self.rom,
        }
    }

    /// The `key = value` lines of [`text`](Self::text).
    fn entries(&self) -> Layer {
        let text = self.text();
        let of = |l: &str| l.split_once(" = ").map(|(k, v)| (k.to_string(), v.to_string()));
        text.lines().filter(|l| !l.starts_with('#')).filter_map(of).collect()
    }

    fn text(&self) -> String {
        let mut text = format!(
            "# remodel-play settings\nrom = {}\ngame = {}\nrecent = {}\nfullscreen = {}\nplayer_name = {}\n",
            self.saved_rom().display(),
            self.game,
            self.recent.join(","),
            self.fullscreen,
            quoted(&self.player_name),
        );
        text += concat!("written_by = ", env!("CARGO_PKG_VERSION"), "\n");
        for (k, v) in [("created_by", &self.created_by), ("first_look", &self.first_look)] {
            if let Some(v) = v {
                text += &format!("{k} = {v}\n");
            }
        }
        // (Only once there has been a view: a new library opens on all of it.)
        if let Some(view) = self.launcher_view {
            text += &format!("view = {}\n", view.name());
        }
        // Only what is not the default.
        let default = crate::overlay::Setting::default();
        if self.overlay.mode != default.mode {
            text += &format!("overlay = {}\n", self.overlay.mode.name());
        }
        if self.overlay.corner != default.corner {
            text += &format!("overlay_corner = {}\n", self.overlay.corner.name());
        }
        if self.look != Default::default() {
            text += &format!("launcher_look = {}\n", self.look.name());
        }
        if self.horizon != Default::default() {
            text += &format!("horizon = {}\n", self.horizon.name());
        }
        if self.motion != Default::default() {
            text += &format!("motion = {}\n", self.motion.name());
        }
        if self.startup != Default::default() {
            text += &format!("startup = {}\n", self.startup.name());
        }
        if !self.menu_sounds {
            text += "menu_sounds = false\n";
        }
        if self.vrr {
            text += "vrr = true\n";
        }
        if self.experimental {
            text += "experimental = true\n";
        }
        if let Some(b) = self.gpu_backend {
            text += &format!("gpu_backend = {}\n", b.name());
        }
        for (k, v) in [("packs_root", &self.packs_root), ("photos_root", &self.photos_root)] {
            if let Some(v) = v {
                text += &format!("{k} = {}\n", v.display());
            }
        }
        for (title, set) in &self.versions {
            text += &format!("version.{title} = {set}\n");
        }
        if !self.defaults.is_empty() {
            text += "# the defaults for all games (a game's own are in <set>/settings.txt)\n";
        }
        for (k, v) in &self.defaults {
            text += &format!("{k} = {v}\n");
        }
        text
    }

    /// A new install that has not had the first look: a file the player
    /// made, or RecompLauncher for it, and no `first_look = done`.
    pub fn first_look_due(&self) -> bool {
        self.created_by.is_some() && self.first_look.as_deref() != Some(FIRST_LOOK_DONE)
    }

    /// Keep the settings (not the command line's).
    pub fn save(&self) {
        let r = self.try_save(&[]);
        if let Err(e) = &r {
            eprintln!("warning: the settings could not be saved: {e}");
        }
        self.kept.ended(r);
    }

    /// Why a save failed, once for each reason: for the player to be told.
    pub fn save_failure(&self) -> Option<String> {
        self.kept.untold()
    }

    /// Write the settings; `named`: the keys written whatever the file was
    /// thought to hold.
    fn try_save(&self, named: &[&str]) -> std::io::Result<()> {
        if self.no_write {
            return Ok(());
        }
        // `launcher` chose the old launcher's style: named, so a save drops it.
        // `written_by` is named so that every save brings it up to date.
        let named = [named, &["launcher", "written_by"]].concat();
        self.kept.write(&self.at("play-settings.txt"), &self.entries(), &named, &self.text(), |_| false, None)
    }

    /// A file in the folder the settings are kept in.
    fn at(&self, file: &str) -> PathBuf {
        self.root.clone().unwrap_or_else(data_dir).join(file)
    }

    fn game_file(&self, set: &str) -> PathBuf {
        self.at(set).join("settings.txt")
    }

    fn scope_file(&self, name: &str) -> PathBuf {
        self.root.as_ref().map_or_else(|| scope_path(name), |r| r.join("scopes").join(format!("{name}.txt")))
    }

    /// Note `set` as played just now.
    pub fn played(&mut self, set: &str) {
        self.game = set.to_string();
        self.recent.retain(|s| s != set);
        self.recent.insert(0, set.to_string());
        self.recent.truncate(RECENT);
    }

    /// Take on what System settings over a Model 3 set kept in that
    /// session's own copy of the settings (`from`, `m3::menu::Kept`): the
    /// defaults for all games, the launcher's look, horizon, start-up,
    /// menu sounds and motion; the cabinet kinds' scopes, which its Controls
    /// may have written, are read again when next wanted.
    pub fn take_system(&mut self, from: &Settings) {
        self.defaults = from.defaults.clone();
        (self.look, self.horizon, self.startup, self.menu_sounds, self.motion) =
            (from.look, from.horizon, from.startup, from.menu_sounds, from.motion);
        self.scopes.clear();
        // (What the file holds now, as the session last wrote or read it.)
        let file = from.at("play-settings.txt");
        if let Some(held) = from.kept.held(&file) {
            self.kept.read(&self.at("play-settings.txt"), held);
        }
    }

    /// Read `set`'s own settings from its file again when next wanted (a
    /// Model 3 session changed them with its own copy of the settings).
    pub fn forget_game(&mut self, set: &str) {
        self.games.remove(set);
    }

    /// `set`'s own settings layer (read from its file the first time).
    /// While it has none (and has never saved any) that is its parent's.
    fn game_layer(&mut self, set: &str) -> &mut Layer {
        if !self.games.contains_key(set) {
            let own = self.game_file(set);
            let p = read_path_in(&self.at(""), set, parent_of(set).as_deref(), "settings.txt");
            let text = read_text(&p);
            if p == own {
                self.kept.read(&own, held(&text, |_| true));
            }
            self.games.insert(set.to_string(), layer(&p, lines(&text)));
        }
        self.games.get_mut(set).expect("just read")
    }

    /// The picture style the games without their own settings play with
    /// (the defaults for all games), as `set` would have it: what "other
    /// games keep" in the picture menu says.
    ///
    /// That is what `set` inherits: the defaults for all games under the
    /// board family, board revision and cabinet kind scopes it is in.
    /// (S1: "Use for all games" still writes the default scope; where a
    /// kind or board scope has the key too, that one keeps winning for the
    /// game, and the row's origin is what should say so.)
    pub fn all_games_preset(&mut self, set: &str) -> Preset {
        self.system_for(set).preset
    }

    /// The settings `set` plays with, and where each came from (by
    /// `KEYS` order).
    pub fn resolve(&mut self, set: &str) -> (GameSettings, [Source; KEYS.len()]) {
        // (No game: `<data dir>/settings.txt` is nobody's.)
        let own = if set.is_empty() { Layer::new() } else { self.game_layer(set).clone() };
        let mut layers = self.inherited_layers(set);
        layers.push((own, Source::Game));
        layers.push((self.cli.clone(), Source::CommandLine));
        let layers: Vec<(&Layer, Source)> = layers.iter().map(|(l, s)| (l, *s)).collect();
        Self::stack(&layers, set)
    }

    /// The layers under a game's own, lowest first: the defaults for all
    /// games, then the board family's, board revision's and cabinet kind's
    /// scopes that `set` is in and has a file for, then 4:3 for a
    /// game with a border of its own whose side panels are off.
    fn inherited_layers(&mut self, set: &str) -> Vec<(Layer, Source)> {
        let mut out = vec![(self.defaults.clone(), Source::AllGames)];
        for sc in scope_chain(set).into_iter().rev() {
            let src = match sc {
                Scope::BoardFamily(_) => Source::BoardFamily,
                Scope::BoardRevision(_) => Source::BoardRevision,
                Scope::Cabinet(_) => Source::Cabinet,
                Scope::Default | Scope::Game(_) => continue,
            };
            let l = self.scope_layer(&sc.name(), src);
            if !l.is_empty() {
                out.push((l, src));
            }
        }
        if model2::panels::has(set) && !self.side_panels(set) {
            let shape = Layer::from([("wide".to_string(), Aspect::Four3.name().to_string())]);
            out.push((shape, Source::Default));
        }
        out
    }

    /// Whether `set`'s side panels are on: its own setting, or this run's.
    fn side_panels(&mut self, set: &str) -> bool {
        let cli = self.cli.get("side_panels").cloned();
        cli.or_else(|| self.game_layer(set).get("side_panels").cloned()).is_none_or(|v| v.trim() != "false")
    }

    /// The scope `name`'s layer (`scopes/<name>.txt`, read the first time).
    fn scope_layer(&mut self, name: &str, src: Source) -> Layer {
        if let Some(l) = self.scopes.get(name) {
            return l.clone();
        }
        let p = self.scope_file(name);
        let text = read_text(&p);
        self.kept.read(&p, held(&text, |k| scope_takes(src, k)));
        let l = scope_from_text(&p, &text, src);
        self.scopes.insert(name.to_string(), l.clone());
        l
    }

    /// `layers` (lowest first) over the built-in defaults. A layer's
    /// preset sets the rows it describes before the layer's own settings
    /// apply, so a row given beside it wins; a preset whose rows then
    /// don't all match becomes Custom.
    fn stack(layers: &[(&Layer, Source)], set: &str) -> (GameSettings, [Source; KEYS.len()]) {
        let game = romset::games::find(set).ok();
        let mut v = GameSettings::default();
        let mut source = [Source::Default; KEYS.len()];
        let mut old = false;
        for (layer, name) in layers {
            if let Some(p) = layer.get("preset").and_then(|p| Preset::parse(p)) {
                v.apply_preset(p, game);
                for (i, k) in KEYS.iter().enumerate() {
                    if *k == "preset" || (p != Preset::Custom && PRESET_KEYS.contains(k)) {
                        source[i] = *name;
                    }
                }
                if old && p != Preset::Custom && !layer.contains_key("shader") {
                    (v.shader, old) = (gpu::Filter::Off, false);
                    source[KEYS.iter().position(|k| *k == "shader").expect("a key")] = *name;
                }
            }
            if layer.contains_key("shader") {
                old = old_filter(layer);
            }
            for (i, k) in KEYS.iter().enumerate() {
                if let Some(x) = layer.get(*k).filter(|_| *k != "preset") {
                    if v.set(k, x) {
                        source[i] = *name;
                    }
                }
            }
        }
        (v.settled(game), source)
    }

    /// Keep what changed from what `set` resolves to in `new`, as `set`'s
    /// own settings: only where it differs from the system's (the defaults
    /// for all games). A changed setting the command line gave is the
    /// player's from then on. Saves what changed.
    pub fn edit(&mut self, set: &str, new: &GameSettings) {
        let was = self.game_layer(set).clone();
        let (all, game) = self.apply_edit(set, new, false);
        if self.holding {
            self.held_all |= all;
            if game {
                self.held_games.entry(set.to_string()).or_insert(was);
            }
            return;
        }
        if all {
            self.save();
        }
        if game {
            self.save_game(set, &was, &[]);
        }
    }

    /// Settings for a test: kept nowhere, read from nowhere.
    #[cfg(test)]
    pub fn for_test() -> Settings {
        let nowhere = std::env::temp_dir().join("remodel-nowhere");
        Settings { no_write: true, root: Some(nowhere), ..Settings::default() }
    }

    /// Settings for a test, kept in `dir` and read from its files.
    #[cfg(test)]
    pub fn for_test_in(dir: &Path) -> Settings {
        let text = std::fs::read_to_string(dir.join("play-settings.txt")).unwrap_or_default();
        let s = Settings { root: Some(dir.to_path_buf()), ..Settings::parse(&text) };
        s.kept.read(&dir.join("play-settings.txt"), s.held(&text));
        s
    }

    #[cfg(test)]
    pub fn holds_writes(&self) -> bool {
        self.holding
    }

    /// Keep edits back from the files while `hold`; write them when it ends.
    /// What the settings resolve to changes at once either way.
    pub fn hold_writes(&mut self, hold: bool) {
        self.holding = hold;
        if hold {
            return;
        }
        if std::mem::take(&mut self.held_all) {
            self.save();
        }
        for (set, was) in std::mem::take(&mut self.held_games) {
            self.save_game(&set, &was, &[]);
        }
    }

    /// The system settings (the defaults for all games) with `new`'s
    /// changes: System settings edits these, and no game's own change.
    pub fn edit_system(&mut self, new: &GameSettings) {
        if self.apply_edit("", new, true).0 {
            if self.holding {
                self.held_all = true;
            } else {
                self.save();
            }
        }
    }

    /// The inherited settings alone: what a game with none of its own plays
    /// with, from the defaults for all games and the board family, board
    /// revision and cabinet kind scopes it is in (as `set` has them: a
    /// preset like Smooth modern is per game).
    pub fn system_for(&mut self, set: &str) -> GameSettings {
        self.inherited(set).0
    }

    /// [`Settings::system_for`], and where each value comes from.
    pub fn inherited(&mut self, set: &str) -> (GameSettings, [Source; KEYS.len()]) {
        let layers = self.inherited_layers(set);
        let layers: Vec<(&Layer, Source)> = layers.iter().map(|(l, s)| (l, *s)).collect();
        Self::stack(&layers, set)
    }

    /// [`Settings::edit`] without saving: whether the defaults for all
    /// games and the game's own changed. `for_all`: the change is the
    /// system's (`set` empty); else `set`'s own.
    ///
    /// A preset other than Custom is kept as itself: the rows it sets are
    /// stored only where they differ from what it sets (smooth motion and
    /// run-ahead changed after choosing it). Custom keeps its rows, each
    /// where it differs from the layers below.
    fn apply_edit(&mut self, set: &str, new: &GameSettings, for_all: bool) -> (bool, bool) {
        let game = romset::games::find(set).ok();
        let new = new.clone().settled(game);
        let old = if set.is_empty() { self.system_for(set) } else { self.resolve(set).0 };
        let under = if for_all { GameSettings::default() } else { self.system_for(set) };
        let mut derived = GameSettings::default();
        derived.apply_preset(new.preset, game);
        let changed_preset = new.preset != old.preset;
        let all_before = self.defaults.clone();
        let own_before = if set.is_empty() { Layer::new() } else { self.game_layer(set).clone() };
        for k in KEYS {
            // A new preset sets its rows again, whatever they were.
            let forced = changed_preset && (k == "preset" || PRESET_KEYS.contains(&k));
            let v = new.get(k);
            if k == "shader" || v == old.get(k) && !forced {
                continue;
            }
            self.cli.remove(k);
            let baseline =
                if new.preset != Preset::Custom && PRESET_KEYS.contains(&k) { derived.get(k) } else { under.get(k) };
            if for_all {
                if v == baseline {
                    self.defaults.remove(k);
                } else {
                    self.defaults.insert(k.to_string(), v);
                }
                if !set.is_empty() {
                    self.game_layer(set).remove(k);
                }
            } else {
                let own = self.game_layer(set);
                if v == baseline {
                    own.remove(k);
                } else {
                    own.insert(k.to_string(), v);
                }
            }
        }
        let shader = new.shader != old.shader;
        if shader || changed_preset {
            self.write_filter(set, &new, for_all, shader);
        }
        let own_now = if set.is_empty() { Layer::new() } else { self.game_layer(set).clone() };
        (self.defaults != all_before, own_now != own_before)
    }

    /// Keep `value` of `key` as `set`'s own, even where it is what the
    /// system has (a Model 3 set's edge smoothing, which the system's never
    /// gives it: `m3::menu::edit`); None: it has none of its own. Saves.
    pub fn set_own(&mut self, set: &str, key: &str, value: Option<&str>) {
        self.cli.remove(key);
        let was = self.game_layer(set).clone();
        let own = self.game_layer(set);
        match value {
            Some(v) => drop(own.insert(key.to_string(), v.to_string())),
            None => drop(own.remove(key)),
        }
        if *own == was {
            return;
        }
        if self.holding {
            self.held_games.entry(set.to_string()).or_insert(was);
            return;
        }
        self.save_game(set, &was, &[key]);
    }

    /// What `set` would play with if it had nothing of its own for `key`,
    /// and where each value comes from. (A style goes with all it sets.)
    pub fn without_own(&mut self, set: &str, key: &str) -> (GameSettings, [Source; KEYS.len()]) {
        let mut own = if set.is_empty() { Layer::new() } else { self.game_layer(set).clone() };
        own.remove(key);
        if key == "preset" {
            own.retain(|k, _| !PICTURE_KEYS.contains(&k.as_str()));
        }
        let mut layers = self.inherited_layers(set);
        layers.push((own, Source::Game));
        layers.push((self.cli.clone(), Source::CommandLine));
        let layers: Vec<(&Layer, Source)> = layers.iter().map(|(l, s)| (l, *s)).collect();
        Self::stack(&layers, set)
    }

    /// The `shader` line of the layer an edit goes to: written where the
    /// filter would read otherwise without it (also when only the style
    /// changed: choosing one never changes the filter), and gone where the
    /// filter was changed to what lies under. `changed`: the filter was.
    fn write_filter(&mut self, set: &str, new: &GameSettings, for_all: bool, changed: bool) {
        self.cli.remove("shader");
        let all = for_all || set.is_empty();
        if all && !set.is_empty() {
            let own = self.game_layer(set);
            own.remove("shader");
            own.remove(CRT_KEY);
        }
        let mut without = if all { self.defaults.clone() } else { self.game_layer(set).clone() };
        without.remove("shader");
        without.remove(CRT_KEY);
        let mut layers = if all { Vec::new() } else { self.inherited_layers(set) };
        layers.push((without, if all { Source::AllGames } else { Source::Game }));
        let layers: Vec<(&Layer, Source)> = layers.iter().map(|(l, s)| (l, *s)).collect();
        let differs = Self::stack(&layers, set).0.shader != new.shader;
        let layer = if all { &mut self.defaults } else { self.game_layer(set) };
        if differs || changed {
            layer.remove(CRT_KEY);
            layer.remove("shader");
        }
        if differs {
            layer.insert("shader".into(), new.shader.name().into());
        }
    }

    /// Whether taking `key` out of `set`'s own settings would change its
    /// value: not so for a value its picture style gives, which has no line
    /// of its own to take. (A style goes with all it sets.)
    pub fn removal_changes(&mut self, set: &str, key: &str) -> bool {
        if set.is_empty() || !self.game_layer(set).contains_key(key) {
            return false;
        }
        self.without_own(set, key).0.get(key) != self.resolve(set).0.get(key)
    }

    /// Drop `keys` from `set`'s own settings (a row's "reset to system").
    /// Saves.
    #[cfg(test)]
    /// Before keys of `set`'s go: what else its file says by now. (One that
    /// can't be read can't be saved either, which says why.)
    fn reread(&mut self, set: &str) {
        if let Ok(g) = romset::games::find(set) {
            let _ = self.refresh(Scope::Game(g.id));
        }
    }

    #[cfg(test)]
    pub fn reset_keys(&mut self, set: &str, keys: &[&str]) {
        self.reread(set);
        let was = self.game_layer(set).clone();
        self.game_layer(set).retain(|k, _| !keys.contains(&k.as_str()));
        self.save_game(set, &was, keys);
    }

    /// How many of `set`'s settings differ from the system's, as the
    /// footer says: the picture's rows (a style and what it sets) count
    /// as one.
    #[cfg(test)]
    pub fn differing(&mut self, set: &str) -> usize {
        let mine = self.resolve(set).0;
        let system = self.system_for(set);
        let own = self.game_layer(set).clone();
        let picture = |k: &str| k == "preset" || PICTURE_KEYS.contains(&k);
        let differs = |k: &str| mine.get(k) != system.get(k);
        let others = KEYS.iter().filter(|k| !picture(k) && own.contains_key(**k) && differs(k)).count();
        let styled = KEYS.iter().any(|k| picture(k) && differs(k));
        others + styled as usize
    }

    /// The games among `sets` whose own settings include any of `keys`
    /// (what a System settings page says other games keep).
    pub fn games_keeping(&mut self, sets: &[&str], keys: &[&str]) -> Vec<String> {
        sets.iter()
            .filter(|set| {
                let own = self.game_layer(set);
                keys.iter().any(|k| own.contains_key(*k))
            })
            .map(|s| s.to_string())
            .collect()
    }

    /// Drop `set`'s own settings: it plays with the defaults for all games.
    #[cfg(test)]
    pub fn reset_game(&mut self, set: &str) {
        self.reread(set);
        let was = std::mem::take(self.game_layer(set));
        self.save_game(set, &was, &KEYS);
    }

    /// Keep `set`'s own settings, which were `was`; `named` as in
    /// [`Settings::try_save`].
    fn save_game(&mut self, set: &str, was: &Layer, named: &[&str]) {
        let own = self.game_layer(set).clone();
        let r = self.try_save_game(set, &own, named);
        if let Err(e) = &r {
            eprintln!("warning: {set}'s settings could not be saved: {e}");
        }
        self.kept.ended(r);
        self.follow(set, Some(was), &own);
    }

    /// `parent`'s own settings went from `was` to `now`: so did those of its
    /// variants that read its file.
    fn follow(&mut self, parent: &str, was: Option<&Layer>, now: &Layer) {
        let same = |l: &Layer| was.is_none_or(|w| w == l);
        let reads = |id: &&String| parent_of(id).as_deref() == Some(parent) && !self.game_file(id).exists();
        let ids: Vec<String> = self.games.iter().filter(|(id, l)| same(l) && reads(id)).map(|g| g.0.clone()).collect();
        self.games.extend(ids.into_iter().map(|id| (id, now.clone())));
    }

    /// Read a scope's file again: what was written there meanwhile counts,
    /// under what was changed here and could not be saved.
    fn refresh(&mut self, scope: Scope) -> std::io::Result<()> {
        if self.no_write {
            return Ok(());
        }
        let name = scope.name();
        let (file, src) = match scope {
            Scope::Default => (self.at("play-settings.txt"), None),
            Scope::Game(id) => (self.game_file(id), None),
            Scope::BoardFamily(_) => (self.scope_file(&name), Some(Source::BoardFamily)),
            Scope::BoardRevision(_) => (self.scope_file(&name), Some(Source::BoardRevision)),
            Scope::Cabinet(_) => (self.scope_file(&name), Some(Source::Cabinet)),
        };
        if let Scope::Game(id) = scope {
            if let Some(p) = parent_of(id).filter(|_| !file.exists()) {
                // (A Model 3 set's parent, `model3/PARENT`, is no `Scope` of
                // its own: its file is read again as the set's would be.)
                let l = match romset::games::find(&p) {
                    Ok(g) => {
                        self.refresh(Scope::Game(g.id))?;
                        self.game_layer(g.id).clone()
                    }
                    Err(_) => {
                        let f = self.game_file(&p);
                        let text = keep::read(&f)?.unwrap_or_default();
                        layer(&f, lines(&text))
                    }
                };
                self.games.insert(id.to_string(), l);
                return Ok(());
            }
        }
        let text = keep::read(&file)?.unwrap_or_default();
        let mut now = match src {
            Some(src) => scope_from_text(&file, &text, src),
            None => layer(&file, lines(&text)),
        };
        let here = match scope {
            Scope::Default => Some(self.defaults.clone()),
            Scope::Game(id) => self.games.get(id).cloned(),
            _ => self.scopes.get(&name).cloned(),
        };
        let mut base = held(&text, |k| src.is_none_or(|s| scope_takes(s, k)));
        if let Some(mut was) = self.kept.held(&file) {
            // (The rest of `play-settings.txt` stays as it was read.)
            base.extend(was.iter().filter(|(k, _)| key_class(k).is_none()).map(|(k, v)| (k.clone(), v.clone())));
            migrate_temporal(&mut was);
            migrate_crt(&mut was);
            for k in KEYS {
                match here.as_ref().map(|l| l.get(k)).filter(|v| *v != was.get(k)) {
                    Some(Some(v)) => drop(now.insert(k.to_string(), v.clone())),
                    Some(None) => drop(now.remove(k)),
                    None => {}
                }
            }
        }
        self.kept.read(&file, base);
        match scope {
            Scope::Default => self.defaults = now,
            Scope::Game(id) => {
                self.games.insert(id.to_string(), now.clone());
                self.follow(id, here.as_ref(), &now);
            }
            _ => drop(self.scopes.insert(name, now)),
        }
        Ok(())
    }

    /// Write `own` as `set`'s own settings; `named` as in [`Settings::try_save`].
    fn try_save_game(&self, set: &str, own: &Layer, named: &[&str]) -> std::io::Result<()> {
        if self.no_write {
            return Ok(());
        }
        let head = format!("# remodel-play settings for {set}");
        let mut text = format!("{head} (only where it differs from all games'); {}\n", written_by());
        for (k, v) in own {
            text += &format!("{k} = {v}\n");
        }
        // A variant whose parent has settings keeps an empty file: removing it would
        // bring the parent's back.
        let none = format!("{head}: none of its own (not its parent's either)\n");
        let keep = parent_of(set).is_some_and(|q| self.game_file(&q).exists());
        let ours = |l: &str| l.starts_with(&head);
        self.kept.write(&self.game_file(set), own, named, &text, ours, keep.then_some(&none))
    }
}

/// Where the controls of `id` (a game's set, or `model3/SET` for the
/// Model 3 player's) remapped are kept: only what differs from its
/// defaults (`romset::bindings`), in `<data dir>/<id>/controls.txt`.
fn bindings_path(id: &str) -> PathBuf {
    data_dir().join(id).join("controls.txt")
}

/// The file the game's remaps are read from: its own, or while a variant
/// has none its parent's (read-only; the first change writes the variant's own).
fn bindings_read_path(dir: &Path, game: &romset::Game) -> PathBuf {
    read_path_in(dir, game.id, game.parent, "controls.txt")
}

/// The game's bindings: its manifest's, with its kind of cabinet's `profile`
/// (the one [`crate::joy::Joy`] holds) over them, and the player's changes.
pub fn load_bindings(game: &'static romset::Game, profile: &Profile) -> romset::Bindings {
    load_bindings_in(&data_dir(), game, profile)
}

fn load_bindings_in(dir: &Path, game: &'static romset::Game, profile: &Profile) -> romset::Bindings {
    let text = read_text(&bindings_read_path(dir, game));
    let reserved = romset::bindings::RESERVED_KEYS;
    // The wheel (and more) set up for every game of the kind, under the game's own.
    romset::Bindings::with_profile(&game.controls, profile, &text, reserved)
}

/// Keep the player's changes (removing the file when there are none).
pub fn save_bindings(game: &romset::Game, b: &romset::Bindings) {
    save_bindings_of(game.id, game.parent, b)
}

/// The bindings of `controls`, with the changes kept for `id`: its own,
/// or while a variant has none its `parent`'s (read-only; the first
/// change writes the variant's own), over `profile` (its kind of
/// cabinet's, as [`load_bindings`] has a Model 2 game's). The Model 3
/// player's.
pub fn load_bindings_of(
    id: &str,
    parent: Option<&str>,
    controls: &'static romset::Controls,
    profile: &Profile,
) -> romset::Bindings {
    let text = read_text(&read_path_in(&data_dir(), id, parent, "controls.txt"));
    romset::Bindings::with_profile(controls, profile, &text, romset::bindings::RESERVED_KEYS)
}

/// Keep the changes in `b` for `id` (removing the file when there are
/// none).
pub fn save_bindings_of(id: &str, parent: Option<&str>, b: &romset::Bindings) {
    use crate::joy::devices::{remove_whole, write_whole};
    let tell = |r: std::io::Result<()>| {
        if let Err(e) = r {
            eprintln!("warning: {id}'s controls could not be saved: {e}");
        }
    };
    let p = bindings_path(id);
    let text = b.overrides();
    if text.is_empty() {
        // Keep an empty file for a variant whose parent has remaps, so the parent's don't return.
        if parent.is_some_and(|q| data_dir().join(q).join("controls.txt").exists()) {
            tell(write_whole(
                &p,
                &format!("# remodel-play controls for {id}: the defaults (not its parent's remaps)\n"),
            ));
        } else if p.exists() {
            tell(remove_whole(&p));
        }
        return;
    }
    let text = format!("# remodel-play controls for {id} (only changes from its defaults); {}\n{text}", written_by());
    tell(write_whole(&p, &text));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The two ways docs/play.md sets up a stick for each of Virtual-On's levers, as written.
    #[test]
    fn the_guides_two_sticks_load() {
        let doc = include_str!("../../../docs/play.md");
        let blocks: Vec<&str> = doc.split("```text\n").filter_map(|b| b.split("```").next()).collect();
        let blocks: Vec<&str> = blocks.into_iter().filter(|b| b.contains("joy:045e:028e#2/")).collect();
        let &[kind, own] = &blocks[..] else { panic!("{} examples", blocks.len()) };
        let here = |s: &str| s.replace("os = windows", &format!("os = {}", romset::bindings::joy::this_os()));
        let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/guide-sticks");
        let _ = std::fs::remove_dir_all(&d);
        let von = romset::games::find("von").unwrap();
        let by_kind = load_bindings_in(&d, von, &Profile::parse(&here(kind), &[]));
        std::fs::create_dir_all(d.join("von")).unwrap();
        std::fs::write(d.join("von/controls.txt"), here(own)).unwrap();
        let by_game = load_bindings_in(&d, von, &Profile::default());
        let all = |b: &romset::Bindings| -> Vec<_> {
            b.slots().iter().map(|s| (s.0, b.joy_for(s.0).to_vec())).filter(|s| !s.1.is_empty()).collect()
        };
        assert_eq!(all(&by_kind).len(), 14, "two levers with two buttons each, coin and start");
        assert_eq!(all(&by_kind), all(&by_game));
        std::fs::remove_dir_all(d).unwrap();
    }

    /// What is set up for a kind of cabinet reaches every game of it, of
    /// every kind that has names, under the game's own lines.
    #[test]
    fn every_kinds_profile_reaches_its_games_as_they_load() {
        use romset::bindings::profile::{role_analog, role_name, roles};
        use romset::Cabinet;
        let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/load-bindings");
        let _ = std::fs::remove_dir_all(&d);
        let os = romset::bindings::joy::this_os();
        let mut kinds = Vec::new();
        for g in romset::games::ALL {
            // The first role of the kind that is not a coin or start, else the coin.
            let (_, role) = roles(g.cabinet).next().unwrap_or((1, romset::controls::RoleKind::Coin));
            let end = if role_analog(role) { ".axis" } else { "" };
            let line = format!("{}{end} = joy:1209:0001/b3", role_name(role).unwrap());
            let p = Profile::parse(&format!("os = {os}\n{line}\n"), &[]);
            let bound = |b: &romset::Bindings| -> Vec<_> {
                b.slots().iter().filter(|s| !b.joy_for(s.0).is_empty()).map(|s| s.0).collect()
            };
            let b = load_bindings_in(&d, g, &p);
            if g.cabinet == Cabinet::Special {
                assert!(bound(&b).is_empty(), "{}: its kind has no names", g.id);
                continue;
            }
            assert_eq!(bound(&b).len(), 1, "{} ({:?}): {line}", g.id, g.cabinet);
            kinds.push(g.cabinet);
            // Its own line, for nothing there, comes first.
            let slot = bound(&b)[0];
            let mut own = b.clone();
            own.set_joy(slot, Some(Vec::new()));
            std::fs::create_dir_all(d.join(g.id)).unwrap();
            std::fs::write(d.join(g.id).join("controls.txt"), own.overrides()).unwrap();
            assert!(bound(&load_bindings_in(&d, g, &p)).is_empty(), "{}", g.id);
        }
        for k in Cabinet::ALL.into_iter().filter(|k| *k != Cabinet::Special) {
            assert!(kinds.contains(&k), "{k:?}");
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    pub(super) fn folder(name: &str) -> PathBuf {
        let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch").join(name);
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Settings kept in `d`, read from its files.
    pub(super) fn kept_in(d: &Path) -> Settings {
        let text = std::fs::read_to_string(d.join("play-settings.txt")).unwrap_or_default();
        let s = Settings { root: Some(d.to_path_buf()), ..Settings::parse(&text) };
        s.kept.read(&d.join("play-settings.txt"), s.held(&text));
        s
    }

    /// While a slider is dragged the value counts at once, and the file is
    /// written when it is let go.
    #[test]
    fn a_held_edit_is_written_when_it_is_let_go() {
        let d = folder("settings-held");
        let (all, own) = (d.join("play-settings.txt"), d.join("daytona/settings.txt"));
        let read = |p: &Path| std::fs::read_to_string(p).unwrap_or_default();
        let mut s = kept_in(&d);
        s.hold_writes(true);
        let mut v = s.resolve("daytona").0;
        for n in 1..=3 {
            v.brightness = n;
            s.edit("daytona", &v);
            let mut system = s.system_for("");
            system.brightness = n;
            s.edit_system(&system);
        }
        assert_eq!(s.system_for("").brightness, 3);
        assert_eq!((read(&all), read(&own)), (String::new(), String::new()), "not yet");
        s.hold_writes(false);
        assert_eq!(kept_in(&d).system_for("").brightness, 3);
        assert!(read(&all).contains("brightness"));
        std::fs::remove_dir_all(d).unwrap();
    }

    /// The files the player writes today, saved again with nothing changed,
    /// are the same bytes; and so is all of one written by hand but the line
    /// that changed.
    #[test]
    fn a_save_changes_only_what_changed() {
        let d = folder("settings-kept");
        let (all, own) = (d.join("play-settings.txt"), d.join("daytona/settings.txt"));
        let read = |p: &Path| std::fs::read_to_string(p).unwrap();
        // As the player makes them.
        let mut s = kept_in(&d);
        s.played("daytona");
        s.vrr = true;
        s.packs_root = Some("/packs = here".into());
        s.versions.insert("daytona".into(), "daytonas".into());
        s.defaults.insert("aa".into(), "4".into());
        s.save();
        assert_eq!(read(&all), s.text());
        let mut v = s.resolve("daytona").0;
        assert!(v.set("sfx_db", "4"));
        s.edit("daytona", &v);
        for mark in ["", "# mine\r\nfuture_key = 1\r\nrender = junk\r\n"] {
            for p in [&all, &own] {
                std::fs::write(p, format!("{}{mark}", read(p))).unwrap();
            }
            let was = (read(&all), read(&own));
            let mut s = kept_in(&d);
            s.game_layer("daytona");
            s.save();
            let own_was = s.game_layer("daytona").clone();
            s.save_game("daytona", &own_was, &[]);
            assert_eq!((read(&all), read(&own)), was, "nothing changed");
            // Changed by hand while the player runs, then something else here.
            std::fs::write(&all, was.0.replace("aa = 4", "aa = 8")).unwrap();
            s.vrr = false;
            s.save();
            assert_eq!(read(&all), was.0.replace("aa = 4", "aa = 8").replace("vrr = true\n", ""));
            std::fs::write(&all, &was.0).unwrap();
            s.reset_game("daytona");
            assert_eq!(own.exists(), !mark.is_empty(), "nothing of the player's is left, the rest stays");
            if own.exists() {
                // (Every line with a key of the player's goes, junk too.)
                let mark = mark.replace("render = junk\r\n", "");
                assert!(read(&own).ends_with(&mark) && !read(&own).contains("sfx_db"));
            }
            std::fs::write(&own, &was.1).unwrap();
        }
        // An old file's `temporal` meant the resolution too: both are written once it is saved.
        std::fs::write(&all, "temporal = 75\n").unwrap();
        let mut s = kept_in(&d);
        s.defaults.insert("temporal".into(), "off".into());
        s.save();
        let saved = concat!("temporal = off\nrender = 75\nwritten_by = ", env!("CARGO_PKG_VERSION"), "\n");
        assert_eq!(read(&all), saved);
        // What can't be read is not written over.
        std::fs::write(&all, [b'a', 0xff]).unwrap();
        s.vrr = true;
        assert!(s.try_save(&[]).is_err());
        assert_eq!(std::fs::read(&all).unwrap(), [b'a', 0xff]);
        // Told once, and again only after a save that worked.
        s.save();
        assert!(s.save_failure().is_some_and(|e| e.contains("play-settings.txt")));
        s.save();
        assert_eq!(s.save_failure(), None);
        std::fs::write(&all, "").unwrap();
        s.save();
        std::fs::write(&all, [b'a', 0xff]).unwrap();
        s.save();
        assert!(s.save_failure().is_some() && s.save_failure().is_none());
        std::fs::remove_dir_all(d).unwrap();
    }

    /// What is reset goes from the file as it is by then, and nothing else.
    #[test]
    fn a_reset_reads_the_file_again_and_a_variant_follows_its_parent() {
        let d = folder("settings-reset");
        let own = d.join("daytona/settings.txt");
        let set = romset::variants::all().iter().find(|v| parent_of(v.id).as_deref() == Some("daytona")).unwrap().id;
        std::fs::create_dir_all(d.join("daytona")).unwrap();
        std::fs::write(&own, "aa = 4\n").unwrap();
        let mut s = kept_in(&d);
        assert_eq!((s.resolve("daytona").0.get("aa"), s.resolve(set).0.get("aa")), ("4".into(), "4".into()));
        std::fs::write(&own, "aa = 8\nsfx_db = 4\nmine = 1\n").unwrap();
        s.reset_keys("daytona", &["aa"]);
        assert_eq!(std::fs::read_to_string(&own).unwrap(), "sfx_db = 4\nmine = 1\n");
        assert_eq!((s.resolve("daytona").0.get("sfx_db"), s.resolve(set).0.get("sfx_db")), ("4".into(), "4".into()));
        let mut v = s.resolve("daytona").0;
        assert!(v.set("sfx_db", "6"));
        s.edit("daytona", &v);
        assert_eq!(s.resolve(set).0.get("sfx_db"), "6", "it plays with its parent's");
        std::fs::write(&own, "aa = 8\nmine = 1\n").unwrap();
        s.reset_game("daytona");
        assert_eq!(std::fs::read_to_string(&own).unwrap(), "mine = 1\n");
        assert!(s.game_layer("daytona").is_empty() && s.game_layer(set).is_empty());
        // One that could not be saved is still in force after a file is read again.
        std::fs::remove_file(&own).unwrap();
        std::fs::create_dir(&own).unwrap();
        assert!(v.set("sfx_db", "4"));
        s.edit("daytona", &v);
        std::fs::remove_dir(&own).unwrap();
        std::fs::write(&own, "aa = 8\n").unwrap();
        s.reset_keys("daytona", &["bezel"]);
        assert_eq!(std::fs::read_to_string(&own).unwrap(), "aa = 8\nsfx_db = 4\n");
        // With no game there is no game's file to read.
        std::fs::write(d.join("settings.txt"), "sfx_db = 4\n").unwrap();
        assert_ne!(s.resolve("").0.get("sfx_db"), "4");
        std::fs::remove_dir_all(d).unwrap();
    }

    /// `bezel_fill = auto|dark|spill|wings`: reads, names itself back,
    /// is refused otherwise, is layered like any key (the flag's value is the
    /// command line's layer) and is one of the bezel keys.
    #[test]
    fn the_bezel_fill_key_parses_and_layers() {
        use crate::bezel_frame::Fill;
        let mut g = GameSettings::default();
        assert_eq!((g.bezel_fill, g.get("bezel_fill")), (None, "auto".to_string()));
        for f in Fill::ALL {
            assert!(g.set("bezel_fill", f.name()), "{}", f.name());
            assert_eq!((g.bezel_fill, g.get("bezel_fill")), (Some(f), f.name().to_string()));
        }
        assert!(g.set("bezel_fill", "auto") && g.bezel_fill.is_none());
        let before = g.clone();
        assert!(!g.set("bezel_fill", "tiled") && g == before, "an unknown fill changes nothing");
        assert!(!g.set("bezel_fill", "mirror") && g == before, "mirror was removed");
        assert!(BEZEL_KEYS.contains(&"bezel_fill") && KEYS.contains(&"bezel_fill"));
        let mut s = Settings { no_write: true, ..Settings::default() };
        s.defaults.insert("bezel_fill".into(), "dark".into());
        assert_eq!(s.resolve("daytona").0.bezel_fill, Some(Fill::Dark), "all games");
        s.cli.insert("bezel_fill".into(), "spill".into());
        let (v, why) = s.resolve("daytona");
        assert_eq!(v.bezel_fill, Some(Fill::Spill), "--bezel-fill beats it");
        let at = KEYS.iter().position(|k| *k == "bezel_fill").unwrap();
        assert_eq!(why[at], Source::CommandLine);
    }

    /// `edge_glow = auto|on|off` (auto by default) is one of the bezel keys:
    /// the mode comes from it and Frame.
    #[test]
    fn the_edge_glow_key_parses() {
        let mut g = GameSettings::default();
        use crate::surround::Glow;
        assert_eq!((g.edge_glow, g.get("edge_glow")), (Glow::Auto, "auto".to_string()));
        assert!(g.set("edge_glow", "on") && g.edge_glow == Glow::On && g.get("edge_glow") == "on");
        assert!(g.set("edge_glow", "off") && g.edge_glow == Glow::Off);
        assert!(!g.set("edge_glow", "false") && g.edge_glow == Glow::Off);
        assert!(g.set("edge_glow", "auto") && g.edge_glow == Glow::Auto);
        assert_eq!(Settings::parse("rom = x\n").resolve("daytona").0.edge_glow, Glow::Auto, "no key: auto");
        let before = g.clone();
        assert!(!g.set("edge_glow", "spill") && g == before);
        assert!(!g.set("surround", "both"), "surround is no longer a key");
        assert!(!KEYS.contains(&"surround") && !BEZEL_KEYS.contains(&"surround"));
        assert!(KEYS.contains(&"edge_glow") && BEZEL_KEYS.contains(&"edge_glow"));
    }

    #[test]
    fn a_no_write_settings_writes_no_file_by_any_path() {
        let files = || {
            (
                std::fs::read_to_string(path()).ok(),
                std::fs::read_to_string(game_path("daytona")).ok(),
                std::fs::read_to_string(game_path("hotd")).ok(),
            )
        };
        let mut s = Settings { no_write: true, ..Settings::default() };
        let before = files();
        let v0 = s.resolve("daytona").0;
        let mut v = v0.clone();
        v.bezel = !v.bezel;
        v.edge_glow = crate::surround::Glow::On;
        s.edit("daytona", &v);
        s.edit_system(&v);
        s.fullscreen = !s.fullscreen;
        s.played("daytona");
        s.save();
        s.reset_keys("daytona", &["bezel"]);
        s.reset_game("daytona");
        s.reset_game("hotd");
        assert_eq!(before, files(), "no file was written");
        // The edit itself still applied in memory before the resets.
        let mut t = Settings { no_write: true, ..Settings::default() };
        t.edit("daytona", &v);
        assert_eq!(t.resolve("daytona").0.bezel, v.bezel);
        assert_eq!(before, files());
    }

    #[test]
    fn bool_words() {
        for w in ["true", "1", "Yes", " ON "] {
            assert_eq!(parse_bool(w), Some(true), "{w}");
        }
        for w in ["false", "0", "No", "off"] {
            assert_eq!(parse_bool(w), Some(false), "{w}");
        }
        assert_eq!(parse_bool("maybe"), None);
        assert_eq!(parse_bool(""), None);
    }

    #[test]
    fn a_variant_reads_its_parents_files_until_it_has_its_own() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/variant-fallback-test");
        let _ = std::fs::remove_dir_all(&root);
        write(&root.join("topskatr/settings.txt"), "depth = on\n");
        // No file of its own: the parent's, for settings and controls alike.
        assert_eq!(
            read_path_in(&root, "topskatrj", Some("topskatr"), "settings.txt"),
            root.join("topskatr/settings.txt")
        );
        // A title never reads another's.
        assert_eq!(read_path_in(&root, "topskatr", None, "settings.txt"), root.join("topskatr/settings.txt"));
        // Once it writes its own (even an empty one) that is read.
        write(&root.join("topskatrj/settings.txt"), "# none\n");
        assert_eq!(
            read_path_in(&root, "topskatrj", Some("topskatr"), "settings.txt"),
            root.join("topskatrj/settings.txt")
        );
        // The parent's file is as it was.
        assert_eq!(std::fs::read_to_string(root.join("topskatr/settings.txt")).unwrap(), "depth = on\n");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A Model 3 version's settings are its title's until it has its own,
    /// as a Model 2 variant's are (docs/hw/model3.md).
    #[test]
    fn a_model_3_version_has_its_title_s_settings_till_it_has_its_own() {
        assert_eq!(parent_of("model3/vf3").as_deref(), Some("model3/vf3a"));
        assert_eq!(parent_of("model3/scudplus").as_deref(), Some("model3/scud"));
        assert_eq!(parent_of("model3/vf3a"), None);
        assert_eq!(parent_of("model3/nosuchset"), None);
        assert_eq!(parent_of("topskatrj").as_deref(), Some("topskatr"));
    }

    /// Settings with `set`'s own layer given (not read from disk).
    fn with_game(mut s: Settings, set: &str, own: &[(&str, &str)]) -> Settings {
        s.games.insert(set.into(), own.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect());
        s
    }

    /// Steering has its own keys, per game or for all games; a file without
    /// them gets the steering defaults.
    #[test]
    fn steering_tuning_has_its_own_keys() {
        let mut s = with_game(Settings::parse("stick_dead = 25\n"), "daytona", &[]);
        let t = s.resolve("daytona").0.tuning;
        assert_eq!(t.steer, crate::controls::Response::STEER);
        assert_eq!(t.stick.dead, 25);
        let s2 = Settings::parse("steer_dead = 12\nsteer_sens = 90\nsteer_curve = quick\nsteer_dead = 99\n");
        let t = with_game(s2, "daytona", &[]).resolve("daytona").0.tuning;
        assert_eq!((t.steer.dead, t.steer.sens, t.steer.curve), (12, 90, Curve::Quick));
        assert_eq!(t.stick, crate::controls::Response::STICK);
        let mut v = s.resolve("daytona").0;
        v.tuning.steer.dead = 3;
        s.games.insert("daytona".into(), Layer::new());
        let _ = s.apply_edit("daytona", &v, false);
        assert_eq!(s.games["daytona"].get("steer_dead").map(String::as_str), Some("3"));
        assert!(!s.defaults.contains_key("steer_dead"));
        s.games.insert("daytona".into(), Layer::new());
        let _ = s.apply_edit("daytona", &v, true);
        assert_eq!(s.defaults.get("steer_dead").map(String::as_str), Some("3"));
        assert!(!s.games["daytona"].contains_key("steer_dead"));
    }

    /// `steer_smooth` is kept like the other `steer_*` keys; old files and
    /// bad values get Light.
    #[test]
    fn force_feedback_keys() {
        let mut g = GameSettings::default();
        assert_eq!((g.get("force_feedback").as_str(), g.get("ff_gain").as_str()), ("rumble", "auto"));
        assert!(g.set("force_feedback", "off") && g.force_feedback == crate::ff::Mode::Off);
        assert!(g.set("force_feedback", "rumble") && g.force_feedback == crate::ff::Mode::Rumble);
        assert!(g.set("ff_gain", "40") && g.ff_gain == Some(40) && g.get("ff_gain") == "40");
        assert!(g.set("ff_gain", "auto") && g.ff_gain.is_none());
        for bad in ["101", "-1", "loud", ""] {
            assert!(!g.set("ff_gain", bad), "{bad}");
        }
        assert!(!g.set("force_feedback", "wheel"));
        // A per-game value overrides the system one, like the other settings.
        let mut s = with_game(
            Settings::parse("force_feedback = rumble\n"),
            "daytona",
            &[("force_feedback", "off"), ("ff_gain", "30")],
        );
        assert_eq!(s.resolve("srallyc").0.force_feedback, crate::ff::Mode::Rumble);
        let d = s.resolve("daytona").0;
        assert_eq!((d.force_feedback, d.ff_gain), (crate::ff::Mode::Off, Some(30)));
    }

    #[test]
    fn steering_smoothing_key() {
        use crate::steer::Smoothing;
        let mut s = Settings::parse("steer_dead = 5\n");
        assert_eq!(s.resolve("daytona").0.tuning.smooth, Smoothing::Light);
        let bad = Settings::parse("steer_smooth = silly\n");
        assert_eq!(with_game(bad, "daytona", &[]).resolve("daytona").0.tuning.smooth, Smoothing::Light);
        let ok = Settings::parse("steer_smooth = strong\n");
        assert_eq!(with_game(ok, "daytona", &[]).resolve("daytona").0.tuning.smooth, Smoothing::Strong);
        let mut v = s.resolve("daytona").0;
        v.tuning.smooth = Smoothing::Off;
        s.games.insert("daytona".into(), Layer::new());
        let _ = s.apply_edit("daytona", &v, false);
        assert_eq!(s.games["daytona"].get("steer_smooth").map(String::as_str), Some("off"));
        assert!(!s.defaults.contains_key("steer_smooth"));
        s.games.insert("daytona".into(), Layer::new());
        let _ = s.apply_edit("daytona", &v, true);
        assert_eq!(s.defaults.get("steer_smooth").map(String::as_str), Some("off"));
        assert!(!s.games["daytona"].contains_key("steer_smooth"));
    }

    /// The steering feel is kept like the other `steer_*` keys: per game or
    /// for all, Smooth (the default) without it, bad values ignored.
    #[test]
    fn steering_feel_keys() {
        use crate::steer::Feel;
        let mut s = Settings::parse("steer_dead = 5\n");
        let t = s.resolve("daytona").0.tuning;
        assert_eq!((t.feel, t.turn, t.back), (Feel::Smooth, 10, 6));
        let bad = Settings::parse("steer_feel = silly\nsteer_turn = 99\nsteer_back = x\n");
        let t = with_game(bad, "daytona", &[]).resolve("daytona").0.tuning;
        assert_eq!((t.feel, t.turn, t.back), (Feel::Smooth, 10, 6));
        let ok = Settings::parse("steer_feel = custom\nsteer_turn = 0\nsteer_back = 12\n");
        let t = with_game(ok, "daytona", &[("steer_feel", "arcade")]).resolve("daytona").0.tuning;
        assert_eq!((t.feel, t.turn, t.back), (Feel::Arcade, 0, 12));
        // Edited for this game only.
        let mut v = s.resolve("daytona").0;
        v.tuning.feel = Feel::Arcade;
        s.games.insert("daytona".into(), Layer::new());
        let _ = s.apply_edit("daytona", &v, false);
        assert_eq!(s.games["daytona"].get("steer_feel").map(String::as_str), Some("arcade"));
        assert!(!s.defaults.contains_key("steer_feel"));
        assert_eq!(s.resolve("daytona").0.tuning.feel, Feel::Arcade);
        assert_eq!(s.resolve("srallyc").0.tuning.feel, Feel::Smooth);
    }

    /// A stick moves a gun's crosshair unless a file says it points; kept
    /// per game or for all.
    #[test]
    fn the_gun_border_is_off_until_set_and_is_kept() {
        let mut s = Settings::parse("gun_border_width = 40\ngun_border_light = 5\n");
        let mut v = s.resolve("vcop").0;
        assert_eq!((v.gun_border, v.gun_border_width, v.gun_border_light), (false, 2, 100));
        assert!(v.set("gun_border", "true") && v.set("gun_border_width", "4") && v.set("gun_border_light", "60"));
        assert!(!v.set("gun_border_width", "0") && !v.set("gun_border_width", "6"));
        assert!(!v.set("gun_border_light", "19") && !v.set("gun_border_light", "101"));
        assert_eq!((v.gun_border, v.gun_border_width, v.gun_border_light), (true, 4, 60));
        s = with_game(s, "vcop", &[("gun_border", "true"), ("gun_border_width", "4"), ("gun_border_light", "60")]);
        let kept = s.resolve("vcop").0;
        assert_eq!((kept.gun_border, kept.get("gun_border_width")), (true, "4".to_string()));
        assert_eq!(kept.gun_border_light, 60);
        assert!(!s.resolve("hotd").0.gun_border);
    }

    /// The crosshair is as it always was until it is set.
    #[test]
    fn the_crosshair_is_white_until_set_and_is_kept() {
        let mut s = Settings::parse("crosshair_size = 40\ncrosshair_1 = mauve\n");
        let mut v = s.resolve("hotd").0;
        assert_eq!(v.sights, crate::sight::Sights::default());
        assert!(v.sights.on && v.sights.size == 100);
        for (k, set) in
            [("crosshair", "false"), ("crosshair_size", "150"), ("crosshair_1", "cyan"), ("crosshair_2", "pink")]
        {
            assert!(v.set(k, set) && v.get(k) == set, "{k}");
        }
        assert!(!v.set("crosshair_size", "74") && !v.set("crosshair_size", "301") && v.sights.size == 150);
        let _ = s.apply_edit("hotd", &v, false);
        assert_eq!(s.resolve("hotd").0.sights, v.sights);
        assert_eq!(s.resolve("vcop").0.sights, crate::sight::Sights::default());
    }

    #[test]
    fn stick_aim_is_off_until_set_and_is_kept() {
        let mut s = Settings::parse("stick_aim = silly\n");
        let v = s.resolve("hotd").0;
        assert_eq!((v.stick_point, v.get("stick_aim").as_str()), (false, "move"));
        let mut v = v;
        assert!(v.set("stick_aim", "point") && v.stick_point && v.get("stick_aim") == "point");
        assert!(!v.set("stick_aim", "both") && v.stick_point);
        let _ = s.apply_edit("hotd", &v, false);
        assert_eq!(s.games["hotd"].get("stick_aim").map(String::as_str), Some("point"));
        assert!(s.resolve("hotd").0.stick_point && !s.resolve("vcop").0.stick_point);
        let read = with_game(Settings::parse(""), "vcop", &[("stick_aim", "point")]).resolve("vcop").0;
        assert!(read.stick_point);
    }

    #[test]
    fn tuning_round_trips_and_old_files_have_the_old_reading() {
        // A file from before the Controls page: the defaults.
        let old = Settings::parse("sfx_db = 4\n");
        let mut s = old.clone();
        assert_eq!(s.resolve("hotd").0.tuning, Tuning::default());
        // Keys read, bad values ignored.
        let s2 = Settings::parse(
            "stick_dead = 25\nstick_sens = 120\nstick_curve = gentle\npedal_dead = 5\npedal_curve = nonsense\nstick_sens = 999\n",
        );
        let t = with_game(s2, "hotd", &[]).resolve("hotd").0.tuning;
        assert_eq!((t.stick.dead, t.stick.sens, t.stick.curve), (25, 120, Curve::Gentle));
        assert_eq!((t.pedal.dead, t.pedal.curve), (5, Curve::Linear));
        // Edited for this game only, then for all games.
        let mut v = s.resolve("hotd").0;
        v.tuning.stick.dead = 30;
        s.games.insert("hotd".into(), Layer::new());
        let _ = s.apply_edit("hotd", &v, false);
        assert_eq!(s.games["hotd"].get("stick_dead").map(String::as_str), Some("30"));
        assert!(!s.defaults.contains_key("stick_dead"));
        s.games.insert("hotd".into(), Layer::new());
        let _ = s.apply_edit("hotd", &v, true);
        assert_eq!(s.defaults.get("stick_dead").map(String::as_str), Some("30"));
        assert!(!s.games["hotd"].contains_key("stick_dead"));
        // And as text.
        let again = Settings::parse(&s.text());
        assert_eq!(again.defaults.get("stick_dead").map(String::as_str), Some("30"));
        // Old controls files still load.
        let b = romset::Bindings::with_overrides(
            &romset::games::find("topskatr").unwrap().controls,
            "jumpfront = KeyX pad:South\ncurving.axis = -RightStickX\nnonsense = 1\n",
            romset::bindings::RESERVED_KEYS,
        );
        assert!(!b.is_default(b.slot_named("jumpfront").unwrap()));
    }

    #[test]
    fn old_files_become_the_defaults_for_all_games() {
        let s = Settings::parse(
            "# remodel-play settings\nrom = rom\ngame = hotd\nsfx_db = 4\nwide = false\nfullscreen = true\n",
        );
        assert_eq!(s.game, "hotd");
        assert!(s.fullscreen);
        assert_eq!(s.defaults.get("sfx_db").map(String::as_str), Some("4"));
        assert_eq!(s.defaults.get("wide").map(String::as_str), Some("false"));
        assert!(!s.defaults.contains_key("rom") && !s.defaults.contains_key("fullscreen"));
        // And back: the same text.
        let again = Settings::parse(&s.text());
        assert_eq!((again.defaults, again.game, again.fullscreen), (s.defaults, s.game, s.fullscreen));
    }

    #[test]
    fn a_file_another_program_rewrote_reads_the_same() {
        // RecompLauncher keeps `play-settings.txt` as an INI file: a
        // section header, no spaces, CRLF, quotes, a byte order mark,
        // `True`, `;` comments, a key twice (the last wins).
        let text = "\u{feff}[remodel]\r\n; settings\r\nfullscreen=True\r\ngame=\"hotd\"\r\nsfx_db=4\r\nsfx_db = 5\r\n\
                    wide='false'\r\nrom=\"C:\\roms dir\"\r\nbezel=\"\"\r\n";
        let s = Settings::parse(text);
        assert!(s.fullscreen);
        assert_eq!(s.game, "hotd");
        assert_eq!(s.rom, PathBuf::from("C:\\roms dir"));
        assert_eq!(s.defaults.get("sfx_db").map(String::as_str), Some("5"));
        assert_eq!(s.defaults.get("wide").map(String::as_str), Some("false"));
        assert!(!s.defaults.contains_key("bezel"), "an empty value is not a bool");
        for (v, want) in [("true", true), ("TRUE", true), ("\"true\"", true), ("1", true), ("yes", true), ("on", true)]
            .into_iter()
            .chain([("false", false), ("0", false), ("", false), ("nonsense", false)])
        {
            assert_eq!(Settings::parse(&format!("fullscreen={v}")).fullscreen, want, "{v:?}");
        }
        // With no such line a player starts full screen (a new install).
        assert!(Settings::parse("[fullscreen]\nwindowed=true").fullscreen);
        assert!(Settings::parse("").fullscreen && Settings::parse("\r\n\r\n=\n==\n").fullscreen);
    }

    /// Variable refresh is player-wide and off by default: old files load
    /// unchanged, and Off is not written.
    #[test]
    fn a_game_opened_by_its_file_leaves_the_rom_folder_kept() {
        let mut s = Settings::parse("rom = mine\n");
        s.open_rom(PathBuf::from("/downloads"));
        assert_eq!(s.rom, PathBuf::from("/downloads"));
        assert!(s.text().contains("\nrom = mine\n"));
        s.rom = PathBuf::from("/other");
        assert!(s.text().contains("\nrom = /other\n"), "one chosen since is kept");
    }

    #[test]
    fn the_folder_of_an_opened_game_is_kept_once_it_is_chosen() {
        let (d, mut s) = made("opened", Some("rom = mine\n"));
        s.open_rom(PathBuf::from("/downloads"));
        s.keep_opened(Path::new("/other"));
        assert!(s.text().contains("\nrom = mine\n"), "another folder is the scan's to keep");
        s.keep_opened(Path::new("/downloads"));
        assert!(file(&d).contains("rom = /downloads\n"), "{}", file(&d));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_vrr_setting_round_trips() {
        let old = Settings::parse("game = hotd\nfullscreen = true\nsfx_db = 4\n");
        assert!(!old.vrr && !old.text().contains("vrr"));
        let mut s = Settings::parse("vrr = true\n");
        assert!(s.vrr && !s.defaults.contains_key("vrr"));
        assert!(Settings::parse(&s.text()).vrr);
        assert!(!Settings::parse("vrr = maybe\n").vrr);
        s.vrr = false;
        assert!(!s.text().contains("vrr"));
    }

    /// The performance overlay is a player-wide setting: off by default and
    /// not written then (old files are the same), kept when on, and a
    /// value it doesn't know reads as the default.
    #[test]
    fn the_overlay_setting_round_trips() {
        use crate::overlay::{Corner, Mode};
        let old = Settings::parse("game = hotd\nfullscreen = true\nsfx_db = 4\n");
        assert_eq!(old.overlay, Default::default());
        // (By its lines: the `rom` path may have the word in it, as a
        // checkout in a folder named for the overlay does.)
        let has_overlay = |s: &Settings| s.text().lines().any(|l| l.starts_with("overlay"));
        assert!(!has_overlay(&old));
        let mut s = Settings::parse("overlay = Full\noverlay_corner = right\n");
        assert_eq!((s.overlay.mode, s.overlay.corner), (Mode::Full, Corner::Right));
        assert!(!s.defaults.contains_key("overlay") && !s.defaults.contains_key("overlay_corner"));
        let again = Settings::parse(&s.text());
        assert_eq!(again.overlay, s.overlay);
        s.overlay.mode = Mode::Off;
        assert_eq!(Settings::parse(&s.text()).overlay.mode, Mode::Off);
        // Only non-default values are written: a corner alone is no `overlay = off`.
        assert!(s.text().contains("overlay_corner = right") && !s.text().contains("overlay = "));
        s.overlay.corner = Corner::Left;
        assert!(!has_overlay(&s));
        assert_eq!(Settings::parse("overlay = loud\n").overlay, Default::default());
    }

    #[test]
    fn aspect_16_9_is_a_value_of_wide_and_older_values_keep_their_meaning() {
        let mut g = GameSettings::default();
        assert_eq!(g.aspect, Aspect::Fit);
        for (text, want) in [("true", Aspect::Fit), ("false", Aspect::Four3), ("16:9", Aspect::Wide169)] {
            assert!(g.set("wide", text), "{text}");
            assert_eq!(g.aspect, want);
            assert_eq!(g.get("wide"), text, "written back as it was read");
        }
        assert!(!g.set("wide", "21:9") && g.aspect == Aspect::Wide169, "an unknown shape changes nothing");
        // As a file says it (True, quotes) and in a game's layer.
        let s = Settings::parse("wide = \"16:9\"\n");
        assert_eq!(s.defaults.get("wide").map(String::as_str), Some("16:9"));
        // The shapes: 16:9 is the window's up to 16:9, then 16:9; Fit up to 32:9; 4:3 always.
        let (lo, hi) = (4.0 / 3.0, 32.0 / 9.0);
        let at = |a: Aspect, w: f32| a.picture(w, lo, hi);
        assert_eq!(at(Aspect::Wide169, 21.0 / 9.0), 16.0 / 9.0);
        assert_eq!(at(Aspect::Wide169, 1.5), 1.5, "narrower than 16:9 it fits");
        assert_eq!(at(Aspect::Wide169, 1.0), lo);
        assert_eq!(at(Aspect::Fit, 21.0 / 9.0), 21.0 / 9.0);
        assert_eq!(at(Aspect::Four3, 21.0 / 9.0), lo);
    }

    /// A game with side panels has the shape all games have; without them it
    /// is 4:3, until its own settings say otherwise.
    #[test]
    fn a_game_without_its_side_panels_is_4_3() {
        let mut s = Settings::for_test();
        s.defaults.insert("wide".into(), "true".into());
        let at = KEYS.iter().position(|k| *k == "wide").unwrap();
        let mut g = s.resolve("bel").0;
        assert!(g.side_panels && g.get("wide") == "true");
        g.side_panels = false;
        s.edit("bel", &g);
        let (mut g, from) = s.resolve("bel");
        assert_eq!((g.get("wide").as_str(), from[at]), ("false", Source::Default));
        // On again: nothing of the 4:3 stays behind.
        g.side_panels = true;
        s.edit("bel", &g);
        let mut g = s.resolve("bel").0;
        assert_eq!(g.get("wide"), "true");
        g.side_panels = false;
        s.edit("bel", &g);
        let mut g = s.resolve("bel").0;
        g.set("wide", "true");
        s.edit("bel", &g);
        let (g, from) = s.resolve("bel");
        assert_eq!((g.get("wide").as_str(), from[at]), ("true", Source::Game));
    }

    #[test]
    fn layers_in_order() {
        let mut s = Settings::parse("sfx_db = 4\nmusic_db = -2\nbezel = false\n");
        s = with_game(s, "hotd", &[("sfx_db", "6"), ("wide", "false"), ("smooth", "nonsense")]);
        s.cli.insert("music_db".into(), "-12".into());
        let (v, src) = s.resolve("hotd");
        assert_eq!((v.sfx_db, v.music_db, v.bezel, v.aspect, v.smooth), (6.0, -12.0, false, Aspect::Four3, false));
        let at = |k: &str| src[KEYS.iter().position(|x| *x == k).unwrap()];
        assert_eq!(at("sfx_db"), Source::Game);
        assert_eq!(at("music_db"), Source::CommandLine);
        assert_eq!(at("bezel"), Source::AllGames);
        assert_eq!(at("smooth"), Source::Default);
        // Another game: no own layer (its file isn't there in a test run's
        // directory, or empty), the rest the same.
        s.games.insert("stcc".into(), Layer::new());
        let (v, _) = s.resolve("stcc");
        assert_eq!((v.sfx_db, v.music_db, v.aspect), (4.0, -12.0, Aspect::Fit));
    }

    #[test]
    fn edits_go_to_the_chosen_layer() {
        let mut s = with_game(Settings::parse("sfx_db = 4\n"), "hotd", &[("exact", "false")]);
        s.games.insert("stcc".into(), Layer::new());
        s.cli.insert("bezel".into(), "false".into());
        let (mut v, _) = s.resolve("hotd");
        v.smooth = true;
        edit_quietly(&mut s, "hotd", &v, false);
        assert_eq!(s.games["hotd"].get("smooth").map(String::as_str), Some("true"));
        assert!(!s.defaults.contains_key("smooth"));
        // For all games: the game's own copy goes, and back to the built-in
        // value means not stored at all.
        let (mut v, _) = s.resolve("hotd");
        v.exact = true;
        v.sfx_db = model2::audio::DEFAULT_MIX.0;
        edit_quietly(&mut s, "hotd", &v, true);
        assert_eq!(s.defaults.get("exact").map(String::as_str), Some("true"));
        assert!(!s.games["hotd"].contains_key("exact"));
        assert!(!s.defaults.contains_key("sfx_db"));
        assert!(s.resolve("stcc").0.exact);
        // A command-line value, changed, is the player's from then on.
        let (mut v, _) = s.resolve("stcc");
        assert!(!v.bezel);
        v.bezel = true;
        edit_quietly(&mut s, "stcc", &v, true);
        assert!(!s.cli.contains_key("bezel"));
        assert!(s.resolve("stcc").0.bezel);
        // Unchanged settings stay where they were (the command line's too).
        s.cli.insert("exact".into(), "true".into());
        let (v, _) = s.resolve("stcc");
        edit_quietly(&mut s, "stcc", &v, true);
        assert!(s.cli.contains_key("exact"));
    }

    #[test]
    fn run_ahead_is_off_or_up_to_three_frames() {
        let mut v = GameSettings::default();
        assert_eq!(v.run_ahead, 0);
        assert!(v.set("run_ahead", "2") && v.run_ahead == 2);
        assert_eq!(v.get("run_ahead"), "2");
        assert!(!v.set("run_ahead", "4") && !v.set("run_ahead", "on"));
        assert_eq!(v.run_ahead, 2);
    }

    #[test]
    fn pack_and_filter() {
        let mut v = GameSettings::default();
        assert!(!v.pack && v.tex_filter == TexFilter::Off);
        assert!(v.set("pack", "true") && v.pack);
        for f in ["off", "mip", "2", "4", "8", "16"] {
            assert!(v.set("tex_filter", f));
            assert_eq!(v.get("tex_filter"), f);
        }
        assert!(!v.set("tex_filter", "3") && v.tex_filter == TexFilter::Aniso(16));
        // Through the files.
        let s = Settings::parse(&with_game(Settings::parse("tex_filter = mip\npack = true\n"), "x", &[]).text());
        assert_eq!(s.defaults.get("tex_filter").map(String::as_str), Some("mip"));
        assert_eq!(s.defaults.get("pack").map(String::as_str), Some("true"));
        // Choices: anisotropy only where the GPU has it.
        assert_eq!(tex_filters(1).iter().map(|f| f.1).collect::<Vec<_>>(), ["off", "mip"]);
        assert_eq!(tex_filters(16).len(), 6);
        assert_eq!(tex_filters(4).last().unwrap().1, "4");
    }

    #[test]
    fn link_pack_views() {
        use crate::link::PackViews;
        let mut v = GameSettings::default();
        assert_eq!(v.link_pack, PackViews::ALL);
        for (text, mask) in [("all", 0b1111), ("none", 0), ("2", 0b10), ("1,3", 0b101), ("2,3,4", 0b1110)] {
            assert!(v.set("link_pack", text), "{text}");
            assert_eq!(v.link_pack.0, mask);
            assert_eq!(v.get("link_pack"), text);
        }
        assert!(!v.set("link_pack", "5") && !v.set("link_pack", "0") && !v.set("link_pack", "x"));
        assert_eq!(v.link_pack.0, 0b1110);
        assert!(PackViews(0b10).has(1) && !PackViews(0b10).has(0));
        assert!(PackViews::choices(4).iter().all(|(p, _)| PackViews::parse(&p.name()) == Some(*p)));
    }

    #[test]
    fn temporal_and_stipple() {
        let mut v = GameSettings::default();
        assert_eq!((v.temporal, v.render, v.stipple_keep), (false, gpu::RenderRes::Screen, false));
        assert_eq!((v.get("temporal").as_str(), v.get("stipple").as_str()), ("off", "blend"));
        assert_eq!(v.get("render"), "screen");
        // Off: the quality is what it was before temporal existed.
        let q = v.quality(true);
        assert_eq!(q, gpu::Quality { msaa: 0, depth: false, tex_filter: TexFilter::Off, ..Default::default() });
        assert!(!v.motion_on());
        // The older form: on or off, and with a number the render scale too.
        use gpu::RenderRes::{Percent, Screen};
        for (text, on, render) in [
            ("taa", true, Screen),
            ("75", true, Percent(75)),
            ("67", true, Percent(67)),
            ("50", true, Percent(50)),
            ("off", false, Percent(50)),
            ("on", true, Percent(50)),
            ("100", true, Screen),
            ("0", false, Screen),
        ] {
            assert!(v.set("temporal", text));
            assert_eq!((v.temporal, v.render), (on, render), "{text}");
        }
        assert!(v.set("temporal", "on") && v.get("temporal") == "on");
        assert!(!v.set("temporal", "49") && !v.set("temporal", "101") && !v.set("temporal", "x"));
        assert!(v.set("stipple", "keep") && v.stipple_keep && v.get("stipple") == "keep");
        assert!(!v.set("stipple", "on") && v.stipple_keep);
        // On: smooth motion's recording too, not its in-betweens.
        v.set("temporal", "67");
        assert!(v.temporal_on() && v.motion_on() && !v.smooth_on());
        assert_eq!((v.quality(true).temporal, v.quality(true).render), (67, Percent(67)));
        assert_eq!(v.quality(true).stipple, gpu::Stipple::Keep);
        assert_eq!(v.quality(false).temporal, 0);
        // Not with the chip.
        v.geo_chip = true;
        assert!(!v.temporal_on() && !v.motion_on());
        assert_eq!(v.quality(true).temporal, 0);
        // Through the files; unset, nothing is written.
        assert!(Settings::default().text().find("temporal").is_none());
        assert!(Settings::default().text().find("render").is_none());
        let s = Settings::parse("temporal = 67\nstipple = keep\n");
        // An older file's value is read as on and 67%.
        assert_eq!(s.defaults.get("temporal").map(String::as_str), Some("on"));
        assert_eq!(s.defaults.get("render").map(String::as_str), Some("67"));
        let s = Settings::parse(&s.text());
        let (v, _) = with_game(s, "x", &[]).resolve("x");
        assert_eq!((v.temporal, v.render, v.stipple_keep), (true, Percent(67), true));
    }

    #[test]
    fn render_resolution() {
        use gpu::RenderRes::{Board, Percent, Screen};
        let mut v = GameSettings::default();
        for (text, r) in [
            ("screen", Screen),
            ("75", Percent(75)),
            ("67", Percent(67)),
            ("50", Percent(50)),
            ("board1", Board(1)),
            ("board3", Board(3)),
        ] {
            assert!(v.set("render", text), "{text}");
            assert_eq!((v.render, v.get("render")), (r, text.to_string()));
        }
        assert!(v.set("render", "100") && v.render == Screen);
        assert!(
            !v.set("render", "49")
                && !v.set("render", "board0")
                && !v.set("render", "board10")
                && !v.set("render", "x")
        );
        // Without temporal the renderer gets it alone; with it, as the
        // temporal upscaler's size.
        v.set("render", "board2");
        let q = v.quality(true);
        assert_eq!((q.render, q.temporal), (Board(2), 0));
        v.set("temporal", "on");
        let q = v.quality(true);
        assert_eq!((q.render, q.temporal), (Board(2), 100));
        // The player's, whatever the style: a style leaves it.
        assert!(KEYS.contains(&"render") && SCREEN_KEYS.contains(&"render"));
        assert!(!PRESET_KEYS.contains(&"render") && !PICTURE_KEYS.contains(&"render"));
        v.apply_preset(Preset::Sharp, None);
        assert_eq!(v.render, Board(2));
        // An older game's `temporal = taa` over
        // the system's board multiple: the screen's own size.
        let s = Settings::parse("render = board2\n");
        let mut s = with_game(s, "x", &[("temporal", "taa")]);
        let (v, _) = s.resolve("x");
        assert_eq!((v.temporal, v.render), (true, Screen));
        // A new file round-trips.
        s.defaults.insert("render".into(), "board1".into());
        s.defaults.insert("temporal".into(), "on".into());
        let s = Settings::parse(&s.text());
        assert_eq!(s.defaults.get("render").map(String::as_str), Some("board1"));
    }

    #[test]
    fn bloom_is_off_and_not_a_preset_row() {
        let mut v = GameSettings::default();
        assert_eq!((v.bloom, v.get("bloom").as_str()), (0, "off"));
        for (text, n) in [("off", 0), ("0", 0), ("25", 25), ("100", 100)] {
            assert!(v.set("bloom", text));
            assert_eq!(v.bloom, n);
        }
        assert_eq!(v.get("bloom"), "100");
        assert!(!v.set("bloom", "101") && !v.set("bloom", "-1") && !v.set("bloom", "x"));
        assert_eq!(v.bloom, 100);
        // Only a GPU with the 16-bit float targets has it.
        assert_eq!((v.quality(true).bloom, v.quality(false).bloom), (100, 0));
        // The presets leave it off, and a bloom under one makes it Custom.
        for p in [Preset::Original, Preset::Sharp, Preset::Enhanced] {
            v.apply_preset(p, None);
            assert_eq!(v.bloom, 0, "{p:?}");
        }
        v.bloom = 50;
        assert!(!v.picture_is(Preset::Enhanced, None));
        assert!(Settings::default().text().find("bloom").is_none());
    }

    #[test]
    fn shading_and_crease() {
        let mut v = GameSettings::default();
        assert_eq!((v.shading, v.crease), (gpu::Shading::Flat, gpu::CREASE_AUTO));
        assert_eq!((v.get("shading").as_str(), v.get("crease").as_str()), ("flat", "auto"));
        // Flat: the quality is what it was before shading existed (the
        // renderer then never runs `light::shade`).
        let q = v.quality(true);
        assert_eq!(q, gpu::Quality { msaa: 0, depth: false, tex_filter: TexFilter::Off, ..Default::default() });
        for s in ["vertex", "pixel", "flat"] {
            assert!(v.set("shading", s) && v.get("shading") == s);
        }
        assert!(v.set("shading", "off") && v.shading == gpu::Shading::Flat && v.get("shading") == "flat");
        assert!(!v.set("shading", "smooth") && !v.set("shading", "on"));
        for (text, n) in [("0", 0), ("40", 40), ("180", 180), ("auto", gpu::CREASE_AUTO)] {
            assert!(v.set("crease", text));
            assert_eq!((v.crease, v.get("crease")), (n, text.to_string()));
        }
        assert!(!v.set("crease", "181") && !v.set("crease", "-1") && !v.set("crease", "x"));
        assert_eq!(v.crease, gpu::CREASE_AUTO);
        // Into the renderer's quality, the chip included (not forced off),
        // and alongside temporal.
        v.set("shading", "vertex");
        v.set("crease", "30");
        v.set("temporal", "taa");
        v.geo_chip = true;
        let q = v.quality(true);
        assert_eq!((q.shading, q.crease, q.temporal), (gpu::Shading::Vertex, 30, 0));
        v.geo_chip = false;
        assert_eq!(v.quality(true).temporal, 100);
        assert_eq!(v.quality(true).shading, gpu::Shading::Vertex);
        // Through the files; unset, nothing is written.
        assert!(Settings::default().text().find("shading").is_none());
        let s = Settings::parse("shading = pixel\ncrease = 25\n");
        assert_eq!(s.defaults.get("shading").map(String::as_str), Some("pixel"));
        let s = Settings::parse(&s.text());
        let (v, _) = with_game(s, "x", &[("crease", "auto")]).resolve("x");
        assert_eq!((v.shading, v.crease), (gpu::Shading::Pixel, gpu::CREASE_AUTO));
        // Back to the defaults: nothing stored.
        let mut s = with_game(Settings::parse("shading = vertex\ncrease = 25\n"), "x", &[]);
        let (mut v, _) = s.resolve("x");
        (v.shading, v.crease) = (gpu::Shading::Flat, gpu::CREASE_AUTO);
        edit_quietly(&mut s, "x", &v, true);
        assert!(!s.defaults.contains_key("shading") && !s.defaults.contains_key("crease"));
        // Finer levels: off by default, a flag, into the quality.
        let mut v = GameSettings::default();
        assert_eq!(v.get("shading_fine"), "false");
        assert!(v.set("shading_fine", "true") && v.shading_fine && v.quality(true).shading_fine);
        assert!(!v.set("shading_fine", "on") && v.shading_fine);
        let s = Settings::parse("shading = vertex\nshading_fine = true\n");
        let (v, _) = with_game(Settings::parse(&s.text()), "x", &[]).resolve("x");
        assert!(v.shading_fine && v.shading == gpu::Shading::Vertex);
        // The brightness balance: on by default, a flag, into the quality.
        let mut v = GameSettings::default();
        assert_eq!(v.get("shading_balance"), "true");
        assert!(v.quality(true).shading_balance);
        assert!(v.set("shading_balance", "false") && !v.shading_balance && !v.quality(true).shading_balance);
        assert!(!v.set("shading_balance", "off") && !v.shading_balance);
        let s = Settings::parse("shading = pixel\nshading_balance = false\n");
        let (v, _) = with_game(Settings::parse(&s.text()), "x", &[]).resolve("x");
        assert!(!v.shading_balance && v.shading == gpu::Shading::Pixel);
    }

    #[test]
    fn materials_and_relief() {
        let mut v = GameSettings::default();
        // Off by default: the quality is what it was before materials.
        assert_eq!((v.get("materials").as_str(), v.get("materials_relief").as_str()), ("false", "2"));
        assert!(!v.quality(true).materials && !v.side_channel_on());
        assert_eq!(v.quality(true), gpu::Quality { msaa: 0, ..Default::default() });
        // On, but no pack: nothing asked of the renderer.
        assert!(v.set("materials", "true") && v.materials && !v.materials_on() && !v.quality(true).materials);
        v.pack = true;
        assert!(v.materials_on() && v.quality(true).materials && v.side_channel_on() && !v.light_on());
        assert!(!v.set("materials", "on") && v.materials);
        // The rule: a strength from 0.1 to 8, or off (faithful).
        for (text, r) in [
            ("off", gpu::Relief::Faithful),
            ("1", gpu::Relief::Diffuse { tenths: 10 }),
            ("0.5", gpu::Relief::Diffuse { tenths: 5 }),
            ("8", gpu::Relief::Diffuse { tenths: 80 }),
            ("2", gpu::Relief::default()),
        ] {
            assert!(v.set("materials_relief", text));
            assert_eq!((v.materials_relief, v.get("materials_relief")), (r, text.to_string()));
            assert_eq!(v.quality(true).materials_relief, r);
        }
        assert!(!v.set("materials_relief", "9") && !v.set("materials_relief", "0") && !v.set("materials_relief", "x"));
        // Through the files; unset, nothing is written.
        assert!(Settings::default().text().find("materials").is_none());
        let s = Settings::parse("pack = true\nmaterials = true\nmaterials_relief = off\n");
        let (v, _) = with_game(Settings::parse(&s.text()), "x", &[]).resolve("x");
        assert!(v.materials_on() && v.materials_relief == gpu::Relief::Faithful);
        // Back to the defaults: nothing stored.
        let mut s = with_game(s, "x", &[]);
        let (mut v, _) = s.resolve("x");
        (v.materials, v.materials_relief) = (false, gpu::Relief::default());
        edit_quietly(&mut s, "x", &v, true);
        assert!(!s.defaults.contains_key("materials") && !s.defaults.contains_key("materials_relief"));
    }

    #[test]
    fn the_texture_pack_and_the_style_leave_each_other_alone() {
        let mut v = GameSettings::default();
        v.apply_preset(Preset::Sharp, None);
        v.pack = true;
        assert_eq!(v.clone().settled(None).preset, Preset::Sharp);
        v.apply_preset(Preset::Comic, None);
        assert!(v.pack);
    }

    #[test]
    fn presets_round_trip_through_the_files() {
        // Unset: Original, nothing written.
        assert_eq!(GameSettings::default().preset, Preset::Original);
        assert!(!Settings::default().text().contains("preset"));
        let mut v = GameSettings::default();
        for p in Preset::ALL {
            assert!(v.set("preset", p.name()) && v.get("preset") == p.name());
        }
        assert!(!v.set("preset", "extra") && v.preset == Preset::Custom);
        // A preset is stored as itself; its rows follow from it per game.
        let mut s = with_game(Settings::parse("preset = enhanced\n"), "topskatr", &[]);
        s.games.insert("vstriker".into(), Layer::new());
        let (v, src) = s.resolve("topskatr");
        assert_eq!((v.preset, v.temporal, v.depth, v.shading), (Preset::Enhanced, true, true, gpu::Shading::Vertex));
        assert!(v.smooth);
        assert_eq!(src[KEYS.iter().position(|k| *k == "depth").unwrap()], Source::AllGames);
        let (v, _) = s.resolve("vstriker");
        assert_eq!((v.preset, v.aa, v.temporal, v.depth), (Preset::Enhanced, 4, false, false));
        // Through the text.
        let again = Settings::parse(&s.text());
        assert_eq!(again.defaults.get("preset").map(String::as_str), Some("enhanced"));
        // The game's own preset wins over the defaults for all games.
        let mut s = with_game(s, "topskatr", &[("preset", "sharp")]);
        let (v, _) = s.resolve("topskatr");
        assert_eq!((v.preset, v.aa, v.temporal, v.depth, v.smooth), (Preset::Sharp, 4, false, false, false));
        // A row given beside a preset (the command line's) wins, and the
        // preset is then Custom with the rows as they are.
        s.cli.insert("aa".into(), "8".into());
        let (v, _) = s.resolve("topskatr");
        assert_eq!((v.preset, v.aa), (Preset::Custom, 8));
        // Settings files from before presets have rows and no preset: Custom.
        let mut old = with_game(Settings::parse("aa = 4\ndepth = true\n"), "x", &[]);
        let (v, _) = old.resolve("x");
        assert_eq!((v.preset, v.aa, v.depth), (Preset::Custom, 4, true));
        let mut none = with_game(Settings::parse("sfx_db = 3\n"), "x", &[]);
        assert_eq!(none.resolve("x").0.preset, Preset::Original);
    }

    #[test]
    fn editing_a_preset_keeps_the_preset_not_its_rows() {
        let mut s = with_game(Settings::default(), "topskatr", &[]);
        let (mut v, _) = s.resolve("topskatr");
        v.apply_preset(Preset::Enhanced, romset::games::find("topskatr").ok());
        edit_quietly(&mut s, "topskatr", &v, false);
        assert_eq!(s.games["topskatr"].get("preset").map(String::as_str), Some("enhanced"));
        assert_eq!(s.games["topskatr"].len(), 1, "{:?}", s.games["topskatr"]);
        assert!(s.defaults.is_empty());
        assert_eq!(s.resolve("topskatr").0, v);
        // Smooth motion off after it: kept, as the one row that differs.
        let (mut w, _) = s.resolve("topskatr");
        w.smooth = false;
        edit_quietly(&mut s, "topskatr", &w, false);
        assert_eq!(s.games["topskatr"].get("smooth").map(String::as_str), Some("false"));
        let (back, _) = s.resolve("topskatr");
        assert_eq!((back.preset, back.smooth, back.depth), (Preset::Enhanced, false, true));
        // Back to Original: nothing stored at all.
        let mut o = back.clone();
        o.apply_preset(Preset::Original, romset::games::find("topskatr").ok());
        edit_quietly(&mut s, "topskatr", &o, false);
        assert!(s.games["topskatr"].is_empty(), "{:?}", s.games["topskatr"]);
        assert_eq!(s.resolve("topskatr").0, GameSettings::default());
        // Custom keeps its rows, each where it differs from the layers below.
        let mut c = GameSettings::default();
        c.apply_preset(Preset::Custom, None);
        (c.aa, c.depth) = (8, true);
        edit_quietly(&mut s, "topskatr", &c, false);
        let (got, _) = s.resolve("topskatr");
        assert_eq!((got.preset, got.aa, got.depth, got.temporal), (Preset::Custom, 8, true, false));
        assert_eq!(s.games["topskatr"].get("preset").map(String::as_str), Some("custom"));
        // For all games: another game follows, with its own Enhanced.
        let mut s = with_game(Settings::default(), "vstriker", &[]);
        s.games.insert("topskatr".into(), Layer::new());
        let (mut v, _) = s.resolve("topskatr");
        v.apply_preset(Preset::Enhanced, romset::games::find("topskatr").ok());
        edit_quietly(&mut s, "topskatr", &v, true);
        assert_eq!(s.defaults.len(), 1, "{:?}", s.defaults);
        let (other, _) = s.resolve("vstriker");
        assert_eq!((other.preset, other.temporal, other.aa, other.depth), (Preset::Enhanced, false, 4, false));
        // A row changed under a preset (as the launcher does) makes it
        // Custom with that row.
        let (mut v, _) = s.resolve("topskatr");
        v.aa = 8;
        edit_quietly(&mut s, "topskatr", &v, true);
        let (v, _) = s.resolve("topskatr");
        assert_eq!((v.preset, v.aa, v.temporal, v.depth), (Preset::Custom, 8, true, true));
    }

    /// `edit` without saving (the layers it would touch are given).
    fn edit_quietly(s: &mut Settings, set: &str, v: &GameSettings, for_all: bool) {
        s.apply_edit(set, v, for_all);
    }

    /// The screen filter and its controls save and load like the others;
    /// no style turns one on or takes it off.
    #[test]
    fn the_screen_filter_is_a_setting_and_no_style() {
        let topskatr = romset::games::find("topskatr").ok();
        let mut v = GameSettings::default();
        assert!(v.set("shader", "arcade-crt") && v.set("shader.arcade-crt.curve", "20"));
        assert!(v.set("shader.studio-crt.mask", "dots") && v.set("shader.arcade-crt.glow", "auto"));
        for bad in [("shader", "crt"), ("shader.arcade-crt.curve", "101"), ("shader.lines-only.mask", "x")] {
            assert!(!v.set(bad.0, bad.1), "{bad:?}");
        }
        for p in Preset::ALL {
            let mut w = v.clone();
            w.apply_preset(p, topskatr);
            assert_eq!((w.shader, w.shader_tuning), (v.shader, v.shader_tuning), "{p:?}");
            assert!(w.picture_is(p, topskatr) || p == Preset::Custom, "a filter makes no style Custom");
        }
        let f = v.quality(true).filter;
        assert_eq!((f.filter, f.scanlines, f.curve, f.glow), (gpu::Filter::ArcadeCrt, 80, 20, 30));
        // A control changed by hand is kept when another filter is chosen.
        assert!(v.set("shader", "studio-crt"));
        assert_eq!((v.screen_filter().mask, v.screen_filter().curve), (gpu::Mask::Dots, 0));
        assert!(v.set("shader", "arcade-crt"));
        assert_eq!(v.screen_filter().curve, 20);
        assert!(v.set("shader", "game-pixels"));
        assert_eq!(v.screen_filter(), gpu::ScreenFilter::of(gpu::Filter::Pixels));
        assert_eq!(filter_row_keys(gpu::Filter::Pixels), ["shader"]);
        assert_eq!(filter_row_keys(gpu::Filter::Lines).len(), 5);
        assert_eq!(filter_key(gpu::Filter::Lines, 2), Some(&["shader.lines-only.curve"][..]));
        for (_, keys) in TUNED_FILTERS {
            assert!(keys.iter().all(|k| KEYS.contains(k) && GameSettings::default().get(k) == "auto"));
        }
    }

    /// A light-gun game's picture is not curved; every other keeps the curve.
    #[test]
    fn a_light_gun_game_is_flat() {
        let mut v = GameSettings::default();
        assert!(v.set("shader", "arcade-crt"));
        let of = |id| v.quality_for(true, romset::games::find(id).unwrap()).filter;
        assert_eq!((of("vcop").curve, of("hotd").curve, of("daytona").curve), (0, 0, 40));
        assert_eq!(of("vcop").scanlines, 80);
    }

    /// Files from before the screen filters, as they were written: the CRT
    /// style, a CRT strength, and a style Custom only by it.
    #[test]
    fn old_crt_files_read_as_the_filter() {
        use gpu::Filter::{ArcadeCrt, Off};
        let read = |all: &str, own: &[(&str, &str)]| {
            let own: Vec<String> = own.iter().map(|(k, v)| format!("{k} = {v}\n")).collect();
            let mut s = Settings::parse(all);
            s.games.insert("daytona".into(), layer(Path::new("t"), lines(&own.concat())));
            let v = s.resolve("daytona").0;
            (v.preset, v.shader)
        };
        assert_eq!(read("preset = crt\n", &[]), (Preset::Sharp, ArcadeCrt));
        assert_eq!(read("", &[("preset", "crt")]), (Preset::Sharp, ArcadeCrt));
        assert_eq!(read("", &[("preset", "crt"), ("smooth", "true")]), (Preset::Sharp, ArcadeCrt));
        assert_eq!(read("crt = 80\n", &[]), (Preset::Original, ArcadeCrt));
        assert_eq!(read("crt = off\n", &[]), (Preset::Original, Off));
        assert_eq!(read("", &[]), (Preset::Original, Off));
        let custom = [("preset", "custom"), ("aa", "4"), ("tex_filter", "mip"), ("crt", "30")];
        assert_eq!(read("", &custom), (Preset::Custom, ArcadeCrt));
        assert_eq!(read("crt = 60\n", &[("crt", "off")]), (Preset::Original, Off));
        // A filter line wins over the old one.
        assert_eq!(read("crt = 60\nshader = lines-only\n", &[]), (Preset::Original, gpu::Filter::Lines));
    }

    /// The old CRT look was part of a style: a game with a style of its own
    /// had it only if that style or a row of its own said so. A filter from
    /// all games' `shader` line is for every game.
    #[test]
    fn a_games_own_style_takes_off_the_old_look_under_it() {
        use gpu::Filter::{ArcadeCrt, Lines, Off};
        let read = |all: &str, own: &str| {
            let mut s = Settings::parse(all);
            s.games.insert("daytona".into(), layer(Path::new("t"), lines(own)));
            s.resolve("daytona").0.shader
        };
        for all in ["preset = crt\n", "crt = 80\n"] {
            assert_eq!(read(all, "preset = original\n"), Off, "{all}");
            assert_eq!(read(all, "preset = sharp\n"), Off, "{all}");
            assert_eq!(read(all, "preset = crt\n"), ArcadeCrt, "{all}");
            assert_eq!(read(all, "preset = custom\naa = 4\n"), ArcadeCrt, "Custom set no rows: {all}");
            assert_eq!(read(all, "aa = 4\n"), ArcadeCrt, "{all}");
            assert_eq!(read(all, "preset = sharp\nshader = lines-only\n"), Lines, "{all}");
            assert_eq!(read(all, "preset = sharp\ncrt = 30\n"), ArcadeCrt, "{all}");
        }
        assert_eq!(read("shader = arcade-crt\n", "preset = sharp\n"), ArcadeCrt);
    }

    /// That stays so after the files are written, whatever is chosen; and a
    /// style chosen never changes the filter.
    #[test]
    fn choosing_keeps_the_filter_over_old_files() {
        use gpu::Filter::{ArcadeCrt, Off, StudioCrt};
        let d = folder("old-crt-styles");
        std::fs::create_dir_all(d.join("daytona")).unwrap();
        std::fs::create_dir_all(d.join("srallyc")).unwrap();
        std::fs::write(d.join("play-settings.txt"), "# mine\ncrt = 60\n").unwrap();
        std::fs::write(d.join("daytona/settings.txt"), "preset = original\n").unwrap();
        let shader = |set| kept_in(&d).resolve(set).0.shader;
        assert_eq!((shader("daytona"), shader("srallyc")), (Off, ArcadeCrt));
        // A change for all games writes the file: the old line stays to say
        // the filter is the old look's.
        let mut s = kept_in(&d);
        let mut v = s.system_for("srallyc");
        v.brightness = 2;
        s.edit_system(&v);
        let text = std::fs::read_to_string(d.join("play-settings.txt")).unwrap();
        assert!(text.contains("crt = 60") && text.contains("shader = arcade-crt"), "{text}");
        assert_eq!((shader("daytona"), shader("srallyc")), (Off, ArcadeCrt));
        // A style chosen for a game leaves its filter as it was.
        for (set, was) in [("srallyc", ArcadeCrt), ("daytona", Off)] {
            let mut s = kept_in(&d);
            let mut v = s.resolve(set).0;
            v.apply_preset(Preset::Sharp, romset::games::find(set).ok());
            s.edit(set, &v);
            assert_eq!(shader(set), was, "{set}");
        }
        // A filter chosen for a game, the one under included.
        for want in [ArcadeCrt, Off, StudioCrt, ArcadeCrt] {
            let mut s = kept_in(&d);
            let mut v = s.resolve("daytona").0;
            v.shader = want;
            s.edit("daytona", &v);
            assert_eq!(shader("daytona"), want);
        }
        // A filter chosen for all games is that of every game without a line
        // of its own, and the old line goes. (Sega Rally got a line when a
        // style was chosen over the old look: a style never changes the
        // filter.)
        let rally = std::fs::read_to_string(d.join("srallyc/settings.txt")).unwrap();
        assert!(rally.contains("shader = arcade-crt"), "{rally}");
        std::fs::write(d.join("daytona/settings.txt"), "preset = original\n").unwrap();
        let mut s = kept_in(&d);
        let mut v = s.system_for("srallyc");
        v.shader = StudioCrt;
        s.edit_system(&v);
        let text = std::fs::read_to_string(d.join("play-settings.txt")).unwrap();
        assert!(!text.contains("crt = 60"), "{text}");
        assert_eq!((shader("daytona"), shader("srallyc")), (StudioCrt, ArcadeCrt));
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Reading writes nothing; the first change keeps the filter and the
    /// style, and a filter taken off stays off.
    #[test]
    fn old_crt_files_are_written_and_read_again() {
        for old in ["# mine\npreset = crt\n", "# mine\ncrt = 60\n", "# mine\npreset = custom\ncrt = 60\n"] {
            let d = folder("old-crt");
            std::fs::create_dir_all(d.join("daytona")).unwrap();
            let file = d.join("daytona/settings.txt");
            std::fs::write(&file, old).unwrap();
            let mut s = kept_in(&d);
            let mut v = s.resolve("daytona").0;
            assert_eq!(v.shader, gpu::Filter::ArcadeCrt, "{old}");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), old, "reading writes nothing");
            v.brightness = 2;
            s.edit("daytona", &v);
            let text = std::fs::read_to_string(&file).unwrap();
            assert!(!text.contains("= crt\n"), "{text}");
            assert!(text.contains("shader = arcade-crt") && text.starts_with("# mine"), "{text}");
            let mut s = kept_in(&d);
            let again = s.resolve("daytona").0;
            assert_eq!((again.preset, again.shader, again.brightness), (v.preset, v.shader, 2), "{text}");
            let mut v = again;
            v.shader = gpu::Filter::Off;
            s.edit("daytona", &v);
            assert_eq!(kept_in(&d).resolve("daytona").0.shader, gpu::Filter::Off, "{old}");
            std::fs::remove_dir_all(d).unwrap();
        }
    }

    /// Off chosen straight away over an old file, at each place it can be.
    #[test]
    fn a_filter_taken_off_an_old_file_stays_off() {
        for (file, set) in [("daytona/settings.txt", "daytona"), ("play-settings.txt", "daytona")] {
            for old in ["preset = crt\n", "crt = 60\n"] {
                let d = folder("old-crt-off");
                std::fs::create_dir_all(d.join("daytona")).unwrap();
                std::fs::write(d.join(file), old).unwrap();
                let mut s = if file == "play-settings.txt" {
                    let mut s = Settings::parse(old);
                    s.root = Some(d.clone());
                    s.kept.read(&d.join(file), s.held(old));
                    s
                } else {
                    kept_in(&d)
                };
                let mut v = s.resolve(set).0;
                v.shader = gpu::Filter::Off;
                s.edit(set, &v);
                let text = std::fs::read_to_string(d.join(file)).unwrap_or_default();
                let game = std::fs::read_to_string(d.join("daytona/settings.txt")).unwrap_or_default();
                let mut again =
                    Settings::parse(&std::fs::read_to_string(d.join("play-settings.txt")).unwrap_or_default());
                again.root = Some(d.clone());
                assert_eq!(again.resolve(set).0.shader, gpu::Filter::Off, "{file} {old}: {text} / {game}");
                std::fs::remove_dir_all(d).unwrap();
            }
        }
    }

    /// What a player saved on this machine can't change a test, nor a test it.
    #[test]
    fn tests_have_a_data_folder_of_their_own() {
        let own = data_dir();
        assert_ne!(own, romset::datadir::resolve().0);
        for p in [path(), game_path("topskatr"), scope_path("board-model2")] {
            assert!(p.starts_with(&own) && !p.exists(), "{}", p.display());
        }
    }

    /// The Screen rows parse, save and layer like the other picture
    /// settings, but belong to no style.
    #[test]
    fn the_screen_rows_are_settings_but_not_style_rows() {
        let v = GameSettings::default();
        assert_eq!(
            (v.get("brightness").as_str(), v.get("gamma").as_str(), v.get("black_level").as_str()),
            ("0", "1.00", "0")
        );
        assert!(!v.quality(true).screen_active());
        for k in SCREEN_KEYS {
            assert!(KEYS.contains(&k) && !PRESET_KEYS.contains(&k) && !PICTURE_KEYS.contains(&k), "{k}");
        }
        let mut v = GameSettings::default();
        assert!(v.set("brightness", "-5") && v.set("gamma", "1.15") && v.set("black_level", "64"));
        assert_eq!((v.brightness, v.gamma, v.black_level), (-5, 115, 64));
        assert_eq!((v.get("gamma").as_str(), v.get("brightness").as_str()), ("1.15", "-5"));
        for (k, bad) in [
            ("brightness", "6"),
            ("brightness", "x"),
            ("gamma", "1.41"),
            ("gamma", "0.79"),
            ("gamma", "1.02"),
            ("black_level", "16"),
        ] {
            assert!(!v.set(k, bad), "{k} {bad}");
        }
        let q = v.quality(false);
        assert_eq!((q.brightness, q.gamma, q.black_level), (-5, 115, 64));
        // The system default, the game's own over it, the command line over both.
        let mut s = with_game(Settings::parse("gamma = 1.20\nblack_level = 32\n"), "topskatr", &[("gamma", "0.90")]);
        let (g, _) = s.resolve("topskatr");
        assert_eq!((g.gamma, g.black_level, g.brightness), (90, 32, 0));
        assert_eq!(s.resolve("vf2").0.gamma, 120);
        // Edited in a game: kept as its own only where it differs from the system's.
        let mut g = s.resolve("topskatr").0;
        g.brightness = 3;
        g.gamma = 120;
        s.apply_edit("topskatr", &g, false);
        let (g, _) = s.resolve("topskatr");
        assert_eq!((g.brightness, g.gamma), (3, 120));
        assert!(s.game_layer("topskatr").contains_key("brightness") && !s.game_layer("topskatr").contains_key("gamma"));
        assert!(!s.defaults.contains_key("brightness"));
        // Changing a style does not touch them, and they don't make a style Custom.
        let mut c = GameSettings::default();
        c.apply_preset(Preset::Sharp, None);
        c.brightness = 4;
        c.black_level = 64;
        assert!(c.picture_is(Preset::Sharp, None));
        let mut s2 = Settings::default();
        s2.apply_edit("", &c, true);
        assert_eq!(s2.resolve("topskatr").0.preset, Preset::Sharp);
        assert_eq!(s2.resolve("topskatr").0.black_level, 64);
        // Nothing is written at the defaults.
        assert!(Settings::default().text().find("gamma").is_none());
    }

    #[test]
    fn the_input_delay_is_automatic_or_one_to_six() {
        let mut g = GameSettings::default();
        assert_eq!((g.net_delay, g.get("net_delay").as_str()), (0, "auto"));
        assert!(g.set("net_delay", "4") && g.net_delay == 4 && g.get("net_delay") == "4");
        assert!(g.set("net_delay", "Automatic") && g.net_delay == 0);
        for bad in ["0", "7", "-1", "fast", ""] {
            assert!(!g.set("net_delay", bad), "{bad}");
        }
    }

    #[test]
    fn the_player_name_is_kept_and_cleaned() {
        let mut s = Settings::default();
        assert!(!s.player_name.is_empty());
        s.player_name = "Sam".into();
        assert!(s.text().contains("player_name = Sam"));
        assert_eq!(Settings::parse(&s.text()).player_name, "Sam");
        // Not a game setting: it does not leak into the defaults for all games.
        assert!(!Settings::parse(&s.text()).defaults.contains_key("player_name"));
        // The reader takes a value's own quotes off: a name's are kept.
        for name in ["'Ace'", "\"Ace\"", "\"", "'"] {
            s.player_name = name.into();
            assert_eq!(Settings::parse(&s.text()).player_name, name);
        }
        // A hand-edited name is cleaned like a typed one; an empty one is the default.
        assert_eq!(Settings::parse("player_name =   A very long name indeed  \n").player_name, "A very long name");
        assert_eq!(Settings::parse("player_name =\n").player_name, linknet::default_name());
    }

    #[test]
    fn show_experimental_games_is_kept_and_off_by_default() {
        let mut s = Settings::default();
        assert!(!s.experimental);
        assert!(!s.text().contains("experimental"), "only written when on");
        s.experimental = true;
        assert!(Settings::parse(&s.text()).experimental);
        assert!(!Settings::parse("rom = x\n").experimental);
        assert!(!Settings::parse("experimental = true\n").defaults.contains_key("experimental"), "not a game setting");
    }

    #[test]
    fn the_launcher_view_is_kept() {
        use crate::library::ViewMode;
        let mut s = Settings::default();
        assert_eq!(s.launcher_view, None);
        assert!(!s.text().contains("view = "));
        s.launcher_view = Some(ViewMode::Wall);
        assert!(s.text().contains("view = wall"));
        assert_eq!(Settings::parse(&s.text()).launcher_view, Some(ViewMode::Wall));
        assert_eq!(Settings::parse("rom = x\n").launcher_view, None);
    }

    /// A file from the carousel and grid launcher loads, opens the view most
    /// like the one it chose and loses the old keys when next saved.
    #[test]
    fn a_classic_launcher_s_file_opens_the_nearest_view_and_is_cleaned_by_a_save() {
        use crate::library::ViewMode;
        for (view, opens) in [("carousel", ViewMode::Channels), ("grid", ViewMode::Wall)] {
            let dir = std::env::temp_dir().join(format!("remodel-old-launcher-{view}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("play-settings.txt"), format!("launcher = classic\nview = {view}\n")).unwrap();
            let s = Settings::for_test_in(&dir);
            assert_eq!(s.launcher_view, Some(opens), "{view}");
            s.save();
            let text = std::fs::read_to_string(dir.join("play-settings.txt")).unwrap();
            assert!(!text.contains("launcher"), "{text}");
            assert_eq!(Settings::parse(&text).launcher_view, Some(opens), "{text}");
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[test]
    fn the_chosen_versions_are_kept_and_the_old_hacks_setting_is_ignored() {
        let mut s = Settings::parse("");
        assert!(s.versions.is_empty());
        s.versions.insert("topskatr".into(), "topskatrj".into());
        s.versions.insert("srallyc".into(), "srallycb".into());
        let back = Settings::parse(&s.text());
        assert_eq!(back.versions, s.versions);
        // A settings file from before every version was listed still reads, and drops the key.
        let old = Settings::parse("show_hacks = true\nversion.srallyc = srallycb\n");
        assert_eq!(old.versions.get("srallyc").map(String::as_str), Some("srallycb"));
        assert!(!old.text().contains("show_hacks") && !old.defaults.contains_key("show_hacks"));
        // They are not game settings: no layer takes them.
        assert!(!back.defaults.contains_key("version.topskatr") && !back.defaults.contains_key("show_hacks"));
        assert!(!Settings::parse("version.topskatr =\n").versions.contains_key("topskatr"));
    }

    #[test]
    fn recent_first() {
        let mut s = Settings::default();
        for g in ["a", "b", "a", "c"] {
            s.played(g);
        }
        assert_eq!(s.recent, ["c", "a", "b"]);
        assert_eq!(Settings::parse(&s.text()).recent, s.recent);
    }

    /// System settings edit the defaults and no game's own; a game's edit
    /// leaves the defaults; resets and the count.
    #[test]
    fn system_and_game_layers_are_edited_apart() {
        let mut s = with_game(Settings::default(), "hotd", &[("exact", "false")]);
        s.games.insert("stcc".into(), Layer::new());
        // The system: a new default; hotd's own copy of another key stays.
        let mut v = s.system_for("");
        v.sfx_db = 3.0;
        v.exact = true;
        s.apply_edit("", &v, true);
        assert_eq!(s.defaults.get("sfx_db").map(String::as_str), Some("3"));
        assert_eq!(s.games["hotd"].get("exact").map(String::as_str), Some("false"), "a game keeps its own");
        assert_eq!(s.resolve("stcc").0.sfx_db, 3.0);
        assert!(!s.resolve("hotd").0.exact);
        // A game's: only its own layer, only where it differs from the system.
        let mut g = s.resolve("stcc").0;
        g.sfx_db = 5.0;
        s.apply_edit("stcc", &g, false);
        assert_eq!(s.games["stcc"].get("sfx_db").map(String::as_str), Some("5"));
        assert_eq!(s.games["stcc"].len(), 1);
        assert_eq!(s.defaults.get("sfx_db").map(String::as_str), Some("3"));
        // Back to the system's value drops the key by itself.
        g.sfx_db = 3.0;
        s.apply_edit("stcc", &g, false);
        assert!(s.games["stcc"].is_empty());
        // How many differ: hotd's exact = false against the system's true.
        assert_eq!(s.differing("hotd"), 1);
        assert_eq!(s.differing("stcc"), 0);
        // A reset drops the key.
        s.reset_keys("hotd", &["exact"]);
        assert!(s.games["hotd"].is_empty());
        assert!(s.resolve("hotd").0.exact);
        assert_eq!(s.differing("hotd"), 0);
        // Which games keep their own values for a page.
        let mut s = with_game(Settings::default(), "hotd", &[("sfx_db", "6")]);
        s.games.insert("stcc".into(), Layer::new());
        assert_eq!(s.games_keeping(&["hotd", "stcc"], &["sfx_db", "music_db"]), ["hotd"]);
        assert!(s.games_keeping(&["hotd", "stcc"], &["wide"]).is_empty());
    }

    /// A style and what it sets are one difference; the folders are kept
    /// and read back, and the old scope key is ignored.
    #[test]
    fn styles_count_once_and_folders_round_trip() {
        let mut s = with_game(Settings::default(), "topskatr", &[("preset", "comic")]);
        assert_eq!(s.differing("topskatr"), 1);
        let text =
            Settings::parse("scope = game\npacks_root = /data/packs\nphotos_root = /data/photos\nwide = false\n");
        assert_eq!(text.packs_root.as_deref(), Some(Path::new("/data/packs")));
        assert_eq!(text.photos_root.as_deref(), Some(Path::new("/data/photos")));
        assert!(!text.defaults.contains_key("scope") && !text.defaults.contains_key("packs_root"));
        let again = Settings::parse(&text.text());
        assert_eq!((again.packs_root, again.photos_root), (text.packs_root, text.photos_root));
        assert!(!Settings::parse("").text().contains("packs_root"));
    }
    // ---- the scope chain (board family, board revision, cabinet kind) ----

    /// Every set the player can run: titles and the variants that resolve.
    fn every_set() -> Vec<&'static str> {
        let mut v: Vec<&'static str> = romset::games::ALL.iter().map(|g| g.id).collect();
        v.extend(romset::variants::all().iter().filter(|x| romset::variants::resolve(x).is_some()).map(|x| x.id));
        v
    }

    /// `s` with an empty layer for every scope file of every set, so no
    /// test reads the machine's own data folder.
    fn without_scope_files(mut s: Settings) -> Settings {
        for set in every_set() {
            for sc in romset::scopes::chain(romset::games::find(set).unwrap()) {
                s.scopes.entry(sc.name()).or_default();
            }
        }
        s
    }

    fn layer_of(pairs: &[(&str, &str)]) -> Layer {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    /// With only today's files (the defaults for all games, a game's own
    /// layer, the command line) every setting of every set resolves, with
    /// its origin, exactly as the three-layer stack gave it before there
    /// were more scopes.
    #[test]
    fn with_only_todays_files_every_set_resolves_as_before() {
        let defaults = [
            ("sfx_db", "4"),
            ("music_db", "-2"),
            ("bezel", "false"),
            ("wide", "false"),
            ("stick_dead", "25"),
            ("steer_sens", "70"),
            ("aa", "4"),
            ("depth", "true"),
        ];
        let owns: [&[(&str, &str)]; 4] = [
            &[],
            &[("sfx_db", "6"), ("smooth", "false")],
            &[("preset", "comic"), ("exact", "false")],
            &[("music_db", "3"), ("steer_sens", "60"), ("run_ahead", "1")],
        ];
        for (i, set) in every_set().into_iter().enumerate() {
            let mut s = Settings { defaults: layer_of(&defaults[..1 + i % defaults.len()]), ..Settings::default() };
            s.games.insert(set.to_string(), layer_of(owns[i % owns.len()]));
            if i % 3 == 0 {
                s.cli.insert("music_db".into(), "-12".into());
            }
            let mut s = without_scope_files(s);
            for (k, v) in defaults.iter().chain(owns.iter().flat_map(|o| o.iter())) {
                assert!(GameSettings::default().set(k, v), "{k} = {v} is not a value");
            }
            let own = s.games[set].clone();
            let (old, old_src) = Settings::stack(
                &[(&s.defaults, Source::AllGames), (&own, Source::Game), (&s.cli, Source::CommandLine)],
                set,
            );
            let (new, new_src) = s.resolve(set);
            for k in KEYS {
                assert_eq!(new.get(k), old.get(k), "{set}: {k}");
            }
            assert_eq!(new_src, old_src, "{set}");
            assert_eq!(new, old, "{set}");
            let sys_old = Settings::stack(&[(&s.defaults, Source::AllGames)], set).0;
            assert_eq!(s.system_for(set), sys_old, "{set}");
        }
    }

    /// Of any two scopes that set the same key, the more specific wins, and
    /// the origin names it.
    /// A Model 3 set's place (`model3/SET`) resolves through the same
    /// chain: its cabinet kind's scope, shared with Model 2 games of that
    /// kind, over its board family's, which no Model 2 game reads.
    #[test]
    fn a_model3_set_resolves_through_its_kind_and_board_family() {
        let mut s = Settings { defaults: layer_of(&[("sfx_db", "1")]), ..Settings::default() };
        s.scopes.insert("board-model3".into(), layer_of(&[("sfx_db", "2"), ("music_db", "3")]));
        s.scopes.insert("kind-driving".into(), layer_of(&[("sfx_db", "4")]));
        let mut s = without_scope_files(s);
        let at = |k: &str| KEYS.iter().position(|x| *x == k).unwrap();
        let (v, src) = s.resolve("model3/scud");
        assert_eq!((v.sfx_db, src[at("sfx_db")]), (4.0, Source::Cabinet));
        assert_eq!((v.music_db, src[at("music_db")]), (3.0, Source::BoardFamily));
        // A version reads its title's scopes (the same chain).
        assert_eq!(s.resolve("model3/scudplus").0.music_db, 3.0);
        // A fighter on Model 3: the family's, not the driving kind's.
        let (v, src) = s.resolve("model3/vf3a");
        assert_eq!((v.sfx_db, src[at("sfx_db")]), (2.0, Source::BoardFamily));
        assert_eq!(s.system_for("model3/vf3a").sfx_db, 2.0);
        // A Model 2 driving game has the kind's and not Model 3's family.
        let (v, src) = s.resolve("daytona");
        assert_eq!((v.sfx_db, src[at("sfx_db")], src[at("music_db")]), (4.0, Source::Cabinet, Source::Default));
        assert_eq!(Source::BoardFamily.scope_name_of("model3/vf3a"), "board-model3");
        assert_eq!(Source::Cabinet.scope_name_of("model3/scud"), "kind-driving");
        assert_eq!(Source::BoardFamily.scope_name_of("daytona"), "board-model2");
    }

    #[test]
    fn the_more_specific_scope_wins_for_each_pair() {
        let game = romset::games::find("daytona").unwrap();
        let names = romset::scopes::chain_names(game);
        assert_eq!(names, ["daytona", "kind-driving", "board-model2-original", "board-model2", "default"]);
        // Lowest first: default, family, revision, kind, game, command line.
        let order = [
            Source::AllGames,
            Source::BoardFamily,
            Source::BoardRevision,
            Source::Cabinet,
            Source::Game,
            Source::CommandLine,
        ];
        for lo in 0..order.len() {
            for hi in lo + 1..order.len() {
                let mut s = Settings::default();
                let put = |s: &mut Settings, i: usize, v: &str| match order[i] {
                    Source::AllGames => {
                        s.defaults.insert("sfx_db".into(), v.into());
                    }
                    Source::BoardFamily => {
                        s.scopes.entry("board-model2".into()).or_default().insert("sfx_db".into(), v.into());
                    }
                    Source::BoardRevision => {
                        s.scopes.entry("board-model2-original".into()).or_default().insert("sfx_db".into(), v.into());
                    }
                    Source::Cabinet => {
                        s.scopes.entry("kind-driving".into()).or_default().insert("sfx_db".into(), v.into());
                    }
                    Source::Game => {
                        s.games.entry("daytona".into()).or_default().insert("sfx_db".into(), v.into());
                    }
                    Source::CommandLine => {
                        s.cli.insert("sfx_db".into(), v.into());
                    }
                    Source::Default => {}
                };
                put(&mut s, lo, "1");
                put(&mut s, hi, "2");
                s.games.entry("daytona".into()).or_default();
                let mut s = without_scope_files(s);
                let (v, src) = s.resolve("daytona");
                let at = KEYS.iter().position(|k| *k == "sfx_db").unwrap();
                assert_eq!((v.sfx_db, src[at]), (2.0, order[hi]), "{:?} over {:?}", order[hi], order[lo]);
                // Only the lower one set: it is the origin.
                let mut t = Settings::default();
                put(&mut t, lo, "1");
                t.games.entry("daytona".into()).or_default();
                let mut t = without_scope_files(t);
                let (v, src) = t.resolve("daytona");
                assert_eq!((v.sfx_db, src[at]), (1.0, order[lo]));
            }
        }
    }

    /// A scope reaches only the games in it: a kind's file, the other
    /// kinds' games and the other boards' do not see.
    #[test]
    fn a_scope_reaches_only_its_games() {
        let mut s = Settings::default();
        s.scopes.insert("kind-gun".into(), layer_of(&[("sfx_db", "5")]));
        s.scopes.insert("board-model2c".into(), layer_of(&[("music_db", "-3")]));
        let mut s = without_scope_files(s);
        let (hotd, src) = s.resolve("hotd");
        assert_eq!((hotd.sfx_db, hotd.music_db), (5.0, -3.0));
        let at = |k: &str| KEYS.iter().position(|x| *x == k).unwrap();
        assert_eq!((src[at("sfx_db")], src[at("music_db")]), (Source::Cabinet, Source::BoardRevision));
        let (d, src) = s.resolve("daytona");
        let plain = without_scope_files(Settings::default()).resolve("daytona").0;
        assert_eq!((d.sfx_db, d.music_db), (plain.sfx_db, plain.music_db));
        assert_eq!(src[at("sfx_db")], Source::Default);
        // The inherited baseline of a game: what it plays with under its own.
        assert_eq!(s.system_for("hotd").sfx_db, 5.0);
        assert_eq!(s.system_for("").sfx_db, plain.sfx_db);
    }

    /// The six bezel keys are ordinary scoped keys: every scope accepts them
    /// and the chain resolves them like the rest (a board family's, a revision's,
    /// a kind's, the game's own, in that order of strength).
    #[test]
    fn the_bezel_keys_are_scoped_at_every_scope() {
        for k in BEZEL_KEYS {
            assert_eq!(key_class(k), Some(KeyClass::Scoped), "{k}");
        }
        let at = |k: &str| KEYS.iter().position(|x| *x == k).unwrap();
        let mut s = Settings::default();
        s.scopes.insert("board-model2".into(), layer_of(&[("lighting", "showroom"), ("edge_glow", "on")]));
        s.scopes.insert("board-model2-original".into(), layer_of(&[("lighting", "cabinet"), ("bezel_frame", "a.png")]));
        s.scopes.insert("kind-driving".into(), layer_of(&[("bezel_frame", "b.png"), ("bezel_wide", "stretch")]));
        s.games.insert("daytona".into(), layer_of(&[("bezel", "false")]));
        let mut s = without_scope_files(s);
        let (d, src) = s.resolve("daytona");
        assert_eq!((d.lighting.map(|l| l.name()), d.edge_glow), (Some("cabinet"), crate::surround::Glow::On));
        assert_eq!((d.bezel_frame.as_str(), d.bezel), ("b.png", false));
        assert_eq!(src[at("edge_glow")], Source::BoardFamily);
        assert_eq!(src[at("lighting")], Source::BoardRevision);
        assert_eq!(src[at("bezel_frame")], Source::Cabinet);
        assert_eq!(src[at("bezel")], Source::Game);
        // A game on another revision sees the family's values, not the revision's.
        let (v, _) = s.resolve("vf2");
        assert_eq!(
            (v.lighting.map(|l| l.name()), v.edge_glow),
            (Some("showroom"), crate::surround::Glow::On),
            "vf2 is on the family"
        );
        let (g, _) = s.resolve("hotd");
        assert_eq!(g.bezel_frame, "", "a gun game does not take the driving kind's frame");
    }

    /// A built-in frame's name has a colon, which no file name of the player's may: it is
    /// accepted by itself, kept by the edit, written, read back and resolved.
    #[test]
    fn a_built_in_frame_pick_is_set_edited_saved_and_resolved() {
        let pick = "built-in: kind-driving";
        let mut g = GameSettings::default();
        assert!(g.set("bezel_frame", pick), "the Frame row's value");
        assert_eq!(g.get("bezel_frame"), pick);
        for bad in ["built-in: nothing", "built-in: ", "built-in: ../x.png", "built-in:kind-driving", "c: x.png"] {
            assert!(!g.set("bezel_frame", bad), "{bad}");
        }
        for for_all in [false, true] {
            let mut s = without_scope_files(Settings::default());
            s.games.insert("daytona".into(), Layer::new());
            let mut v = s.resolve("daytona").0;
            v.bezel_frame = pick.into();
            s.apply_edit("daytona", &v, for_all);
            assert_eq!(s.resolve("daytona").0.bezel_frame, pick, "kept by the edit, for all: {for_all}");
            // Written and read back, as the settings file and the game's own file are.
            let back = if for_all {
                Settings::parse(&s.text()).defaults
            } else {
                let text: String = s.games["daytona"].iter().map(|(k, v)| format!("{k} = {v}\n")).collect();
                layer(Path::new("daytona/settings.txt"), lines(&text))
            };
            assert_eq!(back.get("bezel_frame").map(String::as_str), Some(pick), "for all: {for_all}");
            let mut r = without_scope_files(Settings::default());
            r.games.insert("daytona".into(), back);
            assert_eq!(r.resolve("daytona").0.bezel_frame, pick);
        }
    }

    /// An edit that gives a game what its kind already gives it is not
    /// stored in the game's file; one that differs is.
    #[test]
    fn a_game_keeps_only_what_differs_from_its_scopes() {
        let mut s = Settings::default();
        s.scopes.insert("kind-gun".into(), layer_of(&[("sfx_db", "5")]));
        let mut s = without_scope_files(s);
        s.games.insert("hotd".into(), Layer::new());
        let mut v = s.resolve("hotd").0;
        v.music_db = 2.0;
        s.apply_edit("hotd", &v, false);
        assert_eq!(s.games["hotd"], layer_of(&[("music_db", "2")]));
        v.sfx_db = 7.0;
        s.apply_edit("hotd", &v, false);
        assert_eq!(s.games["hotd"].get("sfx_db").map(String::as_str), Some("7"));
        v.sfx_db = 5.0;
        s.apply_edit("hotd", &v, false);
        assert!(!s.games["hotd"].contains_key("sfx_db"));
    }

    #[test]
    fn scope_files_refuse_what_their_class_does_not_accept() {
        let f = Path::new("scopes/x.txt");
        let text = "sfx_db = 4\ngear_lever = gate\nrom = /a\nfullscreen = true\nversion.vf = vf2\nnonsense = 1\n";
        let board = scope_from_text(f, text, Source::BoardRevision);
        assert_eq!(board, layer_of(&[("sfx_db", "4")]));
        // A kind may set a no-board key, and never a global one.
        let kind = scope_from_text(f, text, Source::Cabinet);
        assert_eq!(kind, layer_of(&[("sfx_db", "4"), ("gear_lever", "gate")]));
        assert_eq!(key_class("gear_lever"), Some(KeyClass::NoBoard));
        assert_eq!(key_class("sfx_db"), Some(KeyClass::Scoped));
        assert_eq!(key_class("rom"), None);
        assert!(GLOBAL_KEYS.iter().all(|k| !KEYS.contains(k)));
        // The preset and the old temporal form read as in any layer.
        let l = scope_from_text(f, "preset = crt\ntemporal = 75\n", Source::Cabinet);
        assert_eq!(l.get("temporal").map(String::as_str), Some("on"));
        assert_eq!(l.get("render").map(String::as_str), Some("75"));
    }

    /// Scope files parse as any settings file does (CRLF, quotes, comments).
    #[test]
    fn scope_files_read_like_other_settings_files() {
        let l = scope_from_text(Path::new("x"), "\u{feff}# kind\r\nsfx_db=\"4\"\r\nwide = False\r\n", Source::Cabinet);
        assert_eq!(l, layer_of(&[("sfx_db", "4"), ("wide", "false")]));
    }

    #[test]
    fn origins_have_scope_names() {
        let h = romset::games::find("hotd").ok();
        let name = |s: Source| s.scope_name(h);
        assert_eq!(name(Source::Default), "built-in");
        assert_eq!(name(Source::AllGames), "default");
        assert_eq!(name(Source::BoardFamily), "board-model2");
        assert_eq!(name(Source::BoardRevision), "board-model2c");
        assert_eq!(name(Source::Cabinet), "kind-gun");
        assert_eq!(name(Source::Game), "hotd");
        assert_eq!(name(Source::CommandLine), "command line");
        // The log line names the new scopes, and keeps the old words.
        let mut src = [Source::Default; KEYS.len()];
        src[KEYS.iter().position(|k| *k == "sfx_db").unwrap()] = Source::Cabinet;
        src[KEYS.iter().position(|k| *k == "wide").unwrap()] = Source::AllGames;
        let line = describe("hotd", &GameSettings::default(), &src);
        assert!(line.contains(" (kind-gun)") && line.contains(" (all games)"), "{line}");
    }
    /// Rumble asked for in a scope file counts at start-up, and the picture
    /// style the other games keep includes what a kind scope gives.
    #[test]
    fn scope_layers_count_for_rumble_and_the_inherited_style() {
        let mut s = without_scope_files(Settings::default());
        assert!(!s.any_rumble());
        s.scopes.insert("kind-gun".into(), layer_of(&[("force_feedback", "rumble"), ("preset", "comic")]));
        assert!(s.any_rumble());
        assert_eq!(s.all_games_preset("hotd"), Preset::Comic);
        assert_ne!(s.all_games_preset("daytona"), Preset::Comic);
    }

    /// A data folder of its own with `text` as its settings file (none: no
    /// file yet), and the settings read from it.
    fn made(name: &str, text: Option<&str>) -> (PathBuf, Settings) {
        let d = std::env::temp_dir().join(format!("remodel-made-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        if let Some(t) = text {
            std::fs::write(d.join("play-settings.txt"), t).unwrap();
        }
        let s = Settings { root: Some(d.clone()), ..Settings::read_at(&d.join("play-settings.txt")) };
        (d, s)
    }

    fn file(d: &Path) -> String {
        std::fs::read_to_string(d.join("play-settings.txt")).unwrap()
    }

    const NOW: &str = env!("CARGO_PKG_VERSION");

    #[test]
    fn only_a_new_installs_own_launcher_start_is_asked() {
        use crate::first_walk::owed;
        let (d, mut s) = made("owed", None);
        assert_eq!(owed(&s, true, false), (true, false));
        // A direct start is told, once, and never asked; nobody there, neither.
        assert_eq!(owed(&s, true, true), (false, true));
        assert_eq!(owed(&s, false, false), (false, false));
        assert_eq!(owed(&s, false, true), (false, false));
        s.first_look = Some(FIRST_LOOK_TOLD.into());
        assert_eq!(owed(&s, true, true), (false, false));
        assert_eq!(owed(&s, true, false), (true, false), "the launcher still asks");
        s.first_look = Some(FIRST_LOOK_DONE.into());
        assert_eq!(owed(&s, true, false), (false, false));
        let (e, old) = made("owed-old", Some("fullscreen = true\n"));
        assert_eq!((owed(&old, true, false), owed(&old, true, true)), ((false, false), (false, false)));
        std::fs::remove_dir_all(d).unwrap();
        std::fs::remove_dir_all(e).unwrap();
    }

    #[test]
    fn skipping_writes_no_setting_and_finishing_writes_the_choices() {
        use crate::pages::first_look::{Choices, Out};
        let (d, mut s) = made("walked", None);
        s.first_look = Some(FIRST_LOOK_DONE.into());
        s.save();
        let before = file(&d);
        crate::first_walk::finish(&mut s, Out::Skip);
        assert_eq!(file(&d), before);
        let choices = Choices { arcade: true, bezel: false, shape: Aspect::Four3, vrr: Some(true) };
        crate::first_walk::finish(&mut s, Out::Finish { choices, shape: true });
        let text = file(&d);
        for line in ["shader = arcade-crt\n", "bezel = false\n", "wide = false\n", "vrr = true\n"] {
            assert!(text.contains(line), "{line}: {text}");
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_new_file_says_who_made_it_and_is_owed_the_first_look() {
        let (d, mut s) = made("new", None);
        assert!(s.fresh && s.first_look_due());
        s.save();
        let text = file(&d);
        assert!(text.contains(&format!("written_by = {NOW}\n")), "{text}");
        assert!(text.contains(&format!("created_by = {NOW}\n")), "{text}");
        assert!(!text.contains("first_look"), "{text}");
        // Asked again until it is shown or skipped.
        s = Settings::read_at(&d.join("play-settings.txt"));
        assert!(!s.fresh && s.first_look_due());
        s.root = Some(d.clone());
        s.first_look = Some(FIRST_LOOK_DONE.into());
        s.save();
        assert!(!Settings::read_at(&d.join("play-settings.txt")).first_look_due());
        assert!(file(&d).contains("first_look = done\n"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn an_older_file_is_an_upgrade_and_gets_no_maker() {
        let old = "# remodel-play settings\nrom = /roms\nfullscreen = false\nnews = 1\n";
        let (d, mut s) = made("older", Some(old));
        assert!(!s.fresh && !s.first_look_due() && s.created_by.is_none());
        assert_eq!(file(&d), old, "reading writes nothing");
        s.fullscreen = true;
        s.save();
        let text = file(&d);
        assert!(text.contains(&format!("written_by = {NOW}\n")), "{text}");
        assert!(!text.contains("created_by") && text.contains("news = 1\n"), "{text}");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_file_recomplauncher_made_is_a_new_install() {
        let (d, mut s) = made("front", Some("[x]\ncreated_by = recomplauncher\n"));
        assert!(!s.fresh && s.first_look_due());
        s.first_look = Some(FIRST_LOOK_TOLD.into());
        assert!(s.first_look_due(), "told on a direct start, still asked in the launcher");
        s.save();
        let text = file(&d);
        assert!(text.contains("created_by = recomplauncher\n"), "kept: {text}");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_save_brings_written_by_up_and_leaves_created_by() {
        let old = "written_by = 0.1.0\ncreated_by = 0.1.0\nfirst_look = whatever\nfullscreen = true\n";
        let (d, s) = made("bump", Some(old));
        assert_eq!(s.made_by(), "written by 0.1.0, created by 0.1.0");
        assert_eq!(file(&d), old, "reading writes nothing");
        s.save();
        let text = file(&d);
        assert!(text.contains(&format!("written_by = {NOW}\n")), "{text}");
        assert!(text.contains("created_by = 0.1.0\n") && text.contains("first_look = whatever\n"), "{text}");
        std::fs::remove_dir_all(d).unwrap();
    }
}
