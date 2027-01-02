//! Picture: the style, the light of the whole picture, and Fine tuning (a row
//! for each rendering setting, the texture pack and the comic look).

use super::{Cx, Did, Keys, Out};
use crate::hints::{style_line, with_current, BLOOM, BLOOM_HELP};
use crate::kit::spec::Preview;
use crate::kit::spec::{Control, Entry, List, ListItem, Row, Slider, Tab};
use crate::kit::Value;
use crate::menu::{self, custom_relief, render_choices, render_help, render_label, CREASES, RELIEF};
use crate::settings::{filter_key, filter_row_keys, FilterTuning, Preset, PICTURE_KEYS, TUNED_FILTERS};

/// The row that opens Fine tuning.
pub(super) const FINE: &str = "fine";

/// The height the render resolutions are listed for with no game on screen.
pub(super) const HEIGHT: u32 = 1080;

pub(super) fn build(cx: &Cx, out: &mut Out) {
    if cx.live {
        let caption = match cx.of {
            None => "The game as it is now".to_string(),
            Some(game) if cx.drawn => format!("{game}, with these settings"),
            Some(game) => format!("Starting {game}"),
        };
        // The style's row: beside the arcade original, large enough to see.
        let original = Preset::Original.label().to_string();
        let close = (cx.close && cx.drawn).then(|| match cx.s.preset {
            Preset::Original => [original, String::new()],
            p => [original, p.label().into()],
        });
        // (Game settings over the game has the game itself beside it.)
        let foot = !cx.game();
        let sights = super::sight::sample(cx.s, cx.view).filter(|_| cx.fine == Some(super::sight::PAGE));
        out.page.preview = Some(Preview { picture: Some(super::LIVE), caption, close, foot, sights });
    }
    // (A game's chapter has no link to Fine tuning; the dock takes its rows.)
    match cx.fine {
        None => top(cx, out),
        Some(super::sight::PAGE) => {
            out.page.sub_page = Some("Crosshair".into());
            let rows = super::sight::rows(cx, out);
            out.group("", rows);
            // (With no picture here they are shown on greys, or on the box
            // beside a game's settings.)
            let sights = super::sight::sample(cx.s, cx.view);
            if out.page.preview.is_none() && sights.is_some() {
                out.page.preview = Some(Preview { sights, ..Preview::default() });
            }
        }
        Some(tab) => {
            out.page.sub_page = Some("Fine tuning".into());
            // The comic look's values are a running game's.
            let values = cx.view.playing.is_some() || cx.view.look.is_some();
            let names: &[&str] = if values {
                &["Rendering", "Screen", "Materials", "Comic lines", "Comic shading"]
            } else {
                &["Rendering", "Screen", "Materials", "Comic look"]
            };
            // The Model 3 renderer has no texture pack, all that Materials sets: its tab
            // is left out.
            let model3 = cx.view.offers.model3;
            let names: Vec<&str> = names.iter().copied().filter(|n| !model3 || *n != "Materials").collect();
            out.page.sub_tabs = names.iter().map(|n| Tab::new(n)).collect();
            out.page.sub_tab = tab.min(names.len() - 1);
            let tab = if model3 && tab >= 2 { tab + 1 } else { tab };
            match tab {
                0 => rendering(cx, out),
                1 => {
                    filter_controls(cx, out);
                    super::screen::fine(cx, out);
                }
                2 => materials(cx, out),
                3 => comic_lines(cx, out),
                _ => comic_shading(cx, out),
            }
        }
    }
}

/// The row of the screen filter.
pub(super) const FILTER: &str = "shader";
const FILTER_NAME: &str = "Screen filter";
const FILTER_HELP: &str = "How the screen shows the finished picture: a tube's lines and mask, or the game's own \
                           pixels. It works with any picture style.";

/// A light-gun game: a curve would take the picture from under the aim.
pub(super) fn gun(view: &crate::menu::View) -> bool {
    view.system.is_none() && view.entry().is_some_and(|e| e.controls().has_guns())
}

/// The filter's name, said to be off where it was too slow, and its help.
fn filter_words(cx: &Cx, f: gpu::Filter) -> (String, String) {
    match cx.slow.iter().find(|s| s.filter == f) {
        Some(s) => (
            format!("{}: off", f.label()),
            format!(
                "It took {:.1} ms a frame and frames were late; a filter has {:.1} ms on this screen. It is off \
                 until you choose it again.",
                s.ms, s.limit
            ),
        ),
        None => (f.label().to_string(), FILTER_HELP.to_string()),
    }
}

