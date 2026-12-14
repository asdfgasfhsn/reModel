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

/// Decode a PNG, WebP or JPEG file by what it starts with.
pub fn decode_file(bytes: &[u8]) -> Result<Picture, String> {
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
            match decode_file(&bytes) {
                Ok(p) => return Some(crop_2_3(p)),
                Err(e) => eprintln!("cover {}: {e}", path.display()),
            }
        }
    }
    None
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
