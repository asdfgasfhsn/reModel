//! Whole sessions in the simulator (`linknet::sim`): the real session, boundary exchange and
//! delay rule on a made-up clock and network, minutes of play in milliseconds, the same every
//! run. `make link-sim` runs these with a line per machine.
//!
//! The scenarios marked `should_panic` are the review's findings against today's code (the
//! report's ids: ctl-1 to 6): each asserts what the session should do and fails today, for the
//! reason its message names. A fix makes its scenario pass, and the `should_panic` goes with the
//! fix (proto-1 to 5 have: the session's edges; pace-3: the network pacer).

use linknet::sim::*;
use linknet::{Config, Faults, Host, HostStatus, Join, JoinStatus, SimClock};
use std::sync::Arc;

/// Loopback: a fraction of a millisecond each way.
fn lo() -> Faults {
    Faults { latency_ms: 0.3, ..Faults::default() }
}

fn dead() -> Faults {
    Faults { loss_pct: 100.0, ..Faults::default() }
}

/// Two machines a few milliseconds apart (as two players never start at the same instant).
fn pair() -> Vec<Plan> {
    vec![Plan::default(), Plan::at(0.007)]
}

/// A line per machine, for `make link-sim`.
fn report(name: &str, w: &World<LinkEnd>) {
    for (i, m) in w.m.iter().enumerate() {
        let t = &m.trace;
        let secs = t.per_sec.len().saturating_sub(1);
        println!(
            "{name:10} m{i}: {:6} boundaries, speed {:5.1}%, {:5} holds ({:6.2} s, longest {:5.0} ms), D {}{}",
            t.passed,
            t.speed(secs.min(5), secs) * 100.0,
            t.holds,
            t.held,
            t.longest * 1000.0,
            t.d_text(),
            t.ended.as_ref().map_or(String::new(), |e| format!(", ended at {:.1} s: {}", e.0, e.1)),
        );
    }
    if let Some(m) = w.m.first().filter(|m| !m.trace.shadow_d.is_empty()) {
        println!("{name:10} m0: {}", m.trace.shadow_text());
    }
}

/// Run in tenths of a second until `cond` holds or `limit` s; the time it stopped.
fn run_while(w: &mut World<LinkEnd>, limit: f64, mut cond: impl FnMut(&World<LinkEnd>) -> bool) -> f64 {
    while w.now() < limit && !cond(w) {
        let t = w.now() + 0.1;
        w.run_until(t);
    }
    w.now()
}

/// D in force on the session host (the one that decides) at `t`.
fn d_at(w: &World<LinkEnd>, t: f64) -> usize {
    w.m[0].trace.d_at(t)
}

/// The largest D the session host ran with from `t` on.
fn d_max_from(w: &World<LinkEnd>, t: f64) -> usize {
    let tr = &w.m[0].trace;
    tr.d_path.iter().filter(|x| x.0 >= t).map(|x| x.1).max().unwrap_or(0).max(tr.d_at(t))
}

// The simulator itself.

#[test]
fn a_clean_link_keeps_its_d_and_runs_at_full_speed_two_and_four_machines() {
    for n in [2, 4] {
        let plans = (0..n).map(|i| Plan::at(0.004 * i as f64)).collect();
        let mut w = World::link(n, &Lobby::default(), plans, |net| net.set_all(lo()));
        w.run_until(600.0);
        report(&format!("clean x{n}"), &w);
        w.check_views().unwrap();
        for (i, m) in w.m.iter().enumerate() {
            let t = &m.trace;
            assert_eq!(t.d_path.len(), 1, "{n} machines, machine {i}: D moved on a clean link: {}", t.d_text());
            assert!(t.held / 600.0 < 0.01, "{n} machines, machine {i}: held {:.2} s", t.held);
            assert!(t.speed(5, 600) > 0.99, "{n} machines, machine {i}: speed {:.3}", t.speed(5, 600));
            assert!(t.ended.is_none());
            // The lateness rule in shadow: measured, and D 2 is what the link needs.
            assert_eq!(t.target_max_from(10.0), Some(2), "{n} machines, machine {i}: {}", t.shadow_text());
        }
        assert_eq!(w.m[0].trace.shadow_d.len(), 1, "{n} machines: {}", w.m[0].trace.shadow_text());
        assert_eq!(w.m[0].end.link.shadow.pairs.len(), n * (n - 1) / 2, "every pair measured");
    }
}

#[test]
fn the_same_seed_is_the_same_run() {
    let run = |seed: u64| {
        let f = Faults { seed, ..Faults::preset("wifi-busy").unwrap() };
        let mut w = World::link(3, &Lobby::default(), vec![Plan::default(), Plan::at(0.005), Plan::at(0.011)], |n| {
            n.set_all(lo())
        });
        w.net.set_all(f);
        w.run_until(60.0);
        w.check_views().unwrap();
        (w.digest(), w.m[0].trace.holds)
    };
    let a = run(7);
    assert!(a.1 > 0, "the faults hold some boundaries");
    assert_eq!(a, run(7), "the same seed, the same run");
    assert_ne!(a.0, run(8).0, "another seed, another run");
}

#[test]
fn every_machine_gets_the_defined_view_while_d_moves_under_faults() {
    // Wi-Fi-like faults with D following the network: every change lands on every machine at
    // the same boundary, and every view is the definition's with the real records.
    let f = Faults { seed: 11, ..Faults::preset("wifi-bad").unwrap() };
    let plans = vec![Plan::default(), Plan::at(0.005), Plan::at(0.009)];
    let mut w = World::link(3, &Lobby::default(), plans, |n| n.set_all(lo()));
    w.net.set_all(f);
    w.run_until(120.0);
    report("wifi-bad", &w);
    w.check_views().unwrap();
    let ch: Vec<Vec<(u64, usize)>> =
        w.m.iter().map(|m| m.end.link.hub.changes().iter().map(|c| (c.from, c.d)).collect()).collect();
    assert!(!ch[0].is_empty(), "D moved");
    assert!(ch.iter().all(|c| c[..] == ch[0][..ch[0].len().min(c.len())]), "the same changes: {ch:?}");
}

