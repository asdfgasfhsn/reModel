//! The logic around DirectInput against a fake of its calls: no Windows and
//! no wheel needed. What the real calls do is not tested anywhere.

use super::*;
use crate::wheel_force::engine::{Command, Engine, Frame, Limits, State, Tune};
use crate::wheel_force::output::{Failed, Output, Watch, SILENT, UNREAD};
use crate::wheel_force::run::Stage;
use crate::wheel_force::sender::Sender;
use crate::wheel_force::{Cause, Driver, Saved};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const MS: Duration = Duration::from_millis(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Call {
    Autocentre(bool),
    Acquire,
    Unacquire,
    Create(Effect, Shape, u32),
    Set(Effect, Shape),
    Start(Effect),
    Stop(Effect),
    Unload(Effect),
    StopAll,
}

#[derive(Default)]
struct World {
    calls: Vec<Call>,
    spring: bool,
    /// None: no such property.
    autocentre: Option<bool>,
    acquired: bool,
    position: f32,
    /// What the next acquire, or the next effect call, fails with.
    refuse: Option<Hr>,
    fail: Option<Hr>,
    panic: bool,
    /// Autocentre cannot be set.
    stuck: bool,
    /// The axis cannot be read; unplugged, as the read says it.
    blind: bool,
    pulled: bool,
    /// A property set while acquired.
    wrong: bool,
    /// The queries of state, gain and status fail with this.
    mute_queries: Option<Hr>,
}

#[derive(Clone)]
struct Fake(Arc<Mutex<World>>);

impl Fake {
    fn new(spring: bool, autocentre: Option<bool>) -> Fake {
        Fake(Arc::new(Mutex::new(World { spring, autocentre, ..World::default() })))
    }

    fn world(&self) -> MutexGuard<'_, World> {
        self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn take(&self) -> Vec<Call> {
        std::mem::take(&mut self.world().calls)
    }

    fn effect(&self, c: Call) -> Result<(), Hr> {
        let panic = std::mem::take(&mut self.world().panic);
        assert!(!panic, "the fake was told to");
        let mut w = self.world();
        if let Some(hr) = w.fail.take() {
            w.acquired = false;
            return Err(hr);
        }
        if !w.acquired {
            return Err(Hr::NOT_EXCLUSIVE);
        }
        w.calls.push(c);
        Ok(())
    }
}

impl Di for Fake {
    fn offers(&mut self, e: Effect) -> bool {
        e == Effect::Constant || self.world().spring
    }
    fn autocentre(&mut self) -> Result<bool, Hr> {
        self.world().autocentre.ok_or(Hr(0x8000_4001))
    }
    fn set_autocentre(&mut self, on: bool) -> Result<(), Hr> {
        let mut w = self.world();
        w.wrong |= w.acquired;
        if w.stuck {
            return Err(Hr(0x8000_4001));
        }
        w.autocentre = Some(on);
        w.calls.push(Call::Autocentre(on));
        Ok(())
    }
    fn acquire(&mut self) -> Result<(), Hr> {
        let mut w = self.world();
        if let Some(hr) = w.refuse {
            return Err(hr);
        }
        w.acquired = true;
        w.calls.push(Call::Acquire);
        Ok(())
    }
    fn unacquire(&mut self) -> Result<(), Hr> {
        let mut w = self.world();
        w.acquired = false;
        w.calls.push(Call::Unacquire);
        Ok(())
    }
    fn create(&mut self, e: Effect, s: Shape, lease_us: u32) -> Result<(), Hr> {
        self.effect(Call::Create(e, s, lease_us))
    }
    fn set(&mut self, e: Effect, s: Shape) -> Result<(), Hr> {
        self.effect(Call::Set(e, s))
    }
    fn start(&mut self, e: Effect) -> Result<(), Hr> {
        self.effect(Call::Start(e))
    }
    fn stop(&mut self, e: Effect) -> Result<(), Hr> {
        self.effect(Call::Stop(e))
    }
    fn unload(&mut self, e: Effect) -> Result<(), Hr> {
        self.world().calls.push(Call::Unload(e));
        Ok(())
    }
    fn stop_all(&mut self) -> Result<(), Hr> {
        self.effect(Call::StopAll)
    }
    fn state(&mut self) -> Result<u32, Hr> {
        // (Actuators and power on.)
        self.world().mute_queries.map_or(Ok(0x50), Err)
    }
    fn gain(&mut self) -> Result<u32, Hr> {
        self.world().mute_queries.map_or(Ok(10_000), Err)
    }
    fn status(&mut self, _: Effect) -> Result<u32, Hr> {
        self.world().mute_queries.map_or(Ok(1), Err)
    }
    fn position(&mut self) -> Result<f32, Hr> {
        let w = self.world();
        if w.pulled {
            Err(Hr::UNPLUGGED)
        } else if w.blind {
            Err(Hr(0x8007_0015))
        } else {
            Ok(w.position)
        }
    }
}

fn command(push: f32, centring: f32) -> Command {
    Command { state: State::On, on: true, push, centring }
}

fn sender(fake: &Fake) -> Sender<DiWheel<Fake>> {
    Sender::new(DiWheel::new(fake.clone()), Driver::Logitech)
}

#[test]
fn every_effect_ends_by_itself_and_is_made_once_then_changed() {
    let fake = Fake::new(false, Some(true));
    let mut s = sender(&fake);
    let now = Instant::now();
    s.backend.acquire().unwrap();
    assert_eq!(fake.take(), [Call::Autocentre(false), Call::Acquire], "autocentre off first");
    // (Right: magnitude negative, the force coming from the right.)
    s.apply(&command(0.2, 0.0), now).unwrap();
    assert_eq!(
        fake.take(),
        [Call::Create(Effect::Constant, Shape::Constant(-1999), LEASE_US), Call::Start(Effect::Constant)]
    );
    assert_eq!(LEASE_US, 300_000);
    // A change is a change of parameters; a renewal starts it again.
    s.apply(&command(-0.1, 0.0), now + 8 * MS).unwrap();
    assert_eq!(fake.take(), [Call::Set(Effect::Constant, Shape::Constant(1000))]);
    s.apply(&command(-0.1, 0.0), now + 100 * MS).unwrap();
    assert_eq!(fake.take(), [Call::Set(Effect::Constant, Shape::Constant(1000)), Call::Start(Effect::Constant)]);
    assert!(!fake.world().wrong);
}

#[test]
fn centring_is_the_spring_or_nothing() {
    for spring in [true, false] {
        let fake = Fake::new(spring, Some(true));
        let mut s = sender(&fake);
        assert!(!s.centres_by_autocentre() && s.changes_autocentre());
        s.backend.acquire().unwrap();
        fake.take();
        s.apply(&command(0.0, 0.2), Instant::now()).unwrap();
        let calls = fake.take();
        let made = calls.iter().find_map(|c| match c {
            Call::Create(Effect::Spring, shape, LEASE_US) => Some(*shape),
            _ => None,
        });
        if spring {
            let Some(Shape::Spring { coefficient, saturation }) = made else { panic!("{calls:?}") };
            // (Steep, up to the centring asked and no further.)
            assert!(coefficient == 10_000 && (saturation as i32 - 2000).abs() <= 1, "{coefficient} {saturation}");
        } else {
            assert_eq!(made, None);
        }
        assert!(!calls.iter().any(|c| matches!(c, Call::Autocentre(_))), "never autocentre: {calls:?}");
    }
}

#[test]
fn release_stops_unloads_and_gives_back_in_that_order() {
    let fake = Fake::new(true, Some(true));
    let mut s = sender(&fake);
    s.backend.acquire().unwrap();
    s.apply(&command(0.2, 0.2), Instant::now()).unwrap();
    fake.take();
    s.close().unwrap();
    assert_eq!(
        fake.take(),
        [
            Call::Set(Effect::Constant, Shape::Constant(0)),
            Call::Stop(Effect::Constant),
            Call::Stop(Effect::Spring),
            Call::Stop(Effect::Constant),
            Call::Unload(Effect::Constant),
            Call::Stop(Effect::Spring),
            Call::Unload(Effect::Spring),
            Call::StopAll,
            Call::Unacquire,
            Call::Autocentre(true),
        ]
    );
    // And again, or dropped: nothing left to do.
    s.close().unwrap();
    drop(s);
    assert_eq!(fake.take(), []);
}

#[test]
fn autocentre_that_was_off_or_is_not_there_is_left_alone() {
    for was in [Some(false), None] {
        let fake = Fake::new(true, was);
        let mut s = sender(&fake);
        assert!(!s.changes_autocentre());
        s.backend.acquire().unwrap();
        s.close().unwrap();
        assert!(!fake.take().iter().any(|c| matches!(c, Call::Autocentre(_))));
    }
    // A killed run's is put back without taking the wheel.
    let fake = Fake::new(true, Some(false));
    let mut wheel = DiWheel::new(fake.clone());
    wheel.restore(0).unwrap();
    assert_eq!(fake.take(), [Call::Autocentre(true)]);
}

#[test]
fn a_taken_wheel_is_an_error_of_its_own_and_unplugging_another() {
    use crate::wheel_force::backend::{is_lost, is_unplugged};
    let fake = Fake::new(false, Some(true));
    let mut wheel = DiWheel::new(fake.clone());
    fake.world().refuse = Some(Hr::OTHER_APP);
    let e = wheel.acquire().unwrap_err();
    assert!(is_lost(&e) && e.to_string().contains("0x80070005"), "{e}");
    fake.world().refuse = None;
    wheel.acquire().unwrap();
    wheel.upload(Params::Constant { direction: 0x4000, level: 100 }).unwrap();
    fake.world().fail = Some(Hr::INPUT_LOST);
    assert!(is_lost(&wheel.play(Effect::Constant).unwrap_err()));
    // Nothing more is written until it is taken again.
    assert!(is_lost(&wheel.upload(Params::Constant { direction: 0x4000, level: 100 }).unwrap_err()));
    fake.take();
    wheel.release().unwrap();
    assert!(fake.take().ends_with(&[Call::Unload(Effect::Constant), Call::Unacquire]));
    wheel.acquire().unwrap();
    fake.world().fail = Some(Hr::UNPLUGGED);
    assert!(is_unplugged(&wheel.upload(Params::Constant { direction: 0x4000, level: 100 }).unwrap_err()));
}

#[test]
fn windows_sends_60_percent_at_most_in_all() {
    let limits = Limits::of(true);
    assert_eq!((limits.total, limits.strength), (0.60, 60));
    assert_eq!(Limits::of(false).total, 0.60);
    let fake = Fake::new(true, Some(true));
    let mut s = sender(&fake);
    s.total = limits.total;
    s.backend.acquire().unwrap();
    // (A strength from a Linux devices.txt: held to the cap.)
    let mut engine = Engine::new(Tune { strength: 60, min: 0, centring: 100, invert: false });
    engine.limits = limits;
    let mut now = Instant::now();
    let (mut most, mut all) = (0, 0);
    for i in 0..300 {
        let wheel = Some(if i == 0 { 0.0 } else { 20.0 });
        let push = if i < 200 { 1.0 } else { 0.0 };
        engine.frame(Frame { at: now, push, centring: 1.0, wheel, swing: None, end: 450.0, driven: true });
        let c = engine.tick(now);
        assert!(c.push.abs() + c.centring <= 0.60001, "{c:?}");
        s.apply(&c, now).unwrap();
        now += 8 * MS;
    }
    let (mut push, mut spring) = (0, 0);
    for c in fake.take() {
        match c {
            Call::Create(_, shape, _) | Call::Set(_, shape) => match shape {
                Shape::Constant(m) => push = m.abs(),
                Shape::Spring { saturation, .. } => spring = saturation as i32,
            },
            _ => continue,
        }
        (most, all) = (most.max(push), all.max(push + spring));
    }
    assert!((5990..=6000).contains(&most), "{most}");
    assert!(all <= 6000, "{all}");
}

#[test]
fn a_steering_that_stops_arriving_is_noticed() {
    let t = Instant::now();
    let at = |ms| t + ms * MS;
    let mut w = Watch::default();
    // Both move: heard.
    for i in 0..100 {
        let v = i as f32 / 200.0;
        assert!(!w.deaf(Some(v), Some(v), at(i * 16)));
    }
    // The device turns on, the player's stays.
    let mut w = Watch::default();
    assert!(!w.deaf(Some(0.0), Some(0.0), at(0)));
    assert!(!w.deaf(Some(0.0), Some(0.05), at(2000)), "too small a turn");
    assert!(!w.deaf(Some(0.0), Some(0.2), at(2010)));
    assert!(!w.deaf(Some(0.0), Some(0.2), at(2400)));
    assert!(w.deaf(Some(0.0), Some(0.3), at(2520)));
    // Not at the player's measured end, nor with nothing read.
    let mut w = Watch::default();
    for (p, d, ms) in [(Some(1.0), Some(0.7), 0), (Some(1.0), Some(1.0), 1000), (Some(1.0), Some(1.0), 3000)] {
        assert!(!w.deaf(p, d, at(ms)));
    }
    assert!(!w.deaf(None, Some(0.9), at(4000)) && !w.deaf(Some(0.0), None, at(5000)));
}

/// How long something that must happen is waited for: a slow runner is late.
const PATIENCE: Duration = Duration::from_secs(2);

/// Wait until `done`; false if it never is.
fn wait_for(mut done: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + PATIENCE;
    while !done() {
        if Instant::now() > end {
            return false;
        }
        std::thread::sleep(5 * MS);
    }
    true
}

/// The output thread on the fake, fed game frames in real time.
struct Game {
    fake: Fake,
    out: Output,
    turned: f32,
    steer: f32,
    push: f32,
    centring: f32,
    driven: bool,
}

impl Game {
    fn new(spring: bool) -> Game {
        let fake = Fake::new(spring, Some(true));
        let f = fake.clone();
        let out = Output::start(move || Ok(DiWheel::new(f)), Driver::Logitech, Tune::default(), None);
        Game { fake, out, turned: 0.0, steer: 0.0, push: 1.0, centring: 0.0, driven: true }
    }

    fn play(&mut self, ms: u64) {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            let (turned, steer) = (self.turned, self.steer);
            let (push, centring, driven) = (self.push, self.centring, self.driven);
            let f = Frame { at: Instant::now(), push, centring, wheel: Some(turned), swing: None, end: 450.0, driven };
            self.out.tell(|i| (i.frame, i.steer) = (Some(f), Some(steer)));
            std::thread::sleep(15 * MS);
        }
    }

    /// Frames until `done`, for as long as `wait_for` waits.
    fn play_until(&mut self, done: impl Fn(&Game) -> bool) {
        let end = Instant::now() + PATIENCE;
        while !done(self) && Instant::now() < end {
            self.play(15);
        }
    }

    fn drive(&mut self) {
        self.turned = 0.0;
        self.play(50);
        self.turned = 10.0;
        self.play(300);
    }
}

