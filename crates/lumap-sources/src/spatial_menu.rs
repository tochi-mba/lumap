//! Pure SDF Canvas renderer for contextual wall menus and interactive dark-room wall buttons.
//!
//! Draws all six [`SpatialMenuSkin`] palettes and all four [`SpatialMenuAnimation`] curves with
//! anti-aliased SDF primitives ([`Canvas`]), clockwise dwell timer rings, destructive warm
//! warning rings, live controller button glyphs, gyro tether beams, and Evening Wind-Down
//! luminance capping (`night_luma_cap`) with zero `#FFFFFF` retina-burn floods.

use crate::status::canvas::{mix, rounded_box, Canvas, Ink, Rgb};
use crate::{Frame, FrameSource};
use ab_glyph::FontRef;
use lumap_core::spatial_menu::{
    ControllerGlyphStyle, MenuAnimState, MenuLayout, MenuLayoutMode, MenuTileLayout,
    SpatialMenuAnimation, SpatialMenuConfig, SpatialMenuSkin, WallButton,
};
use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::{Arc, Mutex, PoisonError};

/// Default square frame dimensions for projected contextual wall menus.
pub const MENU_CANVAS_SIZE: (u32, u32) = (512, 512);
/// Default frame dimensions for an interactive bedside or doorway wall button.
pub const WALL_BUTTON_SIZE: (u32, u32) = (256, 152);

/// Dark-room colour palette derived from a [`SpatialMenuSkin`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkinPalette {
    /// Charcoal plate RGB (`0..=255` before `backing_opacity` and `night_luma_cap`).
    pub plate_rgb: [f32; 3],
    /// Primary border & active accent light (`0..=1`).
    pub accent: Rgb,
    /// Secondary muted border (`0..=1`).
    pub border: Rgb,
    /// Label text colour (`0..=1`, never harsh `#FFFFFF`).
    pub text: Rgb,
    /// Muted hint / glyph text colour (`0..=1`).
    pub muted: Rgb,
    /// Warm danger colour for `Done / Dismiss` / `Remove` dwell rings.
    pub danger: Rgb,
    /// Glow halo strength (`0..=1`).
    pub glow: f32,
    /// Base outline stroke width in pixels.
    pub stroke_width: f32,
    /// Tile corner radius in pixels.
    pub corner_radius: f32,
}

/// Resolves the dark-room [`SkinPalette`] for `skin` and optional `custom_accent`.
#[must_use]
pub fn skin_palette(skin: SpatialMenuSkin, custom_accent: [u8; 3]) -> SkinPalette {
    match skin {
        SpatialMenuSkin::MinimalGlass => SkinPalette {
            plate_rgb: [12.0, 15.0, 19.0],
            accent: [0.46, 0.78, 0.92],
            border: [0.28, 0.36, 0.44],
            text: [0.86, 0.89, 0.92],
            muted: [0.56, 0.64, 0.72],
            danger: [0.92, 0.44, 0.30],
            glow: 0.24,
            stroke_width: 2.0,
            corner_radius: 14.0,
        },
        SpatialMenuSkin::NeonArc => SkinPalette {
            plate_rgb: [8.0, 10.0, 18.0],
            accent: [0.24, 0.86, 0.94],
            border: [0.52, 0.38, 0.88],
            text: [0.88, 0.92, 0.94],
            muted: [0.56, 0.74, 0.86],
            danger: [0.94, 0.36, 0.42],
            glow: 0.48,
            stroke_width: 2.4,
            corner_radius: 16.0,
        },
        SpatialMenuSkin::WarmPaper => SkinPalette {
            plate_rgb: [18.0, 14.0, 10.0],
            accent: [0.92, 0.70, 0.32],
            border: [0.54, 0.42, 0.26],
            text: [0.90, 0.84, 0.72],
            muted: [0.72, 0.62, 0.46],
            danger: [0.92, 0.42, 0.24],
            glow: 0.20,
            stroke_width: 2.0,
            corner_radius: 12.0,
        },
        SpatialMenuSkin::ArcadeRetro => SkinPalette {
            plate_rgb: [10.0, 14.0, 10.0],
            accent: [0.58, 0.92, 0.28],
            border: [0.30, 0.68, 0.38],
            text: [0.88, 0.92, 0.78],
            muted: [0.54, 0.78, 0.48],
            danger: [0.94, 0.38, 0.26],
            glow: 0.36,
            stroke_width: 2.6,
            corner_radius: 6.0,
        },
        SpatialMenuSkin::HighContrast => SkinPalette {
            plate_rgb: [6.0, 7.0, 8.0],
            accent: [0.90, 0.90, 0.34],
            border: [0.68, 0.72, 0.76],
            text: [0.92, 0.92, 0.88],
            muted: [0.76, 0.78, 0.76],
            danger: [0.94, 0.40, 0.32],
            glow: 0.16,
            stroke_width: 3.0,
            corner_radius: 10.0,
        },
        SpatialMenuSkin::CustomAccent => {
            let accent = [
                (f32::from(custom_accent[0]) / 255.0).clamp(0.08, 0.92),
                (f32::from(custom_accent[1]) / 255.0).clamp(0.08, 0.92),
                (f32::from(custom_accent[2]) / 255.0).clamp(0.08, 0.92),
            ];
            SkinPalette {
                plate_rgb: [11.0, 12.0, 15.0],
                accent,
                border: mix(accent, [0.30, 0.34, 0.40], 0.45),
                text: [0.88, 0.90, 0.92],
                muted: mix(accent, [0.70, 0.74, 0.78], 0.50),
                danger: [0.92, 0.42, 0.30],
                glow: 0.30,
                stroke_width: 2.2,
                corner_radius: 14.0,
            }
        }
    }
}

