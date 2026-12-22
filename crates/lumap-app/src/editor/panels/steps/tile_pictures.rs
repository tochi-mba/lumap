//! The pictures of the Light tiles: the light itself, drawn small.

use super::content::{Tile, SOLID_PRESETS};
use eframe::egui;
use lumap_sources::solid_soft::{render_soft_solid, SolidLightSettings};
use lumap_sources::Frame;

const SIZE: (u32, u32) = (96, 54);
/// The warm white Hidden Strip Lights starts with.
const STRIP: [f32; 3] = [1.0, 0.82, 0.58];

/// What the tile of light `tile` shows: the solid as a surface would show it, or a glow round a
/// dark shelf for Hidden Strip Lights.
fn picture(tile: &Tile) -> Frame {
    let (w, h) = SIZE;
    let (color, settings) = match tile {
        Tile::HiddenStrip => return strip(),
        Tile::SolidLight(i) => SOLID_PRESETS.get(*i).map_or_else(
            || ([1.0; 4], SolidLightSettings::default()),
            |&(_, _, color, warmth_k, soft_edge_pct)| {
                let settings = SolidLightSettings {
                    warmth_k,
                    soft_edge_pct,
                };
                (color, settings)
            },
        ),
        _ => ([1.0; 4], SolidLightSettings::default()),
    };
    render_soft_solid(color, settings, w, h)
}

/// A shelf that stays dark, with light spilling out from behind it.
fn strip() -> Frame {
    let (w, h) = SIZE;
    let middle = (w as f32 / 2.0, h as f32 / 2.0);
    let shelf = (30.0, 6.0);
    let reach = 18.0;
    Frame::from_fn(w, h, |x, y| {
        let dx = ((x as f32 + 0.5 - middle.0).abs() - shelf.0).max(0.0);
        let dy = ((y as f32 + 0.5 - middle.1).abs() - shelf.1).max(0.0);
        let away = dx.hypot(dy);
        let light = if away > 0.0 {
            (1.0 - away / reach).max(0.0).powi(2)
        } else {
            0.0
        };
        let lit = STRIP.map(|c| (c * light * 255.0).round() as u8);
        [lit[0], lit[1], lit[2], 255]
    })
}

/// The picture of light `tile` as a texture, made once, with its size.
pub(super) fn light(ctx: &egui::Context, tile: &Tile) -> (egui::TextureId, (u32, u32)) {
    let memory = egui::Id::unique(("light-tile", super::library_list::name_of(tile)));
    if let Some(kept) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(memory)) {
        return (kept.id(), SIZE);
    }
    let frame = picture(tile);
    let size = [frame.width as usize, frame.height as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, &frame.rgba);
    let made = ctx.load_texture("light-tile", image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(memory, made.clone()));
    (made.id(), SIZE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_light_has_a_lit_picture_of_its_own() {
        let mut tiles = vec![Tile::White, Tile::HiddenStrip];
        tiles.extend((0..SOLID_PRESETS.len()).map(Tile::SolidLight));
        let pictures: Vec<Frame> = tiles.iter().map(picture).collect();
        for (i, (tile, a)) in tiles.iter().zip(&pictures).enumerate() {
            let lit = lumap_sources::showcase::lit_pixels(a);
            assert!(lit * 5 > a.rgba.len() / 4, "{tile:?}: {lit} pixels lit");
            for (other, b) in tiles.iter().zip(&pictures).skip(i + 1) {
                assert!(a.rgba != b.rgba, "{tile:?} and {other:?} look the same");
            }
        }
        // The shelf itself stays dark.
        let strip = picture(&Tile::HiddenStrip);
        assert_eq!(strip.pixel(48, 27), [0, 0, 0, 255]);
    }
}
