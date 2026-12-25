//! The app's name inside the pictures it exports, so the next export into
//! the same folder knows them for its own and may replace them (the
//! December 2026 review found every second export with PNG or TGA textures
//! refused, S9). A picture changed and saved in another program loses the
//! mark, and is then left alone.
//!
//! - **PNG:** a text part (`tEXt`) called `Software`, which the format has
//!   for this, right after the picture's size.
//! - **TGA:** the format's own note (its *image ID*), after the header.
//!
//! Every program that reads these formats passes over both.

/// What a PNG file starts with.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
/// The name the PNG format gives the text that says which program made it.
const KEY: &[u8] = b"Software\0";
/// Where a PNG's first part (its size, 13 bytes) ends.
const AFTER_SIZE: usize = 8 + 12 + 13;
/// The length of a TGA's header.
const TGA_HEADER: usize = 18;
/// The most bytes of a name kept: a TGA's note holds 255.
const MOST: usize = 200;

/// `picture` (a whole PNG or TGA file without a mark) marked as made by
/// `generator`.
pub(crate) fn marked(picture: Vec<u8>, generator: &str) -> Vec<u8> {
    let name: Vec<u8> = generator
        .bytes()
        .filter(|b| *b >= 0x20)
        .take(MOST)
        .collect();
    if picture.starts_with(PNG) && picture.len() > AFTER_SIZE {
        let mut part = b"tEXt".to_vec();
        part.extend_from_slice(KEY);
        part.extend_from_slice(&name);
        let mut out = picture[..AFTER_SIZE].to_vec();
        out.extend_from_slice(&((part.len() - 4) as u32).to_be_bytes());
        out.extend_from_slice(&part);
        out.extend_from_slice(&check_sum(&part).to_be_bytes());
        out.extend_from_slice(&picture[AFTER_SIZE..]);
        return out;
    }
    if picture.len() > TGA_HEADER && picture[0] == 0 {
        let mut out = picture[..TGA_HEADER].to_vec();
        out[0] = name.len() as u8;
        out.extend_from_slice(&name);
        out.extend_from_slice(&picture[TGA_HEADER..]);
        return out;
    }
    picture
}

/// The mark in the picture whose file starts with `head`: a PNG's
/// `Software` text (before its pixels), or a TGA's note.
pub(crate) fn read(head: &[u8]) -> Option<String> {
    if let Some(mut rest) = head.strip_prefix(PNG) {
        loop {
            let length = u32::from_be_bytes(rest.get(..4)?.try_into().ok()?) as usize;
            let kind = rest.get(4..8)?;
            let body = rest.get(8..)?.get(..length)?;
            if kind == b"tEXt"
                && let Some(name) = body.strip_prefix(KEY)
            {
                return Some(String::from_utf8_lossy(name).into_owned());
            }
            if kind == b"IDAT" {
                return None;
            }
            rest = rest.get(8 + length + 4..)?;
        }
    }
    let length = usize::from(*head.first()?);
    let note = head.get(TGA_HEADER..)?.get(..length)?;
    (length > 0).then(|| String::from_utf8_lossy(note).into_owned())
}

/// The check sum the PNG format puts after each part (CRC-32).
fn check_sum(bytes: &[u8]) -> u32 {
    let mut sum = u32::MAX;
    for byte in bytes {
        sum ^= u32::from(*byte);
        for _ in 0..8 {
            sum = (sum >> 1) ^ (0xedb8_8320 & (sum & 1).wrapping_neg());
        }
    }
    !sum
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::textures::{TextureFormat, encode};

    #[test]
    fn a_marked_picture_names_the_app_and_reads_the_same() {
        // The sum PNG files end with, for a part with nothing in it.
        assert_eq!(check_sum(b"IEND"), 0xae42_6082);
        let rgba: Vec<u8> = (0..32 * 32 * 4).map(|i| (i % 251) as u8).collect();
        for format in [TextureFormat::Png, TextureFormat::Tga] {
            let plain = encode(&rgba, 32, format).unwrap();
            assert_eq!(read(&plain), None, "{format:?}");
            let own = marked(plain, "Test Äpp 1.0\n");
            assert_eq!(read(&own).as_deref(), Some("Test Äpp 1.0"), "{format:?}");
            let back = crate::image_file::read_image(&own).unwrap();
            assert_eq!((back.width, back.height), (32, 32));
            assert_eq!(back.rgba, rgba, "{format:?}");
            // A name far too long is cut, never refused.
            let own = marked(encode(&rgba, 32, format).unwrap(), &"x".repeat(9000));
            assert_eq!(read(&own).map(|n| n.len()), Some(MOST));
            assert_eq!(crate::image_file::read_image(&own).unwrap().rgba, rgba);
        }
    }

    #[test]
    fn damaged_and_odd_files_have_no_mark() {
        let rgba = [7u8; 8 * 8 * 4];
        let own = marked(encode(&rgba, 8, TextureFormat::Png).unwrap(), "Test App");
        // Cut short anywhere: no mark, or the whole one, never a crash.
        for end in 0..own.len() {
            assert!(read(&own[..end]).is_none_or(|m| m == "Test App"), "{end}");
        }
        // A part claiming to be longer than the file.
        let mut long = own.clone();
        long[8..12].copy_from_slice(&u32::MAX.to_be_bytes());
        assert_eq!(read(&long), None);
        for bytes in [&b""[..], b"x", b"\xffshort", b"glTF"] {
            assert_eq!(read(bytes), None);
            assert_eq!(marked(bytes.to_vec(), "Test App"), bytes);
        }
    }
}
