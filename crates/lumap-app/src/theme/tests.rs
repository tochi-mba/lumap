#![allow(clippy::float_cmp)]

use super::icons::{icon_button, paint_icon, Icon};
use super::primitives::{ListItem, PropertyContent};
use super::*;
use egui_kittest::kittest::{NodeT as _, Queryable};
use egui_kittest::Harness;

/// WCAG relative luminance of a colour, in sRGB.
fn luminance(c: Color32) -> f64 {
    let channel = |v: u8| {
        let s = f64::from(v) / 255.0;
        if s <= 0.039_28 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
}

/// WCAG contrast ratio between two opaque colours.
pub fn contrast(a: Color32, b: Color32) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[test]
fn icon_has_a_transparent_corner_an_opaque_centre_and_a_bright_lens() {
    let n = 64;
    let px = icon(n);
    assert_eq!(px.len(), (n * n * 4) as usize);
    let at = |x: u32, y: u32| {
        let i = ((y * n + x) * 4) as usize;
        [px[i], px[i + 1], px[i + 2], px[i + 3]]
    };
    assert_eq!(at(0, 0)[3], 0, "corner is outside the rounded square");
    assert_eq!(at(32, 32)[3], 255);
    assert_eq!(
        at(16, 32),
        [TEXT.r(), TEXT.g(), TEXT.b(), 255],
        "lens is text white"
    );
    let beam = at(40, 32);
    assert!(
        beam[1] > beam[0] && beam[0] > beam[2] && beam[1] > 200,
        "beam is signal: {beam:?}"
    );
    let dark = at(40, 4);
    assert!(dark[1] < 40, "outside the beam stays ink: {dark:?}");
    let d = icon_data(4);
    assert_eq!((d.width, d.height), (8, 8), "tiny sizes are clamped");
    assert_eq!(d.rgba.len(), 8 * 8 * 4);
}

#[test]
fn theme_applies_to_a_context_with_inter_and_semantic_tokens() {
    let ctx = egui::Context::default();
    apply(&ctx);
    apply(&ctx);
    let style = ctx.global_style();
    assert_eq!(style.visuals.selection.stroke.color, SIGNAL);
    assert_eq!(style.visuals.panel_fill, PANEL);
    assert_eq!(style.visuals.override_text_color, Some(TEXT));
    assert_eq!(style.visuals.warn_fg_color, TEXT);
    assert_eq!(style.visuals.error_fg_color, TEXT);
    assert_eq!(style.text_styles[&TextStyle::Body].size, 13.0);
    assert_eq!(
        style.text_styles[&TextStyle::Heading].family,
        strong_family()
    );
    assert!(visuals().dark_mode);
    let f = fonts();
    assert!(f.font_data.contains_key(FONT_BODY) && f.font_data.contains_key(FONT_STRONG));
    assert_eq!(f.families[&FontFamily::Proportional][0], FONT_BODY);
    assert_eq!(f.families[&strong_family()][0], FONT_STRONG);
    assert!(
        f.families[&strong_family()].len() > 1,
        "fallbacks follow the strong face"
    );
    assert!(
        !f.families
            .get(&FontFamily::Monospace)
            .is_none_or(Vec::is_empty),
        "bundled monospace font must stay registered"
    );
    assert_eq!(ACCENT, SIGNAL);
    assert_eq!(CANVAS_BG, INK);
    assert_eq!(TOKENS.signal, SIGNAL);
    assert_eq!(TOKENS.live, LIVE);
    assert_ne!(TOKENS.signal, TOKENS.live);
}

#[test]
fn all_semantic_token_pairs_meet_wcag_contrast() {
    // High-contrast body text on every dark background.
    for bg in [INK, PANEL, RAISED] {
        assert!(
            contrast(TEXT, bg) >= 7.0,
            "TEXT on {bg:?}: {}",
            contrast(TEXT, bg)
        );
        assert!(
            contrast(MUTED, bg) >= 4.5,
            "MUTED on {bg:?}: {}",
            contrast(MUTED, bg)
        );
        assert!(contrast(SIGNAL, bg) >= 4.5, "SIGNAL on {bg:?}");
        assert!(contrast(LIVE, bg) >= 4.5, "LIVE on {bg:?}");
    }
    // Dark ink on solid accent fills.
    assert!(contrast(INK, SIGNAL) >= 7.0, "{}", contrast(INK, SIGNAL));
    assert!(contrast(INK, LIVE) >= 4.5, "{}", contrast(INK, LIVE));
    assert!(contrast(SIGNAL, INK) > contrast(MUTED, INK));
    assert_eq!(contrast(TEXT, TEXT), 1.0);
}

#[test]
fn vector_icons_paint_cleanly_across_all_variants() {
    let mut h = Harness::new_ui(|ui| {
        apply(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            for (idx, ic) in Icon::ALL.iter().enumerate() {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                paint_icon(ui.painter(), rect, *ic, TEXT);
                let _ = icon_button(ui, *ic, 16.0, SIGNAL, &format!("Icon {idx}"));
            }
        });
    });
    h.run();
    h.get_by_label("Icon 0");
    h.get_by_label("Icon 24");
}

