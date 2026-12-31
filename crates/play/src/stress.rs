//! `--stress-settings SEED[:MS]`: a hunt for lock-ups, for checking. Every MS
//! milliseconds (default 250) of a run something is changed the way a
//! player's menu would change it: picture settings (one to three at once,
//! or a whole picture style), the window's size, fullscreen, the Esc menu
//! open or closed. The player prints each change (`stress ...`), so a
//! harness (`tools/settings-stress.sh`, `make settings-stress`) can tell a
//! run that stopped changing from one that finished. The choices come from
//! SEED, so a run that hung can be repeated.

use crate::settings::Preset;

/// Settings that change what is drawn or how the game is paced, each with
/// values it takes (a test checks they parse). Controls are not here: they
/// are tuned live and have no graphics to hang on.
pub const CHOICES: &[(&str, &[&str])] = &[
    ("wide", &["true", "false", "16:9"]),
    ("bezel", &["true", "false"]),
    (
        "bezel_frame",
        &["default.png", "kind-driving.png", "kind-driving.webp", "no-such-frame.png", "built-in: kind-driving"],
    ),
    ("bezel_wide", &["follow", "made", "stretch", "frame", "hide"]),
    ("bezel_fill", &["auto", "dark", "spill", "wings"]),
    ("edge_glow", &["auto", "on", "off"]),
    ("lighting", &["auto", "off", "subtle", "cabinet", "showroom"]),
    ("hud_edges", &["true", "false"]),
    ("trigger_flash", &["true", "false"]),
    ("side_panels", &["true", "false"]),
    ("exact", &["true", "false"]),
    ("smooth", &["true", "false"]),
    ("run_ahead", &["0", "1", "2", "3"]),
    ("aa", &["0", "4", "8"]),
    ("temporal", &["off", "50", "75", "taa"]),
    ("render", &["screen", "67", "board2"]),
    ("stipple", &["blend", "keep"]),
    ("depth", &["true", "false"]),
    ("shading", &["flat", "vertex", "pixel"]),
    ("crease", &["auto", "0", "60"]),
    ("shading_fine", &["true", "false"]),
    ("shading_balance", &["true", "false"]),
    ("pack", &["true", "false"]),
    ("tex_filter", &["off", "mip", "2", "16"]),
    ("materials", &["true", "false"]),
    ("materials_relief", &["off", "2"]),
    ("bloom", &["off", "25", "100"]),
    ("shader", &["off", "arcade-crt", "studio-crt", "lines-only", "game-pixels"]),
    ("look", &["true", "false"]),
    ("sfx_db", &["-30", "0", "6"]),
    ("music_db", &["-30", "0", "6"]),
];

