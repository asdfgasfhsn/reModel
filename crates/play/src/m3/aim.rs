//! Guns aimed by a pad's sticks and by the mouse. A Model 3 gun is a pair of
//! dials (`Kind::Aim`), each following the picture across or down; a pad's
//! sticks move a crosshair over it, or point (`stick_aim`), as they do for a
//! Model 2 gun and by the same cursor ([`StickCursor`]), and the crosshairs'
//! settings are the same (`crate::sight`).

use super::{shown, Session};
use crate::controls::Tuning;
use crate::gunborder::{self, Border};
use crate::players::{Who, MAX};
use crate::sight::Pointer;
use model2::input::{PlayerInput, StickCursor};
use model3::controls::{Control, Kind};
use romset::PadAxis;
use std::time::{Duration, Instant};
use winit::event::MouseButton;

/// The cursor's frames a second: it moves as fast as on Model 2, whatever
/// the pads are read at.
const HZ: f32 = 57.5;
/// No more of them at once, after a pause.
const MOST: f32 = 6.0;

/// Each player's gun as the sticks have it.
#[derive(Default)]
pub(super) struct Aims {
    sticks: [StickCursor; MAX],
    /// Whether each player's shot or reload was held at the last read (None:
    /// not read yet, so one held from before is no press).
    fired: [Option<bool>; MAX],
    read: Option<Instant>,
    /// Part of a frame left over.
    spare: f32,
    /// Whether the mouse was outside the picture when it last moved, and
    /// whether the shot held now began there.
    off: bool,
    reloading: bool,
    /// Whether the sticks pointed at the last poll.
    pointing: bool,
    /// The board's starts over and loads when the crosshairs were last
    /// hidden for one.
    loads: u64,
}

/// A pad's sticks for the cursor.
struct Sticks<'a> {
    axes: &'a [f32; 8],
    tuning: Tuning,
}

impl PlayerInput for Sticks<'_> {
    fn key(&self, _: &str) -> bool {
        false
    }
    fn pad_button(&self, _: romset::PadButton) -> bool {
        false
    }
    fn pad_axis(&self, a: PadAxis) -> f32 {
        self.tuning.stick.apply(self.raw_axis(a))
    }
    fn raw_axis(&self, a: PadAxis) -> f32 {
        PadAxis::ALL.iter().position(|x| *x == a).map_or(0.0, |i| self.axes[i])
    }
}

impl Aims {
    /// The cursor's frames since the last read.
    fn frames(&mut self, now: Instant) -> u32 {
        let since = self.read.replace(now).map_or(Duration::ZERO, |t| now.saturating_duration_since(t));
        let due = (self.spare + since.as_secs_f32() * HZ).min(MOST);
        self.spare = due.fract();
        due as u32
    }

    /// Player `p`'s sticks for `frames`: where their gun is then, -1 to 1
    /// across and down. `firing`: their shot or reload is held.
    fn step(
        &mut self,
        p: usize,
        pad: &Sticks,
        b: &romset::Bindings,
        point: bool,
        frames: u32,
        firing: bool,
    ) -> [f32; 2] {
        let c = &mut self.sticks[p];
        // (Pointing, the newest reading is all there is to it.)
        for _ in 0..if point { 1 } else { frames } {
            c.update(pad, b, point);
        }
        if firing && self.fired[p] == Some(false) {
            c.show();
        }
        self.fired[p] = Some(firing);
        [c.at.0, c.at.1].map(|v| 2.0 * v - 1.0)
    }

    /// No crosshair until its pad is used again.
    fn hide(&mut self) {
        self.sticks.iter_mut().for_each(StickCursor::hide);
        self.fired = Default::default();
    }
}

/// Player `p`'s (0 the first) gun among `controls`: its dials across and down.
fn gun(controls: &[Control], p: usize) -> Option<[usize; 2]> {
    let dial = |name| {
        controls
            .iter()
            .position(|c| c.name == name && usize::from(c.player) == p + 1 && matches!(c.kind, Kind::Aim(..)))
    };
    Some([dial("aimx")?, dial("aimy")?])
}

