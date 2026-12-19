//! Network link play in the player (docs/play.md, "Network link play"): this
//! window runs one cabinet of a linked game, the others run on other
//! machines, and the link board's blocks travel over UDP in lockstep
//! (`remodel-linknet`). The launcher's panel sets the session up; this is
//! the running side: the frame boundary that may have to wait, and the
//! status line.

use crate::netverdict::{self, DelayRec, Holds, Machine, Panel, Smooth, SpeedMeter};
use linknet::{Config, NetLink, Notice, Params, Step};
use model2::link::LinkHub;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The share of frame boundaries that had to wait for another machine over
/// the last `SPAN` seconds, for the status line: sampled now and then from
/// the session's running counts.
#[derive(Default)]
pub struct StallWindow {
    /// (seconds since the session began, boundaries passed, of them held).
    samples: VecDeque<(f64, u64, u64)>,
}

impl StallWindow {
    /// Seconds the share covers.
    pub const SPAN: f64 = 10.0;
    /// Samples are kept this far apart (seconds).
    const EVERY: f64 = 0.25;
    /// The least the window must hold before it says anything: boundaries.
    const MIN: u64 = 60;

    /// The counts at `at` seconds.
    pub fn sample(&mut self, at: f64, boundaries: u64, stalls: u64) {
        if self.samples.back().is_some_and(|b| at - b.0 < Self::EVERY) {
            return;
        }
        self.samples.push_back((at, boundaries, stalls));
        // Keep one sample from before the span, to measure it from.
        while self.samples.len() > 1 && at - self.samples[1].0 >= Self::SPAN {
            self.samples.pop_front();
        }
    }

    /// The fraction of boundaries held over the window, once there are enough.
    pub fn share(&self) -> Option<f64> {
        let (old, new) = (self.samples.front()?, self.samples.back()?);
        let boundaries = new.1.saturating_sub(old.1);
        (boundaries >= Self::MIN).then(|| new.2.saturating_sub(old.2) as f64 / boundaries as f64)
    }
}

/// A session dropped without leaving (a failed start after the machine joined, a game replaced)
/// still tells the others, so they do not wait out the silence.
impl Drop for NetPlay {
    fn drop(&mut self) {
        self.link.sess.bye("left");
    }
}

/// The running session of this window's machine.
pub struct NetPlay {
    pub link: NetLink,
    /// This machine's node (0 is the master's), the nodes in all, and D.
    pub node: usize,
    pub nodes: usize,
    pub delay: usize,
    pub names: Vec<String>,
    /// Why the session ended, once it has.
    pub ended: Option<String>,
    /// The longest hold that ended since `take_longest_hold` last said: holds that clear
    /// between two redraws are never seen by `held_for`. (The hold timer is the link's.)
    longest_ended: Duration,
    began: Instant,
    window: StallWindow,
    /// A steady wait at the boundaries (this machine early), and the shift of its
    /// schedule it asks for (`pacing::Slip`).
    slip: crate::pacing::Slip,
    slip_to: Option<Duration>,
    /// How the holds went, kept in every network game (`net.txt`, the panel's strip).
    pub holds: Holds,
    /// The delay changes the session has seen, with what this machine knew of why (the last 16).
    pub delays: Vec<DelayRec>,
    speed: SpeedMeter,
    /// How far ahead of the slowest machine each host is, smoothed, by host.
    leads: Vec<Smooth>,
    /// This machine's emulation ms per frame, smoothed.
    pub emulate: Smooth,
    /// The panel as of the last [`NetPlay::tick`], and the verdict it was last logged with.
    pub panel: Option<std::sync::Arc<Panel>>,
    /// When the panel was last made (it is made about ten times a second), and the clock of
    /// the last time the averages were fed.
    panel_at: Option<Instant>,
    last_at: Option<f64>,
    emu_at: Option<f64>,
    /// When the last redraws were (seconds on the clock `tick` is given), for `redraw_rate`.
    redraw_at: std::collections::VecDeque<f64>,
    /// (seconds, time held in all, holds in all) as of the last redraws, for `hold_time`.
    hold_at: std::collections::VecDeque<(f64, f64, u64)>,
    /// The start-up is over: the windows were started again.
    warmed: bool,
    /// This machine has been paused since the last panel (its windows start again after it).
    rested: bool,
    pending_delay: Vec<String>,
    /// The last change of the shadow rule logged (ms into the session).
    late_seen: Option<u64>,
    /// The verdict on show, and the one that differs from it and since when: a verdict changes
    /// only once the new one has held for `SETTLE`, so a start-up or a passing hold does not flicker.
    shown: Option<netverdict::Verdict>,
    cand: Option<((netverdict::Kind, Option<netverdict::Who>), Instant)>,
    logged: Option<(netverdict::Kind, Option<netverdict::Who>)>,
    /// The hosts that have left (the others carry on without them).
    pub gone: Vec<usize>,
    /// Notices (a player left, a connection lost) not yet shown as toasts.
    toasts: Vec<String>,
}

