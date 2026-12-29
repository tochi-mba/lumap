//! Off-by-default trial plumbing for `screens-behind-the-picture`.
//!
//! When turned on by hand for the rig trial on a fullscreen projector window that has at least
//! one surface switched to *Desk*, the projector window lets clicks fall through
//! (`MousePassthrough(true)`) and hides itself from screen capture (`ContentProtected(true)`),
//! so `gfxcapture` reads the Windows desktop behind lumap's picture.
//!
//! Disabled by default (`enabled: false`): normal projector windows emit no extra viewport
//! commands. Blackout, Cover, closing the trial from the keyboard, or leaving fullscreen
//! immediately restores ordinary window flags (`false`, `false`).

use eframe::egui;
use lumap_core::geom::Vec2;
use lumap_core::project::Crop;
use std::collections::{BTreeMap, BTreeSet};

/// Per-projector window flags for the behind-the-picture desk trial.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DeskWindowFlags {
    /// Let pointer clicks pass through the projector window to the desktop behind it.
    pub mouse_passthrough: bool,
    /// Exclude lumap's projector window from OS screen capture (`WDA_EXCLUDEFROMCAPTURE`).
    pub content_protected: bool,
}

impl DeskWindowFlags {
    /// Ordinary projector window flags left on disk, close, crash, blackout, or Cover.
    pub const NORMAL: Self = Self {
        mouse_passthrough: false,
        content_protected: false,
    };

    /// Trial flags active while a fullscreen projector serves a *Desk* surface unobstructed.
    pub const DESK_ACTIVE: Self = Self {
        mouse_passthrough: true,
        content_protected: true,
    };
}

/// Pixel crop rectangle inside one projector's captured desktop (`[x, y, width, height]`).
#[cfg_attr(
    not(test),
    allow(dead_code, reason = "off-by-default screens-behind-the-picture trial")
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeskCropRect {
    /// Left pixel coordinate on the projector display.
    pub x: u32,
    /// Top pixel coordinate on the projector display.
    pub y: u32,
    /// Width in projector pixels (`>= 1`).
    pub width: u32,
    /// Height in projector pixels (`>= 1`).
    pub height: u32,
}

/// Runtime state for the behind-the-picture desk trial (always starts disabled).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeskBehindState {
    /// Master switch for the trial. Always `false` until explicitly turned on.
    pub enabled: bool,
    /// Independent per-projector sets of surface ids switched to *Desk*.
    desks: BTreeMap<String, BTreeSet<String>>,
}

impl DeskBehindState {
    /// Creates the default disabled state.
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "off-by-default screens-behind-the-picture trial")
    )]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks or unmarks `surface_id` as a *Desk* surface on projector `output_id`.
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "off-by-default screens-behind-the-picture trial")
    )]
    pub fn set_surface_desk(&mut self, output_id: &str, surface_id: &str, on: bool) {
        if on {
            self.desks
                .entry(output_id.to_owned())
                .or_default()
                .insert(surface_id.to_owned());
        } else if let Some(set) = self.desks.get_mut(output_id) {
            set.remove(surface_id);
            if set.is_empty() {
                self.desks.remove(output_id);
            }
        }
    }

    /// Returns `true` when projector `output_id` owns at least one *Desk* surface.
    #[must_use]
    pub fn has_desk(&self, output_id: &str) -> bool {
        self.desks.get(output_id).is_some_and(|s| !s.is_empty())
    }

    /// Keyboard-only escape hatch turning the trial off immediately across every projector.
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "off-by-default screens-behind-the-picture trial")
    )]
    pub fn disable_from_keyboard(&mut self) {
        self.enabled = false;
    }

    /// Keyboard-only toggle for the trial.
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "off-by-default screens-behind-the-picture trial")
    )]
    pub fn toggle_from_keyboard(&mut self) {
        self.enabled = !self.enabled;
    }

    /// Returns the window flags expected on shutdown, crash recovery, or ordinary mode.
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "off-by-default screens-behind-the-picture trial")
    )]
    #[must_use]
    pub const fn restore_normal_window() -> DeskWindowFlags {
        DeskWindowFlags::NORMAL
    }
}

