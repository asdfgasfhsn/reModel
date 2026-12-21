//! A running session: the hosts' records of each frame carried between
//! them over UDP (a mesh: every host talks to every other), with
//! acknowledgements, redundancy, state checks, liveness and a clean end.
//!
//! What a packet carries: every record the sender has made that the
//! receiver has not yet said it holds, oldest first (`acks` says what is
//! held), so a lost packet is repaired by the next one with nothing to
//! ask for; the sender's hashes of the last few checkpoint frames; and the
//! acknowledgements. A packet is sent when a record is made, when one is
//! unacknowledged for a while, and now and then as a heartbeat.
//!
//! **A host that leaves** (a goodbye, or silence for the timeout) does not end
//! the session: the others agree on its *drop frame* F, the newest frame of
//! its records any of them holds, and carry on with its records from F + 1
//! synthesised by the hub (`LinkHub::leave`: repeats of frame F's). Each
//! survivor reports what it holds of the leaver's records the moment it
//! notices (and takes no more of them), the reports ride in every data packet
//! (gossiped). One host agrees F, the lowest-numbered one still in the session
//! (its *agreer*): F is the largest report of the hosts still in, once every one
//! of them has reported, and it rides in every data packet from then on, the
//! others taking it as it comes (two hosts that each settled on the reports they
//! had could settle two frames when two players left close together). A survivor
//! that lacks records up to F gets them from one that has them (`kind::RELAY`). Nothing is consumed beyond F: a survivor cannot have
//! passed a boundary that needed a record it did not hold. The argument and
//! the limits are in docs/hw/link-board.md section 12.3.

use crate::late::Lateness;
use crate::net::Net;
use crate::wire::*;
use model2::link::NodeRec;
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

/// How long before an unacknowledged record is sent again.
const RESEND: Duration = Duration::from_millis(12);
/// How long a received record waits for a packet of ours to carry its acknowledgement.
const ACK_DELAY: Duration = Duration::from_millis(6);
const HEARTBEAT: Duration = Duration::from_millis(100);
const PING_EVERY: Duration = Duration::from_millis(500);
/// Frames of records kept behind the newest, as bases for the deltas.
const RETAIN: u64 = 256;
/// The record of a node that left before it made one (drop frame 0): its board never started.
static NOT_STARTED: NodeRec = NodeRec { started: false, master: false, start_frame: 0, tx: Vec::new(), change: None };
/// How long a peer that has not been heard from at all since the game started may stay silent
/// before it counts as gone (its game may be loading), where a peer heard from has the timeout.
pub const START_GRACE: Duration = Duration::from_secs(30);
/// The silence after which a peer is dropped, in the player and by default in the tools: 12 s.
/// A tester's host (issue #45) froze 5.5 to 6.2 s with the process alive and was dropped by a 5 s
/// timeout it just missed; earlier rounds' pauses were 0.15 to 2.2 s. Twice the longest freeze
/// seen rides out a hitch of that kind; a machine that has really gone costs the others a
/// 12 s wait (they show "Waiting for it" with the seconds meanwhile), once.
pub const SILENCE_TIMEOUT: Duration = Duration::from_secs(12);

/// A host that has left, and how the survivors are agreeing its drop frame.
#[derive(Clone, Debug)]
struct Dep {
    /// What each host reported holding of this host's records when it noticed the leave.
    reports: Vec<Option<u64>>,
    /// What this host held then (its own report).
    mine: u64,
    /// The agreed drop frame, and when it was agreed.
    decided: Option<u64>,
    decided_at: Option<Instant>,
    /// It went silent (or another host said so), it did not say goodbye: it may still be running
    /// (a frozen game that wakes up), and is told it was dropped ([`DROPPED`]).
    lost: bool,
    /// This host's own liveness check timed it out, after this long a silence: what it tells the
    /// dropped host. None: another host said so (the reason then says no more than that).
    silent: Option<Duration>,
}

/// What a BYE's reason starts with when a host is telling another that the session carried on
/// without it: the others lost it (it was silent for the timeout) and dropped it. It stays a
/// BYE of the protocol (a reason is free text), so no version of the protocol changes; a
/// host that is told this and has no one left ends with [`End::Dropped`].
pub const DROPPED: &str = "dropped: ";
/// The most often a dropped host that keeps sending is told it was dropped.
const DROPPED_EVERY: Duration = Duration::from_millis(500);

/// What happened that the driver must act on.
#[derive(Debug)]
pub enum Event {
    /// A record from another host's node, validated.
    Rec { node: usize, frame: u64, rec: NodeRec },
    /// Host `host` has left (`lost`: it went silent rather than said goodbye) and
    /// its drop frame is not agreed yet.
    Left { host: usize, name: String, lost: bool },
    /// The drop frame of host `host` is agreed: its records from `frame + 1` are synthesised.
    Dropped { host: usize, frame: u64 },
}

/// How the session ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    /// A host stopped the session for an error (a state mismatch) and said so.
    Left { host: usize, name: String, reason: String },
    /// The checkpoint hashes differ.
    Desync { frame: u64, ours: u64, theirs: u64, host: usize, name: String },
    /// The host aborted the setup.
    Aborted(String),
    /// The others carried on without this machine: it went silent for their timeout (a frozen
    /// game, a link that was down) and they dropped it, then it was told so by the last of them.
    Dropped(String),
}

impl std::fmt::Display for End {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            End::Left { name, reason, .. } if reason.is_empty() || reason == "left" => write!(f, "{name} left"),
            End::Left { name, reason, .. } => write!(f, "{name} left: {reason}"),
            End::Desync { frame, ours, theirs, name, .. } => {
                write!(f, "out of sync with {name} at frame {frame}: our state hash {ours:016x}, theirs {theirs:016x}")
            }
            End::Aborted(s) => write!(f, "session aborted: {s}"),
            End::Dropped(why) => write!(
                f,
                "the other players carried on without this machine ({why}); they dropped it and this game cannot rejoin"
            ),
        }
    }
}

