//! A deterministic simulator of network link play (docs/hw/link-board.md section 12.8): N
//! machines, each the real [`Session`], [`NetLink`] and delay rule over a [`LinkHub`] (and, in
//! the player's tests, its own session glue through [`Endpoint`]), on one made-up clock
//! ([`SimClock`]) and a made-up network whose links are shaped by [`Faults`] (latency, jitter,
//! loss, outages as phases), stepped one event at a time. Nothing runs on another thread and
//! nothing reads the system clock, so a scenario gives the same result every time and minutes
//! of a session take well under a second.
//!
//! What a machine does between boundaries is the player's own pacing: each machine's frames are
//! run by a real [`NetPacer`] (frames due on the machine's clock at its [`Plan::speed`], a held
//! boundary tried again every 0.5 ms and its time lost, the session pumped every 2 ms, a pause
//! that keeps the session alive and runs nothing; a stop, [`Plan::stops`], runs and pumps
//! nothing at all), woken when it asks; redraws come every
//! [`Plan::redraw`] and only feed the player's panel. A machine that leaves says goodbye or
//! goes silent. The records are made up ([`synth_rec`]); [`Synth`] checks that every view a
//! boundary gets is the one the definition gives.

use crate::clock::{SharedClock, SimClock};
use crate::driver::{Machines, NetLink, Step};
use crate::faults::{Faults, Pipe, Shaper};
use crate::net::Transport;
pub use crate::pacer::Pass;
use crate::pacer::{NetPacer, Runner};
use crate::session::{End, Session};
use crate::setup::{Config, Host, HostStatus, Join, JoinStatus};
use model2::link::{HubLog, LinkHub, NodeRec};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The game's frame period, s.
pub const FRAME: f64 = 1.0 / model2::pacing::FPS;

/// The made-up network: an inbox per machine, and per directed link a [`Shaper`] that decides
/// what each datagram's journey does (on the simulated time, so phases are by the clock).
struct Wire {
    clock: Arc<SimClock>,
    addrs: Vec<SocketAddr>,
    inbox: Vec<Pipe<(SocketAddr, Vec<u8>)>>,
    links: BTreeMap<(usize, usize), Shaper>,
    /// The time the links' conditions count from (ms on the clock): the game's start.
    origin_ms: f64,
}

impl Wire {
    fn now_ms(&self) -> f64 {
        self.clock.elapsed().as_secs_f64() * 1000.0
    }
}

/// The simulator's network between `n` machines, machine `i` at [`Network::addr`]`(i)`.
#[derive(Clone)]
pub struct Network(Arc<Mutex<Wire>>);

impl Network {
    pub fn new(clock: Arc<SimClock>, n: usize) -> Network {
        let addrs = (0..n).map(Network::addr).collect();
        Network(Arc::new(Mutex::new(Wire {
            clock,
            addrs,
            inbox: (0..n).map(|_| Pipe::default()).collect(),
            links: BTreeMap::new(),
            origin_ms: 0.0,
        })))
    }

    /// Machine `i`'s address.
    pub fn addr(i: usize) -> SocketAddr {
        SocketAddr::from(([10, 0, 0, i as u8 + 1], 47890))
    }

    /// Machine `i`'s end of the network.
    pub fn transport(&self, i: usize) -> Box<dyn Transport> {
        Box::new(SimTransport { wire: self.0.clone(), me: i })
    }

    /// What the link from `a` to `b` does from now on (its phases count from the game's start).
    pub fn set_link(&self, a: usize, b: usize, f: Faults) {
        self.0.lock().unwrap().links.insert((a, b), Shaper::new(f));
    }

    /// The same both ways (each way with its own random stream).
    pub fn set_both(&self, a: usize, b: usize, f: Faults) {
        let mut g = f.clone();
        g.seed = f.seed.wrapping_add(0x5157);
        self.set_link(a, b, f);
        self.set_link(b, a, g);
    }

    /// Every link (each with its own random stream).
    pub fn set_all(&self, f: Faults) {
        let n = self.0.lock().unwrap().addrs.len();
        for a in 0..n {
            for b in (0..n).filter(|&b| b != a) {
                let mut g = f.clone();
                g.seed = f.seed.wrapping_mul(31).wrapping_add((a * 8 + b) as u64);
                self.set_link(a, b, g);
            }
        }
    }
}

