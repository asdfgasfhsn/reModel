//! The link simulator (`linknet::sim`, docs/hw/link-board.md section 12.8) driving this
//! player's own session glue: [`NetPlay`] with its holds, its slip (`pacing::Slip`) and its
//! verdict (`netverdict::decide`, through `NetPlay::tick`), on the simulator's clock and
//! network, its frames run by the player's own pacer (`linknet::NetPacer`).

use crate::netplay::NetPlay;
use crate::netverdict::{Case, Kind, Who};
use linknet::sim::*;
use linknet::{Faults, NetLink, SimClock};

/// One player's machine in the simulator.
struct PlayEnd {
    np: NetPlay,
    synth: Synth,
    /// The verdict shown, each time it changed: (s, kind, about whom, which); and the lines
    /// logged (`NetPlay::verdict_change`).
    verdicts: Vec<(f64, Kind, Option<Who>, Case)>,
    logged: Vec<String>,
}

impl Endpoint for PlayEnd {
    fn boundary(&mut self, frame: u64) -> Pass {
        if self.np.boundary_of(frame, &mut self.synth) {
            Pass::Done
        } else if let Some(e) = &self.np.link.sess.end {
            Pass::End(e.clone())
        } else {
            Pass::Held
        }
    }

    fn keepalive(&mut self) {
        self.np.keepalive();
    }

    fn pump(&mut self) {
        self.np.pump();
    }

    fn link(&self) -> &NetLink {
        &self.np.link
    }

    fn link_mut(&mut self) -> &mut NetLink {
        &mut self.np.link
    }

    fn take_slip(&mut self) -> Option<std::time::Duration> {
        self.np.take_slip()
    }

    fn redraw(&mut self, at: f64, frames: u64) {
        self.np.tick(at, frames);
        self.logged.extend(self.np.verdict_change());
        if let Some(v) = self.np.panel.as_ref().map(|p| (p.verdict.kind, p.verdict.who, p.verdict.case)) {
            if self.verdicts.last().is_none_or(|l| (l.1, l.2, l.3) != v) {
                self.verdicts.push((at, v.0, v.1, v.2));
            }
        }
    }
}

/// `n` players of Sega Rally (its link geometry) through a lobby, following `plans`.
fn world(n: usize, lobby_cfg: &Lobby, plans: Vec<Plan>, setup: impl FnOnce(&Network)) -> World<PlayEnd> {
    world_of("srallyc", n, lobby_cfg, plans, setup)
}

/// The same with game `id`'s link data (its `LinkPlay`), on the same made-up records.
fn world_of(id: &str, n: usize, lobby_cfg: &Lobby, plans: Vec<Plan>, setup: impl FnOnce(&Network)) -> World<PlayEnd> {
    let clock = SimClock::new();
    let net = Network::new(clock.clone(), n);
    setup(&net);
    let play = romset::games::link_play(id).unwrap();
    let ends = lobby(&clock, &net, n, lobby_cfg)
        .into_iter()
        .map(|s| {
            let params = s.params.clone();
            let block = params.block as usize;
            PlayEnd {
                np: NetPlay::new(s, &params, play),
                synth: Synth { block, ..Synth::default() },
                verdicts: Vec::new(),
                logged: Vec::new(),
            }
        })
        .collect();
    World::new(clock, net, ends, plans)
}

fn lo() -> Faults {
    Faults { latency_ms: 0.3, ..Faults::default() }
}

fn report(name: &str, w: &World<PlayEnd>) {
    for (i, m) in w.m.iter().enumerate() {
        let t = &m.trace;
        let secs = t.per_sec.len().saturating_sub(1);
        let v: Vec<String> = m.end.verdicts.iter().map(|(at, _, who, c)| format!("{c:?}{who:?}@{at:.1}")).collect();
        println!(
            "{name:10} m{i}: speed {:5.1}%, {:5} holds, slipped {:.1} ms, D {}, verdicts {}",
            t.speed(secs.min(5), secs) * 100.0,
            t.holds,
            m.end.np.slipped_total().as_secs_f64() * 1000.0,
            t.d_text(),
            v.join(" ")
        );
    }
}

