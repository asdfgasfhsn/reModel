//! A game's cover as the player has it: their own picture in place of our
//! poster, chosen on the game's page (or a `<set>.png` in the covers folder,
//! which needs no choosing), with a title over it or not, cut to the cover's
//! shape or shown whole. The choices are in `choices.txt` in the covers
//! folder, one line a title. Everything here that reads a picture runs on a
//! loader thread.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use crate::look::Look;
use egui::{Color32, ColorImage};
use romset::catalogue::Entry;

/// A card's picture is this wide at most.
const CARD: usize = 256;
/// The longest picture file that is read at all.
const MOST_BYTES: u64 = 128 << 20;
const FILE: &str = "choices.txt";
/// The endings a picture may have, in the order a `<set>.*` is taken.
pub const ENDINGS: [&str; 4] = ["png", "webp", "jpg", "jpeg"];
/// A picture shown whole is set in a cover this size.
const WHOLE: [usize; 2] = [1024, 1536];
/// What stands behind a picture shown whole in `look`: the picture itself
/// blurred (None), or one colour, where the look has one (Three inks' paper).
fn bars(look: Look) -> Option<Color32> {
    match look {
        Look::Default => None,
        Look::ThreeInks => Some(look.palette().ground),
    }
}

/// Which picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Source {
    /// Nothing chosen: a picture in the covers folder named after the set,
    /// else ours.
    #[default]
    Named,
    /// Our poster, whatever the folder holds.
    Ours,
    /// This picture: a name in the covers folder, or a whole path.
    File(PathBuf),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice {
    pub source: Source,
    /// The game's name over a picture of the player's.
    pub title: bool,
    /// The whole picture, not filling the cover from its middle.
    pub whole: bool,
}

/// What is to be lettered on a cover.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Letter {
    /// Ours, of this look: the title is set as that look sets it.
    Poster(Look),
    /// The player's, with a title: on a scrim.
    Scrim,
    /// The player's as it is.
    None,
}

/// The set whose choice `game` follows: its title's.
pub fn key(game: &Entry) -> &'static str {
    romset::catalogue::find(romset::catalogue::title_of(game.id)).map_or(game.id, |g| g.id)
}

fn parse(line: &str) -> Option<(String, Choice)> {
    let mut parts = line.splitn(5, '\t');
    let (set, source, title, fit) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let source = match source {
        "named" => Source::Named,
        "ours" => Source::Ours,
        "file" => Source::File(PathBuf::from(parts.next().filter(|p| !p.is_empty())?)),
        _ => return None,
    };
    Some((set.to_string(), Choice { source, title: title == "title", whole: fit == "whole" }))
}

fn line(set: &str, c: &Choice) -> Option<String> {
    let (source, path) = match &c.source {
        Source::Named => ("named", ""),
        Source::Ours => ("ours", ""),
        Source::File(p) => ("file", p.to_str().filter(|p| !p.contains(['\t', '\n', '\r']))?),
    };
    let title = if c.title { "title" } else { "plain" };
    let fit = if c.whole { "whole" } else { "fill" };
    Some(format!("{set}\t{source}\t{title}\t{fit}\t{path}\n"))
}

/// The choices file: what of it this version reads, and the lines it does
/// not, to be written back as they are.
#[derive(Default)]
struct Kept {
    choices: BTreeMap<String, Choice>,
    others: Vec<String>,
}

/// Only a file that is not there is empty: one that can't be read holds other
/// games' choices, and is not to be written over.
fn read(dir: &Path) -> Result<Kept, String> {
    let text = match std::fs::read_to_string(dir.join(FILE)) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("can't read covers/{FILE} ({e})")),
    };
    let mut kept = Kept::default();
    for line in text.strip_prefix('\u{feff}').unwrap_or(&text).lines() {
        match parse(line) {
            Some((set, choice)) => {
                kept.choices.insert(set, choice);
            }
            None => kept.others.push(line.to_string()),
        }
    }
    Ok(kept)
}

