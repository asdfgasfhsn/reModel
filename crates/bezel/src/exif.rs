//! A JPEG's EXIF orientation: how the stored picture is to be turned to stand
//! as it was taken. A camera or phone held on its side stores the sensor's
//! rows and says this. Only that one tag is read, from the public EXIF and
//! TIFF layout: a JPEG APP1 segment of "Exif\0\0" and a TIFF file, whose
//! first directory holds tag 0x0112, a SHORT from 1 to 8.

/// Tag, and the type of its value.
const ORIENTATION: u16 = 0x0112;
const SHORT: u16 = 3;

/// The orientation `jpeg` says it has; 1, as stored, where it says none or
/// what it says can't be read.
pub fn orientation(jpeg: &[u8]) -> u8 {
    exif(jpeg).and_then(read).unwrap_or(1)
}

/// The TIFF file in the first EXIF segment before the picture's data.
fn exif(b: &[u8]) -> Option<&[u8]> {
    let mut i = 2;
    loop {
        if *b.get(i)? != 0xFF {
            return None;
        }
        let marker = *b.get(i + 1)?;
        match marker {
            0xFF => i += 1,
            0x01 | 0xD0..=0xD8 => i += 2,
            // The picture's data, or its end.
            0xD9 | 0xDA => return None,
            _ => {
                let long = u16::from_be_bytes(b.get(i + 2..i + 4)?.try_into().ok()?) as usize;
                let body = b.get(i + 4..i + 2 + long)?;
                if let Some(tiff) = body.strip_prefix(b"Exif\0\0").filter(|_| marker == 0xE1) {
                    return Some(tiff);
                }
                i += 2 + long;
            }
        }
    }
}

fn read(tiff: &[u8]) -> Option<u8> {
    let little = match tiff.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let short = |at: usize| {
        let b: [u8; 2] = tiff.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if little { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) })
    };
    let long = |at: usize| {
        let b: [u8; 4] = tiff.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(if little { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) } as usize)
    };
    if short(2)? != 42 {
        return None;
    }
    let first = long(4)?;
    for n in 0..short(first)? as usize {
        // Entries of 12 bytes: tag, type, count, value.
        let at = first.checked_add(2 + 12 * n)?;
        if short(at)? == ORIENTATION {
            let value = short(at + 8)?;
            let sound = short(at + 2)? == SHORT && long(at + 4)? == 1 && (1..=8).contains(&value);
            return sound.then_some(value as u8);
        }
    }
    None
}

/// `rgba` of `size`, turned as `orientation` says: its new size and pixels.
pub fn turn(rgba: Vec<u8>, size: [usize; 2], orientation: u8) -> ([usize; 2], Vec<u8>) {
    let [w, h] = size;
    if !(2..=8).contains(&orientation) || w * h * 4 != rgba.len() {
        return (size, rgba);
    }
    // From 5 up the picture lies on its side.
    let [tw, th] = if orientation >= 5 { [h, w] } else { [w, h] };
    let mut out = Vec::with_capacity(rgba.len());
    for y in 0..th {
        for x in 0..tw {
            // Where this pixel is in the stored picture.
            let (sx, sy) = match orientation {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (w - 1 - y, x),
            };
            out.extend_from_slice(&rgba[(sy * w + sx) * 4..][..4]);
        }
    }
    ([tw, th], out)
}

#[cfg(test)]
mod tests {
    use crate::art::decode_file;