#[test]
fn a_clean_pair_reads_fine_on_both_machines_with_no_slip() {
    let mut w = world(2, &Lobby::default(), vec![Plan::default(), Plan::at(0.007)], |n| n.set_all(lo()));
    w.run_until(120.0);
    report("clean", &w);
    for (i, m) in w.m.iter().enumerate() {
        assert!(!m.end.verdicts.is_empty(), "machine {i}: no verdict shown");
        assert!(m.end.verdicts.iter().all(|v| v.1 == Kind::Fine), "machine {i}: {:?}", m.end.verdicts);
        assert_eq!(m.end.np.slipped_total(), std::time::Duration::ZERO, "machine {i} slipped");
        assert!(m.trace.speed(10, 120) > 0.99);
    }
}

#[test]
fn the_master_cabinet_leaving_is_said_as_its_game_has_it() {
    // Two machines; one quits at 20 s. The other's toasts after 40 s: the leave, and when the
    // leaver held node 0 (the master) the game's `MasterLeaves` line, if it has one.
    let toasts = |id: &str, leaver: usize| {
        let mut plans = vec![Plan::default(), Plan::at(0.007)];
        plans[leaver].leave = Some((20.0, linknet::sim::Exit::Quit));
        let mut w = world_of(id, 2, &Lobby { delay: Some(2), ..Lobby::default() }, plans, |n| n.set_all(lo()));
        assert_eq!(w.m[0].end.np.link.sess.nodes_of_host(0), [0], "the host holds node 0");
        w.run_until(40.0);
        w.m[1 - leaver].end.np.take_toasts()
    };
    let srallyc = romset::MasterLeaves::NextGameWaits.told().unwrap();
    let daytona = romset::MasterLeaves::RaceStalls.told().unwrap();
    assert_eq!(toasts("srallyc", 0), ["p1 left - racing on alone", srallyc]);
    assert_eq!(toasts("daytona", 0), ["p1 left - racing on alone", daytona]);
    // A slave leaving is only the leave; so is the master of a game not looked at.
    assert_eq!(toasts("srallyc", 1), ["p2 left - racing on alone"]);
    assert_eq!(toasts("manxtt", 0), ["p1 left - racing on alone"]);
}

#[test]
fn a_slow_joiner_is_named_on_both_machines() {
    let plans = vec![Plan::default(), Plan::at(0.007).slow_from(20.0, 0.9)];
    let mut w = world(2, &Lobby { delay: Some(2), ..Lobby::default() }, plans, |n| n.set_all(lo()));
    w.run_until(90.0);
    report("slow 90%", &w);
    let last = |i: usize| w.m[i].end.verdicts.last().map(|v| (v.1, v.2));
    assert_eq!(last(0), Some((Kind::Slow, Some(Who::Peer(1)))), "the host names the joiner");
    assert_eq!(last(1), Some((Kind::Slow, Some(Who::Me))), "the joiner names itself");
    // The player's hold record (the panel's strip, net.txt) reads the link's one hold timer:
    // the host waits on the joiner, the joiner on no one.
    let strip = |i: usize| w.m[i].end.np.holds.strip_held();
    assert!(strip(0) > 0, "the host's strip shows its holds");
    assert_eq!(strip(1), 0, "the joiner is never held");
    for i in 0..2 {
        let p = w.m[i].end.np.panel.clone().unwrap();
        // dead-4: the Held row's share and count are the strip's, one measure.
        assert_eq!(p.held_pct, p.held_count as f64 * 100.0 / p.strip.len() as f64, "machine {i}");
        // dead-1: the joiner knows D is automatic, as the host does.
        assert!(p.auto, "machine {i}: D shown as fixed");
    }
    // The host's report credits its holds to the one machine it waited for.
    assert!(w.m[0].end.np.report_text("srallyc", 1, None).contains("  waited for P2 ("));
}