impl NetPlay {
    /// How long a changed verdict must hold before it is shown.
    const SETTLE: Duration = Duration::from_secs(2);
    /// The panel is made this often.
    const PANEL_EVERY: Duration = Duration::from_millis(100);

    /// `REMODEL_TEST_NO_SLIP` (test only): a steady wait is left as it is.
    fn slip_off() -> bool {
        static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *OFF.get_or_init(|| std::env::var_os("REMODEL_TEST_NO_SLIP").is_some())
    }

    /// A text for the logs with the other players' names written P1 to P8.
    pub fn anon(&self, s: &str) -> String {
        netverdict::anonymised(s, &self.names, self.link.sess.me)
    }

    /// The session-start line for the logs (see [`start_line`]).
    pub fn start_line(&self, title: &str) -> String {
        let line = start_line(title, self.node, self.nodes, self.delay, &self.names, self.link.sess.me);
        match faults_line() {
            Some(f) => format!("{line}\n{f}"),
            None => line,
        }
    }

    /// An emulation time of a redraw, `ms` a frame, at `at` seconds.
    pub fn feed_emulate(&mut self, ms: f64, at: f64) {
        let dt = at - self.emu_at.replace(at).unwrap_or(at);
        self.emulate.feed(ms, dt);
    }

    pub fn new(mut sess: linknet::Session, params: &Params, play: &romset::LinkPlay) -> NetPlay {
        sess.begin();
        let node = params.hosts[sess.me].nodes[0] as usize;
        let sess_names = sess.names().to_vec();
        let n_names = sess_names.len();
        let hub = LinkHub::for_game(params.nodes(), params.delay as usize, play);
        let began = sess.now();
        NetPlay {
            link: NetLink::new(hub, sess),
            node,
            nodes: params.nodes(),
            delay: params.delay as usize,
            names: sess_names,
            ended: None,
            longest_ended: Duration::ZERO,
            began,
            window: StallWindow::default(),
            slip: Default::default(),
            slip_to: None,
            holds: Holds::default(),
            delays: Vec::new(),
            speed: SpeedMeter::default(),
            leads: vec![Smooth::default(); n_names],
            emulate: Smooth::default(),
            panel: None,
            panel_at: None,
            last_at: None,
            emu_at: None,
            redraw_at: Default::default(),
            hold_at: Default::default(),
            warmed: false,
            rested: false,
            pending_delay: Vec::new(),
            late_seen: None,
            shown: None,
            cand: None,
            logged: None,
            gone: Vec::new(),
            toasts: Vec::new(),
        }
    }

    /// The machine has run frame `frame - 1`: pass the boundary if the others'
    /// records are in. Returns true when it was passed (the next frame may
    /// run), false if the frame is held or the session ended.
    pub fn boundary(&mut self, m: &mut model2::Machine) -> bool {
        let buses: &mut [&mut model2::bus::Model2Bus] = &mut [&mut m.bus];
        self.boundary_of(m.frames, buses)
    }

