//! The games' art built into the player: posters (`assets/posters`, 2:3
//! WebP, one per set) for the launcher's cards, decoded by `bezel::art`
//! off the main thread (`Posters`), and the WebP decoding the bezels use
//! too.

use crate::look::Look;
use std::sync::mpsc;

include!(concat!(env!("OUT_DIR"), "/posters.rs"));
include!(concat!(env!("OUT_DIR"), "/ink_posters.rs"));

/// A WebP image, decoded.
pub fn decode(bytes: &[u8]) -> Option<egui::ColorImage> {
    let p = bezel::art::decode_webp(bytes)?;
    Some(egui::ColorImage::from_rgba_unmultiplied(p.size, &p.rgba))
}

#[cfg(test)]
pub use bezel::art::header_size;
pub use bezel::art::{decode_file, Picture, MIN_COVER_SIDE};

/// The player's cover for `game` in `dir` (`<set>.png|webp|jpg|jpeg`, its
/// parent's if it has none), cropped to the cards' 2:3 and at most 1536
/// pixels tall.
pub fn cover(game: &romset::Game, dir: &std::path::Path) -> Option<egui::ColorImage> {
    for stem in [Some(game.id), game.parent, Some(romset::variants::title_of(game.id))].into_iter().flatten() {
        for ext in ["png", "webp", "jpg", "jpeg"] {
            let path = dir.join(format!("{stem}.{ext}"));
            let Ok(bytes) = std::fs::read(&path) else { continue };
            match decode_file(&bytes).and_then(cover_of) {
                Ok(c) => return Some(c),
                Err(e) => eprintln!("cover {}: {e}", path.display()),
            }
        }
    }
    None
}

/// `p` as a cover, unless it is too small to crop.
fn cover_of(p: Picture) -> Result<egui::ColorImage, String> {
    if p.size[0].min(p.size[1]) < MIN_COVER_SIDE {
        return Err(format!(
            "{}x{} pixels is too small for a cover (at least {MIN_COVER_SIDE} a side)",
            p.size[0], p.size[1]
        ));
    }
    Ok(crop_2_3(p))
}

/// `p` cut to 2:3 from the middle, scaled down to at most 1536 tall.
fn crop_2_3(p: Picture) -> egui::ColorImage {
    let [w, h] = p.size;
    let (cw, ch) = if w * 3 > h * 2 { (h * 2 / 3, h) } else { (w, w * 3 / 2) };
    let (x0, y0) = ((w - cw) / 2, (h - ch) / 2);
    let mut px = Vec::with_capacity(cw * ch * 4);
    for y in y0..y0 + ch {
        px.extend_from_slice(&p.rgba[(y * w + x0) * 4..(y * w + x0 + cw) * 4]);
    }
    if ch > 1536 {
        let (nw, nh) = (cw * 1536 / ch, 1536);
        let px = crate::bezel_frame::resample(&px, [cw, ch], [nw, nh]);
        return egui::ColorImage::from_rgba_unmultiplied([nw, nh], &px);
    }
    egui::ColorImage::from_rgba_unmultiplied([cw, ch], &px)
}

/// `game`'s poster: its own, else its parent set's (a clone is the same
/// game), else the placeholder.
pub fn poster(game: &romset::Game) -> Option<&'static [u8]> {
    std::iter::once(game.id)
        .chain(game.parent)
        .chain(["placeholder"])
        .find_map(|s| POSTERS.iter().find(|p| p.0 == s))
        .map(|p| p.1)
}

/// `game`'s built-in poster without the placeholder: its own, else its
/// parent set's.
pub fn own_poster(game: &romset::Game) -> Option<&'static [u8]> {
    std::iter::once(game.id).chain(game.parent).find_map(|s| POSTERS.iter().find(|p| p.0 == s)).map(|p| p.1)
}

/// `game`'s poster in `look`, and the look it is from (whose titles it
/// takes): the look's own, else the default's. No placeholder.
pub fn poster_in(look: Look, game: &romset::Game) -> Option<(&'static [u8], Look)> {
    let sets = [Some(game.id), game.parent, Some(romset::variants::title_of(game.id))];
    let ink = || sets.into_iter().flatten().find_map(|s| INK_POSTERS.iter().find(|p| p.0 == s));
    match look {
        Look::ThreeInks => ink().map(|p| (p.1, Look::ThreeInks)),
        Look::Default => None,
    }
    .or_else(|| own_poster(game).map(|p| (p, Look::Default)))
}

/// The poster shown where a game has none.
pub fn placeholder() -> Option<&'static [u8]> {
    POSTERS.iter().find(|p| p.0 == "placeholder").map(|p| p.1)
}

/// Art decoded on a thread of their own, arriving as it's done, for the
/// launcher to upload as textures.
pub struct Loader {
    rx: mpsc::Receiver<(String, egui::ColorImage)>,
}

impl Loader {
    /// Decode the posters of `games`, in that order: the first show first.
    pub fn start(games: Vec<&'static romset::Game>) -> Loader {
        Loader::start_with(games, crate::settings::data_dir().join("covers"))
    }

