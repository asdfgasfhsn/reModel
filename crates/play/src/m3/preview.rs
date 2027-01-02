//! The launcher's live attract mode preview of a Model 3 set: the board's
//! part of a preview job (`crate::preview`, which runs both boards' jobs
//! by one set of rules) and of the session that plays it.
//!
//! As a Model 2 game's: the attract state is made the first time, headless
//! from power-on to the set's `attract_frame` (with its sound boards), from
//! a new cabinet that is the preview's own and is never written (a linked
//! racer's set to stand alone in memory, `super::new_cabinet`), and kept as
//! the set's `preview.save` (a save state of F5's format); later visits
//! load it. The machine is built and the state loaded off the main thread;
//! the main thread starts the session (`Session::start` with `Args::preview`)
//! and draws its pictures into the launcher's preview ([`Session::preview_draw`]).
//!
//! Where it differs from a Model 2 preview, and why: the board model runs
//! on its own thread, as it does in play (a Model 3 frame takes several
//! milliseconds of the board model's; on the main thread, as a Model 2
//! preview runs, they would stall the launcher's frames), so the launcher
//! takes the newest picture at each redraw rather than running frames.

use super::{boards, controls, new_cabinet, rom, Args, Boards, Machine, Prepared, Session};
use crate::settings::GameSettings;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The set's chips, and its attract state read from `path`, else made
/// (and kept there): the state, and whether it was made.
pub(crate) fn prepare(
    args: &Args,
    path: &Path,
    attract: u64,
    cancel: &AtomicBool,
    frames: &AtomicU64,
) -> Result<(rom::Roms, Vec<u8>, bool), String> {
    let (set, roms) = super::chips(args)?;
    if let Ok(state) = std::fs::read(path) {
        return Ok((roms, state, false));
    }
    let state = make_state(args, &set, &roms, attract, cancel, frames)?;
    // Written whole (`saves::write_whole`): a half-written cache never loads.
    if let Err(e) =
        path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| crate::saves::write_whole(path, &state))
    {
        eprintln!("preview: can't keep {}: {e}", path.display());
    }
    Ok((roms, state, true))
}

/// Run the set from power-on, a new cabinet, to its attract frame, with
/// its sound boards (on a thread of their own, as in play), and save it as
/// F5 does (`model3::save`).
fn make_state(
    args: &Args,
    set: &rom::Set,
    roms: &rom::Roms,
    attract: u64,
    cancel: &AtomicBool,
    frames: &AtomicU64,
) -> Result<Vec<u8>, String> {
    let name = args.names[0].as_str();
    let mut m = Machine::new(roms.clone());
    m.set_jit(args.jit, true)?;
    if let Some(kept) = new_cabinet(name, &|| Ok(roms.clone()), args.jit, None)? {
        m.bus.remember(&kept, name).map_err(|e| format!("the new cabinet: {e}"))?;
    }
    controls::at_rest(&mut m.bus.inputs, &controls::of(name));
    // As the board model's thread runs it in play (`emulate`).
    m.bus.pci13.latch = true;
    m.bus.serial.log = Some(Vec::new());
    let sound = match args.sound {
        true => Some(boards(set, (0.0, 0.0))?),
        false => None,
    };
    let (link, sent) = mpsc::channel::<Vec<u8>>();
    let sound = sound
        .map(|b| {
            std::thread::Builder::new().name("m3 preview sound".into()).spawn(move || {
                let mut b = Boards::new(b, (0.0, 0.0));
                let mut pcm = Vec::new();
                while let Ok(bytes) = sent.recv() {
                    pcm.clear();
                    crate::sound::Board::feed(&mut b, bytes, &mut pcm);
                }
                crate::sound::Board::save(&b)
            })
        })
        .transpose()
        .map_err(|e| e.to_string())?;
    while m.frames < attract {
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        m.run_frame().map_err(|e| format!("stopped at frame {}: {e:?}", m.frames))?;
        let bytes = m.bus.serial.log.as_mut().map(std::mem::take).unwrap_or_default();
        if sound.is_some() {
            let _ = link.send(bytes.iter().map(|s| s.1).collect());
        }
        frames.store(m.frames, Ordering::Relaxed);
    }
    drop(link);
    let sound = sound.map(|t| t.join().map_err(|_| "the sound boards stopped".to_string())).transpose()?;
    let id = model3::save::Identity::of(name, &m);
    Ok(model3::save::encode(&id, &m.save_state(), sound.as_deref(), &[]))
}

