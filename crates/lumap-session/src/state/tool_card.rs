//! The picture of a Set up card: drawn a pixel for a pixel of the projector's window, or bent
//! into one surface with everything round it black. The two cards about light and colour go
//! through the projector's *Colour & white balance*, so that turning those shows on the wall.

use lumap_core::blend::EdgeBlend;
use lumap_core::mask::Mask;
use lumap_core::project::{BlendMode, ColorAdjust, Crop, Project};
use lumap_core::warp::WarpKind;
use lumap_render::scene::{MaskCache, Post, Scene, SurfaceDraw, DEFAULT_MESH_DENSITY};
use lumap_sources::cards::{self, Card, Place};
use lumap_sources::Frame;
use std::sync::Arc;

/// The longest side of a card bent into a surface. Its pixels are not the projector's anyway,
/// and it is drawn on this thread while a corner is being moved.
const BENT_SIDE: u32 = 1920;

/// Everything a card's picture is made from. While it stays the same, so does the picture.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Drawn {
    card: Card,
    projector: String,
    size: (u32, u32),
    colour: ColorAdjust,
    on: Option<On>,
}

/// The surface a card is on, and its shape.
#[derive(Debug, Clone, PartialEq)]
struct On {
    surface: String,
    warp: WarpKind,
    masks: Vec<Mask>,
}

impl Drawn {
    /// What `card` is made from on `projector`, whose window is `window` pixels when that is
    /// known. `None` when the projector is gone, or `surface` is and the card was on it.
    pub(super) fn new(
        project: &Project,
        projector: &str,
        surface: Option<&str>,
        card: Card,
        window: Option<(u32, u32)>,
    ) -> Option<Self> {
        let output = project.output(projector)?;
        let on = match surface {
            Some(id) => {
                let found = project.surface(id).filter(|s| s.output == projector)?;
                Some(On {
                    surface: id.to_string(),
                    warp: found.warp.clone(),
                    masks: found.masks.clone(),
                })
            }
            None => None,
        };
        Some(Self {
            card,
            projector: projector.to_string(),
            size: window.unwrap_or((output.width.max(1), output.height.max(1))),
            colour: if card.through_colour() {
                output.color
            } else {
                ColorAdjust::default()
            },
            on,
        })
    }

    /// The picture for the whole window.
    pub(super) fn picture(&self) -> Frame {
        let Some(on) = &self.on else {
            return self.through_colour(cards::draw(
                self.card,
                &Place {
                    projector: &self.projector,
                    surface: None,
                    width: self.size.0,
                    height: self.size.1,
                },
            ));
        };
        let longest = self.size.0.max(self.size.1).max(1);
        let shrink = (f64::from(BENT_SIDE) / f64::from(longest)).min(1.0);
        let side = |v: u32| ((f64::from(v) * shrink).round() as u32).max(1);
        let (width, height) = (side(self.size.0), side(self.size.1));
        let (across, down) = lumap_sources::pixels_across(&on.warp, (width, height));
        let pixels = |v: f64| (v.round() as u32).clamp(1, BENT_SIDE * 2);
        let card = cards::draw(
            self.card,
            &Place {
                projector: &self.projector,
                surface: Some(&on.surface),
                width: pixels(across),
                height: pixels(down),
            },
        );
        self.bent(on, self.through_colour(card), width, height)
    }

    /// `card` in the shape of the surface, on black.
    fn bent(&self, on: &On, card: Frame, width: u32, height: u32) -> Frame {
        let mut cache = MaskCache::default();
        // A shape that cannot be drawn leaves the wall black, as it does in the show.
        let Ok(mesh) = cache.warp(&on.surface, &on.warp, DEFAULT_MESH_DENSITY) else {
            return Frame::solid(width, height, [0, 0, 0, 255]);
        };
        let scene = Scene {
            output_id: self.projector.clone(),
            width,
            height,
            draws: vec![SurfaceDraw {
                look: None,
                id: on.surface.clone(),
                mesh,
                frame: Arc::new(card),
                source_id: String::new(),
                opacity: 1.0,
                level: 1.0,
                tint: [1.0; 3],
                blend_mode: BlendMode::Normal,
                crop: Crop::default(),
                source_map: None,
                edge: None,
                mask: cache.get(&on.surface, &on.masks),
            }],
            post: plain_post(ColorAdjust::default()),
            beam: None,
            tile: None,
        };
        let image = lumap_render::software::render(&scene);
        Frame {
            width: image.width(),
            height: image.height(),
            rgba: image.into_raw(),
        }
    }

    /// `frame` as the projector's colour settings leave it. Sharpness is not part of it: that
    /// would draw edges round the squares that are to be seen or not.
    fn through_colour(&self, mut frame: Frame) -> Frame {
        if self.colour == ColorAdjust::default() {
            return frame;
        }
        let post = plain_post(self.colour);
        let table: Vec<[u8; 3]> = (0..=255u8)
            .map(|v| {
                post.apply([f64::from(v) / 255.0; 3], 0.5, 0.5)
                    .map(|c| (c * 255.0).round() as u8)
            })
            .collect();
        for pixel in frame.rgba.chunks_exact_mut(4) {
            for (channel, value) in pixel.iter_mut().take(3).enumerate() {
                *value = table[usize::from(*value)][channel];
            }
        }
        frame
    }
}

/// The post pass with these colours and nothing else: no blended edge, full light.
fn plain_post(color: ColorAdjust) -> Post {
    Post {
        blend: EdgeBlend::none(),
        color,
        master: 1.0,
        blackout: false,
    }
}