/// The list the Screen filter row opens.
pub(super) fn filter_list(now: gpu::Filter, view: &crate::menu::View) -> List {
    let items = gpu::Filter::ALL.map(|f| {
        let note = match f {
            gpu::Filter::Off => "",
            gpu::Filter::ArcadeCrt if gun(view) => "Slot mask, flat",
            gpu::Filter::ArcadeCrt => "Slot mask, curved",
            gpu::Filter::StudioCrt => "Fine stripes, flat",
            gpu::Filter::Lines => "No mask, flat",
            gpu::Filter::Pixels => "496 × 384 blocks",
        };
        ListItem::choice(f.label(), note, f == now)
    });
    List { title: FILTER_NAME.into(), items: items.into(), ..List::default() }
}

/// The live dock's Filter tab: the filter, and a CRT's controls.
pub(super) fn filter_cells(cx: &Cx, out: &mut Out) {
    let s = cx.s;
    let at = gpu::Filter::ALL.iter().position(|f| *f == s.shader).unwrap_or(0);
    let choices = gpu::Filter::ALL.iter().map(|f| filter_words(cx, *f).0).collect();
    let row = Row::new(FILTER, FILTER_NAME, Control::Stepper { choices, at }).help(FILTER_HELP);
    let mut rows = vec![out.row(cx, row, filter_row_keys(s.shader), |t, did| {
        if let Did::Set(Value::Index(i)) = did {
            if let Some(f) = gpu::Filter::ALL.get(*i) {
                t.choose_filter(*f);
            }
        }
    })];
    rows.extend(controls(cx, out));
    out.group("Filter", rows);
}

/// Fine tuning's part of the filter: a CRT's controls.
fn filter_controls(cx: &Cx, out: &mut Out) {
    let rows = controls(cx, out);
    out.group("Filter", rows);
}

/// The controls of the filter in use; none for one that has none.
fn controls(cx: &Cx, out: &mut Out) -> Vec<Entry> {
    let s = cx.s;
    let mut rows = Vec::new();
    let Some(n) = TUNED_FILTERS.iter().position(|t| t.0 == s.shader) else {
        return rows;
    };
    let now = s.screen_filter();
    let own = gpu::ScreenFilter::of(s.shader);
    let keys = |c| filter_key(s.shader, c).expect("a filter with controls");
    // A value set back to the filter's own is not kept as a change.
    let tune = move |t: &mut super::Target, set: &dyn Fn(&mut FilterTuning)| set(&mut t.s.shader_tuning[n]);
    let percent = |value: u8, stop: Option<&str>| Slider {
        min: 0.0,
        max: 100.0,
        step: 5.0,
        value: value as f32,
        unit: "%".into(),
        named_stop: stop.map(String::from),
        ..Slider::default()
    };
    let changed = |v: f32, own: u8| Some(v.round() as u8).filter(|v| *v != own);
    rows.push(out.slider(
        cx,
        ("scanlines", "Scanlines"),
        keys(0),
        percent(now.scanlines, None),
        "How dark the gap between two of the game's lines is.",
        move |t, v| tune(t, &|f| f[0] = changed(v, own.scanlines)),
    ));
    let masks: Vec<(gpu::Mask, String)> = gpu::Mask::ALL.map(|m| (m, m.label().to_string())).into();
    rows.push(out.pick(
        cx,
        ("mask", "Mask"),
        keys(1),
        masks,
        &now.mask,
        "The tube's pattern of red, green and blue.",
        move |t, m| tune(t, &|f| f[1] = Some(m).filter(|m| *m != own.mask).map(|m| m as u8)),
    ));
    let (id, help) = (("curve", "Curve"), "How far the picture bulges, and its corners round.");
    rows.push(if gun(cx.view) {
        out.unavailable(cx, id, keys(2), "Light-gun games are flat", help)
    } else {
        let slider = percent(now.curve, Some("Flat"));
        out.slider(cx, id, keys(2), slider, help, move |t, v| tune(t, &|f| f[2] = changed(v, own.curve)))
    });
    rows.push(out.slider(
        cx,
        ("screen_glow", "CRT glow"),
        keys(3),
        percent(now.glow, Some("Off")),
        "Light spread in the glass.",
        move |t, v| tune(t, &|f| f[3] = changed(v, own.glow)),
    ));
    rows
}

