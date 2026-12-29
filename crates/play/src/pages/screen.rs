//! The picture's shape in the window and the bezel around it, on Picture and
//! in its Fine tuning.

use super::{Cx, Did, Out};
use crate::bezel_frame::{Fill, Lighting, Wide};
use crate::kit::spec::{Control, Entry, Row};
use crate::kit::Value;
use crate::menu::{bezel_dims, LIGHT_UNAVAILABLE};
use crate::settings::Aspect;

/// A frame's file as the row names it: the built-in ones without their code
/// names.
fn frame_name(file: &str) -> String {
    match file.strip_prefix(crate::bezel_frame::BUILT_IN) {
        None => file.to_string(),
        Some(name) => {
            let name = match name {
                "kind-driving" => "Driving cabinet",
                "kind-gun" => "Gun cabinet",
                "candy" => "Candy cabinet",
                "thunder" => "Thunder cabinet",
                name => name,
            };
            // (Three inks' own: "three inks driving".)
            let name = name.replacen("three", "Three", 1);
            format!("{name} (built-in)")
        }
    }
}

/// The bezel a game takes by itself, as its settings name it: the frame shown,
/// else the first it would take, else the one it has beside a 4:3 picture only
/// (`four3`: the picture is that). With no `game`, Auto is each game's own.
fn auto_bezel(shown: Option<&str>, file: Option<&str>, stand_in: Option<&str>, four3: bool, game: bool) -> String {
    let named = |f: &str| frame_name(&format!("{}{f}", crate::bezel_frame::BUILT_IN));
    match (shown.or(file), stand_in) {
        (Some(f), _) => format!("Auto: {}", frame_name(f)),
        (None, Some(f)) if four3 => format!("Auto: {}", named(f)),
        (None, Some(f)) => format!("Auto: {} at 4:3", named(f).trim_end_matches(" (built-in)")),
        (None, None) if game => "Auto: none".to_string(),
        (None, None) => "Auto".to_string(),
    }
}

/// The frame Auto would take from `files` (the player's own, then the built-in
/// ones) for a game of `kind`: Three inks has its own in place of the built-in.
fn would_take(files: &[String], kind: Option<romset::Kind>, look: crate::look::Look) -> Option<String> {
    let first = files.iter().find(|f| !crate::bezel_frame::pick_only(f));
    let own = first.is_some_and(|f| !f.starts_with(crate::bezel_frame::BUILT_IN));
    match kind.filter(|_| !own && look == crate::look::Look::ThreeInks) {
        Some(kind) => Some(crate::bezel_frame::ink_name(kind)),
        None => first.cloned(),
    }
}

/// The picture's shape and the bezel, with its light. A game's chapter has
/// no HUD position.
pub(super) fn main(cx: &Cx, out: &mut Out) {
    let mut rows = shape(cx, out, !cx.game());
    rows.extend(bezel(cx, out));
    out.group("Shape and bezel", rows);
}

/// Every row of both, for the dock.
pub(super) fn dock(cx: &Cx, out: &mut Out) {
    let mut rows = shape(cx, out, true);
    rows.extend(bezel(cx, out));
    out.group("Shape and bezel", rows);
    fine(cx, out);
}

/// Fullscreen, on Display.
pub(super) fn fullscreen(cx: &Cx, out: &mut Out) -> Entry {
    let help = &format!("Fills the screen. {} does the same at any time.", crate::FULLSCREEN_KEY);
    let mut full =
        out.switch(cx, ("fullscreen", "Full screen"), &[], cx.fullscreen, help, |t, v| *t.prefs.fullscreen = v);
    if let Entry::Row(row) = &mut full {
        *row = row.clone().every_game();
    }
    full
}