impl Session {
    /// The sticks of the pads in charge of the guns onto `level` (what the
    /// pads hold), once a read. Whichever of the mouse and a pad was used
    /// last has the gun to itself.
    pub(super) fn aim_sticks(&mut self, gilrs: Option<&gilrs::Gilrs>, level: &mut [f32], tuning: Tuning) {
        let loads = self.shared.loads.load(std::sync::atomic::Ordering::Relaxed);
        if std::mem::replace(&mut self.aims.loads, loads) != loads {
            self.aims.hide();
        }
        if gun(&self.controls, 0).is_none() {
            return;
        }
        let frames = self.aims.frames(Instant::now());
        let seating = self.seating.clone();
        let ctx = seating.ctx();
        for p in 0..ctx.players.min(MAX) {
            let (Some(dials), Some(Who::Pad(id))) = (gun(&self.controls, p), self.who.aim(p, &ctx)) else { continue };
            dials.iter().for_each(|&k| self.by_key[k] = 0.0);
            let Some(pad) = gilrs.and_then(|g| g.connected_gamepad(id)) else { continue };
            let firing = self.controls.iter().zip(level.iter()).any(|(c, v)| {
                let shot = ["trigger", "reload", "leftshot", "rightshot"].contains(&c.name);
                shot && usize::from(c.player) == p + 1 && *v > 0.5
            });
            let axes = crate::controls::raw_axes(&pad);
            let pad = Sticks { axes: &axes, tuning };
            let at = self.aims.step(p, &pad, &self.bindings, self.values.stick_point, frames, firing);
            for (k, v) in dials.into_iter().zip(at) {
                level[k] += v;
            }
        }
    }

    /// The board's own 4:3 picture in the window, pixels: what a gun's dials
    /// reach across (a wider picture goes on past it at each side).
    pub(super) fn aimed_picture(&self) -> Option<[f32; 4]> {
        let g = self.gpu.as_ref()?;
        let (width, more) = self.frame.as_ref().map_or((1, 0), |f| (f.list.width, f.list.more));
        let at = g.place.unwrap_or_else(|| shown(g.config.width, g.config.height, width, more));
        Some(board_part(at, width, more))
    }

    /// The mouse is at `x`, `y` in the window.
    pub(super) fn mouse_at(&mut self, x: f64, y: f64) {
        let Some(g) = &self.gpu else { return };
        let (width, more) = self.frame.as_ref().map_or((1, 0), |f| (f.list.width, f.list.more));
        let at = g.place.unwrap_or_else(|| shown(g.config.width, g.config.height, width, more));
        self.aims.off = outside(at, (x as f32, y as f32));
    }

    /// What mouse button `button` does as it goes `down` or up: a shot with
    /// the gun off the picture reloads, in a game whose gun does
    /// (`lostwsga`'s), as in a Model 2 game's.
    pub(super) fn shot(&mut self, button: MouseButton, down: bool) -> MouseButton {
        if button != MouseButton::Left {
            return button;
        }
        if down {
            self.aims.reloading = self.aims.off && self.controls.iter().any(|c| c.name == "reload");
        }
        if self.aims.reloading {
            MouseButton::Right
        } else {
            button
        }
    }

    /// Where the light-gun border (`gun_border`) puts the picture in a `w` x
    /// `h` window while the window shows it, as [`Session::framed`] says it
    /// of a frame, and the border: a gun game being played with it on, not a
    /// preview nor photo mode.
    #[allow(clippy::type_complexity)]
    pub(super) fn bordered(&self, w: u32, h: u32) -> Option<((f32, (f32, f32, f32, f32)), Border)> {
        let v = &self.values;
        let guns = self.bindings.controls().has_guns() && self.views.is_empty();
        if !v.gun_border || !guns || self.args.preview || self.photo.is_some() {
            return None;
        }
        // (The picture's shape is the room's, so a wide one fills it.)
        let (rw, rh) = gunborder::room(w, h, v.gun_border_width);
        let aspect = self.aspect()(rw as f32 / rh as f32);
        let [x, y, pw, ph] = gunborder::place((w, h), aspect, v.gun_border_width);
        let border = Border::around((x, y), (pw, ph), h, v.gun_border_width, v.gun_border_light);
        Some(((aspect, (x as f32, y as f32, pw as f32, ph as f32)), border))
    }

    /// Whether sticks point this game's guns (`stick_aim = point`), and
    /// whether they did until now. Their sticks are read past gilrs' own
    /// filters and are not the menu's, as over a Model 2 game.
    pub(super) fn pointing_now(&mut self) -> (bool, bool) {
        let now = self.values.stick_point && self.bindings.controls().stick_aims_gun();
        let was = std::mem::replace(&mut self.aims.pointing, now);
        if now && !was {
            self.pad_nav.release_stick();
        }
        (now, was && !now)
    }

