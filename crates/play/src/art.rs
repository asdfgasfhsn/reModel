//! The games' art built into the player: posters (`assets/posters`, 2:3
//! WebP, one per set) for the launcher's cards, decoded with `image-webp`
//! off the main thread (`Posters`), and the WebP decoding the bezels use
//! too.

use std::sync::mpsc;

include!(concat!(env!("OUT_DIR"), "/posters.rs"));

/// A WebP image, decoded.
pub fn decode(bytes: &[u8]) -> Option<egui::ColorImage> {
    let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).ok()?;
    let (w, h) = d.dimensions();
    let mut buf = vec![0; d.output_buffer_size()?];
    d.read_image(&mut buf).ok()?;
    let size = [w as usize, h as usize];
    Some(if d.has_alpha() {
        egui::ColorImage::from_rgba_unmultiplied(size, &buf)
    } else {
        egui::ColorImage::from_rgb(size, &buf)
    })
}

/// A picture file the player gives (PNG, WebP or JPEG), decoded to
/// straight RGBA.
pub struct Picture {
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
}

/// The longest side a picture file may have: a bigger header is refused
/// before anything is decoded (16384 square is already a gigabyte).
pub const MAX_FILE_SIDE: usize = 16384;

/// The most pixels a picture file may have in all (64 million: 256 MB of RGBA).
pub const MAX_FILE_PIXELS: usize = 64_000_000;

/// The smallest side a cover may have: under it there is nothing to crop.
pub const MIN_COVER_SIDE: usize = 16;

/// A PNG, WebP or JPEG file's size from its header, without decoding.
pub fn header_size(b: &[u8]) -> Option<[usize; 2]> {
    let be32 = |o: usize| Some(u32::from_be_bytes(b.get(o..o + 4)?.try_into().ok()?) as usize);
    let le16 = |o: usize| Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?) as usize);
    let le24 = |o: usize| Some(*b.get(o)? as usize | (*b.get(o + 1)? as usize) << 8 | (*b.get(o + 2)? as usize) << 16);
    if b.starts_with(b"\x89PNG") {
        return Some([be32(16)?, be32(20)?]);
    }
    if b.starts_with(&[0xFF, 0xD8]) {
        // Walk the segments to a start-of-frame marker.
        let mut i = 2;
        while i + 4 <= b.len() {
            if b[i] != 0xFF {
                i += 1;
                continue;
            }
            let m = b[i + 1];
            if m == 0xFF {
                i += 1;
                continue;
            }
            if (0xC0..=0xCF).contains(&m) && !matches!(m, 0xC4 | 0xC8 | 0xCC) {
                return Some([be16(b, i + 7)?, be16(b, i + 5)?]);
            }
            if m == 0xD8 || m == 0x01 || (0xD0..=0xD7).contains(&m) {
                i += 2;
            } else {
                i += 2 + be16(b, i + 2)?;
            }
        }
        return None;
    }
    if b.len() > 30 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        return match &b[12..16] {
            b"VP8X" => Some([le24(24)? + 1, le24(27)? + 1]),
            b"VP8L" => {
                let v = u32::from_le_bytes(b.get(21..25)?.try_into().ok()?);
                Some([(v & 0x3FFF) as usize + 1, ((v >> 14) & 0x3FFF) as usize + 1])
            }
            b"VP8 " => Some([le16(26)? & 0x3FFF, le16(28)? & 0x3FFF]),
            _ => None,
        };
    }
    None
}

fn be16(b: &[u8], o: usize) -> Option<usize> {
    Some(u16::from_be_bytes(b.get(o..o + 2)?.try_into().ok()?) as usize)
}

/// Decode a PNG, WebP or JPEG file by what it starts with.
pub fn decode_file(bytes: &[u8]) -> Result<Picture, String> {
    let Some([w, h]) = header_size(bytes) else {
        return Err("not a PNG, WebP or JPEG image, or its size cannot be read from its header".into());
    };
    if w.max(h) > MAX_FILE_SIDE {
        return Err(format!("{w}x{h} pixels is over the {MAX_FILE_SIDE} a side the player decodes"));
    }
    if w.saturating_mul(h) > MAX_FILE_PIXELS {
        return Err(format!(
            "{w}x{h} pixels is over the {} million pixels the player decodes",
            MAX_FILE_PIXELS / 1_000_000
        ));
    }
    if bytes.starts_with(b"\x89PNG") {
        let i = png::decode(bytes)?;
        return Ok(Picture { size: [i.width, i.height], rgba: i.rgba });
    }
    if bytes.starts_with(&[0xFF, 0xD8]) {
        let mut d = zune_jpeg::JpegDecoder::new(zune_core::bytestream::ZCursor::new(bytes));
        let raw = d.decode().map_err(|e| format!("JPEG: {e:?}"))?;
        let (w, h) = d.dimensions().ok_or("JPEG: no size")?;
        let rgba = match raw.len() {
            n if n == w * h * 3 => raw.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
            n if n == w * h => raw.iter().flat_map(|&g| [g, g, g, 255]).collect(),
            _ => return Err("JPEG: unexpected pixel layout".into()),
        };
        return Ok(Picture { size: [w, h], rgba });
    }
    let c = decode(bytes).ok_or("not a PNG, WebP or JPEG image")?;
    let rgba = c.pixels.iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
    Ok(Picture { size: c.size, rgba })
}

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
