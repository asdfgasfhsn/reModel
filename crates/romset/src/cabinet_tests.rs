//! The manifest holds every game's cabinet kind, board slugs and input
//! roles, and holds them to the control data they sit beside.

use crate::controls::{Dir, RoleKind};
use crate::{games, variants, Board, BoardFamily, Cabinet, Controls, Game};

fn kinds_of(c: &Controls, player: u8) -> Vec<RoleKind> {
    let names =
        c.buttons.iter().map(|b| b.name).chain(c.analogs.iter().map(|a| a.name)).chain(c.guns.iter().map(|g| g.name));
    names.filter_map(|n| c.role_of(n)).filter(|r| r.player == player).map(|r| r.kind).collect()
}

fn lever_complete(kinds: &[RoleKind], f: impl Fn(Dir) -> RoleKind) -> bool {
    [Dir::Up, Dir::Down, Dir::Left, Dir::Right].into_iter().all(|d| kinds.contains(&f(d)))
}

#[test]
fn every_game_has_board_slugs() {
    for g in games::ALL {
        assert_eq!(g.board.family(), BoardFamily::Model2, "{}", g.id);
        assert_eq!(g.board.family_slug(), "model2");
        let slug = g.board.slug().unwrap_or_else(|| panic!("{}: board revision unconfirmed", g.id));
        assert!(["model2-original", "model2a", "model2b", "model2c"].contains(&slug), "{}: {slug}", g.id);
    }
}

#[test]
fn slugs_are_unique_and_round_trip() {
    let mut seen = Vec::new();
    for c in Cabinet::ALL {
        assert!(!seen.contains(&c.slug()), "{}", c.slug());
        seen.push(c.slug());
        assert_eq!(Cabinet::from_slug(c.slug()), Some(c));
        assert!(c.slug().chars().all(|ch| ch.is_ascii_lowercase() || ch == '-'));
    }
    assert_eq!(Cabinet::from_slug("racing"), None);
    assert_eq!(Board::Unconfirmed.slug(), None);
    assert_eq!(Board::Model2.slug(), Some("model2-original"));
}

#[test]
fn variants_take_their_parents_cabinet() {
    for v in variants::all() {
        let Some(g) = variants::resolve(v) else { continue };
        let parent = games::title(v.parent).unwrap();
        assert_eq!(g.cabinet, parent.cabinet, "{}", v.id);
    }
}

#[test]
fn roles_name_real_inputs_once() {
    for g in games::ALL {
        let c = &g.controls;
        for (i, (name, _)) in c.roles.iter().enumerate() {
            let real = c.button(name).is_some() || c.analog(name).is_some() || c.gun(name).is_some();
            assert!(real, "{}: role for unknown input {name}", g.id);
            assert!(c.roles[..i].iter().all(|(n, _)| n != name), "{}: {name} twice", g.id);
        }
    }
}

#[test]
fn every_game_has_the_cabinet_roles() {
    for g in games::ALL {
        let all = kinds_of(&g.controls, 0).into_iter().chain(kinds_of(&g.controls, 1));
        let all: Vec<RoleKind> = all.collect();
        for k in [RoleKind::Coin, RoleKind::Start, RoleKind::Test, RoleKind::Service] {
            assert!(all.contains(&k), "{}: no {k:?}", g.id);
        }
    }
}

fn check(g: &Game) {
    let c = &g.controls;
    let p1 = kinds_of(c, 1);
    let steering = c.analogs.iter().filter(|a| a.steering).count();
    let has = |k: RoleKind| p1.contains(&k);
    let id = g.id;
    match g.cabinet {
        Cabinet::Driving => {
            assert_eq!(steering, 1, "{id}: a wheel");
            assert!(has(RoleKind::Steer) && has(RoleKind::Gas) && has(RoleKind::Brake), "{id}: wheel and pedals");
            assert!(c.guns.is_empty(), "{id}");
        }
        Cabinet::Handlebar => {
            assert_eq!(steering, 1, "{id}: a handlebar");
            assert!(has(RoleKind::Steer) && has(RoleKind::Gas), "{id}: steer and throttle");
            assert!(c.guns.is_empty(), "{id}");
        }
        Cabinet::RideOn => {
            assert!(!c.analogs.is_empty() && c.guns.is_empty(), "{id}");
            assert!(p1.iter().any(|k| matches!(k, RoleKind::Axis(_) | RoleKind::Steer)), "{id}: a lean");
        }
        Cabinet::Gun => {
            assert!(!c.guns.is_empty(), "{id}: guns");
            assert!(has(RoleKind::Aim) && has(RoleKind::Trigger), "{id}: aim and trigger");
            assert_eq!(steering, 0, "{id}");
        }
        Cabinet::TwinStick => {
            assert!(lever_complete(&p1, RoleKind::LeftLever), "{id}: left lever");
            assert!(lever_complete(&p1, RoleKind::RightLever), "{id}: right lever");
            assert!(c.guns.is_empty() && c.analogs.is_empty(), "{id}");
        }
        Cabinet::StickAndButtons => {
            assert!(lever_complete(&p1, RoleKind::Lever), "{id}: a lever");
            assert!(has(RoleKind::Button(1)), "{id}: a button");
            assert!(c.guns.is_empty() && steering == 0, "{id}");
            // A second player's lever and buttons too.
            let p2 = kinds_of(c, 2);
            assert!(lever_complete(&p2, RoleKind::Lever) && p2.contains(&RoleKind::Button(1)), "{id}: player 2");
        }
        Cabinet::FlightStick => {
            assert!(has(RoleKind::StickX) && has(RoleKind::StickY), "{id}: a stick");
            assert!(c.guns.is_empty() && steering == 0, "{id}");
        }
        Cabinet::Special => {}
    }
}

