//! What the Library holds, as a list: the name of every tile, for the command palette and for
//! what is said when a tile is let go on the canvas.

use super::super::describe;
use super::content::{
    is_on, press_tile, LibraryState, Tile, WidgetPreset, PATTERNS, SOLID_PRESETS,
};
use super::content_drop::own_content;
use super::room::{target_projector, NO_GYRO_REASON};
use super::screens_picker::{SCREEN_TILE_KEYWORDS, SCREEN_TILE_NAME};
use crate::editor::canvas::CanvasState;
use crate::editor::Editor;
use lumap_core::illusion::IllusionShape;
use lumap_core::looks::{occasions, LOOKS};
use lumap_core::project::PaintInput;
use lumap_session::scan::fine_grid;

/// One tile of the Library.
pub(in crate::editor) struct Listed {
    /// The tile.
    pub tile: Tile,
    /// What sort of thing it is, in a word or two.
    pub sort: &'static str,
    /// What its tile is called.
    pub name: String,
    /// Words that find it.
    pub about: String,
    /// Why it cannot be put on now.
    pub why_not: Option<&'static str>,
}

/// The name on tile `t`.
pub(super) fn name_of(t: &Tile) -> String {
    match t {
        Tile::Look(i) => LOOKS.get(*i).map_or("Look", |l| l.name),
        Tile::Source(id) => id.as_str(),
        Tile::Widget(preset) => preset.label(),
        Tile::Pattern(pattern) => PATTERNS
            .iter()
            .find(|p| p.1 == *pattern)
            .map_or("Pattern", |p| p.0),
        Tile::FineGrid => fine_grid::NAME,
        Tile::White => "White",
        Tile::SolidLight(i) => SOLID_PRESETS.get(*i).map_or("Light", |p| p.0),
        Tile::LastLight => "Last Light",
        Tile::BorrowColour => "Borrow a Colour",
        Tile::HiddenStrip => "Hidden Strip Lights",
        Tile::SnowDome => "Dome over Your Mug",
        Tile::Room(effect) => effect.label(),
        Tile::Paint(PaintInput::Light) => "Paint with light",
        Tile::Paint(PaintInput::Hand) => "Paint with your hand",
        Tile::Paint(PaintInput::Controller) => "Paint with a controller",
        Tile::Pet => "Mote Pet",
        Tile::Illusion(shape) => shape.label(),
        Tile::Camera => "Camera",
        Tile::Screen => SCREEN_TILE_NAME,
    }
    .to_string()
}

/// Every tile of the Library but the room effects, which the palette puts across the whole room
/// itself. A look that suits `query` the way the Library's own search says it has it among its
/// words, so an occasion finds it.
pub(in crate::editor) fn everything(editor: &Editor, show_made: bool, query: &str) -> Vec<Listed> {
    let mut all = Vec::new();
    let mut add = |tile: Tile, sort, about: String| {
        let why_not = match &tile {
            Tile::Paint(PaintInput::Controller) if !editor.has_gyro_pad() => Some(NO_GYRO_REASON),
            Tile::FineGrid => target_projector(editor, None)
                .and_then(|projector| fine_grid::scan_for(editor, &projector).err()),
            _ => None,
        };
        all.push(Listed {
            name: name_of(&tile),
            tile,
            sort,
            about,
            why_not,
        });
    };
    for (i, look) in LOOKS.iter().enumerate() {
        let suits = if occasions::matches(query, look) {
            query
        } else {
            ""
        };
        let about = format!("{} {} {suits}", look.category().label(), look.blurb);
        add(Tile::Look(i), "Look", about);
    }
    for preset in WidgetPreset::ALL {
        add(Tile::Widget(preset), "Widget", preset.blurb().into());
    }
    add(Tile::Pet, "Creature", "mascot pet interactive".into());
    add(Tile::SnowDome, "3D", "snow dome glass mug shake".into());
    for shape in IllusionShape::ALL {
        add(Tile::Illusion(shape), "3D", "illusion perspective".into());
    }
    for input in [PaintInput::Light, PaintInput::Hand, PaintInput::Controller] {
        add(Tile::Paint(input), "Paint", input.label().into());
    }
    add(Tile::White, "Light", "solid soft edge warmth".into());
    for (i, preset) in SOLID_PRESETS.iter().enumerate() {
        add(Tile::SolidLight(i), "Light", preset.1.into());
    }
    let sunset = "sunset sunrise bedtime night glow";
    add(Tile::LastLight, "Light", sunset.into());
    add(Tile::BorrowColour, "Light", "camera color spill".into());
    add(Tile::HiddenStrip, "Light", "shelf glow behind".into());
    for (_, pattern) in PATTERNS {
        add(Tile::Pattern(pattern), "Test pattern", "set up".into());
    }
    let lines = "set up straight lines check the scan";
    add(Tile::FineGrid, "Test pattern", lines.into());
    add(Tile::Camera, "Live input", "webcam video".into());
    add(Tile::Screen, "Live input", SCREEN_TILE_KEYWORDS.into());
    for source in own_content(editor, show_made) {
        let tile = Tile::Source(source.id.clone());
        add(tile, "In this show", describe(&source.kind));
    }
    all
}

/// Puts tile `t`, found by its name, where a click on it in the Library would. Somebody who
/// looks for a thing wants it: one that is on already stays on.
pub(in crate::editor) fn put_found(
    editor: &mut Editor,
    canvas: &CanvasState,
    library: &mut LibraryState,
    t: Tile,
) {
    if is_on(editor, canvas, library, &t) {
        editor.status = format!("{} is on already.", name_of(&t));
    } else {
        press_tile(editor, canvas, library, t);
    }
}