/// One change.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// These settings, together.
    Set(Vec<(&'static str, String)>),
    Preset(Preset),
    /// The surface and the views at this size in pixels.
    Resize(u32, u32),
    Fullscreen(bool),
    Menu(bool),
}

impl Action {
    /// The action a recorded event stands for: None for events that are not
    /// the menu's or the window's (saves, loads, cheats: the player's own).
    pub fn from_event(text: &str) -> Option<Action> {
        use model2::recording::PlayerEvent as E;
        Some(match E::parse(text).ok()? {
            E::Set { key, value } => Action::Set(vec![(crate::settings::KEYS.iter().find(|k| **k == key)?, value)]),
            E::Window(w, h) => Action::Resize(w, h),
            E::Fullscreen(on) => Action::Fullscreen(on),
            E::Menu(open) => Action::Menu(open),
            _ => return None,
        })
    }
}

// The recording's text; only the tests turn an action into events.
#[cfg(test)]
impl Action {
    /// The recording's player events for it (`model2::recording::PlayerEvent`'s
    /// text), one a line: what a live replay turns back into the action.
    pub fn events(&self) -> Vec<String> {
        use model2::recording::PlayerEvent as E;
        match self {
            Action::Set(c) => c.iter().map(|(k, v)| E::Set { key: k.to_string(), value: v.clone() }.text()).collect(),
            Action::Preset(p) => vec![E::Set { key: "preset".into(), value: p.name().to_string() }.text()],
            Action::Resize(w, h) => vec![E::Window(*w, *h).text()],
            Action::Fullscreen(on) => vec![E::Fullscreen(*on).text()],
            Action::Menu(open) => vec![E::Menu(*open).text()],
        }
    }
}

pub struct Stress {
    rng: u64,
    every: f64,
    next: f64,
    /// Changes made so far.
    pub count: u64,
    fullscreen: bool,
    menu: bool,
}

impl Stress {
    /// From `SEED` or `SEED:MS`.
    pub fn parse(s: &str) -> Result<Stress, String> {
        let (seed, ms) = s.split_once(':').unwrap_or((s, "250"));
        let seed: u64 = seed.parse().map_err(|_| "--stress-settings wants SEED[:MS]")?;
        let ms: u32 =
            ms.parse().ok().filter(|m| (10..=60_000).contains(m)).ok_or("--stress-settings: MS is 10 to 60000")?;
        Ok(Stress {
            rng: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1,
            every: ms as f64 / 1000.0,
            next: 4.0,
            count: 0,
            fullscreen: false,
            menu: false,
        })
    }

    fn rand(&mut self, n: usize) -> usize {
        // xorshift64*
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        (self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % n.max(1)
    }

    /// The change due at `secs` into the run, if any. The first is 4 s in
    /// (the game has started by then).
    pub fn due(&mut self, secs: f64) -> Option<Action> {
        if secs < self.next {
            return None;
        }
        self.next = secs + self.every;
        self.count += 1;
        Some(match self.rand(20) {
            0 => Action::Preset(Preset::ALL[self.rand(Preset::ALL.len() - 1)]),
            1 | 2 => {
                const SIZES: [(u32, u32); 8] =
                    [(640, 360), (1280, 720), (1920, 1080), (2560, 1440), (800, 800), (3440, 1440), (320, 240), (1, 1)];
                let (w, h) = SIZES[self.rand(SIZES.len())];
                Action::Resize(w, h)
            }
            3 => {
                self.fullscreen = !self.fullscreen;
                Action::Fullscreen(self.fullscreen)
            }
            4 | 5 => {
                self.menu = !self.menu;
                Action::Menu(self.menu)
            }
            _ => Action::Set(
                (0..1 + self.rand(3))
                    .map(|_| {
                        let (k, vs) = CHOICES[self.rand(CHOICES.len())];
                        (k, vs[self.rand(vs.len())].to_string())
                    })
                    .collect(),
            ),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::GameSettings;

    #[test]
    fn the_bezel_settings_are_among_the_choices() {
        for k in crate::settings::BEZEL_KEYS {
            assert!(CHOICES.iter().any(|c| c.0 == k), "{k}");
        }
    }

    #[test]
    fn every_choice_parses() {
        for (k, vs) in CHOICES {
            for v in *vs {
                assert!(GameSettings::default().set(k, v), "{k} = {v}");
            }
        }
    }

    /// Every action the stress runner makes is events that read back as it,
    /// the preset as its name (the player records the keys a preset changed).
    #[test]
    fn actions_become_events_and_back() {
        let mut s = Stress::parse("7:10").unwrap();
        let mut n = 0;
        for i in 0..2000 {
            let Some(a) = s.due(i as f64 * 0.02) else { continue };
            for e in a.events() {
                assert!(!e.contains(" #") && !e.contains('\n'), "{e}");
                assert!(model2::recording::PlayerEvent::parse(&e).is_ok(), "{e}");
                let back = Action::from_event(&e).unwrap_or_else(|| panic!("{e}"));
                if !matches!(a, Action::Preset(_)) {
                    assert_eq!(back.events(), vec![e.clone()]);
                }
                n += 1;
            }
        }
        assert!(n > 100);
        assert_eq!(Action::from_event("cheat free=on"), None);
        assert_eq!(Action::from_event("set nonsense=1"), None);
        assert_eq!(Action::from_event("menu open"), Some(Action::Menu(true)));
    }

    /// What the player records for a setting change is the keys that came out
    /// different (`set KEY=VALUE`); replaying those events through
    /// `Action::from_event` on the settings the run began with ends on the
    /// same settings as the run did, step by step, presets and all.
    #[test]
    fn recorded_set_events_reproduce_the_settings() {
        use crate::settings::{GameSettings, KEYS};
        let game = romset::games::find("topskatr").unwrap();
        let mut run = GameSettings::default();
        let mut replay = run.clone();
        let mut s = Stress::parse("7:10").unwrap();
        let mut changes = 0;
        for i in 0..4000 {
            let Some(action) = s.due(i as f64 * 0.02) else { continue };
            let before = run.clone();
            match &action {
                Action::Preset(p) => run.apply_preset(*p, Some(romset::catalogue::of(game))),
                Action::Set(c) => c.iter().for_each(|(k, v)| {
                    run.set(k, v);
                }),
                _ => continue,
            }
            // The player's recording: each key that differs, as an event.
            for k in KEYS.iter().filter(|k| run.get(k) != before.get(k)) {
                let e = model2::recording::PlayerEvent::Set { key: k.to_string(), value: run.get(k) }.text();
                let Some(Action::Set(c)) = Action::from_event(&e) else { panic!("{e}") };
                c.iter().for_each(|(k, v)| {
                    replay.set(k, v);
                });
                changes += 1;
            }
            assert_eq!(KEYS.map(|k| run.get(k)), KEYS.map(|k| replay.get(k)), "after {action:?}");
        }
        assert!(changes > 200);
    }

    #[test]
    fn the_same_seed_makes_the_same_changes() {
        let run = |seed: &str| {
            let mut s = Stress::parse(seed).unwrap();
            (0..400).filter_map(|i| s.due(i as f64 * 0.3)).collect::<Vec<_>>()
        };
        assert_eq!(run("7"), run("7"));
        assert_ne!(run("7"), run("8"));
        assert!(run("7:100").len() >= 100);
        assert!(Stress::parse("x").is_err() && Stress::parse("1:5").is_err());
    }
}
