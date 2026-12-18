//! Pure-Rust SHA-256 / HMAC-SHA256 digests, valid 180x180 & 512x512 home-screen PNG
//! icons, and web-app manifest JSON for Phone Remote installation.

use std::sync::OnceLock;

#[rustfmt::skip]
#[allow(clippy::unreadable_literal)]
const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Pure-Rust SHA-256 digest (RFC 6234).
#[must_use]
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h = [
        0x6a09_e667_u32,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];
    let mut p = data.to_vec();
    p.push(0x80);
    while (p.len() % 64) != 56 {
        p.push(0);
    }
    p.extend_from_slice(&(data.len() as u64).wrapping_mul(8).to_be_bytes());
    for c in p.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([c[i * 4], c[i * 4 + 1], c[i * 4 + 2], c[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut cc, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let t1 = hh
                .wrapping_add(e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25))
                .wrapping_add((e & f) ^ ((!e) & g))
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let t2 = (a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22))
                .wrapping_add((a & b) ^ (a & cc) ^ (b & cc));
            (hh, g, f, e, d, cc, b, a) =
                (g, f, e, d.wrapping_add(t1), cc, b, a, t1.wrapping_add(t2));
        }
        for (slot, delta) in h.iter_mut().zip([a, b, cc, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(delta);
        }
    }
    let mut out = [0u8; 32];
    for (i, w) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&w.to_be_bytes());
    }
    out
}

/// Pure-Rust HMAC-SHA256 (RFC 2104).
#[must_use]
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut bk = [0u8; 64];
    if key.len() > 64 {
        bk[..32].copy_from_slice(&sha256(key));
    } else {
        bk[..key.len()].copy_from_slice(key);
    }
    let (mut inner, mut outer) = (Vec::with_capacity(64 + data.len()), Vec::with_capacity(96));
    for b in bk {
        inner.push(b ^ 0x36);
        outer.push(b ^ 0x5c);
    }
    inner.extend_from_slice(data);
    outer.extend_from_slice(&sha256(&inner));
    sha256(&outer)
}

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
