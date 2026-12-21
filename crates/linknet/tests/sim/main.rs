//! Whole sessions in the simulator (`linknet::sim`): the real session, boundary exchange and
//! delay rule on a made-up clock and network, minutes of play in milliseconds, the same every
//! run. `make link-sim` runs these with a line per machine.
//!
//! The review's findings (the report's ids: ctl-1 to 6, proto-1 to 5, pace-3) each have a
//! scenario that asserts what the session should do; they failed on rc7's code for the reason
//! their messages name, and pass since their fixes. The delay scenarios run under both delay
//! profiles (`late::Profile`: Sharp and Smooth).

use linknet::sim::*;
use linknet::{Config, Faults, Host, HostStatus, Join, JoinStatus, Notice, Profile, SimClock};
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
    if let Some(m) = w.m.first() {
        println!("{name:10} m0: {}", m.trace.path_text());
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

/// The session host's path of D and of the target, for messages.
fn path(w: &World<LinkEnd>) -> String {
    w.m[0].trace.path_text()
}

/// A lobby of `profile` starting at D `d` (None: from the pings), D following the network.
fn auto(profile: Profile, d: Option<usize>) -> Lobby {
    Lobby { delay: d, profile, ..Lobby::default() }
}

// The simulator itself.

#[test]
fn a_clean_link_keeps_its_d_and_runs_at_full_speed_two_and_four_machines() {
    for profile in Profile::ALL {
        for n in [2, 4] {
            let plans = (0..n).map(|i| Plan::at(0.004 * i as f64)).collect();
            let lobby = auto(profile, Some(2));
            let mut w = World::link(n, &lobby, plans, |net| net.set_all(lo()));
            w.run_until(600.0);
            let name = format!("clean x{n} {}", profile.name());
            report(&name, &w);
            w.check_views().unwrap();
            for (i, m) in w.m.iter().enumerate() {
                let t = &m.trace;
                assert_eq!(t.d_path.len(), 1, "{name}, machine {i}: D moved on a clean link: {}", t.path_text());
                assert!(t.held / 600.0 < 0.01, "{name}, machine {i}: held {:.2} s", t.held);
                assert!(t.speed(5, 600) > 0.99, "{name}, machine {i}: speed {:.3}", t.speed(5, 600));
                assert!(t.ended.is_none());
                // Measured, and D 2 is what the link needs.
                assert_eq!(t.target_max_from(10.0), Some(2), "{name}, machine {i}: {}", t.path_text());
            }
            assert_eq!(w.m[0].end.link.need.pairs.len(), n * (n - 1) / 2, "every pair measured");
        }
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

// The delay rule (report section 2, ctl; section 4's delay scenarios), under both profiles.

#[test]
fn ctl_1_a_slow_peer_after_a_lowering_does_not_drive_d_up() {
    // D 4 at the start; from 28 s the joiner makes 93% of its frames. Waiting for a slow machine
    // is cured by no D. (rc7: a lowering at 25 s, then the undo, armed for 40 s, took D up a
    // frame every 4 s, to 8.) The lateness is the link's (D 2): D comes down and stays.
    for profile in Profile::ALL {
        let mut w = World::link(
            2,
            &auto(profile, Some(4)),
            vec![Plan::default(), Plan::at(0.007).slow_from(28.0, 0.93)],
            |n| n.set_all(lo()),
        );
        w.run_until(120.0);
        report(&format!("ctl-1 {}", profile.name()), &w);
        w.check_views().unwrap();
        let tr = &w.m[0].trace;
        assert!(tr.holds > 3000, "setup: the host waits for the slow joiner ({} holds)", tr.holds);
        assert!(tr.d_path.windows(2).all(|x| x[1].1 < x[0].1), "ctl-1 {}: D rose: {}", profile.name(), path(&w));
        assert_eq!(tr.d_at(120.0), 2, "ctl-1 {}: {}", profile.name(), path(&w));
        assert_eq!(tr.target_max_from(0.0), Some(2), "{}", path(&w));
    }
}

#[test]
fn ctl_2_after_an_outage_a_slow_link_gets_its_d() {
    // 30 s clean, a 4 s outage both ways, then 50 ms each way (about 2.9 frames: D 5): D must
    // reach 5 within 5 s, and stay there. (rc7: too few boundaries passed for any raise path to
    // say anything, D stayed 2 and the game ran at about a third of its speed.)
    for profile in Profile::ALL {
        let f = |seed| Faults {
            seed,
            phases: vec![(30.0, lo()), (4.0, dead()), (1000.0, Faults { latency_ms: 50.0, ..Faults::default() })],
            ..Faults::default()
        };
        let mut w = World::link(2, &auto(profile, Some(2)), pair(), |n| {
            n.set_link(0, 1, f(1));
            n.set_link(1, 0, f(2));
        });
        w.run_until(90.0);
        report(&format!("ctl-2 {}", profile.name()), &w);
        w.check_views().unwrap();
        let tr = &w.m[0].trace;
        assert_eq!(tr.d_at(29.0), 2, "{}", path(&w));
        let when = tr.d_reached(34.0, 5);
        assert!(
            when.is_some_and(|t| t <= 39.0),
            "ctl-2 {}: D {} after the outage (speed {:.0}% from 40 s)",
            profile.name(),
            path(&w),
            tr.speed(40, 60) * 100.0
        );
        assert_eq!(tr.d_max_from(34.0), 5, "never above the need: {}", path(&w));
        assert_eq!(tr.d_at(90.0), 5, "{}", path(&w));
        assert!(tr.speed(45, 90) > 0.99, "full speed once D covers it: {:.3}", tr.speed(45, 90));
    }
}

#[test]
fn ctl_3_holds_no_d_cures_do_not_ratchet_d() {
    // The joiner makes 93% (and in another run 97%, 90%) of its frames from 10 s, on a link with
    // 3 ms of jitter: the host waits for it at nearly every boundary, a little. No D cures that.
    // (rc7: D climbed a frame every 120 s, when the futile guard's timer ran out, and never came
    // down.) The pair's half-sum is the link's: D 2 throughout.
    for profile in Profile::ALL {
        for speed in [0.97, 0.93, 0.90] {
            let mut w = World::link(
                2,
                &auto(profile, Some(2)),
                vec![Plan::default(), Plan::at(0.007).slow_from(10.0, speed)],
                |n| n.set_both(0, 1, Faults { latency_ms: 0.3, jitter_ms: 3.0, seed: 3, ..Faults::default() }),
            );
            w.run_until(400.0);
            let name = format!("ctl-3 {} {:.0}%", profile.name(), speed * 100.0);
            report(&name, &w);
            let tr = &w.m[0].trace;
            assert!(tr.holds > 1000, "setup: the host is held ({} holds)", tr.holds);
            assert_eq!(tr.d_path.len(), 1, "{name}: D moved for a slow peer: {}", path(&w));
            assert_eq!(tr.target_max_from(0.0), Some(2), "{name}: {}", path(&w));
        }
    }
}

/// 8 ms each way and 20% loss (a lost record, sent again 12 ms on, is late for D 2).
fn lossy(seed: u64) -> Faults {
    Faults { latency_ms: 8.0, loss_pct: 20.0, seed, ..Faults::default() }
}

#[test]
fn ctl_4_trouble_after_a_lowering_is_met_again_promptly() {
    // Loss raises D 2 to 3, the link calms and D comes back to 2, and 45 s after the lowering
    // the same loss returns: D must go up again within 5 s. (rc7: the futile guard of the first
    // raise outlived the lowering, and the raise waited until 120 s after the first one.)
    for profile in Profile::ALL {
        let mut w = World::link(2, &auto(profile, Some(2)), pair(), |n| n.set_all(lo()));
        w.run_until(10.0);
        w.net.set_both(0, 1, lossy(1));
        let raised = run_while(&mut w, 30.0, |w| d_at(w, w.now()) >= 3);
        assert!(raised < 15.0, "setup: the loss raised D within 5 s: {}", path(&w));
        w.net.set_all(lo());
        let calm = w.now();
        let lowered = run_while(&mut w, 150.0, |w| d_at(w, w.now()) <= 2);
        assert!(lowered < calm + 60.0, "back to 2 within 60 s of the calm: {}", path(&w));
        let back = lowered + 45.0;
        w.run_until(back);
        w.net.set_both(0, 1, lossy(11));
        w.run_until(back + 90.0);
        report(&format!("ctl-4 {}", profile.name()), &w);
        w.check_views().unwrap();
        let again = w.m[0].trace.d_reached(back, 3);
        assert!(
            again.is_some_and(|t| t <= back + 5.0),
            "ctl-4 {}: the loss came back at {back:.1} s, D went up again at {again:?}: {}",
            profile.name(),
            path(&w)
        );
    }
}

/// Burst loss: every lost run holds a record two frames or more.
fn bursts(seed: u64) -> Faults {
    Faults { latency_ms: 12.0, burst_pct: 15.0, burst_len: 2.0, burst_loss_pct: 100.0, seed, ..Faults::default() }
}

#[test]
fn ctl_5_a_raise_for_one_trouble_does_not_block_the_next() {
    // Control: burst loss alone, from D 2: the D it needs, within 5 s.
    for profile in Profile::ALL {
        let mut w = World::link(2, &auto(profile, Some(2)), pair(), |n| n.set_all(lo()));
        w.run_until(10.0);
        w.net.set_both(0, 1, bursts(3));
        w.run_until(40.0);
        report(&format!("ctl-5 ctl {}", profile.name()), &w);
        let need = w.m[0].trace.d_at(40.0);
        assert!(need >= 3, "setup: the bursts raise D: {}", path(&w));
        assert!(w.m[0].trace.d_reached(10.0, need).is_some_and(|t| t <= 15.0), "{}", path(&w));
        // Stalls raise D first; 5 s after they end, the same burst loss: D must reach its need as
        // promptly. (rc7: a raise on time held left the share raise's baseline at nothing, and the
        // next raise waited out 120 s.)
        let mut w = World::link(2, &auto(profile, Some(2)), pair(), |n| n.set_all(lo()));
        w.run_until(10.0);
        w.net.set_both(
            0,
            1,
            Faults { latency_ms: 0.3, stall_ms: 80.0, stall_every_s: 0.5, seed: 5, ..Faults::default() },
        );
        let raised = run_while(&mut w, 30.0, |w| d_at(w, w.now()) >= 3);
        assert!(raised < 20.0, "setup: the stalls raised D: {}", path(&w));
        w.net.set_all(lo());
        let back = raised + 5.0;
        w.run_until(back);
        w.net.set_both(0, 1, bursts(3));
        w.run_until(back + 60.0);
        report(&format!("ctl-5 {}", profile.name()), &w);
        w.check_views().unwrap();
        let next = w.m[0].trace.d_reached(back, need);
        assert!(
            next.is_some_and(|t| t <= back + 5.0),
            "ctl-5 {}: burst loss from {back:.1} s, D {need} at {next:?}: {}",
            profile.name(),
            path(&w)
        );
    }
}

#[test]
fn ctl_6_holds_only_the_peers_see_keep_d_up() {
    // Three machines; from 20 s the link between the two joiners (not the host's) takes 25 ms
    // each way and loses 12%: the joiners' rows tell the host, which measures neither end of
    // it. D must go up to cover it within 5 s and stay. (rc7: the lowering read the host's own
    // holds and pings, and D went down every minute or two and back up after the joiners' holds.)
    for profile in Profile::ALL {
        let plans = vec![Plan::default(), Plan::at(0.006), Plan::at(0.011)];
        let mut w = World::link(3, &auto(profile, Some(2)), plans, |n| n.set_all(lo()));
        w.run_until(20.0);
        w.net.set_both(1, 2, Faults { latency_ms: 25.0, loss_pct: 12.0, seed: 9, ..Faults::default() });
        w.run_until(250.0);
        report(&format!("ctl-6 {}", profile.name()), &w);
        w.check_views().unwrap();
        let tr = &w.m[0].trace;
        let need = tr.d_at(30.0);
        assert!(need >= 3, "ctl-6 {}: D stayed at {need}: {}", profile.name(), path(&w));
        assert!(tr.d_reached(20.0, need).is_some_and(|t| t <= 25.0), "{}", path(&w));
        let low = tr.d_path.iter().filter(|x| x.0 >= 30.0).map(|x| x.1).chain([need]).min().unwrap();
        assert!(low >= need, "ctl-6 {}: trouble between the joiners from 20 s, D {}", profile.name(), path(&w));
        // The joiners are held little once D covers their link.
        for i in 1..3 {
            let held = w.m[i].trace.held;
            assert!(held / 230.0 < 0.02, "ctl-6 {}: joiner {i} held {held:.1} s", profile.name());
        }
    }
}

#[test]
fn wifi_spikes_loss_and_a_slow_link_get_their_d_and_no_more_and_it_comes_back() {
    // Section 4's Wi-Fi cases, from 20 s calm to 80 s: 60 ms stalls about every 2 s (about 3% of
    // the records late, up to 3 frames); 5% loss on a 2 ms link (a lost record comes with the
    // next packet, under a frame late); 50 ms each way (the outage before it is ctl-2). D reaches
    // what the trouble needs (`need`, by profile: Sharp covers the 95th percentile of the
    // lateness and leaves the stalls as holds, Smooth the 99th) within 5 s of its start, never
    // goes over it by more than one, and 60 s after the trouble ends is back at 2.
    type Case<'a> = (&'a str, Faults, [(usize, f64); 2]);
    let cases: Vec<Case> = vec![
        (
            "stalls60",
            Faults { latency_ms: 0.3, stall_ms: 60.0, stall_every_s: 2.0, ..Faults::default() },
            [(2, 0.0), (3, 5.0)],
        ),
        ("loss5", Faults { latency_ms: 2.0, loss_pct: 5.0, ..Faults::default() }, [(2, 0.0), (2, 0.0)]),
        ("50ms", Faults { latency_ms: 50.0, ..Faults::default() }, [(5, 5.0), (5, 5.0)]),
    ];
    for (name, f, needs) in cases {
        for (profile, (need, within)) in Profile::ALL.into_iter().zip(needs) {
            let mut w = World::link(2, &auto(profile, Some(2)), pair(), |n| n.set_all(lo()));
            w.run_until(20.0);
            w.net.set_both(0, 1, Faults { seed: 21, ..f.clone() });
            w.run_until(80.0);
            w.net.set_all(lo());
            w.run_until(150.0);
            let name = format!("{name} {}", profile.name());
            report(&name, &w);
            w.check_views().unwrap();
            let tr = &w.m[0].trace;
            let reached = tr.d_reached(20.0, need);
            assert!(reached.is_some_and(|t| t <= 20.0 + within), "{name}: D {need} within {within} s: {}", path(&w));
            assert!(tr.d_max_from(20.0) <= need + 1, "{name}: D over {need} + 1: {}", path(&w));
            assert_eq!(tr.d_at(80.0 + 60.0), 2, "{name}: back to 2 within 60 s of the calm: {}", path(&w));
        }
    }
}

/// The Over Rev spike (`overrev-spike`: calm 40 s, 20 s of bursts, every minute) between two
/// machines, its calm at `base` ms each way (the preset's: 12.5).
fn overrev(profile: Profile, base: f32, secs: f64) -> World<LinkEnd> {
    let mut f = Faults::parse("overrev-spike,seed=7");
    f.latency_ms = base;
    for p in &mut f.phases {
        if p.1.jitter_ms == 0.0 {
            p.1.latency_ms = base;
        }
    }
    let mut w = World::link(2, &auto(profile, Some(2)), pair(), |n| n.set_all(lo()));
    w.net.set_both(0, 1, f);
    w.run_until(secs);
    report(&format!("overrev {} {base}", profile.name()), &w);
    w
}

/// When the last burst of the first spike of `overrev-spike` ends (the next a minute later).
const SPIKE_END: f64 = 59.5;
/// The simulated machines' frame period, ms.
const FRAME_MS: f64 = 1000.0 / model2::pacing::FPS;

#[test]
fn sharp_meets_the_over_rev_spike_with_at_most_d_5_and_is_back_within_10_s() {
    // On the preset's calm (25 ms there and back: D 2) and on a slower one (15 ms each way, its
    // half-sum's 95th percentile over three quarters of a frame: D 3).
    for (base, calm) in [(12.5, 2), (15.0, 3)] {
        let w = overrev(Profile::Sharp, base, 160.0);
        w.check_views().unwrap();
        let tr = &w.m[0].trace;
        assert_eq!(tr.d_at(39.0), calm, "calm before the spike: {}", path(&w));
        assert!(tr.d_max_from(40.0) >= 4, "the spike is covered: {}", path(&w));
        assert!(tr.d_path.iter().all(|x| x.1 <= 5), "never over 5: {}", path(&w));
        for end in [SPIKE_END, SPIKE_END + 60.0] {
            let back = tr.d_path.iter().find(|x| x.0 > end - 10.0 && x.1 == calm).map(|x| x.0);
            assert!(
                back.is_some_and(|t| t <= end + 10.0),
                "back to {calm} at {back:?}, the spike ended at {end} s: {}",
                path(&w)
            );
            let after = tr.d_path.iter().filter(|x| x.0 >= end + 10.0 && x.0 < end + 40.0).map(|x| x.1);
            assert_eq!(after.chain([tr.d_at(end + 10.0)]).max(), Some(calm), "and stays: {}", path(&w));
        }
    }
}

#[test]
fn smooth_covers_the_over_rev_spike_longer_and_is_back_within_60_s() {
    for (base, calm) in [(12.5, 2), (15.0, 3)] {
        let smooth = overrev(Profile::Smooth, base, 125.0);
        let sharp = overrev(Profile::Sharp, base, 125.0);
        smooth.check_views().unwrap();
        let (tr, sh) = (&smooth.m[0].trace, &sharp.m[0].trace);
        assert_eq!(tr.d_at(39.0), calm, "{}", path(&smooth));
        // Covered: D as high as Sharp's (or higher) within 5 s of the spike, kept through it and
        // past Sharp's lowering, with no more holds; back within 60 s.
        let top = tr.d_max_from(40.0);
        assert!(top >= sh.d_max_from(40.0) && top >= 4, "{} / sharp {}", path(&smooth), path(&sharp));
        assert!(tr.d_reached(40.0, 4).is_some_and(|t| t <= 45.0), "{}", path(&smooth));
        assert!(tr.d_path.iter().filter(|x| x.0 > 45.0 && x.0 < SPIKE_END).all(|x| x.1 >= 4), "{}", path(&smooth));
        assert!(tr.d_at(SPIKE_END + 20.0) > calm, "kept a while after: {}", path(&smooth));
        assert!(tr.holds <= sh.holds, "holds: smooth {}, sharp {}", tr.holds, sh.holds);
        let back = tr.d_path.iter().find(|x| x.0 > SPIKE_END && x.1 == calm).map(|x| x.0);
        assert!(back.is_some_and(|t| t <= SPIKE_END + 60.0), "back within 60 s: {}", path(&smooth));
    }
}

#[test]
fn the_lobby_starts_d_within_the_profile_s_ceiling() {
    // 100 ms each way in the lobby asks for D 7; Sharp starts at its ceiling 5, Smooth at 7, a D
    // given (the player's fixed Input delay) is kept, and the joiner's range is the host's.
    for (profile, d, want) in [(Profile::Sharp, None, 5), (Profile::Smooth, None, 7), (Profile::Sharp, Some(6), 6)] {
        let slow = Faults { latency_ms: 100.0, ..Faults::default() };
        let w = World::link(2, &auto(profile, d), pair(), |n| n.set_all(slow.clone()));
        for m in &w.m {
            assert_eq!(m.end.link().delay(), want, "{profile:?} {d:?}");
            assert_eq!(m.end.link().delay_range().1, profile.tuning().ceiling, "{profile:?}");
        }
    }
}

#[test]
fn a_fixed_d_s_target_says_what_the_link_needs_beyond_any_profile_s_ceiling() {
    // D fixed at 5 on a link 100 ms each way (it needs 7): the target reads 7 on every machine,
    // not Sharp's ceiling 5 (the verdict's "needs D" comes from it), and D stays 5.
    let fixed = Lobby { delay: Some(5), auto: None, ..Lobby::default() };
    let slow = Faults { latency_ms: 100.0, ..Faults::default() };
    let mut w = World::link(2, &fixed, pair(), |n| n.set_all(slow.clone()));
    w.run_until(20.0);
    for m in &w.m {
        assert_eq!(m.end.link().need.target, Some(7));
        assert_eq!(m.end.link().delay(), 5);
    }
}

#[test]
fn both_profiles_move_d_the_same_on_every_machine_and_announce_one_change_at_a_time() {
    // The changes of D under the spike land on every machine at the same boundary with the
    // views the definition gives, and the session host announces a change only once the last
    // has taken effect on it (with the record after the one whose boundary reached it).
    for profile in Profile::ALL {
        let mut w = overrev(profile, 12.5, 125.0);
        w.check_views().unwrap();
        let ch: Vec<Vec<(u64, usize)>> =
            w.m.iter().map(|m| m.end.link.hub.changes().iter().map(|c| (c.from, c.d)).collect()).collect();
        assert!(ch[0].len() >= 4, "{}", path(&w));
        assert_eq!(ch[0], ch[1]);
        let ann: Vec<(u64, u64)> = w.m[0]
            .end
            .link
            .take_notices()
            .into_iter()
            .filter_map(|n| match n {
                Notice::DelayChange { from, announced_at, .. } => Some((announced_at, from)),
                _ => None,
            })
            .collect();
        assert_eq!(ann.len(), ch[0].len());
        for x in ann.windows(2) {
            assert!(
                x[1].0 > x[0].1,
                "{}: announced with frame {} while the last change took effect at {}: {ann:?}",
                profile.name(),
                x[1].0,
                x[0].1
            );
        }
        // Each takes effect D + 1 frames after the record that announced it (D then in force).
        let mut d = 2u64;
        for (&(a, from), &(_, nd)) in ann.iter().zip(&ch[0]) {
            assert_eq!(from, a + d + 1, "{}: {ann:?} {:?}", profile.name(), ch[0]);
            d = nd as u64;
        }
    }
}

#[test]
fn a_lowering_on_a_link_slower_than_a_frame_lands_everywhere_in_time() {
    // 25 ms each way (D 3), with 20 s of bursts on top from 10 s: D goes up, then comes down to 3
    // while the records still take a frame and a half. Every machine takes each
    // lowering at the same boundary, with the views the definition gives (a change announced
    // for too soon a frame reaches the other machine after it has passed it).
    for profile in Profile::ALL {
        let slow = Faults { latency_ms: 25.0, ..Faults::default() };
        let spike = Faults { latency_ms: 36.0, jitter_ms: 34.0, ..Faults::default() };
        let f = |seed| Faults {
            seed,
            phases: vec![(10.0, slow.clone()), (20.0, spike.clone()), (1000.0, slow.clone())],
            ..Faults::default()
        };
        let mut w = World::link(2, &auto(profile, Some(3)), pair(), |n| {
            n.set_link(0, 1, f(1));
            n.set_link(1, 0, f(2));
        });
        w.run_until(100.0);
        report(&format!("lower-25ms {}", profile.name()), &w);
        let tr = &w.m[0].trace;
        assert!(tr.d_max_from(10.0) >= 5, "setup: the spike raised D: {}", path(&w));
        assert_eq!(tr.d_at(100.0), 3, "setup: lowered back to 3: {}", path(&w));
        w.check_views().unwrap();
        for m in &w.m {
            assert!(m.trace.ended.is_none(), "{:?}", m.trace.ended);
        }
    }
}

#[test]
fn pauses_and_slow_redraws_do_not_move_d() {
    // Section 4: 10 s and 30 s pauses on each machine, and a machine whose redraws come 50 ms
    // apart (its frames run on the pacer's timer): D stays, under both profiles.
    for profile in Profile::ALL {
        let mut plans = pair();
        plans[0].pauses = vec![(20.0, 10.0), (100.0, 30.0)];
        plans[1].pauses = vec![(50.0, 10.0), (150.0, 30.0)];
        plans[1].redraw = 0.05;
        let mut w = World::link(2, &auto(profile, Some(2)), plans, |n| n.set_all(lo()));
        w.run_until(220.0);
        report(&format!("pauses {}", profile.name()), &w);
        for (i, m) in w.m.iter().enumerate() {
            assert_eq!(m.trace.d_path.len(), 1, "{} machine {i}: D moved: {}", profile.name(), m.trace.path_text());
            assert!(m.trace.longest < 0.1, "machine {i} counted a {:.1} s hold", m.trace.longest);
            assert!(m.trace.speed(190, 220) > 0.99, "machine {i}: {:.3} after the pauses", m.trace.speed(190, 220));
        }
    }
}

/// Three machines on loopback, the third's main thread stopping 1.1 s at 40 s and 0.4 s again
/// 350 ms after (issue #54: a tester's PC stalled 0.2 to 2.2 s now and then).
pub fn stalls_54() -> Vec<Plan> {
    let mut plans: Vec<Plan> = (0..3).map(|i| Plan::at(0.003 * i as f64)).collect();
    plans[2].stops = vec![(40.0, 1.1), (41.45, 0.4)];
    plans
}

#[test]
fn issue_54_a_machine_that_stops_a_moment_does_not_move_d() {
    // Every machine waits for the stopped one, as lockstep requires; the records it sends when it
    // runs again come late by the stop, and the others' early by as much: the half-sums do not
    // move, nor does D, under either profile.
    for profile in Profile::ALL {
        let mut w = World::link(3, &auto(profile, Some(2)), stalls_54(), |n| n.set_all(lo()));
        w.run_until(70.0);
        report(&format!("stops {}", profile.name()), &w);
        for (i, m) in w.m.iter().enumerate() {
            assert_eq!(m.trace.d_path.len(), 1, "{} machine {i}: D moved: {}", profile.name(), m.trace.path_text());
            assert!(
                m.trace.target_max_from(0.0).is_none_or(|t| t <= 2),
                "{} machine {i}: {}",
                profile.name(),
                m.trace.path_text()
            );
        }
        assert!(w.m[0].trace.longest > 1.0, "the others wait for the stopped machine");
        w.check_views().unwrap();
    }
    // A machine on a fast clock waits at nearly every boundary, so it stops in a wait: the stop is
    // no wait of its own (its hold timer leaves it out), nor part of its frames due.
    let plans = vec![Plan::default(), Plan::at(0.003), Plan::at(0.006).slow_from(0.0, 1.1)];
    let mut w = World::link(3, &auto(Profile::Sharp, Some(2)), plans, |n| n.set_all(lo()));
    w.run_until(40.0);
    while w.m[2].end.link.held_for().is_none() {
        let t = w.now() + 0.0002;
        w.run_until(t);
    }
    let at = w.now();
    w.m[2].plan.stops = vec![(at, 1.1), (at + 1.45, 0.4)];
    w.run_until(at + 3.0);
    report("stop held", &w);
    let m = &w.m[2];
    assert!(m.trace.holds > 1000, "the fast machine waits at its boundaries");
    assert!(m.trace.longest < 0.2, "the stop counted as a {:.2} s hold", m.trace.longest);
    assert_eq!(m.end.link.stops.count, 2);
    let made = m.end.link.made_pct().unwrap();
    assert!(made > 98.0, "the stops counted as frames due: {made:.1}%");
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

/// The lobby with the 5 s silence timeout the leave scenarios were written for (the player's is
/// 12 s since issue #45): they time their leaves in seconds from it.
fn short_timeout() -> Lobby {
    Lobby { timeout: std::time::Duration::from_secs(5), ..Lobby::default() }
}

fn cfg(name: &str) -> Config {
    config(name, &short_timeout())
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
        let mut w = World::link(4, &short_timeout(), plans, |n| {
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
    let mut w = World::link(4, &short_timeout(), plans, |n| n.set_all(lo()));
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
    // The joiner pauses 10 s at 30 s (the player's `REMODEL_TEST_NET_PAUSE`), later the host does.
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
    // And the host's delay profile: every machine measures the lateness its way.
    for profile in Profile::ALL {
        let w = World::link(3, &auto(profile, Some(3)), vec![Plan::default(), Plan::at(0.005), Plan::at(0.009)], |n| {
            n.set_all(lo())
        });
        for m in &w.m {
            assert_eq!(m.end.link.sess.params.profile, profile);
            assert_eq!(m.end.link.sess.lateness.tuning, profile.tuning(), "machine {}", m.end.link.sess.me);
        }
        assert_eq!(w.m[0].end.link.rule.as_ref().map(|r| r.profile), Some(profile));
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
    // After the pause the joiner's frames made start again: the pause is not time it was due
    // frames in (none yet, or all of them).
    w.run_until(26.0);
    let made = view(&w, 0).made_pct;
    assert!(made.is_none_or(|m| m >= 98), "the joiner's frames made just after its pause: {made:?}");
    w.run_until(40.0);
    report("pause+slow", &w);
    let (host, joiner) = (view(&w, 1), view(&w, 0));
    assert!(!joiner.paused, "the pause is over");
    assert!(host.held_pct > 50, "the host's held share as the joiner reads it: {}%", host.held_pct);
    assert_eq!(joiner.held_pct, 0, "the joiner is never held");
    // The most any live peer reports (the player's slip waits while it is above 0).
    assert_eq!(w.m[1].end.link.sess.peer_held_pct(), host.held_pct);
    assert_eq!(w.m[0].end.link.sess.peer_held_pct(), 0);
    // The frames made against due, its waits left out: the held host makes all it is let (100%),
    // the joiner at 93% makes 93%, each as the other reads it. The pair's lateness is measured:
    // under a frame (quarter frames) though the host is held at nearly every boundary.
    assert!(host.made_pct.is_some_and(|m| (99..=101).contains(&m)), "host made {:?}", host.made_pct);
    assert!(joiner.made_pct.is_some_and(|m| (92..=94).contains(&m)), "joiner made {:?}", joiner.made_pct);
    assert_eq!(host.late[0], 0);
    assert!((0..4).contains(&host.late[1]), "{:?}", host.late);
}

// The lateness and the D it sets (report section 3.2; docs/hw/link-board.md 12.7 and 12.10).

#[test]
fn late_a_slow_link_asks_for_its_d_from_the_lateness() {
    // 50 ms each way from the start (about 2.9 frames): the pairs' half-sum says D 5, and D goes
    // there in one step and stays, under both profiles. (rc7's rule read the pings: 4.)
    for profile in Profile::ALL {
        let mut w = World::link(2, &auto(profile, Some(2)), pair(), |n| {
            n.set_all(Faults { latency_ms: 50.0, ..Faults::default() })
        });
        w.run_until(60.0);
        report(&format!("late-50ms {}", profile.name()), &w);
        let t = &w.m[0].trace;
        assert_eq!(t.target_max_from(20.0), Some(5), "{}", t.path_text());
        assert_eq!(t.d_path.iter().map(|x| x.1).collect::<Vec<_>>(), vec![2, 5], "{}", t.path_text());
        assert!(t.d_reached(0.0, 5).is_some_and(|x| x < 5.0), "{}", t.path_text());
        let p = w.m[0].end.link.need.pairs[0];
        assert!((p.half - 50.0 / FRAME_MS).abs() < 0.3, "{p:?}");
        // The joiner works out the same target (it does not decide).
        assert_eq!(w.m[1].end.link.need.target, Some(5));
        assert!(w.m[1].end.link.rule.is_none());
    }
}

#[test]
fn late_both_ends_measure_a_one_way_stall_alike() {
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
    let late =
        |h: &linknet::late::Hist| h.0[linknet::late::Hist::bucket(1.01 * FRAME_MS, FRAME_MS)..].iter().sum::<u64>();
    let (a, b) = (late(&l0.hist[1]), late(&l1.hist[0]));
    let (q0, q1) = (l0.quantile_ms(1).unwrap(), l1.quantile_ms(0).unwrap());
    println!("late-stall half-sums of 2 frames or more: m0 {a}, m1 {b}; 99th percentiles {q0:.1} and {q1:.1} ms");
    assert!(a > 100, "setup: stalled frames at machine 0: {:?}", l0.hist[1]);
    assert!(b * 10 >= a * 9, "machine 1 forms {b} late half-sums, machine 0 {a}");
    assert!((q0 - q1).abs() < 2.0, "99th percentiles: machine 0 {q0:.1} ms, machine 1 {q1:.1} ms");
}

#[test]
fn late_pauses_move_neither_the_target_nor_d() {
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
            assert_eq!(m.trace.target_max_from(0.0), Some(2), "{secs} s: {}", m.trace.path_text());
        }
        assert_eq!(w.m[0].trace.d_path.len(), 1, "{secs} s: {}", w.m[0].trace.path_text());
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
fn late_measures_from_the_link_up_not_the_load() {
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
        assert_eq!(m.trace.target_max_from(0.0), None, "{}", m.trace.path_text());
    }
    w.run_until(40.0);
    w.check_views().unwrap();
    for (i, m) in w.m.iter().enumerate() {
        let l = &m.end.link.sess.lateness;
        // The views take the boards' records D - 1 frames on.
        assert!((1200..1205).contains(&l.from().unwrap()), "machine {i}: from {:?}", l.from());
        let made = m.trace.passed - l.from().unwrap();
        assert!(l.hist[1 - i].total() + 2 >= made, "machine {i}: {} of {made}", l.hist[1 - i].total());
        assert_eq!(m.trace.target_max_from(0.0), Some(2), "{}", m.trace.path_text());
    }
}

#[test]
fn late_a_packet_whose_records_cannot_be_read_still_gives_its_stamps() {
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
        worst: vec![0, LATE_UNKNOWN],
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
fn late_the_session_host_sees_a_slow_link_between_two_joiners() {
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
    let sh = &w.m[0].end.link.need;
    let worst = sh.pairs.iter().max_by(|a, b| a.half.total_cmp(&b.half)).unwrap();
    assert_eq!((worst.a, worst.b, worst.need), (1, 2, 3), "{:?}", sh.pairs);
    assert_eq!(sh.target, Some(3));
    assert_eq!(w.m[0].end.link.delay(), 3);
    // A leaver's pairs go.
    w.m[2].plan.leave = Some((41.0, Exit::Quit));
    w.run_until(50.0);
    let sh = &w.m[0].end.link.need;
    assert_eq!(sh.pairs.iter().map(|p| (p.a, p.b)).collect::<Vec<_>>(), vec![(0, 1)]);
    assert_eq!(sh.target, Some(2));
    // Sharp: back to 2 once the target is.
    assert_eq!(w.m[0].end.link.delay(), 2, "{}", path(&w));
    // And it is measured no more: what host 0 sends of it is "not measured".
    assert_eq!(w.m[0].end.link.sess.late[2], linknet::wire::LATE_UNKNOWN);
}

#[test]
fn late_a_node_that_leaves_before_the_link_up_does_not_stop_the_measure() {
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
        assert_eq!(m.trace.target_max_from(0.0), Some(2), "machine {i}: {}", m.trace.path_text());
    }
}

#[test]
fn late_a_four_node_lobby_lowers_from_its_starting_d_on_a_calm_link() {
    // A four-node lobby starts at D 3 (the matrix's f4); on a clean link the target is 2, so D
    // comes down to 2, once, and no further: Sharp as soon as the target is measured, Smooth after
    // its 30 s calm stretch.
    for (profile, when) in [(Profile::Sharp, 0.5..4.0), (Profile::Smooth, 30.0..34.0)] {
        let plans = vec![Plan::default(), Plan::at(0.005), Plan::at(0.009), Plan::at(0.013)];
        let mut w = World::link(4, &auto(profile, Some(3)), plans, |n| n.set_all(lo()));
        w.run_until(70.0);
        report(&format!("late-f4 {}", profile.name()), &w);
        w.check_views().unwrap();
        for (i, m) in w.m.iter().enumerate() {
            assert_eq!(m.trace.target_max_from(0.0), Some(2), "machine {i}: {}", m.trace.path_text());
            let ds: Vec<usize> = m.trace.d_path.iter().map(|x| x.1).collect();
            assert_eq!(ds, vec![3, 2], "{} machine {i}: {}", profile.name(), m.trace.path_text());
        }
        let t = &w.m[0].trace;
        assert!(when.contains(&t.d_path[1].0), "{}: {}", profile.name(), t.path_text());
    }
}

#[test]
fn dead_3_the_worst_round_trip_is_of_the_hosts_still_in() {
    // Three machines, the third 40 ms away each way; it leaves at 20 s. The host's worst round
    // trip is then the one left's (under a millisecond), not the leaver's 80 ms kept for ever.
    let mut plans = vec![Plan::default(), Plan::at(0.007), Plan::at(0.011)];
    plans[2].leave = Some((20.0, Exit::Quit));
    let far = Faults { latency_ms: 40.0, ..Faults::default() };
    let mut w = World::link(3, &Lobby { delay: Some(6), auto: None, ..Lobby::default() }, plans, |n| {
        n.set_all(lo());
        n.set_both(0, 2, far.clone());
        n.set_both(1, 2, far);
    });
    w.run_until(15.0);
    let worst = |w: &World<LinkEnd>| w.m[0].end.link.sess.worst_rtt().unwrap();
    assert!(worst(&w) > 70.0, "the far machine's round trip: {}", worst(&w));
    w.run_until(30.0);
    report("dead-3", &w);
    assert!(worst(&w) < 5.0, "after it left: {} ms", worst(&w));
}

// Issue #45: a host frozen 5.5 s (its process alive) with the joiners carrying on.

#[test]
fn a_host_frozen_5_5_s_is_dropped_by_a_5_s_timeout_and_told_it_was() {
    // Three machines on the old 5 s timeout; the host's main thread stops 5.5 s at 30 s. The
    // joiners drop it and race on; the host, awake, is told it was dropped, ends with that at
    // once, and answers nothing more. (Before: the joiners still answered its pings, so it
    // never timed them out, and sat on its frame with no message.)
    let lobby = short_timeout();
    let host = Plan { stops: vec![(30.0, 5.5)], ..Plan::default() };
    let mut w = World::link(3, &lobby, vec![host, Plan::at(0.004), Plan::at(0.008)], |n| n.set_all(lo()));
    w.run_until(60.0);
    report("frozen 5.5", &w);
    for i in 1..3 {
        let tr = &w.m[i].trace;
        assert!(tr.ended.is_none() && tr.passed > 55 * 57, "joiner {i} ended {:?}, {} boundaries", tr.ended, tr.passed);
        assert_eq!(w.m[i].end.link.sess.live_peers(), 1, "joiner {i} dropped only the host");
    }
    let (at, end) = w.m[0].trace.ended.clone().expect("the host was told");
    assert!(matches!(end, linknet::End::Dropped(_)), "{end}");
    // Within a moment of waking (35.5 s): the joiners' notice was waiting, or the next packet.
    assert!((35.5..37.0).contains(&at), "told at {at:.2} s");
    assert!(end.to_string().starts_with("the other players carried on without this machine"), "{end}");
}

#[test]
fn a_dropped_host_is_told_again_when_the_first_notice_is_lost() {
    // As above, but the joiners' links to the host are dead from 34.9 to 35.3 s: the notice sent
    // when they dropped the host (at about 35 s) is lost. The host wakes at 35.5 s, sends its
    // data (and pings), and every packet of it is answered with the notice again: it ends at
    // once, not after another timeout of waiting, and the joiners answer it no pong and no ack.
    let lobby = short_timeout();
    let host = Plan { stops: vec![(30.0, 5.5)], ..Plan::default() };
    let mut w = World::link(3, &lobby, vec![host, Plan::at(0.004), Plan::at(0.008)], |n| n.set_all(lo()));
    w.run_until(34.9);
    w.net.set_link(1, 0, dead());
    w.net.set_link(2, 0, dead());
    w.run_until(35.3);
    w.net.set_link(1, 0, lo());
    w.net.set_link(2, 0, lo());
    w.run_until(36.5);
    report("told twice", &w);
    let (at, end) = w.m[0].trace.ended.clone().expect("the host was told again");
    assert!(matches!(end, linknet::End::Dropped(_)), "{end}");
    assert!((35.5..36.3).contains(&at), "told at {at:.2} s");
    for i in 1..3 {
        assert!(w.m[i].trace.ended.is_none() && w.m[i].end.link.sess.live_peers() == 1, "joiner {i}");
    }
}

#[test]
fn a_12_s_timeout_rides_out_a_6_s_freeze_of_the_host() {
    // The player's timeout: the host stops 6.2 s (what a tester's PC did, at most) at 30 s; the
    // joiners wait (a 6.2 s hold), nobody is dropped, and everyone races on together.
    let host = Plan { stops: vec![(30.0, 6.2)], ..Plan::default() };
    let mut w = World::link(3, &Lobby::default(), vec![host, Plan::at(0.004), Plan::at(0.008)], |n| n.set_all(lo()));
    w.run_until(36.0);
    for i in 1..3 {
        let held = w.m[i].end.link.held_for();
        assert!(held.is_some_and(|h| h.as_secs_f64() > 5.0), "joiner {i} is waiting for the host: {held:?}");
    }
    w.run_until(60.0);
    report("frozen 6.2", &w);
    for (i, m) in w.m.iter().enumerate() {
        assert!(m.trace.ended.is_none(), "machine {i} ended: {:?}", m.trace.ended);
        assert_eq!(m.end.link.sess.live_peers(), 2, "machine {i} lost someone");
        assert!(m.trace.passed > 50 * 57, "machine {i}: {} boundaries", m.trace.passed);
    }
    // And a freeze past 12 s is a drop all the same.
    let host = Plan { stops: vec![(30.0, 13.0)], ..Plan::default() };
    let mut w = World::link(3, &Lobby::default(), vec![host, Plan::at(0.004), Plan::at(0.008)], |n| n.set_all(lo()));
    w.run_until(60.0);
    assert!(matches!(w.m[0].trace.ended, Some((_, linknet::End::Dropped(_)))), "{:?}", w.m[0].trace.ended);
    assert!(w.m[1].trace.ended.is_none() && w.m[2].trace.ended.is_none());
}

// ---- Dropped notices: who ends, who races on, and mixed versions (issue #45 review) ----

#[test]
fn dropped_a_stale_notice_does_not_end_a_survivor_when_its_last_peer_quits() {
    // Machine 2 stops hearing machine 0 at 30 s (0 -> 2 dead) and cannot reach machine 1 (2 -> 1
    // dead), so its leave report never gets to 1. It drops 0 at 35 s and tells it "dropped:";
    // 1 times 2 out, 0 does at 40 s: they race on as a pair. At 50 s machine 1 quits with a
    // goodbye: machine 0 races on alone and must not end as "dropped" for 2's old notice.
    let mut plans = vec![Plan::default(), Plan::at(0.004), Plan::at(0.008)];
    plans[1].leave = Some((50.0, Exit::Quit));
    let mut w = World::link(3, &short_timeout(), plans, |n| n.set_all(lo()));
    w.run_until(30.0);
    w.net.set_link(0, 2, dead());
    w.net.set_link(2, 1, dead());
    w.run_until(48.0);
    assert!(w.m[0].trace.ended.is_none() && w.m[1].trace.ended.is_none(), "the pair races on");
    w.run_until(60.0);
    assert!(w.m[0].trace.ended.is_none(), "machine 0 races on alone, ended {:?}", w.m[0].trace.ended);
    assert_eq!(w.m[0].end.link.sess.live_peers(), 0);
}

#[test]
fn dropped_the_reason_says_only_what_is_true() {
    // Machine 2 hears nobody from 30 s (their packets to it are dead); they hear it. It drops
    // both on its own timeout and tells them so ("nothing heard from it for 5 s": its own
    // silence, true). The one it told first reports the other's loss to the other: what that one
    // is told by its peer, who did not time it out, says no more than the connection was lost.
    let mut w =
        World::link(3, &short_timeout(), vec![Plan::default(), Plan::at(0.004), Plan::at(0.008)], |n| n.set_all(lo()));
    w.run_until(30.0);
    w.net.set_link(0, 2, dead());
    w.net.set_link(1, 2, dead());
    w.run_until(45.0);
    let mut told = Vec::new();
    for m in &w.m {
        if let Some((_, linknet::End::Dropped(why))) = &m.trace.ended {
            told.push(why.clone());
        }
    }
    assert!(!told.is_empty(), "someone is told");
    for why in &told {
        assert!(why == "nothing heard from it for 5 s" || why == "another player lost its connection to it", "{why}");
    }
}

#[test]
fn dropped_partition_a_b_with_c_seeing_both() {
    // Links 0<->1 dead from 30 s; 2 sees both. Exactly one of 0/1 is dropped by everyone, the
    // other races on with 2; no desync.
    let lobby = short_timeout();
    let plans = vec![Plan::default(), Plan::at(0.004), Plan::at(0.008)];
    let mut w = World::link(3, &lobby, plans, |n| n.set_all(lo()));
    w.run_until(30.0);
    w.net.set_both(0, 1, dead());
    w.run_until(60.0);
    for i in 0..3 {
        eprintln!(
            "m{i}: live {} ended {:?} passed {}",
            w.m[i].end.link.sess.live_peers(),
            w.m[i].trace.ended,
            w.m[i].trace.passed
        );
    }
    let ended: Vec<usize> = (0..3).filter(|&i| w.m[i].trace.ended.is_some()).collect();
    assert_eq!(ended.len(), 1, "{ended:?}");
    assert!(matches!(w.m[ended[0]].trace.ended, Some((_, linknet::End::Dropped(_)))));
    assert!(w.m[2].trace.ended.is_none());
}

#[test]
fn dropped_four_hosts_a_frozen_joiner_is_told_by_all() {
    let lobby = short_timeout();
    let mut plans = vec![Plan::default(), Plan::at(0.004), Plan::at(0.008), Plan::at(0.012)];
    plans[2].stops = vec![(30.0, 7.0)];
    let mut w = World::link(4, &lobby, plans, |n| n.set_all(lo()));
    w.run_until(60.0);
    for i in 0..4 {
        eprintln!("m{i}: live {} ended {:?}", w.m[i].end.link.sess.live_peers(), w.m[i].trace.ended);
    }
    assert!(matches!(w.m[2].trace.ended, Some((_, linknet::End::Dropped(_)))));
    for i in [0, 1, 3] {
        assert!(w.m[i].trace.ended.is_none());
        assert_eq!(w.m[i].end.link.sess.live_peers(), 2);
    }
}

#[test]
fn dropped_one_way_loss_from_one_host_only() {
    // Only host 0 stops hearing machine 2 (2->0 dead) for good from 30 s. 0 drops 2; its report
    // spreads; 2 is told by both and ends; 0 and 1 race on.
    let lobby = short_timeout();
    let plans = vec![Plan::default(), Plan::at(0.004), Plan::at(0.008)];
    let mut w = World::link(3, &lobby, plans, |n| n.set_all(lo()));
    w.run_until(30.0);
    w.net.set_link(2, 0, dead());
    w.run_until(60.0);
    for i in 0..3 {
        eprintln!("m{i}: live {} ended {:?}", w.m[i].end.link.sess.live_peers(), w.m[i].trace.ended);
    }
    assert!(matches!(w.m[2].trace.ended, Some((_, linknet::End::Dropped(_)))));
    assert!(w.m[0].trace.ended.is_none() && w.m[1].trace.ended.is_none());
}

// Mixed versions: `sess.old` makes a machine behave as 0.21.2 does on these paths (no notices
// sent or taken, the pings of dropped hosts answered).

fn mixed(n: usize, old: &[usize], plans: Vec<Plan>, setup: impl Fn(&mut World<LinkEnd>)) -> World<LinkEnd> {
    let lobby = short_timeout();
    let mut w = World::link(n, &lobby, plans, |net| net.set_all(lo()));
    for &i in old {
        w.m[i].end.link.sess.old = true;
    }
    setup(&mut w);
    w
}

fn dump(tag: &str, w: &World<LinkEnd>) {
    for i in 0..w.m.len() {
        eprintln!(
            "{tag} m{i}: live {} ended {:?} passed {}",
            w.m[i].end.link.sess.live_peers(),
            w.m[i].trace.ended.as_ref().map(|(t, e)| format!("{t:.2} {e}")),
            w.m[i].trace.passed
        );
    }
}

#[test]
fn dropped_mixed_old_host_frozen_new_joiners() {
    let mut plans = vec![Plan::default(), Plan::at(0.004), Plan::at(0.008)];
    plans[0].stops = vec![(30.0, 7.0)];
    let mut w = mixed(3, &[0], plans, |_| {});
    w.run_until(60.0);
    dump("old host frozen", &w);
    for i in 1..3 {
        assert!(w.m[i].trace.ended.is_none());
        assert_eq!(w.m[i].end.link.sess.live_peers(), 1);
    }
}

#[test]
fn dropped_mixed_new_host_frozen_one_old_joiner() {
    let mut plans = vec![Plan::default(), Plan::at(0.004), Plan::at(0.008)];
    plans[0].stops = vec![(30.0, 7.0)];
    let mut w = mixed(3, &[1], plans, |_| {});
    w.run_until(60.0);
    dump("new host frozen, old joiner 1", &w);
    for i in 1..3 {
        assert!(w.m[i].trace.ended.is_none());
        assert_eq!(w.m[i].end.link.sess.live_peers(), 1);
    }
}

#[test]
fn dropped_mixed_one_way_loss_old_victim() {
    // 0 stops hearing 2 (old) from 30 s. 0 drops 2 and tells it; 2 (old) takes the notice as 0
    // leaving and reports so to 1.
    let plans = vec![Plan::default(), Plan::at(0.004), Plan::at(0.008)];
    let mut w = mixed(3, &[2], plans, |_| {});
    w.run_until(30.0);
    w.net.set_link(2, 0, dead());
    w.run_until(60.0);
    dump("one-way, old victim", &w);
    // As between two 0.21.2 machines, the old one's report makes the others drop each other (the
    // leave reports keep every machine's drops the same); what is new is only that the machine 1
    // dropped says so, truthfully, instead of sitting on its frame. Machine 2 and 1 race on.
    assert!(w.m[2].trace.ended.is_none() && w.m[1].trace.ended.is_none());
    if let Some((_, end)) = &w.m[0].trace.ended {
        assert_eq!(end.to_string(), "the other players carried on without this machine (another player lost its connection to it); they dropped it and this game cannot rejoin");
    }
}
