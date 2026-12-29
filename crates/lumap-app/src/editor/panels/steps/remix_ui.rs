//! Step 1 remix UI for Library tiles ("Change this"): up to six plain-word sliders mapped to
//! live `/source/<id>/remix/<slider>` addresses, numeric entry, hover address readout,
//! "Back to how it was", "Surprise me", "Keep as mine", and the tinted "Mine" shelf section.

use super::super::super::super::Editor;
use super::super::library_menu::LibraryMenu;
use super::Tile;
use eframe::egui::{self, Color32, RichText};
use lumap_core::looks::LOOKS;
use lumap_core::made::one_door::CHANGE_THIS_LABEL;
use lumap_core::made::MadeKind;
use lumap_core::project::SourceKind;
use lumap_core::tile_remix::{RemixShelf, RemixSlider, RemixValues, TileRemix};
use std::path::PathBuf;

/// Button label shown on the Library menu and card header.
pub const CHANGE_THIS: &str = CHANGE_THIS_LABEL;
/// Restores every slider to the tile's original values.
pub const BACK_TO_ORIGINAL: &str = "Back to how it was";
/// Picks a deterministic, tasteful variation across enabled sliders.
pub const SURPRISE_ME: &str = "Surprise me";
/// Keeps the current draft on the user's "Mine" shelf under the entered name.
pub const KEEP_AS_MINE: &str = "Keep as mine";
/// Header of the user's saved remixes shelf in the Library.
pub const MINE_SECTION: &str = "Mine";

/// One active "Change this" draft being edited in the Library.
#[derive(Debug, Clone)]
pub struct OpenRemix {
    /// Working remix draft holding original and edited slider values.
    pub draft: TileRemix,
    /// Matching show source id when live edits can drive the wall immediately.
    pub source_id: Option<String>,
    /// Display name of the original tile.
    pub base_name: String,
    /// Original source tint RGBA captured before live remix edits.
    base_color: Option<[f32; 4]>,
    /// Original generator speed captured before live remix edits.
    base_speed: Option<f32>,
    /// Name typed into the "Keep as mine" field.
    pub keep_name: String,
    /// Last validation or save message shown beside the button.
    pub error: Option<String>,
    seed: u64,
}

/// Library-owned state for the active remix draft and saved "Mine" shelf.
#[derive(Debug, Default)]
pub struct RemixState {
    /// Active "Change this" draft panel, if open.
    pub open: Option<OpenRemix>,
    /// Saved remixes shown under "Mine".
    pub shelf: RemixShelf,
    loaded_dir: Option<PathBuf>,
    custom_dir: Option<PathBuf>,
}

impl RemixState {
    /// Forces persistence to `dir` (used by tests to simulate restarts).
    #[cfg(test)]
    pub fn set_dir(&mut self, dir: PathBuf) {
        self.custom_dir = Some(dir);
        self.loaded_dir = None;
    }

    fn storage_dir(&self, editor: &Editor) -> Option<PathBuf> {
        if let Some(dir) = &self.custom_dir {
            return Some(dir.clone());
        }
        let dir = editor.base_dir();
        (!dir.as_os_str().is_empty()).then_some(dir)
    }

    fn sync_from_disk(&mut self, editor: &Editor) {
        let dir = self.storage_dir(editor);
        if dir == self.loaded_dir {
            return;
        }
        self.shelf = dir
            .as_deref()
            .map_or_else(RemixShelf::new, RemixShelf::load_from_dir);
        self.loaded_dir = dir;
    }
}

/// Builds an [`OpenRemix`] draft for a remixable Library tile, returning `None` for setup tools.
#[must_use]
pub fn tile_to_remix(editor: &Editor, tile: &Tile) -> Option<OpenRemix> {
    let (kind, base_id, base_name, source_id) = tile_meta(editor, tile)?;
    let (base_color, base_speed, base_values) = capture_base(editor, source_id.as_deref());
    let draft = TileRemix::new(
        lumap_core::tile_remix::slug_id(&base_name),
        format!("My {base_name}"),
        kind,
        base_id,
        1,
        base_values,
    )
    .ok()?;
    Some(OpenRemix {
        keep_name: format!("My {base_name}"),
        draft,
        source_id,
        base_name,
        base_color,
        base_speed,
        error: None,
        seed: 1,
    })
}