fn shape(cx: &Cx, out: &mut Out, hud: bool) -> Vec<Entry> {
    let (s, view) = (cx.s, cx.view);
    let shapes = [(Aspect::Four3, "4:3"), (Aspect::Wide169, "16:9"), (Aspect::Fit, "Fill the screen")];
    let shapes = shapes.iter().map(|(v, n)| (*v, n.to_string())).collect();
    // (Over a game a note under the row says what is drawn there.)
    let help = match view.playing {
        Some(_) => "The shape of the game's picture; the bezel widens to fit it.",
        None => {
            "The shape of the game's picture; the bezel widens to fit it. With a bezel, Fill the screen can still \
             mean a 4:3 picture: the bezel fills the rest."
        }
    };
    let mut row = out.pick(cx, ("wide", "Screen shape"), &["wide"], shapes, &s.aspect, help, |t, v| t.s.aspect = v);
    if let (Entry::Row(row), Some(note)) = (&mut row, view.shape.note) {
        row.scope_line = Some(note.text());
    }
    let mut rows = vec![row];
    let panels = cx.game() && view.game.is_some_and(|g| model2::panels::has(g.id));
    if panels {
        let id = ("side_panels", "Side panels");
        let help = "Carries the game's own metal border out to the sides of a wide screen. Off is a 4:3 picture, \
                    unless you choose another shape.";
        rows.push(out.switch(cx, id, &["side_panels"], s.side_panels, help, |t, v| t.s.side_panels = v));
    }
    let (id, help) = (("hud_edges", "HUD position"), "Where the score and speed go on a wide screen.");
    if !hud {
        return rows;
    }
    rows.push(if panels && s.side_panels {
        out.unavailable(cx, id, &["hud_edges"], "Inside the game's border", help)
    } else if s.aspect.wide() {
        let list = vec![(true, "At the edges".to_string()), (false, "Centred".to_string())];
        out.pick(cx, id, &["hud_edges"], list, &s.hud_edges, help, |t, v| t.s.hud_edges = v)
    } else {
        out.unavailable(cx, id, &["hud_edges"], "The picture is 4:3", help)
    });
    rows
}

fn bezel(cx: &Cx, out: &mut Out) -> Vec<Entry> {
    let (s, view) = (cx.s, cx.view);
    let dims = bezel_dims(s, view);
    // A file named by --bezel or a settings file shows as itself even when
    // the list does not have it.
    let mut files = view.bezel_files.to_vec();
    if !s.bezel_frame.is_empty() && !files.contains(&s.bezel_frame) {
        files.push(s.bezel_frame.clone());
    }
    // (With no game on screen, what the game would take.)
    let would = view.playing.is_none() || view.frame_loading || !s.bezel;
    let file = would
        .then(|| {
            let kind = view.game.filter(|g| !model2::panels::has(g.id)).map(|g| g.kind);
            would_take(view.bezel_files, kind, crate::look::chosen())
        })
        .flatten();
    let key = view.game.map(romset::scopes::GameKey::of);
    let stand_in = key.as_ref().and_then(crate::bezel_frame::stand_in);
    let four3 = s.aspect == Aspect::Four3;
    let auto = auto_bezel(view.frame_name, file.as_deref(), stand_in, four3, key.is_some());
    let names: Vec<String> = ["Off".to_string(), auto].into_iter().chain(files.iter().map(|f| frame_name(f))).collect();
    let at = match (s.bezel, files.iter().position(|f| *f == s.bezel_frame)) {
        (false, _) => 0,
        (true, Some(i)) => i + 2,
        (true, None) => 1,
    };
    let help = "Art around the picture. Auto takes the first found for the game; yours go in the bezels folder.";
    let row = Row::new("frame", "Bezel", Control::List { choices: names, at }).help(help);
    let mut rows = vec![out.row(cx, row, &["bezel", "bezel_frame"], move |t, did| {
        if let Did::Set(Value::Index(i)) = did {
            t.s.bezel = *i != 0;
            t.s.bezel_frame = i.checked_sub(2).and_then(|i| files.get(i)).cloned().unwrap_or_default();
        }
    })];
    // (No row for the light on a display that can't show it: nothing on this
    // screen would change that.)
    let (id, help) = (("lighting", "Bezel lighting"), "Lights the bezel from the picture.");
    match dims[0] {
        Some(why) if why != LIGHT_UNAVAILABLE => {
            rows.push(out.unavailable(cx, id, &["lighting"], why, help));
        }
        Some(_) => {}
        None => {
            let auto = format!("Auto: {}", view.light_hint.unwrap_or_default().label());
            let mut list = vec![(None, auto)];
            list.extend(Lighting::ALL.iter().map(|l| (Some(*l), l.label().to_string())));
            rows.push(out.pick(cx, id, &["lighting"], list, &s.lighting, help, |t, v| t.s.lighting = v));
        }
    }
    rows
}

