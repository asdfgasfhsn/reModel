//! The bezel/surround session: the player's frame for a game, how it is
//! laid out for a window, and the job the surround pass draws each redraw.
//!
//! It holds no `App` state: the settings, the game (as a plain
//! [`GameKey`]), the machine (read through [`link::Board`]) and the target
//! come in as arguments ([`Scene`], [`Target`]); what it keeps between
//! redraws (the frame and its lookup, the spill's hysteresis) is the
//! [`Surround`] the app owns one of.

use std::sync::Arc;

use romset::scopes::GameKey;

use crate::settings::GameSettings;
use crate::{bezel_frame, bezel_light, link, surround, surround_gpu};

/// Narrowest and widest views; windows beyond are letterboxed.
pub const ASPECTS: (f32, f32) = ::bezel::layout::PICTURE_ASPECTS;

/// What the session is drawn for: the player's settings and the state of the
/// app that bears on the surround, as plain values.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub values: &'a GameSettings,
    /// The game being played, when it is a session that draws the surround
    /// (`draws_surround`); None in the launcher, a preview or a same-screen link.
    pub game: Option<GameKey>,
    /// Photo mode (it has its own draw).
    pub photo: bool,
    /// The streaks and bound values stand still.
    pub paused: bool,
    /// `--shot-frames`: each draw is one game frame later.
    pub shot_frames: bool,
    /// A `--shot` or `--shot-frames` still: its frame is looked up at once.
    pub still: bool,
    /// The surface can be copied (`COPY_SRC` is offered).
    pub copy_offered: bool,
    /// The game's frames a second (the `--shot-frames` step).
    pub fps: f32,
}

/// Where the surround is drawn: a `w` x `h` window with the picture at
/// `pic` (x, y, width, height).
#[derive(Clone, Copy)]
pub struct Target {
    pub w: u32,
    pub h: u32,
    pub pic: [u32; 4],
    /// A still, which takes the picture at once.
    pub snap: bool,
    /// The screen filter's curve and corner, as the picture is drawn.
    pub tube: (f32, f32),
}

/// A sidecar's `wide = spill` with Edge glow off needs the surface copy the
/// spill reads; where the surface cannot be copied the fill is dark.
pub fn fill_for_copy(fill: bezel_frame::Fill, mode: surround::Mode, can_copy: bool) -> bezel_frame::Fill {
    if fill == bezel_frame::Fill::Spill && mode == surround::Mode::Art && !can_copy {
        bezel_frame::Fill::Dark
    } else {
        fill
    }
}

/// What the menu's Bezel rows show of the surround ([`Surround::menu_facts`]).
#[derive(Default)]
pub struct MenuFacts {
    /// The frames the Bezel row lists.
    pub files: Vec<String>,
    /// The frame in use, while it is drawn.
    pub frame_name: Option<String>,
    pub frame_loading: bool,
    pub light_hint: Option<bezel_frame::Lighting>,
    pub has_frame: bool,
    pub fill_hint: Option<bezel_frame::Fill>,
    pub has_wings: bool,
    pub shape: crate::menu::ShapeFacts,
}