fn tile_meta(editor: &Editor, tile: &Tile) -> Option<(MadeKind, String, String, Option<String>)> {
    match tile {
        Tile::Look(i) => {
            let look = LOOKS.get(*i)?;
            let sid = look.source_id();
            let live = editor.project.source(&sid).map(|_| sid);
            Some((
                MadeKind::Look,
                format!("look:{}", look.source_id()),
                look.name.to_string(),
                live,
            ))
        }
        Tile::Room(effect) => Some((
            MadeKind::RoomEffect,
            format!("roomfx:{effect:?}"),
            effect.label().to_string(),
            None,
        )),
        Tile::Paint(input) => Some((
            MadeKind::RoomEffect,
            format!("paint:{input:?}"),
            input.label().to_string(),
            None,
        )),
        Tile::Light(shape) => Some((
            MadeKind::Look,
            format!("light:{shape:?}"),
            shape.label().to_string(),
            None,
        )),
        Tile::Pet => Some((
            MadeKind::WallApp,
            "pet:mote".to_string(),
            "Mote Pet".to_string(),
            None,
        )),
        Tile::Illusion(shape) => Some((
            MadeKind::Mask,
            format!("illusion:{shape:?}"),
            shape.label().to_string(),
            None,
        )),
        Tile::Widget(preset) => Some((
            MadeKind::WallApp,
            format!("widget:{preset:?}"),
            preset.label().to_string(),
            None,
        )),
        Tile::Source(id) => source_meta(editor, id),
        other => simple_tile_meta(editor, other),
    }
}

fn source_meta(editor: &Editor, id: &str) -> Option<(MadeKind, String, String, Option<String>)> {
    let src = editor.project.source(id)?;
    let kind = match &src.kind {
        SourceKind::Generator { .. } => MadeKind::Look,
        SourceKind::Room { .. } | SourceKind::Paint { .. } => MadeKind::RoomEffect,
        SourceKind::Widget(_) | SourceKind::Pet(_) => MadeKind::WallApp,
        _ => MadeKind::Mask,
    };
    Some((
        kind,
        format!("source:{id}"),
        id.to_string(),
        Some(id.to_string()),
    ))
}

fn simple_tile_meta(
    editor: &Editor,
    tile: &Tile,
) -> Option<(MadeKind, String, String, Option<String>)> {
    match tile {
        Tile::White => Some((
            MadeKind::Look,
            "light:white".to_string(),
            "White".to_string(),
            editor
                .project
                .source("light-white")
                .map(|_| "light-white".to_string()),
        )),
        Tile::SolidLight(i) => Some((
            MadeKind::Look,
            format!("solid:{i}"),
            super::SOLID_PRESETS
                .get(*i)
                .map_or("Solid light", |p| {
                    lumap_core::library::Item::SolidLight(p.0).name()
                })
                .to_string(),
            None,
        )),
        Tile::LastLight => Some((
            MadeKind::RoomEffect,
            "roomfx:last_light".to_string(),
            "Last Light".to_string(),
            None,
        )),
        Tile::BorrowColour => Some((
            MadeKind::RoomEffect,
            "roomfx:borrow_colour".to_string(),
            "Borrow a Colour".to_string(),
            None,
        )),
        Tile::HiddenStrip => Some((
            MadeKind::RoomEffect,
            "roomfx:hidden_strip".to_string(),
            "Hidden Strip Lights".to_string(),
            None,
        )),
        Tile::SnowDome => Some((
            MadeKind::RoomEffect,
            "roomfx:snow_dome".to_string(),
            "Dome over Your Mug".to_string(),
            None,
        )),
        Tile::Camera => Some((
            MadeKind::Mask,
            "input:camera".to_string(),
            "Camera".to_string(),
            None,
        )),
        Tile::Screen => Some((
            MadeKind::Mask,
            "input:screen".to_string(),
            "Screen".to_string(),
            None,
        )),
        _ => None,
    }
}