    /// A grey baseline JPEG of 8 x 8 blocks, `wide` across, each one level,
    /// with `exif` as its APP1 segment.
    fn jpeg(wide: usize, levels: &[u8], exif: &[u8]) -> Vec<u8> {
        let high = levels.len() / wide;
        let segment = |out: &mut Vec<u8>, marker: u8, body: &[u8]| {
            out.extend([0xFF, marker]);
            out.extend((body.len() as u16 + 2).to_be_bytes());
            out.extend_from_slice(body);
        };
        let mut out = vec![0xFF, 0xD8];
        segment(&mut out, 0xE1, exif);
        // One table of quantisers, all 8: a block's first term is its level less 128.
        segment(&mut out, 0xDB, &[[0u8].as_slice(), &[8; 64]].concat());
        let (w, h) = ((wide * 8) as u16, (high * 8) as u16);
        let [a, b] = h.to_be_bytes();
        let [c, d] = w.to_be_bytes();
        segment(&mut out, 0xC0, &[8, a, b, c, d, 1, 1, 0x11, 0]);
        // Sizes 0 to 8 as 4-bit codes; "end of block" as the one bit 0.
        let mut dc = vec![0x00, 0, 0, 0, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        dc.extend(0..9);
        segment(&mut out, 0xC4, &dc);
        segment(&mut out, 0xC4, &[0x10, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        segment(&mut out, 0xDA, &[1, 1, 0x00, 0, 63, 0]);
        let (mut bits, mut count, mut last) = (0u64, 0, 0i32);
        let mut put = |out: &mut Vec<u8>, value: u32, n: u32| {
            bits = bits << n | u64::from(value);
            count += n;
            while count >= 8 {
                count -= 8;
                let byte = (bits >> count) as u8;
                out.push(byte);
                if byte == 0xFF {
                    out.push(0);
                }
            }
        };
        for &level in levels {
            let diff = i32::from(level) - 128 - last;
            last += diff;
            let size = 32 - diff.unsigned_abs().leading_zeros();
            put(&mut out, size, 4);
            put(&mut out, (if diff < 0 { diff + (1 << size) - 1 } else { diff }) as u32, size);
            put(&mut out, 0, 1);
        }
        put(&mut out, 0x7F, 7);
        out.extend([0xFF, 0xD9]);
        out
    }

    fn says(little: bool, orientation: u16) -> Vec<u8> {
        let short = |v: u16| if little { v.to_le_bytes() } else { v.to_be_bytes() };
        let long = |v: u32| if little { v.to_le_bytes() } else { v.to_be_bytes() };
        let mut t = b"Exif\0\0".to_vec();
        t.extend_from_slice(if little { b"II" } else { b"MM" });
        t.extend(short(42));
        t.extend(long(8));
        t.extend(short(1));
        t.extend(short(super::ORIENTATION));
        t.extend(short(super::SHORT));
        t.extend(long(1));
        t.extend(short(orientation));
        t.extend([0, 0, 0, 0, 0, 0]);
        t
    }

    /// The blocks of a decoded picture, by their middles, as rows of letters.
    fn blocks(file: &[u8]) -> String {
        let p = decode_file(file).unwrap();
        let [w, h] = p.size;
        let row = |y: usize| {
            (0..w / 8)
                .map(|x| {
                    let v = p.rgba[((y * 8 + 4) * w + x * 8 + 4) * 4];
                    char::from(b'a' + ((usize::from(v) + 20) / 40 - 1) as u8)
                })
                .collect::<String>()
        };
        (0..h / 8).map(row).collect::<Vec<_>>().join(" ")
    }

    const LEVELS: [u8; 6] = [40, 80, 120, 160, 200, 240];

    #[test]
    fn a_jpeg_stands_as_its_orientation_says() {
        // Stored as "ab cd ef".
        let want = ["ab cd ef", "ba dc fe", "fe dc ba", "ef cd ab", "ace bdf", "eca fdb", "fdb eca", "bdf ace"];
        for (i, want) in want.iter().enumerate() {
            for little in [true, false] {
                let file = jpeg(2, &LEVELS, &says(little, i as u16 + 1));
                assert_eq!(blocks(&file), *want, "orientation {}", i + 1);
            }
        }
    }

    #[test]
    fn exif_that_can_t_be_read_leaves_the_picture_as_stored() {
        let sound = says(true, 6);
        let mut bad = vec![says(true, 0), says(true, 9), sound[..12].to_vec(), b"Exif\0\0XX".to_vec(), Vec::new()];
        // A directory beyond the end, and one claiming more entries than there are.
        let mut far = sound.clone();
        far[10..14].copy_from_slice(&u32::MAX.to_le_bytes());
        let mut many = says(true, 1);
        many[14..16].copy_from_slice(&u16::MAX.to_le_bytes());
        many[16] = 0;
        bad.extend([far, many]);
        for exif in bad {
            assert_eq!(blocks(&jpeg(2, &LEVELS, &exif)), "ab cd ef", "{exif:?}");
        }
    }
}