/// What the app keeps of the surround between redraws.
#[derive(Default)]
pub struct Surround {
    /// The player's own frame for the game (`bezel_frame`), looked up when
    /// the game starts and again when the Bezel setting changes.
    pub frame: Option<bezel_frame::Frame>,
    /// What was last asked for: game, Frame on, the pick (none with it off).
    frame_for: Option<(String, bool, String)>,
    /// The look it was looked up in.
    frame_look: crate::look::Look,
    /// What `frame` was decoded for: game and pick. It is kept while Frame is
    /// off, so turning it back on draws it at once.
    frame_of: Option<(String, String)>,
    /// Frame was turned on and nothing is decoded for it yet: the picture
    /// and what is round it stay as with Frame off until it is.
    held: bool,
    /// A lookup of `frame_for`'s frame running on a thread (decoding a PNG
    /// or WebP takes long enough to show as a hitch).
    pub frame_load: Option<std::sync::mpsc::Receiver<Option<bezel_frame::Frame>>>,
    /// The thread that decodes frames (the latest request only).
    lookups: bezel_frame::Lookups,
    /// The frames the Bezel row lists: the game they were listed for, whether
    /// the menu was showing then, and the names (read from disk when the
    /// game changes or the menu opens, not at every draw).
    list: (Option<&'static str>, bool, Vec<String>),
    /// The surround's spec when there is no frame: one shared, not made each draw.
    no_spec: Arc<surround::Spec>,
    /// The surround takes the spill beside a wide frame (a sidecar's `wide =
    /// spill` with Edge glow off): held with a margin, so a resize across
    /// it does not flicker.
    spill_up: bool,
}

impl Surround {
    /// What is drawn round the picture: the Frame and Edge glow settings,
    /// with Edge glow Auto following the frame in use: on when its sidecar
    /// declares surround layers.
    pub fn mode(&self, values: &GameSettings) -> surround::Mode {
        if self.held {
            return surround::Mode::of(false, values.edge_glow.on(false));
        }
        values.surround_for(self.frame_layers(values))
    }

    /// The frame, unless Bezel is Off.
    pub fn frame_used(&self, values: &GameSettings) -> Option<&bezel_frame::Frame> {
        self.frame.as_ref().filter(|_| values.bezel)
    }

    /// The frame in use declares surround layers.
    fn frame_layers(&self, values: &GameSettings) -> bool {
        self.frame_used(values).is_some_and(|f| !f.sidecar.spec.layers.is_empty())
    }

    /// `mode` as far as the spill goes: Both only where a spill is
    /// really drawn (Edge glow On, or Auto with a `layer = spill` line). A
    /// frame that asks only for streaks has no spill to fill the sides with:
    /// its fill default, its backdrop and the `wide = spill` boost are those of Art.
    fn plan_mode(&self, values: &GameSettings) -> surround::Mode {
        let spill_layer = self.frame_used(values).is_some_and(|f| f.sidecar.spec.spill().is_some());
        surround::plan_mode(self.mode(values), values.edge_glow, spill_layer)
    }

    /// What the Side fill row's Auto names: the frame's `wide`, else Glow
    /// where a spill is drawn for it.
    pub fn fill_hint(&self, values: &GameSettings) -> Option<bezel_frame::Fill> {
        let f = self.frame_used(values)?;
        f.sidecar.wide.or(self.plan_mode(values).spill().then_some(bezel_frame::Fill::Spill))
    }

    /// The game the frame is drawn for, when it
    /// is: Frame not Off (so its art is drawn) and a session that draws the
    /// surround.
    pub fn art_game(&self, scene: &Scene) -> Option<GameKey> {
        if !scene.values.bezel || !self.mode(scene.values).art() {
            return None;
        }
        scene.game
    }

    /// The player's frame and how it is drawn in a `w` x `h` window, when it
    /// is: a game playing alone, Bezel not Off, the frame not hidden for
    /// this picture shape. The picture is 4:3, or with Aspect "Fit the
    /// window" the window's own shape (between `ASPECTS`).
    pub fn frame_plan(&self, scene: &Scene, w: u32, h: u32) -> Option<(&bezel_frame::Frame, bezel_frame::Plan)> {
        self.art_game(scene)?;
        let f = self.frame_used(scene.values)?;
        // Photo mode paints no frame, so its picture is not fitted into one.
        (!scene.photo).then_some(())?;
        let values = scene.values;
        let window = w as f32 / h.max(1) as f32;
        let pa = values.aspect.picture(window, ASPECTS.0, ASPECTS.1);
        let solve = values.aspect == crate::settings::Aspect::Fit;
        let mut plan = f.plan_sized(values.bezel_wide, pa, solve, (w, h), self.plan_mode(values), values.bezel_fill)?;
        // A sidecar's `wide = spill` with Edge glow off needs the surface
        // copy the spill reads; without it the fill is dark.
        plan.fill = fill_for_copy(plan.fill, self.plan_mode(values), scene.copy_offered);
        Some((f, plan))
    }

