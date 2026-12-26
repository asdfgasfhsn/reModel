//! The one motion system (docs/ui-kit.md, "Motion"): six paces, their
//! easings, and values that retarget from where they are. Nothing here waits
//! on a motion or blocks input: a new press gives a value a new target and it
//! goes on from where it was.
//!
//! Under reduced motion there is no travel: a [`Value::travel`] is there at
//! once, a [`Value::fade`] takes [`Pace::Quick`].

use egui::{Context, Id, LayerId, Rect, Vec2};

/// How long a motion takes, and with what easing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// 90 ms, linear: the focus ring, key caps, colour changes; every fade
    /// under reduced motion.
    Quick,
    /// 120 ms, out: the row of Channels under fast presses.
    Flick,
    /// 160 ms, out: tile growth, the end of a row's give, a version change,
    /// toasts, the pause panel.
    Move,
    /// 240 ms, in and out: a section's slide, the rail, a wall re-flowing,
    /// a step between games, a page's fade.
    Shift,
    /// 420 ms, out: a picture growing into the game page, coming back from a
    /// game, the start-up's steps.
    Scene,
    /// 640 ms, in and out: the picture pushing to full screen on Play.
    Launch,
}

/// The two easings (and none).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ease {
    Linear,
    /// Leaves fast, settles: cubic-bezier(.2, .8, .2, 1).
    Out,
    /// Both ends soft: cubic-bezier(.6, 0, .2, 1).
    InOut,
}

impl Ease {
    /// The part of the way gone at `t` of the time (both 0..=1).
    fn at(self, t: f32) -> f32 {
        // (The ends exactly: nothing moves before it starts.)
        if t <= 0.0 || t >= 1.0 {
            return t.clamp(0.0, 1.0);
        }
        let (x1, y1, x2, y2) = match self {
            Ease::Linear => return t,
            Ease::Out => (0.2, 0.8, 0.2, 1.0),
            Ease::InOut => (0.6, 0.0, 0.2, 1.0),
        };
        let curve = |a: f32, b: f32, s: f32| 3.0 * s * (1.0 - s) * ((1.0 - s) * a + s * b) + s * s * s;
        // The curve's parameter where its x is `t` (x only grows with it).
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..24 {
            let s = (lo + hi) / 2.0;
            if curve(x1, x2, s) < t {
                lo = s;
            } else {
                hi = s;
            }
        }
        curve(y1, y2, (lo + hi) / 2.0)
    }
}

impl Pace {
    pub const fn secs(self) -> f64 {
        match self {
            Pace::Quick => 0.090,
            Pace::Flick => 0.120,
            Pace::Move => 0.160,
            Pace::Shift => 0.240,
            Pace::Scene => 0.420,
            Pace::Launch => 0.640,
        }
    }

    const fn ease(self) -> Ease {
        match self {
            Pace::Quick => Ease::Linear,
            Pace::Flick | Pace::Move | Pace::Scene => Ease::Out,
            Pace::Shift | Pace::Launch => Ease::InOut,
        }
    }
}

/// A number on its way to a target. Times are the screen's clock in seconds
/// (`egui`'s `input.time`), so a test needs no window and no sleeping.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Value {
    from: f32,
    to: f32,
    start: f64,
    secs: f64,
    ease: Ease,
}

impl Default for Value {
    fn default() -> Self {
        Value::at_rest(0.0)
    }
}

impl Value {
    pub const fn at_rest(v: f32) -> Value {
        Value { from: v, to: v, start: 0.0, secs: 0.0, ease: Ease::Linear }
    }

    /// Be at `v`, without moving there.
    pub fn jump(&mut self, v: f32) {
        *self = Value::at_rest(v);
    }

    /// Head for `to`: a position, a size, anything the eye follows across the
    /// screen. May be called every frame: the same target changes nothing.
    pub fn travel(&mut self, to: f32, pace: Pace, now: f64, reduced: bool) {
        if reduced {
            self.jump(to);
        } else {
            self.head(to, pace.secs(), pace.ease(), now);
        }
    }

    /// Head for `to`: a change that isn't travel (opacity, colour).
    pub fn fade(&mut self, to: f32, pace: Pace, now: f64, reduced: bool) {
        let pace = if reduced { Pace::Quick } else { pace };
        self.head(to, pace.secs(), pace.ease(), now);
    }

    fn head(&mut self, to: f32, secs: f64, ease: Ease, now: f64) {
        if to == self.to {
            return;
        }
        // Already under way: go on, not from a standstill again.
        let ease = if ease == Ease::InOut && self.moving(now) { Ease::Out } else { ease };
        *self = Value { from: self.get(now), to, start: now, secs, ease };
    }

