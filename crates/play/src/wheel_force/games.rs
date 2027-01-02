//! The games with wheel force, and what each asks of the wheel
//! (docs/force-feedback.md, section 10). `indy500` tells its steering board,
//! whose model works the force out; `stcc` tells the same board; `daytona`
//! speaks nearly the same commands, each once; the others work the force out
//! themselves and send a side and a level each frame. The Model 3 racers
//! follow (section 10.1): `lemans24` has the same steering board, `scud`,
//! `daytona2` and `dirtdvls` another ([`drive_board`]), `srally2` and `eca`
//! send levels. All but `indy500` are previews: no real wheel has played
//! them, and each is off until the player turns it on.

use super::{drive_board, GAME};
use model2::wheel_board::{Commands, Effect};
use romset::{Decoded, Feedback, FfProtocol};

/// What a game asks of its wheel at a moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Asks {
    /// What its steering board was told.
    pub board: Commands,
    /// The force the game worked out itself, -1 to 1, right positive; None:
    /// the board's.
    pub push: Option<f32>,
    /// Its pushes are the steering's own pull, not blows: they are damped as a
    /// pull to the middle is, and a wheel that runs away against them is one
    /// the wrong way round.
    pub steers: bool,
}

impl From<Commands> for Asks {
    fn from(board: Commands) -> Asks {
        Asks { board, ..Asks::default() }
    }
}

impl Asks {
    /// Nothing plays but a pull back to where the wheel is to be.
    pub fn only_centres(&self) -> bool {
        self.steers || self.board.only_centres()
    }