fn capture_base(
    editor: &Editor,
    source_id: Option<&str>,
) -> (Option<[f32; 4]>, Option<f32>, RemixValues) {
    let mut base = RemixValues::default();
    let Some(src) = source_id.and_then(|id| editor.project.source(id)) else {
        return (None, None, base);
    };
    match &src.kind {
        SourceKind::Generator {
            speed,
            color,
            audio_reactive,
            ..
        } => {
            base.reacts_to_music = if *audio_reactive { 0.8 } else { 0.0 };
            (Some(*color), Some(*speed), base)
        }
        SourceKind::Solid { color, .. } => (Some(*color), None, base),
        _ => (None, None, base),
    }
}

/// Opens the "Change this" remix panel for `tile`.
pub fn open_for_tile(editor: &Editor, state: &mut RemixState, tile: &Tile) {
    state.sync_from_disk(editor);
    state.open = tile_to_remix(editor, tile);
}

/// Handles a pending `Pick::ChangeThis` emitted by [`LibraryMenu`].
pub fn apply_menu_pick(editor: &Editor, state: &mut RemixState, menu: &mut LibraryMenu) {
    if let Some(tile) = menu.take_change_this() {
        open_for_tile(editor, state, &tile);
    }
}

/// Saves the open draft into `"Mine"` and persists it to `<show_dir>/remixes/<id>.json`.
pub fn keep_current(editor: &Editor, state: &mut RemixState) -> Result<String, String> {
    let storage = state.storage_dir(editor);
    state.sync_from_disk(editor);
    let Some(open) = state.open.as_mut() else {
        return Err("Nothing is open to keep.".to_string());
    };
    let name = open.keep_name.trim().to_string();
    if name.is_empty() {
        let msg = "Give it a name first.".to_string();
        open.error = Some(msg.clone());
        return Err(msg);
    }
    let kind = open.draft.made_kind().unwrap_or(MadeKind::Look);
    let id = state.shelf.unique_id(&name);
    let mut kept = TileRemix::new(
        id,
        name,
        kind,
        open.draft.base_id.clone(),
        open.draft.base_version,
        open.draft.base_values,
    )
    .map_err(|e| e.to_string())?;
    kept.values = open.draft.values;
    if let Some(dir) = storage {
        if let Err(err) = RemixShelf::save_one_to_dir(&dir, &kept) {
            let msg = err.to_string();
            open.error = Some(msg.clone());
            return Err(msg);
        }
    }
    let saved_id = state.shelf.keep(kept).map_err(|e| e.to_string())?;
    open.error = None;
    Ok(saved_id)
}

/// Applies the draft's live values to the matching source in `editor.project` (undoable).
pub fn apply_live(editor: &mut Editor, open: &OpenRemix) {
    let Some(sid) = open.source_id.as_deref() else {
        return;
    };
    if editor.project.source(sid).is_none() {
        return;
    }
    let vals = open.draft.values;
    let base_color = open.base_color;
    let base_speed = open.base_speed;
    let sid_owned = sid.to_string();
    let changed = editor.edit_named("Change tile", |p| {
        let Some(src) = p.sources.iter_mut().find(|src| src.id == sid_owned) else {
            return;
        };
        match &mut src.kind {
            SourceKind::Generator {
                speed,
                color,
                audio_reactive,
                ..
            } => {
                if let Some(bs) = base_speed {
                    *speed = (bs * vals.speed as f32).clamp(0.0, 10.0);
                }
                if let Some(bc) = base_color {
                    *color = apply_tint_and_strength(bc, vals.colour, vals.how_much);
                }
                *audio_reactive = vals.reacts_to_music >= 0.5;
            }
            SourceKind::Solid { color, .. } => {
                if let Some(bc) = base_color {
                    *color = apply_tint_and_strength(bc, vals.colour, vals.how_much);
                }
            }
            _ => {}
        }
    });
    if changed {
        editor.reload_sources();
    }
}