/// Complete render snapshot for one contextual wall menu frame.
#[derive(Debug, Clone, PartialEq)]
pub struct SpatialMenuRenderParams {
    /// Output width in pixels.
    pub width: u32,
    /// Output height in pixels.
    pub height: u32,
    /// Spatial menu user configuration.
    pub config: SpatialMenuConfig,
    /// Computed modality-adapted geometry.
    pub layout: MenuLayout,
    /// Deterministic animation state.
    pub anim: MenuAnimState,
    /// Currently hovered tile index, if any.
    pub hovered_index: Option<usize>,
    /// Clockwise circular dwell ring progress (`0.0..=1.0`).
    pub dwell_progress: f32,
    /// True when the active dwell target is destructive (`Done / Dismiss`, `Remove`).
    pub dwell_destructive: bool,
    /// Current pointer coordinates in `[0..1]`, if driven by Hand or Gyro.
    pub pointer_pos: Option<[f32; 2]>,
    /// Detected hardware controller glyph family for `Auto` resolution.
    pub detected_glyph_style: ControllerGlyphStyle,
    /// Evening Wind-Down peak luminance cap (`0.05..=1.0`, `1.0` during daytime).
    pub night_luma_cap: f32,
    /// Target item title shown at the hub.
    pub title: String,
}

impl SpatialMenuRenderParams {
    /// Builds default-sized render parameters for a computed layout.
    #[must_use]
    pub fn new(config: SpatialMenuConfig, layout: MenuLayout, title: impl Into<String>) -> Self {
        Self {
            width: MENU_CANVAS_SIZE.0,
            height: MENU_CANVAS_SIZE.1,
            config,
            layout,
            anim: MenuAnimState {
                open: true,
                open_progress: 1.0,
                ..Default::default()
            },
            hovered_index: None,
            dwell_progress: 0.0,
            dwell_destructive: false,
            pointer_pos: None,
            detected_glyph_style: ControllerGlyphStyle::Generic,
            night_luma_cap: 1.0,
            title: title.into(),
        }
    }
}

