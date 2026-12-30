//! Pure-Rust SHA-256 / HMAC-SHA256 digests, valid 180x180 & 512x512 home-screen PNG
//! icons, and web-app manifest JSON for Phone Remote installation.

use std::sync::OnceLock;

pub use lumap_core::crypto::{hmac_sha256, sha256};

/// Cached 180x180 PNG bytes for `/apple-touch-icon.png`.
#[must_use]
pub fn apple_touch_icon_png() -> &'static [u8] {
    static ICON: OnceLock<Vec<u8>> = OnceLock::new();
    ICON.get_or_init(|| generate_home_icon_png(180))
}

/// Cached 512x512 PNG bytes for `/icon-512.png`.
#[must_use]
pub fn manifest_icon_512_png() -> &'static [u8] {
    static ICON: OnceLock<Vec<u8>> = OnceLock::new();
    ICON.get_or_init(|| generate_home_icon_png(512))
}

/// Web app manifest JSON referencing both SVG and 180/512 PNG home-screen icons.
#[must_use]
pub fn manifest_json() -> &'static str {
    r##"{"name":"lumap remote","short_name":"lumap","description":"Run a lumap show from a phone on the same Wi-Fi.","start_url":"/","scope":"/","display":"standalone","orientation":"portrait","background_color":"#080a09","theme_color":"#080a09","icons":[{"src":"/icon.svg","sizes":"any","type":"image/svg+xml","purpose":"any"},{"src":"/apple-touch-icon.png","sizes":"180x180","type":"image/png","purpose":"any"},{"src":"/icon-512.png","sizes":"512x512","type":"image/png","purpose":"any maskable"}]}"##
}

/// Generates a valid RGBA PNG icon of `size x size` pixels (dark studio background + `#d7ff3f` mark).
#[must_use]
pub fn generate_home_icon_png(size: u32) -> Vec<u8> {
    let s = size.max(16) as usize;
    let (mut raw, sf) = (Vec::with_capacity(s * (1 + s * 4)), s as f32);
    for y in 0..s {
        raw.push(0);
        let ny = (y as f32 + 0.5) / sf;
        for x in 0..s {
            let nx = (x as f32 + 0.5) / sf;
            let lit = ((0.28..=0.72).contains(&ny)
                && (nx - 0.5).abs() <= 0.10 + (ny - 0.28) * 0.42)
                || (nx - 0.5).hypot(ny - 0.26) <= 0.085;
            let card = (0.12..=0.88).contains(&nx) && (0.12..=0.88).contains(&ny);
            raw.extend_from_slice(&if lit {
                [0xd7, 0xff, 0x3f, 0xff]
            } else if card {
                [0x11, 0x15, 0x12, 0xff]
            } else {
                [0x08, 0x0a, 0x09, 0xff]
            });
        }
    }
    encode_rgba_png(size.max(16), size.max(16), &raw)
}

fn encode_rgba_png(w: u32, h: u32, rows: &[u8]) -> Vec<u8> {
    let mut zlib = vec![0x78, 0x01];
    let chunks: Vec<&[u8]> = rows.chunks(65_535).collect();
    for (i, blk) in chunks.iter().enumerate() {
        zlib.push(u8::from(i + 1 == chunks.len()));
        zlib.extend_from_slice(&(blk.len() as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(blk.len() as u16)).to_le_bytes());
        zlib.extend_from_slice(blk);
    }
    let (mut s1, mut s2) = (1u32, 0u32);
    for &b in rows {
        s1 = (s1 + u32::from(b)) % 65_521;
        s2 = (s2 + s1) % 65_521;
    }
    zlib.extend_from_slice(&((s2 << 16) | s1).to_be_bytes());
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&w.to_be_bytes());
    ihdr[4..8].copy_from_slice(&h.to_be_bytes());
    (ihdr[8], ihdr[9]) = (8, 6);
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    for (kind, data) in [
        (b"IHDR", ihdr.as_slice()),
        (b"IDAT", zlib.as_slice()),
        (b"IEND", &[]),
    ] {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes());
        png.extend_from_slice(kind);
        png.extend_from_slice(data);
        let mut crc = 0xffff_ffff_u32;
        for &b in kind.iter().chain(data.iter()) {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
            }
        }
        png.extend_from_slice(&(!crc).to_be_bytes());
    }
    png
}
