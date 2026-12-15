//! What a camera's JPEG is made of, for the log: its size, how it is coded, whether it ends
//! itself, and how much of the picture its data really covers.
//!
//! A decoder does not say. Given a picture whose data stops early, the one lumap uses fills the
//! rest: flat grey when the bytes run out, and a fine pattern when an end marker comes first,
//! because it then reads zeros for ever and every block left decodes to the same few
//! coefficients. Neither can be told from what a camera might send, so this counts the blocks.

use std::fmt;

/// What was found in one JPEG. Nothing here is part of the picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct JpegFacts {
    /// Its length in bytes.
    pub bytes: usize,
    /// Width and height from its frame header.
    pub size: (u16, u16),
    /// Each component's sampling, across and down.
    pub sampling: Vec<(u8, u8)>,
    /// Coding units between restart markers; 0 for none.
    pub restart_interval: u16,
    /// It has an end marker of its own after its data.
    pub own_end: bool,
    /// Bytes after that marker.
    pub after_end: usize,
    /// Coding units (blocks of 16 by 16 pixels at 2x2 sampling) its data holds.
    pub units: usize,
    /// Coding units the picture takes.
    pub units_needed: usize,
    /// Rows of coding units in the picture.
    pub unit_rows: usize,
}

impl JpegFacts {
    /// True when its data covers the whole picture.
    #[must_use]
    pub fn whole(&self) -> bool {
        self.units >= self.units_needed
    }
}

impl fmt::Display for JpegFacts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} bytes, {}x{}, sampling",
            self.bytes, self.size.0, self.size.1
        )?;
        for (h, v) in &self.sampling {
            write!(f, " {h}x{v}")?;
        }
        write!(
            f,
            ", restart interval {}, {}, {} of {} blocks in {} rows coded ({})",
            self.restart_interval,
            if self.own_end {
                format!("its own end marker with {} bytes after it", self.after_end)
            } else {
                "no end marker of its own".to_string()
            },
            self.units,
            self.units_needed,
            self.unit_rows,
            if self.whole() {
                "a full scan"
            } else {
                "CUT SHORT"
            }
        )
    }
}

/// One Huffman table: for each code length, its first code, how many there are, and where their
/// symbols start.
#[derive(Clone, Default)]
struct Huffman {
    counts: [u16; 17],
    symbols: Vec<u8>,
}

/// The scan's data, a bit at a time.
struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    byte: u8,
    left: u8,
}

impl Bits<'_> {
    /// The next bit, or `None` at a marker or the end of the bytes.
    fn bit(&mut self) -> Option<u8> {
        if self.left == 0 {
            let byte = *self.data.get(self.at)?;
            if byte == 0xFF {
                if *self.data.get(self.at + 1)? != 0 {
                    return None;
                }
                self.at += 1;
            }
            self.at += 1;
            self.byte = byte;
            self.left = 8;
        }
        self.left -= 1;
        Some((self.byte >> self.left) & 1)
    }

    fn skip(&mut self, bits: u8) -> Option<()> {
        (0..bits).try_for_each(|_| self.bit().map(|_| ()))
    }

    fn symbol(&mut self, table: &Huffman) -> Option<u8> {
        let (mut code, mut first, mut index) = (0u32, 0u32, 0usize);
        for count in &table.counts[1..] {
            code |= u32::from(self.bit()?);
            let count = u32::from(*count);
            if code.wrapping_sub(first) < count {
                return table.symbols.get(index + (code - first) as usize).copied();
            }
            index += count as usize;
            first = (first + count) << 1;
            code <<= 1;
        }
        None
    }

    /// Reads past one 8 by 8 block.
    fn block(&mut self, dc: &Huffman, ac: &Huffman) -> Option<()> {
        let size = self.symbol(dc)?;
        self.skip(size)?;
        let mut k = 1u8;
        while k < 64 {
            let symbol = self.symbol(ac)?;
            let (run, size) = (symbol >> 4, symbol & 0x0F);
            if size == 0 && run < 15 {
                break;
            }
            self.skip(size)?;
            k += run + 1;
        }
        Some(())
    }

    /// Goes past a restart marker. `None` when something else is there.
    fn restart(&mut self) -> Option<()> {
        self.left = 0;
        if *self.data.get(self.at)? == 0xFF && matches!(self.data.get(self.at + 1)?, 0xD0..=0xD7) {
            self.at += 2;
            return Some(());
        }
        None
    }
}

/// One component: its id, its sampling, and its DC and AC tables.
struct Component {
    id: u8,
    sampling: (u8, u8),
    tables: (usize, usize),
}

fn be(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]))
}

fn read_tables(mut segment: &[u8], dc: &mut [Huffman; 4], ac: &mut [Huffman; 4]) -> Option<()> {
    while segment.len() >= 17 {
        let mut table = Huffman::default();
        for (count, byte) in table.counts[1..].iter_mut().zip(&segment[1..17]) {
            *count = u16::from(*byte);
        }
        let total: usize = table.counts.iter().map(|c| usize::from(*c)).sum();
        table.symbols = segment.get(17..17 + total)?.to_vec();
        let slot = usize::from(segment[0] & 3);
        if segment[0] >> 4 == 0 {
            dc[slot] = table;
        } else {
            ac[slot] = table;
        }
        segment = &segment[17 + total..];
    }
    Some(())
}