#[test]
fn verdict_9_holds_are_not_credited_to_the_one_peer_left() {
    // Three machines; the slow one (P3) leaves at 40 s. The host's holds were P3's: the report
    // does not credit them to P2, the one left.
    let mut plans = vec![Plan::default(), Plan::at(0.007), Plan::at(0.011).slow_from(20.0, 0.9)];
    plans[2].leave = Some((40.0, linknet::sim::Exit::Quit));
    let mut w = world(3, &Lobby { delay: Some(2), ..Lobby::default() }, plans, |n| n.set_all(lo()));
    w.run_until(60.0);
    report("verdict-9", &w);
    let t = w.m[0].end.np.report_text("srallyc", 1, None);
    assert!(t.contains("holds    ") && !t.contains("waited for"), "{t}");
    assert_eq!(cases_from(&w, 0, 55.0), [(Case::Fine, None)], "{:?}", seq(&w, 0));
    // verdict-7: every change is logged, the settling after the slow machine left and the fine
    // after it too (both Fine; once they shared one key and the second was never logged).
    let log = &w.m[0].end.logged;
    assert_eq!(log.len(), 3, "{log:?}");
    assert!(log[0].starts_with("p3 is too slow"), "{log:?}");
    assert!(log[1].starts_with("Settling") && log[2].starts_with("Network fine"), "{log:?}");
}

#[test]
fn pauses_on_either_machine_bring_no_slow_verdict_and_no_change_of_d() {
    // 10 s and 30 s pauses on each machine in turn (the player's `REMODEL_TEST_NET_PAUSE`),
    // Automatic D. A pause is not a hold (pace-3): D stays, neither machine is called slow, and
    // after each pause the pair reads Fine again.
    let mut plans = vec![Plan::default(), Plan::at(0.007)];
    plans[0].pauses = vec![(20.0, 10.0), (100.0, 30.0)];
    plans[1].pauses = vec![(50.0, 10.0), (150.0, 30.0)];
    let mut w = world(2, &Lobby { delay: Some(2), ..Lobby::default() }, plans, |n| n.set_all(lo()));
    w.run_until(220.0);
    report("pauses", &w);
    for (i, m) in w.m.iter().enumerate() {
        assert_eq!(m.trace.d_path.len(), 1, "machine {i}: D moved: {}", m.trace.d_text());
        assert!(m.end.verdicts.iter().all(|v| v.1 != Kind::Slow), "machine {i}: {:?}", m.end.verdicts);
        assert_eq!(m.end.verdicts.last().map(|v| v.1), Some(Kind::Fine), "machine {i}: {:?}", m.end.verdicts);
        assert_eq!(m.end.np.holds.strip_held(), 0, "machine {i} counted holds");
    }
}

// The verdict's sequences (report section 3.4): each machine's verdict, as shown, over a session.

/// Machine `i`'s verdicts shown, as (s, which, about whom).
fn seq(w: &World<PlayEnd>, i: usize) -> Vec<(f64, Case, Option<Who>)> {
    w.m[i].end.verdicts.iter().map(|v| (v.0, v.3, v.2)).collect()
}

/// The cases shown from `t` s on (the one in force at `t` first).
fn cases_from(w: &World<PlayEnd>, i: usize, t: f64) -> Vec<(Case, Option<Who>)> {
    let s = seq(w, i);
    let before = s.iter().rev().find(|v| v.0 <= t).map(|v| (v.1, v.2));
    before.into_iter().chain(s.iter().filter(|v| v.0 > t).map(|v| (v.1, v.2))).collect()
}

#[test]
fn verdicts_clean_four_machines_fine_throughout() {
    let plans = (0..4).map(|i| Plan::at(0.003 * i as f64)).collect();
    let mut w = world(4, &Lobby::default(), plans, |n| n.set_all(lo()));
    w.run_until(90.0);
    report("clean 4", &w);
    for i in 0..4 {
        assert_eq!(cases_from(&w, i, 0.0), [(Case::Fine, None)], "machine {i}: {:?}", seq(&w, i));
    }
}