#[test]
fn a_lost_wheel_is_stopped_then_armed_and_faded_in_again() {
    let mut g = Game::new(false);
    g.turned = 0.0;
    g.play(100);
    assert!(g.fake.take().is_empty(), "not taken before there is force to play");
    g.drive();
    g.play_until(|g| g.fake.world().acquired);
    assert!(g.fake.take().contains(&Call::Acquire));
    g.fake.world().fail = Some(Hr::INPUT_LOST);
    g.play(300);
    g.play_until(|g| g.out.report().state == State::Waiting);
    assert_eq!(g.out.report().state, State::Waiting, "arming anew");
    let calls = g.fake.take();
    assert!(calls.contains(&Call::Unload(Effect::Constant)));
    assert!(!calls.contains(&Call::Autocentre(true)), "not handed back while the game goes on");
    assert_eq!(g.out.report().failed, None);
    g.turned = 20.0;
    g.play(200);
    g.play_until(|g| g.out.report().state == State::Ramping);
    assert_eq!(g.out.report().state, State::Ramping);
    assert!(g.fake.take().contains(&Call::Acquire));
}

#[test]
fn a_panic_releases_and_puts_autocentre_back() {
    let mut g = Game::new(true);
    g.drive();
    g.fake.take();
    g.fake.world().panic = true;
    g.play_until(|g| g.out.report().failed.is_some() && g.fake.world().autocentre == Some(true));
    assert_eq!(g.out.report().failed, Some(Failed::Panic));
    let calls = g.fake.take();
    assert!(calls.ends_with(&[Call::Unacquire, Call::Autocentre(true)]), "{calls:?}");
}