#[test]
fn the_view_check_sees_a_wrong_view_and_a_missed_boundary() {
    let mut w = World::link(2, &Lobby::default(), pair(), |n| n.set_all(lo()));
    w.run_until(5.0);
    w.check_views().unwrap();
    let keep = w.m[1].end.synth.views.clone();
    w.m[1].end.synth.views[100].1 += 1;
    assert!(w.check_views().unwrap_err().contains("boundary 101 saw frame"));
    w.m[1].end.synth.views = keep;
    w.m[1].end.synth.views.remove(50);
    assert!(w.check_views().unwrap_err().contains("not one pass per boundary"));
}

// The delay rule (report section 2, ctl).

#[test]
#[should_panic(expected = "ctl-1")]
fn ctl_1_a_slow_peer_after_a_lowering_does_not_drive_d_up() {
    // D 4 at the start is lowered to 3 after its calm spell (25 s); from 28 s the joiner makes
    // 93% of its frames. Waiting for a slow machine is cured by no D. Today the undo after a
    // lowering stays armed 40 s and takes D up a frame every 4 s, to 8.
    let lobby = Lobby { delay: Some(4), ..Lobby::default() };
    let mut w =
        World::link(2, &lobby, vec![Plan::default(), Plan::at(0.007).slow_from(28.0, 0.93)], |n| n.set_all(lo()));
    w.run_until(90.0);
    report("ctl-1", &w);
    assert!(d_at(&w, 27.0) < 4, "setup: no lowering before the slowdown: {}", w.m[0].trace.d_text());
    assert!(
        d_max_from(&w, 28.0) <= d_at(&w, 28.0),
        "ctl-1: D rose for a slow peer after a lowering: {}",
        w.m[0].trace.d_text()
    );
}

#[test]
#[should_panic(expected = "ctl-2")]
fn ctl_2_after_an_outage_a_slow_link_gets_its_d() {
    // 30 s clean, a 4 s outage both ways, then 50 ms each way: D must reach what 50 ms needs
    // (4 at least) within 5 s. Today too few boundaries pass for any raise path to say anything
    // (fewer than 30 a second): D stays 2 and the game runs at about a third of its speed.
    let lobby = Lobby { delay: Some(2), ..Lobby::default() };
    let f = |seed| Faults {
        seed,
        phases: vec![(30.0, lo()), (4.0, dead()), (1000.0, Faults { latency_ms: 50.0, ..Faults::default() })],
        ..Faults::default()
    };
    let mut w = World::link(2, &lobby, pair(), |n| {
        n.set_link(0, 1, f(1));
        n.set_link(1, 0, f(2));
    });
    w.run_until(60.0);
    report("ctl-2", &w);
    let when = w.m[0].trace.d_reached(34.0, 4);
    assert!(
        when.is_some_and(|t| t <= 39.0),
        "ctl-2: D {} after the outage (speed {:.0}% from 40 s)",
        w.m[0].trace.d_text(),
        w.m[0].trace.speed(40, 60) * 100.0
    );
}

#[test]
#[should_panic(expected = "ctl-3")]
fn ctl_3_holds_no_d_cures_do_not_ratchet_d() {
    // The joiner makes 93% of its frames from 10 s, on a link with 3 ms of jitter: the host
    // waits for it at nearly every boundary, a little. No D cures that. Today D climbs a frame
    // every 120 s (when the futile guard's timer runs out) and never comes down.
    let lobby = Lobby { delay: Some(2), ..Lobby::default() };
    let mut w = World::link(2, &lobby, vec![Plan::default(), Plan::at(0.007).slow_from(10.0, 0.93)], |n| {
        n.set_both(0, 1, Faults { latency_ms: 0.3, jitter_ms: 3.0, seed: 3, ..Faults::default() })
    });
    w.run_until(400.0);
    report("ctl-3", &w);
    assert!(d_max_from(&w, 10.0) <= d_at(&w, 10.0), "ctl-3: D ratcheted for a slow peer: {}", w.m[0].trace.d_text());
}

/// 8 ms each way and 20% loss (a lost record, sent again 12 ms on, is late for D 2).
fn lossy(seed: u64) -> Faults {
    Faults { latency_ms: 8.0, loss_pct: 20.0, seed, ..Faults::default() }
}

#[test]
#[should_panic(expected = "ctl-4")]
fn ctl_4_trouble_after_a_lowering_is_met_again_promptly() {
    // Loss raises D 2 to 3 (about 2 s after it starts), the link calms and D comes back to 2,
    // and 45 s after the lowering (the undo's 40 s over) the same loss returns: D must go up
    // again as promptly as the first time. Today the futile guard of the first raise outlives
    // the lowering and the raise waits until 120 s after the first one.
    let lobby = Lobby { delay: Some(2), ..Lobby::default() };
    let mut w = World::link(2, &lobby, pair(), |n| n.set_all(lo()));
    w.run_until(10.0);
    w.net.set_both(0, 1, lossy(1));
    let raised = run_while(&mut w, 30.0, |w| d_at(w, w.now()) >= 3);
    assert!(raised < 15.0, "setup: the loss raised D by 15 s: {}", w.m[0].trace.d_text());
    w.net.set_all(lo());
    let lowered = run_while(&mut w, 150.0, |w| d_at(w, w.now()) <= 2);
    assert!(lowered < 150.0, "setup: D came back to 2: {}", w.m[0].trace.d_text());
    let back = lowered + 45.0;
    w.run_until(back);
    w.net.set_both(0, 1, lossy(11));
    w.run_until(back + 90.0);
    report("ctl-4", &w);
    let again = w.m[0].trace.d_reached(back, 3);
    assert!(
        again.is_some_and(|t| t <= back + 5.0),
        "ctl-4: the loss came back at {back:.1} s, D went up again at {again:?}: {}",
        w.m[0].trace.d_text()
    );
}

/// Burst loss: every lost run holds a record two frames or more.
fn bursts(seed: u64) -> Faults {
    Faults { latency_ms: 12.0, burst_pct: 15.0, burst_len: 2.0, burst_loss_pct: 100.0, seed, ..Faults::default() }
}