    /// What the frame in use does to the picture's shape in a `w` x `h` window, for the note
    /// under the Screen shape row: set only where what is drawn differs from the row's value.
    pub fn shape_facts(&self, scene: &Scene, w: u32, h: u32) -> crate::menu::ShapeFacts {
        use crate::menu::{ShapeFacts, ShapeNote};
        // (With no frame drawn: a window wider than 16:9 has room beside it.)
        let wide = w as f32 > h as f32 * 16.5 / 9.0;
        let Some((f, plan)) = self.frame_plan(scene, w, h) else {
            return ShapeFacts { sides: wide, ..ShapeFacts::default() };
        };
        let spans = ::bezel::follow::can_follow(&f.art);
        let sides = f.side_space(plan, w, h) >= w as f32 * 0.01;
        let mut facts = ShapeFacts { no_spans: !spans, sides, note: None };
        let values = scene.values;
        if values.aspect == crate::settings::Aspect::Four3 {
            return facts;
        }
        let window = w as f32 / h.max(1) as f32;
        let asked = values.aspect.picture(window, ASPECTS.0, ASPECTS.1);
        let solve = values.aspect == crate::settings::Aspect::Fit;
        let short = plan.aspect < asked * 0.96;
        use bezel_frame::{Fit, Wide};
        facts.note = match (values.bezel_wide, plan.fit) {
            (Wide::AsMade, Fit::Made) if short => Some(ShapeNote::AsMade),
            (Wide::Follow, Fit::Follow) if plan.capped => Some(ShapeNote::Limit(plan.aspect)),
            (Wide::Follow, Fit::Follow) if values.aspect == crate::settings::Aspect::Wide169 => {
                // The frame (the art with the picture's width added to its window) against the display.
                let win = f.art.win;
                let wh = (win.y1 - win.y0).max(1.0);
                // (A tall window may cut the frame's trim off.)
                let trim = if ::bezel::layout::is_tall(w as f32, h as f32) { f.art.trim_room() } else { 0.0 };
                let wide = f.art.size[0] as f32 - 2.0 * trim + plan.aspect * wh - (win.x1 - win.x0);
                let total = wide / f.art.size[1] as f32;
                (window < total * 0.99).then_some(ShapeNote::Smaller)
            }
            (Wide::Follow, Fit::Made) if short && !spans => Some(ShapeNote::NoSpans),
            (Wide::Follow, Fit::Made) if short && solve => Some(ShapeNote::FillIsFourThree),
            _ => None,
        };
        facts
    }

    /// The signals a frame's bindings can use (`surround::signal_names`):
    /// the player's controls and what the game's table reads of the machine
    /// (here, on this machine, so network play needs nothing sent), through
    /// the machine's board-neutral signal port.
    pub fn signals(machine: &impl link::Board, game: &GameKey) -> surround::Signals {
        surround::Signals::read(machine.signal_port(), &surround::game_table(game))
            .at_epoch(machine.loads(), machine.frames())
    }

    /// What the menu's Bezel rows show of the frame in a `w` x `h` window
    /// (`menu::View`'s fields), for either board's menu. `files_for`: the
    /// game the Bezel row lists frames for (any session's game, drawn for
    /// or not); `shown`: the menu is showing (the list is read again as it
    /// opens).
    pub fn menu_facts(&mut self, scene: &Scene, w: u32, h: u32, files_for: Option<GameKey>, shown: bool) -> MenuFacts {
        let values = scene.values;
        let files = self.files(files_for, shown);
        let drawn = self.frame_plan(scene, w, h).is_some();
        let used = self.frame_used(values);
        MenuFacts {
            files,
            // (Named only while it is drawn, not hidden for this picture shape.)
            frame_name: used.filter(|_| drawn).map(|f| f.name.clone()),
            frame_loading: self.frame_load.is_some(),
            light_hint: used.and_then(|f| f.sidecar.lighting),
            // (One being decoded counts, so the rows do not flicker.)
            has_frame: used.is_some() || (self.frame_load.is_some() && values.bezel),
            fill_hint: self.fill_hint(values),
            has_wings: used.is_some_and(|f| f.has_wings()),
            shape: self.shape_facts(scene, w, h),
        }
    }