struct SimTransport {
    wire: Arc<Mutex<Wire>>,
    me: usize,
}

impl Transport for SimTransport {
    fn send_to(&mut self, bytes: &[u8], to: SocketAddr) -> bool {
        let mut w = self.wire.lock().unwrap();
        let Some(b) = w.addrs.iter().position(|a| *a == to) else { return true };
        let now = w.now_ms();
        let t = now - w.origin_ms;
        let delays = match w.links.get_mut(&(self.me, b)) {
            Some(s) => s.shape(t),
            None => vec![0.0],
        };
        let from = w.addrs[self.me];
        for ms in delays {
            w.inbox[b].push(now + ms, (from, bytes.to_vec()));
        }
        true
    }

    fn recv_from(&mut self, buf: &mut [u8]) -> Option<(usize, SocketAddr)> {
        let mut w = self.wire.lock().unwrap();
        let now = w.now_ms();
        let (from, b) = w.inbox[self.me].pop_due(now)?;
        let n = b.len().min(buf.len());
        buf[..n].copy_from_slice(&b[..n]);
        Some((n, from))
    }

    fn local_addr(&self) -> std::io::Result<SocketAddr> {
        Ok(self.wire.lock().unwrap().addrs[self.me])
    }

    fn try_clone(&self) -> std::io::Result<Box<dyn Transport>> {
        Ok(Box::new(SimTransport { wire: self.wire.clone(), me: self.me }))
    }
}

/// The lobby's settings for a simulated session.
#[derive(Clone, Debug)]
pub struct Lobby {
    /// The starting D (None: the lobby's suggestion from its pings).
    pub delay: Option<usize>,
    /// D follows the network within this range (the player's Automatic: 2 to 8), and how.
    pub auto: Option<(usize, usize)>,
    pub profile: crate::late::Profile,
    /// Bytes in a record's block.
    pub block: u16,
    pub timeout: Duration,
    pub check_every: u16,
}

impl Default for Lobby {
    /// The player's: D from the pings and Automatic, the player's silence timeout (12 s), a check every 60 frames.
    fn default() -> Lobby {
        Lobby {
            delay: None,
            auto: Some((crate::AUTO_MIN, crate::AUTO_MAX)),
            profile: crate::late::Profile::default(),
            block: 64,
            timeout: crate::session::SILENCE_TIMEOUT,
            check_every: 60,
        }
    }
}

/// A configuration as the player makes it, for machine `name`.
pub fn config(name: &str, lobby: &Lobby) -> Config {
    Config {
        game: "srallyc".into(),
        rom_hash: 0x5157,
        version: "sim".into(),
        name: name.into(),
        block: lobby.block,
        max_hosts: 8,
        fps: model2::pacing::FPS,
        faults: Faults::default(),
        timeout: lobby.timeout,
        check_every: lobby.check_every,
    }
}

/// A simulated time `t` s from the start.
pub fn at(t: f64) -> Duration {
    Duration::from_secs_f64(t.max(0.0))
}