#[test]
fn a_silent_steering_stops_the_force() {
    let mut g = Game::new(false);
    g.drive();
    g.fake.world().position = 0.5;
    g.play(900);
    g.play_until(|g| g.out.report().failed.is_some() && !g.fake.world().acquired);
    assert_eq!(g.out.report().failed, Some(Failed::Unsafe(SILENT)));
    let w = g.fake.world();
    assert!(!w.acquired && w.autocentre == Some(true));
}

#[test]
fn a_wheel_the_system_keeps_refusing_is_given_up_on() {
    let mut g = Game::new(false);
    g.fake.world().refuse = Some(Hr::OTHER_APP);
    g.drive();
    assert_eq!(g.out.report().failed, None, "tried again for a while");
    g.play(2000);
    g.play_until(|g| g.out.report().failed.is_some());
    assert!(matches!(g.out.report().failed, Some(Failed::Open(e)) if e.contains("0x80070005")));
    assert_eq!(g.fake.world().autocentre, Some(true));
}

#[test]
fn f1_in_a_game_a_short_silence_or_a_wait_keeps_the_wheel_and_a_pause_gives_it_back() {
    let mut g = Game::new(false);
    g.drive();
    g.fake.take();
    // No frames: a hitch.
    std::thread::sleep(Duration::from_millis(400));
    assert!(wait_for(|| g.out.report().state == State::Stopped(Cause::Silence)));
    g.driven = false;
    g.play(200);
    g.play_until(|g| g.out.report().state == State::Waiting);
    assert_eq!(g.out.report().state, State::Waiting);
    let calls = g.fake.take();
    assert!(!calls.contains(&Call::Unacquire) && g.fake.world().acquired, "{calls:?}");
    for unfocused in [false, true] {
        g.driven = true;
        g.play(200);
        g.play_until(|g| g.fake.world().acquired);
        assert!(g.fake.world().acquired);
        g.out.tell(|i| (i.paused, i.unfocused) = (!unfocused, unfocused));
        wait_for(|| !g.fake.world().acquired);
        let w = g.fake.world();
        assert!(!w.acquired && w.autocentre == Some(false), "given back, autocentre later: {unfocused}");
        drop(w);
        g.out.tell(|i| (i.paused, i.unfocused) = (false, false));
    }
    // Closed: handed back, last.
    g.fake.take();
    let fake = g.fake.clone();
    drop(g);
    assert_eq!(fake.take().last(), Some(&Call::Autocentre(true)));
}