    /// The same for any machines (the simulator's: `linknet::sim`), at boundary `frame`.
    pub fn boundary_of<M: linknet::Machines + ?Sized>(&mut self, frame: u64, m: &mut M) -> bool {
        let r = self.boundary_inner(frame, m);
        self.collect_notices();
        r
    }

    /// The time on the session's clock.
    fn now(&self) -> Instant {
        self.link.sess.now()
    }

    /// The notices since the last call, for the menu's toasts.
    pub fn take_toasts(&mut self) -> Vec<String> {
        std::mem::take(&mut self.toasts)
    }

    /// While the machine is paused (a menu over the game): keep the session alive.
    pub fn keepalive(&mut self) {
        // (A wait that spans a pause is not a hold, nor a steady offset: the link's hold timer
        // starts again after it.)
        self.link.keepalive();
        self.rested = true;
        self.after_pump();
    }

    /// Between boundaries: pump the session (records, acknowledgements and pings on time).
    pub fn pump(&mut self) {
        self.link.pump();
        self.after_pump();
    }

    fn after_pump(&mut self) {
        self.collect_notices();
        if let Some(e) = self.link.sess.end.clone() {
            self.ended.get_or_insert(e.to_string());
        }
    }

    /// A player who left does not end the game: the status line says so for a few seconds.
    fn collect_notices(&mut self) {
        for n in self.link.take_notices() {
            match n {
                Notice::Left { host, name, lost } => {
                    if !self.gone.contains(&host) {
                        self.gone.push(host);
                    }
                    let alone = self.link.sess.alone();
                    let what = match (lost, alone) {
                        (false, false) => format!("{name} left - racing on"),
                        (false, true) => format!("{name} left - racing on alone"),
                        (true, false) => format!("{name}'s connection was lost - racing on"),
                        (true, true) => format!("{name}'s connection was lost - racing on alone"),
                    };
                    println!("net link play: {}", self.anon(&what));
                    self.toasts.push(what);
                }
                Notice::DelayChange { from, old, d, announced_at } => {
                    let why = self.delay_reason(old, d);
                    if self.delays.len() >= 16 {
                        self.delays.remove(0);
                    }
                    self.pending_delay.push(format!(
                        "delay         {old} -> {d} from frame {from} ({}): {}",
                        if self.link.sess.adaptive.is_some() { "auto" } else { "fixed" },
                        self.anon(&why)
                    ));
                    self.delays.push(DelayRec { from, old, new: d, why });
                    println!("net link play: delay {old} -> {d} frames from frame {from} (announced with frame {announced_at})");
                }
                Notice::Dropped { name, frame, .. } => {
                    println!(
                        "net link play: {} dropped at frame {frame} (agreed by the players left)",
                        self.anon(&name)
                    );
                }
            }
        }
    }

    fn boundary_inner<M: linknet::Machines + ?Sized>(&mut self, frame: u64, m: &mut M) -> bool {
        match self.link.step(frame, m) {
            Step::Done(log) => {
                for l in log {
                    println!("link          frame {frame}: {l}");
                }
                self.delay = self.link.delay();
                let now = self.now();
                let waited = self.link.last_wait;
                self.longest_ended = self.longest_ended.max(waited.unwrap_or_default());
                self.holds
                    .note(frame, waited.filter(|w| *w >= linknet::driver::HELD_MIN).map(|w| w.as_secs_f64() * 1000.0));
                let peer_holds = self.link.sess.peer_held_pct() > 0;
                if let Some(d) = self.slip.note(waited.unwrap_or_default(), model2::pacing::FPS, peer_holds) {
                    self.slip_to = Some(d);
                }
                let st = &self.link.stalls;
                self.window.sample((now - self.began).as_secs_f64(), st.boundaries, st.stalls);
                true
            }
            Step::Stalled => false,
            Step::End(e) => {
                self.ended = Some(e.to_string());
                false
            }
        }
    }