#[test]
#[should_panic(expected = "ctl-5")]
fn ctl_5_a_raise_on_time_held_does_not_block_the_next_raise() {
    // Control: burst loss at D = 3 raises D to 4 within 5 s.
    let lobby = Lobby { delay: Some(3), ..Lobby::default() };
    let mut w = World::link(2, &lobby, pair(), |n| n.set_all(lo()));
    w.run_until(10.0);
    w.net.set_both(0, 1, bursts(3));
    w.run_until(40.0);
    report("ctl-5 ctl", &w);
    assert!(w.m[0].trace.d_reached(10.0, 4).is_some_and(|t| t <= 15.0), "setup: the control raised D");
    // Long stalls raise D 2 to 3 on time held; 5 s later the same burst loss as the control.
    // D must go to 4 as promptly. Today the time raise leaves the share raise's baseline at
    // nothing, so every share counts as "not fallen" and the raise waits out the 120 s.
    let lobby = Lobby { delay: Some(2), ..Lobby::default() };
    let mut w = World::link(2, &lobby, pair(), |n| n.set_all(lo()));
    w.run_until(10.0);
    w.net.set_both(0, 1, Faults { latency_ms: 0.3, stall_ms: 80.0, stall_every_s: 1.0, seed: 5, ..Faults::default() });
    let raised = run_while(&mut w, 30.0, |w| d_at(w, w.now()) >= 3);
    assert!(raised < 20.0, "setup: the stalls raised D: {}", w.m[0].trace.d_text());
    w.net.set_all(lo());
    let back = raised + 5.0;
    w.run_until(back);
    w.net.set_both(0, 1, bursts(3));
    w.run_until(back + 130.0);
    report("ctl-5", &w);
    let next = w.m[0].trace.d_reached(back, 4);
    assert!(
        next.is_some_and(|t| t <= back + 10.0),
        "ctl-5: burst loss from {back:.1} s, D 4 at {next:?}: {}",
        w.m[0].trace.d_text()
    );
}

#[test]
#[should_panic(expected = "ctl-6")]
fn ctl_6_holds_only_the_peers_see_keep_d_up() {
    // Three machines, D 4 lowered to 3 after the calm spell; then the link between the two
    // joiners (not the host's) takes 25 ms each way and loses 8%: a lost record is late beyond
    // D 3, so the joiners are held a few ms on a few percent of their boundaries, and D 4 covers
    // it. The host is not held. Once D is back at 4 it must stay there. Today the lowering
    // reads the host's own holds and pings (and a peer's report rounded to 0 for a moment): D
    // goes down to 3 again every minute or two and back up after the joiners' holds.
    let lobby = Lobby { delay: Some(4), ..Lobby::default() };
    let plans = vec![Plan::default(), Plan::at(0.006), Plan::at(0.011)];
    let mut w = World::link(3, &lobby, plans, |n| n.set_all(lo()));
    let lowered = run_while(&mut w, 60.0, |w| d_at(w, w.now()) <= 3);
    assert!(lowered < 60.0, "setup: D was lowered: {}", w.m[0].trace.d_text());
    let t = lowered + 1.0;
    w.run_until(t);
    w.net.set_both(1, 2, Faults { latency_ms: 25.0, loss_pct: 12.0, seed: 9, ..Faults::default() });
    w.run_until(t + 225.0);
    report("ctl-6", &w);
    assert!(w.m[1].trace.holds > 50 && w.m[2].trace.holds > 50, "setup: the joiners were held");
    let tr = &w.m[0].trace;
    let low = tr.d_path.iter().filter(|x| x.0 >= t + 10.0).map(|x| x.1).chain([tr.d_at(t + 10.0)]).min().unwrap();
    assert!(low >= 4, "ctl-6: trouble between the joiners from {t:.1} s, D {}", tr.d_text());
}

// The session's edges (report section 2, proto).

#[test]
fn proto_1_a_player_lost_before_its_first_record_does_not_hold_the_others_for_ever() {
    // Three machines; the third never runs a frame (its game crashed while loading). After the
    // grace for a machine never heard from (30 s) it is a leaver with drop frame 0, and the
    // others must go on. Its board reads as never started. (Protocol 6: no hub held a record of
    // frame 0 to repeat, and both waited for ever.) The state checks go on too: a leaver's records
    // after its drop frame are its drop frame's, here a board not started.
    let plans = vec![Plan::default(), Plan::at(0.005), Plan { leave: Some((0.0, Exit::Vanish)), ..Plan::default() }];
    let mut w = World::link(3, &Lobby::default(), plans, |n| n.set_all(lo()));
    w.run_until(45.0);
    let checks: Vec<u64> = (0..2).map(|i| w.m[i].end.link.sess.stats.checks_ok).collect();
    w.run_until(90.0);
    report("proto-1", &w);
    w.check_views().unwrap();
    for (i, before) in checks.into_iter().enumerate() {
        let t = &w.m[i].trace;
        assert!(t.ended.is_none(), "proto-1: machine {i} ended: {:?}", t.ended);
        assert!(t.passed > 40 * 57, "proto-1: machine {i} passed only {} boundaries in 90 s", t.passed);
        assert_eq!(w.m[i].end.link.sess.drop_frame(2), Some(0), "proto-1: machine {i}");
        let more = w.m[i].end.link.sess.stats.checks_ok - before;
        assert!(more > 40, "proto-1: machine {i} compared {more} state checks from 45 s to 90 s");
    }
}

/// A lobby by hand on the simulated network: the host (machine 0) and joiners, polled every ms.
struct Room {
    clock: Arc<SimClock>,
    net: Network,
    host: Host,
    joins: Vec<Option<Join>>,
    t: f64,
}

impl Room {
    fn new(seats: usize) -> Room {
        let clock = SimClock::new();
        let net = Network::new(clock.clone(), seats);
        net.set_all(lo());
        let host = Host::on(cfg("host"), net.transport(0), clock.clone()).unwrap();
        Room { clock, net, host, joins: (1..seats).map(|_| None).collect(), t: 0.0 }
    }

    fn join(&mut self, i: usize, name: &str) {
        self.joins[i - 1] = Some(Join::on(cfg(name), Network::addr(0), self.net.transport(i), self.clock.clone()));
    }

