//! The wire format: every packet is `RMLN`, the protocol version, a kind
//! byte and the kind's fields (little-endian). Everything received is
//! parsed with explicit bounds and rejected whole if anything is out of
//! range; nothing in a packet is trusted until it has been checked.

use model2::link::NodeRec;

pub const MAGIC: &[u8; 4] = b"RMLN";
/// Bumped whenever the packet layout or the session's rules change.
/// 2: player names in the lobby packets, the host's version and ROM hash in the
/// discovery answer.
/// 3: a host that leaves no longer ends the session: the data packet carries the
/// leave reports and a `Relay` packet carries a departed host's records.
/// 4: the ROM hash in the lobby packets and the discovery record covers every chip of
/// the set and its id, not the program alone (a host with other chips, or another
/// variant, is refused).
/// 5: the delay D can change mid-session: a record may announce `D becomes D' from frame F`
/// (flag bit 3 and `F`, `D'` after the start frame), and the data packet carries the sender's
/// held share of frames.
/// 6: the link board's heartbeat bit flips inside the frame (docs/hw/link-board.md 10.2): no change to
/// the packets, but a build with the other timing runs linked games' logic at another rate, so it is refused.
/// 7: the start packet names the joiner's index (a joiner's index from the welcome went stale when
/// an earlier joiner left the lobby) and carries the adaptive delay's range; the data packet
/// carries, by host, the session profile's percentile of the half-sum of the lateness between the sender and
/// that host ([`Data::late`]) and the largest of that half-sum over the last 5 s ([`Data::worst`]), the sender's lateness of the receiver's own records for the frames
/// measured since its last packet to it ([`Data::stamps`], [`MAX_STAMPS`] at most), its share of
/// frames made against frames due and a flags byte (paused), its held share counts every held boundary, and the agreed drop
/// frames ride in it (the lowest live host agrees them, the others take its word); datagrams are
/// read up to [`MAX_DATAGRAM`] = 4,096 bytes (a `von` packet of eight hosts' worst case); the start
/// packet carries the session's delay profile (`late::Profile`: which percentile every host sends
/// in [`Data::late`], and how the session host moves D on it).
/// 8: blocks up to [`MAX_BLOCK`] = 4,096 bytes (1,792 before) and datagrams read up to
/// [`MAX_DATAGRAM`] = 16,384 bytes (4,096 before): no packet's layout changed, but an older
/// build would refuse the larger blocks and packets, so it is refused at the start.
/// 9: no packet changed, but Model 2A's timing did: linked to a build from before it, the
/// cabinets would run at different speeds.
pub const PROTO: u8 = 9;
/// The size records are packed to (under an Ethernet MTU): a data or relay packet takes another
/// frame of records only while it stays under `MAX_PACKET` - 200 bytes, one frame at least. What
/// is read is [`MAX_DATAGRAM`].
pub const MAX_PACKET: usize = 1400;
/// The largest block (`LinkPlay::block`): `von`'s is 1,792 bytes, and there is headroom above it. A record of a block that changed
/// all over is about as large as the block, so a datagram holding one (and only one: more are
/// only packed while the packet is under [`MAX_PACKET`] - 200) may be larger than a packet
/// that fits an Ethernet frame (the IP layer fragments it), and is read up to [`MAX_DATAGRAM`].
pub const MAX_BLOCK: usize = 4096;
/// The largest datagram read: a data packet of [`MAX_HOSTS`] hosts with every field at its
/// largest and the records of up to three nodes of a [`MAX_BLOCK`] block changed all over (the
/// tests' `data_worst`), with room; every link game's worst, whatever nodes a host runs, fits (a
/// test checks the game table).
pub const MAX_DATAGRAM: usize = 16384;
/// The largest settings record the host sends the others with the session's parameters (`Params::base`):
/// `von`'s image of its backup SRAM is 1,048 bytes, the EEPROM games' 128.
pub const MAX_BASE: usize = 1280;
pub const MAX_HOSTS: usize = 8;
pub const MAX_NODES: usize = 8;
/// The most frames of records in one data packet.
pub const MAX_FRAMES: usize = 64;

pub struct Writer(pub Vec<u8>);

impl Writer {
    pub fn new(kind: u8) -> Self {
        let mut v = Vec::with_capacity(MAX_PACKET);
        v.extend_from_slice(MAGIC);
        v.push(PROTO);
        v.push(kind);
        Writer(v)
    }
    pub fn u8(&mut self, v: u8) -> &mut Self {
        self.0.push(v);
        self
    }
    pub fn u16(&mut self, v: u16) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    pub fn str(&mut self, s: &str) -> &mut Self {
        let b = &s.as_bytes()[..s.len().min(120)];
        // Cut on a character boundary.
        let b = std::str::from_utf8(b).map_or_else(|e| &b[..e.valid_up_to()], |_| b);
        self.0.push(b.len() as u8);
        self.0.extend_from_slice(b);
        self
    }
}