    /// As `start`, with the player's covers in `covers` shown in place of
    /// the built-in posters.
    pub fn start_with(games: Vec<&'static romset::Game>, covers: std::path::PathBuf) -> Loader {
        let (tx, rx) = mpsc::channel();
        let _ = std::thread::Builder::new().name("art".into()).spawn(move || {
            for g in &games {
                if let Some(image) = cover(g, &covers).or_else(|| poster(g).and_then(decode)) {
                    if tx.send((g.id.to_string(), image)).is_err() {
                        return;
                    }
                }
            }
        });
        Loader { rx }
    }

    /// What's been decoded since the last call: a set and its poster.
    pub fn take(&self) -> Vec<(String, egui::ColorImage)> {
        self.rx.try_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn tiny_and_huge_pictures_are_refused() {
        let tiny = png::encode_rgba(2, 1, &[255; 8]);
        let p = super::decode_file(&tiny).unwrap();
        assert!(super::cover_of(p).is_err());
        let ok = png::encode_rgba(32, 48, &vec![255; 32 * 48 * 4]);
        assert_eq!(super::header_size(&ok), Some([32, 48]));
        assert!(super::cover_of(super::decode_file(&ok).unwrap()).is_ok());
        // A header claiming 20000 x 10: refused before decoding (the data is not there).
        let mut big = png::encode_rgba(32, 48, &vec![255; 32 * 48 * 4]);
        big[16..20].copy_from_slice(&20000u32.to_be_bytes());
        assert_eq!(super::header_size(&big), Some([20000, 48]));
        assert!(super::decode_file(&big).err().is_some_and(|e| e.contains("a side")));
        // WebP and JPEG headers.
        let mut webp = b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\0\0\0\0".to_vec();
        webp.extend_from_slice(&[0x1F, 0x4E, 0x00, 0x09, 0x00, 0x00, 0, 0]);
        assert_eq!(super::header_size(&webp), Some([20000, 10]));
        let jpg = [0xFF, 0xD8, 0xFF, 0xC0, 0, 17, 8, 0x4E, 0x20, 0x00, 0x0A, 3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1];
        assert_eq!(super::header_size(&jpg), Some([10, 20000]));
    }

    #[test]
    fn a_picture_with_too_many_pixels_or_no_readable_header_is_refused() {
        // 10000 x 10000: each side is allowed, the area (100 million) is not.
        let mut area = png::encode_rgba(32, 48, &vec![255; 32 * 48 * 4]);
        area[16..20].copy_from_slice(&10000u32.to_be_bytes());
        area[20..24].copy_from_slice(&10000u32.to_be_bytes());
        assert!(super::decode_file(&area).err().is_some_and(|e| e.contains("million pixels")));
        // Just under the cap on both is not refused for its size (the data is short, so it fails later).
        let mut fits = area.clone();
        fits[16..20].copy_from_slice(&8000u32.to_be_bytes());
        fits[20..24].copy_from_slice(&8000u32.to_be_bytes());
        assert!(!super::decode_file(&fits).err().is_some_and(|e| e.contains("million") || e.contains("a side")));
        // No readable size: nothing is decoded, and nothing panics.
        for bad in [
            &b""[..],
            b"\x89PNG",
            b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR",
            b"RIFF\0\0\0\0WEBPVP8X",
            b"\xFF\xD8\xFF",
            b"GIF89a....",
            b"hello",
        ] {
            let e = super::decode_file(bad).err().expect("refused");
            assert!(e.contains("size cannot be read"), "{e}");
        }
    }

    #[test]
    fn covers_are_found_by_set_then_parent_and_cropped() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../out/scratch/test-covers");
        std::fs::create_dir_all(&dir).unwrap();
        let px: Vec<u8> = (0..300 * 200).flat_map(|_| [90u8, 90, 90, 255]).collect();
        std::fs::write(dir.join("daytona.png"), png::encode_rgba(300, 200, &px)).unwrap();
        let g = romset::games::find("daytona").unwrap();
        let img = super::cover(g, &dir).expect("found");
        assert!((img.size[0] * 3).abs_diff(img.size[1] * 2) <= 3, "{:?}", img.size);
        assert!(super::cover(romset::games::find("srallyc").unwrap(), &dir).is_none());
        // A version of a title takes the title's cover.
        let v = romset::variants::all().first().expect("a variant");
        std::fs::copy(dir.join("daytona.png"), dir.join(format!("{}.png", v.parent))).unwrap();
        let c = romset::variants::resolve(v).expect("resolves");
        assert!(super::cover(c, &dir).is_some(), "{} uses its parent's", c.id);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn every_poster_decodes_portrait() {
        assert!(super::POSTERS.iter().any(|p| p.0 == "placeholder"));
        for (set, bytes) in super::POSTERS {
            let img = super::decode(bytes).unwrap_or_else(|| panic!("{set}: doesn't decode"));
            assert_eq!(img.size[0] * 3, img.size[1] * 2, "{set}: 2:3");
        }
        // Every game has one, a clone its parent's.
        for g in romset::games::ALL {
            assert!(super::poster(g).is_some(), "{}", g.id);
        }
    }
}
