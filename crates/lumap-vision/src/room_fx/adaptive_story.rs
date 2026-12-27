//! Runtime pixel fitting, clutter-safe compositing, preview row formatting, and live-show guards
//! for Room-Adaptive Story Packs ([`lumap_core::story_pack`]).
//!
//! Deliberately does **not** duplicate `StoryRole`, `StoryPack`, `StoryPlan`, or
//! `assign_roles_to_surfaces` from `lumap-core`. Turns a resolved [`StoryPlan`] into:
//! - Safe pixel destination rects and source UV crops that never crop a layer's [`SafeRect`]
//!   ([`fit_layer_to_surface`]).
//! - Border-safe, clutter-respecting RGBA compositing ([`composite_layer_safe`]).
//! - Accessible plain-English preview rows for `"How this fits your room"`
//!   ([`build_preview_rows`], [`override_layer_surface`]).
//! - Pre-load refusal checks for live shows, empty rooms, and missing media
//!   ([`check_story_load_gate`]).

use super::nature::apply_clutter_mask;
use crate::image::Rgba;
use crate::room_fields::RoomFields;
use lumap_core::story_pack::{AssignmentStatus, SafeRect, StoryFit, StoryPlan};

/// Button label to commit a fitted story pack in a single undo step.
pub const PUT_ON_WALL_LABEL: &str = "Put it on the wall";

/// Refusal message when a pack is loaded during a live show.
pub const LIVE_SHOW_REFUSAL: &str = "A show is running";

/// Refusal message when the room has no mapped surfaces.
pub const NO_SURFACES_REFUSAL: &str = "Map a wall first";

/// Next-step button label when referenced media files are missing.
pub const FIND_FILES_LABEL: &str = "Find them";

/// Axis-aligned pixel rectangle `[x, y, w, h]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PixelRect {
    /// Left pixel coordinate.
    pub x: f32,
    /// Top pixel coordinate.
    pub y: f32,
    /// Width in pixels (`>= 0`).
    pub w: f32,
    /// Height in pixels (`>= 0`).
    pub h: f32,
}

impl PixelRect {
    /// Intersects with `[0, 0, frame_w, frame_h]` so writes never leave the frame.
    #[must_use]
    pub fn clamp_to_frame(self, frame_w: u32, frame_h: u32) -> Self {
        let fw = frame_w as f32;
        let fh = frame_h as f32;
        if !self.is_finite() || fw <= 0.0 || fh <= 0.0 {
            return Self {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
            };
        }
        let x0 = self.x.clamp(0.0, fw);
        let y0 = self.y.clamp(0.0, fh);
        let x1 = (self.x + self.w.max(0.0)).clamp(x0, fw);
        let y1 = (self.y + self.h.max(0.0)).clamp(y0, fh);
        Self {
            x: x0,
            y: y0,
            w: x1 - x0,
            h: y1 - y0,
        }
    }

    fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.w.is_finite() && self.h.is_finite()
    }
}

/// Normalised source UV crop rectangle `[u0, v0, u1, v1]` in `0.0..=1.0`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceUv {
    /// Left UV (`0.0..=1.0`).
    pub u0: f32,
    /// Top UV (`0.0..=1.0`).
    pub v0: f32,
    /// Right UV (`0.0..=1.0`).
    pub u1: f32,
    /// Bottom UV (`0.0..=1.0`).
    pub v1: f32,
}

impl SourceUv {
    /// Full uncropped media rectangle.
    pub const FULL: Self = Self {
        u0: 0.0,
        v0: 0.0,
        u1: 1.0,
        v1: 1.0,
    };

    /// True when the entire `safe` rectangle lies inside this UV crop.
    #[must_use]
    pub fn contains_safe_rect(self, safe: SafeRect) -> bool {
        if !safe.is_valid() {
            return true;
        }
        let sx0 = safe.x as f32;
        let sy0 = safe.y as f32;
        let sx1 = (safe.x + safe.w) as f32;
        let sy1 = (safe.y + safe.h) as f32;
        self.u0 <= sx0 + 1e-4
            && self.v0 <= sy0 + 1e-4
            && self.u1 >= sx1 - 1e-4
            && self.v1 >= sy1 - 1e-4
    }
}