/// Run a lobby of `n` machines (machine 0 hosts, the others join in order, 100 ms apart) on
/// the simulated network until every machine has its session; the sessions by host index.
pub fn lobby(clock: &Arc<SimClock>, net: &Network, n: usize, lobby: &Lobby) -> Vec<Session> {
    let shared: SharedClock = clock.clone();
    let mut host = Host::on(config("p1", lobby), net.transport(0), shared.clone()).expect("host");
    host.set_auto_delay(lobby.auto);
    host.set_delay_profile(lobby.profile);
    let mut joins: Vec<Option<Join>> = (1..n).map(|_| None).collect();
    let mut out: Vec<Option<Session>> = (0..n).map(|_| None).collect();
    let mut started = false;
    let mut all_in: Option<f64> = None;
    let t0 = clock.elapsed().as_secs_f64();
    let mut t = t0;
    while out.iter().any(|s| s.is_none()) {
        assert!(t - t0 < 60.0, "sim: the lobby took over a minute");
        clock.set(at(t));
        for (i, j) in joins.iter_mut().enumerate() {
            if j.is_none() && t - t0 >= 0.1 * (i + 1) as f64 {
                let cfg = config(&format!("p{}", i + 2), lobby);
                *j = Some(Join::on(cfg, Network::addr(0), net.transport(i + 1), shared.clone()));
            }
        }
        // The players sit in the lobby a second (its pings measure the round trips) before the start.
        if host.players() < n {
            all_in = None;
        } else if all_in.is_none() {
            all_in = Some(t);
        }
        if !started && all_in.is_some_and(|a| t - a >= 1.0) {
            host.start(lobby.delay, Some(vec![1, 2]), &|_, h| 100 + h as u64).expect("start");
            started = true;
        }
        match host.poll() {
            HostStatus::Ready(s, _) => out[0] = Some(*s),
            HostStatus::Failed(e) => panic!("sim: the host failed: {e}"),
            _ => {}
        }
        for (i, j) in joins.iter_mut().enumerate() {
            let Some(jn) = j.as_mut() else { continue };
            if out[i + 1].is_some() {
                continue;
            }
            match jn.poll() {
                JoinStatus::Params(_) => jn.accept(100 + jn.index() as u64),
                JoinStatus::Ready(s, _) => {
                    assert_eq!(s.me, i + 1, "sim: joiner {} got index {}", i + 1, s.me);
                    out[i + 1] = Some(*s)
                }
                JoinStatus::Failed(e) => panic!("sim: joiner {} failed: {e}", i + 1),
                _ => {}
            }
        }
        t += 0.001;
    }
    out.into_iter().map(|s| s.unwrap()).collect()
}

/// Node `node`'s made-up record of `frame` (the board starts at frame 4), `block` bytes.
pub fn synth_rec(node: usize, frame: u64, block: usize) -> NodeRec {
    synth_rec_from(node, frame, block, 4)
}

/// The same with the board started from frame `board` (4 at least).
pub fn synth_rec_from(node: usize, frame: u64, block: usize, board: u64) -> NodeRec {
    let board = board.max(4);
    let started = frame >= board;
    let mut tx = vec![0u8; block];
    tx[0] = (frame / 40) as u8;
    tx[4..8].copy_from_slice(&(frame as u32).wrapping_mul(31).wrapping_add(node as u32).to_le_bytes());
    tx[16 + node] = 0xaa;
    NodeRec {
        started,
        master: node == 0,
        start_frame: if started { board - 1 } else { 0 },
        tx: if started { tx } else { Vec::new() },
        change: None,
    }
}

/// The view frame at boundary `b` by the plain definition: `b + 1 - D(b)`, never behind the
/// last boundary's once D has been changed (`changes`: `(from, D)`).
pub fn reference_view(d0: usize, changes: &[(u64, usize)], b: u64) -> u64 {
    let mut vf = 0u64;
    for x in 1..=b {
        let d = changes.iter().rev().find(|c| c.0 <= x).map_or(d0, |c| c.1) as u64;
        let v = (x + 1).saturating_sub(d);
        vf = if changes.iter().any(|c| c.0 <= x) { vf.max(v) } else { v };
    }
    vf
}

/// The made-up machines of a host: [`synth_rec`] records, and at each boundary a check that
/// every other node's record the view holds is the real one of the view frame (or, for a node
/// that left, of its drop frame).
#[derive(Clone, Debug, Default)]
pub struct Synth {
    pub block: usize,
    /// (boundary, view frame of the first local node), every boundary passed.
    pub views: Vec<(u64, u64)>,
    /// Boundaries at which a record was not the one the view frame asks for (the first few).
    pub wrong: Vec<String>,
    /// The frame every node's board starts at ([`synth_rec_from`]; 0: frame 4), the same on
    /// every machine: before it the games are loading, and the link is not up.
    pub board: u64,
}

impl Machines for Synth {
    fn record(&mut self, hub: &mut LinkHub, _k: usize, node: usize, frame: u64) -> NodeRec {
        let r = synth_rec_from(node, frame, self.block, self.board);
        hub.put(node, frame, r.clone());
        r
    }