    /// The share of the last seconds spent in holds (percent) and the mean hold (ms, if there were any).
    fn hold_time(&self) -> Option<(f64, Option<f64>)> {
        let (a, b) = (self.hold_at.front()?, self.hold_at.back()?);
        (b.0 - a.0 >= netverdict::SpeedMeter::MIN).then(|| {
            let held = b.1 - a.1;
            let n = b.2.saturating_sub(a.2);
            (held / (b.0 - a.0) * 100.0, (n > 0).then(|| held / n as f64 * 1000.0))
        })
    }

    /// Redraws a second over the last few seconds, once at least two have been seen.
    pub fn redraw_rate(&self) -> Option<f64> {
        let (a, b) = (self.redraw_at.front()?, self.redraw_at.back()?);
        (b - a >= netverdict::SpeedMeter::MIN).then(|| (self.redraw_at.len() - 1) as f64 / (b - a))
    }

    /// The shift of the frame schedule (later) the waits ask for, once.
    pub fn take_slip(&mut self) -> Option<Duration> {
        let d = self.slip_to.take();
        d.filter(|_| !Self::slip_off())
    }

    /// Everything the schedule has been moved later so far.
    pub fn slipped_total(&self) -> Duration {
        self.slip.total
    }

    /// How long the boundary now held has been waiting, if it is.
    pub fn held_for(&self) -> Option<Duration> {
        self.link.held_for()
    }

    /// The longest hold that ended since this was last called (zero: none).
    pub fn take_longest_hold(&mut self) -> Duration {
        std::mem::take(&mut self.longest_ended)
    }

    /// What the session cost in waiting, for the log when it ends.
    pub fn summary(&self) -> String {
        let st = &self.link.stalls;
        format!(
            "net link play held {} of {} frame boundaries ({:.1}%), {:.0} ms in all, longest {:.0} ms",
            st.stalls,
            st.boundaries,
            st.stalls as f64 * 100.0 / st.boundaries.max(1) as f64,
            st.stall_time.as_secs_f64() * 1000.0,
            st.longest.as_secs_f64() * 1000.0
        )
    }

    /// What this machine knew when D changed, in words: who was held, or the calm that lowered it.
    fn delay_reason(&self, old: usize, new: usize) -> String {
        let sess = &self.link.sess;
        let mine = sess.held_pct;
        let worst = sess.peer_views().into_iter().max_by_key(|p| p.held_pct);
        let ask = sess.one_way_p95().map(linknet::adapt::delay_for_p95);
        let asks = ask.map_or(String::new(), |a| format!("; pings ask for {a}"));
        if new < old {
            return format!("calm for a while, held {mine}% of 4 s{asks}");
        }
        match worst {
            Some(w) if w.held_pct > mine => format!("{} held {}% of 4 s{asks}", sess.name_of(w.host), w.held_pct),
            _ if mine > 0 => format!("this machine held {mine}% of 4 s{asks}"),
            _ => format!("raised{asks}"),
        }
    }

    /// This machine's lead over the slowest, smoothed.
    pub fn lead_of_me(&self) -> f64 {
        self.leads.get(self.link.sess.me).and_then(|s| s.get()).unwrap_or(0.0)
    }

    /// Seconds since the session began.
    pub fn secs(&self) -> f64 {
        (self.now() - self.began).as_secs_f64()
    }