fn apply_tint_and_strength(base: [f32; 4], hue_shift: f64, how_much: f64) -> [f32; 4] {
    let tint = lumap_core::tile_remix::tint_for_colour(hue_shift);
    let mix = if hue_shift.abs() < 1e-4 { 0.0 } else { 0.45 };
    let gain = how_much.clamp(0.0, 1.0) as f32;
    let chan =
        |b: f32, t: u8| ((b * (1.0 - mix) + (f32::from(t) / 255.0) * mix) * gain).clamp(0.0, 1.0);
    [
        chan(base[0], tint[0]),
        chan(base[1], tint[1]),
        chan(base[2], tint[2]),
        base[3],
    ]
}

/// Renders the active "Change this" panel when a tile is being remixed.
pub fn panel(ui: &mut egui::Ui, editor: &mut Editor, state: &mut RemixState) {
    state.sync_from_disk(editor);
    let Some(mut open) = state.open.take() else {
        return;
    };
    let mut keep_open = true;
    let mut changed = false;
    crate::theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{CHANGE_THIS}: {}", open.base_name))
                    .family(crate::theme::strong_family()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Close").clicked() {
                    keep_open = false;
                }
            });
        });
        let addr_id = open.source_id.as_ref().unwrap_or(&open.draft.id).clone();
        let sliders = open.draft.sliders.clone();
        for slider in sliders {
            changed |= slider_row(ui, &mut open.draft, slider, &addr_id);
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button(BACK_TO_ORIGINAL).clicked() {
                open.draft.reset_to_original();
                changed = true;
            }
            if ui.button(SURPRISE_ME).clicked() {
                open.seed = open.seed.wrapping_add(1);
                open.draft.surprise_me(open.seed);
                changed = true;
            }
        });
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut open.keep_name)
                    .desired_width((ui.available_width() - 108.0).max(80.0))
                    .hint_text("Name for yours"),
            );
            if ui.button(KEEP_AS_MINE).clicked() {
                state.open = Some(open.clone());
                if keep_current(editor, state).is_ok() {
                    if let Some(updated) = state.open.take() {
                        open = updated;
                    }
                    editor.status =
                        format!("Kept \"{}\" in {MINE_SECTION}.", open.keep_name.trim());
                } else if let Some(updated) = state.open.take() {
                    open = updated;
                }
            }
        });
        if let Some(err) = &open.error {
            ui.colored_label(crate::theme::LIVE, err);
        }
    });
    if changed {
        apply_live(editor, &open);
    }
    if keep_open {
        state.open = Some(open);
    }
}

fn slider_row(
    ui: &mut egui::Ui,
    draft: &mut TileRemix,
    slider: RemixSlider,
    addr_id: &str,
) -> bool {
    let (lo, hi) = slider.range();
    let mut val = draft.get_slider(slider);
    let hover = slider
        .address(addr_id)
        .map_or_else(|_| slider.key().to_string(), |a| a.to_string());
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(slider.label()).on_hover_text(&hover);
        let resp = ui
            .add(egui::Slider::new(&mut val, lo..=hi).show_value(false))
            .on_hover_text(&hover);
        let num = ui
            .add(egui::DragValue::new(&mut val).range(lo..=hi).speed(0.02))
            .on_hover_text(&hover);
        if resp.changed() || num.changed() {
            let _ = draft.set_slider(slider, val);
            changed = true;
        }
    });
    changed
}