    /// What the surround pass draws for `target` (None: nothing). `signals` reads the game's signals
    /// (`Surround::signals` on the machine, or a board model's thread's
    /// last reading of it): asked only when something is drawn.
    pub fn job(
        &mut self,
        signals: impl FnOnce(&GameKey) -> surround::Signals,
        scene: &Scene,
        target: &Target,
    ) -> Option<surround_gpu::Job> {
        let Target { w, h, pic, snap, tube } = *target;
        let values = scene.values;
        // Nothing round the picture, a session that draws none (a launcher
        // preview, a same-screen link), photo mode (it has its own draw) or a
        // picture that is nothing: no work.
        if pic[2] == 0 || pic[3] == 0 || scene.photo || self.mode(values) == surround::Mode::Off || scene.game.is_none()
        {
            return None;
        }
        let mut mode = self.mode(values);
        // Edge glow On draws the spill (rows unless the sidecar says); Auto
        // draws only the layers the frame declares.
        let mut rows = values.edge_glow == surround::Glow::On;
        let plan = self.frame_plan(scene, w, h).map(|(_, p)| p);
        // Edge glow Auto is for a frame that is drawn: with it hidden (Wide
        // picture: No frame) its layers are not.
        if values.edge_glow == surround::Glow::Auto && plan.is_none() {
            mode = surround::Mode::of(values.bezel, false);
        }
        // A frame whose sidecar says `wide = spill` has the spill beside it
        // even where no spill is drawn (Edge glow off, or a frame that asks
        // only for streaks), once the frame leaves room there (taken from
        // 4 px of room, kept down to 1: a resize across it does not flicker).
        if self.plan_mode(values) == surround::Mode::Art {
            let room = plan
                .filter(|p| p.fill == bezel_frame::Fill::Spill)
                .and_then(|p| self.frame.as_ref().map(|f| f.side_space(p, w, h)));
            let up = room.is_some_and(|r| r > if self.spill_up { 1.0 } else { 4.0 });
            // A still must not change the window's hysteresis.
            if !snap {
                self.spill_up = up;
            }
            if up {
                mode = surround::Mode::Both;
                rows = true;
            }
        }
        if mode == surround::Mode::Off {
            return None;
        }
        let used = self.frame_used(values).is_some();
        let frame = self.frame.as_mut().filter(|_| used);
        let spec = frame.as_ref().map(|f| f.sidecar.spec.clone()).unwrap_or_else(|| self.no_spec.clone());
        // The backdrop is left to the spill only when a spill is drawn.
        let spill = mode.spill() && (rows || spec.spill().is_some());
        // The frame is laid out for this window's size, whatever it is now: the pass
        // draws it from its sources, so a resize needs nothing made. A dark fill
        // beside it is the wall the screen lights.
        let (image, lamps, wall) = match (plan, frame) {
            (Some(plan), Some(f)) => {
                let draw = f.draw(plan, w, h, !spill);
                let wall = draw.as_ref().map_or(0.0, |d| d.side);
                (draw, f.lamp_rects(plan, w, h), wall)
            }
            _ => (None, Vec::new(), 0.0),
        };
        let light = self.lighting_for(scene, image.is_some(), snap);
        if !spill && image.is_none() {
            return None;
        }
        // Only now, with something to draw, are the game's signals read.
        let key = scene.game?;
        let game = key.id;
        let signals = signals(&key);
        // `--shot-frames`: each draw is one game frame later.
        let dt = scene.shot_frames.then(|| 1.0 / scene.fps);
        Some(surround_gpu::Job {
            mode,
            rows,
            pic,
            tube,
            spec,
            game,
            frame: image,
            lamps,
            signals,
            light,
            snap,
            dt,
            paused: scene.paused,
            wall,
        })
    }