    /// For the log.
    pub fn text(&self) -> String {
        match self.push {
            Some(p) => format!("the game asks for {:+.0}%", p * 100.0),
            None => format!("the board has {:?}, offset {}", self.board.effect(), self.board.offset()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    /// By the steering board the machine has (`model2::drive`).
    Board { steers: bool },
    /// The same commands, kept here: the machine has no such board.
    Once,
    /// As `Once`, its pushes below level 4 the pull of a corner
    /// (`lemans24`, docs/games/lemans24.md).
    Corners,
    /// The other drive board's commands ([`drive_board`]), its strongest push
    /// at this level.
    Drive { most: u8 },
    /// A side and a level each frame.
    Level,
}

/// A game with wheel force.
#[derive(Debug)]
pub struct Game {
    pub id: &'static str,
    /// Its other versions that say the same, each with words of its own that
    /// say when it is driven ([`Game::driven`]).
    versions: &'static [&'static str],
    how: How,
}

const fn game(id: &'static str, how: How) -> Game {
    Game { id, versions: &[], how }
}

const fn with(id: &'static str, versions: &'static [&'static str], how: How) -> Game {
    Game { id, versions, how }
}

/// The previews, in the order of their bits in [`Previews`] (so new ones go
/// last).
pub static PREVIEWS: [Game; 11] = [
    game("stcc", How::Board { steers: true }),
    game("daytona", How::Once),
    game("srallyc", How::Level),
    game("sgt24h", How::Level),
    game("overrev", How::Level),
    // Model 3's.
    with("scud", &["scuda", "scudj", "scudplus"], How::Drive { most: 7 }),
    with("daytona2", &["dayto2pe"], How::Drive { most: 14 }),
    game("lemans24", How::Corners),
    game("srally2", How::Level),
    game("dirtdvls", How::Drive { most: 7 }),
    with("eca", &["ecau", "ecaj", "ecap"], How::Level),
];
static INDY500: Game = game(GAME, How::Board { steers: false });

pub fn find(id: &str) -> Option<&'static Game> {
    std::iter::once(&INDY500).chain(&PREVIEWS).find(|g| g.id == id || g.versions.contains(&id))
}

impl Game {
    pub fn preview(&self) -> bool {
        self.id != GAME
    }

    /// Whether `name` is its title, or a version's as the player names it.
    pub fn is_called(&self, name: &str) -> bool {
        let named = |id: &str| {
            romset::catalogue::find(id).is_some_and(|e| e.title == name) || romset::catalogue::display_name(id) == name
        };
        named(self.id) || self.versions.iter().any(|id| named(id))
    }

    /// Whether it is being driven: boards are also sent centring outside a
    /// race. As the ground table of its version `set` says, or for one without
    /// its bumps.
    pub fn driven(set: &str, peek: impl Fn(u32, usize) -> Option<u32>) -> bool {
        if let Some(((at, len), from, to)) = romset::games::ground::ground(set).map(|g| g.only_while) {
            return peek(at, len as usize).is_some_and(|v| (from..=to).contains(&v));
        }
        let b = romset::games::bumps::bumps(set);
        !b.and_while.is_empty() && b.driving(peek)
    }
}

/// The previews a wheel's player has turned on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Previews(u16);

#[cfg(test)]
pub const NONE: Previews = Previews(0);

impl Previews {
    fn bit(id: &str) -> u16 {
        PREVIEWS.iter().position(|g| g.id == id).map_or(0, |i| 1 << i)
    }

    /// Whether `game` may have force as far as this goes.
    pub fn allow(self, game: &Game) -> bool {
        !game.preview() || self.has(game.id)
    }

    pub fn has(self, id: &str) -> bool {
        self.0 & Self::bit(id) != 0
    }

    pub fn set(&mut self, id: &str, on: bool) {
        self.0 = if on { self.0 | Self::bit(id) } else { self.0 & !Self::bit(id) };
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// As `devices.txt` has it: the games' ids. (Unknown ones are left out.)
    pub fn parse(text: &str) -> Previews {
        let mut p = Previews::default();
        text.split_whitespace().for_each(|id| p.set(id, true));
        p
    }

    pub fn text(self) -> String {
        PREVIEWS.iter().map(|g| g.id).filter(|id| self.has(id)).collect::<Vec<_>>().join(" ")
    }
}

/// A push `daytona` sent lasts so many frames, 0.3 s: it says so once and,
/// along a wall, takes it back only seconds later.
const ONCE_FRAMES: u32 = 17;
/// `lemans24`'s pushes from this level on are blows and kerbs.
const CORNER: u8 = 4;
/// A level that is not said again for so many frames is over, 0.15 s.
const LEVEL_FRAMES: u32 = 9;

/// The highest level, of the motor's most: what the strongest pushes of the
/// games with a board come to (`stcc` 30 of 63, `daytona` 32), so that the same
/// Strength does for all.
const LEVEL_MOST: f32 = 0.5;

/// What a game's frames come to, for the games whose board the machine does
/// not keep.
#[derive(Debug, Default)]
pub struct Listener {
    /// As told, and what holds once a push is over.
    board: Commands,
    rest: Commands,
    push: f32,
    /// Frames since the last command that counted.
    since: u32,
}

impl Listener {
    /// After a frame in which the game sent `sent`; `machine`: what the
    /// machine's own board was told.
    pub fn frame(&mut self, game: &Game, proto: FfProtocol, sent: &[u8], machine: Option<&Commands>) -> Asks {
        self.since = self.since.saturating_add(1);
        match game.how {
            How::Board { steers } => Asks { steers, ..machine.copied().unwrap_or_default().into() },
            How::Once | How::Corners | How::Drive { .. } => {
                for &c in sent {
                    match game.how {
                        How::Drive { most } => drive_board::tell(&mut self.board, c, most),
                        _ => self.board.command(c),
                    }
                    if matches!(self.board.effect(), Effect::Left(_) | Effect::Right(_) | Effect::Outwards(_)) {
                        self.since = 0;
                    } else {
                        self.rest = self.board;
                    }
                }
                if self.since >= ONCE_FRAMES {
                    self.board = self.rest;
                }
                let corner = matches!(self.board.effect(), Effect::Left(n) | Effect::Right(n) if n < CORNER);
                Asks { steers: game.how == How::Corners && corner, ..self.board.into() }
            }
            How::Level => {
                for &c in sent {
                    // (A byte that is no level, `srallyc`'s `15` between two of
                    // them, leaves the last one.)
                    match proto.read(c) {
                        Decoded::Is(f) => (self.push, self.since) = (level(proto, f), 0),
                        // (`ecap` says so of the same level again.)
                        Decoded::Keep => self.since = 0,
                        _ => {}
                    }
                }
                if self.since >= LEVEL_FRAMES {
                    self.push = 0.0;
                }
                Asks { push: Some(self.push), steers: true, ..Asks::default() }
            }
        }
    }
}

/// A level as a force. How strong each was on the cabinet is not known: they
/// are taken as even steps, up to [`LEVEL_MOST`].
fn level(proto: FfProtocol, f: Feedback) -> f32 {
    let size = match proto {
        // (Its level 0 is sent as the first of 32, a push left or right.)
        FfProtocol::Rally => ((f.strength * 32.0 - 1.0) / 31.0).max(0.0),
        _ => f.strength,
    };
    size * LEVEL_MOST * f.push.unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hear(id: &str, frames: &[&[u8]]) -> Vec<Asks> {
        let (game, mut l) = (find(id).unwrap(), Listener::default());
        let m2 = romset::games::find(id).ok().and_then(|g| g.force_feedback);
        let proto = m2.or(romset::games::m3_force_feedback(id)).unwrap();
        frames.iter().map(|sent| l.frame(game, proto, sent, None)).collect()
    }

    /// Every one is a game we have, which says when it is driven and whose
    /// commands are decoded; the boards are where they are looked for.
    #[test]
    fn each_game_can_be_heard() {
        for g in PREVIEWS.iter().chain([&INDY500]) {
            let Ok(game) = romset::games::find(g.id) else {
                for &set in g.versions.iter().chain([&g.id]) {
                    let e = romset::catalogue::model3(set).unwrap();
                    assert!(romset::games::m3_force_feedback(set).is_some(), "{set}");
                    assert!(e.controls().analogs.iter().any(|a| a.steering), "{set}");
                    assert!(!Game::driven(set, |_, _| Some(0)) && !Game::driven(set, |_, _| None), "{set}");
                    assert!([1, 6].iter().any(|&v| Game::driven(set, |_, _| Some(v))), "{set}");
                    assert!(std::ptr::eq(find(set).unwrap(), g), "{set}");
                }
                continue;
            };
            assert!(game.force_feedback.is_some() && game.controls.analogs.iter().any(|a| a.steering), "{}", g.id);
            let board = matches!(game.drive_board, Some(romset::DriveBoard::Wheel { .. }));
            assert_eq!(board, matches!(g.how, How::Board { .. }), "{}", g.id);
            assert!(!Game::driven(g.id, |_, _| Some(0)) && !Game::driven(g.id, |_, _| None), "{}", g.id);
            assert!((1..4).any(|v| Game::driven(g.id, |_, _| Some(v))), "{}", g.id);
        }
        // (Harley sends nothing; nobody has looked when the others are driven.)
        for none in ["topskatr", "harley", "scudplusa", "srally2x", "srally2p"] {
            assert!(find(none).is_none(), "{none}");
        }
    }

    /// Time Attack never sets the flag a race has: its clock says it.
    #[test]
    fn overrev_is_driven_in_time_attack_too() {
        let held = |flag, clock| {
            move |at, _| match at {
                0x59_5ca5 => Some(flag),
                0x59_5ce0 => Some(clock),
                _ => Some(0),
            }
        };
        let driven = |flag, clock| Game::driven("overrev", held(flag, clock));
        assert!(driven(1, 62) && driven(1, 0) && driven(0, 47));
        assert!(!driven(0, 0), "menus and demos");
    }

    #[test]
    fn the_previews_are_off_until_turned_on_and_kept_by_name() {
        let mut p = Previews::default();
        assert!(p.allow(find(GAME).unwrap()) && !PREVIEWS.iter().any(|g| p.allow(g)));
        p.set("daytona", true);
        p.set("overrev", true);
        p.set("indy500", true);
        assert_eq!(p.text(), "daytona overrev");
        assert_eq!(Previews::parse("overrev nothing daytona"), p);
        p.set("daytona", false);
        assert!(!p.has("daytona") && p.has("overrev") && !p.has("nothing"));
    }

    /// Recorded: the push along a wall is taken back 352 frames later.
    #[test]
    fn a_push_daytona_sends_once_ends() {
        let mut frames: Vec<&[u8]> = vec![&[0x71], &[0x3a], &[], &[0x53]];
        frames.extend([&[][..]; 30]);
        frames.extend([&[0x53][..], &[0x25]]);
        let heard = hear("daytona", &frames);
        assert_eq!(heard[2].board.effect(), Effect::Soft(2));
        let left = heard.iter().filter(|a| a.board.effect() == Effect::Left(3)).count();
        assert_eq!(left, ONCE_FRAMES as usize + 1);
        assert_eq!(heard[30].board.effect(), Effect::Soft(2), "the pull is back");
        assert_eq!(heard.last().unwrap().board.effect(), Effect::Brake(5));
        assert!(heard.iter().all(|a| a.push.is_none() && !a.steers));
    }

    #[test]
    fn a_level_is_the_games_own_force() {
        let p = |id: &str, c: &[&[u8]]| hear(id, c).last().unwrap().push.unwrap();
        assert_eq!(
            [0x9f, 0xdf, 0x80, 0xc0, 0x7e, 0x00].map(|c| p("srallyc", &[&[c]])),
            [0.5, -0.5, 0.0, 0.0, 0.0, 0.0]
        );
        assert!((p("srallyc", &[&[0x8a], &[0x15]]) - 5.0 / 31.0).abs() < 1e-5, "between two");
        for id in ["overrev", "sgt24h"] {
            assert_eq!([0xf2, 0xf0, 0x0e].map(|c| p(id, &[&[c]])), [0.5, -0.5, 0.0], "{id}");
        }
        // Nothing said for a while: nothing played.
        let mut quiet: Vec<&[u8]> = vec![&[0x9f]];
        quiet.extend([&[][..]; LEVEL_FRAMES as usize]);
        let heard = hear("srallyc", &quiet);
        assert_eq!((heard[1].push, heard.last().unwrap().push), (Some(0.5), Some(0.0)));
    }

    /// Recorded in `srally2` and `eca`: left is `0x01` to `0x3F`.
    #[test]
    fn rally_2_sends_its_force_as_levels() {
        for id in ["srally2", "eca", "ecap"] {
            let p = |c: &[&[u8]]| hear(id, c).last().unwrap().push.unwrap();
            assert_eq!([0x3f, 0x7f, 0x00, 0x40, 0xc9].map(|c| p(&[&[c]])), [-0.5, 0.5, 0.0, 0.0, 0.0], "{id}");
            let mut same: Vec<&[u8]> = vec![&[0x20]];
            same.extend([&[0x90][..]; 30]);
            assert!(p(&same) < -0.2, "{id}: the same again");
        }
    }

    /// `lemans24`'s corner pulls are the steering's; its kerbs are blows.
    #[test]
    fn le_mans_tells_the_board_indy_has() {
        let heard = hear("lemans24", &[&[0x51], &[0x30], &[0x65], &[0x63], &[0x2b]]);
        let effects = heard.iter().map(|a| a.board.effect()).collect::<Vec<_>>();
        use Effect::*;
        assert_eq!(effects, [Left(1), Centre(0), Right(5), Right(3), Brake(3)]);
        assert_eq!(heard.iter().map(|a| a.steers).collect::<Vec<_>>(), [true, false, false, true, false]);
    }

    /// Recorded in `scud`: a hit on the right, then the pull back 56 frames on.
    #[test]
    fn a_hit_in_scud_gives_way_to_the_centring() {
        let mut frames: Vec<&[u8]> = vec![&[0xc7], &[0x17], &[0x67]];
        frames.extend([&[][..]; 55]);
        frames.push(&[0x12]);
        frames.push(&[0xc9]);
        let heard = hear("scud", &frames);
        assert!(matches!(heard[1].board.effect(), Effect::Centre(_)));
        assert!(matches!(heard[2].board.effect(), Effect::Left(_)), "6 is the left");
        assert_eq!(heard.iter().filter(|a| matches!(a.board.effect(), Effect::Left(_))).count(), ONCE_FRAMES as usize);
        assert!(matches!(heard[57].board.effect(), Effect::Centre(_)));
        assert_eq!(heard.last().unwrap().board.effect(), Effect::None, "the race is over");
    }
}