    /// Whether `ev` is the stick pad `id` points a gun with.
    pub(super) fn points(&self, ev: &crate::pad::Event, id: gilrs::GamepadId) -> bool {
        let guns = if self.aims.pointing { self.seating.players } else { 0 };
        let seat = self.who.plays(Who::Pad(id), &self.seating.ctx());
        crate::pad::gun_stick(ev, Some(seat.unwrap_or(usize::MAX)), guns)
    }

    /// While guns are pointed: whether the pad in use points with its right
    /// stick.
    pub(super) fn points_right(&self) -> Option<bool> {
        let id = self.pad.filter(|_| self.aims.pointing)?;
        let p = self.who.plays(Who::Pad(id), &self.seating.ctx()).unwrap_or(0);
        self.aims.sticks.get(p).map(StickCursor::points_right)
    }

    /// Whether the guns are the player's to aim now: not under a menu, a box
    /// or photo mode, nor in a preview or a scripted run.
    fn aiming(&self) -> bool {
        let real = !self.args.scripted() && !self.args.preview && self.operator.is_none();
        real && self.playing() && !self.menu.visible() && self.players.is_none()
    }

    /// Where the sticks' crosshairs are drawn, in the window's pixels, each
    /// with its player and whether their number is said.
    pub(super) fn stick_sights(&self) -> Vec<([f32; 2], (usize, bool))> {
        let c = self.bindings.controls();
        if !self.aiming() || !c.stick_aims_gun() {
            return Vec::new();
        }
        let Some([x, y, w, h]) = self.aimed_picture() else { return Vec::new() };
        let ctx = self.seating.ctx();
        let by_pad = |p: &usize| matches!(self.who.aim(*p, &ctx), Some(Who::Pad(_))) && self.aims.sticks[*p].shown();
        let aimed = (0..ctx.players.min(MAX)).filter(by_pad).map(|p| {
            let at = self.aims.sticks[p].at;
            ([x + w * at.0, y + h * at.1], p)
        });
        let players =
            self.who.is_set(&ctx).then(|| (0..ctx.players).filter(|p| self.who.describe(*p, &ctx).is_some()).count());
        self.values.sights.shown_over(aimed.collect(), |p| c.own_sight(p) == Some(true), players)
    }

    /// The mouse's pointer over the game now.
    pub fn pointer(&self) -> Pointer {
        if !self.aiming() {
            return Pointer::Arrow;
        }
        // (The game's own sight is under it.)
        if self.shared.sight_aims.load(std::sync::atomic::Ordering::Relaxed) {
            return Pointer::Hidden;
        }
        let ctx = self.seating.ctx();
        let player = self.who.plays(Who::Desk, &ctx).unwrap_or(0);
        self.values.sights.pointer(self.bindings.controls(), player, self.who.is_set(&ctx))
    }
}

/// Whether `at` is outside the picture at `x`, `y`, `w` and `h`.
fn outside((x, y, w, h): (f32, f32, f32, f32), at: (f32, f32)) -> bool {
    !(x..x + w).contains(&at.0) || !(y..y + h).contains(&at.1)
}