    /// The `delay` lines not yet logged.
    pub fn take_delay_lines(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pending_delay)
    }

    /// This machine's schedule offset against each other one still in, ms (positive: this one
    /// ahead), where measured.
    pub fn offsets(&self) -> Vec<(usize, f64)> {
        let l = &self.link.sess.lateness;
        self.live_hosts().into_iter().filter_map(|h| Some((h, l.offset_ms(h)?))).collect()
    }

    fn late_hists(&self) -> Vec<(usize, linknet::late::Hist)> {
        let l = &self.link.sess.lateness;
        self.live_hosts().into_iter().map(|h| (h, l.hist[h].clone())).collect()
    }

    /// The perf-log's line a second of the lateness rule in shadow.
    pub fn late_line(&self, stamp: &str) -> String {
        netverdict::late_line(stamp, self.link.delay(), &self.link.shadow, &self.offsets())
    }

    /// The shadow rule's changes since the last call, as log lines.
    pub fn take_late_lines(&mut self) -> Vec<String> {
        let sh = &self.link.shadow;
        let new: Vec<(u64, usize)> =
            sh.changes.iter().copied().filter(|c| self.late_seen.is_none_or(|s| c.0 > s)).collect();
        let mut out = Vec::new();
        for (ms, d) in new {
            self.late_seen = Some(ms);
            out.push(format!(
                "late rule     shadow D -> {d} at {:.1} s (D in force {}, target {})",
                ms as f64 / 1000.0,
                self.link.delay(),
                sh.target.map_or("-".into(), |t| t.to_string())
            ));
        }
        out
    }

    /// A `netpeer` line for each other machine (players as P-numbers).
    pub fn peer_lines(&self) -> Vec<String> {
        let sess = &self.link.sess;
        sess.peer_views()
            .iter()
            .map(|v| {
                format!(
                    "netpeer       P{} {} held {}% lead {:+.1} rtt {} p95 {}",
                    v.host + 1,
                    if v.host == 0 { "host" } else { "joiner" },
                    v.held_pct,
                    self.leads.get(v.host).and_then(|s| s.get()).unwrap_or(0.0),
                    v.rtt_ms.map_or("-".to_string(), |r| format!("{r:.1}")),
                    v.one_way_p95.map_or("-".to_string(), |r| format!("{:.1}", r * 2.0)),
                )
            })
            .collect()
    }

    /// The share of boundaries held over the last ten seconds, once there are enough.
    pub fn held_share(&self) -> Option<f64> {
        self.window.share()
    }

    /// The hosts still in the session besides this one, by host index.
    fn live_hosts(&self) -> Vec<usize> {
        (0..self.names.len()).filter(|h| *h != self.link.sess.me && !self.gone.contains(h)).collect()
    }

    /// Make the panel for this redraw: the speed from the frames made (`at` seconds on any
    /// steady clock), the leads, and the verdict. `display_hz` is the display this machine
    /// follows, if it does.
    pub fn tick(&mut self, at: f64, frames: u64, display_hz: Option<f64>) {
        let st = &self.link.stalls;
        self.hold_at.push_back((at, st.stall_time.as_secs_f64(), st.stalls));
        while self.hold_at.len() > 1 && at - self.hold_at[1].0 >= netverdict::SpeedMeter::SPAN {
            self.hold_at.pop_front();
        }
        self.redraw_at.push_back(at);
        while self.redraw_at.len() > 1 && at - self.redraw_at[1] >= netverdict::SpeedMeter::SPAN {
            self.redraw_at.pop_front();
        }
        let now = self.now();
        if self.panel_at.is_some_and(|t| now - t < Self::PANEL_EVERY) {
            return;
        }
        self.panel_at = Some(now);
        let dt = at - self.last_at.replace(at).unwrap_or(at);
        let fps = model2::pacing::FPS;
        // The first ten seconds are a start, not a verdict. When
        // they end the windows start again, so none of them holds the start.
        let warm = netverdict::warming(self.link.stalls.boundaries);
        // A pause, this machine's or another's, is not slowness nor a hold: the windows start
        // again after it, as after the start, and the verdict on show stays meanwhile.
        let resting = std::mem::take(&mut self.rested) || self.link.sess.peer_paused();
        if (!warm && !self.warmed) || resting {
            self.warmed |= !warm;
            self.window = StallWindow::default();
            self.speed = SpeedMeter::default();
            self.leads.iter_mut().for_each(|s| *s = Smooth::default());
            self.hold_at.clear();
            self.cand = None;
        }
        self.speed.sample(at, frames);
        let speed = self.speed.percent(fps);
        let sess = &self.link.sess;
        let views = sess.peer_views();
        // Each peer's newest frame is as old as its packet: half a round trip.
        let theirs: Vec<(u64, f64)> =
            views.iter().map(|v| (v.latest, v.rtt_ms.map_or(0.0, |r| r as f64 / 2000.0 * fps))).collect();
        let leads = netverdict::leads(sess.latest(), &theirs);
        let me = sess.me;
        let my_lead = self.leads.get_mut(me).map_or(0.0, |s| s.feed(leads[0], dt));
        let mut peers = Vec::new();
        for (v, l) in views.iter().zip(leads.iter().skip(1)) {
            let lead = self.leads.get_mut(v.host).map_or(*l, |s| s.feed(*l, dt));
            peers.push(Machine {
                host: v.host,
                name: sess.name_of(v.host),
                held_pct: v.held_pct as f64,
                lead,
                rtt_ms: v.rtt_ms.map(|r| r as f64),
            });
        }
        let held = self.window.share().map_or(0.0, |s| s * 100.0);
        let asks = sess.one_way_p95().map(linknet::adapt::delay_for_p95);
        let rtt = sess.worst_rtt().map(|r| r as f64);
        let raw = netverdict::decide(&netverdict::Input {
            speed,
            emulate_ms: self.emulate.get(),
            held_pct: held,
            lead: my_lead,
            delay: self.delay,
            asks,
            rtt_ms: rtt,
            peers: &peers,
            display_hz,
            suppress_ahead: !Self::slip_off() && (self.slip.pending() || self.slip.recently()),
            slip_ms: self.slip.recent_total().as_secs_f64() * 1000.0,
            redraws: self.redraw_rate(),
            hold_time_pct: self.hold_time().map(|h| h.0),
            hold_mean_ms: self.hold_time().and_then(|h| h.1),
            p95_ms: sess.one_way_p95().map(|p| p as f64 * 2.0),
        });
        let key = (raw.kind, raw.who);
        let shown_key = self.shown.as_ref().map(|v| (v.kind, v.who));
        let warm = warm || resting || speed.is_none() && self.shown.is_some();
        match (self.shown.is_some(), warm) {
            (false, true) => {}
            (false, false) if raw.kind == netverdict::Kind::Fine => self.shown = Some(raw.clone()),
            (true, _) if shown_key == Some(key) => {
                self.cand = None;
                self.shown = Some(raw.clone());
            }
            _ if warm => {}
            _ => {
                let since = match self.cand {
                    Some((k, t)) if k == key => t,
                    _ => {
                        self.cand = Some((key, now));
                        now
                    }
                };
                if now - since >= Self::SETTLE {
                    self.shown = Some(raw.clone());
                    self.cand = None;
                }
            }
        }
        let verdict = self.shown.clone().unwrap_or_else(|| netverdict::Verdict {
            kind: netverdict::Kind::Fine,
            who: None,
            label: "Others",
            row: "level".to_string(),
            cause: String::new(),
            line: "Network starting.".to_string(),
        });
        let waiting =
            self.link.held_for().filter(|w| *w > Duration::from_millis(250)).map(|_| match peers.as_slice() {
                [p] => format!("Waiting for {}", p.name),
                _ => "Waiting for the other players".to_string(),
            });
        let auto = sess.adaptive.is_some();
        let panel = Panel {
            verdict,
            players: self.nodes - self.gone.len(),
            delay: self.delay,
            auto,
            at_limit: auto && self.delay >= linknet::AUTO_MAX,
            held_pct: held,
            held_count: self.holds.strip_held(),
            rtt_ms: rtt,
            p95_ms: sess.one_way_p95().map(|v| v as f64 * 2.0),
            strip: self.holds.strip.iter().copied().collect(),
            speed,
            waiting,
        };
        self.panel = Some(std::sync::Arc::new(panel));
    }

    /// The verdict's sentence when its kind or machine changed since the last time this was
    /// asked (for the log), else None.
    pub fn verdict_change(&mut self) -> Option<String> {
        let v = &self.panel.as_ref()?.verdict;
        let now = (v.kind, v.who);
        if self.logged == Some(now) {
            return None;
        }
        // The first reading says nothing unless something is wrong.
        let first = self.logged.is_none();
        self.logged = Some(now);
        (!(first && !v.wrong())).then(|| v.line.clone())
    }

    /// The text of `net.txt`: this session's network record, players as P1 to P8.
    pub fn report_text(&self, game: &str, frame: u64, audio: Option<netverdict::AudioNote>) -> String {
        let sess = &self.link.sess;
        let panel = self.panel.as_deref().cloned().unwrap_or_else(|| Panel {
            verdict: netverdict::decide(&netverdict::Input {
                speed: None,
                emulate_ms: None,
                held_pct: 0.0,
                lead: 0.0,
                delay: self.delay,
                asks: None,
                rtt_ms: None,
                peers: &[],
                display_hz: None,
                suppress_ahead: false,
                slip_ms: 0.0,
                redraws: None,
                hold_time_pct: None,
                hold_mean_ms: None,
                p95_ms: None,
            }),
            players: self.nodes,
            delay: self.delay,
            auto: sess.adaptive.is_some(),
            at_limit: false,
            held_pct: 0.0,
            held_count: 0,
            rtt_ms: None,
            p95_ms: None,
            strip: Vec::new(),
            speed: None,
            waiting: None,
        });
        let mut rows = vec![netverdict::Row {
            host: sess.me,
            me: true,
            role: if sess.me == 0 { "host" } else { "joiner" },
            held_pct: self.held_share().map_or(0.0, |s| s * 100.0),
            lead: self.leads.get(sess.me).and_then(|s| s.get()).unwrap_or(0.0),
            rtt_ms: None,
        }];
        for v in sess.peer_views() {
            rows.push(netverdict::Row {
                host: v.host,
                me: false,
                role: if v.host == 0 { "host" } else { "joiner" },
                held_pct: v.held_pct as f64,
                lead: self.leads.get(v.host).and_then(|s| s.get()).unwrap_or(0.0),
                rtt_ms: v.rtt_ms.map(|r| r as f64),
            });
        }
        rows.sort_by_key(|r| r.host);
        let st = &self.link.stalls;
        let others = self.live_hosts();
        netverdict::net_txt(&netverdict::Report {
            version: env!("CARGO_PKG_VERSION"),
            proto: linknet::wire::PROTO,
            game,
            secs: (self.now() - self.began).as_secs_f64(),
            frame,
            speed: panel.speed,
            panel: &panel,
            rows: &rows,
            auto_range: sess.adaptive,
            delays: &self.delays,
            holds: &self.holds,
            boundaries: st.boundaries,
            stalls: st.stalls,
            stall_secs: st.stall_time.as_secs_f64(),
            longest_ms: st.longest.as_secs_f64() * 1000.0,
            waited_for: (others.len() == 1).then(|| others[0]),
            audio,
            sent: (sess.stats.pkts_tx, sess.stats.bytes_tx),
            received: (sess.stats.pkts_rx, sess.stats.bytes_rx),
            resends: sess.stats.resends,
            dups: sess.stats.dup_recs,
            bad: sess.stats.bad,
            names: &self.names,
            late: &netverdict::late_txt(&self.link.shadow, &self.offsets(), &self.late_hists()),
        })
    }
}

