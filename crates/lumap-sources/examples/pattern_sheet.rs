//! Writes every Set up card as PNG files, to look at: `pattern_sheet <folder>`.

use lumap_sources::cards::{draw, preview, Card, Place};
use lumap_sources::Frame;
use std::path::Path;
use std::time::Instant;

fn save(frame: Frame, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let image = image::RgbaImage::from_raw(frame.width, frame.height, frame.rgba)
        .ok_or("a frame of the wrong length")?;
    image.save(path)?;
    Ok(())
}

#[allow(clippy::print_stdout)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = std::env::args().nth(1).ok_or("give a folder")?;
    let folder = Path::new(&folder);
    std::fs::create_dir_all(folder)?;
    let places = [
        (1920, 1080, None),
        (1024, 768, None),
        (400, 1000, Some("door")),
        (1000, 300, Some("shelf")),
        (220, 180, Some("mug")),
        (3840, 2160, None),
    ];
    for card in Card::ALL {
        for (width, height, surface) in places {
            let place = Place {
                projector: "left",
                surface,
                width,
                height,
            };
            let began = Instant::now();
            let frame = draw(card, &place);
            println!("{card:?} {width}x{height}: {:?}", began.elapsed());
            save(
                frame,
                &folder.join(format!("{card:?}-{width}x{height}.png")),
            )?;
        }
        save(
            preview(card, 320, 180),
            &folder.join(format!("{card:?}-tile.png")),
        )?;
    }
    Ok(())
}