/// The light round the bezel and how it fits a wide screen: Settings' Fine
/// tuning.
pub(super) fn fine(cx: &Cx, out: &mut Out) {
    let (s, view) = (cx.s, cx.view);
    let dims = bezel_dims(s, view);
    let mut rows = Vec::new();
    let glows = crate::surround::Glow::ALL.iter().map(|g| (*g, g.label().to_string())).collect();
    let help = "The picture carried outwards as light, behind any bezel.";
    rows.push(
        out.pick(cx, ("edge_glow", "Edge glow"), &["edge_glow"], glows, &s.edge_glow, help, |t, v| t.s.edge_glow = v),
    );
    let (id, help) =
        (("bezel_wide", "Bezel fit"), "For a wider picture: widen the bezel, keep its window, or draw a plain one.");
    rows.push(match dims[1] {
        Some(why) => out.unavailable(cx, id, &["bezel_wide"], why, help),
        None => {
            let list = Wide::ALL.iter().map(|w| (*w, w.label().to_string())).collect();
            let mut row = out.pick(cx, id, &["bezel_wide"], list, &s.bezel_wide, help, |t, v| t.s.bezel_wide = v);
            if let (Entry::Row(row), true) = (&mut row, s.bezel_wide == Wide::Follow && view.shape.no_spans) {
                row.scope_line = Some("This bezel is made for 4:3. A plain one gives a wider picture.".into());
            }
            row
        }
    });
    let (id, help) = (("bezel_fill", "Side fill"), "What fills the sides of a very wide display.");
    rows.push(match dims[2] {
        Some(why) => out.unavailable(cx, id, &["bezel_fill"], why, help),
        None => {
            let hint = view.fill_hint.unwrap_or(if s.edge_glow == crate::surround::Glow::On {
                Fill::Spill
            } else {
                Fill::Dark
            });
            let wings = view.has_wings || view.system.is_some();
            let mut list = vec![(None, format!("Auto: {}", hint.label()))];
            list.extend(
                Fill::ALL
                    .iter()
                    .filter(|f| **f != Fill::Wings || wings || s.bezel_fill == Some(**f))
                    .map(|f| (Some(*f), f.label().to_string())),
            );
            out.pick(cx, id, &["bezel_fill"], list, &s.bezel_fill, help, |t, v| t.s.bezel_fill = v)
        }
    });
    out.group("Bezel", rows);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::Look;
    use romset::Kind;

    #[test]
    fn auto_names_the_look_s_own_bezel_unless_the_player_has_one() {
        let name = |files: &[&str], look| {
            let files: Vec<String> = files.iter().map(|f| f.to_string()).collect();
            auto_bezel(None, would_take(&files, Some(Kind::Racing), look).as_deref(), Some("candy"), false, true)
        };
        let driving = format!("{}kind-driving", crate::bezel_frame::BUILT_IN);
        assert_eq!(name(&[&driving], Look::ThreeInks), "Auto: Three inks driving (built-in)");
        assert_eq!(name(&[], Look::ThreeInks), "Auto: Three inks driving (built-in)");
        assert_eq!(name(&["mine.png", &driving], Look::ThreeInks), "Auto: mine.png");
        assert_eq!(name(&[&driving], Look::default()), "Auto: Driving cabinet (built-in)");
        assert_eq!(name(&[], Look::default()), "Auto: Candy cabinet at 4:3");
        assert_eq!(auto_bezel(None, None, Some("candy"), true, true), "Auto: Candy cabinet (built-in)");
        assert_eq!(auto_bezel(None, None, None, true, true), "Auto: none");
        assert_eq!(auto_bezel(None, None, None, true, false), "Auto");
        // Those for any game are not what it takes at every shape.
        let candy = format!("{}candy", crate::bezel_frame::BUILT_IN);
        assert_eq!(name(&[&candy], Look::default()), "Auto: Candy cabinet at 4:3");
        assert_eq!(frame_name(&candy), "Candy cabinet (built-in)");
    }
}