/// One live peer as it reports itself ([`Session::peer_views`]).
#[derive(Clone, Copy, Debug)]
pub struct PeerView {
    pub host: usize,
    /// The share of its boundaries (percent) it says it held over the last few seconds.
    pub held_pct: u8,
    /// The newest frame it says it made (as of its last packet: a one-way delay old).
    pub latest: u64,
    pub rtt_ms: Option<f32>,
    pub one_way_p95: Option<f32>,
    /// Its game is paused (it says so).
    pub paused: bool,
    /// Its frames made against frames due, percent, if it says.
    pub made_pct: Option<u8>,
    /// The longest stop of its game of the last few seconds, s, if it had one (`wire::Data::stopped`).
    pub stopped_s: Option<f64>,
    /// By host, the half-sum of lateness of the peer's pair with that host, quarter frames (`wire::Data::late`).
    pub late: [i8; MAX_HOSTS],
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub bytes_tx: u64,
    pub bytes_rx: u64,
    pub pkts_tx: u64,
    pub pkts_rx: u64,
    /// Datagrams dropped as malformed or out of place.
    pub bad: u64,
    /// Records received again (duplicates, resends).
    pub dup_recs: u64,
    pub lost_by_fault: u64,
    /// Checkpoints compared and found equal.
    pub checks_ok: u64,
    /// Records of a departed host sent to another survivor, and received from one.
    pub relayed_tx: u64,
    pub relayed_rx: u64,
    /// Datas sent again by the resend timer (records not acknowledged within `RESEND`).
    /// On a link with a round trip over that, every record is sent twice or more, so a
    /// count says little there.
    pub resends: u64,
}

struct Peer {
    addr: SocketAddr,
    /// What the peer says it holds of ours: records of all our nodes up to this frame.
    acked: u64,
    last_send: Instant,
    last_heard: Instant,
    /// Anything has been heard from the peer since the session began. Until then the peer may
    /// still be loading its game (seconds on a slow machine), so it gets `START_GRACE`, not the timeout.
    heard: bool,
    /// A record of the peer's arrived and its acknowledgement is owed since this time.
    owe_ack: Option<Instant>,
    /// A record of ours the peer has not been sent yet.
    fresh: bool,
    rtt_ms: Option<f32>,
    /// The last round trips measured (raw), for the panel's percentile (the delay follows the
    /// records' lateness, not the pings).
    rtts: std::collections::VecDeque<f32>,
    /// The share of its boundaries (percent, last few seconds) the peer says it held.
    held_pct: u8,
    /// The newest frame the peer has said it made.
    latest: u64,
    /// What it says of itself besides (`wire::Data`).
    paused: bool,
    made_pct: u8,
    stopped: u16,
    late: [i8; MAX_HOSTS],
    worst: [i8; MAX_HOSTS],
    last_ping: Instant,
    /// What the peer says it holds of each host's records (frames up to).
    holds: Vec<u64>,
    last_relay: Instant,
    /// The peer's checkpoint hashes not yet compared, and the frames already compared.
    hashes: BTreeMap<u64, u64>,
    compared: std::collections::BTreeSet<u64>,
}

impl Peer {
    /// The 95th percentile of the one-way delay (half the round trip, ms) over the last
    /// round trips, if there are at least 8.
    fn one_way_p95(&self) -> Option<f32> {
        (self.rtts.len() >= 8).then(|| {
            let mut v: Vec<f32> = self.rtts.iter().copied().collect();
            v.sort_by(|a, b| a.total_cmp(b));
            v[((v.len() as f32 * 0.95).ceil() as usize).clamp(1, v.len()) - 1] / 2.0
        })
    }
}

pub struct Session {
    pub net: Net,
    /// How long a peer not heard from at all may be silent (see `START_GRACE`); tests shorten it.
    pub grace: Duration,
    pub me: usize,
    names: Vec<String>,
    pub params: Params,
    /// The game's frames a second (`Config::fps`): what its frames, D and the lateness are counted in.
    pub fps: f64,
    peers: Vec<Option<Peer>>,
    nodes_of: Vec<Vec<usize>>,
    n: usize,
    /// Every node's records by frame (ours until acknowledged by all, the others' recent ones).
    store: Vec<BTreeMap<u64, NodeRec>>,
    /// Per node, the frame up to which its records are all held.
    contig: Vec<u64>,
    /// Our newest published frame.
    latest: u64,
    /// The session host's range for an adaptive D (None: D stays as agreed at the start).
    pub adaptive: Option<(usize, usize)>,
    /// This host's share of held boundaries (percent over the last few seconds, every hold), sent
    /// with every data packet so the session host can see a stall that only this side suffers.
    pub held_pct: u8,
    /// This host's frames made against frames due, percent (`wire::MADE_UNKNOWN`: not measured),
    /// whether its game is paused, and by host the half-sum of lateness of this host's pair with it
    /// (`wire::LATE_UNKNOWN`: not measured): sent with every data packet (`wire::Data`).
    pub made_pct: u8,
    pub paused: bool,
    /// The longest stop of this host's game of the last few seconds (`wire::Data::stopped`).
    pub stopped: u16,
    pub late: Vec<i8>,
    /// By host, the largest half-sum of the last 5 s of this host's pair with it (`wire::Data::worst`).
    pub worst: Vec<i8>,
    /// The stamps and samples `late` and `worst` are made from (`late::Lateness`).
    pub lateness: Lateness,
    /// When the socket was last read empty, and that time as of the read in progress: a record
    /// taken now arrived after it, so it is stamped as arriving then (the earliest it can have
    /// come), not when this machine got round to reading (after a frame's emulation, say).
    drained_at: Option<Instant>,
    seen_from: Option<Instant>,
    ours: BTreeMap<u64, u64>,
    recent: Vec<(u64, u64)>,
    epoch: Instant,
    pub end: Option<End>,
    pub stats: Stats,
    bye_sent: bool,
    /// Per host, whether it has left and the agreement of its drop frame.
    dep: Vec<Option<Dep>>,
    /// Test switch: behave as 0.21.2 does (send no dropped notices, take none, answer the pings of
    /// hosts dropped), to run mixed-version sessions in the simulator.
    #[doc(hidden)]
    pub old: bool,
    /// Per host dropped as lost, when it was last told so.
    told: Vec<Option<Instant>>,
    /// Per host, what it said when it told this one that the session carried on without it.
    told_by: Vec<Option<String>>,
    /// Events raised outside `pump`'s receive loop, returned by the next `pump`.
    queued: Vec<Event>,
    /// Checkpoint frames waiting for a drop frame to be agreed.
    pending_cp: std::collections::BTreeSet<u64>,
}

impl Session {
    /// Host `h`'s name as shown (players sharing a name are told apart).
    pub fn name_of(&self, h: usize) -> String {
        self.names.get(h).cloned().unwrap_or_else(|| format!("player {}", h + 1))
    }

