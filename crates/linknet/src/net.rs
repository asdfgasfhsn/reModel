//! The UDP socket with optional fault injection (added latency, jitter,
//! loss, bursts, duplication, reordering and stalls, for tests: `faults.rs`), shared by the lobby and the session.

use std::net::{SocketAddr, UdpSocket};
use std::time::Instant;

pub use crate::faults::Faults;
use crate::faults::{Pipe, Shaper};

pub struct Net {
    pub sock: UdpSocket,
    pub faults: Faults,
    shaper: Shaper,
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
    pub fn new(sock: UdpSocket, faults: Faults) -> std::io::Result<Net> {
        sock.set_nonblocking(true)?;
        Ok(Net {
            sock,
            shaper: Shaper::new(faults.clone()),
            start: Instant::now(),
            faults,
            delayed: Pipe::default(),
            bytes_tx: 0,
            bytes_rx: 0,
            pkts_tx: 0,
            pkts_rx: 0,
            lost_by_fault: 0,
        })
    }

    fn raw(&mut self, to: SocketAddr, bytes: &[u8]) {
        if self.sock.send_to(bytes, to).is_ok() {
            self.bytes_tx += bytes.len() as u64;
            self.pkts_tx += 1;
        }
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
        self.start.elapsed().as_secs_f64() * 1000.0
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
        match self.sock.recv_from(&mut buf) {
            Ok((n, from)) => {
                self.bytes_rx += n as u64;
                self.pkts_rx += 1;
                Some((buf[..n].to_vec(), from))
            }
            Err(_) => None,
        }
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
