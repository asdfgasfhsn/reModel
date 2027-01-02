//! A cabinet's drawing (docs/play.md, "Channels"), read from a file: solid
//! faces and the lines over them, which draw themselves in. The player puts
//! `<set>.cab.json` or `<kind>.cab.json` in the data folder's `cabinets/`.
//!
//! `{"box": 240, "full": DETAIL, "small": DETAIL}`, a DETAIL being
//! `{"widths": [w0, w1, w2], "faces": [[tone, x, y, x, y, x, y, …], …],
//! "lines": [[weight, x0, y0, x1, y1, …], …]}`, in a square `box` units a
//! side: flat opaque triangles back to front, those of one tone (0 to 3) in
//! a run, six numbers each, then open
//! polylines on top of all of them in the order they are drawn, each of a
//! weight with its own width (0: not drawn). Hidden lines are already out.
//! `small` leaves the fine parts out, for drawing at about 100 pixels.

use romset::catalogue::Entry;
use std::path::Path;

use egui::{pos2, Color32, Mesh, Pos2, Rect, Shape, Stroke};

/// What no drawing needs more of.
const MOST_BYTES: u64 = 512 << 10;
const MOST_POINTS: usize = 60_000;
/// Below this side, in screen pixels, the `small` detail is drawn.
const SMALL_BELOW: f32 = 220.0;
/// How many tones a face may have.
const TONES: usize = 4;
/// The part of the drawing-in the faces fade in over, at its end.
const FACES_FROM: f32 = 2.0 / 3.0;

#[derive(Debug, Default, PartialEq)]
struct Detail {
    widths: [f32; 3],
    /// Three points each, with a tone.
    faces: Vec<(usize, [Pos2; 3])>,
    /// Each with its weight.
    lines: Vec<(usize, Vec<Pos2>)>,
    /// The lines' length together.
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

include!(concat!(env!("OUT_DIR"), "/cabinets.rs"));

/// The drawing for `game`: the player's in `dir`, else reModel's.
pub fn find(game: &Entry, dir: &Path) -> Option<Drawing> {
    theirs(game, dir).or_else(|| ours(game))
}

/// reModel's drawing of `game`'s cabinet: its own, else its parent set's.
fn ours(game: &Entry) -> Option<Drawing> {
    let mut sets = std::iter::once(game.id).chain(game.parent);
    let text = sets.find_map(|s| CABINETS.iter().find(|c| c.0 == s))?;
    parse(text.1)
}

/// The player's drawing for `game` in `dir`: its own, else its title's, else
/// its kind's.
fn theirs(game: &Entry, dir: &Path) -> Option<Drawing> {
    let title = romset::catalogue::title_of(game.id);
    [Some(game.id), game.parent, Some(title), kind_name(game.cabinet)].into_iter().flatten().find_map(|stem| {
        let path = dir.join(format!("{stem}.cab.json"));
        let size = std::fs::metadata(&path).ok()?.len();
        let text = (size <= MOST_BYTES).then(|| std::fs::read_to_string(&path).ok()).flatten();
        let drawing = text.as_deref().and_then(parse);
        if drawing.is_none() {
            eprintln!("cabinet drawing {}: not one reModel can draw", path.display());
        }
        drawing
    })
}

/// A list of numbers: what it is of, then points.
fn entry(v: &serde_json::Value, of: usize, points: &mut usize) -> Option<(usize, Vec<Pos2>)> {
    let numbers = v.as_array()?;
    let kind = numbers.first()?.as_u64().filter(|&k| (k as usize) < of)? as usize;
    let numbers = &numbers[1..];
    *points += numbers.len() / 2;
    if *points > MOST_POINTS || numbers.len() % 2 != 0 {
        return None;
    }
    let line = numbers
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| Some(pos2(p[0].as_f64()? as f32, p[1].as_f64()? as f32)))
        .collect::<Option<Vec<_>>>()?;
    Some((kind, line))
}