#[test]
fn verdicts_slow_peer_named_on_both_with_nothing_else_first() {
    // The joiner at 90% from 20 s: Fine, then Slow about the joiner on both machines (verdict-2,
    // verdict-4), never Ahead, Network or a machine naming itself wrongly.
    let plans = vec![Plan::default(), Plan::at(0.007).slow_from(20.0, 0.9)];
    let mut w = world(2, &Lobby { delay: Some(2), ..Lobby::default() }, plans, |n| n.set_all(lo()));
    w.run_until(90.0);
    report("slow 90", &w);
    assert_eq!(cases_from(&w, 0, 0.0), [(Case::Fine, None), (Case::Slow, Some(Who::Peer(1)))], "{:?}", seq(&w, 0));
    assert_eq!(cases_from(&w, 1, 0.0), [(Case::Fine, None), (Case::Slow, Some(Who::Me))], "{:?}", seq(&w, 1));
    // Named within 10 s of slowing.
    for i in 0..2 {
        let at = seq(&w, i).iter().find(|v| v.1 == Case::Slow).map(|v| v.0);
        assert!(at.is_some_and(|t| t <= 30.0), "machine {i}: {at:?}");
    }
    // A peer only slightly slow (97%: under a millisecond a frame) is named the same way.
    let plans = vec![Plan::default(), Plan::at(0.007).slow_from(20.0, 0.97)];
    let mut w = world(2, &Lobby { delay: Some(2), ..Lobby::default() }, plans, |n| n.set_all(lo()));
    w.run_until(90.0);
    report("slow 97", &w);
    assert_eq!(cases_from(&w, 0, 40.0), [(Case::Slow, Some(Who::Peer(1)))], "{:?}", seq(&w, 0));
    assert_eq!(cases_from(&w, 1, 40.0), [(Case::Slow, Some(Who::Me))], "{:?}", seq(&w, 1));
}

#[test]
fn verdicts_slow_redraws_are_fine() {
    // A joiner that redraws every 50 ms (its frames on the pacer's timer): fine on both.
    let plans = vec![Plan::default(), Plan { redraw: 0.05, ..Plan::at(0.007) }];
    let mut w = world(2, &Lobby::default(), plans, |n| n.set_all(lo()));
    w.run_until(90.0);
    report("redraw 50", &w);
    for i in 0..2 {
        assert_eq!(cases_from(&w, i, 0.0), [(Case::Fine, None)], "machine {i}: {:?}", seq(&w, i));
    }
}

#[test]
fn verdicts_a_machine_on_a_fast_clock_is_ahead_on_both() {
    // The joiner's clock 10% fast from 20 s: it waits at every boundary, ahead by about D - 1
    // frames; the session keeps its speed. Ahead about the joiner on both machines.
    let plans = vec![Plan::default(), Plan::at(0.007).slow_from(20.0, 1.1)];
    let mut w = world(2, &Lobby { delay: Some(3), auto: None, ..Lobby::default() }, plans, |n| n.set_all(lo()));
    w.run_until(90.0);
    report("fast 110", &w);
    assert_eq!(cases_from(&w, 0, 0.0), [(Case::Fine, None), (Case::Ahead, Some(Who::Peer(1)))], "{:?}", seq(&w, 0));
    assert_eq!(cases_from(&w, 1, 0.0), [(Case::Fine, None), (Case::Ahead, Some(Who::Me))], "{:?}", seq(&w, 1));
}

