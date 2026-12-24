//! The logic around DirectInput against a fake of its calls: no Windows and
//! no wheel needed. What the real calls do is not tested anywhere.

use super::*;
use crate::wheel_force::engine::{Command, Engine, Frame, Limits, State, Tune};
use crate::wheel_force::output::{Failed, Output, Watch};
use crate::wheel_force::sender::Sender;
use crate::wheel_force::Driver;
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
    /// A property set while acquired.
    wrong: bool,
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
    fn position(&mut self) -> Result<f32, Hr> {
        Ok(self.world().position)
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
            assert!((coefficient - 2000).abs() <= 1 && saturation <= 2500, "{coefficient} {saturation}");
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
    assert!(fake.take().ends_with(&[Call::Unload(Effect::Constant), Call::Unacquire, Call::Autocentre(true)]));
    wheel.acquire().unwrap();
    fake.world().fail = Some(Hr::UNPLUGGED);
    assert!(is_unplugged(&wheel.upload(Params::Constant { direction: 0x4000, level: 100 }).unwrap_err()));
}

#[test]
fn windows_sends_30_percent_at_most_in_all() {
    let limits = Limits::of(true);
    assert_eq!((limits.total, limits.strength, limits.default), (0.30, 30, 20));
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
        engine.frame(Frame { at: now, push, centring: 1.0, wheel, swing: None, driven: true });
        let c = engine.tick(now);
        assert!(c.push.abs() + c.centring <= 0.30001, "{c:?}");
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
    assert!((2990..=3000).contains(&most), "{most}");
    assert!(all <= 3000, "{all}");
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

/// The output thread on the fake, fed game frames in real time.
struct Game {
    fake: Fake,
    out: Output,
    turned: f32,
    steer: f32,
}

impl Game {
    fn new(spring: bool) -> Game {
        let fake = Fake::new(spring, Some(true));
        let f = fake.clone();
        let out = Output::start(move || Ok(DiWheel::new(f)), Driver::Logitech, Tune::default(), None);
        Game { fake, out, turned: 0.0, steer: 0.0 }
    }

    fn play(&mut self, ms: u64) {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            let (turned, steer) = (self.turned, self.steer);
            let f =
                Frame { at: Instant::now(), push: 1.0, centring: 0.0, wheel: Some(turned), swing: None, driven: true };
            self.out.tell(|i| (i.frame, i.steer) = (Some(f), Some(steer)));
            std::thread::sleep(15 * MS);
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
    assert!(g.fake.take().contains(&Call::Acquire));
    g.fake.world().fail = Some(Hr::INPUT_LOST);
    g.play(300);
    assert_eq!(g.out.report().state, State::Waiting, "arming anew");
    let calls = g.fake.take();
    assert!(calls.contains(&Call::Unload(Effect::Constant)) && calls.contains(&Call::Autocentre(true)));
    assert_eq!(g.out.report().failed, None);
    g.turned = 20.0;
    g.play(200);
    assert_eq!(g.out.report().state, State::Ramping);
    assert!(g.fake.take().contains(&Call::Acquire));
}

#[test]
fn a_panic_releases_and_puts_autocentre_back() {
    let mut g = Game::new(true);
    g.drive();
    g.fake.take();
    g.fake.world().panic = true;
    g.play(200);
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
    assert_eq!(g.out.report().failed, Some(Failed::Silent));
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
    assert!(matches!(g.out.report().failed, Some(Failed::Open(e)) if e.contains("0x80070005")));
    assert_eq!(g.fake.world().autocentre, Some(true));
}