    fn apply(&mut self, hub: &mut LinkHub, local: &[usize], frame: u64) -> HubLog {
        for (slot, &j) in local.iter().enumerate() {
            let vf = hub.view_frame(j, frame).unwrap_or(0);
            if slot == 0 {
                self.views.push((frame, vf));
            }
            for i in (0..hub.nodes).filter(|&i| i != j && vf >= 1) {
                let need = hub.left_at(i).map_or(vf, |l| vf.min(l));
                let ok = hub.rec(i, need).is_some_and(|r| {
                    let mut r = r.into_owned();
                    r.change = None;
                    r == synth_rec_from(i, need, self.block, self.board)
                });
                if !ok && self.wrong.len() < 8 {
                    self.wrong.push(format!("boundary {frame}: node {i}'s record is not that of frame {need}"));
                }
            }
        }
        hub.forget(frame);
        HubLog::new()
    }
}

/// One machine as the simulator drives it: the boundary exchange and what the player does
/// around it. [`LinkEnd`] is the bare [`NetLink`]; the player's tests wrap its own session glue.
pub trait Endpoint {
    /// The machine has run frame `frame - 1`: pass boundary `frame` if the records are in.
    fn boundary(&mut self, frame: u64) -> Pass;
    /// Paused: keep the session alive.
    fn keepalive(&mut self);
    /// Between boundaries: pump the session.
    fn pump(&mut self) {
        self.link_mut().pump();
    }
    fn link(&self) -> &NetLink;
    fn link_mut(&mut self) -> &mut NetLink;
    /// A shift of this machine's schedule (later) it asks for after a boundary (the player's slip).
    fn take_slip(&mut self) -> Option<Duration> {
        None
    }
    /// A redraw at `at` s with `frames` boundaries passed (the player's panel and verdict).
    fn redraw(&mut self, _at: f64, _frames: u64) {}
}

/// The bare boundary exchange of one host over made-up machines.
pub struct LinkEnd {
    pub link: NetLink,
    pub synth: Synth,
}

impl LinkEnd {
    /// A host's end of a session, its hub at the session's D.
    pub fn new(sess: Session) -> LinkEnd {
        let block = sess.params.block as usize;
        let hub = LinkHub::new(sess.params.nodes(), sess.params.delay as usize);
        LinkEnd { link: NetLink::new(hub, sess), synth: Synth { block, ..Synth::default() } }
    }
}

impl Endpoint for LinkEnd {
    fn boundary(&mut self, frame: u64) -> Pass {
        match self.link.step(frame, &mut self.synth) {
            Step::Done(_) => Pass::Done,
            Step::Stalled => Pass::Held,
            Step::End(e) => Pass::End(e),
        }
    }

    fn keepalive(&mut self) {
        self.link.keepalive();
    }

    fn link(&self) -> &NetLink {
        &self.link
    }

    fn link_mut(&mut self) -> &mut NetLink {
        &mut self.link
    }
}

/// How a machine leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    /// Says goodbye.
    Quit,
    /// Goes silent (a crash, a cable pulled).
    Vanish,
}

/// What a machine does over the run (times in s from the start of the simulation).
#[derive(Clone, Debug)]
pub struct Plan {
    /// When its game is up and runs frame 1 (before, it is loading: nothing is pumped).
    pub start: f64,
    /// Its speed from a time on (1 = the arcade's 57.524 frames a second): `(from, speed)`.
    pub speed: Vec<(f64, f64)>,
    /// Pauses: `(from, seconds)`.
    pub pauses: Vec<(f64, f64)>,
    /// Stops of its main thread (a stalled PC: nothing runs, nothing is pumped or redrawn, its
    /// clock goes on): `(from, seconds)`.
    pub stops: Vec<(f64, f64)>,
    pub leave: Option<(f64, Exit)>,
    /// Its redraws come this far apart, s (they only feed the panel: frames run on the pacer's timer).
    pub redraw: f64,
}

impl Default for Plan {
    fn default() -> Plan {
        Plan {
            start: 0.0,
            speed: vec![(0.0, 1.0)],
            pauses: Vec::new(),
            stops: Vec::new(),
            leave: None,
            redraw: 1.0 / 60.0,
        }
    }
}

impl Plan {
    /// A machine whose game is up at `start` s and runs at full speed.
    pub fn at(start: f64) -> Plan {
        Plan { start, ..Plan::default() }
    }

    /// The same, slower (`speed` of the arcade's) from `from` s.
    pub fn slow_from(mut self, from: f64, speed: f64) -> Plan {
        self.speed.push((from, speed));
        self
    }