/// Resolved pixel-space placement for rendering one Story Pack layer onto a surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FittedPlacement {
    /// Destination pixel rectangle inside the target surface band.
    pub dest_px: PixelRect,
    /// Source UV crop applied to the media frame.
    pub src_uv: SourceUv,
    /// Tile repeat counts `(x, y)` (both `1.0` unless using [`StoryFit::Tile`]).
    pub repeat: [f32; 2],
    /// Fit mode actually applied (switches `Cover` to `Contain` when needed to protect safe rect).
    pub applied_fit: StoryFit,
    /// True when `Cover` was softened to `Contain` to keep `safe_rect` unclipped.
    pub safe_rect_protected: bool,
}

/// Computes pixel-space placement and UV crop for a layer inside `surface_px` and `sub_rect`.
///
/// Guarantees that a valid [`SafeRect`] is never cropped out of view: if `Cover` would clip any
/// edge of `safe_rect`, it automatically falls back to `Contain` and sets `safe_rect_protected`.
#[must_use]
pub fn fit_layer_to_surface(
    surface_px: PixelRect,
    sub_rect: [f64; 4],
    src_size: (u32, u32),
    fit: StoryFit,
    safe_rect: SafeRect,
) -> FittedPlacement {
    let band = apply_sub_rect(surface_px, sub_rect);
    let (sw, sh) = (src_size.0.max(1) as f32, src_size.1.max(1) as f32);
    if band.w <= 0.0 || band.h <= 0.0 || !band.is_finite() {
        return FittedPlacement {
            dest_px: PixelRect {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
            },
            src_uv: SourceUv::FULL,
            repeat: [1.0, 1.0],
            applied_fit: fit,
            safe_rect_protected: false,
        };
    }
    let src_aspect = sw / sh;
    let dst_aspect = band.w / band.h;

    match fit {
        StoryFit::Tile => FittedPlacement {
            dest_px: band,
            src_uv: SourceUv::FULL,
            repeat: [(band.w / sw).max(1.0), (band.h / sh).max(1.0)],
            applied_fit: StoryFit::Tile,
            safe_rect_protected: false,
        },
        StoryFit::Contain => FittedPlacement {
            dest_px: contain_rect(band, src_aspect, 0.5),
            src_uv: SourceUv::FULL,
            repeat: [1.0, 1.0],
            applied_fit: StoryFit::Contain,
            safe_rect_protected: false,
        },
        StoryFit::AnchorBottom => FittedPlacement {
            dest_px: contain_rect(band, src_aspect, 1.0),
            src_uv: SourceUv::FULL,
            repeat: [1.0, 1.0],
            applied_fit: StoryFit::AnchorBottom,
            safe_rect_protected: false,
        },
        StoryFit::AnchorTop => FittedPlacement {
            dest_px: contain_rect(band, src_aspect, 0.0),
            src_uv: SourceUv::FULL,
            repeat: [1.0, 1.0],
            applied_fit: StoryFit::AnchorTop,
            safe_rect_protected: false,
        },
        StoryFit::Cover => {
            let src_uv = cover_uv(src_aspect, dst_aspect);
            if src_uv.contains_safe_rect(safe_rect) {
                FittedPlacement {
                    dest_px: band,
                    src_uv,
                    repeat: [1.0, 1.0],
                    applied_fit: StoryFit::Cover,
                    safe_rect_protected: false,
                }
            } else {
                FittedPlacement {
                    dest_px: contain_rect(band, src_aspect, 0.5),
                    src_uv: SourceUv::FULL,
                    repeat: [1.0, 1.0],
                    applied_fit: StoryFit::Contain,
                    safe_rect_protected: true,
                }
            }
        }
    }
}

