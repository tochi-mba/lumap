//! A web link cast onto a surface shows as a QR code to point a phone at, not as bare text.

use lumap_control::web::cast::cast_upload_dir;
use lumap_control::web::qr_modules;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

/// Pixels each dot of the code is wide, so it stays sharp on a wall.
const DOT: u32 = 12;
/// Dots of white around it; a reader needs four.
const QUIET: u32 = 4;

/// The picture of `link` as a QR code, written beside the other casts. `None` when the link is
/// too long for a code or the picture could not be written.
pub(super) fn qr_picture(link: &str) -> Option<PathBuf> {
    let (dots, dark) = qr_modules(link)?;
    let dots = u32::try_from(dots).ok()?;
    let side = (dots + 2 * QUIET) * DOT;
    let picture = image::RgbaImage::from_fn(side, side, |x, y| {
        let dot = |v: u32| (v / DOT).checked_sub(QUIET).filter(|d| *d < dots);
        let on = match (dot(x), dot(y)) {
            (Some(col), Some(row)) => dark.get((row * dots + col) as usize) == Some(&true),
            _ => false,
        };
        image::Rgba(if on { [0, 0, 0, 255] } else { [255; 4] })
    });
    let png = super::companion_view::encode_png(&picture).ok()?;
    // Named by what is in it, and by nothing that says what the link is.
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    link.hash(&mut hasher);
    let name = hasher.finish();
    let dir = cast_upload_dir();
    let path = dir.join(format!("link-{name:016x}.png"));
    // The picture is the link: for this user alone, like the uploads beside it.
    lumap_control::uploads::write_private(&path, &png).ok()?;
    Some(path)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_link_becomes_a_picture_with_a_white_edge_and_the_corner_mark() {
        let path = qr_picture("https://example.com/menu").unwrap();
        assert!(!path.to_string_lossy().contains("example"));
        let picture = image::open(&path).unwrap().to_rgba8();
        assert_eq!(picture.width(), picture.height());
        assert_eq!(picture.get_pixel(0, 0).0, [255; 4]);
        let first = QUIET * DOT + DOT / 2;
        assert_eq!(picture.get_pixel(first, first).0, [0, 0, 0, 255]);
        assert_eq!(qr_picture(&"x".repeat(10_000)), None);
    }
}