    /// The hosts' names as shown, by host.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// A session of `params` as host `me`, on `net`, with the other hosts at `addrs`
    /// (indexed by host; ours is ignored), of a game that runs `fps` frames a second.
    pub fn new(net: Net, me: usize, params: Params, addrs: Vec<SocketAddr>, fps: f64) -> Session {
        let now = net.clock.now();
        let n = params.nodes();
        let nodes_of: Vec<Vec<usize>> =
            params.hosts.iter().map(|h| h.nodes.iter().map(|&x| x as usize).collect()).collect();
        let peers = addrs
            .into_iter()
            .enumerate()
            .map(|(h, addr)| {
                (h != me).then_some(Peer {
                    addr,
                    acked: 0,
                    last_send: now - Duration::from_secs(1),
                    last_heard: now,
                    heard: false,
                    owe_ack: None,
                    fresh: false,
                    rtt_ms: None,
                    rtts: Default::default(),
                    held_pct: 0,
                    latest: 0,
                    paused: false,
                    made_pct: MADE_UNKNOWN,
                    stopped: 0,
                    late: [LATE_UNKNOWN; MAX_HOSTS],
                    worst: [LATE_UNKNOWN; MAX_HOSTS],
                    last_ping: now,
                    holds: vec![0; 8],
                    last_relay: now,
                    hashes: BTreeMap::new(),
                    compared: Default::default(),
                })
            })
            .collect();
        let n_hosts = params.hosts.len();
        let names = crate::names::display_names(&params.hosts.iter().map(|h| h.name.clone()).collect::<Vec<_>>());
        let adaptive = params.auto.map(|(lo, hi)| (lo as usize, hi as usize));
        let lateness = Lateness::new(n_hosts, me, params.profile, 1000.0 / fps);
        Session {
            net,
            grace: START_GRACE,
            me,
            names,
            params,
            fps,
            peers,
            nodes_of,
            n,
            store: vec![BTreeMap::new(); n],
            contig: vec![0; n],
            latest: 0,
            held_pct: 0,
            made_pct: MADE_UNKNOWN,
            paused: false,
            stopped: 0,
            late: (0..n_hosts).map(|h| if h == me { 0 } else { LATE_UNKNOWN }).collect(),
            worst: (0..n_hosts).map(|h| if h == me { 0 } else { LATE_UNKNOWN }).collect(),
            lateness,
            drained_at: None,
            seen_from: None,
            adaptive,
            ours: BTreeMap::new(),
            recent: Vec::new(),
            epoch: now,
            end: None,
            stats: Stats::default(),
            bye_sent: false,
            dep: vec![None; n_hosts],
            old: false,
            told: vec![None; n_hosts],
            told_by: vec![None; n_hosts],
            queued: Vec::new(),
            pending_cp: Default::default(),
        }
    }

    /// The nodes this host runs.
    pub fn local_nodes(&self) -> &[usize] {
        &self.nodes_of[self.me]
    }

    /// The round trip to each other host in milliseconds (None until measured).
    pub fn rtts(&self) -> Vec<Option<f32>> {
        self.peers.iter().map(|p| p.as_ref().and_then(|p| p.rtt_ms)).collect()
    }

    /// The largest measured round trip to a host still in (one that left is no longer waited for).
    pub fn worst_rtt(&self) -> Option<f32> {
        self.rtts()
            .into_iter()
            .enumerate()
            .filter(|(h, _)| self.dep[*h].is_none())
            .filter_map(|(_, r)| r)
            .fold(None, |a: Option<f32>, b| Some(a.map_or(b, |a| a.max(b))))
    }

    /// The 95th percentile of the one-way delay (half the round trip, ms) to the slowest
    /// live peer over the last 40 pings, if there are at least 8 samples.
    pub fn one_way_p95(&self) -> Option<f32> {
        (0..self.peers.len())
            .filter(|&h| self.dep[h].is_none())
            .filter_map(|h| self.peers[h].as_ref())
            .filter_map(Peer::one_way_p95)
            .fold(None, |a: Option<f32>, b| Some(a.map_or(b, |a| a.max(b))))
    }

    /// The largest held share any live peer reports (percent).
    pub fn peer_held_pct(&self) -> u8 {
        (0..self.peers.len())
            .filter(|&h| self.dep[h].is_none())
            .filter_map(|h| self.peers[h].as_ref())
            .map(|p| p.held_pct)
            .max()
            .unwrap_or(0)
    }

    /// A live peer says its game is paused.
    pub fn peer_paused(&self) -> bool {
        (0..self.peers.len())
            .filter(|&h| self.dep[h].is_none())
            .filter_map(|h| self.peers[h].as_ref())
            .any(|p| p.paused)
    }

    /// What each live peer reports, for the panel: its held share, the newest frame it
    /// says it made, the round trip to it (ms, the latest, and the 95th percentile of the
    /// one-way delay once there are samples).
    pub fn peer_views(&self) -> Vec<PeerView> {
        (0..self.peers.len())
            .filter(|&h| self.dep[h].is_none())
            .filter_map(|h| {
                let p = self.peers[h].as_ref()?;
                let one_way_p95 = p.one_way_p95();
                Some(PeerView {
                    host: h,
                    held_pct: p.held_pct,
                    latest: p.latest,
                    rtt_ms: p.rtt_ms,
                    one_way_p95,
                    paused: p.paused,
                    made_pct: (p.made_pct != MADE_UNKNOWN).then_some(p.made_pct),
                    stopped_s: (p.stopped > 0).then(|| f64::from(p.stopped) / 100.0),
                    late: p.late,
                })
            })
            .collect()
    }

    /// By host, its lateness row (`wire::Data::late`): ours as measured, a peer's as it last
    /// sent it; None for a host that has left.
    pub fn late_rows(&self) -> Vec<Option<Vec<i8>>> {
        self.rows(&self.late, |p| &p.late)
    }

    /// By host, its row of the largest recent half-sums (`wire::Data::worst`), as
    /// [`Session::late_rows`].
    pub fn worst_rows(&self) -> Vec<Option<Vec<i8>>> {
        self.rows(&self.worst, |p| &p.worst)
    }

    fn rows(&self, mine: &[i8], theirs: impl Fn(&Peer) -> &[i8; MAX_HOSTS]) -> Vec<Option<Vec<i8>>> {
        let n = self.dep.len();
        (0..n)
            .map(|h| {
                if h == self.me {
                    Some(mine.to_vec())
                } else if self.dep[h].is_some() {
                    None
                } else {
                    self.peers[h].as_ref().map(|p| theirs(p)[..n].to_vec())
                }
            })
            .collect()
    }