/// Why the choices can't be read, if they can't.
pub fn trouble(dir: &Path) -> Option<String> {
    read(dir).err()
}

/// `game`'s title's choice in the covers folder `dir`.
pub fn choice(game: &Entry, dir: &Path) -> Choice {
    read(dir).unwrap_or_default().choices.remove(key(game)).unwrap_or_default()
}

/// Keep `choice` for `game`'s title.
pub fn set(game: &Entry, dir: &Path, choice: Choice) -> Result<(), String> {
    let Kept { choices: mut all, others } = read(dir)?;
    if choice == Choice::default() {
        all.remove(key(game));
    } else {
        if line(key(game), &choice).is_none() {
            return Err("that file's name can't be kept".into());
        }
        all.insert(key(game).to_string(), choice);
    }
    // (Theirs first: of two lines for a game, the last one counts.)
    let mut text: String = others.iter().map(|l| format!("{l}\n")).collect();
    text.extend(all.iter().filter_map(|(set, c)| line(set, c)));
    let part = dir.join(format!("{FILE}.part"));
    std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::write(&part, text))
        .and_then(|()| std::fs::rename(&part, dir.join(FILE)))
        .map_err(|e| e.to_string())
}

/// The pictures named after `game`: its set's, its parent's, its title's.
fn named(game: &Entry, dir: &Path) -> impl Iterator<Item = PathBuf> {
    let stems = [Some(game.id), game.parent, Some(key(game))];
    let dir = dir.to_path_buf();
    let all = stems.into_iter().flatten().flat_map(move |s| {
        let dir = dir.clone();
        ENDINGS.iter().map(move |e| dir.join(format!("{s}.{e}")))
    });
    all.filter(|p| p.is_file())
}

/// The picture of the player's that `choice` means to show for `game`, there
/// or not. None: ours.
pub fn meant(game: &Entry, dir: &Path, choice: &Choice) -> Option<PathBuf> {
    match &choice.source {
        Source::Ours => None,
        Source::File(p) => Some(dir.join(p)),
        Source::Named => named(game, dir).next(),
    }
}

/// A picture file's bytes, refused by its length before it is read.
pub fn read_picture(path: &Path) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let long = file.metadata().map_err(|e| e.to_string())?.len();
    let mut bytes = Vec::new();
    // (And no further, should it grow while it is read.)
    if long <= MOST_BYTES {
        file.take(MOST_BYTES + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    }
    if long.max(bytes.len() as u64) > MOST_BYTES {
        return Err(format!("the file is over {} MB, too big for a cover", MOST_BYTES >> 20));
    }
    Ok(bytes)
}

/// Pictures that would not decode, until they next do.
static BROKEN: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

/// What is wrong with the chosen picture, in a few words.
pub fn problem(game: &Entry, dir: &Path, choice: &Choice) -> Option<&'static str> {
    let path = meant(game, dir, choice)?;
    if !path.is_file() {
        return Some("Your picture is missing");
    }
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > MOST_BYTES) {
        return Some("Your picture's file is too big");
    }
    let broken = BROKEN.lock().is_ok_and(|b| b.contains(&path));
    broken.then_some("Your picture can't be read")
}

type Key = (PathBuf, Option<SystemTime>, u64, bool, Option<Color32>);
/// The last few covers made, so a large picture is scaled once, not once a
/// size it is shown at.
static MADE: Mutex<Vec<(Key, Arc<ColorImage>)>> = Mutex::new(Vec::new());
const KEPT: usize = 6;