#[test]
fn branded_widgets_and_studio_primitives_keep_accessible_names_and_toggle() {
    let mut clicks = Vec::new();
    let mut row_clicked = false;
    let mut h = Harness::new_ui(|ui| {
        apply(ui.ctx());
        section_header(ui, "Outputs");
        if primary_button(ui, "GO").clicked() {
            clicks.push("GO");
        }
        if danger_button(ui, "Discard").clicked() {
            clicks.push("Discard");
        }
        pill(ui, "OSC 9000", false);
        pill(ui, "BLACKOUT", true);
        pill_tone(ui, "Ready", PillTone::Signal);
        pill_tone(ui, "Daylight", PillTone::Warning);
        pill_tone(ui, "Offline", PillTone::Danger);
        pill_tone(ui, "Hint", PillTone::Info);
        if interactive_pill(ui, "snap on", PillTone::Signal).clicked() {
            clicks.push("snap on");
        }
        let _ = interactive_pill(ui, "Eco", PillTone::Warning);
        keycap(ui, "Ctrl+K");
        if ListItem::new("wall-left")
            .selected(true)
            .icon(Icon::Layers)
            .mono_meta("1920x1080")
            .badge("Live", PillTone::Live)
            .show(ui)
            .clicked()
        {
            row_clicked = true;
        }
        PropertyContent::new("Blend").show(ui, |ui| ui.label("Normal"));
        SectionCollapsingHeader::new("test-midi-card", "MIDI")
            .default_open(true)
            .status_pill("Off", PillTone::Neutral)
            .show(ui, |ui| {
                ui.label("MIDI body");
            });
        let _ = primary_button_enabled(ui, false, "Disabled Save", "Nothing to save yet.");
        card_frame().show(ui, |ui| ui.label("Card body"));
        modal_frame().show(ui, |ui| ui.label("Modal body"));
        empty_state(ui, "No cues yet", "Store a cue to keep this look.");
    });
    h.run();
    h.get_by_label("Outputs");
    h.get_by_label("OSC 9000");
    h.get_by_label("BLACKOUT");
    h.get_by_label("Ready");
    h.get_by_label("Daylight");
    h.get_by_label("Offline");
    h.get_by_label("Hint");
    h.get_by_label("Eco");
    h.get_by_label("Ctrl+K");
    h.get_by_label("Blend");
    h.get_by_label("Normal");
    h.get_by_label("MIDI body");
    h.get_by_label("Disabled Save");
    h.get_by_label("Card body");
    h.get_by_label("Modal body");
    h.get_by_label("No cues yet");
    h.get_by_label("Store a cue to keep this look.");

    // A card folds and opens again from its title, and says which it is.
    let open = |h: &Harness<'_>| h.get_by_label("MIDI").accesskit_node().data().is_expanded();
    assert_eq!(open(&h), Some(true));
    h.get_by_label("MIDI").click();
    h.run();
    assert!(h.query_by_label("MIDI body").is_none());
    assert_eq!(open(&h), Some(false));
    h.get_by_label("MIDI").click();
    h.run();
    assert!(h.query_by_label("MIDI body").is_some());

    h.get_by_label("GO").click();
    h.run();
    h.get_by_label("Discard").click();
    h.run();
    h.get_by_label("snap on").click();
    h.run();
    h.get_by_label("wall-left").click();
    h.run();
    drop(h);
    assert_eq!(clicks, ["GO", "Discard", "snap on"]);
    assert!(row_clicked);
}