    /// Poll everything for `secs`; `silent` joiners are not polled (gone without a word).
    /// The sessions that came out, by machine, and the host's failure if it failed.
    fn run(&mut self, secs: f64, silent: &[usize], out: &mut Vec<(usize, usize)>) -> Option<String> {
        let end = self.t + secs;
        let mut failed = None;
        while self.t < end {
            self.t += 0.001;
            self.clock.set(at(self.t));
            match self.host.poll() {
                HostStatus::Ready(s, _) => out.push((0, s.me)),
                HostStatus::Failed(e) => failed = Some(e),
                _ => {}
            }
            for (k, j) in self.joins.iter_mut().enumerate() {
                let i = k + 1;
                let Some(jn) = j.as_mut() else { continue };
                if silent.contains(&i) {
                    continue;
                }
                match jn.poll() {
                    JoinStatus::Params(p) => {
                        // The settings check: what the host expects of the index this joiner is at.
                        let idx = p.hosts.iter().position(|h| h.addr == Network::addr(i).to_string()).unwrap_or(99);
                        jn.accept(100 + idx as u64);
                    }
                    JoinStatus::Ready(s, _) => {
                        out.push((i, s.me));
                        *j = None;
                    }
                    JoinStatus::Failed(_) => *j = None,
                    _ => {}
                }
            }
        }
        failed
    }
}

fn cfg(name: &str) -> Config {
    config(name, &Lobby::default())
}

#[test]
fn proto_2_a_joiner_lost_in_the_lobby_does_not_stop_every_later_start() {
    // A joins and goes silent; the host drops it after the timeout. B joins, the host starts.
    // (Protocol 6: the host's list of the gone was never cleared, so the start aborted at once,
    // naming A.)
    let mut r = Room::new(3);
    let mut out = Vec::new();
    r.join(1, "a");
    r.run(1.0, &[], &mut out);
    r.run(6.0, &[1], &mut out);
    assert_eq!(r.host.players(), 1, "setup: the host dropped the silent joiner");
    r.join(2, "b");
    r.run(2.0, &[1], &mut out);
    assert_eq!(r.host.players(), 2, "setup: b is in");
    r.host.start(Some(2), Some(vec![1]), &|_, h| 100 + h as u64).unwrap();
    let failed = r.run(5.0, &[1], &mut out);
    assert!(failed.is_none(), "proto-2: the start failed: {failed:?}");
    out.sort();
    assert_eq!(out, vec![(0, 0), (2, 1)], "proto-2: the sessions");
}

#[test]
fn proto_3_a_joiner_keeps_a_right_index_when_an_earlier_one_leaves() {
    // A and B join (indices 1 and 2), A leaves the lobby with a goodbye, C joins, the host
    // starts with B and C. Each must have the index the start gives it, and the start succeed.
    // (Protocol 6: B kept index 2 from its welcome and C was given 2 as well.)
    let mut r = Room::new(4);
    let mut out = Vec::new();
    r.join(1, "a");
    r.run(0.5, &[], &mut out);
    r.join(2, "b");
    r.run(0.5, &[], &mut out);
    r.joins[0].as_mut().unwrap().leave();
    r.run(0.5, &[1], &mut out);
    r.join(3, "c");
    r.run(1.0, &[1], &mut out);
    assert_eq!(r.host.players(), 3, "setup: b and c are in");
    r.host.start(Some(2), Some(vec![1]), &|_, h| 100 + h as u64).unwrap();
    let failed = r.run(12.0, &[1], &mut out);
    out.sort();
    assert!(failed.is_none() && out == vec![(0, 0), (2, 1), (3, 2)], "proto-3: failed {failed:?}, sessions {out:?}");
}

#[test]
fn proto_4_two_close_leaves_settle_one_drop_frame_everywhere() {
    // Four machines; at 20 s the third goes silent, its last 100 ms of records reaching only the
    // fourth; the fourth reports what it holds of them to the second and loses its own link to
    // the host at about the same moment (the host and the second are 20 ms apart). The
    // survivors must agree one drop frame for the third and go on. The host (the agreer) settles
    // it and the second takes its word. (Protocol 6: each settled on its own; the host without the
    // fourth's report, as it left in the host's view first, the second with it: two drop frames,
    // and the next state check ended the session, or both waited.)
    for e in -3..=3i32 {
        let eps = e as f64 * 0.01;
        let t = 20.0;
        let plans = vec![
            Plan::default(),
            Plan::at(0.004),
            Plan { leave: Some((t, Exit::Vanish)), ..Plan::at(0.008) },
            Plan { leave: Some((t + 6.0, Exit::Vanish)), ..Plan::at(0.012) },
        ];
        let mut w = World::link(4, &Lobby::default(), plans, |n| {
            n.set_all(lo());
            n.set_both(0, 1, Faults { latency_ms: 20.0, ..Faults::default() });
        });
        w.run_until(t - 0.1);
        w.net.set_link(2, 0, dead());
        w.net.set_link(2, 1, dead());
        w.run_until(t + eps);
        w.net.set_link(3, 0, dead());
        w.run_until(t + 20.0);
        report(&format!("proto-4 {eps:+.2}"), &w);
        w.check_views().unwrap();
        let drops: Vec<_> = (0..2).map(|i| w.m[i].end.link.sess.drop_frame(2)).collect();
        for i in 0..2 {
            let tr = &w.m[i].trace;
            assert!(
                drops[0] == drops[1] && tr.ended.is_none() && tr.passed > 35 * 57,
                "proto-4: at {eps:+.2} s survivor {i}: drop frames {drops:?}, {} boundaries, ended {:?}",
                tr.passed,
                tr.ended
            );
        }
    }
}

