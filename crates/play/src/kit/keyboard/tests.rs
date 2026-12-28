use super::*;
use crate::kit::gallery;
use crate::kit::spec::{Entry, Row, Screen, SidePanel};
use crate::kit::{Kit, Layout};
use egui::Vec2;

/// Every character a key types, in both cases.
fn offered() -> Vec<char> {
    let plain = PAGES.iter().flat_map(|p| p.rows).flat_map(str::chars);
    plain.flat_map(|c| [c, capital(c)]).collect()
}

#[test]
fn every_row_has_ten_keys() {
    for p in PAGES {
        assert!(p.rows.iter().all(|r| r.chars().count() == COLS), "{}", p.name);
    }
}

#[test]
fn every_key_of_an_ordinary_keyboard_is_offered() {
    let have = offered();
    let missing: Vec<char> = ('!'..='~').filter(|c| !have.contains(c)).collect();
    assert_eq!(missing, Vec::<char>::new());
}

/// Offered only if a name keeps it, the settings file gives it back and every
/// face of the menus has a glyph for it.
#[test]
fn every_character_offered_is_kept_and_drawn() {
    let ctx = gallery::context(egui::vec2(1280.0, 720.0));
    let mut out = ctx.run_ui(Default::default(), |ui| {
        ui.ctx().fonts_mut(|f| {
            let faces =
                [egui::FontFamily::Proportional, crate::theme::semibold(), crate::theme::bold(), crate::theme::title()];
            for family in faces {
                let font = egui::FontId::new(18.0, family);
                for c in offered() {
                    assert!(f.has_glyph(&font, c), "{c:?} in {:?}", font.family);
                }
            }
        });
    });
    out.textures_delta.clear();
    for c in offered() {
        let name = format!("a{c}b");
        assert_eq!(linknet::sanitize_name(&name), name);
    }
    // The longest name of them fits the 120 bytes of a string on the wire.
    assert!(offered().iter().map(|c| c.len_utf8()).max() <= Some(120 / linknet::MAX_NAME));
}

#[test]
fn rows_and_columns_go_round_and_a_named_key_keeps_the_column() {
    let mut b = Board::new("name", "Your name", "", 16);
    b.step(-1, 0);
    assert_eq!(b.key(b.at), Pressed::Char('p'));
    b.step(1, 0);
    b.step(0, -1);
    b.step(0, -1);
    assert_eq!(b.key(b.at), Pressed::Named(Named::Capitals));
    b.step(-1, 0);
    assert_eq!(b.key(b.at), Pressed::Named(Named::Done));
    b.step(1, 0);
    b.step(0, 1);
    assert_eq!(b.at, (0, 0));
    // Under "w": down to Capitals and back.
    b.at = (3, 1);
    b.step(0, 1);
    b.step(0, -1);
    assert_eq!(b.at, (3, 1));
}

#[test]
fn a_name_stops_at_the_limit_and_takes_no_double_space() {
    let mut b = Board::new("name", "Your name", "Old", 4);
    b.put(' ');
    assert_eq!(b.text, "Old", "a space does not replace it");
    for c in "a  bcdef".chars() {
        b.put(c);
    }
    assert_eq!(b.text, "a bc");
}

/// The sheet over a side panel, at `size`.
fn drawn(size: Vec2, page: usize, source: Source) -> Kit {
    let row = Row::text("name", "Your name", "Sam").keyboard(16);
    let panel =
        SidePanel { heading: "Play together".into(), blocks: vec![vec![Entry::Row(row)]], ..Default::default() };
    let screen = Screen { layout: Layout::Side(panel), over: None };
    let ctx = gallery::context(size);
    let mut kit = Kit::default();
    let mut board = Board::new("name", "Your name", &"W".repeat(16), 16);
    (board.page, board.selected) = (page, false);
    for i in 0..gallery::FRAMES {
        if i == 1 {
            kit.st.board = Some(board.clone());
            kit.st.source = source;
        }
        let mut out = ctx.run_ui(gallery::input(size, i), |ui| {
            kit.show(ui.ctx(), &screen, &Default::default());
        });
        out.textures_delta.clear();
    }
    kit
}

#[test]
fn the_sheet_fits_and_reads_at_every_size() {
    for (w, h) in gallery::SIZES.into_iter().chain([(854, 480)]) {
        let size = egui::vec2(w as f32, h as f32);
        for page in 0..PAGES.len() {
            for source in [Source::Pad, Source::Keys] {
                let kit = drawn(size, page, source);
                let at = format!("{w}x{h}, page {page}, {source:?}");
                let window = Rect::from_min_size(egui::Pos2::ZERO, size);
                assert!(kit.log.texts.iter().all(|t| window.contains_rect(t.ink)), "{at}: off the window");
                let cut: Vec<_> = kit.log.texts.iter().filter(|t| t.elided).map(|t| &t.text).collect();
                assert!(cut.is_empty(), "{at}: {cut:?}");
                for t in kit.log.texts.iter() {
                    assert!(t.within.expand(1.0).contains_rect(t.ink), "{at}: {:?} leaves its box", t.text);
                }
                // The name, the last key and both ways out are there.
                for text in [&"W".repeat(16), "Done", "Back", "16 of 16"] {
                    assert!(kit.painted(text), "{at}: {text}");
                }
                let done = kit.text_at("Done").expect("the key");
                let foot = size.y - grid::HINT_H * crate::theme::scale_for(size.y);
                assert!(done.bottom() < foot, "{at}: the keys under the hint bar");
            }
        }
    }
}