/// The settings a style card sets: what dropping the game's own style
/// removes. (Not the light or the frame: those are rows of their own; nor
/// smooth motion and run-ahead, which a style sets but the player may have
/// set by hand on Speed.)
pub(super) fn style_keys() -> Keys {
    static KEYS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    KEYS.get_or_init(|| ["preset"].into_iter().chain(PICTURE_KEYS).collect())
}

/// The first sentence, for a table's help that runs long.
fn first_sentence(help: &str) -> String {
    help.split_once(". ").map_or_else(|| help.to_string(), |(a, _)| format!("{a}."))
}

fn top(cx: &Cx, out: &mut Out) {
    let (s, game) = (cx.s, cx.view.game);
    let at = Preset::ALL.iter().position(|p| *p == s.preset).unwrap_or(0);
    let line = if cx.view.offers.model3 { model3_style_line(s.preset, game) } else { style_line(s.preset, game) };
    // (Custom is what Fine tuning makes, so it is there once it has.)
    let custom = s.preset == Preset::Custom || cx.mixed;
    let styles = Preset::ALL.iter().filter(|p| **p != Preset::Custom || custom);
    let choices = styles.map(|p| p.label().to_string()).collect();
    let mut row = Row::new("preset", "Picture style", Control::Stepper { choices, at }).help(&line);
    if cx.view.inherit.is_some() {
        row.scope_line = Some(format!("Other games use {}.", cx.view.keeps.all_games.label()));
    }
    let chosen = out.row(cx, row, style_keys(), |t, did| {
        if let Did::Set(Value::Index(i)) = did {
            if let Some(p) = Preset::ALL.get(*i) {
                t.picture.choose_style(t.s, *p, t.game, t.owner);
            }
        }
    });
    let (value, mut help) = filter_words(cx, s.shader);
    // (Beside its settings the game is shown small.)
    if super::beside::applies(cx.view) {
        help.push_str(" A filter can't be judged in the small picture: see it in the game.");
    }
    let row = Row::link(FILTER, FILTER_NAME, &value).help(&help);
    let filter = out.row(cx, row, filter_row_keys(s.shader), |t, did| match did {
        Did::Activate => t.filters = true,
        Did::Set(_) => {}
    });
    // Over a game, the dock is the first thing here.
    let over = cx.view.playing.is_some() && cx.view.picture.is_some();
    // (The dock is the game's, from the pause menu; Fine tuning is Settings'.)
    let mut above = Vec::new();
    if over && cx.game() {
        let row = Row::link(super::tune::OVER, "Tune the picture", "")
            .help("Picture style, screen filter, light, shape, bezel and rendering, set on the game's own picture.");
        let dock = out.row(cx, row, &[], |t, did| {
            if matches!(did, Did::Activate) {
                // (No cell named: the one last left, the first the first time.)
                t.tune = Some((0, String::new(), super::tune::OVER.into()));
            }
        });
        above.push(dock);
    }
    let mut style = above;
    style.extend([chosen, filter]);
    if cx.game() {
        style.push(pack_row(cx, out));
    }
    out.group("Style", style);
    if over && !cx.game() {
        let fine = fine_link(cx, out);
        out.group("", vec![fine]);
    }
    let light = |value: f32, min: f32, max: f32, step: f32, decimals: usize| Slider {
        min,
        max,
        step,
        value,
        decimals,
        ..Slider::default()
    };
    let mut rows = vec![out.slider(
        cx,
        ("brightness", "Brightness"),
        &["brightness"],
        light(s.brightness as f32, -5.0, 5.0, 1.0, 0),
        "Scales the light of the whole picture, over any style. Each step is 6%.",
        |t, v| t.s.brightness = v.round() as i8,
    )];
    rows.push(out.slider(
        cx,
        ("gamma", "Gamma"),
        &["gamma"],
        light(s.gamma as f32 / 100.0, 0.8, 1.4, 0.05, 2),
        "Above 1.00 darkens the mid-tones, below lightens them. Black and white stay put.",
        |t, v| t.s.gamma = (v * 100.0).round() as u8,
    ));
    let levels = [(0u8, "As the game"), (32, "Deeper"), (64, "Deepest")];
    let mut levels: Vec<(u8, String)> = levels.iter().map(|(v, n)| (*v, n.to_string())).collect();
    if !levels.iter().any(|l| l.0 == s.black_level) {
        levels.push((s.black_level, s.black_level.to_string()));
    }
    rows.push(out.pick(
        cx,
        ("black_level", "Black level"),
        &["black_level"],
        levels,
        &s.black_level,
        "For a screen that shows black as grey. With As the game, nothing is changed. Deeper turns the darkest \
         shades black, Deepest more of them.",
        |t, v| t.s.black_level = v,
    ));
    // In a game's sheet with its picture at hand, the three are one row that
    // opens the dock over it.
    if over && cx.game() && !cx.docked {
        rows = vec![light_link(cx, out)];
    }
    if super::sight::applies(cx.view) {
        rows.push(super::sight::row(cx, out));
    }
    if cx.game() && game.is_some_and(|g| romset::games::trigger_flash::trigger_flash(g.id).is_some()) {
        let id = ("trigger_flash", "Trigger flash");
        let help = "The white frame the game shows on each shot, which a real light gun's sensor needs. Off shows the \
                    scene instead: aiming and reloading are the same.";
        rows.push(out.switch(cx, id, &["trigger_flash"], s.trigger_flash, help, |t, v| t.s.trigger_flash = v));
    }
    if cx.game() && gun(cx.view) {
        border(cx, out, &mut rows);
    }
    out.group("Light", rows);
    super::screen::main(cx, out);
    if cx.game() {
        super::sound::build(cx, out);
    } else if !over {
        let fine = fine_link(cx, out);
        out.group("", vec![fine]);
    }
}