/// Renders the `"Mine"` shelf section holding saved remixes with tinted swatch badges.
pub fn mine_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut RemixState,
    query: &str,
) -> bool {
    state.sync_from_disk(editor);
    let q = query.trim().to_ascii_lowercase();
    let matching: Vec<TileRemix> = state
        .shelf
        .items()
        .iter()
        .filter(|r| {
            q.is_empty()
                || r.name.to_ascii_lowercase().contains(&q)
                || r.base_id.to_ascii_lowercase().contains(&q)
        })
        .cloned()
        .collect();
    if matching.is_empty() {
        return false;
    }
    crate::theme::section_header(ui, &format!("{MINE_SECTION} ({})", matching.len()));
    let mut reopen: Option<TileRemix> = None;
    let mut remove_id: Option<String> = None;
    ui.horizontal_wrapped(|ui| {
        for remix in &matching {
            let [r, g, b] = remix.shelf_tint();
            let swatch = Color32::from_rgb(r, g, b);
            ui.horizontal(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 3.0, swatch);
                if ui
                    .button(&remix.name)
                    .on_hover_text(format!("Based on {}", remix.base_id))
                    .clicked()
                {
                    reopen = Some(remix.clone());
                }
                if ui
                    .small_button("x")
                    .on_hover_text("Remove from Mine")
                    .clicked()
                {
                    remove_id = Some(remix.id.clone());
                }
            });
        }
    });
    if let Some(id) = remove_id {
        state.shelf.remove(&id);
        if let Some(dir) = state.storage_dir(editor) {
            RemixShelf::remove_from_dir(&dir, &id);
        }
    }
    if let Some(remix) = reopen {
        state.open = Some(OpenRemix {
            keep_name: remix.name.clone(),
            base_name: remix.name.clone(),
            draft: remix,
            source_id: None,
            base_color: None,
            base_speed: None,
            error: None,
            seed: 1,
        });
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_core::project::Project;

    fn test_editor() -> Editor {
        let mut p = Project::default();
        if let Some(look) = LOOKS.first() {
            p.sources.push(lumap_core::project::Source {
                id: look.source_id(),
                kind: look.source_kind(),
            });
        }
        Editor::new(p, None)
    }

    #[test]
    fn every_remixable_builtin_tile_has_at_least_three_sliders() {
        let editor = test_editor();
        for tile in [
            Tile::Look(0),
            Tile::Room(lumap_core::project::RoomEffect::Trace),
            Tile::Paint(lumap_core::project::PaintInput::Hand),
            Tile::Light(lumap_core::lamps::LightShape::Lamplight),
            Tile::Pet,
            Tile::White,
            Tile::LastLight,
            Tile::BorrowColour,
            Tile::HiddenStrip,
            Tile::SnowDome,
        ] {
            let open = tile_to_remix(&editor, &tile)
                .unwrap_or_else(|| panic!("expected remix for {tile:?}"));
            assert!(open.draft.sliders.len() >= 3, "{tile:?}");
            assert!(open.draft.sliders.len() <= 6, "{tile:?}");
        }
        assert!(tile_to_remix(&editor, &Tile::FineGridFromScan).is_none());
    }

    #[test]
    fn kept_remix_persists_across_state_restart_and_live_edit_supports_undo() {
        let mut editor = test_editor();
        let tmp = std::env::temp_dir().join(format!("lumap_remix_ui_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);

        let mut state = RemixState::default();
        state.set_dir(tmp.clone());
        open_for_tile(&editor, &mut state, &Tile::Look(0));
        let mut open = state
            .open
            .take()
            .unwrap_or_else(|| panic!("look remix should open"));
        let _ = open.draft.set_slider(RemixSlider::Speed, 1.8);
        open.keep_name = "Bright Party".to_string();
        apply_live(&mut editor, &open);
        assert!(editor.history.undo_len() > 0);
        state.open = Some(open);

        let kept_id = keep_current(&editor, &mut state)
            .unwrap_or_else(|e| panic!("keep_current failed: {e}"));

        // Simulate app restart with a brand-new RemixState pointed at the same directory.
        let mut restarted = RemixState::default();
        restarted.set_dir(tmp.clone());
        restarted.sync_from_disk(&editor);
        let found = restarted
            .shelf
            .get(&kept_id)
            .unwrap_or_else(|| panic!("kept remix must reload after restart"));
        assert_eq!(found.name, "Bright Party");
        assert!((found.get_slider(RemixSlider::Speed) - 1.8).abs() < 1e-9);
        assert!(found.upgraded_from_older_base(2));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