#[test]
fn f1_the_test_s_screens_keep_the_wheel_between_pushes() {
    let g = Game::new(false);
    g.out.tell(|i| i.keep = true);
    assert!(wait_for(|| g.fake.world().acquired), "before any push");
    g.out.tell(|i| i.pulse = (1, 0.1));
    std::thread::sleep(Duration::from_millis(1400));
    assert!(g.fake.world().acquired, "and after one");
    assert_eq!(g.fake.world().autocentre, Some(false));
    assert!(!g.fake.take().contains(&Call::Unacquire));
    g.out.tell(|i| i.unfocused = true);
    assert!(wait_for(|| !g.fake.world().acquired), "but not without the focus");
}

#[test]
fn f3_autocentre_is_said_to_be_asked_for_not_done() {
    let fake = Fake::new(true, Some(true));
    LOGGED.with_borrow_mut(Vec::clear);
    let mut wheel = DiWheel::new(fake);
    wheel.acquire().unwrap();
    drop(wheel);
    let log = LOGGED.with_borrow(|l| l.join("\n"));
    assert!(log.contains("autocentre asked off") && log.contains("autocentre asked back on"), "{log}");
}

#[test]
fn f5_an_autocentre_that_cannot_be_read_or_turned_off_is_told_of() {
    let mut unread = DiWheel::new(Fake::new(true, None));
    assert!(unread.caps().own_pull);
    unread.acquire().unwrap();
    assert!(!DiWheel::new(Fake::new(true, Some(false))).caps().own_pull);
    let fake = Fake::new(true, Some(true));
    fake.world().stuck = true;
    let mut wheel = DiWheel::new(fake);
    assert!(!wheel.caps().own_pull, "not known before it is tried");
    wheel.acquire().unwrap();
    assert!(wheel.caps().own_pull);
}