/// The rows of the border a camera light gun finds the screen by.
fn border(cx: &Cx, out: &mut Out, rows: &mut Vec<Entry>) {
    let help = "A white border round the picture with black outside it, for a camera light gun such as a \
                Sinden. The picture is made smaller to fit, without its bezel.";
    rows.push(
        out.switch(cx, ("gun_border", "Gun border"), &["gun_border"], cx.s.gun_border, help, |t, v| t.s.gun_border = v),
    );
    if !cx.s.gun_border {
        return;
    }
    let percent = |value: u8, range: std::ops::RangeInclusive<u8>, step: f32| Slider {
        min: f32::from(*range.start()),
        max: f32::from(*range.end()),
        step,
        value: f32::from(value),
        unit: "%".into(),
        ..Slider::default()
    };
    rows.push(out.slider(
        cx,
        ("gun_border_width", "Border width"),
        &["gun_border_width"],
        percent(cx.s.gun_border_width, crate::gunborder::WIDTHS, 1.0),
        "How wide the white is, as a share of the screen's height.",
        |t, v| t.s.gun_border_width = v.round() as u8,
    ));
    rows.push(out.slider(
        cx,
        ("gun_border_light", "Border brightness"),
        &["gun_border_light"],
        percent(cx.s.gun_border_light, crate::gunborder::LIGHTS, 5.0),
        "100% is full white. Lower it if the gun's camera sees glare.",
        |t, v| t.s.gun_border_light = v.round() as u8,
    ));
}

/// A game's light: what it is, and the way to set it on the picture.
fn light_link(cx: &Cx, out: &mut Out) -> Entry {
    let s = cx.s;
    let mut value = format!("Brightness {} · Gamma {:.2}", s.brightness, f32::from(s.gamma) / 100.0);
    if s.black_level != 0 {
        value += &format!(" · Black {}", s.black_level);
    }
    let row = Row::link("light", "Light", &value)
        .help("Brightness, gamma and black level for this game, set on the game itself: the tuning dock opens.");
    out.row(cx, row, &["brightness", "gamma", "black_level"], |t, did| {
        if matches!(did, Did::Activate) {
            let tab = super::tune::tab_of("brightness").unwrap_or(0);
            t.tune = Some((tab, "brightness".into(), "light".into()));
        }
    })
}

/// The row that opens Fine tuning.
fn fine_link(cx: &Cx, out: &mut Out) -> Entry {
    // (A Model 3 set's has no texture pack: no Materials tab.)
    let help = if cx.view.offers.model3 {
        "Rendering, the screen and the comic look, one by one."
    } else {
        "Rendering, the texture pack and the comic look, one by one."
    };
    let row = Row::link(FINE, "Fine tuning", "").help(help);
    out.row(cx, row, &[], |t, did| t.fine |= matches!(did, Did::Activate))
}