/// `path` as a cover: 2:3, at most 1536 tall.
pub fn cover_from(path: &Path, whole: bool) -> Result<Arc<ColorImage>, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let behind = bars(crate::look::chosen()).filter(|_| whole);
    let key: Key = (path.to_path_buf(), meta.modified().ok(), meta.len(), whole, behind);
    if let Ok(made) = MADE.lock() {
        if let Some((_, image)) = made.iter().find(|m| m.0 == key) {
            return Ok(image.clone());
        }
    }
    let image = read_picture(path).and_then(|bytes| crate::art::decode_file(&bytes));
    let image = image.and_then(|p| crate::art::big_enough(&p).map(|()| p));
    if let Ok(mut broken) = BROKEN.lock() {
        match &image {
            Ok(_) => broken.remove(path),
            Err(_) => broken.insert(path.to_path_buf()),
        };
    }
    let p = image?;
    let image = Arc::new(if whole { set_whole(&p, behind) } else { crate::art::crop_2_3(p) });
    if let Ok(mut made) = MADE.lock() {
        made.insert(0, (key, image.clone()));
        made.truncate(KEPT);
    }
    Ok(image)
}

/// A card's picture: the player's at `path`, or (None) ours, as the cover it
/// would be, small.
pub fn card(game: &Entry, path: Option<&Path>, title: bool, whole: bool) -> Result<ColorImage, String> {
    let small = |image| crate::launcher::shrink(image, CARD);
    let Some(path) = path else {
        let ours = crate::art::poster_in(crate::look::chosen(), game);
        let ours = ours.and_then(|(bytes, of)| crate::art::decode(bytes).map(|i| (small(i), Letter::Poster(of))));
        let (image, letter) = ours.ok_or("no poster of ours")?;
        return Ok(lettered(&image, game, letter).unwrap_or(image));
    };
    let image = read_picture(path).and_then(|bytes| crate::art::decode_file(&bytes));
    let image = image.and_then(|p| crate::art::big_enough(&p).map(|()| p));
    if let Ok(mut broken) = BROKEN.lock() {
        match &image {
            Ok(_) => broken.remove(path),
            Err(_) => broken.insert(path.to_path_buf()),
        };
    }
    let p = image?;
    let behind = bars(crate::look::chosen());
    let image = small(if whole { set_whole(&p, behind) } else { crate::art::crop_2_3(p) });
    let letter = if title { Letter::Scrim } else { Letter::None };
    Ok(lettered(&image, game, letter).unwrap_or(image))
}

/// All of `p` in the middle of a cover, over itself blurred and darkened, or
/// over `bars`.
fn set_whole(p: &crate::art::Picture, bars: Option<Color32>) -> ColorImage {
    let [cw, ch] = WHOLE;
    let [w, h] = p.size;
    // Filling the width or the height, whichever it reaches first.
    let (fw, fh) = if w * ch > h * cw { (cw, (h * cw).div_ceil(w)) } else { ((w * ch).div_ceil(h), ch) };
    let (fw, fh) = (fw.clamp(1, cw), fh.clamp(1, ch));
    let front = crate::bezel_frame::resample(&p.rgba, p.size, [fw, fh]);
    let mut out = match bars {
        Some(c) => ColorImage::filled(WHOLE, c),
        None => blurred(p),
    };
    let (x0, y0) = ((cw - fw) / 2, (ch - fh) / 2);
    for y in 0..fh {
        for x in 0..fw {
            let s = &front[(y * fw + x) * 4..][..4];
            let under = &mut out.pixels[(y0 + y) * cw + x0 + x];
            let a = u32::from(s[3]);
            let mix = |u: u8, o: u8| ((u32::from(u) * (255 - a) + u32::from(o) * a) / 255) as u8;
            *under = Color32::from_rgb(mix(under.r(), s[0]), mix(under.g(), s[1]), mix(under.b(), s[2]));
        }
    }
    out
}