#[test]
fn cabinet_matches_the_controls() {
    for g in games::ALL {
        check(g);
    }
}

#[test]
fn every_kind_is_in_use() {
    for c in Cabinet::ALL {
        assert!(games::ALL.iter().any(|g| g.cabinet == c), "{c:?} has no game");
    }
}

/// A Model 3 title's controls held to its cabinet kind as [`check`] holds
/// a Model 2 game's, as a Model 3 manifest has them: one player's panel
/// (a pad's inputs are its own player's), a gun's aim as two analogs and
/// its trigger a button, a driving game's pedals analogs on the triggers
/// (as Model 2's).
fn check_model3(id: &str, cabinet: Cabinet, c: &Controls) {
    let p1 = kinds_of(c, 1);
    let steering = c.analogs.iter().filter(|a| a.steering).count();
    let has = |k: RoleKind| p1.contains(&k);
    match cabinet {
        Cabinet::Driving => {
            assert_eq!(steering, 1, "{id}: a wheel");
            assert!(has(RoleKind::Steer) && has(RoleKind::Gas) && has(RoleKind::Brake), "{id}: wheel and pedals");
        }
        Cabinet::Handlebar => {
            assert_eq!(steering, 1, "{id}: a handlebar");
            assert!(has(RoleKind::Steer) && has(RoleKind::Gas), "{id}: steer and throttle");
        }
        Cabinet::RideOn => {
            assert!(!c.analogs.is_empty(), "{id}");
            assert!(p1.iter().any(|k| matches!(k, RoleKind::Axis(_) | RoleKind::Steer)), "{id}: a lean");
        }
        Cabinet::Gun => {
            assert!(has(RoleKind::Aim) && has(RoleKind::Trigger), "{id}: aim and trigger");
            assert_eq!(steering, 0, "{id}");
        }
        Cabinet::TwinStick => {
            assert!(lever_complete(&p1, RoleKind::LeftLever), "{id}: left lever");
            assert!(lever_complete(&p1, RoleKind::RightLever), "{id}: right lever");
        }
        Cabinet::StickAndButtons => {
            assert!(lever_complete(&p1, RoleKind::Lever), "{id}: a lever");
            assert!(has(RoleKind::Button(1)), "{id}: a button");
            assert_eq!(steering, 0, "{id}");
        }
        Cabinet::FlightStick => {
            assert!(has(RoleKind::StickX) && has(RoleKind::StickY), "{id}: a stick");
            assert_eq!(steering, 0, "{id}");
        }
        Cabinet::Special => {}
    }
}

#[test]
fn every_model3_set_has_its_cabinet_and_family() {
    use crate::catalogue::{self, System};
    use crate::games::{model3, model3_controls};
    for e in model3::SETS {
        let c = model3_controls::of(e.id);
        check_model3(e.id, e.cabinet, c);
        // Its bindings have its kind's profile under them, as a Model 2 game's.
        assert_eq!(crate::Bindings::defaults(c).kind(), Some(e.cabinet), "{}", e.id);
        if matches!(e.cabinet, Cabinet::Driving | Cabinet::Handlebar) {
            for name in ["accelerator", "brake"] {
                let i = c.analogs.iter().position(|a| a.name == name).unwrap_or_else(|| panic!("{}: {name}", e.id));
                assert_eq!(c.axis_use(i), crate::controls::AxisUse::OneWay, "{}: {name}", e.id);
            }
        }
        let all: Vec<RoleKind> = kinds_of(c, 0).into_iter().chain(kinds_of(c, 1)).collect();
        for k in [RoleKind::Coin, RoleKind::Start, RoleKind::Test, RoleKind::Service] {
            assert!(all.contains(&k), "{}: no {k:?}", e.id);
        }
        for (i, (name, _)) in c.roles.iter().enumerate() {
            assert!(c.button(name).is_some() || c.analog(name).is_some(), "{}: role for unknown input {name}", e.id);
            assert!(c.roles[..i].iter().all(|(n, _)| n != name), "{}: {name} twice", e.id);
        }
        assert_eq!((e.system, e.family()), (System::Model3, BoardFamily::Model3), "{}", e.id);
        if let Some(p) = e.parent {
            assert_eq!(e.cabinet, catalogue::model3(p).unwrap().cabinet, "{}: its title's cabinet", e.id);
        }
    }
}

/// One arcade stick set up for all such games has the same three on the same
/// buttons in these.
#[test]
fn guard_punch_and_kick_are_the_same_buttons() {
    for (id, guard) in [
        ("vf2", "guard"),
        ("vf2o", "guard"),
        ("vf2a", "guard"),
        ("vf2b", "guard"),
        ("fvipers", "guard"),
        ("doa", "hold"),
        ("lastbrnx", "guard"),
        ("lastbrnxj", "guard"),
        ("lastbrnxu", "guard"),
        ("schamp", "barrier"),
        ("sfight", "barrier"),
    ] {
        let c = &games::find(id).unwrap().controls;
        for (n, name) in [guard, "punch", "kick"].into_iter().enumerate() {
            let at = |name: &str| c.role_of(name).map(|r| (r.player, r.kind));
            let kind = RoleKind::Button(n as u8 + 1);
            assert_eq!(at(name), Some((1, kind)), "{id}");
            assert_eq!(at(&format!("{name}2")), Some((2, kind)), "{id}");
        }
    }
}
