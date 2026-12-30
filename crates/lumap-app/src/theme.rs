//! Visual style: the REX Technologies `DesignTokens` on a dark theme tuned for a dim control
//! booth, the embedded Inter typeface + bundled tabular monospace, crisp vector icons, shared
//! studio primitives, and the window icon.
//!
//! [`SIGNAL`] (lime) is strictly reserved for selection, active focus, handles, and primary CTA;
//! [`WARNING`] (amber) for unsaved/FPS cautions and Hold Wall; [`LIVE`] (coral) for broadcasting,
//! recording, and learn mode; [`DANGER`] / [`DANGER_FG`] (crimson) for errors, panic blackout, and
//! lost projectors. [`visuals`] returns the egui visuals, [`fonts`] the font definitions, and
//! [`icon`] draws the window icon into an RGBA buffer.

pub mod icons;
pub mod primitives;
mod switches;

#[cfg(test)]
mod tests;

pub use primitives::{
    card_frame, danger_button, empty_state, interactive_pill, interactive_pill_solid, keycap,
    modal_frame, notice, pill, pill_tone, primary_button, primary_button_enabled,
    primary_button_large, primary_button_wide, section_header, toast_frame, workspace_tab,
    PillTone, SectionCollapsingHeader,
};
pub use switches::{
    choice, expands, more, named, says_on, secret, section_line, toggle, Switch, TARGET,
};

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, RichText, Stroke,
    TextStyle,
};
use std::sync::Arc;

/// Unified palette, typography metrics, and spacing tokens for lumap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DesignTokens {
    /// Page background, the darkest tone.
    pub ink: Color32,
    /// Panels and cards.
    pub panel: Color32,
    /// Windows, menus, and raised interactive controls.
    pub raised: Color32,
    /// Hover fill for buttons and list rows.
    pub hover: Color32,
    /// Hairlines and subtle borders.
    pub line: Color32,
    /// Primary body text.
    pub text: Color32,
    /// Secondary muted text and labels.
    pub muted: Color32,
    /// Active focus, selection, handles, and primary CTA accent.
    pub signal: Color32,
    /// Caution / degraded state: unsaved indicator, FPS < 30, Hold Wall, eco/battery.
    pub warning: Color32,
    /// On-air broadcasting state: Show Mode live, recording, learn active.
    pub live: Color32,
    /// Error / panic state border & fill: errors, FPS < 20, panic blackout, lost projector.
    pub danger: Color32,
    /// High-contrast crimson foreground for error text on `panel` and `raised` surfaces.
    pub danger_fg: Color32,
    /// Informational accent: topics, camera hints, tags.
    pub info: Color32,
    /// Unreached camera shadow diagnostic tint.
    pub overlay_shadow: Color32,
    /// Room-clutter / feature diagnostic tint.
    pub overlay_clutter: Color32,
    /// Repeating per-projector canvas outline palette.
    pub surface_accents: [Color32; 6],
    /// Fixed top workspace bar height in points.
    pub top_bar_height: f32,
    /// Bottom info/telemetry status bar height in points.
    pub status_bar_height: f32,
    /// Standard compact row height for outliners and property rows.
    pub row_height: f32,
    /// Vertical gap between stacked cards/sections.
    pub section_gap: f32,
    /// Standard spacing between sibling items.
    pub item_gap: f32,
    /// Card inner margin in points.
    pub card_padding: i8,
    /// Modal inner margin in points.
    pub modal_padding: i8,
    /// Small control corner radius.
    pub radius_sm: u8,
    /// Card / toast corner radius.
    pub radius_md: u8,
    /// Modal window corner radius.
    pub radius_lg: u8,
    /// Pill / status chip corner radius.
    pub radius_pill: u8,
}