/// Composites `src` into `dst` using `placement` and `opacity` (`0.0..=1.0`), preserving a pure
/// black 1-pixel outer border and applying the room clutter mask when requested.
pub fn composite_layer_safe(
    dst: &mut Rgba,
    src: &Rgba,
    placement: FittedPlacement,
    opacity: f32,
    fields: &RoomFields,
    respect_clutter: bool,
) {
    let alpha_gain = if opacity.is_finite() {
        opacity.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if alpha_gain <= 0.0 || src.width == 0 || src.height == 0 || dst.width < 3 || dst.height < 3 {
        return;
    }
    let rect = placement.dest_px.clamp_to_frame(dst.width, dst.height);
    if rect.w < 1.0 || rect.h < 1.0 {
        return;
    }
    let x0 = (rect.x.floor() as u32).max(1);
    let y0 = (rect.y.floor() as u32).max(1);
    let x1 = ((rect.x + rect.w).ceil() as u32).min(dst.width - 1);
    let y1 = ((rect.y + rect.h).ceil() as u32).min(dst.height - 1);
    if x1 <= x0 || y1 <= y0 {
        return;
    }

    let uv = placement.src_uv;
    let dw = dst.width as usize;
    let sw = src.width as usize;
    let sh = src.height as usize;

    for y in y0..y1 {
        let ty = ((y as f32 + 0.5 - rect.y) / rect.h).clamp(0.0, 1.0);
        let v = if placement.applied_fit == StoryFit::Tile {
            (ty * placement.repeat[1]).rem_euclid(1.0)
        } else {
            uv.v0 + (uv.v1 - uv.v0) * ty
        };
        let sy = ((v * (sh - 1) as f32).round() as usize).min(sh - 1);
        for x in x0..x1 {
            let tx = ((x as f32 + 0.5 - rect.x) / rect.w).clamp(0.0, 1.0);
            let u = if placement.applied_fit == StoryFit::Tile {
                (tx * placement.repeat[0]).rem_euclid(1.0)
            } else {
                uv.u0 + (uv.u1 - uv.u0) * tx
            };
            let sx = ((u * (sw - 1) as f32).round() as usize).min(sw - 1);
            let soff = (sy * sw + sx) * 4;
            let doff = (y as usize * dw + x as usize) * 4;
            if soff + 3 >= src.data.len() || doff + 3 >= dst.data.len() {
                continue;
            }
            let sa = (f32::from(src.data[soff + 3]) / 255.0) * alpha_gain;
            let inv = 1.0 - sa;
            dst.data[doff] = blend_byte(dst.data[doff], src.data[soff], sa, inv);
            dst.data[doff + 1] = blend_byte(dst.data[doff + 1], src.data[soff + 1], sa, inv);
            dst.data[doff + 2] = blend_byte(dst.data[doff + 2], src.data[soff + 2], sa, inv);
            dst.data[doff + 3] = 255;
        }
    }
    apply_clutter_mask(dst, fields, respect_clutter);
}

/// One row of the `"How this fits your room"` preview table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewRow {
    /// Layer identifier.
    pub layer_id: String,
    /// Layer display name.
    pub layer_name: String,
    /// Accessible name for the surface dropdown (`"Surface for <layer_name>"`).
    pub accessible_label: String,
    /// Assigned surface id, if any.
    pub surface_id: Option<String>,
    /// Short ASCII status mark so meaning never relies on colour alone (`[ok]`, `[~]`, `[-]`).
    pub mark: &'static str,
    /// Plain-English status words beside the mark.
    pub status_text: String,
    /// True when the pack marks this layer as required.
    pub required: bool,
}

/// Builds plain-English preview rows for every layer in `plan`.
#[must_use]
pub fn build_preview_rows(plan: &StoryPlan) -> Vec<PreviewRow> {
    plan.assignments
        .iter()
        .map(|a| {
            let (mark, status_text) = match &a.status {
                AssignmentStatus::Exact => ("[ok]", "Fits".to_owned()),
                AssignmentStatus::Fallback(role) => ("[ok]", format!("Uses {}", role.label())),
                AssignmentStatus::Shared { on, .. } => ("[~]", format!("Shares {on}")),
                AssignmentStatus::Skipped { reason } => ("[-]", format!("Left out: {reason}")),
            };
            PreviewRow {
                layer_id: a.layer_id.clone(),
                layer_name: a.layer_name.clone(),
                accessible_label: format!("Surface for {}", a.layer_name),
                surface_id: a.assigned_surface.clone(),
                mark,
                status_text,
                required: a.required,
            }
        })
        .collect()
}

/// Manually swaps one layer's target surface inside `plan` before committing with one Undo step.
///
/// Returns `true` when `layer_id` was found and updated.
pub fn override_layer_surface(
    plan: &mut StoryPlan,
    layer_id: &str,
    new_surface_id: Option<String>,
) -> bool {
    let Some(entry) = plan.assignments.iter_mut().find(|a| a.layer_id == layer_id) else {
        return false;
    };
    entry.assigned_surface = new_surface_id;
    entry.sub_rect = [0.0, 0.0, 1.0, 1.0];
    entry.status = if entry.assigned_surface.is_some() {
        AssignmentStatus::Exact
    } else {
        AssignmentStatus::Skipped {
            reason: "turned off by you".to_owned(),
        }
    };
    true
}

