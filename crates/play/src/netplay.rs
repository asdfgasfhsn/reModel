//! Network link play in the player (docs/play.md, "Network link play"): this
//! window runs one cabinet of a linked game, the others run on other
//! machines, and the link board's blocks travel over UDP in lockstep
//! (`remodel-linknet`). The launcher's panel sets the session up; this is
//! the running side: the frame boundary that may have to wait, and the
//! status line.

use crate::netverdict::{self, DelayRec, Holds, Machine, Panel, Smooth, SpeedMeter};
use linknet::{Config, NetLink, Notice, Params, Step};
use model2::link::LinkHub;
use std::time::{Duration, Instant};

/// A session dropped without leaving (a failed start after the machine joined, a game replaced)
/// still tells the others, so they do not wait out the silence.
impl Drop for NetPlay {
    fn drop(&mut self) {
        self.link.sess.bye("left");
    }
}

/// What tells two verdicts apart ([`netverdict::Verdict::key`]).
type VerdictKey = (netverdict::Case, Option<netverdict::Who>);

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
    /// The host whose machine is the master (node 0), and what its game's others do when it
    /// leaves (`LinkPlay::master_leaves`), said when it does.
    master: (usize, Option<&'static str>),
    /// The longest hold that ended since `take_longest_hold` last said: holds that clear
    /// between two redraws are never seen by `held_for`. (The hold timer is the link's.)
    longest_ended: Duration,
    began: Instant,
    /// A steady wait at the boundaries (this machine early), and the shift of its
    /// schedule it asks for (`pacing::Slip`).
    slip: crate::pacing::Slip,
    slip_to: Option<Duration>,
    /// How the holds went, kept in every network game (`net.txt`, the panel's strip).
    pub holds: Holds,
    /// The delay changes the session has seen, with what this machine knew of why (the last 16).
    pub delays: Vec<DelayRec>,
    speed: SpeedMeter,
    /// This machine's emulation ms per frame, smoothed.
    pub emulate: Smooth,
    /// The panel as of the last [`NetPlay::tick`], and the verdict it was last logged with.
    pub panel: Option<std::sync::Arc<Panel>>,
    /// When the panel was last made (it is made about ten times a second), and the clock of
    /// the last time the emulation time was fed.
    panel_at: Option<Instant>,
    emu_at: Option<f64>,
    /// When the last redraws were (seconds on the clock `tick` is given), for `redraw_rate`.
    redraw_at: std::collections::VecDeque<f64>,
    /// D as the panels of the last seconds saw it, `(s, D)` at each change (one kept from
    /// before): the records of the last seconds are judged against the least of them.
    d_seen: std::collections::VecDeque<(f64, usize)>,
    /// The start-up is over: the speed was started again.
    warmed: bool,
    /// This machine has been paused since the last panel (its speed starts again after it).
    rested: bool,
    pending_delay: Vec<String>,
    /// The verdict on show, and the one that differs from it and since when: a verdict changes
    /// only once the new one has held for `SETTLE`, so a start-up or a passing hold does not flicker.
    shown: Option<netverdict::Verdict>,
    cand: Option<(VerdictKey, Instant)>,
    logged: Option<VerdictKey>,
    /// The hosts that have left (the others carry on without them).
    pub gone: Vec<usize>,
    /// When the log last had its `net` line, and the five seconds its
    /// `netpeer` lines were last for ([`NetPlay::log_lines`]).
    log_at: Instant,
    log_peers: u64,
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
        let hub = LinkHub::for_game(params.nodes(), params.delay as usize, play);
        let began = sess.now();
        let master_host = params.hosts.iter().position(|h| h.nodes.contains(&0)).unwrap_or(0);
        NetPlay {
            master: (master_host, play.master_leaves.told()),
            link: NetLink::new(hub, sess),
            node,
            nodes: params.nodes(),
            delay: params.delay as usize,
            names: sess_names,
            ended: None,
            longest_ended: Duration::ZERO,
            began,
            slip: Default::default(),
            slip_to: None,
            holds: Holds::default(),
            delays: Vec::new(),
            speed: SpeedMeter::default(),
            emulate: Smooth::default(),
            panel: None,
            panel_at: None,
            emu_at: None,
            redraw_at: Default::default(),
            d_seen: Default::default(),
            warmed: false,
            rested: false,
            pending_delay: Vec::new(),
            shown: None,
            cand: None,
            logged: None,
            gone: Vec::new(),
            log_at: Instant::now(),
            log_peers: u64::MAX,
            toasts: Vec::new(),
        }
    }

    /// The machine has run frame `frame - 1`: pass the boundary if the others'
    /// records are in. Returns true when it was passed (the next frame may
    /// run), false if the frame is held or the session ended.
    pub fn boundary<B: crate::link::Board>(&mut self, m: &mut B) -> bool {
        let frame = m.frames();
        let ports: &mut [&mut dyn romset::link_port::LinkPort] = &mut [m.link_port()];
        self.boundary_of(frame, ports)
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

    /// The game's frames a second, and its frame period in ms.
    fn fps(&self) -> f64 {
        self.link.sess.fps
    }

    fn frame_ms(&self) -> f64 {
        1000.0 / self.fps()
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
                    if let (true, Some(told)) = (host == self.master.0, self.master.1) {
                        println!("net link play: {told}");
                        self.toasts.push(told.to_string());
                    }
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
                let waited = self.link.last_wait;
                self.longest_ended = self.longest_ended.max(waited.unwrap_or_default());
                self.holds
                    .note(frame, waited.filter(|w| *w >= linknet::driver::HELD_MIN).map(|w| w.as_secs_f64() * 1000.0));
                let peer_holds = self.link.sess.peer_held_pct() > 0;
                if let Some(d) = self.slip.note(waited.unwrap_or_default(), self.fps(), peer_holds) {
                    self.slip_to = Some(d);
                }
                true
            }
            Step::Stalled => false,
            Step::End(e) => {
                self.ended = Some(e.to_string());
                false
            }
        }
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

    /// The boundaries held and the boundaries passed so far (the warm-up's start wait left out).
    pub fn held_boundaries(&self) -> (u64, u64) {
        (self.link.stalls.stalls, self.link.stalls.boundaries)
    }

    /// The longest hold that ended since this was last called (zero: none).
    pub fn take_longest_hold(&mut self) -> Duration {
        std::mem::take(&mut self.longest_ended)
    }

    /// What the session cost in waiting, for the log when it ends.
    pub fn summary(&self) -> String {
        let st = &self.link.stalls;
        format!(
            "net link play held {} of {} frame boundaries ({:.1}%), {:.0} ms in all, longest {:.0} ms; \
             state checks passed {}",
            st.stalls,
            st.boundaries,
            st.stalls as f64 * 100.0 / st.boundaries.max(1) as f64,
            st.stall_time.as_secs_f64() * 1000.0,
            st.longest.as_secs_f64() * 1000.0,
            self.link.sess.stats.checks_ok
        )
    }

    /// What this machine knew when D changed, in words: what the lateness asked for (what
    /// decides), then who was held.
    fn delay_reason(&self, old: usize, new: usize) -> String {
        let sess = &self.link.sess;
        let mine = sess.held_pct;
        let worst = sess.peer_views().into_iter().max_by_key(|p| p.held_pct);
        // What the lateness asked for when this machine saw the change (the session host decides
        // on the same rows).
        let need = &self.link.need;
        let worst_pair = need.pairs.iter().max_by(|a, b| a.half.total_cmp(&b.half));
        let late = match (need.target, worst_pair) {
            (Some(t), Some(p)) => Some(format!(
                "the lateness asks for {t} ({} and {}: {:.2} frames)",
                sess.name_of(p.a),
                sess.name_of(p.b),
                p.half
            )),
            _ => None,
        };
        let held = match worst {
            Some(w) if w.held_pct > mine => format!("{} held {}% of 4 s", sess.name_of(w.host), w.held_pct),
            _ => format!("this machine held {mine}% of 4 s"),
        };
        netverdict::delay_why(new < old, late, &held)
    }

    /// This machine's schedule ahead of the furthest behind, frames (0 until measured).
    pub fn lead_of_me(&self) -> f64 {
        self.leads().0 / self.frame_ms()
    }

    /// How far each schedule is ahead of the furthest behind, ms: this machine's, then each
    /// other machine still in by host (None: not measured), from the offsets.
    fn leads(&self) -> (f64, Vec<(usize, Option<f64>)>) {
        let l = &self.link.sess.lateness;
        let hosts = self.live_hosts();
        let (me, them) = netverdict::leads_ms(&hosts.iter().map(|&h| l.offset_ms(h)).collect::<Vec<_>>());
        (me, hosts.into_iter().zip(them).collect())
    }

    /// A host's schedule ahead of the furthest behind, frames (0 until measured).
    fn lead_of(&self, host: usize) -> f64 {
        self.leads().1.iter().find(|x| x.0 == host).and_then(|x| x.1).unwrap_or(0.0) / self.frame_ms()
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

    /// The perf-log's line a second of what the lateness says.
    pub fn late_line(&self, stamp: &str) -> String {
        netverdict::late_line(stamp, self.link.delay(), &self.link.need, self.profile(), &self.offsets())
    }

    /// The session's delay profile (the session host's choice).
    pub fn profile(&self) -> linknet::Profile {
        self.link.sess.params.profile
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
                    self.lead_of(v.host),
                    v.rtt_ms.map_or("-".to_string(), |r| format!("{r:.1}")),
                    v.one_way_p95.map_or("-".to_string(), |r| format!("{:.1}", r * 2.0)),
                )
            })
            .collect()
    }

    /// The hosts still in the session besides this one, by host index.
    fn live_hosts(&self) -> Vec<usize> {
        (0..self.names.len()).filter(|h| *h != self.link.sess.me && !self.gone.contains(h)).collect()
    }

    /// The worst pair's need and half-sum (frames), and the pair whose largest half-sum of the
    /// last 5 s needs most beyond the least D of those seconds (a hold of the last seconds
    /// happened at the D then: one that a raise has covered since was still the network's), every
    /// pair from the hosts' rows as `need.pairs` is, for the verdict.
    fn late_facts(&mut self, at: f64) -> (Option<(usize, f64)>, Option<netverdict::Spike>) {
        if self.d_seen.back().is_none_or(|x| x.1 != self.delay) {
            self.d_seen.push_back((at, self.delay));
        }
        let span = linknet::late::BEYOND_SPAN as f64 / self.fps();
        while self.d_seen.len() > 1 && at - self.d_seen[1].0 >= span {
            self.d_seen.pop_front();
        }
        let d = self.d_seen.iter().map(|x| x.1).min().unwrap_or(self.delay);
        let need = self.link.need.pairs.iter().max_by(|a, b| a.half.total_cmp(&b.half)).map(|p| (p.need, p.half));
        let (me, frame_ms) = (self.link.sess.me, self.frame_ms());
        let who = |h: usize| if h == me { netverdict::Who::Me } else { netverdict::Who::Peer(h) };
        let spike = linknet::late::pairs(&self.link.sess.worst_rows())
            .into_iter()
            .filter(|p| p.need > d)
            .max_by(|a, b| a.half.total_cmp(&b.half))
            .map(|p| netverdict::Spike { a: who(p.a), b: who(p.b), worst_ms: p.half * frame_ms });
        (need, spike)
    }

    /// Make the panel for this redraw: the speed from the frames made (`at` seconds on any
    /// steady clock) and the verdict.
    pub fn tick(&mut self, at: f64, frames: u64) {
        self.redraw_at.push_back(at);
        while self.redraw_at.len() > 1 && at - self.redraw_at[1] >= netverdict::SpeedMeter::SPAN {
            self.redraw_at.pop_front();
        }
        let now = self.now();
        if self.panel_at.is_some_and(|t| now - t < Self::PANEL_EVERY) {
            return;
        }
        self.panel_at = Some(now);
        let fps = self.fps();
        // The first ten seconds are a start, not a verdict. When they end the speed starts
        // again, so it does not hold the start.
        let warm = netverdict::warming(self.link.stalls.boundaries);
        // A pause, this machine's or another's, is not slowness nor a hold: the speed starts
        // again after it, as after the start, and the verdict on show stays meanwhile.
        let resting = std::mem::take(&mut self.rested) || self.link.sess.peer_paused();
        if (!warm && !self.warmed) || resting {
            self.warmed |= !warm;
            self.speed = SpeedMeter::default();
            self.cand = None;
        }
        self.speed.sample(at, frames);
        let speed = self.speed.percent(fps);
        let (need, spike) = self.late_facts(at);
        let sess = &self.link.sess;
        let (my_lead, leads) = self.leads();
        let lead_of = |h: usize| leads.iter().find(|x| x.0 == h).and_then(|x| x.1);
        let peers: Vec<Machine> = sess
            .peer_views()
            .iter()
            .map(|v| Machine {
                host: v.host,
                name: sess.name_of(v.host),
                held_pct: v.held_pct as f64,
                made_pct: v.made_pct.map(f64::from),
                lead_ms: lead_of(v.host),
                stopped_s: v.stopped_s,
            })
            .collect();
        let rtt = sess.worst_rtt().map(|r| r as f64);
        let raw = netverdict::decide(&netverdict::Input {
            speed,
            emulate_ms: self.emulate.get(),
            redraws: self.redraw_rate(),
            host: sess.me,
            held_pct: sess.held_pct as f64,
            made_pct: self.link.made_pct(),
            lead_ms: Some(my_lead),
            // As the others have it (hundredths of a second).
            stopped_s: self.link.stopped().map(|d| f64::from(linknet::driver::stop_cs(d)) / 100.0),
            waiting_s: self.link.held_for().map(|w| w.as_secs_f64()),
            delay: self.delay,
            need,
            spike,
            peers: &peers,
            frame_ms: self.frame_ms(),
            slip_ms: self.slip.recent_total().as_secs_f64() * 1000.0,
        });
        let key = raw.key();
        let shown_key = self.shown.as_ref().map(|v| v.key());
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
        let verdict = self.shown.clone().unwrap_or_else(netverdict::Verdict::starting);
        let waiting = self.link.held_for().filter(|w| w.as_secs_f64() >= netverdict::SILENT_S).map(|w| {
            netverdict::waiting_text(
                peers.as_slice().iter().map(|p| p.name.as_str()).collect::<Vec<_>>().as_slice(),
                w.as_secs_f64(),
            )
        });
        let auto = sess.adaptive.is_some();
        // The Held row and its strip are one measure: the boundaries of the last ten seconds.
        let strip: Vec<u16> = self.holds.strip.iter().copied().collect();
        let held_count = self.holds.strip_held();
        let panel = Panel {
            verdict,
            players: self.nodes - self.gone.len(),
            delay: self.delay,
            auto,
            profile: self.profile(),
            at_limit: auto && self.delay >= self.link.delay_range().1,
            held_pct: held_count as f64 * 100.0 / strip.len().max(1) as f64,
            held_count,
            rtt_ms: rtt,
            p95_ms: sess.one_way_p95().map(|v| v as f64 * 2.0),
            strip,
            speed,
            waiting,
        };
        self.panel = Some(std::sync::Arc::new(panel));
    }

    /// The verdict's sentence when its kind or machine changed since the last time this was
    /// asked (for the log), else None.
    pub fn verdict_change(&mut self) -> Option<String> {
        let v = &self.panel.as_ref()?.verdict;
        let now = v.key();
        if self.logged == Some(now) {
            return None;
        }
        // The first reading says nothing unless something is wrong.
        let first = self.logged.is_none();
        self.logged = Some(now);
        (!(first && !v.wrong())).then(|| v.line.clone())
    }

    /// The session's lines in the log after a [`NetPlay::tick`] at the game's frame `frames`,
    /// either board's, with `--perf-log` (`logging`): a `net` line a second, a `netpeer` line
    /// per other machine every five seconds, and a `delay` line per change. `audio`: the
    /// resampler's step, the milliseconds queued and the underruns.
    pub fn log_lines(
        &mut self,
        logging: bool,
        frames: u64,
        pacing: &str,
        audio: impl FnOnce() -> Option<(f64, f64, u64)>,
    ) {
        use crate::perf::{emit, stamp};
        let delays = self.take_delay_lines();
        if !logging {
            return;
        }
        for l in delays {
            emit(&format!("{}{l}", stamp()));
        }
        if self.log_at.elapsed() < Duration::from_secs(1) {
            return;
        }
        let Some(panel) = self.panel.clone() else { return };
        self.log_at = Instant::now();
        let st = &self.link.stalls;
        let delay = match self.link.delay_next() {
            Some(next) => format!("{} to {next}", self.link.delay()),
            None => self.link.delay().to_string(),
        };
        let (step, queued, underruns) = audio().unwrap_or((1.0, 0.0, 0));
        let line = netverdict::perf_net_line(
            &stamp(),
            frames,
            &panel,
            self.lead_of_me(),
            queued,
            step,
            underruns,
            &format!(
                "boundaries {} held {} held_ms {:.0} pacing {pacing} delay {delay} redraws {}/s stops {} stopped_ms {:.0}",
                st.boundaries,
                st.stalls,
                st.stall_time.as_secs_f64() * 1000.0,
                self.redraw_rate().map_or("-".to_string(), |r| format!("{r:.0}")),
                self.link.stops.count,
                self.link.stops.total.as_secs_f64() * 1000.0
            ),
        );
        emit(&line);
        emit(&self.late_line(&stamp()));
        let sec5 = self.secs() as u64 / 5;
        if std::mem::replace(&mut self.log_peers, sec5) != sec5 {
            for l in self.peer_lines() {
                emit(&format!("{}{l}", stamp()));
            }
        }
    }

    /// The text of `net.txt`: this session's network record, players as P1 to P8.
    pub fn report_text(&self, game: &str, frame: u64, audio: Option<netverdict::AudioNote>) -> String {
        let sess = &self.link.sess;
        let panel = self.panel.as_deref().cloned().unwrap_or_else(|| Panel {
            verdict: netverdict::Verdict::starting(),
            players: self.nodes,
            delay: self.delay,
            auto: sess.adaptive.is_some(),
            profile: self.profile(),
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
            held_pct: sess.held_pct as f64,
            lead: self.lead_of_me(),
            rtt_ms: None,
        }];
        for v in sess.peer_views() {
            rows.push(netverdict::Row {
                host: v.host,
                me: false,
                role: if v.host == 0 { "host" } else { "joiner" },
                held_pct: v.held_pct as f64,
                lead: self.lead_of(v.host),
                rtt_ms: v.rtt_ms.map(|r| r as f64),
            });
        }
        rows.sort_by_key(|r| r.host);
        let st = &self.link.stalls;
        let others = self.live_hosts();
        netverdict::net_txt(&netverdict::Report {
            version: env!("CARGO_PKG_VERSION"),
            proto: linknet::wire::PROTO,
            fps: self.fps(),
            game,
            secs: (self.now() - self.began).as_secs_f64(),
            frame,
            speed: panel.speed,
            panel: &panel,
            rows: &rows,
            auto_range: sess.adaptive.map(|_| self.link.delay_range()),
            delays: &self.delays,
            holds: &self.holds,
            boundaries: st.boundaries,
            stalls: st.stalls,
            stall_secs: st.stall_time.as_secs_f64(),
            longest_ms: st.longest.as_secs_f64() * 1000.0,
            stops: (self.link.stops.count, self.link.stops.total.as_secs_f64()),
            // Every hold is this one peer's only if it was the only other machine all along.
            waited_for: (others.len() == 1 && self.gone.is_empty()).then(|| others[0]),
            audio,
            sent: (sess.stats.pkts_tx, sess.stats.bytes_tx),
            received: (sess.stats.pkts_rx, sess.stats.bytes_rx),
            resends: sess.stats.resends,
            dups: sess.stats.dup_recs,
            bad: sess.stats.bad,
            names: &self.names,
            late: &netverdict::late_txt(&self.link.need, self.profile(), &self.offsets(), &self.late_hists()),
        })
    }
}