#[test]
fn proto_4_the_report_of_a_host_that_left_since_does_not_set_the_drop_frame() {
    // Four machines; at 20 s the third goes silent, its last 100 ms of records reaching only the
    // fourth. The fourth reports the largest frame of the third's, and quits before any drop
    // frame is agreed (the second's report is slow to come): nobody left holds the third's
    // records up to its report. The host settles F from the reports of the hosts still in (its
    // own and the second's), which they hold, and both go on. (Counting the fourth's report set
    // an F no survivor could get by relay, and the session ended "records lost".)
    let t = 20.0;
    let plans = vec![
        Plan::default(),
        Plan::at(0.004),
        Plan { leave: Some((t, Exit::Vanish)), ..Plan::at(0.008) },
        Plan::at(0.012),
    ];
    let mut w = World::link(4, &Lobby::default(), plans, |n| n.set_all(lo()));
    w.run_until(t - 0.1);
    w.net.set_link(2, 0, dead());
    w.net.set_link(2, 1, dead());
    // The second's packets to the others take a second, its leave report among them.
    let slow = Faults { latency_ms: 1000.0, ..Faults::default() };
    w.net.set_link(1, 0, slow.clone());
    w.net.set_link(1, 3, slow);
    let noticed = run_while(&mut w, t + 10.0, |w| w.m[3].end.link.sess.live_peers() < 3);
    assert!(noticed < t + 10.0, "setup: the fourth never noticed the third leave");
    // Its report rides its next packets (a heartbeat at most 100 ms away), then it says goodbye.
    w.m[3].plan.leave = Some((noticed + 0.25, Exit::Quit));
    w.run_until(noticed + 0.5);
    assert_eq!(w.m[0].end.link.sess.drop_frame(2), None, "setup: F agreed before the fourth quit");
    w.net.set_link(1, 0, lo());
    w.run_until(t + 40.0);
    report("proto-4 late", &w);
    w.check_views().unwrap();
    let drops: Vec<_> = (0..2).map(|i| w.m[i].end.link.sess.drop_frame(2)).collect();
    for i in 0..2 {
        let tr = &w.m[i].trace;
        assert!(
            drops[0].is_some() && drops[0] == drops[1] && tr.ended.is_none() && tr.passed > 45 * 57,
            "proto-4 late: survivor {i}: drop frames {drops:?}, {} boundaries, ended {:?}",
            tr.passed,
            tr.ended
        );
    }
}

#[test]
fn proto_5_a_machine_alone_keeps_a_bounded_record_store() {
    // The joiner leaves at 10 s and the host plays on alone for 200 000 frames (about an hour):
    // its own records are kept only while a peer may still ask for them. (Before: nothing pruned
    // once no packet arrived, and every record stayed, about 120 MB an hour in a real game.)
    let p = Plan { leave: Some((10.0, Exit::Quit)), ..Plan::at(0.007) };
    let mut w = World::link(2, &Lobby::default(), vec![Plan::default(), p], |n| n.set_all(lo()));
    w.run_until(200_000.0 * FRAME);
    report("proto-5", &w);
    let s = &w.m[0].end.link.sess;
    assert!(s.alone(), "setup: alone");
    assert!(s.stored() <= 257, "proto-5: {} records held after {} boundaries alone", s.stored(), w.m[0].trace.passed);
}

// Pacing (report section 2, pace).

#[test]
fn pace_3_a_pause_is_not_a_hold() {
    // The joiner pauses 10 s at 30 s (its menu, a launcher over the game), later the host does.
    // A pause is not the network: D must not move, and no machine counts a hold for it (the
    // one waiting on a paused machine sees its pause flag). rc7 counted the joiner's pause as
    // one 10 s hold on the host and raised D about 2 s after it.
    let lobby = Lobby { delay: Some(2), ..Lobby::default() };
    let mut plans = pair();
    plans[1].pauses.push((30.0, 10.0));
    plans[0].pauses.push((70.0, 10.0));
    let mut w = World::link(2, &lobby, plans, |n| n.set_all(lo()));
    w.run_until(100.0);
    report("pace-3", &w);
    assert_eq!(w.m[0].trace.d_path.len(), 1, "pace-3: D moved over the pauses: {}", w.m[0].trace.d_text());
    for (i, m) in w.m.iter().enumerate() {
        assert!(m.trace.longest < 0.1, "pace-3: machine {i} counted a {:.1} s hold", m.trace.longest);
        let st = &m.end.link.stalls;
        assert!(st.longest < std::time::Duration::from_millis(100), "pace-3: machine {i}'s stall counts: {st:?}");
    }
}

#[test]
fn a_pause_that_begins_in_a_hold_is_not_counted_as_one() {
    // A slow link for a fixed D of 2 (25 ms each way, about 3 frames there and back): a
    // boundary is held most of the time, so each machine is held when its pause begins. The
    // wait in progress is dropped at the pause and starts again when the game runs again, so
    // no hold counts the pause's 10 s.
    let lobby = Lobby { delay: Some(2), auto: None, ..Lobby::default() };
    let mut plans = pair();
    plans[0].pauses.push((20.0, 10.0));
    plans[1].pauses.push((50.0, 10.0));
    let slow = Faults { latency_ms: 25.0, ..Faults::default() };
    let mut w = World::link(2, &lobby, plans, |n| n.set_all(slow));
    w.run_until(80.0);
    report("held-pause", &w);
    for (i, m) in w.m.iter().enumerate() {
        assert!(m.trace.holds > 100, "setup: machine {i} was held {} times", m.trace.holds);
        assert!(m.trace.longest < 1.0, "machine {i} counted a {:.1} s hold", m.trace.longest);
    }
}

#[test]
fn long_pauses_on_each_machine_move_neither_d_nor_the_speed_after() {
    // 10 s and 30 s pauses on each machine in turn, Automatic D: D stays, nothing counts as a
    // hold, and each machine runs at full speed between and after the pauses.
    let lobby = Lobby { delay: Some(2), ..Lobby::default() };
    let mut plans = pair();
    plans[0].pauses = vec![(20.0, 10.0), (100.0, 30.0)];
    plans[1].pauses = vec![(50.0, 10.0), (150.0, 30.0)];
    let mut w = World::link(2, &lobby, plans, |n| n.set_all(lo()));
    w.run_until(220.0);
    report("pauses", &w);
    for (i, m) in w.m.iter().enumerate() {
        assert_eq!(m.trace.d_path.len(), 1, "machine {i}: D moved: {}", m.trace.d_text());
        assert!(m.trace.longest < 0.1, "machine {i} counted a {:.1} s hold", m.trace.longest);
        assert!(m.trace.speed(190, 220) > 0.99, "machine {i}: {:.3} after the pauses", m.trace.speed(190, 220));
        assert!(m.trace.speed(35, 45) > 0.99, "machine {i}: {:.3} between them", m.trace.speed(35, 45));
    }
}