pub struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub fn new(b: &'a [u8]) -> Self {
        Reader { b, at: 0 }
    }
    pub fn left(&self) -> usize {
        self.b.len() - self.at
    }
    pub fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(s)
    }
    pub fn u8(&mut self) -> Option<u8> {
        Some(self.bytes(1)?[0])
    }
    pub fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.bytes(2)?.try_into().ok()?))
    }
    pub fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.bytes(4)?.try_into().ok()?))
    }
    pub fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.bytes(8)?.try_into().ok()?))
    }
    /// A text, cleaned: what other machines send is shown and logged.
    pub fn str(&mut self) -> Option<String> {
        let n = self.u8()? as usize;
        if n > 120 {
            return None;
        }
        std::str::from_utf8(self.bytes(n)?).ok().map(crate::names::clean_text)
    }
}

/// FNV-1a, 64 bits.
pub fn fnv(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    h
}

pub const FNV_START: u64 = 0xcbf2_9ce4_8422_2325;

/// What a session is agreed to run: sent by the host to every joiner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Params {
    pub session: u32,
    pub game: String,
    /// The link delay D (`LinkHub::delay`): frames.
    pub delay: u8,
    /// Frames between state checks (0: none).
    pub check_every: u16,
    /// Milliseconds of silence that end a session.
    pub timeout_ms: u32,
    /// Bytes in a link block (`LinkPlay::block`).
    pub block: u16,
    /// The range D may move in, if the session host lets it follow the network (None: D stays).
    pub auto: Option<(u8, u8)>,
    /// How D follows the lateness, and what percentile of it every host measures and sends
    /// (`late::Profile`; the session host's choice, the same on every host).
    pub profile: crate::late::Profile,
    /// Per host, its address as the host saw it and the nodes it runs, in
    /// order; host 0 is the master's.
    pub hosts: Vec<HostEntry>,
    /// The settings record every node starts from (the master's), if the
    /// game has one to share.
    pub base: Option<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostEntry {
    pub addr: String,
    pub name: String,
    pub nodes: Vec<u8>,
}

impl Params {
    pub fn nodes(&self) -> usize {
        self.hosts.iter().map(|h| h.nodes.len()).sum()
    }

    pub fn encode(&self, w: &mut Writer) {
        w.u32(self.session).str(&self.game).u8(self.delay).u16(self.check_every).u32(self.timeout_ms).u16(self.block);
        let (lo, hi) = self.auto.unwrap_or((0, 0));
        w.u8(lo).u8(hi).u8(self.profile.code());
        w.u8(self.hosts.len() as u8);
        for h in &self.hosts {
            w.str(&h.addr).str(&h.name).u8(h.nodes.len() as u8);
            for &n in &h.nodes {
                w.u8(n);
            }
        }
        match &self.base {
            Some(b) => {
                w.u8(1).u16(b.len() as u16);
                w.0.extend_from_slice(b);
            }
            None => {
                w.u8(0);
            }
        }
    }

    pub fn decode(r: &mut Reader) -> Option<Params> {
        let (session, game, delay) = (r.u32()?, r.str()?, r.u8()?);
        let (check_every, timeout_ms, block) = (r.u16()?, r.u32()?, r.u16()?);
        let auto = match (r.u8()?, r.u8()?) {
            (0, 0) => None,
            (lo, hi) if 1 <= lo && lo <= hi && hi <= 60 => Some((lo, hi)),
            _ => return None,
        };
        let profile = crate::late::Profile::from_code(r.u8()?)?;
        let nh = r.u8()? as usize;
        if !(2..=MAX_HOSTS).contains(&nh) {
            return None;
        }
        let mut hosts = Vec::new();
        for _ in 0..nh {
            let (addr, name, k) = (r.str()?, r.str()?, r.u8()? as usize);
            if k == 0 || k > MAX_NODES {
                return None;
            }
            let nodes = r.bytes(k)?.to_vec();
            hosts.push(HostEntry { addr, name: crate::names::sanitize_name(&name), nodes });
        }
        let base = match r.u8()? {
            0 => None,
            1 => {
                let n = r.u16()? as usize;
                if n > MAX_BASE {
                    return None;
                }
                Some(r.bytes(n)?.to_vec())
            }
            _ => return None,
        };
        let p = Params { session, game, delay, check_every, timeout_ms, block, auto, profile, hosts, base };
        // The nodes are 0..N once each, in host order.
        let all: Vec<u8> = p.hosts.iter().flat_map(|h| h.nodes.iter().copied()).collect();
        if all.len() > MAX_NODES || !all.iter().enumerate().all(|(i, &n)| n as usize == i) {
            return None;
        }
        if p.delay == 0 || p.delay > 60 || p.block == 0 || p.block as usize > MAX_BLOCK || r.left() != 0 {
            return None;
        }
        Some(p)
    }
}