#[test]
fn verdicts_spikes_and_an_outage_are_the_network_and_then_fine() {
    let never_a_machine = |w: &World<PlayEnd>, i: usize| {
        let s = cases_from(w, i, 0.0);
        assert!(
            s.iter().all(|v| !matches!(v.0, Case::Slow | Case::Ahead | Case::Lining)),
            "machine {i}: {:?}",
            seq(w, i)
        );
    };
    // The Over Rev spike (calm 40 s at 12.5 ms each way, then 20 s of bursts), Sharp: D covers
    // it within a second; the few holds before are the network's, never a machine's; fine after.
    let mut f = linknet::Faults::parse("overrev-spike,seed=7");
    f.cycle = false;
    let mut w = world(2, &Lobby::default(), vec![Plan::default(), Plan::at(0.007)], |n| n.set_all(lo()));
    w.net.set_both(0, 1, f);
    w.run_until(120.0);
    report("overrev", &w);
    for i in 0..2 {
        never_a_machine(&w, i);
        // The holds came before the raise, at D 2: judged against the least D of the last 5 s,
        // the records that held them were later than D covered, so Network spikes.
        assert!(cases_from(&w, i, 40.0).iter().any(|v| v.0 == Case::Spikes), "machine {i}: {:?}", seq(&w, i));
        assert_eq!(cases_from(&w, i, 39.0)[0].0, Case::Fine, "machine {i}: fine before: {:?}", seq(&w, i));
        assert_eq!(cases_from(&w, i, 110.0), [(Case::Fine, None)], "machine {i}: fine after: {:?}", seq(&w, i));
    }
    // Spikes past what Sharp's D (at most 5) covers: 30 s of 20 ms each way plus up to 70 ms.
    // The network on both machines, fine again after.
    let f = linknet::Faults {
        phases: vec![
            (40.0, lo()),
            (30.0, linknet::Faults { latency_ms: 20.0, jitter_ms: 70.0, ..linknet::Faults::default() }),
            (1000.0, lo()),
        ],
        ..linknet::Faults::default()
    };
    let mut w = world(2, &Lobby::default(), vec![Plan::default(), Plan::at(0.007)], |n| n.set_all(f));
    w.run_until(120.0);
    report("jitter 70", &w);
    for i in 0..2 {
        never_a_machine(&w, i);
        assert!(
            cases_from(&w, i, 45.0).iter().any(|v| matches!(v.0, Case::Spikes | Case::Late)),
            "machine {i}: {:?}",
            seq(&w, i)
        );
        assert_eq!(cases_from(&w, i, 39.0)[0].0, Case::Fine, "machine {i}: {:?}", seq(&w, i));
        assert_eq!(cases_from(&w, i, 100.0), [(Case::Fine, None)], "machine {i}: {:?}", seq(&w, i));
    }
    // A 4 s outage both ways at 30 s: no records while it lasts, the late records after it,
    // then fine; never a machine named.
    let f = linknet::Faults {
        phases: vec![
            (30.0, lo()),
            (4.0, linknet::Faults { loss_pct: 100.0, ..linknet::Faults::default() }),
            (1000.0, lo()),
        ],
        ..linknet::Faults::default()
    };
    let mut w = world(2, &Lobby::default(), vec![Plan::default(), Plan::at(0.007)], |n| n.set_all(f));
    w.run_until(70.0);
    report("outage", &w);
    for i in 0..2 {
        never_a_machine(&w, i);
        // In order: no records, then the records the outage made late, then fine.
        let s: Vec<Case> = cases_from(&w, i, 29.0).into_iter().map(|v| v.0).collect();
        assert_eq!(s, [Case::Fine, Case::Silent, Case::Spikes, Case::Fine], "machine {i}: {:?}", seq(&w, i));
    }
}

#[test]
fn verdicts_spikes_between_two_others_are_seen_by_every_machine() {
    // Three machines, 20 ms plus up to 70 ms each way between machines 1 and 2 only, from 40 s
    // to 70 s. Machine 0's own pairs are clean, but it waits for the two that wait for each
    // other: every machine names the network, from the rows every machine sends.
    let f = linknet::Faults {
        phases: vec![
            (40.0, lo()),
            (30.0, linknet::Faults { latency_ms: 20.0, jitter_ms: 70.0, ..linknet::Faults::default() }),
            (1000.0, lo()),
        ],
        ..linknet::Faults::default()
    };
    let plans = (0..3).map(|i| Plan::at(0.003 * i as f64)).collect();
    let mut w = world(3, &Lobby::default(), plans, |n| n.set_all(lo()));
    w.net.set_both(1, 2, f);
    w.run_until(110.0);
    report("jitter 1-2", &w);
    for i in 0..3 {
        let s = cases_from(&w, i, 0.0);
        assert!(s.iter().all(|v| !matches!(v.0, Case::Slow | Case::Ahead)), "machine {i}: {:?}", seq(&w, i));
        assert_eq!(cases_from(&w, i, 39.0)[0].0, Case::Fine, "machine {i}: {:?}", seq(&w, i));
        assert!(cases_from(&w, i, 40.0).iter().any(|v| v.0 == Case::Spikes), "machine {i}: {:?}", seq(&w, i));
        assert_eq!(cases_from(&w, i, 100.0), [(Case::Fine, None)], "machine {i}: {:?}", seq(&w, i));
    }
}