/// What a style is on a Model 3 board, whose picture has edge smoothing,
/// glow and the CRT and Comic looks of the Model 2 renderer's styles
/// (`gpu::m3::Styles`): Smooth modern's other rows are the Model 2
/// renderer's.
pub(crate) fn model3_style_line(p: Preset, game: Option<&romset::Game>) -> String {
    match p {
        Preset::Enhanced => {
            "Sharp, as this board has it: it lights its polygons smoothly itself, and in-between frames are for \
             Model 2 games."
                .into()
        }
        Preset::Sharp => "Clean edges: the same picture, crisper.".into(),
        _ => style_line(p, game),
    }
}

/// The edge smoothing row's help on a Model 3 board.
const MODEL3_AA_HELP: &str = "Softens jagged edges: the picture is drawn 4 or 9 times the pixels and each pixel is \
                              their mean.";

/// The edge smoothing row's note on a Model 3 board where the system's
/// style has it (`Offers::aa_aside`).
const MODEL3_AA_ASIDE: &str = "Off unless chosen for this game: the system's style has it, but here it is 4 or 9 \
                               times the pixels.";

/// The most times the board's resolution a Model 3 set's Render
/// resolution row offers.
pub const RESOLUTION_MOST: u8 = 4;

/// A Model 3 set's Render resolution: the window's, or the board's a whole
/// number of times (it draws at no share of the window).
fn model3_render(cx: &Cx, out: &mut Out) -> Entry {
    use gpu::RenderRes::{Board, Screen};
    let s = cx.s;
    let label = |r: gpu::RenderRes| match r {
        Board(k) => format!("Board ×{k}"),
        _ => "The window's".to_string(),
    };
    let mut list: Vec<(gpu::RenderRes, String)> =
        std::iter::once(Screen).chain((1..=RESOLUTION_MOST).map(Board)).map(|r| (r, label(r))).collect();
    if !list.iter().any(|o| o.0 == s.render) {
        list.push((s.render, label(s.render)));
    }
    let help = "The pixels the picture is drawn with: the window's, or the board's own a whole number of times.";
    out.pick(cx, ("render", "Render resolution"), &["render"], list, &s.render, help, |t, v| t.s.render = v)
}

/// Fine tuning's Rendering on a Model 3 board: what its renderer has (its
/// screen filter is Style's row, as a Model 2 game's).
fn model3_rendering(cx: &Cx, out: &mut Out) {
    let s = cx.s;
    let mut rows = vec![model3_render(cx, out)];
    let list = vec![(0, "Off".to_string()), (4, "4×".to_string()), (8, "8×".to_string())];
    let mut aa = out.pick(cx, ("aa", "Edge smoothing"), &["aa"], list, &s.aa, MODEL3_AA_HELP, |t, v| t.s.aa = v);
    if let (Entry::Row(row), true) = (&mut aa, cx.view.offers.aa_aside) {
        row.scope_line = Some(MODEL3_AA_ASIDE.into());
    }
    rows.push(aa);
    let list = with_current(&BLOOM, s.bloom);
    rows.push(out.pick(cx, ("bloom", "Bloom"), &["bloom"], list, &s.bloom, BLOOM_HELP, |t, v| t.s.bloom = v));
    out.group("Rendering", rows);
}