/// Reason loading a Story Pack must wait before opening the preview sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadGateError {
    /// A live show is currently running.
    LiveShowRunning {
        /// Plain refusal sentence.
        message: &'static str,
    },
    /// The project has no mapped surfaces yet.
    NoSurfaces {
        /// Plain refusal sentence.
        message: &'static str,
    },
    /// One or more media files declared by the pack are missing on disk.
    MissingMedia {
        /// Missing relative file paths.
        files: Vec<String>,
        /// Next-step button label ([`FIND_FILES_LABEL`]).
        action_label: &'static str,
    },
}

/// Checks whether a Story Pack may be opened into the `"How this fits your room"` sheet.
pub fn check_story_load_gate(
    live_show_running: bool,
    surface_count: usize,
    missing_media: &[String],
) -> Result<(), LoadGateError> {
    if live_show_running {
        return Err(LoadGateError::LiveShowRunning {
            message: LIVE_SHOW_REFUSAL,
        });
    }
    if surface_count == 0 {
        return Err(LoadGateError::NoSurfaces {
            message: NO_SURFACES_REFUSAL,
        });
    }
    if !missing_media.is_empty() {
        return Err(LoadGateError::MissingMedia {
            files: missing_media.to_vec(),
            action_label: FIND_FILES_LABEL,
        });
    }
    Ok(())
}

fn apply_sub_rect(surface: PixelRect, sub: [f64; 4]) -> PixelRect {
    let ok = sub.iter().all(|v| v.is_finite());
    if !ok {
        return surface;
    }
    let sx = (sub[0] as f32).clamp(0.0, 1.0);
    let sy = (sub[1] as f32).clamp(0.0, 1.0);
    let sw = (sub[2] as f32).clamp(0.0, 1.0 - sx);
    let sh = (sub[3] as f32).clamp(0.0, 1.0 - sy);
    PixelRect {
        x: surface.x + surface.w * sx,
        y: surface.y + surface.h * sy,
        w: surface.w * sw,
        h: surface.h * sh,
    }
}

fn contain_rect(band: PixelRect, src_aspect: f32, v_anchor: f32) -> PixelRect {
    let dst_aspect = band.w / band.h;
    if src_aspect >= dst_aspect {
        let h = band.w / src_aspect;
        let y = band.y + (band.h - h) * v_anchor.clamp(0.0, 1.0);
        PixelRect {
            x: band.x,
            y,
            w: band.w,
            h,
        }
    } else {
        let w = band.h * src_aspect;
        let x = band.x + (band.w - w) * 0.5;
        PixelRect {
            x,
            y: band.y,
            w,
            h: band.h,
        }
    }
}

fn cover_uv(src_aspect: f32, dst_aspect: f32) -> SourceUv {
    if dst_aspect >= src_aspect {
        let kept_h = (src_aspect / dst_aspect).clamp(0.0, 1.0);
        let pad = (1.0 - kept_h) * 0.5;
        SourceUv {
            u0: 0.0,
            v0: pad,
            u1: 1.0,
            v1: 1.0 - pad,
        }
    } else {
        let kept_w = (dst_aspect / src_aspect).clamp(0.0, 1.0);
        let pad = (1.0 - kept_w) * 0.5;
        SourceUv {
            u0: pad,
            v0: 0.0,
            u1: 1.0 - pad,
            v1: 1.0,
        }
    }
}