#[test]
fn a_card_headers_pill_stays_on_one_line_beside_a_long_title() {
    const OSC: &str = "Control from other apps (OSC)";
    const PORT: &str = "A controller with a very long port name, number 2";
    for width in [170.0, 230.0, 272.0, 400.0] {
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(width, 300.0))
            .build_ui(|ui| {
                // Applied before the first frame lays anything out: the fonts come with it.
                if ui.ctx().cumulative_frame_nr() == 0 {
                    apply(ui.ctx());
                    ui.ctx().request_repaint();
                    return;
                }
                SectionCollapsingHeader::new("osc", OSC)
                    .status_pill("Off", PillTone::Neutral)
                    .show(ui, |_| {});
                SectionCollapsingHeader::new("midi", "MIDI")
                    .status_pill(PORT, PillTone::Signal)
                    .show(ui, |_| {});
                // A row with next to nothing left.
                ui.horizontal(|ui| {
                    ui.add_space(ui.available_width() - 20.0);
                    pill_tone(ui, "Ready", PillTone::Signal);
                });
            });
        h.run_steps(3);
        for pill in ["Off", PORT, "Ready"] {
            let rect = h.get_by_label(pill).rect();
            assert!(rect.height() < 24.0, "{pill} at {width}: {rect:?}");
            assert!(rect.width() > rect.height(), "{pill} at {width}: {rect:?}");
        }
        for (title, pill) in [(OSC, "Off"), ("MIDI", PORT)] {
            let (title, pill) = (h.get_by_label(title).rect(), h.get_by_label(pill).rect());
            assert!(title.width() > 25.0, "at {width}: {title:?}");
            assert!(
                title.right() <= pill.left(),
                "at {width}: {title:?} {pill:?}"
            );
            assert!(pill.right() <= width, "at {width}: {pill:?}");
        }
    }
}

/// Asks the clipboard rasterizer for `cluster` at 14 px.
fn rasterize_at_14(cluster: &str) -> Option<egui::RasterizedGlyph> {
    let r = clipboard_rasterizer();
    (r.rasterize)(&egui::GlyphRasterizerRequest {
        cluster,
        family: &FontFamily::Proportional,
        font_size_px: 14.0,
        subpixel_offset_px: 0.0,
    })
}

#[test]
fn the_clipboard_rasterizer_draws_the_colour_pickers_copy_glyph_and_nothing_else() {
    assert!(rasterize_at_14("A").is_none());
    assert!(rasterize_at_14("\u{1F4CA}").is_none());
    let Some(glyph) = rasterize_at_14(&CLIPBOARD.to_string()) else {
        panic!("the clipboard is drawn");
    };
    let image = &glyph.bitmap.image;
    let [w, h] = image.size;
    assert!(w >= 5 && h >= 6, "{w}x{h}");
    assert!(
        !glyph.bitmap.is_color,
        "tinted with the text colour like a letter"
    );
    // It stands on the baseline and advances past itself.
    assert_eq!(glyph.bitmap.offset_px.y, -(h as f32));
    assert!(glyph.advance_px > w as f32);
    // The board is hollow, and the clip sits on its top edge between the corners.
    assert_eq!(image[(w / 2, h / 2)], Color32::TRANSPARENT);
    assert_eq!(image[(0, h - 1)], Color32::WHITE);
    assert_eq!(image[(w / 2, 0)], Color32::WHITE);
    assert_eq!(image[(0, 0)], Color32::TRANSPARENT);
}

#[test]
fn apply_installs_the_clipboard_rasterizer_so_no_test_needs_tofu() {
    let label = format!("Copy {CLIPBOARD}");
    let shown = label.clone();
    // The first frame runs before the theme is applied, so the label waits for the flag.
    let mut h = Harness::builder().build_ui_state(
        move |ui, show: &mut bool| {
            if *show {
                ui.label(shown.as_str());
            }
        },
        false,
    );
    apply(&h.ctx);
    h.run_steps(2);
    *h.state_mut() = true;
    // The harness panics on a missing glyph: the label draws because the theme draws it.
    h.run_steps(3);
    h.get_by_label(&label);
}