    fn speed_at(&self, t: f64) -> f64 {
        self.speed.iter().rev().find(|s| s.0 <= t).map_or(1.0, |s| s.1)
    }

    fn paused_at(&self, t: f64) -> Option<f64> {
        self.pauses.iter().find(|p| p.0 <= t && t < p.0 + p.1).map(|p| p.0 + p.1)
    }

    /// The end of the stop going on at `t`, if any.
    fn stopped_at(&self, t: f64) -> Option<f64> {
        self.stops.iter().find(|p| p.0 <= t && t < p.0 + p.1).map(|p| p.0 + p.1)
    }
}

/// What happened to a machine over the run.
#[derive(Clone, Debug, Default)]
pub struct Trace {
    /// Boundaries passed.
    pub passed: u64,
    /// Holds (boundaries that waited at all), the time held in all and the longest (s).
    pub holds: u64,
    pub held: f64,
    pub longest: f64,
    /// D at each change (s, D), the first the starting D.
    pub d_path: Vec<(f64, usize)>,
    /// Boundaries passed by the end of each whole second.
    pub per_sec: Vec<u64>,
    /// What the lateness says the link needs (`driver::Need::target`), at each change (s, target).
    pub targets: Vec<(f64, Option<usize>)>,
    pub ended: Option<(f64, End)>,
}

impl Trace {
    /// The largest D the machine ran with.
    pub fn d_max(&self) -> usize {
        self.d_path.iter().map(|d| d.1).max().unwrap_or(0)
    }

    /// D in force at `t` s.
    pub fn d_at(&self, t: f64) -> usize {
        self.d_path.iter().rev().find(|d| d.0 <= t).or(self.d_path.first()).map_or(0, |d| d.1)
    }

    /// The first time after `t` s that D was at least `d`.
    pub fn d_reached(&self, t: f64, d: usize) -> Option<f64> {
        if self.d_at(t) >= d {
            return Some(t);
        }
        self.d_path.iter().find(|x| x.0 >= t && x.1 >= d).map(|x| x.0)
    }

    /// Boundaries passed from `a` to `b` s (whole seconds) against the frames due.
    pub fn speed(&self, a: usize, b: usize) -> f64 {
        let f = |s: usize| self.per_sec.get(s).or(self.per_sec.last()).copied().unwrap_or(0);
        (f(b) - f(a)) as f64 / ((b - a) as f64 / FRAME)
    }

    /// The largest target the lateness rule had from `t` s on (None: never measured).
    pub fn target_max_from(&self, t: f64) -> Option<usize> {
        let before = self.targets.iter().rev().find(|x| x.0 < t).and_then(|x| x.1);
        self.targets.iter().filter(|x| x.0 >= t).filter_map(|x| x.1).chain(before).max()
    }

    /// The largest D from `t` s on.
    pub fn d_max_from(&self, t: f64) -> usize {
        self.d_path.iter().filter(|x| x.0 >= t).map(|x| x.1).chain([self.d_at(t)]).max().unwrap_or(0)
    }

    /// The paths of D and of the target as text, for messages.
    pub fn path_text(&self) -> String {
        let tg = self.targets.iter().map(|(t, x)| format!("{}@{t:.1}s", x.map_or("-".into(), |x| x.to_string())));
        format!("D {}; target {}", self.d_text(), tg.collect::<Vec<_>>().join(" "))
    }

    /// The path of D as text, for messages.
    pub fn d_text(&self) -> String {
        self.d_path.iter().map(|(t, d)| format!("{d}@{t:.1}s")).collect::<Vec<_>>().join(" ")
    }
}

/// One simulated machine.
pub struct Mach<E: Endpoint> {
    pub end: E,
    pub plan: Plan,
    pub trace: Trace,
    pub pacer: NetPacer,
    wake: f64,
    started: bool,
    pub gone: bool,
    next_redraw: f64,
}

/// A machine as its pacer drives it.
struct SimRunner<'a, E: Endpoint> {
    end: &'a mut E,
    trace: &'a mut Trace,
    clock: &'a SimClock,
    /// The simulated time of the step, s from the game's start.
    at: f64,
}