pub mod kind {
    pub const HELLO: u8 = 1;
    pub const WELCOME: u8 = 2;
    pub const REFUSE: u8 = 3;
    pub const LOBBY: u8 = 4;
    pub const PING: u8 = 5;
    pub const PONG: u8 = 6;
    pub const START: u8 = 7;
    pub const START_ACK: u8 = 8;
    pub const GO: u8 = 9;
    pub const DATA: u8 = 10;
    pub const BYE: u8 = 11;
    pub const ABORT: u8 = 12;
    pub const DISCOVER: u8 = 13;
    pub const INFO: u8 = 14;
    pub const RELAY: u8 = 15;
}

/// A datagram split into its kind and fields, or None if it isn't ours. The
/// version is checked by the caller (a `Hello` of another version is
/// answered, not dropped).
pub fn header(p: &[u8]) -> Option<(u8, u8, Reader<'_>)> {
    if p.len() < 6 || p.len() > MAX_DATAGRAM || &p[..4] != MAGIC {
        return None;
    }
    Some((p[4], p[5], Reader::new(&p[6..])))
}

/// Checkpoint hashes carried in a data packet, at most.
pub const MAX_HASHES: usize = 8;
/// [`Data::late`] of a host whose pair with the sender is not measured.
pub const LATE_UNKNOWN: i8 = i8::MIN;
/// [`Data::stamps`] in one packet, at most (a burst of records measured together after a
/// 100 ms stall is about 6 frames; the rest go in the next packet).
pub const MAX_STAMPS: usize = 8;
/// [`Data::made_pct`] when the sender does not know its frames made against frames due.
pub const MADE_UNKNOWN: u8 = u8::MAX;

/// [`Data::made_pct`] of a frames-made percentage: whole percent, 254 at most.
pub fn made_byte(pct: f64) -> u8 {
    pct.round().clamp(0.0, 254.0) as u8
}
/// [`Data::flags`]: the sender's game is paused (no player action does it today: the test hook
/// `REMODEL_TEST_NET_PAUSE`); its boundaries
/// wait for no network.
pub const FLAG_PAUSED: u8 = 1;

/// The fields of a data packet ahead of its records (`count` records of each of the sender's
/// nodes, frames `first` on, follow).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Data {
    pub session: u32,
    /// The sender's index among the hosts.
    pub me: u8,
    /// The newest frame the sender has made.
    pub latest: u64,
    /// The sender's share of boundaries held over the last few seconds, every hold counted (percent).
    pub held_pct: u8,
    /// The sender's frames made against frames due over the last few seconds (percent, 254 at
    /// most), or [`MADE_UNKNOWN`].
    pub made_pct: u8,
    /// [`FLAG_PAUSED`].
    pub flags: u8,
    /// The longest stop of the sender's game of the last few seconds (its main thread ran
    /// nothing, nor pumped the session, for [`crate::driver::STOP_MIN`] or more: a stalled PC),
    /// in hundredths of a second, saturating; 0: none (issue #54; `driver::Stops`).
    pub stopped: u16,
    /// By host: the frame up to which the sender holds all of that host's records (its own: 0).
    pub acks: Vec<u64>,
    /// By host: the session profile's percentile of the half-sum of the lateness between the
    /// sender and that host (`late::Lateness::quantile_ms`), quarter frames, saturating; or [`LATE_UNKNOWN`] (docs/hw/link-board.md
    /// sections 12.2 and 12.10). One per host, as `acks`.
    pub late: Vec<i8>,
    /// By host: the largest half-sum of the newest 5 s of the sender's pair with that host
    /// (`late::Lateness::worst_ms`), quarter frames, saturating; or [`LATE_UNKNOWN`]: with
    /// [`Data::late`], every host knows whether any pair's records came later than D covered
    /// (the verdict's Network spikes, docs/hw/link-board.md 12.10). One per host, as `acks`.
    pub worst: Vec<i8>,
    /// The lateness of the receiver's records at the sender (arrival against the sender's
    /// publishing the same frame) for the frames the sender measured since its last packet to
    /// the receiver, oldest first, [`MAX_STAMPS`] at most, each as `(frames before latest,
    /// quarter ms)`: the receiver adds its own lateness of the sender's record of each frame to
    /// make the pair's half-sums (`late::Lateness`).
    pub stamps: Vec<(u8, i16)>,
    /// Checkpoint hashes: `(frame, hash)`, [`MAX_HASHES`] at most.
    pub hashes: Vec<(u64, u64)>,
    /// Leave reports the sender knows: `(leaver, reporter, frame)`, the reporter holding all the
    /// leaver's records up to the frame when it noticed the leave.
    pub reports: Vec<(u8, u8, u64)>,
    /// Drop frames agreed: `(leaver, frame)`.
    pub drops: Vec<(u8, u64)>,
    /// The first frame of the records that follow, and how many frames of them.
    pub first: u64,
    pub count: u8,
}