    pub fn get(&self, now: f64) -> f32 {
        if !self.moving(now) {
            return self.to;
        }
        let t = ((now - self.start) / self.secs) as f32;
        self.from + (self.to - self.from) * self.ease.at(t)
    }

    pub fn target(&self) -> f32 {
        self.to
    }

    pub fn moving(&self, now: f64) -> bool {
        self.from != self.to && now - self.start < self.secs
    }

    /// The value now, asking `ctx` for the next frame while it moves.
    pub fn drive(&self, ctx: &Context) -> f32 {
        let now = ctx.input(|i| i.time);
        if self.moving(now) {
            ctx.request_repaint();
        }
        self.get(now)
    }
}

/// The end of a row's give: what was pushed goes [`Bump::GIVE`] points that
/// way and springs back.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bump {
    at: Option<(f64, f32)>,
}

impl Bump {
    pub const GIVE: f32 = 10.0;

    /// Pushed past the end towards `toward` (-1 or 1). Nothing moves under
    /// reduced motion.
    pub fn push(&mut self, toward: f32, now: f64, reduced: bool) {
        self.at = (!reduced).then_some((now, toward.signum()));
    }

    /// Where it is now, in reference points from its place.
    pub fn offset(&self, now: f64) -> f32 {
        let Some((start, toward)) = self.at else { return 0.0 };
        let t = ((now - start) / Pace::Move.secs()) as f32;
        if !(0.0..1.0).contains(&t) {
            return 0.0;
        }
        toward * Self::GIVE * (t * std::f32::consts::PI).sin()
    }

    pub fn moving(&self, now: f64) -> bool {
        self.at.is_some_and(|(start, _)| now - start < Pace::Move.secs())
    }
}

fn key() -> Id {
    Id::unique("remodel-reduced-motion")
}

/// Tell every part drawn in `ctx` whether motion is reduced.
pub fn set_reduced(ctx: &Context, reduced: bool) {
    ctx.data_mut(|d| d.insert_temp(key(), reduced));
}

pub fn reduced(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp(key())).unwrap_or(false)
}

/// Print's focus: the block slides out from under the new item over 120 ms,
/// starting 60 ms late. How far out it is for the item at `rect` in `layer`,
/// 0 to 1. A rectangle that only creeps (a scroll) keeps what it has.
pub fn landed(ctx: &Context, layer: LayerId, rect: Rect) -> f32 {
    if reduced(ctx) {
        return 1.0;
    }
    let (now, pass) = (ctx.input(|i| i.time), ctx.cumulative_pass_nr());
    let size: Vec2 = rect.size().round();
    let id = Id::unique(("print-landing", layer, size.x as i32, size.y as i32));
    let since = ctx.data_mut(|data| {
        let was: Option<(Rect, f64, u64)> = data.get_temp(id);
        let since = match was {
            Some((at, since, seen))
                if pass <= seen + 1 && (at.center() - rect.center()).length() < rect.height() * 0.6 =>
            {
                since
            }
            _ => now,
        };
        data.insert_temp(id, (rect, since, pass));
        since
    });
    let t = ((now - since - 0.06) / 0.12).clamp(0.0, 1.0) as f32;
    if t < 1.0 {
        ctx.request_repaint();
    }
    1.0 - (1.0 - t).powi(3)
}

/// The player's choice (`motion = system|full|reduced`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Choice {
    /// As the system is set, where it can be asked.
    #[default]
    System,
    Full,
    Reduced,
}

impl Choice {
    pub const ALL: [Choice; 3] = [Choice::System, Choice::Full, Choice::Reduced];

    pub fn label(self) -> &'static str {
        match self {
            Choice::System => "As the system",
            Choice::Full => "Full",
            Choice::Reduced => "Reduced",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Choice::System => "system",
            Choice::Full => "full",
            Choice::Reduced => "reduced",
        }
    }

    pub fn parse(s: &str) -> Option<Choice> {
        Choice::ALL.into_iter().find(|c| c.name() == s)
    }

    /// Whether motion is reduced, `system` answering for the system.
    pub fn reduced(self, system: impl FnOnce() -> bool) -> bool {
        match self {
            Choice::System => system(),
            Choice::Full => false,
            Choice::Reduced => true,
        }
    }
}

/// Whether the system asks for reduced motion (asked once a run). False where
/// it can't be asked.
pub fn system_reduced() -> bool {
    static ASKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ASKED.get_or_init(ask_system)
}

#[cfg(windows)]
fn ask_system() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION};
    let mut on: i32 = 1;
    // SAFETY: this action writes one BOOL to the pointer and reads nothing else.
    let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
    ok != 0 && on == 0
}