    /// Our newest published frame.
    pub fn latest(&self) -> u64 {
        self.latest
    }

    /// Records this host holds of its own nodes (kept for resends and the state checks).
    pub fn stored(&self) -> usize {
        self.nodes_of[self.me].iter().map(|&n| self.store[n].len()).sum()
    }

    pub fn peers(&self) -> usize {
        self.peers.iter().flatten().count()
    }

    /// The other hosts still in the session.
    pub fn live_peers(&self) -> usize {
        (0..self.peers.len()).filter(|&h| self.peers[h].is_some() && self.dep[h].is_none()).count()
    }

    /// Whether every other host has left: this host plays on alone.
    pub fn alone(&self) -> bool {
        self.peers() > 0 && self.live_peers() == 0
    }

    /// The agreed drop frame of host `h`, once it has left and the survivors agree.
    pub fn drop_frame(&self, h: usize) -> Option<u64> {
        self.dep.get(h)?.as_ref()?.decided
    }

    /// The nodes host `h` runs.
    /// How many hosts (machines) are in the session, this one included.
    pub fn hosts(&self) -> usize {
        self.peers.len()
    }

    pub fn nodes_of_host(&self, h: usize) -> &[usize] {
        &self.nodes_of[h]
    }

    /// The lowest frame every host still in the session has acknowledged of ours.
    pub fn acked_by_all(&self) -> u64 {
        (0..self.peers.len())
            .filter(|&h| self.dep[h].is_none())
            .filter_map(|h| self.peers[h].as_ref())
            .map(|p| p.acked)
            .min()
            .unwrap_or(self.latest)
    }

    /// Our record of local node `node` at `frame`, made at the frame boundary.
    pub fn publish(&mut self, node: usize, frame: u64, rec: NodeRec) {
        self.store[node].insert(frame, rec);
        for p in self.peers.iter_mut().flatten() {
            p.fresh = true;
        }
        if node == *self.nodes_of[self.me].last().unwrap() {
            self.latest = self.latest.max(frame);
            let now = self.now();
            self.lateness.publish(frame, now);
            self.late = self.lateness.row();
            self.worst = self.lateness.worst_row();
        }
        self.advance(node);
        self.checkpoint(frame);
        // Alone, nothing arrives to prune after (proto-5: every record was kept, about 120 MB an hour).
        self.prune();
    }

    fn advance(&mut self, node: usize) {
        while self.store[node].contains_key(&(self.contig[node] + 1)) {
            self.contig[node] += 1;
        }
    }

    /// What this host holds of `host`'s nodes: the frame up to which all are held.
    fn held_of(&self, host: usize) -> u64 {
        self.nodes_of[host].iter().map(|&n| self.contig[n]).min().unwrap_or(0)
    }

    /// If every node's record of checkpoint `frame` is held, hash it and compare.
    fn checkpoint(&mut self, frame: u64) {
        let every = self.params.check_every as u64;
        if every == 0 || !frame.is_multiple_of(every) || self.ours.contains_key(&frame) {
            return;
        }
        // A node that has left: its records after the drop frame are repeats of that frame's.
        let mut drops: Vec<(usize, u64)> = Vec::new();
        let mut recs: Vec<Option<&NodeRec>> = Vec::new();
        let mut waits = false;
        for i in 0..self.n {
            match self.dep[self.host_of_node(i)].as_ref() {
                Some(Dep { decided: Some(f), .. }) if frame > *f => {
                    drops.push((i, *f));
                    recs.push(if *f == 0 { Some(&NOT_STARTED) } else { self.store[i].get(f) });
                }
                // Left, the drop frame not agreed: only a frame this host holds is certainly real.
                Some(Dep { decided: None, mine, .. }) if frame > *mine => waits = true,
                _ => recs.push(self.store[i].get(&frame)),
            }
        }
        if waits || recs.iter().any(|r| r.is_none()) {
            if self.dep.iter().any(|d| d.is_some()) && self.pending_cp.len() < 64 {
                self.pending_cp.insert(frame);
            }
            return;
        }
        let mut h = hash_recs(&recs.into_iter().flatten().collect::<Vec<_>>());
        // The drop events are part of the state check: hosts that disagree on a drop frame differ.
        for (node, f) in drops {
            h = fnv(h, &[0xd7, node as u8]);
            h = fnv(h, &f.to_le_bytes());
        }
        self.pending_cp.remove(&frame);
        self.ours.insert(frame, h);
        self.recent.push((frame, h));
        if self.recent.len() > MAX_HASHES {
            self.recent.remove(0);
        }
        self.compare(frame);
        if self.ours.len() > 64 {
            let first = *self.ours.keys().next().unwrap();
            self.ours.remove(&first);
        }
    }

    /// Checkpoints that waited for a drop frame or a relayed record.
    fn retry_checkpoints(&mut self) {
        let frames: Vec<u64> = self.pending_cp.iter().copied().collect();
        for f in frames {
            self.checkpoint(f);
        }
    }

    fn host_of_node(&self, node: usize) -> usize {
        self.nodes_of.iter().position(|ns| ns.contains(&node)).unwrap_or(0)
    }

    fn compare(&mut self, frame: u64) {
        let Some(&ours) = self.ours.get(&frame) else { return };
        for h in 0..self.peers.len() {
            // A host that has left no longer takes part in the check.
            if self.dep[h].is_some() {
                continue;
            }
            let theirs = self.peers[h].as_ref().and_then(|p| p.hashes.get(&frame)).copied();
            if let Some(theirs) = theirs {
                if theirs != ours {
                    let name = self.name_of(h);
                    self.finish(End::Desync { frame, ours, theirs, host: h, name });
                    return;
                }
                self.stats.checks_ok += 1;
                if let Some(p) = self.peers[h].as_mut() {
                    p.hashes.remove(&frame);
                    p.compared.insert(frame);
                    if p.compared.len() > 64 {
                        let first = *p.compared.iter().next().unwrap();
                        p.compared.remove(&first);
                    }
                }
            }
        }
    }

    /// End the session with `end`, telling the others why.
    fn finish(&mut self, end: End) {
        if self.end.is_some() {
            return;
        }
        let reason = match &end {
            End::Desync { .. } => end.to_string(),
            _ => String::new(),
        };
        if !reason.is_empty() {
            self.bye(&reason);
        }
        self.end = Some(end);
    }

