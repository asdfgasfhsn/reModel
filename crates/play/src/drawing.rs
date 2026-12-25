//! A cabinet's line drawing (docs/play.md, "Channels"), read from a file and
//! painted as lines that draw themselves in. The player puts
//! `<set>.lines.json` or `<kind>.lines.json` in the data folder's
//! `cabinets/`.
//!
//! The file is plain visible lines, hidden ones already left out:
//! `{"box": 240, "full": DETAIL, "small": DETAIL}`, a DETAIL being
//! `{"width": 1.05, "lines": [[x0, y0, x1, y1, …], …]}`: open polylines in
//! the order they are drawn, in a square `box` units a side. `small` leaves
//! the fine parts out, for drawing at about 100 pixels.

use std::path::Path;

use egui::{pos2, Color32, Pos2, Rect, Shape, Stroke};

/// What no drawing needs more of.
const MOST_BYTES: u64 = 512 << 10;
const MOST_POINTS: usize = 40_000;
/// Below this side, in screen pixels, the `small` lines are drawn.
const SMALL_BELOW: f32 = 220.0;

#[derive(Debug, Default, PartialEq)]
struct Detail {
    /// Line width in box units.
    width: f32,
    lines: Vec<Vec<Pos2>>,
    /// Their length together.
    length: f32,
}

#[derive(Debug, Default, PartialEq)]
pub struct Drawing {
    side: f32,
    full: Detail,
    small: Detail,
}

/// The name a kind of cabinet's drawing goes by.
pub fn kind_name(cabinet: romset::Cabinet) -> Option<&'static str> {
    use romset::Cabinet as C;
    Some(match cabinet {
        C::Driving => "wheel",
        C::Handlebar => "bars",
        C::RideOn => "board",
        C::Gun => "gun",
        C::TwinStick => "twin",
        C::StickAndButtons | C::FlightStick => "stick",
        C::Special => return None,
    })
}

/// The player's drawing for `game` in `dir`: its own, else its title's, else
/// its kind's.
pub fn find(game: &romset::Game, dir: &Path) -> Option<Drawing> {
    let title = romset::variants::title_of(game.id);
    [Some(game.id), game.parent, Some(title), kind_name(game.cabinet)].into_iter().flatten().find_map(|stem| {
        let path = dir.join(format!("{stem}.lines.json"));
        let size = std::fs::metadata(&path).ok()?.len();
        let text = (size <= MOST_BYTES).then(|| std::fs::read_to_string(&path).ok()).flatten();
        let drawing = text.as_deref().and_then(parse);
        if drawing.is_none() {
            eprintln!("cabinet drawing {}: not one reModel can draw", path.display());
        }
        drawing
    })
}

fn detail(v: &serde_json::Value, points: &mut usize) -> Option<Detail> {
    let width = v.get("width")?.as_f64()? as f32;
    let mut out = Detail { width: width.clamp(0.1, 20.0), ..Detail::default() };
    for line in v.get("lines")?.as_array()? {
        let numbers = line.as_array()?;
        *points += numbers.len() / 2;
        if *points > MOST_POINTS || numbers.len() % 2 != 0 {
            return None;
        }
        let line = numbers
            .chunks_exact(2)
            .map(|p| Some(pos2(p[0].as_f64()? as f32, p[1].as_f64()? as f32)))
            .collect::<Option<Vec<_>>>()?;
        out.length += line.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
        out.lines.push(line);
    }
    (out.length > 0.0 && out.length.is_finite()).then_some(out)
}

pub fn parse(text: &str) -> Option<Drawing> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let side = v.get("box")?.as_f64()? as f32;
    let mut points = 0;
    let full = detail(v.get("full")?, &mut points)?;
    let small = detail(v.get("small")?, &mut points)?;
    (side > 0.0).then_some(Drawing { side, full, small })
}

/// The first `length` of `line`, and what of the length is left after it.
fn along(line: &[Pos2], length: f32) -> (Vec<Pos2>, f32) {
    let mut left = length;
    let mut out: Vec<Pos2> = line.first().copied().into_iter().collect();
    for w in line.windows(2) {
        let d = w[0].distance(w[1]);
        if d > left {
            out.push(w[0] + (w[1] - w[0]) * (left / d));
            return (out, 0.0);
        }
        out.push(w[1]);
        left -= d;
    }
    (out, left)
}

impl Drawing {
    /// Paint it inside `within`, `done` (0..1) of its length drawn.
    pub fn paint(&self, painter: &egui::Painter, within: Rect, done: f32, ink: Color32) {
        let side = within.width().min(within.height());
        let detail =
            if side * painter.ctx().pixels_per_point() < SMALL_BELOW { &self.small } else { &self.full };
        let k = side / self.side;
        let origin = within.center() - egui::vec2(side, side) / 2.0;
        // (Never thinner than shows.)
        let stroke = Stroke::new((detail.width * k).max(1.0), ink);
        let mut left = detail.length * done.clamp(0.0, 1.0);
        for line in &detail.lines {
            if left <= 0.0 {
                break;
            }
            let (part, rest) = along(line, left);
            left = if done >= 1.0 { f32::MAX } else { rest };
            if part.len() > 1 {
                painter.add(Shape::line(part.iter().map(|p| origin + p.to_vec2() * k).collect(), stroke));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"{"box": 240, "full": {"width": 1.05, "length": 20, "lines": [[0,0,10,0],[10,0,10,10]]},
        "small": {"width": 2.3, "length": 10, "lines": [[0,0,10,0]]}}"#;

    #[test]
    fn lines_are_read_and_anything_else_refused() {
        let d = parse(FILE).unwrap();
        assert_eq!((d.side, d.full.length, d.small.lines.len()), (240.0, 20.0, 1));
        for bad in ["", "{}", "[]", r#"{"box":0,"full":{"width":1,"lines":[]},"small":{"width":1,"lines":[]}}"#] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        assert_eq!(parse(&FILE.replace("[0,0,10,0],", "[0,0,10],")), None);
    }

    #[test]
    fn a_line_is_drawn_part_way() {
        let line = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0)];
        assert_eq!(along(&line, 5.0), (vec![pos2(0.0, 0.0), pos2(5.0, 0.0)], 0.0));
        assert_eq!(along(&line, 15.0).0.last(), Some(&pos2(10.0, 5.0)));
        assert_eq!(along(&line, 25.0), (line.to_vec(), 5.0));
    }

    #[test]
    fn a_game_s_own_drawing_wins_over_its_kind_s() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/test-cabinets");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("wheel.lines.json"), FILE).unwrap();
        std::fs::write(dir.join("daytona.lines.json"), FILE.replace("240", "480")).unwrap();
        let game = |id| romset::games::find(id).unwrap();
        assert_eq!(find(game("daytona"), &dir).unwrap().side, 480.0);
        assert_eq!(find(game("srallyc"), &dir).unwrap().side, 240.0);
        assert_eq!(find(game("vf2"), &dir), None, "a game without one has none");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