fn rendering(cx: &Cx, out: &mut Out) {
    if cx.view.offers.model3 {
        return model3_rendering(cx, out);
    }
    let (s, view) = (cx.s, cx.view);
    let temporal = s.temporal_on() && view.temporal_supported;
    let screen = view.picture.map(|p| (p[2].round().max(1.0) as u32, p[3].round().max(1.0) as u32));
    let height = screen.map_or(HEIGHT, |p| p.1);
    let mut list: Vec<(gpu::RenderRes, String)> =
        render_choices(height, temporal).into_iter().map(|r| (r, render_label(r))).collect();
    if !list.iter().any(|o| o.0 == s.render) {
        list.push((s.render, render_label(s.render)));
    }
    let at = list.iter().position(|o| o.0 == s.render).unwrap_or(0);
    let names = list.iter().map(|o| o.1.clone()).collect();
    let help = first_sentence(&render_help(s.render, screen, temporal).0);
    let row = Row::new("render", "Render resolution", Control::List { choices: names, at }).help(&help);
    let mut rows = vec![out.row(cx, row, &["render"], move |t, did| {
        if let Did::Set(Value::Index(i)) = did {
            if let Some(o) = list.get(*i) {
                t.s.render = o.0;
            }
        }
    })];
    let (id, help) = (("aa", "Edge smoothing"), "Softens jagged edges on polygons. Costs GPU memory.");
    rows.push(if temporal {
        out.unavailable(cx, id, &["aa"], "Shimmer reduction is on", help)
    } else {
        let list = vec![(0, "Off".to_string()), (4, "4×".to_string()), (8, "8×".to_string())];
        out.pick(cx, id, &["aa"], list, &s.aa, help, |t, v| t.s.aa = v)
    });
    if view.temporal_supported {
        let (id, help) = (
            ("temporal", "Shimmer reduction"),
            "Blends frames to stop fine detail shimmering, in place of edge smoothing. A little soft.",
        );
        rows.push(if s.geo_chip {
            out.unavailable(cx, id, &["temporal"], "Needs the Native geometrizer", help)
        } else {
            out.switch(cx, id, &["temporal"], s.temporal, help, move |t, on| {
                t.s.temporal = on;
                // Shimmer reduction draws no smaller than half.
                if on && t.s.render.size(height * 16 / 9, height).1 * 2 < height {
                    t.s.render = gpu::RenderRes::Percent(50);
                }
            })
        });
    }
    let strengths = |list: &[(u8, &str)], now: u8| with_current(list, now);
    if view.temporal_supported {
        let list = strengths(&BLOOM, s.bloom);
        rows.push(out.pick(cx, ("bloom", "Bloom"), &["bloom"], list, &s.bloom, BLOOM_HELP, |t, v| t.s.bloom = v));
    }
    out.group("Rendering", rows);

    let list = [(gpu::Shading::Flat, "Flat"), (gpu::Shading::Vertex, "Blended"), (gpu::Shading::Pixel, "Per pixel")];
    let list = list.iter().map(|(v, n)| (*v, n.to_string())).collect();
    let help = "Flat is the board's own. Blended smooths light across polygons; per pixel does each dot.";
    let mut light = out.pick(cx, ("shading", "Shading"), &["shading"], list, &s.shading, help, |t, v| t.s.shading = v);
    let note = menu::lighting_note(s);
    if let (Entry::Row(row), false) = (&mut light, note.is_empty()) {
        row.scope_line = Some(note.into());
    }
    let mut shaded = vec![light];

    let help = "Polygons that cross sort right. Off draws them in the game's order.";
    let mut rows = vec![out.switch(cx, ("depth", "Depth buffer"), &["depth"], s.depth, help, |t, v| t.s.depth = v)];
    let (id, help) = (
        ("stipple", "See-through polygons"),
        "The checkerboard shadows and glass: an even blend, or the original pattern.",
    );
    let on_dock = cx.view.playing.is_some() && cx.view.picture.is_some();
    rows.push(if temporal {
        let list = vec![(false, "Even blend".to_string()), (true, "Checkerboard".to_string())];
        out.pick(cx, id, &["stipple"], list, &s.stipple_keep, help, |t, v| t.s.stipple_keep = v)
    } else if on_dock && view.temporal_supported && !s.geo_chip {
        waiting(cx, out, id, "Needs Shimmer reduction", help, ("smoothing", "Edge smoothing"))
    } else {
        out.unavailable(cx, id, &["stipple"], "Needs Shimmer reduction", help)
    });
    let (id, help) = (("crease", "Crease angle"), "Faces meeting more sharply than this keep a hard edge.");
    let flat = s.shading == gpu::Shading::Flat;
    let shading = ("shading", "Shading");
    shaded.push(if flat && on_dock {
        waiting(cx, out, id, "Shading is Flat", help, shading)
    } else if flat {
        out.unavailable(cx, id, &["crease"], "Shading is Flat", help)
    } else {
        let game = view.game.map_or(romset::Shading::DEFAULT.crease, |g| g.shading.crease);
        let mut list = vec![(gpu::CREASE_AUTO, format!("As the game ({game}°)"))];
        list.extend(CREASES.iter().map(|c| (*c, format!("{c}°"))));
        if !list.iter().any(|o| o.0 == s.crease) {
            list.push((s.crease, format!("{}°", s.crease)));
        }
        out.pick(cx, id, &["crease"], list, &s.crease, help, |t, v| t.s.crease = v)
    });
    let why = if s.shading == gpu::Shading::Flat { "Shading is Flat" } else { "Crease angle is 0°" };
    let (id, help) = (
        ("shading_fine", "Blend brightness levels"),
        "No banding on large smooth surfaces. Off keeps the game's 64 levels.",
    );
    shaded.push(if s.light_on() {
        out.switch(cx, id, &["shading_fine"], s.shading_fine, help, |t, v| t.s.shading_fine = v)
    } else if flat && on_dock {
        waiting(cx, out, id, why, help, shading)
    } else {
        out.unavailable(cx, id, &["shading_fine"], why, help)
    });
    let (id, help) = (
        ("shading_balance", "Brightness balance"),
        "Smooth surfaces as bright as the game's. Off, bumpy ones come out brighter.",
    );
    shaded.push(if s.light_on() {
        out.switch(cx, id, &["shading_balance"], s.shading_balance, help, |t, v| t.s.shading_balance = v)
    } else if flat && on_dock {
        waiting(cx, out, id, why, help, shading)
    } else {
        out.unavailable(cx, id, &["shading_balance"], why, help)
    });
    out.group("Shading", shaded);
    out.group("Geometry", rows);
}

