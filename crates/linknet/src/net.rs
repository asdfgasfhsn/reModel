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
        recv_past_resets(|| UdpSocket::recv_from(self, buf))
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

/// The next datagram `recv` gives, past the errors a datagram socket reports in place of one: on
/// Windows a datagram sent to a port nobody listens on any more (a player who has gone) comes back
/// as "port unreachable", and the next read fails with "connection reset" once for it. That is not
/// the end of what is waiting (perf-2: it stopped the read, and the session read nothing more
/// until its next pump). A datagram larger than the buffer is an error there too (elsewhere it
/// arrives cut, and is refused by its size): it is passed over. None when nothing is waiting, or on another error.
fn recv_past_resets<T>(mut recv: impl FnMut() -> std::io::Result<T>) -> Option<T> {
    use std::io::ErrorKind::{ConnectionAborted, ConnectionRefused, ConnectionReset};
    for _ in 0..64 {
        match recv() {
            Ok(x) => return Some(x),
            Err(e) if matches!(e.kind(), ConnectionReset | ConnectionRefused | ConnectionAborted) => {}
            // (WSAEMSGSIZE.)
            Err(e) if cfg!(windows) && e.raw_os_error() == Some(10040) => {}
            Err(_) => return None,
        }
    }
    None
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
    /// What a datagram is read into: one byte more than is read (a larger datagram arrives cut
    /// to this and is refused whole), kept so a read neither clears nor allocates 16 KB.
    rx: Box<[u8]>,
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
            rx: vec![0u8; crate::wire::MAX_DATAGRAM + 1].into_boxed_slice(),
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
        let (n, from) = self.tr.recv_from(&mut self.rx)?;
        self.bytes_rx += n as u64;
        self.pkts_rx += 1;
        Some((self.rx[..n].to_vec(), from))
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Error, ErrorKind};

    #[test]
    fn a_connection_reset_from_an_earlier_send_does_not_end_the_read() {
        // perf-2: what a Windows socket gives after sending to a player who has gone.
        let mut seq = vec![
            Err(Error::from(ErrorKind::ConnectionReset)),
            Err(Error::from(ErrorKind::ConnectionRefused)),
            Ok(7),
            Err(Error::from(ErrorKind::WouldBlock)),
        ]
        .into_iter();
        assert_eq!(recv_past_resets(|| seq.next().unwrap()), Some(7));
        assert_eq!(recv_past_resets(|| seq.next().unwrap()), None, "nothing waiting");
        let mut other = vec![Err::<u8, _>(Error::from(ErrorKind::PermissionDenied)), Ok(1)].into_iter();
        assert_eq!(recv_past_resets(|| other.next().unwrap()), None, "another error ends it");
    }

    #[test]
    fn the_largest_data_packet_is_read_whole_and_a_larger_one_is_cut_and_refused() {
        // proto-6: a worst-case `von` packet of eight hosts (protocol 6 read 2,048 bytes).
        let rx = UdpSocket::bind("127.0.0.1:0").unwrap();
        let to = rx.local_addr().unwrap();
        let mut net = Net::new(rx, Faults::default()).unwrap();
        let tx = UdpSocket::bind("127.0.0.1:0").unwrap();
        // macOS sends no datagram larger than the socket's send buffer, 9,216 bytes unless asked. No
        // game's packet is that large (`wire`'s test of the game table), so only this one asks.
        #[cfg(target_os = "macos")]
        socket2::SockRef::from(&tx).set_send_buffer_size(1 << 16).unwrap();
        let worst = crate::wire::data_worst(crate::wire::MAX_HOSTS, crate::wire::MAX_BLOCK, 1);
        for n in [worst, crate::wire::MAX_DATAGRAM + 100] {
            let mut b = vec![7u8; n];
            b[..4].copy_from_slice(crate::wire::MAGIC);
            tx.send_to(&b, to).unwrap();
            let got = (0..1000).find_map(|_| {
                net.recv().or_else(|| {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    None
                })
            });
            if cfg!(windows) && n > crate::wire::MAX_DATAGRAM {
                assert!(got.is_none(), "passed over");
                continue;
            }
            let (bytes, _) = got.expect("the datagram arrives");
            assert_eq!(bytes.len(), n.min(crate::wire::MAX_DATAGRAM + 1));
            assert_eq!(crate::wire::header(&bytes).is_some(), n <= crate::wire::MAX_DATAGRAM, "{n} bytes");
        }
    }
}