/// The session's configuration for `game` on this machine: what a host and a
/// joiner must agree on (docs/hw/link-board.md section 12).
pub fn config(game: &romset::Game, roms: &romset::RomSet, play: &romset::LinkPlay, name: String) -> Config {
    Config {
        game: game.id.to_string(),
        rom_hash: linknet::rom_hash(roms),
        version: env!("CARGO_PKG_VERSION").to_string(),
        name,
        block: play.block as u16,
        max_hosts: play.max_nodes,
        faults: faults_from_env(),
        timeout: Duration::from_secs(5),
        check_every: 60,
    }
}

/// Faults for testing the player's session over loopback, from
/// `REMODEL_NET_FAULTS` (`latency=5,jitter=10,loss=1,dup=0,seed=7`, a preset
/// such as `wifi-busy,seed=3`, phases: `linknet`'s `faults.rs` has the syntax;
/// what this machine sends, as `remodel link-net`'s flags); none when unset.
fn faults_from_env() -> linknet::Faults {
    let spec = std::env::var("REMODEL_NET_FAULTS").unwrap_or_default();
    match linknet::Faults::parse_checked(&spec) {
        Ok(f) => f,
        Err(e) => {
            // Without faults, but loudly: a typo must not pass as a clean run.
            eprintln!("REMODEL_NET_FAULTS '{spec}': {}; running with no faults", e.1);
            linknet::Faults::default()
        }
    }
}