    /// Tell every other host that this one is leaving (sent a few times, as
    /// datagrams can be lost), without the fault injection.
    pub fn bye(&mut self, reason: &str) {
        if self.bye_sent {
            return;
        }
        self.bye_sent = true;
        let mut w = Writer::new(kind::BYE);
        w.u32(self.params.session).u8(self.me as u8).str(reason);
        for (h, p) in self.peers.iter().enumerate() {
            let Some(p) = p else { continue };
            if self.dep[h].is_some() {
                continue;
            }
            for _ in 0..3 {
                self.net.send_unshaped(p.addr, &w.0);
            }
        }
    }

    fn now_ms(&self) -> u32 {
        (self.now() - self.epoch).as_millis() as u32
    }

    /// The time on this session's clock.
    pub fn now(&self) -> Instant {
        self.net.clock.now()
    }

    /// Do what is due: read what arrived, send what should go, check the
    /// others are alive. Call often (every frame and while stalled).
    pub fn pump(&mut self) -> Vec<Event> {
        let mut events = std::mem::take(&mut self.queued);
        self.net.flush();
        let now = self.now();
        self.seen_from = self.drained_at;
        while let Some((bytes, from)) = self.net.recv() {
            self.receive(&bytes, from, &mut events);
        }
        self.drained_at = Some(now);
        if self.end.is_none() {
            self.liveness();
            self.send_due();
        }
        events.append(&mut self.queued);
        self.stats.bytes_tx = self.net.bytes_tx;
        self.stats.bytes_rx = self.net.bytes_rx;
        self.stats.pkts_tx = self.net.pkts_tx;
        self.stats.pkts_rx = self.net.pkts_rx;
        self.stats.lost_by_fault = self.net.lost_by_fault;
        events
    }

    /// Something arrived from host `h`: it is alive.
    fn hear(&mut self, h: usize) -> Option<()> {
        let now = self.now();
        let p = self.peers[h].as_mut()?;
        p.last_heard = now;
        p.heard = true;
        Some(())
    }

    /// The game is up and about to run its first frame: a peer not heard from yet is timed from
    /// now, not from when the session was agreed (the game's load time is not silence).
    pub fn begin(&mut self) {
        let now = self.now();
        for p in self.peers.iter_mut().flatten().filter(|p| !p.heard) {
            p.last_heard = now;
        }
    }

    fn liveness(&mut self) {
        let timeout = Duration::from_millis(self.params.timeout_ms as u64);
        let now = self.now();
        // Records of a leaver that no player left holds (a second player lost before it could relay
        // them): the game cannot go on, and says so instead of waiting for ever.
        for lv in 0..self.dep.len() {
            if let Some(Dep { decided: Some(f), decided_at: Some(at), .. }) = &self.dep[lv] {
                if self.held_of(lv) < *f && now - *at > timeout * 3 {
                    let name = self.name_of(lv);
                    return self.finish(End::Aborted(format!(
                        "the records of {name} up to frame {f} are lost (no player left has them)"
                    )));
                }
            }
        }
        for h in 0..self.peers.len() {
            if self.dep[h].is_some() {
                continue;
            }
            if let Some(p) = &self.peers[h] {
                let limit = if p.heard { timeout } else { timeout.max(self.grace) };
                if now - p.last_heard > limit {
                    self.depart_for(h, true, Some(limit));
                }
            }
        }
    }

    /// Host `h` has left (said goodbye, or `lost`: went silent, or another host says so): note what
    /// this host holds of its records, take no more of them, and start agreeing the drop frame.
    fn depart(&mut self, h: usize, lost: bool) {
        self.depart_for(h, lost, None);
    }

    /// [`Session::depart`], `silent`: this host's own timeout (the silence it waited) that did it.
    fn depart_for(&mut self, h: usize, lost: bool, silent: Option<Duration>) {
        if h == self.me || h >= self.dep.len() || self.dep[h].is_some() || self.peers[h].is_none() {
            return;
        }
        let mine = self.held_of(h);
        let mut reports = vec![None; self.dep.len()];
        reports[self.me] = Some(mine);
        self.dep[h] = Some(Dep { reports, mine, decided: None, decided_at: None, lost, silent });
        // What the leaver told this host (that it was dropped) is no longer news.
        self.told_by[h] = None;
        self.lateness.forget(h);
        // What the leaver sent that was not compared is not compared now.
        if let Some(p) = self.peers[h].as_mut() {
            p.hashes.clear();
        }
        let name = self.name_of(h);
        self.queued.push(Event::Left { host: h, name, lost });
        self.tell_dropped(h);
        self.settle();
        self.check_dropped();
    }

    /// Every host still in the session (there is one) has said it dropped this machine: the
    /// others carried on without it, and it ends so, with what they said.
    fn check_dropped(&mut self) {
        let live: Vec<usize> =
            (0..self.peers.len()).filter(|&h| self.peers[h].is_some() && self.dep[h].is_none()).collect();
        if live.is_empty() || !live.iter().all(|&h| self.told_by[h].is_some()) {
            return;
        }
        if let Some(why) = live.iter().find_map(|&h| self.told_by[h].clone()) {
            self.finish(End::Dropped(why));
        }
    }

    /// Tell host `h`, which this host has dropped as lost, that it was (a BYE, not more often than
    /// [`DROPPED_EVERY`]): if its game was only frozen and wakes up, it says so instead of
    /// waiting for records that will never come.
    fn tell_dropped(&mut self, h: usize) {
        if self.old {
            return;
        }
        if !self.dep[h].as_ref().is_some_and(|d| d.lost) {
            return;
        }
        let now = self.now();
        if self.told[h].is_some_and(|t| now.saturating_duration_since(t) < DROPPED_EVERY) {
            return;
        }
        self.told[h] = Some(now);
        let Some(p) = &self.peers[h] else { return };
        // What is true: this host's own timeout (the silence it waited, the 30 s a machine not
        // heard from at all gets included), or only that another player lost its connection.
        let why = match self.dep[h].as_ref().and_then(|d| d.silent) {
            Some(d) => format!("nothing heard from it for {:.0} s", d.as_secs_f64().round()),
            None => "another player lost its connection to it".to_string(),
        };
        let mut w = Writer::new(kind::BYE);
        w.u32(self.params.session).u8(self.me as u8).str(&format!("{DROPPED}{why}"));
        self.net.send_unshaped(p.addr, &w.0);
    }

    /// The host that agrees drop frames: the lowest-numbered one still in the session as this host
    /// sees it (this one included).
    fn agreer(&self) -> usize {
        (0..self.dep.len())
            .find(|&h| h == self.me || (self.peers[h].is_some() && self.dep[h].is_none()))
            .unwrap_or(self.me)
    }