/// A row waiting on a setting the dock holds leads there; Back returns.
fn waiting(cx: &Cx, out: &mut Out, id: (&str, &str), why: &str, help: &str, on: (&'static str, &'static str)) -> Entry {
    let help = format!("{help} {} is set in Tune the picture, on Rendering.", on.1);
    let mut row = Row::link(id.0, id.1, why).help(&help);
    row.accept_hint = Some(format!("Go to {}", on.1));
    let from = id.0.to_string();
    out.row(cx, row, &[], move |t, did| {
        if matches!(did, Did::Activate) {
            t.tune = Some((super::tune::RENDERING, on.0.into(), from.clone()));
        }
    })
}

/// A game's own row: its texture pack.
fn pack_row(cx: &Cx, out: &mut Out) -> Entry {
    let (s, view) = (cx.s, cx.view);
    let list = vec![(false, "Off".to_string()), (true, "On".to_string())];
    let help = "Replacement textures from this game's texpack folder, if it has one.";
    let mut row = out.pick(cx, ("pack", "Texture pack"), &["pack"], list, &s.pack, help, |t, v| t.s.pack = v);
    if let (Entry::Row(row), true, Some(text)) = (&mut row, s.pack, view.pack) {
        row.scope_line = Some(text.into());
    }
    row
}

/// The pack's images and material maps, in Settings' Fine tuning.
fn materials(cx: &Cx, out: &mut Out) {
    let (s, view) = (cx.s, cx.view);
    let mut rows = Vec::new();
    let off = "Texture pack is off";
    let (id, help) = (
        ("tex_filter", "Texture filtering"),
        "Of the pack's images: mipmaps stop shimmer far away, anisotropic adds sharpness.",
    );
    rows.push(if s.pack {
        let mut list: Vec<(model2::enhance::TexFilter, String)> = crate::settings::tex_filters(view.max_anisotropy)
            .iter()
            .filter_map(|(label, v)| model2::enhance::TexFilter::parse(v).map(|f| (f, label.to_string())))
            .collect();
        if !list.iter().any(|o| o.0 == s.tex_filter) {
            list.push((s.tex_filter, "Not on this GPU".into()));
        }
        out.pick(cx, id, &["tex_filter"], list, &s.tex_filter, help, |t, v| t.s.tex_filter = v)
    } else {
        out.unavailable(cx, id, &["tex_filter"], off, help)
    });
    let (id, help) = (("materials", "Material maps"), "The pack's normal maps: bumps lit by the game's own lights.");
    rows.push(if !s.pack {
        out.unavailable(cx, id, &["materials"], off, help)
    } else if s.geo_chip {
        out.unavailable(cx, id, &["materials"], "Needs the Native geometrizer", help)
    } else {
        let mut row = out.switch(cx, id, &["materials"], s.materials, help, |t, v| t.s.materials = v);
        if let (Entry::Row(row), true, Some(text)) = (&mut row, s.materials, view.materials) {
            row.scope_line = Some(text.into());
        }
        row
    });
    let (id, help) = (
        ("materials_relief", "Material relief"),
        "How strongly the bumps shade. Faithful keeps the game's own lighting sum.",
    );
    rows.push(if s.materials_on() && !s.geo_chip {
        let mut list: Vec<(gpu::Relief, String)> =
            RELIEF.iter().filter_map(|(text, v)| gpu::Relief::parse(v).map(|r| (r, text.to_string()))).collect();
        if let Some(text) = custom_relief(s.materials_relief) {
            list.push((s.materials_relief, text));
        }
        out.pick(cx, id, &["materials_relief"], list, &s.materials_relief, help, |t, v| t.s.materials_relief = v)
    } else {
        out.unavailable(cx, id, &["materials_relief"], "Material maps is off", help)
    });
    out.group("Materials", rows);
}