/// The session's configuration for `game` on this machine, a `B`: what a host and a
/// joiner must agree on (docs/hw/link-board.md section 12).
pub fn config<B: crate::link::Board>(
    game: &romset::Game,
    roms: &romset::RomSet,
    play: &romset::LinkPlay,
    name: String,
) -> Config {
    config_for::<B>(game.id, linknet::rom_hash(roms), play, name)
}

/// The same for the set `id` whose chips hash to `rom_hash` (a board whose chips are not a
/// `romset::RomSet`'s).
pub fn config_for<B: crate::link::Board>(id: &str, rom_hash: u64, play: &romset::LinkPlay, name: String) -> Config {
    Config {
        game: id.to_string(),
        rom_hash,
        version: env!("CARGO_PKG_VERSION").to_string(),
        name,
        block: play.block as u16,
        max_hosts: play.max_nodes,
        fps: B::FPS,
        faults: faults_from_env(),
        timeout: linknet::SILENCE_TIMEOUT,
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
    fn fault_specs_parse() {
        let f = linknet::Faults::parse("latency=5, jitter=10,loss=1,seed=7,bogus=1");
        assert_eq!((f.latency_ms, f.jitter_ms, f.loss_pct, f.seed), (5.0, 10.0, 1.0, 7));
        assert!(!linknet::Faults::parse("").any());
    }
}