    /// As the agreer, agree every drop frame whose reports are all in: once every host still in the
    /// session has reported, the largest of their reports. A host that has left since does not
    /// count, whether or not its report came: it consumes nothing more, and only the hosts still in
    /// must not have passed F (proto-4: counting what had come of it settled two frames).
    fn settle(&mut self) {
        if self.agreer() != self.me {
            return;
        }
        let now = self.now();
        for p in 0..self.dep.len() {
            let Some(d) = self.dep[p].as_ref() else { continue };
            if d.decided.is_some() {
                continue;
            }
            let live: Vec<usize> = (0..self.dep.len()).filter(|&k| k != p && self.dep[k].is_none()).collect();
            if !live.iter().all(|&k| d.reports[k].is_some()) {
                continue;
            }
            let f = live.iter().filter_map(|&k| d.reports[k]).max().unwrap_or(0);
            self.decide(p, f, now);
        }
    }

    /// The drop frame of host `p` is `f` (agreed here, or by the agreer).
    fn decide(&mut self, p: usize, f: u64, now: Instant) {
        let Some(d) = self.dep[p].as_mut() else { return };
        if d.decided.is_some() {
            return;
        }
        (d.decided, d.decided_at) = (Some(f), Some(now));
        self.queued.push(Event::Dropped { host: p, frame: f });
        self.retry_checkpoints();
    }

    fn send_due(&mut self) {
        let now = self.now();
        for h in 0..self.peers.len() {
            if self.peers[h].is_none() || self.dep[h].is_some() {
                continue;
            }
            for lv in 0..self.dep.len() {
                self.relay_due(h, lv);
            }
            let Some(p) = &self.peers[h] else { continue };
            let unacked = p.acked < self.latest;
            let due = (unacked && (p.fresh || now.duration_since(p.last_send) >= RESEND))
                || p.owe_ack.is_some_and(|t| now.duration_since(t) >= ACK_DELAY)
                || now.duration_since(p.last_send) >= HEARTBEAT;
            if due {
                if unacked && !p.fresh && now.duration_since(p.last_send) >= RESEND {
                    self.stats.resends += 1;
                }
                self.send_data(h);
            }
            let t = self.now_ms();
            let Some(p) = &mut self.peers[h] else { continue };
            if now.duration_since(p.last_ping) >= PING_EVERY {
                p.last_ping = now;
                let to = p.addr;
                let mut w = Writer::new(kind::PING);
                w.u32(self.params.session).u8(self.me as u8).u32(t);
                self.net.send(to, &w.0);
            }
        }
    }

    /// Send survivor `h` the records of the departed host `lv` it lacks, up to the drop frame, if we hold them.
    fn relay_due(&mut self, h: usize, lv: usize) {
        let Some(f) = self.dep[lv].as_ref().and_then(|d| d.decided) else { return };
        let (holds, last) = {
            let p = self.peers[h].as_ref().unwrap();
            (p.holds[lv], p.last_relay)
        };
        let upto = self.held_of(lv).min(f);
        let now = self.now();
        if holds >= upto || now - last < RESEND {
            return;
        }
        let block = self.params.block as usize;
        let zeros = vec![0u8; block];
        let mut w = Writer::new(kind::RELAY);
        w.u32(self.params.session).u8(self.me as u8).u8(lv as u8).u64(holds + 1);
        let count_at = w.0.len();
        w.u8(0);
        let mut count = 0u8;
        let mut fr = holds + 1;
        while fr <= upto && (count as usize) < MAX_FRAMES {
            let mark = w.0.len();
            let mut ok = true;
            for &node in &self.nodes_of[lv] {
                let Some(rec) = self.store[node].get(&fr) else {
                    ok = false;
                    break;
                };
                let base = if fr == 1 {
                    Some(zeros.as_slice())
                } else {
                    self.store[node].get(&(fr - 1)).map(|r| r.tx.as_slice()).filter(|t| t.len() == block)
                };
                encode_rec(&mut w, rec, base.unwrap_or(&zeros), block);
            }
            if !ok || w.0.len() > MAX_PACKET - 200 && count > 0 {
                w.0.truncate(mark);
                break;
            }
            count += 1;
            fr += 1;
        }
        if count == 0 {
            return;
        }
        w.0[count_at] = count;
        self.stats.relayed_tx += count as u64;
        let p = self.peers[h].as_mut().unwrap();
        p.last_relay = now;
        let to = p.addr;
        self.net.send(to, &w.0);
    }

    /// Send peer `h` every record of ours it has not acknowledged (as many as fit), with acks and hashes.
    fn send_data(&mut self, h: usize) {
        let mut w = Writer::new(kind::DATA);
        let acked = self.peers[h].as_ref().unwrap().acked;
        let hosts = self.peers.len();
        // The leave reports this host knows (its own and those gossiped to it), and the drop frames agreed.
        let (mut reports, mut drops) = (Vec::new(), Vec::new());
        for (p, d) in self.dep.iter().enumerate() {
            let Some(d) = d else { continue };
            reports.extend(d.reports.iter().enumerate().filter_map(|(k, r)| Some((p as u8, k as u8, (*r)?))));
            drops.extend(d.decided.map(|f| (p as u8, f)));
        }
        let first = acked + 1;
        let stamps = self.lateness.take_stamps(h, self.latest);
        Data {
            session: self.params.session,
            me: self.me as u8,
            latest: self.latest,
            held_pct: self.held_pct.min(100),
            made_pct: self.made_pct,
            flags: if self.paused { FLAG_PAUSED } else { 0 },
            stopped: self.stopped,
            acks: (0..hosts).map(|k| if k == self.me { 0 } else { self.held_of(k) }).collect(),
            late: (0..hosts).map(|k| self.late.get(k).copied().unwrap_or(LATE_UNKNOWN)).collect(),
            worst: (0..hosts).map(|k| self.worst.get(k).copied().unwrap_or(LATE_UNKNOWN)).collect(),
            stamps,
            hashes: self.recent.clone(),
            reports,
            drops,
            first,
            count: 0,
        }
        .encode(&mut w);
        let count_at = w.0.len() - 1;
        let mut count = 0u8;
        let block = self.params.block as usize;
        let zeros = vec![0u8; block];
        let mut f = first;
        // A test can hold back this host's newest records from one peer.
        let last = match self.net.faults.starve {
            Some((sh, from)) if sh == h => self.latest.min(from.saturating_sub(1)),
            _ => self.latest,
        };
        while f <= last && (count as usize) < MAX_FRAMES {
            let mark = w.0.len();
            for &node in &self.nodes_of[self.me] {
                let Some(rec) = self.store[node].get(&f) else {
                    w.0.truncate(mark);
                    f = u64::MAX;
                    break;
                };
                let base = self.store[node]
                    .get(&(f - 1))
                    .map(|r| r.tx.as_slice())
                    .filter(|t| t.len() == block)
                    .unwrap_or(&zeros);
                encode_rec(&mut w, rec, base, block);
            }
            if f == u64::MAX || w.0.len() > MAX_PACKET - 200 && count > 0 {
                if f != u64::MAX {
                    w.0.truncate(mark);
                }
                break;
            }
            count += 1;
            f += 1;
        }
        w.0[count_at] = count;
        let now = self.now();
        let p = self.peers[h].as_mut().unwrap();
        p.last_send = now;
        p.owe_ack = None;
        p.fresh = false;
        let to = p.addr;
        self.net.send(to, &w.0);
    }