/// GNOME's switch (which other desktops' portals mirror), or macOS's
/// "Reduce motion".
#[cfg(not(windows))]
fn ask_system() -> bool {
    let (program, args, yes): (&str, [&str; 3], &str) = if cfg!(target_os = "macos") {
        ("defaults", ["read", "com.apple.universalaccess", "reduceMotion"], "1")
    } else {
        ("gsettings", ["get", "org.gnome.desktop.interface", "enable-animations"], "false")
    };
    let out = std::process::Command::new(program).args(args).stderr(std::process::Stdio::null()).output();
    out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == yes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_pace_takes_its_time_and_ends_on_the_target() {
        for (pace, ms) in [
            (Pace::Quick, 90),
            (Pace::Flick, 120),
            (Pace::Move, 160),
            (Pace::Shift, 240),
            (Pace::Scene, 420),
            (Pace::Launch, 640),
        ] {
            let mut v = Value::at_rest(0.0);
            v.travel(100.0, pace, 1.0, false);
            let end = 1.0 + f64::from(ms) / 1000.0;
            assert_eq!(v.get(1.0), 0.0, "{pace:?}");
            assert!(v.moving(end - 0.001) && v.get(end - 0.001) <= 100.0, "{pace:?}");
            assert!(!v.moving(end + 0.001), "{pace:?}");
            assert_eq!(v.get(end + 0.001), 100.0);
        }
    }

    #[test]
    fn the_easings_run_from_nought_to_one_and_never_back() {
        for ease in [Ease::Linear, Ease::Out, Ease::InOut] {
            assert!(ease.at(0.0) < 1e-4 && (ease.at(1.0) - 1.0).abs() < 1e-4, "{ease:?}");
            let steps: Vec<f32> = (0..=50).map(|i| ease.at(i as f32 / 50.0)).collect();
            assert!(steps.windows(2).all(|w| w[1] >= w[0] - 1e-5), "{ease:?} {steps:?}");
        }
        // Out is well on its way early; in-and-out is not.
        assert!(Ease::Out.at(0.25) > 0.6 && Ease::InOut.at(0.25) < 0.15);
    }

    #[test]
    fn a_new_target_goes_on_from_where_the_value_is() {
        let mut v = Value::at_rest(0.0);
        v.travel(100.0, Pace::Shift, 0.0, false);
        let mid = v.get(0.12);
        assert!((20.0..99.0).contains(&mid), "{mid}");
        v.travel(-100.0, Pace::Shift, 0.12, false);
        assert_eq!(v.get(0.12), mid, "no jump");
        assert!(v.get(0.14) < mid, "and it sets off at once, not from a standstill");
        assert_eq!(v.get(0.12 + 0.241), -100.0);
        // The same target again, frame after frame, restarts nothing.
        let mut w = Value::at_rest(0.0);
        for i in 0..30 {
            w.travel(10.0, Pace::Move, f64::from(i) * 0.01, false);
        }
        assert_eq!(w.get(0.29), 10.0);
    }

    #[test]
    fn reduced_motion_has_no_travel_and_quick_fades() {
        let mut v = Value::at_rest(0.0);
        v.travel(100.0, Pace::Scene, 0.0, true);
        assert!(!v.moving(0.0));
        assert_eq!(v.get(0.0), 100.0);
        let mut a = Value::at_rest(0.0);
        a.fade(1.0, Pace::Scene, 0.0, true);
        assert!(a.moving(0.05) && !a.moving(0.091));
        let mut b = Bump::default();
        b.push(1.0, 0.0, true);
        assert_eq!(b.offset(0.08), 0.0);
    }

    #[test]
    fn a_bump_gives_ten_points_and_comes_back() {
        let mut b = Bump::default();
        assert_eq!(b.offset(0.0), 0.0);
        b.push(-1.0, 1.0, false);
        assert!((b.offset(1.08) + Bump::GIVE).abs() < 0.01);
        assert!(b.moving(1.15) && !b.moving(1.17));
        assert_eq!(b.offset(1.17), 0.0);
    }

    #[test]
    fn the_choice_asks_the_system_only_when_left_to_it() {
        assert!(Choice::System.reduced(|| true) && !Choice::System.reduced(|| false));
        assert!(!Choice::Full.reduced(|| panic!()) && Choice::Reduced.reduced(|| panic!()));
        for c in Choice::ALL {
            assert_eq!(Choice::parse(c.name()), Some(c));
        }
    }

    #[test]
    fn a_context_carries_the_reduced_flag() {
        let ctx = Context::default();
        assert!(!reduced(&ctx));
        set_reduced(&ctx, true);
        assert!(reduced(&ctx));
    }
}