#[inline]
fn blend_byte(dst: u8, src: u8, sa: f32, inv: f32) -> u8 {
    (f32::from(dst) * inv + f32::from(src) * sa)
        .round()
        .clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_core::story_pack::{
        assign_roles_to_surfaces, RoomSurfaceInfo, StoryLayer, StoryPack, StoryRole,
    };

    fn solid_rgba(w: u32, h: u32, rgba: [u8; 4]) -> Rgba {
        let mut data = Vec::with_capacity(w as usize * h as usize * 4);
        for _ in 0..(w * h) {
            data.extend_from_slice(&rgba);
        }
        Rgba {
            width: w,
            height: h,
            data,
        }
    }

    #[test]
    fn cover_switches_to_contain_when_safe_rect_would_crop() {
        let safe = SafeRect {
            x: 0.05,
            y: 0.05,
            w: 0.90,
            h: 0.90,
        };
        let narrow = PixelRect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 400.0,
        };
        let fitted = fit_layer_to_surface(
            narrow,
            [0.0, 0.0, 1.0, 1.0],
            (1600, 900),
            StoryFit::Cover,
            safe,
        );
        assert_eq!(fitted.applied_fit, StoryFit::Contain);
        assert!(fitted.safe_rect_protected);
        assert_eq!(fitted.src_uv, SourceUv::FULL);
        assert!((fitted.dest_px.w - 200.0).abs() < 1e-3);
        assert!((fitted.dest_px.h - 112.5).abs() < 1e-3);
    }

    #[test]
    fn anchor_bottom_and_anchor_top_pin_expected_edges() {
        let band = PixelRect {
            x: 10.0,
            y: 20.0,
            w: 200.0,
            h: 200.0,
        };
        let bot = fit_layer_to_surface(
            band,
            [0.0, 0.0, 1.0, 1.0],
            (400, 200),
            StoryFit::AnchorBottom,
            SafeRect::default(),
        );
        assert!((bot.dest_px.y + bot.dest_px.h - 220.0).abs() < 1e-3);

        let top = fit_layer_to_surface(
            band,
            [0.0, 0.0, 1.0, 1.0],
            (400, 200),
            StoryFit::AnchorTop,
            SafeRect::default(),
        );
        assert!((top.dest_px.y - 20.0).abs() < 1e-3);
    }

    #[test]
    fn composite_preserves_black_outer_border() {
        let mut dst = solid_rgba(32, 32, [0, 0, 0, 255]);
        let src = solid_rgba(16, 16, [200, 100, 50, 255]);
        let fields = RoomFields {
            width: 32,
            height: 32,
            ..RoomFields::default()
        };
        let full = fit_layer_to_surface(
            PixelRect {
                x: 0.0,
                y: 0.0,
                w: 32.0,
                h: 32.0,
            },
            [0.0, 0.0, 1.0, 1.0],
            (16, 16),
            StoryFit::Cover,
            SafeRect::default(),
        );
        composite_layer_safe(&mut dst, &src, full, 1.0, &fields, false);
        assert_eq!(&dst.data[0..3], &[0, 0, 0]);
        let mid = (16 * 32 + 16) * 4;
        assert_eq!(&dst.data[mid..mid + 3], &[200, 100, 50]);
    }

    #[test]
    fn preview_rows_override_and_load_gate_follow_todo_contract() {
        let pack = StoryPack {
            format_version: 1,
            id: "demo".to_owned(),
            title: "Demo".to_owned(),
            author: "Tester".to_owned(),
            min_lumap_version: None,
            layers: vec![StoryLayer {
                id: "hero".to_owned(),
                name: "Main picture".to_owned(),
                target_role: StoryRole::HeroWall,
                fallback_roles: Vec::new(),
                fit: StoryFit::Contain,
                safe_rect: SafeRect::default(),
                media: "hero.png".to_owned(),
                required: true,
                timing: None,
            }],
        };
        let room = [RoomSurfaceInfo {
            id: "left-wall".to_owned(),
            role: StoryRole::HeroWall,
            area: 0.8,
            aspect: 1.6,
            bounds: [0.0, 0.0, 1.0, 1.0],
            lit: true,
        }];
        let mut plan = assign_roles_to_surfaces(&pack, &room);
        let rows = build_preview_rows(&plan);
        assert_eq!(rows[0].accessible_label, "Surface for Main picture");
        assert_eq!(rows[0].mark, "[ok]");
        assert_eq!(rows[0].status_text, "Fits");

        assert!(override_layer_surface(&mut plan, "hero", None));
        let rows_after = build_preview_rows(&plan);
        assert_eq!(rows_after[0].mark, "[-]");

        assert_eq!(
            check_story_load_gate(true, 1, &[]),
            Err(LoadGateError::LiveShowRunning {
                message: "A show is running"
            })
        );
        assert_eq!(
            check_story_load_gate(false, 0, &[]),
            Err(LoadGateError::NoSurfaces {
                message: "Map a wall first"
            })
        );
        assert!(matches!(
            check_story_load_gate(false, 1, &["hero.png".to_owned()]),
            Err(LoadGateError::MissingMedia {
                action_label: "Find them",
                ..
            })
        ));
    }
}