    fn receive(&mut self, bytes: &[u8], from: SocketAddr, events: &mut Vec<Event>) {
        let Some((ver, k, mut r)) = header(bytes) else { return self.stats.bad += 1 };
        if ver != PROTO {
            return self.stats.bad += 1;
        }
        let ok = match k {
            kind::DATA => self.on_data(&mut r, from, events),
            kind::RELAY => self.on_relay(&mut r, from, events),
            kind::PING | kind::PONG => self.on_ping(k, &mut r, from),
            kind::BYE => self.on_bye(&mut r, from),
            kind::START_ACK => {
                // A joiner that has not seen our GO yet: say it again.
                let mut w = Writer::new(kind::GO);
                w.u32(self.params.session);
                self.net.send(from, &w.0);
                Some(())
            }
            kind::ABORT => {
                let (s, reason) = (r.u32(), r.str());
                match (s, reason) {
                    (Some(s), Some(reason)) if s == self.params.session && self.host_of(from).is_some() => {
                        self.finish(End::Aborted(reason));
                        Some(())
                    }
                    _ => None,
                }
            }
            kind::GO
            | kind::START
            | kind::WELCOME
            | kind::LOBBY
            | kind::HELLO
            | kind::INFO
            | kind::DISCOVER
            | kind::REFUSE => Some(()),
            _ => None,
        };
        if ok.is_none() {
            self.stats.bad += 1;
        }
    }

    /// The host whose address is `from`.
    fn host_of(&self, from: SocketAddr) -> Option<usize> {
        self.peers.iter().position(|p| p.as_ref().is_some_and(|p| p.addr == from))
    }

    fn on_ping(&mut self, k: u8, r: &mut Reader, from: SocketAddr) -> Option<()> {
        let (s, h, t) = (r.u32()?, r.u8()? as usize, r.u32()?);
        if s != self.params.session || self.host_of(from) != Some(h) {
            return None;
        }
        if self.dep[h].is_some() && !self.old {
            // A host this one has dropped is not answered (its game may still run, and would
            // take the answers for a live session for ever): it is told it was dropped instead.
            self.tell_dropped(h);
            return Some(());
        }
        if k == kind::PING {
            let mut w = Writer::new(kind::PONG);
            w.u32(self.params.session).u8(self.me as u8).u32(t);
            self.net.send(from, &w.0);
        } else {
            let rtt = self.now_ms().wrapping_sub(t) as f32;
            if rtt < 60_000.0 {
                let p = self.peers[h].as_mut()?;
                p.rtt_ms = Some(p.rtt_ms.map_or(rtt, |old| old * 0.8 + rtt * 0.2));
                p.rtts.push_back(rtt);
                if p.rtts.len() > 40 {
                    p.rtts.pop_front();
                }
            }
        }
        self.hear(h)?;
        Some(())
    }

    fn on_bye(&mut self, r: &mut Reader, from: SocketAddr) -> Option<()> {
        let (s, h, reason) = (r.u32()?, r.u8()? as usize, r.str()?);
        if s != self.params.session || self.host_of(from) != Some(h) {
            return None;
        }
        if self.end.is_some() || self.dep[h].is_some() {
            return Some(());
        }
        if let Some(why) = reason.strip_prefix(DROPPED).filter(|_| !self.old) {
            // This host dropped us: it sends us nothing more. It is not dropped in turn here (a
            // drop that spreads by the leave reports would turn one lost link into the loss of a
            // machine); the session ends for us when no host is left that has not said so.
            self.told_by[h] = Some(why.to_string());
            self.check_dropped();
        } else if reason.starts_with("out of sync") {
            // A real error ends the session for everyone.
            let name = self.name_of(h);
            self.end = Some(End::Left { host: h, name, reason });
            self.bye_sent = true;
        } else {
            self.depart(h, false);
        }
        Some(())
    }

    /// Host `h`'s lateness of this host's records, as its data packet `d` carries them.
    fn hear_stamps(&mut self, h: usize, d: &Data) {
        for &(back, q) in &d.stamps {
            if back as u64 <= d.latest {
                self.lateness.heard(h, d.latest - back as u64, q as f32 / 4.0);
            }
        }
    }