/// The board's part of a picture at `x`, `y`, `w` and `h`, `width` points
/// across with `more` of them beyond the board's at each side.
fn board_part((x, y, w, h): (f32, f32, f32, f32), width: usize, more: usize) -> [f32; 4] {
    let beside = w * more as f32 / width as f32;
    [x + beside, y, w - 2.0 * beside, h]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn axes(x: f32, y: f32) -> [f32; 8] {
        let mut axes = [0.0; 8];
        for (v, a) in axes.iter_mut().zip(PadAxis::ALL) {
            *v = match a {
                PadAxis::LeftStickX => x,
                PadAxis::LeftStickY => y,
                _ => 0.0,
            };
        }
        axes
    }

    fn step(a: &mut Aims, at: (f32, f32), point: bool, frames: u32, firing: bool) -> [f32; 2] {
        let b = romset::Bindings::defaults(romset::games::model3_controls::of("lostwsga"));
        let axes = axes(at.0, at.1);
        a.step(0, &Sticks { axes: &axes, tuning: Tuning::default() }, &b, point, frames, firing)
    }

    /// Each Model 3 gun game has two guns on dials, and the player's
    /// crosshairs are offered for it; no other game has either.
    #[test]
    fn the_gun_games_have_two_guns_and_crosshairs() {
        for e in romset::games::model3::SETS {
            let controls = model3::controls::of(e.id);
            let guns = (0..MAX).filter(|p| gun(&controls, *p).is_some()).count();
            let c = romset::games::model3_controls::of(e.id);
            let title = e.parent.unwrap_or(e.id);
            let aims = ["lostwsga", "oceanhun", "lamachin"].contains(&title);
            assert_eq!(
                (guns, c.stick_aims_gun(), c.draws_own_sight()),
                (if aims { 2 } else { 0 }, aims, aims),
                "{}",
                e.id
            );
        }
    }

    /// Moved, the crosshair stays where the stick leaves it; pointing, it is
    /// where the stick is.
    #[test]
    fn a_stick_moves_the_gun_or_points_it() {
        let mut a = Aims::default();
        assert_eq!(step(&mut a, (0.0, 0.0), false, 1, false), [0.0, 0.0]);
        assert!(!a.sticks[0].shown());
        let at = step(&mut a, (1.0, 0.0), false, 10, false);
        assert!(at[0] > 0.3 && at[1] == 0.0 && a.sticks[0].shown(), "{at:?}");
        assert_eq!(step(&mut a, (0.0, 0.0), false, 10, false), at);
        assert!(step(&mut a, (-1.0, 1.0), false, 200, false)[0] <= -1.0);
        let mut a = Aims::default();
        let at = step(&mut a, (1.0, -1.0), true, 0, false);
        assert!(at[0] > 0.99 && at[1] < -0.98, "{at:?}");
        assert!(step(&mut a, (0.0, 0.0), true, 0, false)[0].abs() < 0.01);
    }

    /// A shot shows the crosshair, but not one held from before; hidden, it
    /// stays so until the next.
    #[test]
    fn a_shot_shows_the_crosshair() {
        let mut a = Aims::default();
        step(&mut a, (0.0, 0.0), false, 1, true);
        assert!(!a.sticks[0].shown());
        step(&mut a, (0.0, 0.0), false, 1, false);
        step(&mut a, (0.0, 0.0), false, 0, true);
        assert!(a.sticks[0].shown());
        a.hide();
        step(&mut a, (0.0, 0.0), false, 1, true);
        assert!(!a.sticks[0].shown());
    }

    /// The cursor goes as fast however often the pads are read, and doesn't
    /// jump after a pause.
    #[test]
    fn the_cursor_moves_by_the_clock() {
        let start = Instant::now();
        for hz in [60u32, 120, 240] {
            let mut a = Aims::default();
            let all: u32 = (0..=hz).map(|i| a.frames(start + Duration::from_secs(1) * i / hz)).sum();
            assert!((56..=58).contains(&all), "{hz} Hz: {all}");
            assert!(a.frames(start + Duration::from_secs(60)) <= MOST as u32);
        }
    }

    /// The border and all outside it are off the picture; its corners are not.
    #[test]
    fn the_border_is_off_the_picture() {
        for (w, h) in [(1920u32, 1080u32), (3440, 1440), (1024, 768)] {
            let [x, y, pw, ph] = gunborder::place((w, h), 4.0 / 3.0, 2);
            let at = (x as f32, y as f32, pw as f32, ph as f32);
            let off = |px: u32, py: u32| outside(at, (px as f32, py as f32));
            assert!(!off(x, y) && !off(x + pw - 1, y + ph - 1) && !off(w / 2, h / 2));
            for s in Border::around((x, y), (pw, ph), h, 2, 100).strips {
                assert!(off(s[0], s[1]) && off(s[0] + s[2] - 1, s[1] + s[3] - 1));
            }
            assert!(off(0, 0) && off(w - 1, h - 1));
        }
    }

    /// The dials reach across the board's picture, wherever it is.
    #[test]
    fn the_guns_reach_across_the_boards_picture() {
        assert_eq!(board_part((0.0, 0.0, 640.0, 480.0), 496, 0), [0.0, 0.0, 640.0, 480.0]);
        assert_eq!(board_part((100.0, 50.0, 600.0, 300.0), 600, 100), [200.0, 50.0, 400.0, 300.0]);
    }
}