// Protocol 7's fields.

#[test]
fn a_joiner_learns_from_the_start_whether_d_follows_the_network() {
    // dead-1: the start carries the adaptive range, so a joiner's session knows D can move
    // (protocol 6: only the host's did, and the joiners said "fixed").
    for auto in [Some((2, 8)), None] {
        let lobby = Lobby { delay: Some(3), auto, ..Lobby::default() };
        let w = World::link(3, &lobby, vec![Plan::default(), Plan::at(0.005), Plan::at(0.009)], |n| n.set_all(lo()));
        for m in &w.m {
            assert_eq!(m.end.link.sess.adaptive, auto, "machine {}", m.end.link.sess.me);
        }
    }
}

#[test]
fn a_peer_says_when_it_is_paused_and_counts_every_hold_it_reports() {
    // The joiner pauses 5 s at 20 s, then from 30 s makes 93% of its frames: the host waits for
    // it at nearly every boundary. The host sees the joiner's pause flag, and the host's held
    // share as the joiner reads it counts every held boundary (in
    // protocol 6 only those that began a run of holds when the pings said D was enough: a few).
    let lobby = Lobby { delay: Some(2), auto: None, ..Lobby::default() };
    let joiner = Plan { pauses: vec![(20.0, 5.0)], ..Plan::at(0.007).slow_from(30.0, 0.93) };
    let mut w = World::link(2, &lobby, vec![Plan::default(), joiner], |n| n.set_all(lo()));
    let view = |w: &World<LinkEnd>, i: usize| w.m[i].end.link.sess.peer_views()[0];
    w.run_until(19.0);
    assert!(!view(&w, 0).paused);
    w.run_until(22.0);
    assert!(view(&w, 0).paused, "the host sees the joiner paused");
    w.run_until(40.0);
    report("pause+slow", &w);
    let (host, joiner) = (view(&w, 1), view(&w, 0));
    assert!(!joiner.paused, "the pause is over");
    assert!(host.held_pct > 50, "the host's held share as the joiner reads it: {}%", host.held_pct);
    assert_eq!(joiner.held_pct, 0, "the joiner is never held");
    // Sent, not measured yet: no share of frames made. The pair's lateness is measured: under a
    // frame (quarter frames) though the host is held at nearly every boundary.
    assert_eq!((host.made_pct, host.late[0]), (None, 0));
    assert!((0..4).contains(&host.late[1]), "{:?}", host.late);
}

// The lateness rule, in the shadow of the present one (report section 3.2; docs/hw/link-board.md
// 12.10): what it would set, next to what the present rule set.

#[test]
fn shadow_a_slow_link_asks_for_its_d_from_the_lateness() {
    // 50 ms each way from the start (about 2.9 frames): the pairs' half-sum says D 5, and the
    // shadow rule goes there in one step and stays. The present rule reads the pings (4).
    let lobby = Lobby { delay: Some(2), ..Lobby::default() };
    let mut w = World::link(2, &lobby, pair(), |n| n.set_all(Faults { latency_ms: 50.0, ..Faults::default() }));
    w.run_until(60.0);
    report("late-50ms", &w);
    let t = &w.m[0].trace;
    assert_eq!(t.target_max_from(20.0), Some(5), "{}", t.shadow_text());
    assert_eq!(t.shadow_d.iter().map(|x| x.1).collect::<Vec<_>>(), vec![2, 5], "{}", t.shadow_text());
    let p = w.m[0].end.link.shadow.pairs[0];
    assert!((p.half - 50.0 / linknet::late::FRAME_MS).abs() < 0.3, "{p:?}");
}

#[test]
fn shadow_a_slow_peer_moves_neither_the_target_nor_the_shadow_d() {
    // ctl-3's slow joiner (93% from 10 s, 3 ms of jitter) and ctl-1's (D 4, 93% from 28 s): the
    // host is held at nearly every boundary, but the half-sum is the link's and says D 2. The
    // shadow D comes down from 4 by its calm stretches and never rises.
    let lobby = Lobby { delay: Some(2), ..Lobby::default() };
    let mut w = World::link(2, &lobby, vec![Plan::default(), Plan::at(0.007).slow_from(10.0, 0.93)], |n| {
        n.set_both(0, 1, Faults { latency_ms: 0.3, jitter_ms: 3.0, seed: 3, ..Faults::default() })
    });
    w.run_until(200.0);
    report("late-ctl-3", &w);
    let t = &w.m[0].trace;
    assert!(t.holds > 5000, "setup: the host is held ({} holds)", t.holds);
    assert_eq!(t.target_max_from(0.0), Some(2), "{}", t.shadow_text());
    assert_eq!(t.shadow_d.len(), 1, "{}", t.shadow_text());
    let off = w.m[0].end.link.sess.lateness.offset_ms(1).unwrap();
    assert!(off > linknet::late::FRAME_MS, "the host's schedule is ahead of the slow joiner's: offset {off} ms");

    let lobby = Lobby { delay: Some(4), ..Lobby::default() };
    let mut w =
        World::link(2, &lobby, vec![Plan::default(), Plan::at(0.007).slow_from(28.0, 0.93)], |n| n.set_all(lo()));
    w.run_until(90.0);
    report("late-ctl-1", &w);
    let t = &w.m[0].trace;
    assert_eq!(t.target_max_from(0.0), Some(2), "{}", t.shadow_text());
    let ds: Vec<usize> = t.shadow_d.iter().map(|x| x.1).collect();
    assert_eq!(ds, vec![4, 3, 2], "{}", t.shadow_text());
    // About 30 s apart, the first 30 s after the first measure (about 1 s in).
    assert!((30.0..33.0).contains(&t.shadow_d[1].0) && (60.0..63.0).contains(&t.shadow_d[2].0), "{}", t.shadow_text());
    // Each change as it was made: the D in force and the target then (the present rule went on
    // raising D after).
    let link = &w.m[0].end.link;
    let ch: Vec<_> = link.shadow.changes.iter().map(|c| (c.d, c.in_force, c.target)).collect();
    assert_eq!(ch, vec![(3, 4, Some(2)), (2, 8, Some(2))], "{:?}", link.shadow.changes);
    assert_eq!(link.delay(), 8);
}

