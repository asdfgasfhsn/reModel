//! Picture files the player reads (PNG, WebP, JPEG), decoded to straight RGBA, with the size limits.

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
        // Turned as it was taken, so that everything after sees it upright.
        let (size, rgba) = crate::exif::turn(rgba, [w, h], crate::exif::orientation(bytes));
        return Ok(Picture { size, rgba });
    }
    decode_webp(bytes).ok_or_else(|| "not a PNG, WebP or JPEG image".to_string())
}

/// A WebP image, decoded to straight RGBA (the one WebP decoder: the player's
/// posters and built-in bezels use it too).
pub fn decode_webp(bytes: &[u8]) -> Option<Picture> {
    let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).ok()?;
    let (w, h) = d.dimensions();
    let mut buf = vec![0; d.output_buffer_size()?];
    d.read_image(&mut buf).ok()?;
    let rgba =
        if d.has_alpha() { buf } else { buf.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect() };
    Some(Picture { size: [w as usize, h as usize], rgba })
}
