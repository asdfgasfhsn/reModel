//! The UDP socket with optional fault injection (added latency, jitter,
//! loss, bursts, duplication, reordering and stalls, for tests: `faults.rs`), shared by the lobby and the session.
//!
//! What carries the datagrams is a [`Transport`]: a UDP socket in a real game, the simulator's
//! made-up network in a test ([`crate::sim`]). The time the faults are shaped on is the
//! machine's [`Clock`](crate::clock::Clock).

use std::net::{SocketAddr, UdpSocket};
use std::time::Instant;

use crate::clock::SharedClock;
pub use crate::faults::Faults;
use crate::faults::{Pipe, Shaper};

/// What sends and receives datagrams, without blocking.
pub trait Transport: Send {
    /// Send a datagram; false if it could not be handed over.
    fn send_to(&mut self, bytes: &[u8], to: SocketAddr) -> bool;
    /// A datagram waiting, if any: its length in `buf` and its sender.
    fn recv_from(&mut self, buf: &mut [u8]) -> Option<(usize, SocketAddr)>;
    fn local_addr(&self) -> std::io::Result<SocketAddr>;
    /// Another handle on the same endpoint (the lobby's socket goes on as the session's).
    fn try_clone(&self) -> std::io::Result<Box<dyn Transport>>;
}

impl Transport for UdpSocket {
    fn send_to(&mut self, bytes: &[u8], to: SocketAddr) -> bool {
        UdpSocket::send_to(self, bytes, to).is_ok()
    }

    fn recv_from(&mut self, buf: &mut [u8]) -> Option<(usize, SocketAddr)> {
        UdpSocket::recv_from(self, buf).ok()
    }

    fn local_addr(&self) -> std::io::Result<SocketAddr> {
        UdpSocket::local_addr(self)
    }

    fn try_clone(&self) -> std::io::Result<Box<dyn Transport>> {
        let s = UdpSocket::try_clone(self)?;
        s.set_nonblocking(true)?;
        Ok(Box::new(s))
    }
}

pub struct Net {
    tr: Box<dyn Transport>,
    pub faults: Faults,
    shaper: Shaper,
    pub clock: SharedClock,
    start: Instant,
    /// Datagrams waiting out their added delay, by due time in ms since `start`.
    delayed: Pipe<(SocketAddr, Vec<u8>)>,
    pub bytes_tx: u64,
    pub bytes_rx: u64,
    pub pkts_tx: u64,
    pub pkts_rx: u64,
    pub lost_by_fault: u64,
}

impl Net {
    /// A UDP socket (made non-blocking) on the system clock.
    pub fn new(sock: UdpSocket, faults: Faults) -> std::io::Result<Net> {
        sock.set_nonblocking(true)?;
        Ok(Net::on(Box::new(sock), faults, crate::clock::system()))
    }

    /// Any transport, on `clock`.
    pub fn on(tr: Box<dyn Transport>, faults: Faults, clock: SharedClock) -> Net {
        Net {
            tr,
            shaper: Shaper::new(faults.clone()),
            start: clock.now(),
            clock,
            faults,
            delayed: Pipe::default(),
            bytes_tx: 0,
            bytes_rx: 0,
            pkts_tx: 0,
            pkts_rx: 0,
            lost_by_fault: 0,
        }
    }

    /// A new `Net` on the same endpoint and clock, with `faults` from scratch (the lobby's
    /// socket handed on to the session).
    pub fn reopen(&self, faults: Faults) -> std::io::Result<Net> {
        Ok(Net::on(self.tr.try_clone()?, faults, self.clock.clone()))
    }

    pub fn local_addr(&self) -> std::io::Result<SocketAddr> {
        self.tr.local_addr()
    }

    fn raw(&mut self, to: SocketAddr, bytes: &[u8]) {
        if self.tr.send_to(bytes, to) {
            self.bytes_tx += bytes.len() as u64;
            self.pkts_tx += 1;
        }
    }

    /// Send a datagram at once, past the faults and the counts (goodbyes, aborts).
    pub fn send_unshaped(&mut self, to: SocketAddr, bytes: &[u8]) {
        let _ = self.tr.send_to(bytes, to);
    }

    /// Send a datagram, subject to the faults.
    pub fn send(&mut self, to: SocketAddr, bytes: &[u8]) {
        if !self.faults.any() {
            return self.raw(to, bytes);
        }
        let now = self.now_ms();
        let delays = self.shaper.shape(now);
        if delays.is_empty() {
            self.lost_by_fault += 1;
        }
        for ms in delays {
            self.delayed.push(now + ms, (to, bytes.to_vec()));
        }
        self.flush();
    }

    fn now_ms(&self) -> f64 {
        (self.clock.now() - self.start).as_secs_f64() * 1000.0
    }

    /// Send what has waited long enough.
    pub fn flush(&mut self) {
        let now = self.now_ms();
        while let Some((to, b)) = self.delayed.pop_due(now) {
            self.raw(to, &b);
        }
    }

    /// A datagram waiting, if any.
    pub fn recv(&mut self) -> Option<(Vec<u8>, SocketAddr)> {
        let mut buf = [0u8; 2048];
        let (n, from) = self.tr.recv_from(&mut buf)?;
        self.bytes_rx += n as u64;
        self.pkts_rx += 1;
        Some((buf[..n].to_vec(), from))
    }
}

/// This machine's address on the local network (the one it would use to
/// reach the Internet; nothing is sent), if it has one.
pub fn lan_address() -> Option<std::net::IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_unspecified()).then_some(ip)
}