/// The preview's session made ready (`super::prepare_with`, from the chips
/// read already) and put at the attract state: the machine and its sound
/// boards. Its time building the machine and loading the state.
pub(crate) fn build(args: Args, roms: rom::Roms, state: &[u8]) -> Result<(Prepared, Duration, Duration), String> {
    let t = Instant::now();
    let mut p = super::prepare_with(args, Some(roms))?;
    // The JIT's hot-block list is read for speed, never kept (it is the
    // player's sessions'); the sound starts silent, and the launcher fades
    // it in (`Session::preview_mix`).
    p.jit_list = None;
    p.mix = (-120.0, -120.0);
    let built = t.elapsed();
    let name = p.args.names[0].clone();
    let id = model3::save::Identity::of(&name, &p.game.machine);
    let saved = model3::save::decode(state, &id)?;
    p.game.machine.load_state(&saved.machine)?;
    if let (Some(b), Some(part)) = (p.sound.take(), saved.sound) {
        let mut boards = Boards::new(b, p.mix);
        // (A state whose sound part will not load leaves the boards silent from
        // power-on: the picture is still the preview.)
        if let Err(e) = crate::sound::Board::load(&mut boards, &part) {
            eprintln!("preview       {name}: the sound boards' state: {e}");
        }
        p.sound = Some(boards.boards);
    }
    Ok((p, built, t.elapsed() - built))
}