    fn on_data(&mut self, r: &mut Reader, from: SocketAddr, events: &mut Vec<Event>) -> Option<()> {
        let d = Data::decode(r, self.peers.len())?;
        let h = d.me as usize;
        if d.session != self.params.session || h == self.me || self.host_of(from) != Some(h) {
            return None;
        }
        if self.dep[h].is_some() {
            // Whatever a host that has left still sends is not taken.
            self.tell_dropped(h);
            return Some(());
        }
        // Each stamp is sent once, so a packet given up on from here on (no peer slot for its
        // sender, records further ahead than the link allows, records that do not decode) loses its
        // stamps for good. That is accepted: none of these is a packet of a working link, and a
        // far-ahead peer's lateness is measured again once it is back within the horizon. The one
        // common early return, a packet starting from a record no longer held, keeps them (below).
        self.hear(h)?;
        let (first, count, latest) = (d.first, d.count as usize, d.latest);
        // The peer cannot be further ahead of us than the link delay and the packets in flight allow.
        let horizon = self.latest + 2 * self.params.delay as u64 + 8 + RETAIN;
        if first > horizon || first + count as u64 > horizon + 1 {
            return None;
        }
        // Everything is parsed against copies first: a packet is taken whole or not at all.
        let block = self.params.block as usize;
        let zeros = vec![0u8; block];
        let mut fresh: Vec<(usize, u64, NodeRec)> = Vec::new();
        let mut prev: BTreeMap<usize, NodeRec> = BTreeMap::new();
        for i in 0..count as u64 {
            let f = first + i;
            for &node in &self.nodes_of[h] {
                let base: Vec<u8> = match prev.get(&node).or_else(|| self.store[node].get(&(f - 1))) {
                    Some(b) if b.tx.len() == block => b.tx.clone(),
                    Some(_) => zeros.clone(),
                    None if f == 1 => zeros.clone(),
                    // Not held (an old acknowledgement): wait for a newer packet. Its stamps
                    // are taken all the same: each is sent once.
                    None => {
                        self.hear_stamps(h, &d);
                        return Some(());
                    }
                };
                let rec = decode_rec(r, &base, block)?;
                prev.insert(node, rec.clone());
                fresh.push((node, f, rec));
            }
        }
        if r.left() != 0 {
            return None;
        }
        // Accepted.
        let now = self.now();
        {
            let p = self.peers[h].as_mut().unwrap();
            p.last_heard = now;
            p.heard = true;
            p.held_pct = d.held_pct;
            p.paused = d.flags & FLAG_PAUSED != 0;
            p.made_pct = d.made_pct;
            p.stopped = d.stopped;
            for (k, (&l, &x)) in d.late.iter().zip(&d.worst).enumerate().take(MAX_HOSTS) {
                p.late[k] = l;
                p.worst[k] = x;
            }
            p.latest = p.latest.max(latest);
            p.acked = p.acked.max(d.acks[self.me]);
            for (k, a) in d.acks.iter().enumerate().take(p.holds.len()) {
                p.holds[k] = p.holds[k].max(*a);
            }
            for &(f, hash) in &d.hashes {
                if f != 0 && !p.compared.contains(&f) {
                    p.hashes.entry(f).or_insert(hash);
                }
            }
            if p.hashes.len() > 64 {
                let first = *p.hashes.keys().next().unwrap();
                p.hashes.remove(&first);
            }
        }
        self.hear_stamps(h, &d);
        // Leave reports: a host that others say has left has left (its goodbye may have been lost).
        for &(p, k, v) in &d.reports {
            let (p, k) = (p as usize, k as usize);
            if p == self.me {
                continue;
            }
            self.depart(p, true);
            if let Some(dp) = self.dep[p].as_mut() {
                if dp.reports[k].is_none() {
                    dp.reports[k] = Some(v);
                }
            }
        }
        // Drop frames the agreer has agreed (passed on by any host).
        for &(p, f) in &d.drops {
            self.depart(p as usize, true);
            self.decide(p as usize, f, now);
        }
        self.settle();
        let mut got_new = false;
        for (node, f, mut rec) in fresh {
            if self.store[node].contains_key(&f) {
                self.stats.dup_recs += 1;
                continue;
            }
            if self.net.faults.corrupt_frame != 0 && f == self.net.faults.corrupt_frame {
                // A test: a record that arrives damaged.
                match rec.tx.first_mut() {
                    Some(b) => *b ^= 0x10,
                    None => rec.start_frame ^= 1,
                }
            }
            self.store[node].insert(f, rec.clone());
            self.advance(node);
            if node == self.nodes_of[h][0] {
                self.lateness.arrive(h, f, self.seen_from.map_or(now, |t| t.min(now)));
            }
            events.push(Event::Rec { node, frame: f, rec });
            got_new = true;
            self.checkpoint(f);
        }
        if got_new {
            let p = self.peers[h].as_mut().unwrap();
            p.owe_ack.get_or_insert(now);
        }
        let frames: Vec<u64> = self.peers[h].as_ref().unwrap().hashes.keys().copied().collect();
        for f in frames {
            self.compare(f);
        }
        self.prune();
        Some(())
    }

    /// Records of a host that has left, relayed by a survivor that holds them, up to the drop frame.
    fn on_relay(&mut self, r: &mut Reader, from: SocketAddr, events: &mut Vec<Event>) -> Option<()> {
        let (s, h, lv) = (r.u32()?, r.u8()? as usize, r.u8()? as usize);
        if s != self.params.session || h >= self.peers.len() || h == self.me || self.host_of(from) != Some(h) {
            return None;
        }
        if lv >= self.dep.len() || lv == self.me || lv == h {
            return None;
        }
        let first = r.u64()?;
        let count = r.u8()? as usize;
        if count > MAX_FRAMES || count == 0 || first == 0 {
            return None;
        }
        self.hear(h)?;
        // Until this host knows the drop frame it cannot tell what is real: the relay is sent again.
        let Some(f) = self.dep[lv].as_ref().and_then(|d| d.decided) else { return Some(()) };
        if first + count as u64 - 1 > f {
            return None;
        }
        let block = self.params.block as usize;
        let zeros = vec![0u8; block];
        let mut fresh: Vec<(usize, u64, NodeRec)> = Vec::new();
        let mut prev: BTreeMap<usize, NodeRec> = BTreeMap::new();
        for i in 0..count as u64 {
            let fr = first + i;
            for &node in &self.nodes_of[lv] {
                let base: Vec<u8> = match prev.get(&node).or_else(|| self.store[node].get(&(fr - 1))) {
                    Some(b) if b.tx.len() == block => b.tx.clone(),
                    Some(_) => zeros.clone(),
                    None if fr == 1 => zeros.clone(),
                    None => return Some(()),
                };
                let rec = decode_rec(r, &base, block)?;
                prev.insert(node, rec.clone());
                fresh.push((node, fr, rec));
            }
        }
        if r.left() != 0 {
            return None;
        }
        for (node, fr, rec) in fresh {
            if self.store[node].contains_key(&fr) {
                self.stats.dup_recs += 1;
                continue;
            }
            self.store[node].insert(fr, rec.clone());
            self.advance(node);
            self.stats.relayed_rx += 1;
            events.push(Event::Rec { node, frame: fr, rec });
        }
        self.retry_checkpoints();
        self.settle();
        Some(())
    }

    /// Forget records nobody will ask for again.
    fn prune(&mut self) {
        let mine = self.acked_by_all();
        for node in 0..self.n {
            let keep_from = if self.nodes_of[self.me].contains(&node) {
                // Kept as far back as the others' (a checkpoint waits for the other hosts' records of its frame).
                mine.saturating_sub(RETAIN)
            } else {
                self.contig[node].saturating_sub(RETAIN)
            };
            while let Some(e) = self.store[node].first_entry() {
                if *e.key() >= keep_from {
                    break;
                }
                e.remove();
            }
        }
    }
}