impl DesignTokens {
    /// Canonical lumap dark studio palette and layout scale.
    pub const fn dark() -> Self {
        Self {
            ink: Color32::from_rgb(8, 10, 9),
            panel: Color32::from_rgb(17, 21, 18),
            raised: Color32::from_rgb(24, 30, 25),
            hover: Color32::from_rgb(34, 42, 36),
            line: Color32::from_rgb(41, 48, 42),
            text: Color32::from_rgb(242, 245, 238),
            muted: Color32::from_rgb(150, 158, 148),
            signal: Color32::from_rgb(215, 255, 63),
            warning: Color32::from_rgb(240, 180, 41),
            live: Color32::from_rgb(255, 119, 77),
            danger: Color32::from_rgb(229, 72, 77),
            danger_fg: Color32::from_rgb(245, 98, 103),
            info: Color32::from_rgb(96, 178, 255),
            overlay_shadow: Color32::from_rgb(185, 72, 230),
            overlay_clutter: Color32::from_rgb(245, 165, 66),
            surface_accents: [
                Color32::from_rgb(90, 200, 255),
                Color32::from_rgb(255, 170, 60),
                Color32::from_rgb(120, 230, 120),
                Color32::from_rgb(255, 110, 180),
                Color32::from_rgb(220, 220, 90),
                Color32::from_rgb(180, 140, 255),
            ],
            top_bar_height: 40.0,
            status_bar_height: 26.0,
            row_height: 24.0,
            section_gap: 8.0,
            item_gap: 6.0,
            card_padding: 10,
            modal_padding: 16,
            radius_sm: 4,
            radius_md: 8,
            radius_lg: 12,
            radius_pill: 10,
        }
    }
}

/// Global studio design tokens.
pub const TOKENS: DesignTokens = DesignTokens::dark();

/// Page background, the darkest tone.
pub const INK: Color32 = TOKENS.ink;
/// An opaque selection tint keeps white labels legible over bright canvas artwork.
pub const SELECTED: Color32 = Color32::from_rgb(43, 55, 29);

/// Apply spacing on a preference change, without reloading fonts or changing viewport zoom.
pub fn appearance(ctx: &egui::Context, spacious: bool, still: bool) {
    let id = egui::Id::unique("studio-appearance");
    let next = (spacious, still);
    if ctx.data(|d| d.get_temp::<(bool, bool)>(id)) == Some(next) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(id, next));
    ctx.all_styles_mut(|style| {
        style.animation_time = if still { 0.0 } else { 0.12 };
        style.spacing.interact_size.y = if spacious { 30.0 } else { TOKENS.row_height };
        style.spacing.item_spacing.y = if spacious { 8.0 } else { TOKENS.item_gap };
        style.spacing.button_padding.y = if spacious { 5.0 } else { 4.0 };
        style.text_styles.insert(
            TextStyle::Body,
            FontId::proportional(if spacious { 14.0 } else { 13.0 }),
        );
    });
    ctx.request_repaint();
}
/// Panels and cards.
pub const PANEL: Color32 = TOKENS.panel;
/// Windows, menus and widgets that sit on a panel.
pub const RAISED: Color32 = TOKENS.raised;
/// Hairlines and borders.
pub const LINE: Color32 = TOKENS.line;
/// Body text.
pub const TEXT: Color32 = TOKENS.text;
/// Secondary text.
pub const MUTED: Color32 = TOKENS.muted;
/// Active focus, selection, handles, the active cue, primary actions.
pub const SIGNAL: Color32 = TOKENS.signal;
/// Show mode, recording, learning active.
pub const LIVE: Color32 = TOKENS.live;
/// Hover surface fill for interactive buttons and menus.
pub const HOVER: Color32 = TOKENS.hover;
/// Caution / non-fatal warning: unsaved indicator, FPS < 30, Hold Wall.
pub const WARNING: Color32 = TOKENS.warning;
/// Crimson error / panic / destructive border & fill.
pub const DANGER: Color32 = TOKENS.danger;
/// High-contrast crimson text foreground for error labels on `PANEL`/`RAISED`.
pub const DANGER_FG: Color32 = TOKENS.danger_fg;
/// Informational tag accent (topics, camera overlay hints).
pub const INFO: Color32 = TOKENS.info;
/// Unreached camera shadow diagnostic tint.
pub const OVERLAY_SHADOW: Color32 = TOKENS.overlay_shadow;
/// Room-clutter / feature diagnostic tint.
pub const OVERLAY_CLUTTER: Color32 = TOKENS.overlay_clutter;