/// Reads `jpeg`'s headers and counts the coding units its data holds. `None` for anything but a
/// baseline JPEG in one scan, which is all a camera like this sends.
#[must_use]
pub(super) fn read(jpeg: &[u8]) -> Option<JpegFacts> {
    let mut dc: [Huffman; 4] = Default::default();
    let mut ac: [Huffman; 4] = Default::default();
    let mut components: Vec<Component> = Vec::new();
    let (mut size, mut restart_interval) = ((0u16, 0u16), 0u16);
    let mut at = 2;
    let scan = loop {
        if *jpeg.get(at)? != 0xFF {
            return None;
        }
        let marker = *jpeg.get(at + 1)?;
        let length = usize::from(be(jpeg, at + 2)?);
        let segment = jpeg.get(at + 4..at + 2 + length)?;
        match marker {
            0xC4 => read_tables(segment, &mut dc, &mut ac)?,
            0xC0 | 0xC1 => {
                size = (be(segment, 3)?, be(segment, 1)?);
                components = segment
                    .get(6..)?
                    .chunks_exact(3)
                    .map(|c| Component {
                        id: c[0],
                        sampling: (c[1] >> 4, c[1] & 0x0F),
                        tables: (0, 0),
                    })
                    .collect();
            }
            // Every other kind of frame: progressive, arithmetic, lossless.
            0xC2..=0xCF => return None,
            0xDD => restart_interval = be(segment, 0)?,
            0xDA => {
                for pair in segment.get(1..1 + 2 * components.len())?.chunks_exact(2) {
                    let component = components.iter_mut().find(|c| c.id == pair[0])?;
                    component.tables = (usize::from(pair[1] >> 4) & 3, usize::from(pair[1]) & 3);
                }
                break at + 2 + length;
            }
            _ => {}
        }
        at += 2 + length;
    };
    let across = components.iter().map(|c| c.sampling.0).max()?.max(1);
    let down = components.iter().map(|c| c.sampling.1).max()?.max(1);
    let columns = usize::from(size.0).div_ceil(8 * usize::from(across));
    let unit_rows = usize::from(size.1).div_ceil(8 * usize::from(down));
    let units_needed = columns * unit_rows;
    let mut bits = Bits {
        data: &jpeg[scan..],
        at: 0,
        byte: 0,
        left: 0,
    };
    let mut units = 0;
    'scan: while units < units_needed {
        let every = usize::from(restart_interval);
        if every > 0 && units > 0 && units.is_multiple_of(every) && bits.restart().is_none() {
            break;
        }
        for c in &components {
            for _ in 0..u16::from(c.sampling.0) * u16::from(c.sampling.1) {
                if bits.block(&dc[c.tables.0], &ac[c.tables.1]).is_none() {
                    break 'scan;
                }
            }
        }
        units += 1;
    }
    // Inside the data 0xFF is always followed by 0 or a restart marker, so the first end marker
    // after its start is the picture's.
    let end = jpeg[scan..].windows(2).position(|w| w == [0xFF, 0xD9]);
    Some(JpegFacts {
        bytes: jpeg.len(),
        size,
        sampling: components.iter().map(|c| c.sampling).collect(),
        restart_interval,
        own_end: end.is_some(),
        after_end: end.map_or(0, |e| jpeg.len() - scan - e - 2),
        units,
        units_needed,
        unit_rows,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use image::codecs::jpeg::JpegEncoder;

    fn jpeg() -> Vec<u8> {
        let picture = image::RgbImage::from_fn(640, 360, |x, y| {
            image::Rgb([(x * 7 + y) as u8, (y * 5) as u8, (x ^ y) as u8])
        });
        let mut out = Vec::new();
        JpegEncoder::new_with_quality(&mut out, 70)
            .encode_image(&picture)
            .unwrap();
        out
    }

    #[test]
    fn a_whole_picture_is_told_from_one_cut_short() {
        let whole = jpeg();
        let facts = read(&whole).unwrap();
        assert_eq!(facts.size, (640, 360));
        assert_eq!(facts.bytes, whole.len());
        assert!(facts.own_end && facts.whole(), "{facts}");
        assert_eq!(facts.after_end, 0);
        assert!(facts.to_string().ends_with("(a full scan)"), "{facts}");

        // Its last tenth missing, and an end marker put on it all the same.
        let mut cut = whole[..whole.len() * 9 / 10].to_vec();
        let facts = read(&cut).unwrap();
        assert!(!facts.own_end && !facts.whole(), "{facts}");
        cut.extend_from_slice(&[0xFF, 0xD9, 0, 0]);
        let facts = read(&cut).unwrap();
        assert!(facts.own_end && !facts.whole(), "{facts}");
        assert_eq!(facts.after_end, 2);
        assert!(facts.units > facts.units_needed / 2, "{facts}");
        assert!(facts.to_string().contains("CUT SHORT"));
    }

    #[test]
    fn what_is_no_baseline_jpeg_is_left_alone() {
        assert_eq!(read(b""), None);
        assert_eq!(read(b"\xff\xd8\xff"), None);
        assert_eq!(read(&[0u8; 64]), None);
    }
}