impl Data {
    /// Write the fields; `count` is the last byte written (the sender sets it once it has packed
    /// the records).
    pub fn encode(&self, w: &mut Writer) {
        w.u32(self.session).u8(self.me).u64(self.latest).u8(self.held_pct).u8(self.made_pct).u8(self.flags);
        w.u16(self.stopped);
        w.u8(self.acks.len() as u8);
        for ((&a, &l), &x) in self.acks.iter().zip(&self.late).zip(&self.worst) {
            w.u64(a).u8(l as u8).u8(x as u8);
        }
        w.u8(self.stamps.len() as u8);
        for &(back, q) in &self.stamps {
            w.u8(back).u16(q as u16);
        }
        w.u8(self.hashes.len() as u8);
        for &(f, h) in &self.hashes {
            w.u64(f).u64(h);
        }
        w.u8(self.reports.len() as u8);
        for &(p, k, f) in &self.reports {
            w.u8(p).u8(k).u64(f);
        }
        w.u8(self.drops.len() as u8);
        for &(p, f) in &self.drops {
            w.u8(p).u64(f);
        }
        w.u64(self.first).u8(self.count);
    }

    /// Read the fields of a session of `hosts` hosts; None if anything is out of range.
    pub fn decode(r: &mut Reader, hosts: usize) -> Option<Data> {
        let (session, me, latest) = (r.u32()?, r.u8()?, r.u64()?);
        let (held_pct, made_pct, flags) = (r.u8()?, r.u8()?, r.u8()?);
        if held_pct > 100 || (made_pct > 254 && made_pct != MADE_UNKNOWN) || flags & !FLAG_PAUSED != 0 {
            return None;
        }
        let stopped = r.u16()?;
        if r.u8()? as usize != hosts || me as usize >= hosts {
            return None;
        }
        let (mut acks, mut late, mut worst) =
            (Vec::with_capacity(hosts), Vec::with_capacity(hosts), Vec::with_capacity(hosts));
        for _ in 0..hosts {
            acks.push(r.u64()?);
            late.push(r.u8()? as i8);
            worst.push(r.u8()? as i8);
        }
        let ns = r.u8()? as usize;
        if ns > MAX_STAMPS {
            return None;
        }
        let stamps = (0..ns).map(|_| Some((r.u8()?, r.u16()? as i16))).collect::<Option<Vec<_>>>()?;
        let nh = r.u8()? as usize;
        if nh > MAX_HASHES {
            return None;
        }
        let hashes = (0..nh).map(|_| Some((r.u64()?, r.u64()?))).collect::<Option<Vec<_>>>()?;
        let nr = r.u8()? as usize;
        if nr > hosts * (hosts - 1) {
            return None;
        }
        let reports = (0..nr).map(|_| Some((r.u8()?, r.u8()?, r.u64()?))).collect::<Option<Vec<_>>>()?;
        if reports.iter().any(|&(p, k, _)| p as usize >= hosts || k as usize >= hosts || p == k) {
            return None;
        }
        let nd = r.u8()? as usize;
        if nd > hosts {
            return None;
        }
        let drops = (0..nd).map(|_| Some((r.u8()?, r.u64()?))).collect::<Option<Vec<_>>>()?;
        if drops.iter().any(|&(p, _)| p as usize >= hosts || p == me) {
            return None;
        }
        let (first, count) = (r.u64()?, r.u8()?);
        if count as usize > MAX_FRAMES || first == 0 || latest > first.saturating_add(1 << 40) {
            return None;
        }
        Some(Data {
            session,
            me,
            latest,
            held_pct,
            made_pct,
            flags,
            stopped,
            acks,
            late,
            worst,
            stamps,
            hashes,
            reports,
            drops,
            first,
            count,
        })
    }
}

/// The most bytes [`encode_rec`] writes for a record of a `block`-byte block: the flags, the start
/// frame, a delay change, and the block's bytes with two bytes for each run (a run of changed bytes
/// is 255 long at most, and a shorter one ends at three unchanged bytes, which the next run's
/// count of unchanged bytes covers).
pub fn rec_max(block: usize) -> usize {
    1 + 8 + 9 + block + 2 * (block.div_ceil(255) + 1)
}

