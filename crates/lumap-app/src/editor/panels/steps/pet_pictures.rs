//! Small pictures of pets, drawn by the same code that puts them on the wall, for tiles and
//! buttons. A picture that moves is drawn a dozen times a second while it can be seen; one that
//! stands still is drawn once.

use eframe::egui::{self, Color32, ColorImage, Id, Pos2, Rect, TextureHandle, TextureOptions};
use lumap_core::pet::PetConfig;
use lumap_sources::pet_draw::portrait;
use std::time::Duration;

/// Pictures a second a moving one is drawn at.
const FPS: f64 = 12.0;
/// The moment a still one is drawn at: eyes open, looking out.
const STILL: f64 = 4.0;

/// What a kept picture shows: its pet, its size and which twelfth of a second it is.
#[derive(Clone)]
struct Kept {
    pet: PetConfig,
    size: [u32; 2],
    slot: i64,
    texture: TextureHandle,
}

/// Draws `pet` in `rect`, moving when `moves`.
pub fn paint(painter: &egui::Painter, rect: Rect, pet: &PetConfig, moves: bool) {
    let ctx = painter.ctx();
    let side = |v: f32| (v * ctx.pixels_per_point()).round().clamp(16.0, 512.0) as u32;
    let size = [side(rect.width()), side(rect.height())];
    let slot = if moves {
        (ctx.input(|i| i.time) * FPS) as i64
    } else {
        -1
    };
    let place = [rect.min.x, rect.min.y].map(|v| v.round() as i32);
    let id = Id::unique(("pet-picture", painter.layer_id(), place, pet.called()));
    let kept: Option<Kept> = ctx.data(|d| d.get_temp(id));
    let texture = match kept {
        Some(k) if k.slot == slot && k.size == size && &k.pet == pet => k.texture,
        old => {
            let t = if moves { slot as f64 / FPS } else { STILL };
            let image = on_black(&portrait(pet, t, size[0], size[1]));
            let texture = if let Some(mut k) = old {
                k.texture.set(image, TextureOptions::LINEAR);
                k.texture
            } else {
                ctx.load_texture("pet picture", image, TextureOptions::LINEAR)
            };
            let kept = Kept {
                pet: pet.clone(),
                size,
                slot,
                texture: texture.clone(),
            };
            ctx.data_mut(|d| d.insert_temp(id, kept));
            texture
        }
    };
    if moves {
        ctx.request_repaint_after(Duration::from_secs_f64(1.0 / FPS));
    }
    painter.image(
        texture.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
}

/// The picture as a wall shows it: what is clear is black.
fn on_black(frame: &lumap_sources::Frame) -> ColorImage {
    let pixels = frame
        .rgba
        .chunks_exact(4)
        .map(|p| {
            let a = u16::from(p[3]);
            let on = |v: u8| (u16::from(v) * a / 255) as u8;
            Color32::from_rgb(on(p[0]), on(p[1]), on(p[2]))
        })
        .collect();
    ColorImage::new([frame.width as usize, frame.height as usize], pixels)
}
