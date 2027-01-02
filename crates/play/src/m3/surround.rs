//! The bezel surround round a Model 3 set's picture: the player's frame,
//! the edge glow, the frame's lighting, and its lamps and streaks on the
//! game's signals, by the Model 2 player's own code: the session of it
//! (`crate::surround::session::Surround`, which takes the game as a
//! `GameKey` and its signals through the board-neutral signal port), the
//! surround pass (`crate::surround_gpu`) and the settings and menu rows.
//! The machine's side is `model3::signals` (its work RAM, big-endian, its
//! lamps port and its controls) and the set's table
//! `romset::games::m3_signals_text`.
//!
//! What is the Model 3 player's own, and why: its board model runs on a
//! thread of its own and the window does not own the machine, so the board
//! model reads the signals after each frame while the window asks for them
//! ([`read_signals`]) and the window takes the last reading, where a Model
//! 2 player reads its machine at the redraw; and the picture a frame places
//! is the board's own, drawn as wide as the frame's window asks
//! (`super::more_for`), where a Model 2 player sizes its view.

use super::{Session, Shared, FPS};
use crate::surround::session::{MenuFacts, Scene, Target};
use romset::scopes::GameKey;
use std::sync::atomic::Ordering;

/// The surround session's view of a Model 3 session (`Scene`), borrowed
/// field by field so the session's `surround` can be borrowed mutably
/// beside it. A same-screen link draws none (as on Model 2: a window a
/// machine); a network game does (this cabinet's own signals).
macro_rules! scene {
    ($s:expr) => {
        Scene {
            values: &$s.values,
            // (The launcher's preview draws it beside its settings only, by
            // the Model 2 preview's rule.)
            game: $s.surround_key.filter(|_| {
                crate::draws_surround(crate::plain_preview($s.args.preview, $s.presented), !$s.views.is_empty())
            }),
            photo: $s.photo.is_some(),
            // The streaks stand still under the menu, as the game does; a
            // network game runs on under it.
            paused: $s.menu.open && !$s.net,
            shot_frames: false,
            still: $s.args.shot.is_some(),
            copy_offered: $s.copy_offered,
            fps: FPS as f32,
        }
    };
}

/// After a frame, the surround's signals of the session's own machine (as
/// a Model 2 player's `Surround::signals`, the same function) for the
/// window, while it asks for them: only reading, so the machine and its
/// state hash are as they were.
pub(super) fn read_signals(machine: &model3::Machine, shared: &Shared, key: Option<&GameKey>) {
    let Some(key) = key.filter(|_| shared.signals_wanted.load(Ordering::Relaxed)) else { return };
    let read = crate::surround::session::Surround::signals(machine, key);
    *shared.signals.lock().unwrap() = Some(read);
}

impl Session {
    /// Look the player's frame up again when the set or the Bezel settings
    /// changed, a lookup's result in (`Surround::refresh_frame`); the
    /// window redraws when a lookup on its thread is done. True if the
    /// frame changed.
    pub(super) fn refresh_surround(&mut self) -> bool {
        let window = self.gpu.as_ref().map(|g| g.window.clone());
        let wake = move || window.map(|w| std::sync::Arc::new(move || w.request_redraw()) as crate::bezel_frame::Wake);
        let scene = scene!(self);
        self.surround.refresh_frame(&scene, wake)
    }

    /// Where the player's frame puts the picture in a `w` x `h` window, when
    /// it is drawn: the picture's width over its height, and its left, top,
    /// width and height in pixels.
    pub(super) fn framed(&self, w: u32, h: u32) -> Option<(f32, (f32, f32, f32, f32))> {
        let scene = scene!(self);
        let (f, plan) = self.surround.frame_plan(&scene, w, h)?;
        let [x, y, pw, ph] = f.picture(plan, w, h);
        Some((plan.aspect, (x as f32, y as f32, pw as f32, ph as f32)))
    }

    /// What the surround pass draws in a `w` x `h` window with the picture
    /// at `pic` (None: nothing). The signals are the board model's last
    /// reading, and it is asked to read them while a job wants them.
    pub(super) fn surround_job(
        &mut self,
        w: u32,
        h: u32,
        pic: [u32; 4],
        snap: bool,
    ) -> Option<crate::surround_gpu::Job> {
        // (Nothing but black round a gun border.)
        if self.gpu.as_ref().is_some_and(|g| g.border.is_some()) {
            self.shared.signals_wanted.store(false, Ordering::Relaxed);
            return None;
        }
        let scene = scene!(self);
        let shared = &self.shared;
        let asked = std::cell::Cell::new(false);
        let signals = |_: &GameKey| {
            asked.set(true);
            shared.signals.lock().unwrap().unwrap_or_default()
        };
        // The screen filter's tube, as the Model 2 player's: the glow
        // follows its curve and corners.
        let tube = self.look().filter.curve_and_corner();
        let job = self.surround.job(signals, &scene, &Target { w, h, pic, snap, tube });
        self.shared.signals_wanted.store(asked.get(), Ordering::Relaxed);
        job
    }

    /// What the menu's Bezel rows show of the frame in a `w` x `h` window.
    pub(super) fn bezel_facts(&mut self, w: u32, h: u32) -> MenuFacts {
        let scene = scene!(self);
        let shown = self.menu.visible();
        self.surround.menu_facts(&scene, w, h, self.surround_key, shown)
    }

    /// The surround read the picture back at the last redraw (its spill,
    /// streaks or lighting, beside a picture that does not fill the window):
    /// the player keeps the surface copyable while it does, as a Model 2
    /// game's (`sync_surface_copy`).
    pub fn wants_surface_copy(&self) -> bool {
        self.surround_copy
    }

    /// The player configured its surface again (made it copyable or not):
    /// the redraws draw to it as it is now.
    pub fn surface_config(&mut self, config: &wgpu::SurfaceConfiguration) {
        if let Some(g) = &mut self.gpu {
            g.config = config.clone();
        }
    }
}
