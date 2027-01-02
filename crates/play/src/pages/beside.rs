//! A game's settings opened from its page: a page of its own under that
//! page's header, the rows at the left and at the right what the chapter is
//! about.

use std::sync::Arc;

use egui::TextureId;

use super::{title, Section};
use crate::drawing::Drawing;
use crate::kit::spec::{FromGame, Page};
use crate::kit::stand::{drawing_figure, poster_figure, screen_figure, seats_figure, Shot, ShotState};
use crate::kit::{poster, DrawFigure};
use crate::menu::View;

/// What the launcher knows of the page the settings were opened from.
#[derive(Clone)]
pub struct Opened {
    /// The place that page goes back to: "Games", "Together".
    pub home: &'static str,
    /// The logo and its width over its height.
    pub logo: Option<(TextureId, f32)>,
    /// The window's width over its height.
    pub window: f32,
    /// Each of the cabinet's seats, and who holds it ("" for nobody).
    pub seats: Vec<String>,
    /// The game's cabinet, drawn.
    pub drawing: Option<Arc<Drawing>>,
    /// The window in small, while the picture and sound are up.
    pub screen: Option<Shot>,
}

/// The settings shown are one game's, opened from its page (not over it
/// running): either board's set (`View::entry`), as both have the same page.
pub(super) fn applies(view: &View) -> bool {
    view.system.is_none() && view.playing.is_none() && !view.running && view.entry().is_some()
}

/// Make `page` that page; returns what draws the box at the right (Controls
/// keeps its own figure).
pub(super) fn dress(
    section: Section,
    page: &mut Page,
    view: &View,
    opened: &Opened,
    art: Option<poster::Tile>,
    note: String,
) -> Option<DrawFigure> {
    let game = view.entry()?;
    // (The box shows the picture, and the rows' own titles stand.)
    page.sheet = None;
    // (The crosshairs go on the box.)
    let sights = page.preview.take().and_then(|p| p.sights);
    page.heading = "Game settings".into();
    page.who = "Only this game".into();
    for group in &mut page.groups {
        match group.title.as_deref() {
            Some("Style") => group.title = Some("Look".into()),
            Some("Volume") => group.title = Some("Sound".into()),
            _ => {}
        }
    }
    let name = title(view).unwrap_or(game.title).to_string();
    let (figure, caption): (Option<DrawFigure>, String) = match section {
        Section::Controls => (None, String::new()),
        Section::Cabinet => {
            let cabinet = match game.cabinet {
                romset::Cabinet::Special => String::new(),
                c => format!("{} cabinet. ", c.name()),
            };
            let figure = match opened.drawing.clone() {
                Some(drawing) => drawing_figure(drawing),
                None => poster_figure(art, name.clone()),
            };
            (Some(figure), format!("{cabinet}{note}"))
        }
        Section::Players => (Some(seats_figure(opened.seats.clone())), "Who plays from where.".into()),
        Section::Cheats => (Some(poster_figure(art, name.clone())), super::esc::CHEATS_LEAD.into()),
        Section::Picture => match opened.screen {
            Some(shot) => {
                let caption = match shot.state {
                    ShotState::Running => format!("{name}, running now. This is your screen, small. {note}"),
                    ShotState::Loading => format!("Starting {name}. {note}"),
                    ShotState::NoPreview => {
                        "No preview can be made. Changes are kept and show when the game runs.".into()
                    }
                };
                (Some(screen_figure(shot)), caption)
            }
            None => (Some(poster_figure(art, name.clone())), note),
        },
        _ => (Some(poster_figure(art, name.clone())), note),
    };
    page.from_game = Some(Box::new(FromGame {
        logo: opened.logo,
        home: opened.home,
        game: name,
        window: opened.window,
        stage: figure.is_some(),
        screen: section == Section::Picture,
        sights,
        caption,
    }));
    figure
}