fn detail(v: &serde_json::Value, points: &mut usize) -> Option<Detail> {
    let mut out = Detail::default();
    for (width, w) in out.widths.iter_mut().zip(v.get("widths")?.as_array()?) {
        *width = (w.as_f64()? as f32).clamp(0.0, 20.0);
    }
    for face in v.get("faces")?.as_array()? {
        let (tone, at) = entry(face, TONES, points)?;
        if at.len() % 3 != 0 {
            return None;
        }
        out.faces.extend(at.as_chunks::<3>().0.iter().map(|t| (tone, [t[0], t[1], t[2]])));
    }
    for line in v.get("lines")?.as_array()? {
        let (weight, line) = entry(line, out.widths.len(), points)?;
        out.length += line.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
        out.lines.push((weight, line));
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
    /// Paint it inside `within`, `done` (0..1) of its drawing-in done, its
    /// faces in `tones` and its lines in `ink`.
    pub fn paint(&self, painter: &egui::Painter, within: Rect, done: f32, tones: &[Color32; TONES], ink: Color32) {
        let side = within.width().min(within.height());
        let detail = if side * painter.ctx().pixels_per_point() < SMALL_BELOW { &self.small } else { &self.full };
        let k = side / self.side;
        let origin = within.center() - egui::vec2(side, side) / 2.0;
        let at = |p: &Pos2| origin + p.to_vec2() * k;
        let done = done.clamp(0.0, 1.0);
        let fade = ((done - FACES_FROM) / (1.0 - FACES_FROM)).clamp(0.0, 1.0);
        if fade > 0.0 {
            let mut mesh = Mesh::default();
            for (tone, corners) in &detail.faces {
                let first = mesh.vertices.len() as u32;
                corners.iter().for_each(|p| mesh.colored_vertex(at(p), tones[*tone].gamma_multiply(fade)));
                mesh.add_triangle(first, first + 1, first + 2);
            }
            painter.add(Shape::mesh(mesh));
        }
        let mut left = if done < 1.0 { detail.length * done } else { f32::MAX };
        for (weight, line) in &detail.lines {
            if left <= 0.0 {
                break;
            }
            let (part, rest) = along(line, left);
            left = rest;
            let width = detail.widths[*weight] * k;
            if part.len() > 1 && width > 0.0 {
                // (Thinner than a pixel is drawn fainter, not thinner.)
                let stroke = Stroke::new(width.max(1.0), ink.gamma_multiply(width.clamp(0.45, 1.0)));
                painter.add(Shape::line(part.iter().map(&at).collect(), stroke));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_drawing_reads_and_is_a_games() {
        assert!(CABINETS.len() >= 31);
        for (set, text) in CABINETS {
            assert!(parse(text).is_some(), "{set}");
            assert!(romset::catalogue::find(set).is_some(), "{set}: no such game");
        }
    }

    const FILE: &str = r#"{"box": 240,
        "full": {"widths": [1.5, 0.85, 0.55], "faces": [[1,0,0,10,0,10,10]], "lines": [[0,0,0,10,0],[2,10,0,10,10]]},
        "small": {"widths": [2.3, 1.5, 0], "faces": [], "lines": [[0,0,0,10,0]]}}"#;

    #[test]
    fn faces_and_lines_are_read_and_anything_else_refused() {
        let d = parse(FILE).unwrap();
        assert_eq!((d.side, d.full.length, d.small.lines.len()), (240.0, 20.0, 1));
        assert_eq!(d.full.faces, [(1, [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0)])]);
        assert_eq!(d.full.lines[1].0, 2);
        for bad in ["", "{}", "[]", r#"{"box":0,"full":{},"small":{}}"#] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        // A point short, a tone and a weight there are none of.
        for (from, to) in
            [("[0,0,0,10,0],", "[0,0,0,10],"), ("[1,0,0,10,0,10,10]", "[4,0,0,10,0,10,10]"), ("[2,10", "[3,10")]
        {
            assert_eq!(parse(&FILE.replace(from, to)), None, "{to}");
        }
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
        std::fs::write(dir.join("wheel.cab.json"), FILE).unwrap();
        std::fs::write(dir.join("daytona.cab.json"), FILE.replace("240", "480")).unwrap();
        let game = |id| romset::catalogue::find(id).unwrap();
        assert_eq!(find(&game("daytona"), &dir).unwrap().side, 480.0);
        assert_eq!(find(&game("srallyc"), &dir).unwrap().side, 240.0);
        assert_eq!(find(&game("vf2"), &dir), ours(&game("vf2")), "no file of the player's: reModel's own");
        let undrawn = romset::catalogue::Entry { id: "undrawn", parent: None, ..game("vf2") };
        assert!(find(&undrawn, &dir).is_none(), "a game without one has none");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