    /// The level the frame is lit at: the player's pick, else
    /// the frame's suggestion, else Subtle; Off where nothing is drawn or the
    /// picture cannot be copied for the glow (`bezel_light`). `art`: a frame
    /// is drawn.
    pub fn lighting_for(&self, scene: &Scene, art: bool, snap: bool) -> bezel_frame::Lighting {
        let can_copy = snap || scene.copy_offered;
        let suggested = self.frame_used(scene.values).filter(|_| art).and_then(|f| f.sidecar.lighting);
        bezel_light::effective(scene.values.lighting, suggested, art && can_copy && !scene.photo)
    }

    /// Look the player's frame up again if the game or the Bezel settings
    /// it depends on are not what it was looked up for. True if what is
    /// drawn changed, or the layout has to be made again.
    /// `wake`: made only when a lookup is started, the way to ask the window
    /// to redraw when it is done.
    pub fn refresh_frame(&mut self, scene: &Scene, wake: impl FnOnce() -> Option<bezel_frame::Wake>) -> bool {
        let values = scene.values;
        let on = values.bezel;
        // Another look has other frames.
        let look = crate::look::chosen();
        if self.frame_look != look {
            (self.frame_look, self.frame_for, self.frame, self.frame_of) = (look, None, None, None);
        }
        // Nothing to look up again (no allocation until something changed).
        let unchanged = match (&scene.game, &self.frame_for) {
            (None, None) => true,
            (Some(k), Some((fid, was, pick))) => fid == k.id && *was == on && (!on || *pick == values.bezel_frame),
            _ => false,
        };
        if unchanged {
            return self.take_lookup();
        }
        self.frame_load = None;
        let Some(game) = scene.game else {
            (self.frame_for, self.frame, self.frame_of, self.held) = (None, None, None, false);
            return true;
        };
        let id = game.id.to_string();
        // What this game had asked for before, if it was this game.
        let before = self.frame_for.take().filter(|(fid, ..)| *fid == id);
        // Another game's frame is not drawn for this one.
        if self.frame_of.as_ref().is_some_and(|(fid, _)| *fid != id) {
            (self.frame, self.frame_of) = (None, None);
        }
        if !on {
            (self.frame_for, self.held) = (Some((id, false, String::new())), false);
            return true;
        }
        let pick = values.bezel_frame.clone();
        self.frame_for = Some((id.clone(), true, pick.clone()));
        let of = (id, pick.clone());
        // A still (`--shot`, `--shot-frames`) needs its frame at once; a
        // window decodes on a thread and draws without it until it is there.
        if scene.still {
            self.frame = bezel_frame::lookup(&bezel_frame::dir(), &game, &pick);
            (self.frame_of, self.held) = (Some(of), false);
            return true;
        }
        let kept = self.frame.is_some() && self.frame_of.as_ref() == Some(&of);
        // Asked to redraw when the lookup (the frame's decoding) is done. One
        // thread decodes, the latest request only. A kept frame is read again
        // too, in case its file has changed since.
        let wake = wake();
        let Ok(rx) = self.lookups.ask(&game, &pick, wake) else {
            self.held = false;
            if !kept {
                (self.frame, self.frame_of) = (None, None);
            }
            return true;
        };
        self.frame_load = Some(rx);
        match before {
            _ if kept => self.held = false,
            // Turned on: as with it off until the frame is there.
            Some((_, false, _)) => self.held = true,
            // A new pick: the old frame stays until the new one is decoded.
            Some(_) => return false,
            None => (self.frame, self.frame_of, self.held) = (None, None, false),
        }
        true
    }

