//! Decodes a scan's photos from one raw file with the scan's own decoder, to try drawn or saved
//! photos against it without a projector.
//!
//! In: five little-endian `u32` (camera width, height, projector width, height, 1 for a careful
//! scan), then every photo as 8-bit grey in the order [`GrayCode::frames`] shows them. Out: a line
//! of text, and `<file>.out` with five `f32` a camera pixel: projector x, y (NaN when unread),
//! band, white and black as the decoder keeps them.

#![allow(clippy::print_stdout, clippy::print_stderr)]
use lumap_vision::graycode::{DecodeSettings, Decoder, GrayCode};
use lumap_vision::Gray;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("say which file holds the photos")?;
    let bytes = std::fs::read(&path)?;
    let word = |i: usize| -> Option<u32> {
        let b = bytes.get(i * 4..i * 4 + 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let (Some(cw), Some(ch), Some(pw), Some(ph), Some(careful)) =
        (word(0), word(1), word(2), word(3), word(4))
    else {
        return Err("the file is too short".into());
    };
    let (code, settings) = if careful == 1 {
        (
            lumap_vision::careful::code(pw, ph),
            lumap_vision::careful::settings(),
        )
    } else {
        (GrayCode::new(pw, ph), DecodeSettings::default())
    };
    let size = cw as usize * ch as usize;
    let mut decoder = Decoder::new(&code, cw, ch);
    for (i, data) in bytes[20..].chunks_exact(size).enumerate() {
        decoder.add(
            i,
            &Gray {
                width: cw,
                height: ch,
                data: data.to_vec(),
            },
        );
    }
    if !decoder.is_complete() {
        return Err(format!("the code needs {} photos", code.frames().len()).into());
    }
    let light = {
        let photo = |i: usize| Gray {
            width: cw,
            height: ch,
            data: bytes[20 + i * size..20 + (i + 1) * size].to_vec(),
        };
        let (white, black) = (photo(0), photo(1));
        let framing = lumap_vision::framing::check(&white, &black);
        println!("framing {:?}", framing.problems);
        lumap_vision::careful::judge(&white, &black)
    };
    let scan = decoder.finish(&settings);
    println!(
        "careful asked {} | anchor {:.3} spread {:.3} fallback {} noise {:.2} valid {:.3}",
        light.needs_care(),
        scan.exposure.anchor_fraction,
        scan.exposure.spread,
        scan.exposure.fallback,
        scan.noise,
        scan.stats.valid_fraction
    );
    println!("gains {:?}", scan.exposure.gains);
    let mut out = Vec::with_capacity(size * 20);
    for i in 0..size {
        let [x, y] = scan.correspondence.proj[i];
        for v in [
            x,
            y,
            f32::from(scan.correspondence.band(i)),
            f32::from(scan.white.data[i]),
            f32::from(scan.black.data[i]),
        ] {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    std::fs::write(format!("{path}.out"), out)?;
    Ok(())
}