/// The largest data packet a session of `hosts` hosts with `block`-byte blocks sends from a host
/// that runs `nodes` nodes: every field at its largest (every host but the sender and one receiver
/// gone, with every report and drop frame) and one frame of the sender's records (a record per
/// node). Only one frame is packed when it is this large.
#[cfg(test)]
pub(crate) fn data_worst(hosts: usize, block: usize, nodes: usize) -> usize {
    let gone = hosts.saturating_sub(2);
    let d = Data {
        acks: vec![0; hosts],
        late: vec![0; hosts],
        worst: vec![0; hosts],
        stamps: vec![(0, 0); MAX_STAMPS],
        hashes: vec![(0, 0); MAX_HASHES],
        reports: vec![(0, 1, 0); gone * (hosts - 1)],
        drops: vec![(0, 0); gone],
        ..Data::default()
    };
    let mut w = Writer::new(kind::DATA);
    d.encode(&mut w);
    w.0.len() + nodes * rec_max(block)
}

/// Encode a record against `base` (the same node's previous frame's block):
/// flags, the start frame while started, then the block as runs of
/// unchanged bytes and changed bytes.
pub fn encode_rec(w: &mut Writer, rec: &NodeRec, base: &[u8], block: usize) {
    let has_tx = rec.started && rec.tx.len() == block;
    w.u8(rec.started as u8 | (rec.master as u8) << 1 | (has_tx as u8) << 2 | (rec.change.is_some() as u8) << 3);
    if rec.started {
        w.u64(rec.start_frame);
    }
    if let Some((from, d)) = rec.change {
        w.u64(from).u8(d);
    }
    if !has_tx {
        return;
    }
    let delta: Vec<u8> = rec.tx.iter().zip(base).map(|(a, b)| a ^ b).collect();
    let mut at = 0;
    while at < block {
        let z = delta[at..].iter().take(255).take_while(|&&b| b == 0).count();
        at += z;
        let mut l = 0;
        while at + l < block && l < 255 {
            // A run of three zeros costs more as literals than as a new token.
            if delta[at + l..].iter().take(3).filter(|&&b| b == 0).count() == 3 {
                break;
            }
            l += 1;
        }
        w.u8(z as u8).u8(l as u8);
        w.0.extend_from_slice(&delta[at..at + l]);
        at += l;
    }
}

/// Decode what [`encode_rec`] wrote; None if it is malformed in any way.
pub fn decode_rec(r: &mut Reader, base: &[u8], block: usize) -> Option<NodeRec> {
    let flags = r.u8()?;
    if flags & !15 != 0 || (flags & 4 != 0 && flags & 1 == 0) {
        return None;
    }
    let started = flags & 1 != 0;
    let start_frame = if started { r.u64()? } else { 0 };
    let change = if flags & 8 != 0 {
        let (from, d) = (r.u64()?, r.u8()?);
        // A delay of 1 to 60 frames, from a boundary that is not the first.
        if !(1..=60).contains(&d) || from < 2 {
            return None;
        }
        Some((from, d))
    } else {
        None
    };
    let mut tx = Vec::new();
    if flags & 4 != 0 {
        tx = base.to_vec();
        let mut at = 0usize;
        while at < block {
            let (z, l) = (r.u8()? as usize, r.u8()? as usize);
            if z + l == 0 || at + z + l > block {
                return None;
            }
            at += z;
            for (d, s) in tx[at..at + l].iter_mut().zip(r.bytes(l)?) {
                *d ^= s;
            }
            at += l;
        }
    }
    Some(NodeRec { started, master: flags & 2 != 0, start_frame, tx, change })
}