/// Computes the viewport flags for projector `output_id`.
///
/// Blackout, Cover, non-fullscreen previews, and disabled state always return
/// [`DeskWindowFlags::NORMAL`].
#[must_use]
pub fn viewport_flags(
    state: &DeskBehindState,
    output_id: &str,
    blackout: bool,
    covered: bool,
    fullscreen: bool,
) -> DeskWindowFlags {
    if state.enabled && fullscreen && !blackout && !covered && state.has_desk(output_id) {
        DeskWindowFlags::DESK_ACTIVE
    } else {
        DeskWindowFlags::NORMAL
    }
}

/// Computes the captured desktop pixel crop for one *Desk* surface: the surface outline's
/// bounding box in projector pixels intersected with `crop`.
#[cfg_attr(
    not(test),
    allow(dead_code, reason = "off-by-default screens-behind-the-picture trial")
)]
#[must_use]
pub fn surface_desk_crop(
    quad: [Vec2; 4],
    crop: Crop,
    output_w: u32,
    output_h: u32,
) -> Option<DeskCropRect> {
    if output_w == 0 || output_h == 0 {
        return None;
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for p in quad {
        if !p.x.is_finite() || !p.y.is_finite() {
            return None;
        }
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    let bw = (max_x - min_x).max(0.0);
    let bh = (max_y - min_y).max(0.0);
    if bw <= 0.0 || bh <= 0.0 || !crop.w.is_finite() || !crop.h.is_finite() {
        return None;
    }
    let cx0 = (min_x + bw * crop.x.clamp(0.0, 1.0)).clamp(0.0, 1.0);
    let cy0 = (min_y + bh * crop.y.clamp(0.0, 1.0)).clamp(0.0, 1.0);
    let cx1 = (min_x + bw * (crop.x + crop.w).clamp(0.0, 1.0)).clamp(0.0, 1.0);
    let cy1 = (min_y + bh * (crop.y + crop.h).clamp(0.0, 1.0)).clamp(0.0, 1.0);
    if cx1 <= cx0 || cy1 <= cy0 {
        return None;
    }
    let fw = f64::from(output_w);
    let fh = f64::from(output_h);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let x = (cx0 * fw).floor().clamp(0.0, fw) as u32;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let y = (cy0 * fh).floor().clamp(0.0, fh) as u32;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let x1 = (cx1 * fw).ceil().clamp(0.0, fw) as u32;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let y1 = (cy1 * fh).ceil().clamp(0.0, fh) as u32;
    let width = x1.saturating_sub(x);
    let height = y1.saturating_sub(y);
    (width > 0 && height > 0).then_some(DeskCropRect {
        x,
        y,
        width,
        height,
    })
}

/// Plain-English notice shown when a projector serving a *Desk* surface is unplugged.
#[must_use]
pub fn unplugged_notice(state: &DeskBehindState, output_id: &str, waiting: bool) -> Option<String> {
    (waiting && state.has_desk(output_id)).then(|| {
        format!(
            "Projector {output_id} was unplugged. Windows moved its desk windows back to your main screen."
        )
    })
}

fn state_id() -> egui::Id {
    egui::Id::unique("lumap-desk-behind-state")
}

fn applied_id(output_id: &str) -> egui::Id {
    egui::Id::unique(("lumap-desk-behind-applied", output_id))
}

/// Reads the current trial state from egui temp data (defaults to disabled).
#[must_use]
pub fn load_state(ctx: &egui::Context) -> DeskBehindState {
    ctx.data(|d| d.get_temp::<DeskBehindState>(state_id()))
        .unwrap_or_default()
}

/// Sends `MousePassthrough` and `ContentProtected` only when the computed flags change.
pub fn apply_viewport_flags(
    ctx: &egui::Context,
    viewport_id: egui::ViewportId,
    output_id: &str,
    flags: DeskWindowFlags,
) {
    let key = applied_id(output_id);
    let prev = ctx
        .data(|d| d.get_temp::<DeskWindowFlags>(key))
        .unwrap_or(DeskWindowFlags::NORMAL);
    if flags == prev {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(key, flags));
    ctx.send_viewport_cmd_to(
        viewport_id,
        egui::ViewportCommand::MousePassthrough(flags.mouse_passthrough),
    );
    ctx.send_viewport_cmd_to(
        viewport_id,
        egui::ViewportCommand::ContentProtected(flags.content_protected),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trial_defaults_off_and_respects_blackout_cover_fullscreen_and_keyboard_off() {
        let mut st = DeskBehindState::new();
        assert!(!st.enabled);
        st.set_surface_desk("p1", "door", true);

        // Disabled by default.
        assert_eq!(
            viewport_flags(&st, "p1", false, false, true),
            DeskWindowFlags::NORMAL
        );

        // Active only on fullscreen, unobstructed desk projector.
        st.toggle_from_keyboard();
        assert!(st.enabled);
        assert_eq!(
            viewport_flags(&st, "p1", false, false, true),
            DeskWindowFlags::DESK_ACTIVE
        );
        assert_eq!(
            viewport_flags(&st, "p1", true, false, true),
            DeskWindowFlags::NORMAL
        );
        assert_eq!(
            viewport_flags(&st, "p1", false, true, true),
            DeskWindowFlags::NORMAL
        );
        assert_eq!(
            viewport_flags(&st, "p1", false, false, false),
            DeskWindowFlags::NORMAL
        );

        // Two projectors stay independent desks.
        assert_eq!(
            viewport_flags(&st, "p2", false, false, true),
            DeskWindowFlags::NORMAL
        );
        st.set_surface_desk("p2", "wall", true);
        assert_eq!(
            viewport_flags(&st, "p2", false, false, true),
            DeskWindowFlags::DESK_ACTIVE
        );

        // Keyboard off disables all projectors and restores normal flags.
        st.disable_from_keyboard();
        assert_eq!(
            viewport_flags(&st, "p1", false, false, true),
            DeskWindowFlags::NORMAL
        );
        assert_eq!(
            viewport_flags(&st, "p2", false, false, true),
            DeskWindowFlags::NORMAL
        );
        assert_eq!(
            DeskBehindState::restore_normal_window(),
            DeskWindowFlags::NORMAL
        );
    }

    #[test]
    fn surface_desk_crop_cuts_outline_box_by_crop_in_projector_pixels() {
        let quad = [
            Vec2::new(0.25, 0.25),
            Vec2::new(0.75, 0.25),
            Vec2::new(0.75, 0.75),
            Vec2::new(0.25, 0.75),
        ];
        let full = Crop {
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
        };
        let rect = surface_desk_crop(quad, full, 1920, 1080);
        assert_eq!(
            rect,
            Some(DeskCropRect {
                x: 480,
                y: 270,
                width: 960,
                height: 540,
            })
        );

        let left_half = Crop {
            x: 0.0,
            y: 0.0,
            w: 0.5,
            h: 1.0,
        };
        assert_eq!(
            surface_desk_crop(quad, left_half, 1920, 1080),
            Some(DeskCropRect {
                x: 480,
                y: 270,
                width: 480,
                height: 540,
            })
        );

        let empty = Crop {
            x: 0.2,
            y: 0.2,
            w: 0.0,
            h: 0.5,
        };
        assert_eq!(surface_desk_crop(quad, empty, 1920, 1080), None);
        assert_eq!(surface_desk_crop(quad, full, 0, 1080), None);
    }

    #[test]
    fn unplugged_desk_projector_emits_plain_notice() {
        let mut st = DeskBehindState::new();
        assert_eq!(unplugged_notice(&st, "p1", true), None);
        st.set_surface_desk("p1", "door", true);
        assert_eq!(unplugged_notice(&st, "p1", false), None);
        let msg = unplugged_notice(&st, "p1", true);
        assert!(msg
            .as_deref()
            .is_some_and(|s| s.contains("p1") && s.contains("unplugged")));
    }
}