#[test]
fn shadow_after_an_outage_a_slow_link_gets_its_d_within_5_s() {
    // ctl-2: 30 s clean, a 4 s outage, then 50 ms each way. The present rule stays at 2; the
    // lateness says 5 within a few records and the shadow D goes there.
    let lobby = Lobby { delay: Some(2), ..Lobby::default() };
    let dead = Faults { loss_pct: 100.0, ..Faults::default() };
    let f = |seed| Faults {
        seed,
        phases: vec![(30.0, lo()), (4.0, dead.clone()), (1000.0, Faults { latency_ms: 50.0, ..Faults::default() })],
        ..Faults::default()
    };
    let mut w = World::link(2, &lobby, pair(), |n| {
        n.set_link(0, 1, f(1));
        n.set_link(1, 0, f(2));
    });
    w.run_until(60.0);
    report("late-ctl-2", &w);
    let t = &w.m[0].trace;
    assert_eq!(t.shadow_at(29.0), 2, "{}", t.shadow_text());
    assert!(t.shadow_at(39.0) == 5, "{}", t.shadow_text());
    assert!(t.target_max_from(34.0).unwrap() <= 6, "never above the need + 1: {}", t.shadow_text());
}

#[test]
fn shadow_both_ends_measure_a_one_way_stall_alike() {
    // 100 ms stalls about once a second on 1 -> 0 only. Machine 0 sees the stalled records
    // arrive in bursts; every frame of a burst is sent back to machine 1, so both ends form the
    // same half-sums (not machine 1 only each burst's newest and least late one).
    let lobby = Lobby { delay: Some(2), ..Lobby::default() };
    let mut w = World::link(2, &lobby, pair(), |n| {
        n.set_all(lo());
        n.set_link(1, 0, Faults { latency_ms: 0.3, stall_ms: 100.0, stall_every_s: 1.0, seed: 9, ..Faults::default() });
    });
    w.run_until(60.0);
    report("late-stall", &w);
    let l0 = &w.m[0].end.link.sess.lateness;
    let l1 = &w.m[1].end.link.sess.lateness;
    // Half-sums of 2 frames or more.
    let late = |h: &linknet::late::Hist| {
        h.0[linknet::late::Hist::bucket(1.01 * linknet::late::FRAME_MS)..].iter().sum::<u64>()
    };
    let (a, b) = (late(&l0.hist[1]), late(&l1.hist[0]));
    let (q0, q1) = (l0.quantile_ms(1).unwrap(), l1.quantile_ms(0).unwrap());
    println!("late-stall half-sums of 2 frames or more: m0 {a}, m1 {b}; 99th percentiles {q0:.1} and {q1:.1} ms");
    assert!(a > 100, "setup: stalled frames at machine 0: {:?}", l0.hist[1]);
    assert!(b * 10 >= a * 9, "machine 1 forms {b} late half-sums, machine 0 {a}");
    assert!((q0 - q1).abs() < 2.0, "99th percentiles: machine 0 {q0:.1} ms, machine 1 {q1:.1} ms");
}

#[test]
fn shadow_pauses_move_neither_the_target_nor_the_shadow_d() {
    // pace-3's pauses. The records made around a pause are late by the pause at one end and
    // early by it at the other, so their half-sum cancels it: a 5 s pause is measured and reads
    // as the link. (A lateness over about 8.19 s does not fit the stamp's field and is not
    // sent: the records around a 10 s pause are not measured at all.)
    for (secs, name) in [(5.0, "late-pause5"), (10.0, "late-pause")] {
        let lobby = Lobby { delay: Some(2), ..Lobby::default() };
        let mut plans = pair();
        plans[1].pauses.push((30.0, secs));
        plans[0].pauses.push((70.0, secs));
        let mut w = World::link(2, &lobby, plans, |n| n.set_all(lo()));
        w.run_until(100.0);
        report(name, &w);
        for m in &w.m {
            assert_eq!(m.trace.target_max_from(0.0), Some(2), "{secs} s: {}", m.trace.shadow_text());
        }
        assert_eq!(w.m[0].trace.shadow_d.len(), 1, "{secs} s: {}", w.m[0].trace.shadow_text());
        // Every frame the two made from the link up on is measured but those across a 10 s pause.
        let l = &w.m[0].end.link.sess.lateness;
        let made = w.m[0].trace.passed - l.from().unwrap();
        let measured = l.hist[1].total();
        println!("{name}: {measured} of {made} frames measured");
        if secs < 8.0 {
            assert!(measured + 1 >= made, "{secs} s: {measured} of {made} frames measured");
        } else {
            assert!(measured + 4 <= made, "{secs} s: {measured} of {made} frames measured");
        }
    }
}

#[test]
fn shadow_measures_from_the_link_up_not_the_load() {
    // The boards start at frame 1200 (about 21 s; before it the games are loading and the
    // link is not up): no frame before it is measured, and every frame from it on is.
    let lobby = Lobby { delay: Some(2), ..Lobby::default() };
    let mut w = World::link(2, &lobby, pair(), |n| n.set_all(lo()));
    for m in &mut w.m {
        m.end.synth.board = 1200;
    }
    w.run_until(15.0);
    for m in &w.m {
        assert_eq!(m.end.link.sess.lateness.from(), None, "not up yet");
        assert_eq!(m.trace.target_max_from(0.0), None, "{}", m.trace.shadow_text());
    }
    w.run_until(40.0);
    w.check_views().unwrap();
    for (i, m) in w.m.iter().enumerate() {
        let l = &m.end.link.sess.lateness;
        // The views take the boards' records D - 1 frames on.
        assert!((1200..1205).contains(&l.from().unwrap()), "machine {i}: from {:?}", l.from());
        let made = m.trace.passed - l.from().unwrap();
        assert!(l.hist[1 - i].total() + 2 >= made, "machine {i}: {} of {made}", l.hist[1 - i].total());
        assert_eq!(m.trace.target_max_from(0.0), Some(2), "{}", m.trace.shadow_text());
    }
}