#[test]
fn verdicts_holds_before_a_raise_are_the_networks() {
    // At 40 s the link steps from loopback to 25 ms each way (D 3). D rises within a second;
    // the holds before it, still in the held share for 4 s, were records later than the D of
    // then (2) covered: the network's, though D 3 covers them now.
    let f = linknet::Faults {
        phases: vec![(40.0, lo()), (1000.0, linknet::Faults { latency_ms: 25.0, ..linknet::Faults::default() })],
        ..linknet::Faults::default()
    };
    let mut w = world(2, &Lobby::default(), vec![Plan::default(), Plan::at(0.007)], |n| n.set_all(f));
    w.run_until(70.0);
    report("step 25", &w);
    for i in 0..2 {
        assert_eq!(w.m[i].trace.d_at(45.0), 3, "{}", w.m[i].trace.d_text());
        let s = cases_from(&w, i, 39.0);
        assert_eq!(s.first().map(|v| v.0), Some(Case::Fine), "machine {i}: {:?}", seq(&w, i));
        assert!(s.iter().all(|v| matches!(v.0, Case::Fine | Case::Spikes)), "machine {i}: {:?}", seq(&w, i));
        assert!(s.iter().any(|v| v.0 == Case::Spikes), "machine {i}: {:?}", seq(&w, i));
        assert_eq!(cases_from(&w, i, 60.0), [(Case::Fine, None)], "machine {i}: {:?}", seq(&w, i));
    }
}

#[test]
fn issue_54_a_machine_that_stops_a_moment_is_named_as_stopped_not_slow() {
    // Three machines; P3's game stops 1.1 s at 40 s and 0.4 s again 350 ms after it runs again
    // (a tester's PC stalled 0.2 to 2.2 s now and then). Every machine waits for it. On every
    // machine: P3 named as stopped for 1.1 s within a few seconds, cleared a few seconds later,
    // never too slow (nor anything else but fine), and D stays.
    let mut plans: Vec<Plan> = (0..3).map(|i| Plan::at(0.003 * i as f64)).collect();
    plans[2].stops = vec![(40.0, 1.1), (41.45, 0.4)];
    let mut w = world(3, &Lobby::default(), plans, |n| n.set_all(lo()));
    w.run_until(70.0);
    report("stops", &w);
    for i in 0..3 {
        let who = if i == 2 { Who::Me } else { Who::Peer(2) };
        assert_eq!(
            cases_from(&w, i, 39.0),
            [(Case::Fine, None), (Case::Stopped, Some(who)), (Case::Fine, None)],
            "machine {i}: {:?}",
            seq(&w, i)
        );
        let s = seq(&w, i);
        let on = s.iter().find(|v| v.1 == Case::Stopped).unwrap().0;
        let off = s.iter().find(|v| v.0 > on && v.1 == Case::Fine).unwrap().0;
        assert!(on < 45.0 && off - on >= 2.0 && off < 52.0, "machine {i}: shown {on:.1} to {off:.1} s");
        let line = w.m[i].end.logged.iter().find(|l| l.contains("paused")).cloned().unwrap_or_default();
        let name = if i == 2 { "This machine" } else { "p3" };
        assert!(
            line.starts_with(&format!("{name} paused for 1.1 s (its program didn't run; often background software)")),
            "machine {i}: {:?}",
            w.m[i].end.logged
        );
        assert_eq!(w.m[i].trace.d_path.len(), 1, "machine {i}: D moved: {}", w.m[i].trace.d_text());
    }
}

#[test]
fn issue_54_a_machine_slow_all_the_time_is_still_too_slow() {
    // The same three machines, P3 at 90% from 40 s (no stop): too slow, on every machine.
    let mut plans: Vec<Plan> = (0..3).map(|i| Plan::at(0.003 * i as f64)).collect();
    plans[2] = plans[2].clone().slow_from(40.0, 0.9);
    let mut w = world(3, &Lobby { delay: Some(2), ..Lobby::default() }, plans, |n| n.set_all(lo()));
    w.run_until(70.0);
    report("slow p3", &w);
    for i in 0..3 {
        let who = if i == 2 { Who::Me } else { Who::Peer(2) };
        assert_eq!(cases_from(&w, i, 60.0), [(Case::Slow, Some(who))], "machine {i}: {:?}", seq(&w, i));
        assert!(seq(&w, i).iter().all(|v| v.1 != Case::Stopped), "machine {i}: {:?}", seq(&w, i));
    }
}