/// Accent used for selection, handles and the active cue (the signal colour).
pub const ACCENT: Color32 = SIGNAL;
/// Background of the canvas and output previews.
pub const CANVAS_BG: Color32 = INK;

/// Name under which Inter is registered with egui.
pub const FONT_BODY: &str = "Inter";
/// Name under which `Inter SemiBold` is registered with egui.
pub const FONT_STRONG: &str = "Inter SemiBold";

/// The proportional family that resolves to `Inter SemiBold`.
pub fn strong_family() -> FontFamily {
    FontFamily::Name(Arc::from(FONT_STRONG))
}

/// Tabular monospace font family (bundled `Hack` via `eframe`'s `default_fonts`).
pub fn mono_family() -> FontFamily {
    FontFamily::Monospace
}

/// Body-sized tabular monospace [`RichText`] for numeric readouts, ports, and timecodes.
pub fn mono_text(text: impl Into<String>) -> RichText {
    RichText::new(text.into()).monospace()
}

/// Small tabular monospace [`RichText`] for compact telemetry pills and shortcut keycaps.
pub fn mono_small(text: impl Into<String>) -> RichText {
    RichText::new(text.into()).small().monospace()
}

/// The lumap dark theme.
pub fn visuals() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.weak_text_color = Some(MUTED);
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.window_stroke = Stroke::new(1.0, LINE);
    v.extreme_bg_color = INK;
    v.faint_bg_color = RAISED;
    v.code_bg_color = RAISED;
    v.selection.bg_fill = SELECTED;
    v.selection.stroke = Stroke::new(1.0, SIGNAL);
    v.hyperlink_color = SIGNAL;
    v.warn_fg_color = WARNING;
    v.error_fg_color = DANGER_FG;
    v.widgets.noninteractive.bg_fill = PANEL;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.inactive.bg_fill = Color32::from_rgb(56, 66, 58);
    v.widgets.inactive.weak_bg_fill = RAISED;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Circle;
    v.widgets.hovered.bg_fill = HOVER;
    v.widgets.hovered.weak_bg_fill = HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, SIGNAL);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.active.bg_fill = SELECTED;
    v.widgets.active.weak_bg_fill = SELECTED;
    v.widgets.active.bg_stroke = Stroke::new(1.0, SIGNAL);
    v.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.open.bg_fill = RAISED;
    v.widgets.open.weak_bg_fill = RAISED;
    v.widgets.open.bg_stroke = Stroke::new(1.0, MUTED);
    v.widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(TOKENS.radius_sm);
    }
    v.window_corner_radius = CornerRadius::same(TOKENS.radius_lg);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_shadow.spread = 0;
    v.popup_shadow.spread = 0;
    v.striped = false;
    v
}

/// Inter (OFL 1.1, `assets/fonts/`) ahead of egui's own proportional fonts, keeping egui's
/// bundled tabular monospace font registered under [`FontFamily::Monospace`].
pub fn fonts() -> FontDefinitions {
    let mut f = FontDefinitions::default();
    f.font_data.insert(
        FONT_BODY.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../../assets/fonts/Inter-Regular.ttf"
        ))),
    );
    f.font_data.insert(
        FONT_STRONG.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../../assets/fonts/Inter-SemiBold.ttf"
        ))),
    );
    f.families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, FONT_BODY.to_owned());
    let mut strong = vec![FONT_STRONG.to_owned()];
    strong.extend(
        f.families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default(),
    );
    f.families.insert(strong_family(), strong);
    f
}

