//! The link simulator (`linknet::sim`, docs/hw/link-board.md section 12.8) driving this
//! player's own session glue: [`NetPlay`] with its holds, its slip (`pacing::Slip`) and its
//! verdict (`netverdict::decide`, through `NetPlay::tick`), on the simulator's clock and
//! network, its frames run by the player's own pacer (`linknet::NetPacer`).

use crate::netplay::NetPlay;
use crate::netverdict::{Kind, Who};
use linknet::sim::*;
use linknet::{Faults, NetLink, SimClock};

/// One player's machine in the simulator.
struct PlayEnd {
    np: NetPlay,
    synth: Synth,
    /// The verdict shown, each time it changed: (s, kind, about whom).
    verdicts: Vec<(f64, Kind, Option<Who>)>,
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
        self.np.tick(at, frames, None);
        if let Some(v) = self.np.panel.as_ref().map(|p| (p.verdict.kind, p.verdict.who)) {
            if self.verdicts.last().is_none_or(|l| (l.1, l.2) != v) {
                self.verdicts.push((at, v.0, v.1));
            }
        }
    }
}

/// `n` players of Sega Rally (its link geometry) through a lobby, following `plans`.
fn world(n: usize, lobby_cfg: &Lobby, plans: Vec<Plan>, setup: impl FnOnce(&Network)) -> World<PlayEnd> {
    let clock = SimClock::new();
    let net = Network::new(clock.clone(), n);
    setup(&net);
    let play = romset::games::link_play("srallyc").unwrap();
    let ends = lobby(&clock, &net, n, lobby_cfg)
        .into_iter()
        .map(|s| {
            let params = s.params.clone();
            let block = params.block as usize;
            PlayEnd {
                np: NetPlay::new(s, &params, play),
                synth: Synth { block, ..Synth::default() },
                verdicts: Vec::new(),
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
        let v: Vec<String> = m.end.verdicts.iter().map(|(at, k, who)| format!("{k:?}{who:?}@{at:.1}")).collect();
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
}

#[test]
fn pauses_on_either_machine_bring_no_slow_verdict_and_no_change_of_d() {
    // 10 s and 30 s pauses on each machine in turn (photo mode, the launcher over the game),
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