    /// A lookup that has finished: the frame, for the next draw.
    fn take_lookup(&mut self) -> bool {
        use std::sync::mpsc::TryRecvError;
        let Some(done) = self.frame_load.as_ref().map(|rx| rx.try_recv()) else { return false };
        let frame = match done {
            Err(TryRecvError::Empty) => return false,
            Ok(frame) => frame,
            // The lookup failed: its pick has no frame (not the earlier pick's).
            Err(TryRecvError::Disconnected) => None,
        };
        let of = self.frame_for.as_ref().map(|(id, _, pick)| (id.clone(), pick.clone()));
        // A kept frame read again and found as it was: it stays, so nothing
        // is uploaded or laid out again.
        let as_kept = self.frame_of == of && self.frame.as_ref().zip(frame.as_ref()).is_some_and(|(a, b)| a.same_as(b));
        let changed = !as_kept && (frame.is_some() || self.frame.is_some() || self.held);
        (self.frame_load, self.frame_of, self.held) = (None, of, false);
        if !as_kept {
            self.frame = frame;
        }
        changed
    }

    /// The names the Bezel row lists for `game`: the frames that apply (with no game, those
    /// that fit any).
    pub fn files(&mut self, game: Option<GameKey>, shown: bool) -> Vec<String> {
        let id = game.map(|g| g.id);
        if self.list.0 != id || (shown && !self.list.1) {
            let names = game
                .map_or_else(|| bezel_frame::any_game().collect(), |g| bezel_frame::listed(&bezel_frame::dir(), &g));
            self.list = (id, shown, names);
        }
        self.list.1 = shown;
        self.list.2.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(values: &GameSettings, still: bool) -> Scene<'_> {
        Scene {
            values,
            game: Some(GameKey::of(romset::games::playable("srallyc").expect("a game"))),
            photo: false,
            paused: true,
            shot_frames: false,
            still,
            copy_offered: true,
            fps: 57.5,
        }
    }

    /// Redraws until the lookup is done.
    fn wait(s: &mut Surround, values: &GameSettings) {
        for _ in 0..2000 {
            s.refresh_frame(&scene(values, false), || None);
            if s.frame_load.is_none() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the lookup never finished");
    }

    #[test]
    fn frame_turned_on_stays_as_off_until_decoded_and_is_then_kept() {
        // A built-in pick: the player's bezels folder is not read.
        let mut on = GameSettings { bezel: true, ..GameSettings::default() };
        on.bezel_frame = format!("{}kind-driving", bezel_frame::BUILT_IN);
        let off = GameSettings { bezel: false, ..on.clone() };
        let mut s = Surround::default();
        assert!(s.refresh_frame(&scene(&off, false), || None));
        assert!(!s.mode(&off).art());
        // On: no art and no frame layout while it decodes.
        assert!(s.refresh_frame(&scene(&on, false), || None));
        if s.frame_load.is_some() && s.frame.is_none() {
            assert!(s.art_game(&scene(&on, false)).is_none());
            assert_eq!(s.mode(&on), s.mode(&off));
        }
        wait(&mut s, &on);
        assert!(s.frame.is_some() && s.art_game(&scene(&on, false)).is_some());
        // Off keeps it decoded; on again draws it at once, and reading it
        // again leaves it as it is.
        let id = s.frame.as_ref().map(|f| f.upload_id());
        s.refresh_frame(&scene(&off, false), || None);
        assert!(s.frame.is_some() && s.art_game(&scene(&off, false)).is_none());
        s.refresh_frame(&scene(&on, false), || None);
        assert!(s.frame.is_some() && s.art_game(&scene(&on, false)).is_some());
        wait(&mut s, &on);
        assert_eq!(s.frame.as_ref().map(|f| f.upload_id()), id);
        // Leaving the game drops it.
        let none = Scene { game: None, ..scene(&on, false) };
        assert!(s.refresh_frame(&none, || None));
        assert!(s.frame.is_none());
    }
}