/// Renders one dark-room anti-aliased SDF contextual menu frame.
#[must_use]
pub fn render_spatial_menu_frame(
    params: &SpatialMenuRenderParams,
    font: Option<&FontRef<'_>>,
) -> Frame {
    let open_p = params.anim.open_progress.clamp(0.0, 1.0);
    if open_p <= 0.01 || params.layout.tiles.is_empty() {
        return Frame {
            width: 1,
            height: 1,
            rgba: vec![0, 0, 0, 0],
        };
    }

    let cfg = params.config.sanitised();
    let cap = if params.night_luma_cap.is_finite() {
        params.night_luma_cap.clamp(0.05, 1.0)
    } else {
        1.0
    };
    let pal = skin_palette(cfg.skin, cfg.custom_accent);
    let w = params.width.max(64);
    let h = params.height.max(64);
    let wf = w as f32;
    let hf = h as f32;
    let mut canvas = Canvas::new(w, h);

    let hub_x = params.layout.menu_center[0] * wf;
    let hub_y = params.layout.menu_center[1] * hf;
    let hub_r = (26.0 * cfg.button_scale).clamp(18.0, 44.0);
    draw_menu_tether_and_hub(
        &mut canvas,
        font,
        params,
        &pal,
        open_p,
        wf,
        hf,
        hub_x,
        hub_y,
        hub_r,
    );

    // Collect tile boxes for dark charcoal plate pass after canvas composition.
    let mut tile_boxes: Vec<[f32; 5]> = Vec::with_capacity(params.layout.tiles.len());
    let total_tiles = params.layout.tiles.len();
    for tile in &params.layout.tiles {
        let reveal = params.anim.tile_reveal(tile.index, total_tiles);
        if reveal <= 0.01 {
            continue;
        }
        let is_hovered = params.hovered_index == Some(tile.index);
        let scale = params.anim.tile_scale(is_hovered);
        let box_geom = draw_menu_tile(
            &mut canvas,
            font,
            tile,
            params,
            &cfg,
            &pal,
            reveal,
            scale,
            is_hovered,
        );
        tile_boxes.push(box_geom);
    }

    draw_menu_dwell_and_reticle(
        &mut canvas,
        params,
        &pal,
        open_p,
        wf,
        hf,
        hub_x,
        hub_y,
        hub_r,
    );

    let mut frame = canvas.into_frame((0.84 * cap).clamp(0.05, 0.84));
    apply_dark_plates(
        &mut frame,
        &tile_boxes,
        pal.plate_rgb,
        cfg.backing_opacity * open_p,
        cap,
    );
    frame
}