#[test]
fn shadow_a_packet_whose_records_cannot_be_read_still_gives_its_stamps() {
    // A data packet whose records start from one this machine no longer holds (an old
    // acknowledgement) is not taken; its stamps are, since each is sent only once.
    use linknet::wire::{kind, Data, Writer, LATE_UNKNOWN};
    let lobby = Lobby { delay: Some(2), auto: None, ..Lobby::default() };
    let mut w = World::link(2, &lobby, pair(), |n| n.set_all(lo()));
    w.run_until(10.0);
    // Machine 1's records stop reaching machine 0: machine 1 measures machine 0's last records,
    // and machine 0 never sends their stamps.
    w.net.set_link(1, 0, dead());
    w.run_until(11.0);
    let latest = w.m[1].end.link.sess.peer_views()[0].latest;
    let total = |w: &World<LinkEnd>| w.m[1].end.link.sess.lateness.hist[0].total();
    let before = total(&w);
    // 2 s late (a half-sum of about a second: in the last bucket, which nothing else reaches).
    let stamps: Vec<(u8, i16)> = (0..8).map(|b| (b, 8000)).collect();
    let d = Data {
        session: w.m[1].end.link.sess.params.session,
        me: 0,
        latest,
        acks: vec![0, 0],
        late: vec![0, LATE_UNKNOWN],
        stamps,
        first: 10,
        count: 1,
        ..Data::default()
    };
    let mut wr = Writer::new(kind::DATA);
    d.encode(&mut wr);
    w.net.transport(0).send_to(&wr.0, Network::addr(1));
    let t = w.now() + 0.05;
    w.run_until(t);
    let last = linknet::late::Hist::BUCKETS - 1;
    let l = &w.m[1].end.link.sess.lateness;
    assert!(l.hist[0].0[last] >= 1, "the stamps were taken: {:?}", l.hist[0]);
    assert_eq!(total(&w) - before, l.hist[0].0[last], "only the packet's stamps were added");
}

#[test]
fn shadow_the_session_host_sees_a_slow_link_between_two_joiners() {
    // ctl-6's case: three machines, 25 ms each way between the two joiners only (about 1.4
    // frames: D 3). Host 0 measures neither end of it; the joiners' rows tell it.
    let lobby = Lobby { delay: Some(2), ..Lobby::default() };
    let plans = vec![Plan::default(), Plan::at(0.005), Plan::at(0.009)];
    let mut w = World::link(3, &lobby, plans, |n| {
        n.set_all(lo());
        n.set_both(1, 2, Faults { latency_ms: 25.0, seed: 5, ..Faults::default() });
    });
    w.run_until(40.0);
    report("late-joiners", &w);
    let sh = &w.m[0].end.link.shadow;
    let worst = sh.pairs.iter().max_by(|a, b| a.half.total_cmp(&b.half)).unwrap();
    assert_eq!((worst.a, worst.b, worst.need), (1, 2, 3), "{:?}", sh.pairs);
    assert_eq!(sh.target, Some(3));
    assert_eq!(sh.rule.as_ref().map(|r| r.d), Some(3));
    // A leaver's pairs go.
    w.m[2].plan.leave = Some((41.0, Exit::Quit));
    w.run_until(50.0);
    let sh = &w.m[0].end.link.shadow;
    assert_eq!(sh.pairs.iter().map(|p| (p.a, p.b)).collect::<Vec<_>>(), vec![(0, 1)]);
    assert_eq!(sh.target, Some(2));
    // And it is measured no more: what host 0 sends of it is "not measured".
    assert_eq!(w.m[0].end.link.sess.late[2], linknet::wire::LATE_UNKNOWN);
}

#[test]
fn shadow_a_node_that_leaves_before_the_link_up_does_not_stop_the_measure() {
    // Three machines whose boards start at frame 1200 (about 21 s); the third quits at 10 s,
    // while the games are still loading. Its records after its drop frame are a board not
    // started, so the survivors' link up must not wait for it: they measure from the boards'
    // start on all the same.
    let lobby = Lobby { delay: Some(2), ..Lobby::default() };
    let plans = vec![Plan::default(), Plan::at(0.005), Plan { leave: Some((10.0, Exit::Quit)), ..Plan::at(0.009) }];
    let mut w = World::link(3, &lobby, plans, |n| n.set_all(lo()));
    for m in &mut w.m {
        m.end.synth.board = 1200;
    }
    w.run_until(15.0);
    for m in &w.m[..2] {
        assert!(m.end.link.sess.drop_frame(2).is_some(), "setup: the third has left");
        assert_eq!(m.end.link.sess.lateness.from(), None, "not up yet");
    }
    w.run_until(40.0);
    for (i, m) in w.m[..2].iter().enumerate() {
        let from = m.end.link.sess.lateness.from();
        assert!(from.is_some_and(|f| (1200..1205).contains(&f)), "machine {i}: from {from:?}");
        assert_eq!(m.trace.target_max_from(0.0), Some(2), "machine {i}: {}", m.trace.shadow_text());
    }
}

#[test]
fn shadow_a_four_node_lobby_lowers_from_its_starting_d_on_a_calm_link() {
    // A four-node lobby starts at D 3 (the matrix's f4); on a clean link the target is 2, so
    // the host's shadow D comes down to 2 after its 30 s calm stretch, once, and no further.
    let lobby = Lobby { delay: Some(3), ..Lobby::default() };
    let plans = vec![Plan::default(), Plan::at(0.005), Plan::at(0.009), Plan::at(0.013)];
    let mut w = World::link(4, &lobby, plans, |n| n.set_all(lo()));
    w.run_until(70.0);
    report("late-f4", &w);
    for (i, m) in w.m.iter().enumerate() {
        assert_eq!(m.trace.target_max_from(0.0), Some(2), "machine {i}: {}", m.trace.shadow_text());
    }
    // The rule runs where D is decided: the session host.
    let t = &w.m[0].trace;
    let ds: Vec<usize> = t.shadow_d.iter().map(|x| x.1).collect();
    assert_eq!(ds, vec![3, 2], "{}", t.shadow_text());
    assert!((30.0..34.0).contains(&t.shadow_d[1].0), "{}", t.shadow_text());
}