impl<E: Endpoint> Runner for SimRunner<'_, E> {
    type Error = std::convert::Infallible;

    fn now(&self) -> std::time::Instant {
        crate::clock::Clock::now(self.clock)
    }

    fn frames(&self) -> u64 {
        self.trace.passed
    }

    fn run_frame(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }

    fn boundary(&mut self) -> Pass {
        let p = self.end.boundary(self.trace.passed + 1);
        if p == Pass::Done {
            let t = &mut *self.trace;
            if let Some(h) = self.end.link().last_wait.map(|d| d.as_secs_f64()).filter(|h| *h >= 0.001) {
                t.holds += 1;
                t.held += h;
                t.longest = t.longest.max(h);
            }
            t.passed += 1;
            let d = self.end.link().delay();
            if t.d_path.last().is_none_or(|x| x.1 != d) {
                t.d_path.push((self.at, d));
            }
            let target = self.end.link().need.target;
            if t.targets.last().is_none_or(|x| x.1 != target) {
                t.targets.push((self.at, target));
            }
        }
        p
    }

    fn pump(&mut self) {
        self.end.pump();
    }

    fn keepalive(&mut self) {
        self.end.keepalive();
    }

    fn take_slip(&mut self) -> Option<Duration> {
        self.end.take_slip()
    }
}

/// N machines on one clock and one network. Its times (the plans', the traces', [`World::now`])
/// count from when the world was made: the game's start, the lobby before it left out.
pub struct World<E: Endpoint> {
    pub clock: Arc<SimClock>,
    pub net: Network,
    pub m: Vec<Mach<E>>,
    t0: f64,
}

impl World<LinkEnd> {
    /// `n` machines through a lobby, each a bare [`LinkEnd`] following `plans[i]`; `setup` shapes
    /// the network first (the lobby runs on it too).
    pub fn link(n: usize, lobby_cfg: &Lobby, plans: Vec<Plan>, setup: impl FnOnce(&Network)) -> World<LinkEnd> {
        let clock = SimClock::new();
        let net = Network::new(clock.clone(), n);
        setup(&net);
        let sessions = lobby(&clock, &net, n, lobby_cfg);
        let ends = sessions.into_iter().map(LinkEnd::new).collect();
        World::new(clock, net, ends, plans)
    }
}

impl<E: Endpoint> World<E> {
    /// The machines `ends` (by host index) following `plans`, from now on the clock.
    pub fn new(clock: Arc<SimClock>, net: Network, ends: Vec<E>, plans: Vec<Plan>) -> World<E> {
        assert_eq!(ends.len(), plans.len());
        let t0 = clock.elapsed().as_secs_f64();
        net.0.lock().unwrap().origin_ms = t0 * 1000.0;
        let m = ends
            .into_iter()
            .zip(plans)
            .map(|(end, plan)| {
                let d = end.link().delay();
                Mach {
                    wake: plan.start.max(0.0),
                    end,
                    plan,
                    trace: Trace { d_path: vec![(0.0, d)], ..Trace::default() },
                    pacer: NetPacer::default(),
                    started: false,
                    gone: false,
                    next_redraw: f64::NEG_INFINITY,
                }
            })
            .collect();
        World { clock, net, m, t0 }
    }

    /// The simulated time since the game started, s.
    pub fn now(&self) -> f64 {
        self.clock.elapsed().as_secs_f64() - self.t0
    }

    /// Run every machine until `t` s.
    pub fn run_until(&mut self, t: f64) {
        // The machine that wakes first (the lowest index first at the same time).
        let next = |m: &[Mach<E>]| {
            m.iter().enumerate().map(|(i, m)| (i, m.wake)).min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
        };
        // A bound on the steps (a broken pacer that asks for the same instant again and again
        // fails here rather than loop and fill memory): far above the 2,000 a second of polls.
        let from = next(&self.m).map_or(t, |x| x.1.min(t));
        let mut left = ((t - from).max(0.0) * 20_000.0 * self.m.len() as f64) as u64 + 10_000;
        while let Some((i, w)) = next(&self.m).filter(|x| x.1 <= t) {
            left = left.checked_sub(1).expect("the simulator stepped without end");
            self.clock.set(at(self.t0 + w));
            self.step(i, w);
        }
        self.clock.set(at(self.t0 + t));
        for m in &mut self.m {
            m.note_second(t);
        }
    }