/// Every scroll area's bar: a slim solid one (6 px, 4 px from the content) that takes its own
/// room beside the content. egui's default floating bar is invisible until hovered yet senses
/// clicks over the area's rightmost 10 px, above whatever is laid there, so a button at a
/// panel's right edge could not be clicked. The handle takes the widget colours of
/// [`visuals`], so it stays in the REX palette.
#[must_use]
pub fn scroll_style() -> egui::style::ScrollStyle {
    egui::style::ScrollStyle::solid()
}

/// The clipboard emoji (U+1F4CB) egui's colour picker draws its copy button with. Neither
/// Inter nor the fonts egui bundles hold it, so [`clipboard_rasterizer`] draws it.
pub const CLIPBOARD: char = '\u{1F4CB}';

/// A fallback glyph rasterizer that draws [`CLIPBOARD`] (and nothing else) as a small outlined
/// board with a clip on top, standing on the baseline like a letter, so every colour picker's
/// copy button shows a clipboard instead of an empty box. It is only asked about characters no
/// installed font has, and it tints with the text colour like any glyph.
#[must_use]
pub fn clipboard_rasterizer() -> egui::GlyphRasterizer {
    egui::GlyphRasterizer::new("lumap::theme::clipboard", |request| {
        request
            .cluster
            .starts_with(CLIPBOARD)
            .then(|| clipboard_glyph(request.font_size_px))
    })
}

/// The [`CLIPBOARD`] glyph at `font_size_px` physical pixels: white coverage, the pen at the
/// baseline.
fn clipboard_glyph(font_size_px: f32) -> egui::RasterizedGlyph {
    let width = (0.6 * font_size_px).round().max(5.0) as usize;
    let height = (0.75 * font_size_px).round().max(6.0) as usize;
    let stroke = (font_size_px / 13.0).round().max(1.0) as usize;
    let side_bearing = (0.1 * font_size_px).round();
    // The clip: a solid bar across the middle half of the top, overlapping the board's top edge.
    let clip_w = (width / 2).max(2);
    let clip_x = (width - clip_w) / 2;
    let clip_h = (height / 5).max(stroke + 1);
    let board_top = clip_h / 2;
    let mut image = egui::ColorImage::filled([width, height], Color32::TRANSPARENT);
    for y in 0..height {
        for x in 0..width {
            let clip = y < clip_h && (clip_x..clip_x + clip_w).contains(&x);
            let edge = y >= board_top
                && (x < stroke
                    || width - stroke <= x
                    || y < board_top + stroke
                    || height - stroke <= y);
            if clip || edge {
                image[(x, y)] = Color32::WHITE;
            }
        }
    }
    egui::RasterizedGlyph {
        bitmap: egui::GlyphBitmap {
            image,
            offset_px: egui::vec2(side_bearing, -(height as f32)),
            is_color: false,
        },
        advance_px: width as f32 + 2.0 * side_bearing,
    }
}

/// Applies the theme, fonts, spacing and text sizes to a context. Idempotent.
pub fn apply(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.add_glyph_rasterizer(clipboard_rasterizer());
    ctx.set_visuals(visuals());
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, TOKENS.item_gap);
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
        style.spacing.slider_width = 160.0;
        style.spacing.interact_size.y = TOKENS.row_height;
        style.spacing.window_margin = egui::Margin::same(14);
        style.spacing.menu_margin = egui::Margin::same(8);
        style.spacing.scroll = scroll_style();
        style.text_styles = [
            (
                TextStyle::Small,
                FontId::new(12.0, FontFamily::Proportional),
            ),
            (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(13.0, strong_family())),
            (TextStyle::Heading, FontId::new(16.0, strong_family())),
            (TextStyle::Monospace, FontId::new(12.5, mono_family())),
        ]
        .into();
    });
}

