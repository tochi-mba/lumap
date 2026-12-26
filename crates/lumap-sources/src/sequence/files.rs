//! Reading a picture file before it is decoded: what it is, and whether all of it is there.

use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

/// Why a JPEG that stops before its end is refused until it finishes copying.
pub(crate) const HALF_COPIED: &str =
    "This photo is not all there yet. lumap will try again when the copy has finished.";

/// The everyday name of a picture format lumap cannot open, when `path` is one: by what the
/// file starts with, and by its name when the file says nothing.
pub(crate) fn unopened_format(path: &Path) -> Option<&'static str> {
    let mut head = Vec::new();
    if let Ok(file) = std::fs::File::open(path) {
        let _ = file.take(64).read_to_end(&mut head);
    }
    format_of_bytes(&head).or_else(|| {
        // The name counts only when the file is not something lumap opens after all.
        let opens = image::guess_format(&head).is_ok_and(|f| f.reading_enabled());
        (!opens).then(|| format_of_name(path)).flatten()
    })
}

fn format_of_bytes(head: &[u8]) -> Option<&'static str> {
    if head.starts_with(b"RIFF") && head.get(8..12).is_some_and(|b| b == b"WEBP") {
        return Some("WebP");
    }
    if head.starts_with(b"II*\0") || head.starts_with(b"MM\0*") {
        return Some("TIFF");
    }
    // Two letters are little to go by; the four empty bytes after the size settle it.
    if head.starts_with(b"BM") && head.get(6..10).is_some_and(|b| b == [0; 4]) {
        return Some("BMP");
    }
    if head.get(4..8).is_none_or(|b| b != b"ftyp") {
        return None;
    }
    // The main brand, then (after a version) the others the file also is.
    let size = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
    let brands = &head[8..size.clamp(8, head.len())];
    let has = |names: &[&[u8; 4]]| {
        brands
            .chunks_exact(4)
            .any(|b| names.iter().any(|n| b == *n))
    };
    if has(&[b"avif", b"avis"]) {
        Some("AVIF")
    } else if has(&[
        b"heic", b"heix", b"hevc", b"heim", b"heis", b"mif1", b"msf1",
    ]) {
        Some("HEIC")
    } else {
        None
    }
}

/// The everyday name of a format lumap cannot open, from a file's ending.
pub(crate) fn format_of_name(path: &Path) -> Option<&'static str> {
    let ending = path.extension()?.to_string_lossy().to_ascii_lowercase();
    Some(match ending.as_str() {
        "heic" | "heif" => "HEIC",
        "webp" => "WebP",
        "tif" | "tiff" => "TIFF",
        "bmp" | "dib" => "BMP",
        "avif" => "AVIF",
        _ => return None,
    })
}

/// The sentence a picture in the format `name` is refused with.
pub(crate) fn cannot_open(name: &str) -> String {
    format!("lumap cannot open {name} pictures yet. Save it as JPEG or PNG and add that.")
}

/// Whether a JPEG file reaches its end mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum JpegEnd {
    /// It does, or the file is not a JPEG. What comes after the mark (a second picture, the
    /// film of a motion photo, padding) does not matter.
    Reached,
    /// It stops before it. The picture is sent from top to bottom, so its last corner shows
    /// whether anything is missing (see [`corner_is_blank`]).
    NoMark,
    /// Part of it is certainly missing: it is sent in passes (progressive) and some are not
    /// there, or it ends in the empty bytes a copy that stopped leaves.
    Missing,
}

/// Follows a JPEG's parts to its end mark, reading the file but decoding nothing.
pub(crate) fn jpeg_end(path: &Path) -> std::io::Result<JpegEnd> {
    let mut file = BufReader::with_capacity(1 << 16, std::fs::File::open(path)?);
    follow_jpeg(&mut file)
}

fn follow_jpeg<R: BufRead + Seek>(file: &mut R) -> std::io::Result<JpegEnd> {
    let mut start = [0u8; 2];
    if file.read_exact(&mut start).is_err() || start != [0xFF, 0xD8] {
        return Ok(JpegEnd::Reached);
    }
    let len = file.seek(SeekFrom::End(0))?;
    file.seek(SeekFrom::Start(2))?;
    let mut in_passes = false;
    loop {
        let Some(mark) = next_mark(file)? else {
            return no_end(file, len, in_passes);
        };
        match mark {
            0xD9 => return Ok(JpegEnd::Reached),
            // Marks that stand alone.
            0x01 | 0xD0..=0xD8 => continue,
            0xC2 | 0xC6 | 0xCA | 0xCE => in_passes = true,
            _ => {}
        }
        let mut size = [0u8; 2];
        if file.read_exact(&mut size).is_err() {
            return no_end(file, len, in_passes);
        }
        let skip = i64::from(u16::from_be_bytes(size)) - 2;
        if skip < 0 {
            // Not a part a JPEG can have: the decoder says what is wrong with it.
            return Ok(JpegEnd::Reached);
        }
        file.seek_relative(skip)?;
        if file.stream_position()? >= len {
            return no_end(file, len, in_passes);
        }
    }
}

/// What a JPEG of `len` bytes with no end mark is.
fn no_end<R: Read + Seek>(file: &mut R, len: u64, in_passes: bool) -> std::io::Result<JpegEnd> {
    // Picture data never holds this many zeros in a row.
    let mut tail = [0u8; 64];
    let zeros = len >= 64 && {
        file.seek(SeekFrom::Start(len - 64))?;
        file.read_exact(&mut tail)?;
        tail == [0; 64]
    };
    Ok(if in_passes || zeros {
        JpegEnd::Missing
    } else {
        JpegEnd::NoMark
    })
}

/// Reads on to the next mark (`FF` and a byte that is neither `00` nor `FF`), over picture data
/// when there is some, and returns that byte; `None` at the end of the file.
fn next_mark<R: BufRead>(file: &mut R) -> std::io::Result<Option<u8>> {
    let mut after_ff = false;
    loop {
        let data = file.fill_buf()?;
        if data.is_empty() {
            return Ok(None);
        }
        let mut used = data.len();
        let mut found = None;
        for (i, &b) in data.iter().enumerate() {
            if after_ff && b != 0 && b != 0xFF {
                (used, found) = (i + 1, Some(b));
                break;
            }
            after_ff = b == 0xFF;
        }
        file.consume(used);
        if found.is_some() {
            return Ok(found);
        }
    }
}

/// True when the last corner of a decoded picture is one flat colour: what a decoder leaves
/// where the data ran out. A few cameras and web cameras leave out the end mark of a JPEG
/// that is otherwise whole; its corner has picture in it, and it opens.
pub(crate) fn corner_is_blank(img: &image::DynamicImage) -> bool {
    use image::GenericImageView;
    let (w, h) = img.dimensions();
    let (cw, ch) = (w.min(32), h.min(8));
    let first = img.get_pixel(w - cw, h - ch);
    (h - ch..h).all(|y| (w - cw..w).all(|x| img.get_pixel(x, y) == first))
}