const LOOK_OFF: &str = "Comic look is off";

/// The row of one of the look's values: a slider over its range.
fn look_value(cx: &Cx, out: &mut Out, name: &str) -> Entry {
    use model2::look::{Kind, Params};
    let (i, p) = model2::look::param(name).expect("a look value");
    let help = first_sentence(p.help);
    let id = (p.name, p.label);
    let keys: Keys = &["look_tuning"];
    if !cx.s.look {
        return out.unavailable(cx, id, keys, LOOK_OFF, &help);
    }
    // The values shown are the running look's: there is none without a game.
    let now = match cx.view.look {
        Some(look) => look.params.num(p.name),
        None => Params::default().values[i],
    };
    let name: &'static str = p.name;
    let tune = move |t: &mut super::Target, value: String| {
        t.s.look_tuning.insert(name.to_string(), value);
    };
    let mut row = match p.kind {
        Kind::Flag => {
            out.switch(cx, id, keys, now >= 0.5, &help, move |t, on| tune(t, if on { "on" } else { "off" }.to_string()))
        }
        Kind::Steps => {
            let mut list: Vec<(u32, String)> = vec![(0, "Off".into())];
            list.extend((2..=p.max as u32).map(|n| (n, n.to_string())));
            out.pick(cx, id, keys, list, &(now as u32), &help, move |t, v| tune(t, v.to_string()))
        }
        _ => {
            let step = if p.max >= 1000.0 { 1000.0 } else { p.step };
            let decimals = if step >= 1.0 { 0 } else { 2 };
            let slider = Slider { min: p.min, max: p.max, step, value: now, decimals, ..Slider::default() };
            out.slider(cx, id, keys, slider, &help, move |t, v| {
                // To the thousandth, as the file writes it.
                tune(t, format!("{}", (v * 1000.0).round() / 1000.0))
            })
        }
    };
    if let Entry::Row(row) = &mut row {
        // One key holds every value: the mark is for the values that differ.
        let system = cx.view.inherit.map(|i| i.system.look_tuning.get(name));
        row.changed = row.changed.take().filter(|_| system != Some(cx.s.look_tuning.get(name)));
        if row.changed.is_none() && row.scope_line.as_deref().is_some_and(|l| l.starts_with("Only for")) {
            row.scope_line = Some("Follows Settings.".into());
        }
    }
    row
}

fn look_group(cx: &Cx, out: &mut Out, title: &str, names: &[&str]) {
    let rows = names.iter().map(|n| look_value(cx, out, n)).collect();
    out.group(title, rows);
}

fn comic_lines(cx: &Cx, out: &mut Out) {
    let help = "Ink outlines, flat bands of light and halftone dots.";
    let on = out.switch(cx, ("look", "Comic look"), &["look"], cx.s.look, help, |t, v| t.s.look = v);
    out.group("Comic look", vec![on]);
    if cx.view.playing.is_none() && cx.view.look.is_none() {
        return;
    }
    let lines = ["outline", "outline_weight", "outline_opacity", "outline_depth", "outline_ids", "outline_silhouette"];
    look_group(cx, out, "Lines", &lines);
    look_group(cx, out, "Distance and rim", &["outline_fade_near", "outline_fade_far", "rim"]);
}

fn comic_shading(cx: &Cx, out: &mut Out) {
    look_group(cx, out, "Bands", &["toon_steps", "toon_floor", "toon_cut", "toon_gain"]);
    look_group(cx, out, "Dots", &["halftone", "halftone_pitch", "halftone_ramp", "halftone_angle"]);
    let speed = look_value(cx, out, "speed_lines");
    let (id, help) = (("look_reset", "Back to the look's values"), "Drops every value changed here.");
    let reset = if !cx.s.look {
        out.unavailable(cx, id, &[], LOOK_OFF, help)
    } else if cx.s.look_tuning.is_empty() {
        out.unavailable(cx, id, &[], "Nothing changed", help)
    } else {
        out.row(cx, Row::action(id.0, id.1, "", false).help(help), &[], |t, did| {
            if matches!(did, Did::Activate) {
                t.s.look_tuning.clear();
            }
        })
    };
    out.group("More", vec![speed, reset]);
}