    fn step(&mut self, i: usize, now: f64) {
        let t0 = self.t0;
        let m = &mut self.m[i];
        m.wake = f64::INFINITY;
        if m.gone || m.trace.ended.is_some() {
            return;
        }
        m.note_second(now);
        if let Some(end) = m.plan.stopped_at(now) {
            // The main thread is stopped: it wakes when the stop ends.
            m.wake = end;
            return;
        }
        if !m.started {
            m.started = true;
            m.end.link_mut().sess.begin();
        }
        if let Some((_, how)) = m.plan.leave.filter(|l| l.0 <= now) {
            if how == Exit::Quit {
                m.end.link_mut().sess.bye("left");
            }
            m.gone = true;
            return;
        }
        let paused = m.plan.paused_at(now).is_some();
        if paused != m.pacer.paused() {
            m.pacer.set_paused(paused);
        }
        let fps = model2::pacing::FPS * m.plan.speed_at(now);
        if fps != m.pacer.fps() {
            m.pacer.set_fps(crate::clock::Clock::now(&*self.clock), fps);
        }
        if now >= m.next_redraw {
            m.next_redraw = now + m.plan.redraw;
            if !paused {
                let passed = m.trace.passed;
                m.end.redraw(now, passed);
            }
        }
        let mut r = SimRunner { end: &mut m.end, trace: &mut m.trace, clock: &self.clock, at: now };
        let Ok(w) = m.pacer.wake(&mut r);
        if let Some(e) = w.end {
            m.trace.ended = Some((now, e));
            return;
        }
        let at = self.clock.since_start(w.at).as_secs_f64() - t0;
        // (A stop due before the next wake begins on time.)
        let stop = m.plan.stops.iter().map(|s| s.0).filter(|s| *s > now).fold(f64::INFINITY, f64::min);
        m.wake = at.max(now).min(m.next_redraw).min(stop);
    }

    /// A digest of every machine's trace and views: two runs of a scenario are the same run
    /// when their digests are.
    pub fn digest(&self) -> u64 {
        let mut h = crate::wire::FNV_START;
        for m in &self.m {
            let t = &m.trace;
            let s = format!("{} {} {:.9} {:?} {:?} {:?}", t.passed, t.holds, t.held, t.d_path, t.per_sec, t.ended);
            h = crate::wire::fnv(h, s.as_bytes());
        }
        h
    }
}

impl<E: Endpoint> Mach<E> {
    fn note_second(&mut self, now: f64) {
        while (self.trace.per_sec.len() as f64) <= now.floor() {
            self.trace.per_sec.push(self.trace.passed);
        }
    }
}

impl World<LinkEnd> {
    /// Every machine still running fed its views by the definition, with the changes of D its
    /// hub knows (the views are checked up to the first drop: a leaver's are checked record by
    /// record by [`Synth`]).
    pub fn check_views(&self) -> Result<(), String> {
        for (i, m) in self.m.iter().enumerate().filter(|(_, m)| !m.gone) {
            let s = &m.end.synth;
            if let Some(w) = s.wrong.first() {
                return Err(format!("machine {i}: {w}"));
            }
            let d0 = m.end.link.sess.params.delay as usize;
            let ch: Vec<(u64, usize)> = m.end.link.hub.changes().iter().map(|c| (c.from, c.d)).collect();
            // The definition, boundary by boundary (one pass, not `reference_view` per boundary).
            let mut vf = 0u64;
            let mut x = 0u64;
            for &(b, v) in &s.views {
                while x < b {
                    x += 1;
                    let d = ch.iter().rev().find(|c| c.0 <= x).map_or(d0, |c| c.1) as u64;
                    let r = (x + 1).saturating_sub(d);
                    vf = if ch.iter().any(|c| c.0 <= x) { vf.max(r) } else { r };
                }
                if v != vf {
                    return Err(format!("machine {i}: boundary {b} saw frame {v}, the definition says {vf}"));
                }
            }
            let n = s.views.len() as u64;
            if n != m.trace.passed || s.views.iter().enumerate().any(|(k, v)| v.0 != k as u64 + 1) {
                return Err(format!("machine {i}: not one pass per boundary ({n} views, {} passed)", m.trace.passed));
            }
        }
        Ok(())
    }
}
