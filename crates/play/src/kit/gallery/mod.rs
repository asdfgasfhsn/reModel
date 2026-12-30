//! The gallery: every layout, row and part in every state, on made-up
//! sample data, drawn to PNGs with no window and no ROM
//! (`make kit-gallery`). The same scenes are what the grid and text tests
//! lay out.

mod sample;
mod shot;

pub use sample::scenes;

use super::spec::Screen;
use super::{Kit, Source, Toast};
use crate::theme;
use egui::{Context, Id, Pos2, Rect, Vec2};

/// The sizes every scene is drawn at.
pub const SIZES: [(u32, u32); 6] = [(1024, 768), (1280, 720), (1280, 800), (1920, 1080), (2560, 1080), (3440, 1440)];

/// The picture handle the sample screens use for the game's picture.
pub const PICTURE: u64 = 1;

/// One screen in one state.
pub struct Scene {
    pub name: String,
    pub screen: Screen,
    /// The item focused; None: the first.
    pub focus: Option<Id>,
    pub source: Source,
    /// A row armed to confirm.
    pub armed: Option<String>,
    /// A Text row being typed into.
    pub typing: Option<(String, String)>,
    /// A List or Binding row with its overlay open.
    pub open: Option<(String, bool)>,
    pub toasts: Vec<Toast>,
    /// The on-screen keyboard, up.
    pub board: Option<super::keyboard::Board>,
    /// Drawn with this pad's caps (None: whatever is in use).
    pub pad: Option<crate::controls::PadStyle>,
    /// The page's device figure.
    pub figure: Option<crate::figure::Figure>,
    /// A view of the launcher, made with the sample picture, in place of
    /// `screen`.
    pub front: Option<fn(egui::TextureId) -> super::front::Front>,
    /// Pictures of its own, by handle, each this many wide to one high.
    pub art: Vec<(u64, std::sync::Arc<egui::ColorImage>, f32)>,
}

/// A context set up as the player's, for a window of `size`.
pub fn context(size: Vec2) -> Context {
    let ctx = Context::default();
    theme::install(&ctx);
    theme::sync(&ctx, size.y);
    ctx.all_styles_mut(|st| st.scroll_animation = egui::style::ScrollAnimation::none());
    ctx
}

/// A kit set to `scene`'s state.
pub fn kit(scene: &Scene) -> Kit {
    let mut kit = Kit::default();
    kit.st.source = scene.source;
    if let Some(f) = scene.figure.clone() {
        kit.set_figure(Some(Box::new(move |p, r, s| f.draw(p, r, s, None))));
    }
    if let Some(on) = scene.focus {
        kit.st.remember.insert(super::key(&scene.screen.layout), on);
    }
    kit
}

/// The frames a scene takes to settle: layout, focus, scrolling.
pub const FRAMES: usize = 6;

/// The input of frame `i` at `size`.
pub fn input(size: Vec2, i: usize) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        time: Some(1.0 + i as f64 * 0.1),
        ..Default::default()
    }
}

/// Run one frame of `scene`; `under` draws what is behind the kit.
pub fn frame(
    ctx: &Context,
    kit: &mut Kit,
    scene: &Scene,
    size: Vec2,
    i: usize,
    under: impl Fn(&mut egui::Ui),
) -> egui::FullOutput {
    let before = crate::controls::pad_in_use();
    if let Some(style) = scene.pad {
        crate::controls::set_pad_in_use(style);
    }
    let out = ctx.run_ui(input(size, i), |ui| {
        // What a scene holds that the kit would forget on a new screen.
        if i == 1 {
            let now = ui.input(|i| i.time);
            kit.st.armed = scene.armed.clone().map(|id| (id, now));
            kit.st.typing = scene.typing.clone();
            kit.st.board = scene.board.clone();
            kit.st.open = scene.open.clone().map(|(row, options)| super::Open { row, options });
            for t in &scene.toasts {
                kit.toast(ui.ctx(), t.clone());
            }
        }
        under(ui);
        // An overlay comes up over a page that already has its focus.
        if let Some(front) = scene.front {
            let picture = kit.st.pictures.get(&PICTURE).map_or_else(Default::default, |p| p.0);
            kit.front(ui.ctx(), &front(picture), scene.source == Source::Pad);
        } else if i < 2 && scene.screen.over.is_some() {
            let page = Screen { layout: scene.screen.layout.clone(), over: None };
            kit.show(ui.ctx(), &page, &Default::default());
        } else {
            kit.show(ui.ctx(), &scene.screen, &Default::default());
        }
    });
    if scene.pad.is_some() {
        crate::controls::set_pad_in_use(before);
    }
    out
}