/// The hash two hosts compare at a checkpoint: every node's record of one frame.
pub fn hash_recs(recs: &[&NodeRec]) -> u64 {
    let mut h = FNV_START;
    for r in recs {
        h = fnv(h, &[r.started as u8, r.master as u8]);
        h = fnv(h, &r.start_frame.to_le_bytes());
        h = fnv(h, &(r.tx.len() as u32).to_le_bytes());
        h = fnv(h, &r.tx);
        if let Some((from, d)) = r.change {
            h = fnv(h, &[0xde, d]);
            h = fnv(h, &from.to_le_bytes());
        }
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The published FNV-1a 64 test vectors: hashes the tools persist (state
    /// stamps, tour maps, spine keys, gate stamps) must never change.
    #[test]
    fn fnv_known_vectors() {
        assert_eq!(fnv(FNV_START, b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv(FNV_START, b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv(FNV_START, b"foobar"), 0x8594_4171_f739_67e8);
        // Folding in pieces equals folding the whole.
        assert_eq!(fnv(fnv(FNV_START, b"foo"), b"bar"), fnv(FNV_START, b"foobar"));
    }

    fn rec(seed: u8, started: bool) -> NodeRec {
        let tx = (0..448u32).map(|i| if i % 7 == 0 { (i as u8).wrapping_mul(seed) } else { 0 }).collect();
        NodeRec {
            started,
            master: seed == 1,
            start_frame: if started { 926 } else { 0 },
            tx: if started { tx } else { vec![] },
            change: None,
        }
    }

    #[test]
    fn a_record_round_trips_against_any_base() {
        for (seed, base_seed) in [(1u8, 0u8), (3, 5), (9, 9)] {
            for started in [true, false] {
                let (r, base) = (rec(seed, started), rec(base_seed, true).tx);
                let mut w = Writer::new(kind::DATA);
                encode_rec(&mut w, &r, &base, 448);
                let mut rd = Reader::new(&w.0[6..]);
                assert_eq!(decode_rec(&mut rd, &base, 448).as_ref(), Some(&r));
                assert_eq!(rd.left(), 0);
            }
        }
    }

    /// Blocks that cost [`encode_rec`] the most: changed in every byte, and runs that end as soon as
    /// they may.
    fn worst_blocks(block: usize) -> Vec<Vec<u8>> {
        let mut out = vec![(0..block).map(|i| (i as u8).wrapping_mul(37) | 1).collect::<Vec<u8>>()];
        for (on, off) in [(1usize, 3usize), (2, 3), (1, 1), (1, 2), (254, 1), (255, 3), (256, 3)] {
            out.push((0..block).map(|i| if i % (on + off) < on { 0x5a } else { 0 }).collect());
        }
        // A made-up mix (a fixed LCG).
        let mut x = 0x2545_f491u32;
        for _ in 0..64 {
            out.push(
                (0..block)
                    .map(|_| {
                        x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        if x >> 30 == 0 {
                            0
                        } else {
                            (x >> 8) as u8 | 1
                        }
                    })
                    .collect(),
            );
        }
        out
    }

    #[test]
    fn every_link_games_worst_data_packet_is_read_whole_whatever_nodes_a_host_runs() {
        // A host may run several of a session's nodes (12.1), and its packets always carry one frame
        // of all of them: a host of k nodes shares the session with max_nodes - k others at most.
        let ids = romset::games::ALL.iter().map(|g| g.id).chain(romset::variants::all().iter().map(|v| v.id));
        let mut seen = 0;
        for id in ids {
            let Some(p) = romset::games::link_play(id) else { continue };
            assert!(p.block <= MAX_BLOCK && p.max_nodes <= MAX_HOSTS, "{id}: block {} nodes {}", p.block, p.max_nodes);
            for k in 1..p.max_nodes {
                let n = data_worst(p.max_nodes - k + 1, p.block, k);
                assert!(n <= MAX_DATAGRAM, "{id}: a host of {k} nodes sends {n} bytes");
                // What macOS sends from a socket as it comes (the largest today: Daytona's 3,514).
                assert!(n <= 9216, "{id}: macOS would not send a host of {k} nodes' {n} bytes");
            }
            seen += 1;
        }
        assert!(seen >= 11, "the link games: {seen}");
    }

    #[test]
    fn the_worst_data_packet_of_eight_hosts_and_the_largest_block_is_read_whole() {
        // proto-6: `von`'s block (1,792 bytes) changed all over, every field of the packet at its
        // largest. Protocol 6 read 2,000 bytes at most, and such a packet (2,002 bytes) was
        // refused for ever: the record was sent again and again and never taken.
        for block in [0x1c0, 0x380, MAX_BLOCK] {
            for tx in worst_blocks(block) {
                let r =
                    NodeRec { started: true, master: true, start_frame: u64::MAX, tx, change: Some((u64::MAX, 60)) };
                let mut w = Writer::new(kind::DATA);
                encode_rec(&mut w, &r, &vec![0u8; block], block);
                assert!(w.0.len() - 6 <= rec_max(block), "block {block}: {} > {}", w.0.len() - 6, rec_max(block));
            }
        }
        for hosts in 2..=MAX_HOSTS {
            for nodes in 1..=3 {
                let n = data_worst(hosts, MAX_BLOCK, nodes);
                assert!(n <= MAX_DATAGRAM, "{hosts} hosts, {nodes} nodes on one: {n}");
            }
        }
        // The packet itself, as a session sends it: eight hosts, six of them gone with every report.
        let tx: Vec<u8> = (0..MAX_BLOCK).map(|i| (i as u8).wrapping_mul(37) | 1).collect();
        let r = NodeRec { started: true, master: false, start_frame: 519, tx, change: Some((1 << 40, 60)) };
        let d = Data {
            session: 9,
            me: 7,
            latest: 1 << 40,
            held_pct: 100,
            made_pct: 254,
            flags: FLAG_PAUSED,
            stopped: u16::MAX,
            acks: vec![u64::MAX; 8],
            late: vec![LATE_UNKNOWN; 8],
            worst: vec![i8::MAX; 8],
            stamps: vec![(255, i16::MIN); MAX_STAMPS],
            hashes: vec![(u64::MAX, u64::MAX); MAX_HASHES],
            reports: (1..7u8).flat_map(|p| (0..8u8).filter(move |&k| k != p).map(move |k| (p, k, u64::MAX))).collect(),
            drops: (1..7u8).map(|p| (p, u64::MAX)).collect(),
            first: 1 << 40,
            count: 1,
        };
        let base = vec![0u8; MAX_BLOCK];
        let mut w = Writer::new(kind::DATA);
        d.encode(&mut w);
        encode_rec(&mut w, &r, &base, MAX_BLOCK);
        assert!(w.0.len() > 2000 && w.0.len() <= data_worst(8, MAX_BLOCK, 1), "{} bytes", w.0.len());
        let (ver, k, mut rd) = header(&w.0).expect("a datagram of that size is read");
        assert_eq!((ver, k), (PROTO, kind::DATA));
        assert_eq!(Data::decode(&mut rd, 8).as_ref(), Some(&d));
        assert_eq!(decode_rec(&mut rd, &base, MAX_BLOCK).as_ref(), Some(&r));
        assert_eq!(rd.left(), 0);
        // One byte more than the largest is not read.
        assert!(header(&vec![0u8; MAX_DATAGRAM + 1]).is_none());
    }

    #[test]
    fn a_data_header_round_trips_and_bad_fields_are_refused() {
        let d = Data {
            session: 3,
            me: 1,
            latest: 77,
            held_pct: 12,
            made_pct: MADE_UNKNOWN,
            flags: 0,
            stopped: 110,
            acks: vec![70, 0, 66],
            late: vec![-3, 0, LATE_UNKNOWN],
            worst: vec![9, 0, LATE_UNKNOWN],
            stamps: vec![(0, -7), (255, 5), (3, 1234)],
            hashes: vec![(60, 1234)],
            reports: vec![(2, 0, 65), (2, 1, 66)],
            drops: vec![(2, 66)],
            first: 71,
            count: 7,
        };
        let enc = |d: &Data| {
            let mut w = Writer::new(kind::DATA);
            d.encode(&mut w);
            w.0
        };
        let w = enc(&d);
        assert_eq!(Data::decode(&mut Reader::new(&w[6..]), 3), Some(d.clone()));
        assert_eq!(Data::decode(&mut Reader::new(&w[6..]), 4), None, "another host count");
        for cut in 0..w.len() - 6 {
            assert!(Data::decode(&mut Reader::new(&w[6..6 + cut]), 3).is_none(), "cut {cut}");
        }
        for bad in [
            Data { held_pct: 101, ..d.clone() },
            Data { flags: 2, ..d.clone() },
            Data { me: 3, ..d.clone() },
            Data { reports: vec![(2, 2, 1)], ..d.clone() },
            Data { reports: vec![(3, 0, 1)], ..d.clone() },
            Data { drops: vec![(1, 5)], ..d.clone() },
            Data { first: 0, ..d.clone() },
            Data { count: MAX_FRAMES as u8 + 1, ..d.clone() },
            Data { hashes: vec![(1, 1); MAX_HASHES + 1], ..d.clone() },
            Data { stamps: vec![(0, -7); MAX_STAMPS + 1], ..d.clone() },
        ] {
            assert!(Data::decode(&mut Reader::new(&enc(&bad)[6..]), 3).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn the_largest_block_and_settings_fit_the_start_packet() {
        // Params for the largest block are accepted; one byte more is not.
        let p = Params {
            session: 1,
            game: "von".into(),
            delay: 2,
            check_every: 60,
            timeout_ms: 2000,
            block: MAX_BLOCK as u16,
            auto: Some((2, 8)),
            profile: crate::late::Profile::Smooth,
            hosts: vec![
                HostEntry { addr: "a".into(), name: "A".into(), nodes: vec![0] },
                HostEntry { addr: "b".into(), name: "B".into(), nodes: vec![1] },
            ],
            base: None,
        };
        for (block, ok) in [(MAX_BLOCK as u16, true), (MAX_BLOCK as u16 + 1, false)] {
            let mut w = Writer::new(kind::START);
            Params { block, ..p.clone() }.encode(&mut w);
            assert_eq!(Params::decode(&mut Reader::new(&w.0[6..])).is_some(), ok, "block {block}");
        }
        // The settings record that goes with them (`von`'s is its SRAM image, 1,048 bytes).
        for (n, ok) in [(0x418usize, true), (MAX_BASE, true), (MAX_BASE + 1, false)] {
            let mut w = Writer::new(kind::START);
            Params { base: Some(vec![7; n]), ..p.clone() }.encode(&mut w);
            assert!(w.0.len() <= MAX_DATAGRAM);
            assert_eq!(Params::decode(&mut Reader::new(&w.0[6..])).is_some(), ok, "base {n}");
        }
    }

    #[test]
    fn a_delay_change_rides_in_the_record_and_is_checked() {
        let mut r = rec(3, true);
        r.change = Some((1200, 4));
        let base = rec(1, true).tx;
        let mut w = Writer::new(kind::DATA);
        encode_rec(&mut w, &r, &base, 448);
        let mut rd = Reader::new(&w.0[6..]);
        assert_eq!(decode_rec(&mut rd, &base, 448).as_ref(), Some(&r));
        assert_ne!(hash_recs(&[&r]), hash_recs(&[&rec(3, true)]), "the state check sees it");
        // Out of range delays and a change from the first boundary are refused.
        for (from, d) in [(1200u64, 0u8), (1200, 61), (1, 3)] {
            let mut bad = r.clone();
            bad.change = Some((from, d));
            let mut w = Writer::new(kind::DATA);
            encode_rec(&mut w, &bad, &base, 448);
            assert!(decode_rec(&mut Reader::new(&w.0[6..]), &base, 448).is_none());
        }
    }

    #[test]
    fn an_unchanged_block_is_a_few_bytes_and_garbage_is_refused() {
        let r = rec(3, true);
        let mut w = Writer::new(kind::DATA);
        encode_rec(&mut w, &r, &r.tx, 448);
        assert!(w.0.len() < 32, "{} bytes", w.0.len());
        // Every truncation and a block overrun are refused.
        let mut w = Writer::new(kind::DATA);
        encode_rec(&mut w, &r, &vec![0; 448], 448);
        for cut in 0..w.0.len() - 6 {
            assert!(decode_rec(&mut Reader::new(&w.0[6..6 + cut]), &vec![0; 448], 448).is_none(), "cut {cut}");
        }
        assert!(decode_rec(&mut Reader::new(&[7, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff]), &vec![0; 448], 448).is_none());
        assert!(decode_rec(&mut Reader::new(&[0x80]), &[], 448).is_none(), "unknown flag bits");
    }

    #[test]
    fn params_round_trip_and_bad_node_lists_are_refused() {
        let p = Params {
            session: 7,
            game: "srallyc".into(),
            delay: 3,
            check_every: 60,
            timeout_ms: 5000,
            block: 448,
            auto: None,
            profile: crate::late::Profile::Sharp,
            hosts: vec![
                HostEntry { addr: "10.0.0.1:47890".into(), name: "a".into(), nodes: vec![0] },
                HostEntry { addr: "10.0.0.2:47891".into(), name: "b".into(), nodes: vec![1, 2] },
            ],
            base: Some(vec![1, 2, 3]),
        };
        let mut w = Writer::new(kind::START);
        p.encode(&mut w);
        assert_eq!(Params::decode(&mut Reader::new(&w.0[6..])), Some(p.clone()));
        // The adaptive range rides along, and a range out of 1..=60 or upside down is refused.
        for (auto, ok) in [
            (Some((2u8, 8u8)), true),
            (Some((1, 60)), true),
            (Some((0, 8)), false),
            (Some((5, 4)), false),
            (Some((2, 61)), false),
        ] {
            let q = Params { auto, ..p.clone() };
            let mut w = Writer::new(kind::START);
            q.encode(&mut w);
            assert_eq!(Params::decode(&mut Reader::new(&w.0[6..])), ok.then_some(q), "{auto:?}");
        }
        // The profile rides along (each one), and an unknown one is refused.
        for profile in crate::late::Profile::ALL {
            let q = Params { profile, ..p.clone() };
            let mut w = Writer::new(kind::START);
            q.encode(&mut w);
            assert_eq!(Params::decode(&mut Reader::new(&w.0[6..])), Some(q));
        }
        let mut w = Writer::new(kind::START);
        p.encode(&mut w);
        let at = 6 + 4 + 1 + p.game.len() + 1 + 2 + 4 + 2 + 2;
        assert_eq!(w.0[at], 0, "setup: the profile's byte");
        w.0[at] = 2;
        assert_eq!(Params::decode(&mut Reader::new(&w.0[6..])), None, "an unknown profile");
        let mut bad = p.clone();
        bad.hosts[1].nodes = vec![2, 1];
        let mut w = Writer::new(kind::START);
        bad.encode(&mut w);
        assert_eq!(Params::decode(&mut Reader::new(&w.0[6..])), None);
        for cut in 0..w.0.len() - 6 {
            assert!(Params::decode(&mut Reader::new(&w.0[6..6 + cut])).is_none());
        }
    }
}