/// A cover's worth of `p`'s colours and no detail: filled from the middle,
/// made small, smoothed until no edge is left, spread back out and darkened.
fn blurred(p: &crate::art::Picture) -> ColorImage {
    const SMALL: [usize; 2] = [48, 72];
    /// The reach of each pass, of the small copy's texels.
    const REACH: usize = 6;
    let [w, h] = p.size;
    let (cw, ch) = if w * 3 > h * 2 { ((h * 2 / 3).max(1), h) } else { (w, (w * 3 / 2).max(1).min(h)) };
    let (x0, y0) = ((w - cw) / 2, (h - ch) / 2);
    let mut crop = Vec::with_capacity(cw * ch * 4);
    for y in y0..y0 + ch {
        crop.extend_from_slice(&p.rgba[(y * w + x0) * 4..(y * w + x0 + cw) * 4]);
    }
    let small = crate::bezel_frame::resample(&crop, [cw, ch], SMALL);
    let mut at: Vec<[f32; 3]> = small.as_chunks::<4>().0.iter().map(|t| [0, 1, 2].map(|c| f32::from(t[c]))).collect();
    // Three box passes each way come to a smooth bell.
    let [sw, sh] = SMALL;
    for _ in 0..3 {
        for (step, line, len, lines) in [(1, sw, sw, sh), (sw, 1, sh, sw)] {
            let from = at.clone();
            for l in 0..lines {
                for i in 0..len {
                    let mut sum = [0.0f32; 3];
                    for k in 0..=2 * REACH {
                        let j = (i + k).saturating_sub(REACH).min(len - 1);
                        let v = from[l * line + j * step];
                        sum = [sum[0] + v[0], sum[1] + v[1], sum[2] + v[2]];
                    }
                    at[l * line + i * step] = sum.map(|v| v / (2 * REACH + 1) as f32);
                }
            }
        }
    }
    let [ow, oh] = WHOLE;
    let along = |i: usize, out: usize, small: usize| {
        let t = ((i as f32 + 0.5) / out as f32 * small as f32 - 0.5).clamp(0.0, (small - 1) as f32);
        (t as usize, (t as usize + 1).min(small - 1), t.fract())
    };
    let mut pixels = Vec::with_capacity(ow * oh);
    for y in 0..oh {
        let (ya, yb, fy) = along(y, oh, sh);
        for x in 0..ow {
            let (xa, xb, fx) = along(x, ow, sw);
            let mix = |c: usize| {
                let top = at[ya * sw + xa][c] * (1.0 - fx) + at[ya * sw + xb][c] * fx;
                let foot = at[yb * sw + xa][c] * (1.0 - fx) + at[yb * sw + xb][c] * fx;
                // (A part-step either way, so the dim slopes show no bands.)
                let dither = ((x * 7 + y * 13) % 16) as f32 / 16.0;
                ((top * (1.0 - fy) + foot * fy) * 0.55 + dither) as u8
            };
            pixels.push(Color32::from_rgb(mix(0), mix(1), mix(2)));
        }
    }
    ColorImage::new(WHOLE, pixels)
}

/// `game`'s cover: the player's picture, else (none chosen, or it is gone or
/// cannot be read) our poster. None for neither.
pub fn load(game: &Entry, dir: &Path) -> Option<(ColorImage, Letter)> {
    load_as(game, dir, &choice(game, dir))
}

/// The same, were `choice` the game's.
pub fn load_as(game: &Entry, dir: &Path, choice: &Choice) -> Option<(ColorImage, Letter)> {
    let theirs: Vec<PathBuf> = match &choice.source {
        Source::Named => named(game, dir).collect(),
        _ => meant(game, dir, choice).into_iter().collect(),
    };
    for path in theirs {
        match cover_from(&path, choice.whole) {
            Ok(image) => {
                let letter = if choice.title { Letter::Scrim } else { Letter::None };
                return Some(((*image).clone(), letter));
            }
            Err(e) => eprintln!("cover {}: {e}", path.display()),
        }
    }
    let ours = crate::art::poster_in(crate::look::chosen(), game);
    ours.and_then(|(bytes, of)| crate::art::decode(bytes).map(|i| (i, Letter::Poster(of))))
}