#[test]
fn f6_a_position_that_cannot_be_read_for_a_second_stops_the_force() {
    let mut g = Game::new(false);
    g.drive();
    g.fake.world().blind = true;
    g.play(600);
    assert_eq!(g.out.report().failed, None, "a few failed reads pass");
    g.play(900);
    g.play_until(|g| g.out.report().failed.is_some() && !g.fake.world().acquired);
    assert_eq!(g.out.report().failed, Some(Failed::Unsafe(UNREAD)));
    assert!(!g.fake.world().acquired);
}

/// The wheel goes to `to` (-1 to 1) in small steps, then stays for `then` ms.
fn goes(g: &mut Game, to: f32, then: u64) {
    let from = g.steer;
    for i in 1..=8 {
        g.steer = from + (to - from) * i as f32 / 8.0;
        g.fake.world().position = g.steer;
        g.play(40);
    }
    g.play(then);
}

#[test]
fn n3_the_spring_alone_driving_the_wheel_out_stops_it_for_this_game() {
    let stopped = State::Stopped(Cause::Drift);
    // With a push playing too, it is the player's business.
    let mut g = Game::new(true);
    (g.push, g.centring) = (0.5, 1.0);
    g.drive();
    goes(&mut g, 0.8, 1800);
    assert_ne!(g.out.report().state, stopped);
    // Far out and staying there, or coming back in: a player's hands.
    g.push = 0.0;
    g.play(1800);
    assert_ne!(g.out.report().state, stopped, "not moving outward");
    goes(&mut g, 0.1, 1800);
    assert_ne!(g.out.report().state, stopped);
    // Going outward and on to the end.
    goes(&mut g, -0.9, 500);
    assert_ne!(g.out.report().state, stopped, "not at once");
    g.play(1200);
    g.play_until(|g| g.out.report().state == State::Stopped(Cause::Drift) && !g.fake.world().acquired);
    let r = g.out.report();
    assert_eq!((r.state, r.failed), (stopped, None), "for this game, the output stays");
    assert!(!g.fake.world().acquired);
}