#[allow(clippy::too_many_arguments)]
fn draw_menu_tether_and_hub(
    canvas: &mut Canvas,
    font: Option<&FontRef<'_>>,
    params: &SpatialMenuRenderParams,
    pal: &SkinPalette,
    open_p: f32,
    wf: f32,
    hf: f32,
    hub_x: f32,
    hub_y: f32,
    hub_r: f32,
) {
    if let Some((a, b)) = params.layout.tether {
        let pa = (a[0] * wf, a[1] * hf);
        let pb = (b[0] * wf, b[1] * hf);
        canvas.line(
            pa,
            pb,
            2.0,
            Ink::new(pal.accent, 0.42 * open_p).glow(pal.glow * 0.6, 5.0),
        );
        canvas.disc(
            pa.0,
            pa.1,
            5.0,
            Ink::new(pal.accent, 0.68 * open_p).glow(pal.glow, 6.0),
        );
    }
    if params.anim.effective_animation == SpatialMenuAnimation::OrbitSlide {
        canvas.arc(
            hub_x,
            hub_y,
            hub_r + 8.0,
            2.5,
            params.anim.orbit_angle,
            1.4,
            Ink::new(pal.accent, 0.65 * open_p).glow(pal.glow, 6.0),
        );
    }
    if params.anim.click_ripple > 0.01 {
        let rip = params.anim.click_ripple.clamp(0.0, 1.0);
        let rr = hub_r + (1.0 - rip) * 48.0;
        canvas.ring(
            hub_x,
            hub_y,
            rr,
            2.2,
            Ink::new(pal.accent, rip * 0.72).glow(pal.glow, 7.0),
        );
    }
    canvas.ring(
        hub_x,
        hub_y,
        hub_r,
        pal.stroke_width,
        Ink::new(pal.border, 0.58 * open_p).glow(pal.glow * 0.5, 5.0),
    );
    if let Some(f) = font {
        let label = trim_to_width(f, &params.title, hub_r * 3.0, 11.0);
        canvas.text(
            f,
            &label,
            (hub_x, hub_y),
            11.0,
            0.5,
            0.02,
            Ink::new(pal.muted, 0.80 * open_p),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_menu_dwell_and_reticle(
    canvas: &mut Canvas,
    params: &SpatialMenuRenderParams,
    pal: &SkinPalette,
    open_p: f32,
    wf: f32,
    hf: f32,
    hub_x: f32,
    hub_y: f32,
    hub_r: f32,
) {
    let dwell_p = params.dwell_progress.clamp(0.0, 1.0);
    if dwell_p > 0.01 {
        let (rx, ry, rr) = params
            .hovered_index
            .and_then(|idx| params.layout.tiles.get(idx))
            .map_or((hub_x, hub_y, hub_r + 6.0), |t| {
                let tw = (t.half_size[0] * wf).max(26.0);
                let th = (t.half_size[1] * hf).max(20.0);
                (t.center[0] * wf, t.center[1] * hf, tw.min(th) + 6.0)
            });
        let pulse = if params.anim.effective_animation == SpatialMenuAnimation::FadeCalm {
            0.92
        } else {
            0.85 + 0.15 * (params.anim.t * 6.0).sin()
        };
        let ring_col = if params.dwell_destructive {
            pal.danger
        } else {
            pal.accent
        };
        canvas.ring(rx, ry, rr, 2.0, Ink::new(pal.border, 0.28 * open_p));
        canvas.arc(
            rx,
            ry,
            rr,
            3.6,
            -FRAC_PI_2,
            dwell_p * TAU,
            Ink::new(ring_col, 0.90 * pulse * open_p).glow(pal.glow + 0.15, 8.0),
        );
    }
    if let Some([px, py]) = params.pointer_pos {
        if px.is_finite() && py.is_finite() {
            let sx = px.clamp(0.0, 1.0) * wf;
            let sy = py.clamp(0.0, 1.0) * hf;
            canvas.disc(
                sx,
                sy,
                4.0,
                Ink::new(pal.accent, 0.78 * open_p).glow(pal.glow, 6.0),
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_menu_tile(
    canvas: &mut Canvas,
    font: Option<&FontRef<'_>>,
    tile: &MenuTileLayout,
    params: &SpatialMenuRenderParams,
    cfg: &SpatialMenuConfig,
    pal: &SkinPalette,
    reveal: f32,
    scale: f32,
    is_hovered: bool,
) -> [f32; 5] {
    let wf = canvas.width as f32;
    let hf = canvas.height as f32;
    let cx = tile.center[0] * wf;
    let cy = tile.center[1] * hf;

    let min_hw = if params.layout.mode == MenuLayoutMode::HandBigButtons {
        (wf * 0.062 * cfg.button_scale).max(32.0)
    } else {
        26.0 * cfg.button_scale
    };
    let hw = (tile.half_size[0] * wf * scale).max(min_hw);
    let hh = (tile.half_size[1] * hf * scale).max(18.0 * cfg.button_scale);
    let r = pal.corner_radius.min(hw * 0.45).min(hh * 0.45);

    let edge_col = if tile.action.destructive && is_hovered {
        pal.danger
    } else if is_hovered {
        pal.accent
    } else if tile.action.destructive {
        mix(pal.border, pal.danger, 0.45)
    } else {
        pal.border
    };
    let border_alpha = if is_hovered { 0.90 } else { 0.56 } * reveal;
    let border_w = if is_hovered {
        pal.stroke_width + 1.0
    } else {
        pal.stroke_width
    };
    let glow = if is_hovered {
        pal.glow + 0.16
    } else {
        pal.glow * 0.4
    };

    if is_hovered {
        canvas.rounded(cx, cy, hw, hh, r, Ink::new(edge_col, 0.14 * reveal));
    }
    canvas.rounded_outline(
        cx,
        cy,
        hw,
        hh,
        r,
        border_w,
        Ink::new(edge_col, border_alpha).glow(glow, 7.0),
    );

    if let Some(f) = font {
        let label_size = if params.layout.mode == MenuLayoutMode::HandBigButtons {
            13.5
        } else {
            12.0
        };
        let show_glyph =
            params.layout.mode == MenuLayoutMode::GamepadRadial && tile.action.hotkey.is_some();
        let label_y = if show_glyph { cy - 5.0 } else { cy };
        let txt = trim_to_width(f, &tile.action.short_label, hw * 1.75, label_size);
        let text_col = if tile.action.destructive && is_hovered {
            pal.danger
        } else {
            pal.text
        };
        canvas.text(
            f,
            &txt,
            (cx, label_y),
            label_size,
            0.5,
            0.02,
            Ink::new(text_col, (0.68 + 0.28 * f32::from(is_hovered)) * reveal),
        );

        if show_glyph {
            if let Some(btn) = tile.action.hotkey {
                let glyph = btn.glyph(cfg.glyph_style, params.detected_glyph_style);
                canvas.text(
                    f,
                    glyph,
                    (cx, cy + 10.0),
                    10.0,
                    0.5,
                    0.03,
                    Ink::new(pal.accent, 0.80 * reveal),
                );
            }
        }
    }

    [cx, cy, hw, hh, r]
}

/// Render parameters for one interactive bedside or doorway [`WallButton`].
#[derive(Debug, Clone, PartialEq)]
pub struct WallButtonRenderParams {
    /// Button definition (label, icon, enabled).
    pub button: WallButton,
    /// Output width in pixels.
    pub width: u32,
    /// Output height in pixels.
    pub height: u32,
    /// Active dark-room skin.
    pub skin: SpatialMenuSkin,
    /// Custom accent RGB when `skin == CustomAccent`.
    pub custom_accent: [u8; 3],
    /// Backing darkness (`0.0..=0.85`).
    pub backing_opacity: f32,
    /// Radial dwell fill confirmation (`0.0..=1.0` over `350 ms` default).
    pub dwell_progress: f32,
    /// Brief press confirmation flash (`0.0..=1.0`).
    pub pressed_flash: f32,
    /// Evening Wind-Down luminance cap (`0.05..=1.0`).
    pub night_luma_cap: f32,
}

impl WallButtonRenderParams {
    /// Creates default render parameters for a wall button.
    #[must_use]
    pub fn new(button: WallButton) -> Self {
        Self {
            button,
            width: WALL_BUTTON_SIZE.0,
            height: WALL_BUTTON_SIZE.1,
            skin: SpatialMenuSkin::MinimalGlass,
            custom_accent: [96, 178, 255],
            backing_opacity: 0.72,
            dwell_progress: 0.0,
            pressed_flash: 0.0,
            night_luma_cap: 1.0,
        }
    }
}

/// Renders one dark-room interactive [`WallButton`] frame with radial confirmation arc.
#[must_use]
pub fn render_wall_button_frame(
    params: &WallButtonRenderParams,
    font: Option<&FontRef<'_>>,
) -> Frame {
    if !params.button.enabled {
        return Frame {
            width: 1,
            height: 1,
            rgba: vec![0, 0, 0, 0],
        };
    }

    let w = params.width.max(64);
    let h = params.height.max(48);
    let wf = w as f32;
    let hf = h as f32;
    let cx = wf * 0.5;
    let cy = hf * 0.5;
    let hw = cx - 10.0;
    let hh = cy - 10.0;
    let pal = skin_palette(params.skin, params.custom_accent);
    let rad = pal.corner_radius.min(hw * 0.4).min(hh * 0.4);
    let cap = if params.night_luma_cap.is_finite() {
        params.night_luma_cap.clamp(0.05, 1.0)
    } else {
        1.0
    };
    let dwell = params.dwell_progress.clamp(0.0, 1.0);
    let flash = params.pressed_flash.clamp(0.0, 1.0);

    let mut canvas = Canvas::new(w, h);
    let active = dwell > 0.01 || flash > 0.01;
    let outline_col = if active { pal.accent } else { pal.border };
    canvas.rounded_outline(
        cx,
        cy,
        hw,
        hh,
        rad,
        pal.stroke_width + if active { 0.8 } else { 0.0 },
        Ink::new(outline_col, if active { 0.86 } else { 0.58 }).glow(pal.glow, 7.0),
    );
    if flash > 0.01 {
        canvas.rounded(cx, cy, hw, hh, rad, Ink::new(pal.accent, 0.24 * flash));
    }

    let badge_x = cx - hw + 34.0;
    let ring_r = 18.0;
    canvas.ring(badge_x, cy, ring_r, 1.8, Ink::new(pal.border, 0.45));
    if dwell > 0.01 {
        canvas.arc(
            badge_x,
            cy,
            ring_r,
            3.5,
            -FRAC_PI_2,
            dwell * TAU,
            Ink::new(pal.accent, 0.92).glow(pal.glow + 0.15, 7.0),
        );
    }

    if let Some(f) = font {
        canvas.text(
            f,
            params.button.icon.glyph(),
            (badge_x, cy),
            16.0,
            0.5,
            0.0,
            Ink::new(pal.accent, 0.88),
        );
        let text_left = badge_x + ring_r + 14.0;
        let max_w = (cx + hw - 14.0 - text_left).max(32.0);
        let raw_label = if params.button.label.trim().is_empty() {
            "Action"
        } else {
            params.button.label.trim()
        };
        let label = trim_to_width(f, raw_label, max_w, 16.0);
        canvas.text(
            f,
            &label,
            (text_left, cy),
            16.0,
            0.0,
            0.02,
            Ink::new(pal.text, 0.88),
        );
    }

    let mut frame = canvas.into_frame((0.82 * cap).clamp(0.05, 0.82));
    apply_dark_plates(
        &mut frame,
        &[[cx, cy, hw, hh, rad]],
        pal.plate_rgb,
        params.backing_opacity.clamp(0.0, 0.85),
        cap,
    );
    frame
}

fn trim_to_width(font: &FontRef<'_>, text: &str, max_w: f32, size: f32) -> String {
    if Canvas::measure(font, text, size, 0.02) <= max_w {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let mut cand = out.clone();
        cand.push(ch);
        cand.push_str("...");
        if Canvas::measure(font, &cand, size, 0.02) > max_w {
            break;
        }
        out.push(ch);
    }
    if out.is_empty() {
        "...".to_string()
    } else {
        out.push_str("...");
        out
    }
}

fn apply_dark_plates(
    frame: &mut Frame,
    plates: &[[f32; 5]],
    plate_rgb: [f32; 3],
    opacity: f32,
    cap: f32,
) {
    if plates.is_empty() || opacity <= 0.005 {
        return;
    }
    let bg_a = (opacity.clamp(0.0, 0.85) * 255.0).clamp(0.0, 220.0);
    let bg_rgb = [
        (plate_rgb[0] * cap).clamp(0.0, 180.0),
        (plate_rgb[1] * cap).clamp(0.0, 180.0),
        (plate_rgb[2] * cap).clamp(0.0, 180.0),
    ];
    let (w, h) = (frame.width, frame.height);
    for y in 0..h {
        let py = y as f32 + 0.5;
        for x in 0..w {
            let px = x as f32 + 0.5;
            let mut cov = 0.0_f32;
            for &[cx, cy, hw, hh, rad] in plates {
                let d = rounded_box(px, py, cx, cy, hw, hh, rad);
                cov = cov.max((0.5 - d).clamp(0.0, 1.0));
                if cov >= 0.999 {
                    break;
                }
            }
            if cov <= 0.0 {
                continue;
            }
            let idx = (y as usize * w as usize + x as usize) * 4;
            let fg_a = f32::from(frame.rgba[idx + 3]) / 255.0;
            let bg_eff = (bg_a / 255.0) * cov;
            let out_a = fg_a + bg_eff * (1.0 - fg_a);
            if out_a <= 1e-4 {
                continue;
            }
            for (c, bg) in bg_rgb.iter().enumerate() {
                let fg_c = f32::from(frame.rgba[idx + c]);
                let mixed = (fg_c * fg_a + bg * bg_eff * (1.0 - fg_a)) / out_a;
                frame.rgba[idx + c] = mixed.round().clamp(0.0, 255.0) as u8;
            }
            frame.rgba[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Live [`FrameSource`] rendering one contextual spatial menu snapshot.
pub struct SpatialMenuSource {
    shared: Arc<Mutex<SpatialMenuRenderParams>>,
    font: Option<FontRef<'static>>,
    last: Option<(SpatialMenuRenderParams, Arc<Frame>)>,
}

impl SpatialMenuSource {
    /// Creates a live source backed by shared [`SpatialMenuRenderParams`].
    #[must_use]
    pub fn new(shared: Arc<Mutex<SpatialMenuRenderParams>>) -> Self {
        Self {
            shared,
            font: crate::banner::font(),
            last: None,
        }
    }
}

fn cached_source_frame<P: Clone + PartialEq>(
    shared: &Arc<Mutex<P>>,
    last: &mut Option<(P, Arc<Frame>)>,
    render: impl FnOnce(&P) -> Frame,
) -> Arc<Frame> {
    let state = shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    if let Some((prev, frame)) = last {
        if *prev == state {
            return Arc::clone(frame);
        }
    }
    let frame = Arc::new(render(&state));
    *last = Some((state, Arc::clone(&frame)));
    frame
}

impl FrameSource for SpatialMenuSource {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        Some(cached_source_frame(&self.shared, &mut self.last, |s| {
            render_spatial_menu_frame(s, self.font.as_ref())
        }))
    }

    fn is_live(&self) -> bool {
        true
    }

    fn rests(&self) -> bool {
        true
    }
}

/// Live [`FrameSource`] rendering one interactive [`WallButton`].
pub struct WallButtonSource {
    shared: Arc<Mutex<WallButtonRenderParams>>,
    font: Option<FontRef<'static>>,
    last: Option<(WallButtonRenderParams, Arc<Frame>)>,
}

impl WallButtonSource {
    /// Creates a live source backed by shared [`WallButtonRenderParams`].
    #[must_use]
    pub fn new(shared: Arc<Mutex<WallButtonRenderParams>>) -> Self {
        Self {
            shared,
            font: crate::banner::font(),
            last: None,
        }
    }
}

impl FrameSource for WallButtonSource {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        Some(cached_source_frame(&self.shared, &mut self.last, |s| {
            render_wall_button_frame(s, self.font.as_ref())
        }))
    }

    fn is_live(&self) -> bool {
        true
    }

    fn rests(&self) -> bool {
        true
    }
}

/// Renders a calm, translucent 1.5 s on-wall transport status pill (`"|| Paused"`, `"Vol 72%"`, etc.).
#[must_use]
pub fn render_transport_hud_frame(
    hud: &lumap_core::widget_controls::WallTransportHud,
    width: u32,
    height: u32,
    skin: SpatialMenuSkin,
    custom_accent: [u8; 3],
    font: Option<&FontRef<'_>>,
) -> Frame {
    let op = hud.opacity();
    if op <= 0.01 {
        return Frame {
            width: 1,
            height: 1,
            rgba: vec![0, 0, 0, 0],
        };
    }
    let (w, h) = (width.max(128), height.max(48));
    let (cx, cy, hw, hh) = (
        w as f32 * 0.5,
        h as f32 * 0.5,
        w as f32 * 0.5 - 6.0,
        h as f32 * 0.5 - 6.0,
    );
    let (pal, rad) = (skin_palette(skin, custom_accent), hh.min(18.0));
    let mut canvas = Canvas::new(w, h);
    let outline_ink = Ink::new(pal.accent, 0.72 * op).glow(pal.glow * 0.6, 5.0);
    canvas.rounded_outline(cx, cy, hw, hh, rad, 1.8, outline_ink);
    if let Some(f) = font {
        let mut draw_line = |txt: &str, y: f32, sz: f32, col: [f32; 3], a: f32| {
            let s = trim_to_width(f, txt, hw * 1.75, sz);
            canvas.text(f, &s, (cx, y), sz, 0.5, 0.02, Ink::new(col, a * op));
        };
        let ty = if hud.sublabel.is_some() { cy - 7.0 } else { cy };
        draw_line(&hud.label, ty, 14.0, pal.text, 0.92);
        if let Some(sub) = &hud.sublabel {
            draw_line(sub, cy + 8.0, 10.5, pal.muted, 0.78);
        }
    }
    let cap: f32 = if hud.night_calm { 0.45 } else { 0.85 };
    let mut frame = canvas.into_frame((0.78 * cap).clamp(0.05, 0.78));
    apply_dark_plates(
        &mut frame,
        &[[cx, cy, hw, hh, rad]],
        pal.plate_rgb,
        0.72 * op,
        cap,
    );
    frame
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::spatial_menu::{
        compute_menu_layout, InputModality, LayoutInput, MenuTargetKind, WallButtonIcon,
    };

    fn premul_max(f: &Frame) -> u8 {
        f.rgba
            .chunks_exact(4)
            .map(|px| {
                let a = u16::from(px[3]);
                let r = (u16::from(px[0]) * a / 255) as u8;
                let g = (u16::from(px[1]) * a / 255) as u8;
                let b = (u16::from(px[2]) * a / 255) as u8;
                r.max(g).max(b)
            })
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn renders_all_six_skins_and_four_animations_without_white_flood() {
        let font = crate::banner::font();
        let target = MenuTargetKind::MemoryPin {
            id: "keys".into(),
            title: "Grab keys".into(),
            surface_id: "wall".into(),
            anchor: [0.5, 0.5],
            has_timer: true,
        };

        for skin in SpatialMenuSkin::ALL {
            for anim_style in SpatialMenuAnimation::ALL {
                let cfg = SpatialMenuConfig {
                    enabled: true,
                    skin: *skin,
                    animation: *anim_style,
                    custom_accent: [220, 120, 80],
                    ..Default::default()
                };
                let layout = compute_menu_layout(&LayoutInput {
                    target: &target,
                    modality: InputModality::GyroPointer,
                    config: &cfg,
                    pointer_pos: Some([0.58, 0.48]),
                    prev_menu_center: Some([0.50, 0.50]),
                    follow_lerp: 0.5,
                });
                let mut anim = MenuAnimState {
                    open: true,
                    open_progress: 0.85,
                    ..Default::default()
                };
                anim.advance(
                    0.08,
                    lumap_core::spatial_menu::MenuAnimInput {
                        style: *anim_style,
                        calm: false,
                        hovered: true,
                        clicked: true,
                    },
                );
                let mut params = SpatialMenuRenderParams::new(cfg, layout, "Grab keys");
                params.anim = anim;
                params.hovered_index = Some(0);
                params.dwell_progress = 0.65;
                params.dwell_destructive = false;
                params.pointer_pos = Some([0.58, 0.48]);

                let frame = render_spatial_menu_frame(&params, font.as_ref());
                assert_eq!((frame.width, frame.height), MENU_CANVAS_SIZE);
                assert!(
                    premul_max(&frame) < 235,
                    "skin {skin:?} must not glare white"
                );
                assert!(
                    frame.rgba.chunks_exact(4).any(|px| px[3] > 20),
                    "skin {skin:?} / anim {anim_style:?} rendered lit pixels"
                );
            }
        }
    }

    #[test]
    fn wall_button_renders_radial_fill_and_respects_night_luma_cap() {
        let font = crate::banner::font();
        let btn = WallButton {
            id: "lamp".into(),
            label: "Bedside lamp".into(),
            surface_id: "wall".into(),
            anchor: [0.3, 0.7],
            icon: WallButtonIcon::Light,
            dwell_ms: 350,
            enabled: true,
            ..Default::default()
        };
        let mut day = WallButtonRenderParams::new(btn.clone());
        day.dwell_progress = 0.55;
        day.night_luma_cap = 1.0;

        let mut night = day.clone();
        night.night_luma_cap = 0.35;

        let day_frame = render_wall_button_frame(&day, font.as_ref());
        let night_frame = render_wall_button_frame(&night, font.as_ref());
        assert_eq!((day_frame.width, day_frame.height), WALL_BUTTON_SIZE);
        assert!(premul_max(&day_frame) < 225);
        assert!(premul_max(&night_frame) < premul_max(&day_frame));

        let hud_d = lumap_core::widget_controls::WallTransportHud::trigger(
            "wall",
            "Vol 72%",
            Some("Ocean".into()),
            false,
            false,
        );
        let hud_c = lumap_core::widget_controls::WallTransportHud::trigger(
            "wall",
            "Vol 72%",
            Some("Ocean".into()),
            true,
            true,
        );
        let (sk, acc) = (SpatialMenuSkin::MinimalGlass, [96, 178, 255]);
        let fd = render_transport_hud_frame(&hud_d, 256, 64, sk, acc, font.as_ref());
        let fc = render_transport_hud_frame(&hud_c, 256, 64, sk, acc, font.as_ref());
        assert_eq!((fd.width, fd.height), (256, 64));
        assert!(premul_max(&fc) < premul_max(&fd));
    }
}