/// `image` with `game`'s title on it as `letter` says, if it says.
pub fn lettered(image: &ColorImage, game: &Entry, letter: Letter) -> Option<ColorImage> {
    match letter {
        Letter::Poster(of) => Some(crate::titled::bake(image, game, of)),
        Letter::Scrim => Some(crate::titled::bake_on_scrim(image, game)),
        Letter::None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("remodel-own-cover-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A drawn picture: one colour, `w` x `h`.
    fn draw(path: &Path, w: usize, h: usize, rgb: [u8; 3]) {
        let px: Vec<u8> = (0..w * h).flat_map(|_| [rgb[0], rgb[1], rgb[2], 255]).collect();
        std::fs::write(path, png::encode_rgba(w, h, &px)).unwrap();
    }

    fn game(id: &str) -> Entry {
        romset::catalogue::find(id).unwrap()
    }

    const RED: Color32 = Color32::from_rgb(200, 0, 0);

    fn middle(i: &ColorImage) -> Color32 {
        i.pixels[i.size[1] / 2 * i.size[0] + i.size[0] / 2]
    }

    #[test]
    fn a_named_picture_is_taken_without_choosing_and_ours_puts_ours_back() {
        let dir = folder("named");
        let g = game("daytona");
        let (_, letter) = load(&g, &dir).unwrap();
        assert_eq!(letter, Letter::Poster(Look::Default));
        draw(&dir.join("daytona.png"), 300, 200, [200, 0, 0]);
        let (image, letter) = load(&g, &dir).unwrap();
        assert_eq!((middle(&image), letter), (RED, Letter::None), "no title unless asked");
        // A version of the title has it too.
        assert_eq!(middle(&load(&game("daytonase"), &dir).unwrap().0), RED);
        set(&g, &dir, Choice { source: Source::Ours, ..Choice::default() }).unwrap();
        assert_eq!(load(&g, &dir).unwrap().1, Letter::Poster(Look::Default));
        assert_eq!(
            load(&game("daytonase"), &dir).unwrap().1,
            Letter::Poster(Look::Default),
            "the choice is the title's"
        );
        set(&g, &dir, Choice { title: true, ..Choice::default() }).unwrap();
        assert_eq!(load(&g, &dir).unwrap().1, Letter::Scrim);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_picture_that_would_fill_memory_does_not() {
        let dir = folder("huge");
        let g = game("daytona");
        let named = dir.join("daytona.png");
        // By its length: never read (the file has no blocks of its own).
        std::fs::File::create(&named).unwrap().set_len(MOST_BYTES + 1).unwrap();
        assert!(read_picture(&named).unwrap_err().contains("too big"));
        assert_eq!(load(&g, &dir).unwrap().1, Letter::Poster(Look::Default));
        assert_eq!(problem(&g, &dir, &Choice::default()), Some("Your picture's file is too big"));
        // With far more data than its size: its own pixels, and no more is
        // unpacked (the png crate's tests see to that).
        let mut bomb = png::encode_rgba(64, 4096, &vec![0; 64 * 4096 * 4]);
        bomb[20..24].copy_from_slice(&32u32.to_be_bytes());
        let crc = png::crc32(&bomb[12..29]);
        bomb[29..33].copy_from_slice(&crc.to_be_bytes());
        std::fs::write(&named, bomb).unwrap();
        assert!(cover_from(&named, false).is_ok());
        assert_eq!(load(&g, &dir).unwrap().1, Letter::None, "theirs");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_choices_file_that_can_t_be_read_is_left_alone() {
        let dir = folder("unread");
        let g = game("vf2");
        // Not UTF-8: another game's choice is in it.
        let held: &[u8] = b"daytona\tfile\tplain\tfill\tcaf\xe9.png\n";
        std::fs::write(dir.join(FILE), held).unwrap();
        let ours = Choice { source: Source::Ours, ..Choice::default() };
        let why = set(&g, &dir, ours.clone()).unwrap_err();
        assert!(why.contains("choices.txt") && trouble(&dir).is_some(), "{why}");
        assert_eq!(std::fs::read(dir.join(FILE)).unwrap(), held);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_byte_order_mark_is_passed_over_and_unknown_lines_are_kept() {
        let dir = folder("bom");
        let text = "\u{feff}daytona\tours\tplain\tfill\t\nvf2\tvideo\tplain\tfill\tnew.mp4\n# mine\n";
        std::fs::write(dir.join(FILE), text).unwrap();
        assert_eq!(choice(&game("daytona"), &dir).source, Source::Ours);
        set(&game("stcc"), &dir, Choice { title: true, ..Choice::default() }).unwrap();
        let now = std::fs::read_to_string(dir.join(FILE)).unwrap();
        for line in ["vf2\tvideo\tplain\tfill\tnew.mp4\n", "# mine\n", "daytona\tours", "stcc\tnamed\ttitle"] {
            assert!(now.contains(line), "{line:?}: {now:?}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_chosen_picture_that_is_gone_or_broken_shows_ours_and_says_so() {
        let dir = folder("gone");
        let g = game("vf2");
        draw(&dir.join("flyer.png"), 200, 300, [200, 0, 0]);
        let chosen = Choice { source: Source::File("flyer.png".into()), title: false, whole: false };
        set(&g, &dir, chosen.clone()).unwrap();
        assert_eq!(choice(&g, &dir), chosen);
        assert_eq!(middle(&load(&g, &dir).unwrap().0), RED);
        assert_eq!(problem(&g, &dir, &chosen), None);
        std::fs::write(dir.join("flyer.png"), b"not a picture").unwrap();
        assert_eq!(load(&g, &dir).unwrap().1, Letter::Poster(Look::Default));
        assert_eq!(problem(&g, &dir, &chosen), Some("Your picture can't be read"));
        std::fs::remove_file(dir.join("flyer.png")).unwrap();
        assert_eq!(load(&g, &dir).unwrap().1, Letter::Poster(Look::Default));
        assert_eq!(problem(&g, &dir, &chosen), Some("Your picture is missing"));
        // Choosing nothing again takes the line out.
        set(&g, &dir, Choice::default()).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join(FILE)).unwrap(), "");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn fill_cuts_from_the_middle_and_whole_keeps_all_of_it() {
        let dir = folder("fit");
        let path = dir.join("wide.png");
        // Red with a green column at each end.
        let px: Vec<u8> = (0..400 * 200)
            .flat_map(|i| if i % 400 < 20 || i % 400 >= 380 { [0, 200, 0, 255] } else { [200, 0, 0, 255] })
            .collect();
        std::fs::write(&path, png::encode_rgba(400, 200, &px)).unwrap();
        let filled = cover_from(&path, false).unwrap();
        assert_eq!(filled.size, [133, 200]);
        assert!(filled.pixels.iter().all(|p| *p == RED), "the ends are cut off");
        let whole = cover_from(&path, true).unwrap();
        assert_eq!(whole.size, WHOLE);
        let row = &whole.pixels[WHOLE[1] / 2 * WHOLE[0]..][..WHOLE[0]];
        assert!(row[4].g() > 150 && row[WHOLE[0] - 5].g() > 150, "both ends are there: {:?}", row[4]);
        // The bars are the picture's colours, darker, or the look's one.
        let top = whole.pixels[5 * WHOLE[0] + WHOLE[0] / 2];
        assert!(top.r() > 50 && top.r() < 140, "{top:?}");
        // No step from one texel to the next, in the bars.
        let bar: Vec<Color32> = whole.pixels[..WHOLE[0] * 200].to_vec();
        for (i, p) in bar.iter().enumerate().skip(WHOLE[0]).filter(|(i, _)| i % WHOLE[0] > 0) {
            for near in [bar[i - 1], bar[i - WHOLE[0]]] {
                let step = p.r().abs_diff(near.r()).max(p.g().abs_diff(near.g()));
                assert!(step <= 3, "a step of {step} at {i}");
            }
        }
        let p = crate::art::decode_file(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(set_whole(&p, Some(Color32::WHITE)).pixels[0], Color32::WHITE);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