#[test]
fn studio_gallery_keeps_navigation_and_status_names_at_both_densities() {
    for spacious in [false, true] {
        let mut h = Harness::builder()
            .with_size(egui::vec2(680.0, 480.0))
            .build_ui_state(
                |ui, ready: &mut bool| {
                    if !*ready {
                        return;
                    }
                    ui.horizontal(|ui| {
                        workspace_tab(ui, "Design", true, false);
                        workspace_tab(ui, "Rig", false, true);
                    });
                    section_header(ui, "Output");
                    notice(ui, "Holding wall", Notice::Careful);
                    ui.horizontal(|ui| {
                        primary_button(ui, "Push to wall");
                        danger_button(ui, "Blackout");
                        primary_button_enabled(ui, false, "Unavailable", "Connect a display");
                    });
                    empty_state(ui, "No surfaces", "Select a projector");
                },
                false,
            );
        apply(&h.ctx);
        appearance(&h.ctx, spacious, true);
        h.run_steps(2);
        *h.state_mut() = true;
        h.run_steps(3);
        for label in [
            "Design",
            "Rig",
            "Holding wall",
            "Blackout",
            "Push to wall",
            "Unavailable",
        ] {
            assert!(h.query_by_label(label).is_some(), "{label}");
        }
        assert!(contrast(TEXT, SELECTED) > 4.5);
        assert!(contrast(SIGNAL, SELECTED) > 4.5);
        assert!(
            contrast(MUTED, SELECTED) >= 4.5,
            "MUTED on SELECTED: {}",
            contrast(MUTED, SELECTED)
        );
    }
}

/// Every colour a rectangle is filled or outlined with in what was drawn last.
fn rect_colours(h: &Harness<'_>) -> Vec<Color32> {
    fn of(shape: &egui::Shape, out: &mut Vec<Color32>) {
        match shape {
            egui::Shape::Rect(r) => out.extend([r.fill, r.stroke.color]),
            egui::Shape::Vec(all) => all.iter().for_each(|s| of(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &h.output().shapes {
        of(&clipped.shape, &mut out);
    }
    out
}

/// Whether a colour is near enough to grey to have no hue of its own.
fn is_grey(c: Color32) -> bool {
    let [r, g, b, _] = c.to_array();
    r.max(g).max(b) - r.min(g).min(b) <= 12
}

#[test]
fn signal_and_live_are_the_only_colours_that_mean_something() {
    // `surface_accents` is left out: it only tells projector outlines apart.
    let DesignTokens {
        ink,
        panel,
        raised,
        hover,
        line,
        text,
        muted,
        signal,
        live,
        ..
    } = TOKENS;
    for c in [ink, panel, raised, hover, line, text, muted] {
        assert!(is_grey(c), "{c:?}");
    }
    assert!(!is_grey(signal) && !is_grey(live));

    // A warning, a failure and a piece of information have no colour, and stand apart from a
    // plain pill of the same words by the icon in front.
    let shown = |tone: PillTone| {
        let mut h = Harness::builder().build_ui(move |ui| {
            if ui.ctx().cumulative_frame_nr() == 0 {
                apply(ui.ctx());
                ui.ctx().request_repaint();
                return;
            }
            pill_tone(ui, "Words", tone);
            let _ = interactive_pill(ui, "Press", tone);
        });
        h.run_steps(3);
        h
    };
    let plain = shown(PillTone::Neutral);
    for tone in [PillTone::Warning, PillTone::Danger, PillTone::Info] {
        let h = shown(tone);
        for c in rect_colours(&h) {
            assert!(is_grey(c), "{tone:?}: {c:?}");
        }
        for name in ["Words", "Press"] {
            let (with, without) = (h.get_by_label(name).rect(), plain.get_by_label(name).rect());
            assert!(with.width() > without.width() + 10.0, "{tone:?} {name}");
        }
    }
    assert!(rect_colours(&shown(PillTone::Live)).contains(&LIVE));
}

#[test]
fn a_danger_button_is_outlined_in_the_live_colour_in_both_sizes() {
    for small in [false, true] {
        let mut h = Harness::builder().build_ui(move |ui| {
            if ui.ctx().cumulative_frame_nr() == 0 {
                apply(ui.ctx());
                ui.ctx().request_repaint();
                return;
            }
            let _ = if small {
                danger_button_small(ui, "Delete it")
            } else {
                danger_button(ui, "Delete it")
            };
        });
        h.run_steps(3);
        assert!(rect_colours(&h).contains(&LIVE), "small: {small}");
        h.get_by_label("Delete it");
    }
}