/// Draws the app icon: a projector beam (a light wedge in signal) on an ink rounded square,
/// with a bright lens dot. Returns straight-alpha RGBA, row-major.
pub fn icon(size: u32) -> Vec<u8> {
    let n = size.max(8);
    let s = f64::from(n);
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (u, v) = ((f64::from(x) + 0.5) / s, (f64::from(y) + 0.5) / s);
            // Rounded square mask.
            let r = 0.18;
            let (cx, cy) = ((u - 0.5).abs() - (0.5 - r), (v - 0.5).abs() - (0.5 - r));
            let d = (cx.max(0.0).powi(2) + cy.max(0.0).powi(2)).sqrt() + cx.max(cy).min(0.0) - r;
            let alpha = (0.5 - d * s).clamp(0.0, 1.0);
            // Beam: a wedge from the lens at (0.25, 0.5) widening to the right.
            let (lx, ly) = (0.25, 0.5);
            let dx = u - lx;
            let inside_beam = dx > 0.0 && (v - ly).abs() < dx * 0.4 && u < 0.9;
            let beam = if inside_beam {
                (1.0 - dx / 0.9).clamp(0.8, 1.0)
            } else {
                0.0
            };
            let lens = f64::from(u8::from(
                ((u - lx).powi(2) + (v - ly).powi(2)).sqrt() < 0.09,
            ));
            let base = [f64::from(INK.r()), f64::from(INK.g()), f64::from(INK.b())];
            let tint = [
                f64::from(SIGNAL.r()),
                f64::from(SIGNAL.g()),
                f64::from(SIGNAL.b()),
            ];
            let white = [
                f64::from(TEXT.r()),
                f64::from(TEXT.g()),
                f64::from(TEXT.b()),
            ];
            let mut px = [0u8; 4];
            for c in 0..3 {
                let col = base[c] + (tint[c] - base[c]) * beam + (white[c] - base[c]) * lens;
                px[c] = col.clamp(0.0, 255.0).round() as u8;
            }
            px[3] = (alpha * 255.0).round() as u8;
            out.extend_from_slice(&px);
        }
    }
    out
}

/// The icon as eframe wants it.
pub fn icon_data(size: u32) -> egui::IconData {
    let n = size.max(8);
    egui::IconData {
        rgba: icon(n),
        width: n,
        height: n,
    }
}

/// Paints a scannable QR code for `url` in black-on-white (cached as a texture per URL).
pub fn paint_qr(ui: &mut egui::Ui, cache_id: &str, tex_name: &str, url: &str) {
    let key = ui.make_persistent_id(cache_id);
    let cached: Option<(String, egui::TextureHandle, usize)> = ui.ctx().data(|d| d.get_temp(key));
    let (tex, n) = match cached {
        Some((prev, tex, n)) if prev == url => (tex, n),
        _ => {
            let Some((n, modules)) = lumap_control::web::qr_modules(url) else {
                return;
            };
            let mut rgba = Vec::with_capacity(modules.len() * 4);
            for dark in modules {
                let c = if dark { 0u8 } else { 255u8 };
                rgba.extend_from_slice(&[c, c, c, 255]);
            }
            let image = egui::ColorImage::from_rgba_unmultiplied([n, n], &rgba);
            let tex = ui
                .ctx()
                .load_texture(tex_name, image, egui::TextureOptions::NEAREST);
            ui.ctx()
                .data_mut(|d| d.insert_temp(key, (url.to_string(), tex.clone(), n)));
            (tex, n)
        }
    };
    let cell = 3.0;
    let quiet = 4.0 * cell;
    let size = cell * n as f32 + 2.0 * quiet;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    ui.painter().rect_filled(rect, 4.0, Color32::WHITE);
    let inner = rect.shrink(quiet);
    ui.painter().image(
        tex.id(),
        inner,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
}