/// The faults in force, for the session-start log line (none: unset, or a spec that is wrong).
fn faults_line() -> Option<String> {
    let spec = std::env::var("REMODEL_NET_FAULTS").ok().filter(|s| !s.trim().is_empty())?;
    let f = faults_from_env();
    Some(format!("net faults: {spec} ({})", if f.any() { f.describe() } else { "none: not a valid spec".into() }))
}

/// The session-start line for the logs: the players are counted and this
/// machine is P1 to P8, never named (the logs end up in reports attached to
/// public issues).
pub fn start_line(
    title: &str,
    node: impl std::fmt::Display,
    nodes: impl std::fmt::Display,
    delay: impl std::fmt::Display,
    names: &[String],
    me: usize,
) -> String {
    format!(
        "net link play {title} node {node} of {nodes}, delay D = {delay}, players {}, this machine P{}",
        names.len(),
        me + 1
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_line_names_no_one() {
        let names = vec!["alice".to_string(), "bob_smith".to_string()];
        let line = start_line("Daytona USA", 1, 2, 4, &names, 0);
        assert!(!line.contains("alice") && !line.contains("bob_smith"), "{line}");
        assert!(line.contains("players 2") && line.contains("P1"), "{line}");
        let ended = netverdict::anonymised("bob_smith left - racing on alone", &names, 0);
        assert_eq!(ended, "P2 left - racing on alone");
    }

    #[test]
    fn the_stall_share_covers_the_last_ten_seconds() {
        let mut w = StallWindow::default();
        assert_eq!(w.share(), None);
        // 60 boundaries a second; the first 10 s held one in four, then none.
        let (mut b, mut st) = (0u64, 0u64);
        let mut run = |w: &mut StallWindow, from: u32, to: u32, every: u64| {
            for i in from..to {
                b += 1;
                if every > 0 && b % every == 0 {
                    st += 1;
                }
                w.sample(i as f64 / 60.0, b, st);
            }
        };
        run(&mut w, 0, 600, 4);
        let p = w.share().unwrap();
        assert!((p - 0.25).abs() < 0.02, "{p}");
        run(&mut w, 600, 1200, 0);
        assert!(w.share().unwrap() < 0.02, "old stalls fall out of the window");
        // Too little to say anything yet.
        let mut w = StallWindow::default();
        w.sample(0.0, 0, 0);
        w.sample(0.5, 30, 10);
        assert_eq!(w.share(), None);
    }

    #[test]
    fn fault_specs_parse() {
        let f = linknet::Faults::parse("latency=5, jitter=10,loss=1,seed=7,bogus=1");
        assert_eq!((f.latency_ms, f.jitter_ms, f.loss_pct, f.seed), (5.0, 10.0, 1.0, 7));
        assert!(!linknet::Faults::parse("").any());
    }
}