#[test]
fn p1_a_wheel_held_and_then_turned_far_and_back_is_the_player_s() {
    let mut g = Game::new(true);
    g.centring = 1.0;
    g.drive();
    goes(&mut g, 0.3, 2000);
    goes(&mut g, 0.8, 300);
    goes(&mut g, 0.0, 1800);
    assert_ne!(g.out.report().state, State::Stopped(Cause::Drift));
}

#[test]
fn n2_a_stall_s_stale_steering_is_not_a_silent_one() {
    let mut g = Game::new(false);
    g.drive();
    // No frames for a while: the wheel is turned, the player's reading is old.
    std::thread::sleep(Duration::from_millis(250));
    g.fake.world().position = 0.5;
    std::thread::sleep(Duration::from_millis(900));
    assert!(wait_for(|| g.out.report().state == State::Stopped(Cause::Silence)));
    assert_eq!(g.out.report().failed, None);
    g.steer = 0.5;
    g.play(900);
    assert_eq!(g.out.report().failed, None);
}

#[test]
fn n7_a_read_that_says_unplugged_is_an_unplug() {
    let mut g = Game::new(false);
    g.drive();
    g.fake.world().pulled = true;
    g.play(200);
    assert_eq!(g.out.report().failed, Some(Failed::Gone));
}

#[test]
fn f4_windows_starts_at_30_percent_and_15_percent_centring_at_most() {
    let windows = Limits::of(true);
    assert_eq!((windows.default, windows.centring), (30, 60));
    assert_eq!((Limits::of(false).default, Limits::of(false).centring), (30, 100));
    let t = crate::wheel_force::Saved::default().tune_for(windows);
    assert_eq!((t.strength, t.centring), (30, 60));
}