#[test]
fn issue_45_pauses_of_70_to_230_ms_read_as_pauses_never_as_slow() {
    // P2's main thread paused 70 to 230 ms (several in a few seconds, then one now and then):
    // on every machine P2 is named as paused (the longest of the last 5 s), never too slow, and
    // never anything but fine afterwards; D stays.
    let mut plans: Vec<Plan> = (0..3).map(|i| Plan::at(0.003 * i as f64)).collect();
    plans[1].stops = vec![(40.0, 0.146), (40.4, 0.136), (41.2, 0.068), (41.9, 0.09), (42.5, 0.077), (80.0, 0.23)];
    let mut w = world(3, &Lobby::default(), plans, |n| n.set_all(lo()));
    w.run_until(110.0);
    report("pauses", &w);
    for i in 0..3 {
        let who = if i == 1 { Who::Me } else { Who::Peer(1) };
        let s = seq(&w, i);
        assert!(s.iter().all(|v| v.1 != Case::Slow), "machine {i}: {s:?}");
        assert!(s.iter().any(|v| v.1 == Case::Stopped && v.2 == Some(who)), "machine {i}: {s:?}");
        assert_eq!(s.last().map(|v| v.1), Some(Case::Fine), "machine {i}: {s:?}");
        let line = w.m[i].end.logged.iter().find(|l| l.contains("paused for")).cloned().unwrap_or_default();
        let name = if i == 1 { "This machine" } else { "p2" };
        assert!(
            line.starts_with(&format!("{name} paused for 0."))
                && line.contains("(its program didn't run; often background software)"),
            "machine {i}: {:?}",
            w.m[i].end.logged
        );
        assert_eq!(w.m[i].trace.d_path.len(), 1, "machine {i}: D moved: {}", w.m[i].trace.d_text());
    }
}

#[test]
fn issue_45_a_long_wait_is_no_records_never_a_stale_too_slow() {
    // P2 makes 97% of its frames from 10 s (the host may name it slow). At 20 s nothing from
    // either joiner reaches the host any more: it waits on its frame (the 12 s timeout), and its
    // verdict must read "no records" from a few seconds in, not stay at "P2 too slow".
    let mut plans: Vec<Plan> = (0..3).map(|i| Plan::at(0.003 * i as f64)).collect();
    plans[1] = plans[1].clone().slow_from(10.0, 0.97);
    let mut w = world(3, &Lobby::default(), plans, |n| n.set_all(lo()));
    w.run_until(20.0);
    w.net.set_link(1, 0, Faults { loss_pct: 100.0, ..Faults::default() });
    w.net.set_link(2, 0, Faults { loss_pct: 100.0, ..Faults::default() });
    w.run_until(31.0);
    report("long wait", &w);
    let s = seq(&w, 0);
    let silent = s.iter().find(|v| v.0 > 20.0 && v.1 == Case::Silent).map(|v| v.0);
    let silent = silent.unwrap_or_else(|| panic!("the host never read no records: {s:?}"));
    assert!(silent < 26.0, "no records shown at {silent:.1} s: {s:?}");
    assert!(s.iter().all(|v| !(v.0 > silent && v.1 == Case::Slow)), "{s:?}");
    assert_eq!(s.last().map(|v| v.1), Some(Case::Silent), "{s:?}");
}

/// A Model 3 set's session runs on its board model's thread: what the window
/// has of it for the overlay, the badge and a report comes across
/// (`m3::net_tick`), a player who left as a notice.
#[test]
fn a_model_3_session_tells_its_window_how_it_goes() {
    let mut plans = vec![Plan::default(), Plan::at(0.007)];
    plans[1].leave = Some((20.0, linknet::sim::Exit::Quit));
    let mut w = world_of("scud", 2, &Lobby { delay: Some(2), ..Lobby::default() }, plans, |n| n.set_all(lo()));
    w.run_until(15.0);
    let (panel, text, _) = crate::m3::net_told(&mut w.m[0].end.np, "scud", 900);
    assert_eq!(panel.map(|p| (p.players, p.verdict.kind)), Some((2, Kind::Fine)));
    let text = text.unwrap();
    assert!(text.contains("scud") && text.contains("P2"), "{text}");
    w.run_until(40.0);
    assert_eq!(crate::m3::net_told(&mut w.m[0].end.np, "scud", 2400).2, ["p2 left - racing on alone"]);
}