/// How [`Session::preview_draw`] draws the launcher's preview.
#[derive(Clone, Copy)]
pub enum PreviewAs<'a> {
    /// At the board's own lines with no styles or screen filter, as a Model
    /// 2 preview draws (`preview_quality`).
    Plain,
    /// As the screen would show it with these settings (a game's settings
    /// stand beside it), its bezel surround included, as the window draws
    /// it in play (`redraw`) and as a Model 2 preview there is drawn
    /// (`draw_launcher_at`).
    Presented(&'a GameSettings),
    /// Settings' picture of the set (the launcher's Settings over the
    /// preview, `Play::draw_sample`): as the window would place it with
    /// these settings, the picture alone with no surround round it, as a
    /// Model 2 game's is drawn for it (`draw::Live`); or (true) the style's
    /// close-up (`super::paint_closeup`, the target `crate::CLOSEUP` in size).
    Sample(&'a GameSettings, bool),
}

impl Session {
    /// The launcher's preview: the newest picture the board model has made
    /// drawn into `target` (`w` by `h`, the launcher's preview texture or
    /// Settings' picture, in the surface's format), as large as fits at
    /// the board's 4:3 or as the window would place it, black around it
    /// ([`Session::preview_place`]), as `how` says. Drawn when there is a
    /// new picture or `again` asks; whether it was.
    pub fn preview_draw(&mut self, target: &wgpu::Texture, (w, h): (u32, u32), how: PreviewAs, again: bool) -> bool {
        let taken = self.shared.frame.lock().unwrap().take(None);
        let Some(g) = self.gpu.as_mut() else { return false };
        match taken {
            Some(mut frame) => {
                if let Some(sheets) = frame.sheets.take() {
                    g.renderer.send_sheets_sent(&sheets);
                    super::keep_sheets(&mut self.sheets, sheets);
                }
                self.frame = Some(frame.after(self.frame.take()));
                g.drawn = None;
            }
            None if !again => return false,
            None => g.drawn = None,
        }
        if self.frame.is_none() {
            return false;
        }
        let values = match how {
            PreviewAs::Plain => None,
            PreviewAs::Presented(v) | PreviewAs::Sample(v, _) => Some(v),
        };
        let plain = GameSettings { aa: 1, bloom: 0, look: false, ..Default::default() };
        self.values = values.cloned().unwrap_or(plain);
        self.sync_styles();
        let (look, scale) = match values {
            Some(v) => (self.look(), super::scale_of(v.render)),
            None => (super::picture::Look { filter: gpu::ScreenFilter::OFF, ..self.look() }, Some(1)),
        };
        // Beside its settings, as the window in play: the player's frame,
        // if one is drawn, places the picture and says how wide it is, else
        // the Aspect setting does. (Plain, the board's own 4:3.)
        let presented = values.is_some();
        self.refresh_surround();
        let framed = self.framed(w, h).filter(|_| presented);
        let aspect = framed.map_or_else(|| self.aspect()(w as f32 / h.max(1) as f32), |f| f.0);
        self.shared.more.store(if presented { super::more_for(aspect) } else { 0 }, Ordering::Relaxed);
        let (Some(g), Some(frame)) = (self.gpu.as_mut(), self.frame.as_ref()) else { return false };
        let close = match how {
            PreviewAs::Sample(v, true) => Some(v.preset != crate::settings::Preset::Original),
            _ => None,
        };
        g.place = framed.map(|f| f.1).filter(|_| close.is_none());
        let view = target.create_view(&Default::default());
        match close {
            Some(compare) => super::paint_closeup(g, Some(frame), scale, &view, look, compare),
            None => super::paint_picture(g, Some(frame), scale, (w, h), &view, look, true),
        }
        // The bezel surround round it (`super::surround`), as in play.
        let pic = g.place.unwrap_or_else(|| super::shown(w, h, frame.list.width, frame.list.more));
        let pic = [pic.0 as u32, pic.1 as u32, pic.2 as u32, pic.3 as u32];
        let job = if matches!(how, PreviewAs::Presented(_)) { self.surround_job(w, h, pic, false) } else { None };
        let Some(g) = self.gpu.as_mut() else { return true };
        match &job {
            Some(j) => g.surround.draw(&g.device, &g.queue, target, j),
            None => g.surround.idle(),
        }
        true
    }

    /// Where [`Session::preview_draw`] puts the picture in a `w` by `h`
    /// target: left, top, width and height as shares of it; None before
    /// the first picture.
    pub fn preview_place(&self, (w, h): (u32, u32)) -> Option<[f32; 4]> {
        let list = &self.frame.as_ref()?.list;
        let place = self.gpu.as_ref().and_then(|g| g.place);
        let (left, top, pw, ph) = super::place_in(place, true, (w, h), list.width, list.more);
        let (w, h) = (w as f32, h as f32);
        Some([left / w, top / h, pw / w, ph / h])
    }

    /// The machine's frame now: the board model's last, the state's (the
    /// attract frame) before its first.
    pub fn preview_frame(&self) -> u64 {
        self.shared.frames.load(Ordering::Relaxed)
    }

    /// Hold the board model once the machine is at frame `at`, silent, as
    /// paused (None: no longer): Settings' picture of the set, as a Model 2
    /// preview stops running beside it (`runs_beside`).
    pub fn preview_hold_at(&self, at: Option<u64>) {
        self.shared.hold_at.store(at.unwrap_or(0), Ordering::Relaxed);
        self.shared.ticked.notify_all();
    }

    /// The preview's sound levels (dB: effects, music), as the launcher
    /// fades it in and out.
    pub fn preview_mix(&self, sfx: f32, music: f32) {
        if let Some(s) = &self.sound {
            s.set_mix(sfx, music);
        }
    }

    /// Hold the board model (the launcher resting, its menu open over the
    /// preview), or let it go on: as a Model 2 preview pauses.
    pub fn preview_pause(&self, paused: bool) {
        self.shared.paused.store(paused, Ordering::Relaxed);
        if !paused {
            self.shared.ticked.notify_all();
        }
    }

    /// Why the board model stopped, if it has (the preview then failed).
    pub fn stopped(&self) -> Option<String> {
        self.shared.stopped.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|s| s.why().to_string())
    }

    /// End the launcher's preview without holding up the launcher's
    /// frames: its threads told to stop and joined on a thread of their own
    /// (the board model drops its machine there), its audio stream closed
    /// here (the thread that opened it), its GPU resources dropped with it.
    /// Nothing is kept: no still, report, cabinet or resume state, as a
    /// Model 2 preview, dropped, leaves nothing behind (`Session::close`
    /// keeps a game's and waits for its threads).
    pub fn end_preview(mut self) {
        self.stop();
        let threads = std::mem::take(&mut self.threads);
        let joined = std::thread::Builder::new()
            .name("m3 preview end".into())
            .spawn(move || threads.into_iter().for_each(|t| drop(t.join())));
        // (Unjoined, they end all the same.)
        drop(joined);
    }
}
