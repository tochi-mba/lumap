//! Whether a film's file was cut off: a copy or a download that stopped.
//!
//! ffmpeg plays such a film to where it breaks and ends as if all was well, or, looping, goes
//! back to the start without a word. So the file is asked: MP4, MOV, Matroska and WebM files
//! say how long their pictures are in bytes, and one that is shorter than that is not whole.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// The parts an MP4 or MOV file that was finished is made of. One in pieces (`moof`) is made to
/// be cut anywhere, as a recording is that stops when the power goes, so it is not judged.
const PARTS: [&[u8]; 9] = [
    b"ftyp", b"moov", b"mdat", b"wide", b"free", b"skip", b"uuid", b"meta", b"udta",
];
/// More parts than any finished film has.
const MOST_PARTS: usize = 64;
/// How much of a Matroska file is read: its first number stands well within it.
const MATROSKA_START: u64 = 256;

/// True when the file at `path` ends before the pictures it says it has. A few small reads.
/// False for a file it cannot read and for the kinds it does not know.
pub(super) fn cut_off(path: &Path) -> bool {
    let look = || -> std::io::Result<bool> {
        let mut file = File::open(path)?;
        let length = file.metadata()?.len();
        let mut start = Vec::new();
        (&mut file).take(MATROSKA_START).read_to_end(&mut start)?;
        match matroska(&start, length) {
            Some(cut) => Ok(cut),
            None => mp4(&mut file, length),
        }
    };
    look().unwrap_or(false)
}

/// Walks the parts of an MP4 or MOV file `length` bytes long: each says how long it is.
fn mp4(file: &mut (impl Read + Seek), length: u64) -> std::io::Result<bool> {
    let mut at = 0u64;
    for _ in 0..MOST_PARTS {
        if at.saturating_add(8) > length {
            return Ok(false);
        }
        file.seek(SeekFrom::Start(at))?;
        let mut head = [0u8; 8];
        file.read_exact(&mut head)?;
        let [a, b, c, d, kind @ ..] = head;
        if !PARTS.contains(&kind.as_slice()) {
            return Ok(false);
        }
        let size = match u32::from_be_bytes([a, b, c, d]) {
            1 => {
                let mut large = [0u8; 8];
                file.read_exact(&mut large)?;
                u64::from_be_bytes(large)
            }
            small => u64::from(small),
        };
        // 0 is "to the end of the file", and less than its own head is nonsense.
        if size < 8 {
            return Ok(false);
        }
        let end = at.saturating_add(size);
        if end > length {
            return Ok(kind == *b"mdat");
        }
        at = end;
    }
    Ok(false)
}

/// Whether a Matroska or WebM file `length` bytes long that begins with `start` is cut off;
/// `None` when it is another kind of file, or does not say how long it is.
fn matroska(start: &[u8], length: u64) -> Option<bool> {
    let head = start.strip_prefix(b"\x1a\x45\xdf\xa3")?;
    let (size, digits) = number(head)?;
    let after = head.get(digits.checked_add(usize::try_from(size?).ok()?)?..)?;
    let segment = after.strip_prefix(b"\x18\x53\x80\x67")?;
    let (size, digits) = number(segment)?;
    let begins = (start.len() - segment.len() + digits) as u64;
    Some(begins.checked_add(size?)? > length)
}

/// The number `bytes` begins with, as Matroska writes sizes, and how many bytes it takes. The
/// number is `None` when it stands for "not known", as in a live recording.
fn number(bytes: &[u8]) -> Option<(Option<u64>, usize)> {
    let digits = bytes.first()?.leading_zeros() as usize + 1;
    if digits > 8 {
        return None;
    }
    let all = bytes
        .get(..digits)?
        .iter()
        .fold(0u64, |n, b| (n << 8) | u64::from(*b));
    let unknown = (1u64 << (7 * digits)) - 1;
    let value = all & unknown;
    Some(((value != unknown).then_some(value), digits))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn part(kind: &[u8; 4], says: u32, bytes: usize) -> Vec<u8> {
        let mut out = says.to_be_bytes().to_vec();
        out.extend(kind);
        out.resize(8 + bytes, 7);
        out
    }

    fn judged(bytes: &[u8]) -> bool {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("film");
        std::fs::write(&path, bytes).unwrap();
        cut_off(&path)
    }

    #[test]
    fn an_mp4_whose_pictures_are_not_all_there_is_cut_off() {
        let start = [part(b"ftyp", 16, 8), part(b"moov", 20, 12)].concat();
        let film = |says, bytes| [start.clone(), part(b"mdat", says, bytes)].concat();
        assert!(!judged(&film(108, 100)));
        assert!(judged(&film(108, 99)));
        // Pictures that go to the end of the file, whatever that is.
        assert!(!judged(&film(0, 100)));
        // A long film writes its length in eight bytes.
        let large = |says: u64| {
            let mut mdat = part(b"mdat", 1, 0);
            mdat.extend(says.to_be_bytes());
            mdat.resize(116, 7);
            [start.clone(), mdat].concat()
        };
        assert!(!judged(&large(116)));
        assert!(judged(&large(5_000_000_000)));
        // What comes after the pictures is not missed, nor is something added to the end.
        assert!(!judged(&[film(108, 100), part(b"free", 900, 0)].concat()));
        assert!(!judged(&[film(108, 100), vec![0xff; 40]].concat()));
    }

    #[test]
    fn a_recording_in_pieces_and_another_kind_of_file_are_not_judged() {
        let pieces = [
            part(b"ftyp", 16, 8),
            part(b"moov", 20, 12),
            part(b"moof", 16, 8),
            part(b"mdat", 500, 9),
        ];
        assert!(!judged(&pieces.concat()));
        assert!(!judged(b""));
        assert!(!judged(b"not really a film"));
        assert!(!cut_off(Path::new("/nowhere/film.mp4")));
    }

    #[test]
    fn a_matroska_film_shorter_than_it_says_is_cut_off() {
        // A head of three bytes, then a segment whose length is written in eight.
        let film = |size: [u8; 8], bytes: usize| {
            let mut out = vec![0x1a, 0x45, 0xdf, 0xa3, 0x83, 1, 2, 3];
            out.extend([0x18, 0x53, 0x80, 0x67]);
            out.extend(size);
            out.resize(20 + bytes, 7);
            out
        };
        let says_300 = [1, 0, 0, 0, 0, 0, 1, 44];
        assert!(!judged(&film(says_300, 300)));
        assert!(judged(&film(says_300, 299)));
        // A live recording does not know its length.
        let unknown = [1, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff];
        assert!(!judged(&film(unknown, 10)));
        assert_eq!(number(&[0x81]), Some((Some(1), 1)));
        assert_eq!(number(&[0x40, 2]), Some((Some(2), 2)));
        assert_eq!(number(&[0xff]), Some((None, 1)));
        assert_eq!(number(&[0]), None);
        assert_eq!(number(&[0x40]), None);
    }
}