#[test]
fn state_gain_and_status_are_logged_and_a_failed_query_stops_nothing() {
    for failing in [None, Some(Hr::NOT_EXCLUSIVE)] {
        let fake = Fake::new(false, Some(true));
        fake.world().mute_queries = failing;
        LOGGED.with_borrow_mut(Vec::clear);
        let mut wheel = DiWheel::new(fake);
        wheel.acquire().unwrap();
        wheel.upload(Params::Constant { direction: 0x4000, level: 3000 }).unwrap();
        wheel.play(Effect::Constant).unwrap();
        wheel.play(Effect::Constant).unwrap();
        let log = LOGGED.with_borrow(|l| l.join("\n"));
        let wanted: [&str; 2] = match failing {
            None => ["gain 10000 of 10000, state 0x00000050 (actuators on, power on)", "constant force: playing;"],
            Some(_) => ["gain not read (0x80040205)", "constant force: status not read (0x80040205)"],
        };
        assert!(wanted.iter().all(|w| log.contains(w)), "{log}");
        assert_eq!(log.matches("\nconstant force:").count(), 1, "said once: {log}");
        assert!(wheel.position().is_some_and(|p| p.is_ok()), "still ours");
    }
}

#[test]
fn a_push_the_wheel_was_taken_from_is_repeated_not_asked_about() {
    use crate::wheel_force::run::{At, FirstRun, Push, LOGGED};
    let fake = Fake::new(false, Some(true));
    let inside = fake.clone();
    let out = Output::start(move || Ok(DiWheel::new(inside)), Driver::Logitech, Saved::default().tune(), None);
    let mut run = FirstRun::new(out, (0x046d, 0xc24f), "dinput".into(), "a wheel".into(), Saved::default());
    LOGGED.with_borrow_mut(Vec::clear);
    let mut now = Instant::now();
    let at = At { degrees: Some(0.0), wide: Some(0.0), position: Some(0.0) };
    let step = |run: &mut FirstRun, now: &mut Instant, ms: u64| {
        *now += Duration::from_millis(ms);
        run.keep_up(*now, true);
        run.poll(*now, at, true).unwrap();
        run.keep_up(*now, true);
        run.poll(*now, at, true).unwrap();
    };
    step(&mut run, &mut now, 100);
    run.go_on(now);
    for unsent in 1..=3 {
        step(&mut run, &mut now, 3100);
        assert!(matches!(run.push, Push::Pushing { .. }), "{unsent}");
        // (Taken while it plays; the next step sees the thread has noticed.)
        fake.world().fail = Some(Hr::INPUT_LOST);
        step(&mut run, &mut now, 1300);
        assert!(run.seen().is_none(), "not asked about");
        assert_eq!(run.test().level(), 0.15);
        if unsent < 3 {
            assert!(run.unsent && matches!(run.push, Push::Warning(_)), "{unsent}");
        }
    }
    assert!(matches!(&run.stage, Stage::Failed(w) if w.contains("could not be sent")), "{:?}", run.stage);
    let log = LOGGED.with_borrow(|l| l.join("\n"));
    assert!(log.contains("not sent:") && log.contains("0x8007001E"), "{log}");
}

#[test]
fn a_wheel_never_read_is_not_said_to_have_stood_still() {
    use crate::wheel_force::run::{At, FirstRun, Push, Seen};
    let fake = Fake::new(false, Some(true));
    let inside = fake.clone();
    let out = Output::start(move || Ok(DiWheel::new(inside)), Driver::Logitech, Saved::default().tune(), None);
    let mut run = FirstRun::new(out, (0x046d, 0xc24f), "dinput".into(), "a wheel".into(), Saved::default());
    let mut now = Instant::now();
    let step = |run: &mut FirstRun, now: &mut Instant, ms: u64| {
        *now += Duration::from_millis(ms);
        run.keep_up(*now, true);
        run.poll(*now, At::default(), true).unwrap();
        run.keep_up(*now, true);
        run.poll(*now, At::default(), true).unwrap();
    };
    step(&mut run, &mut now, 100);
    run.go_on(now);
    for level in [0.15, 0.25, 0.35] {
        step(&mut run, &mut now, 3100);
        step(&mut run, &mut now, 1300);
        assert_eq!((run.seen(), run.test().level()), (Some(Seen::Unread), level));
        // One repeat by a wheel button, then no more.
        run.wheel_pressed(now);
        step(&mut run, &mut now, 3100);
        step(&mut run, &mut now, 1300);
        run.wheel_pressed(now);
        assert!(matches!(run.push, Push::Asking { .. }) && run.test().level() == level);
        run.answer(None, now);
    }
    assert!(matches!(&run.stage, Stage::Failed(w) if w.contains("could not see")), "{:?}", run.stage);
}
