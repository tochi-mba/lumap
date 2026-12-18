//! Session-level phone palette sampler handler: coalesced single-undo-step updates across
//! Room Lamp, Room Edge glow, Ambient accent tint, and `Project::extra["borrow_colour"]` swatch
//! history, plus smooth RGB interpolation helpers so room colours glide instead of snapping.

use super::Editor;
use lumap_core::haptics::{AmbientLampMode, LampMode, LightbarConfig};
use lumap_core::project::{Project, Source, SourceKind, OWN_SOURCE};
use lumap_core::undo::Command;
use std::any::Any;
use std::collections::HashSet;

const BORROW_COLOUR_EXTRA_KEY: &str = "borrow_colour";
const PALETTE_COALESCE_KEY: &str = "room-palette-sampler";
const DEFAULT_PALETTE_GLIDE_SECS: f32 = 0.45;
const MAX_KEPT_SWATCHES: usize = 5;

/// Decoded 3-colour phone camera palette payload passed into [`Editor::apply_room_palette`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomPaletteApply {
    /// Dominant vivid colour (`[r, g, b]` in `0..=255`) applied to Room Lamp.
    pub primary: [u8; 3],
    /// Secondary contrasting colour applied to Room Edge glow.
    pub accent: [u8; 3],
    /// Deepened complement applied to Ambient accent tint.
    pub shadow: [u8; 3],
    /// Whether to update the Room Lamp colour.
    pub apply_lamp: bool,
    /// Whether to update Room Edge glow sources.
    pub apply_edge: bool,
    /// Whether to update Ambient accent tint and record the borrowed swatch.
    pub apply_ambient: bool,
}

/// Summary returned by [`Editor::apply_room_palette`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PaletteApplyResult {
    /// True if anything in [`Project`] changed.
    pub changed: bool,
    /// True if Room Lamp settings changed.
    pub lamp_updated: bool,
    /// Count of Room Edge / edge-lit sources tinted.
    pub edges_updated: usize,
    /// Count of Ambient sources tinted.
    pub ambient_sources_updated: usize,
    /// True if a borrowed swatch entry was recorded in `Project::extra`.
    pub swatch_recorded: bool,
}

/// Smoothstep RGB glide tracker avoiding jarring colour snaps when a new phone palette arrives.
#[derive(Debug, Clone, PartialEq)]
pub struct PaletteGlide {
    from: [u8; 3],
    to: [u8; 3],
    elapsed: f32,
    duration: f32,
}

impl PaletteGlide {
    /// Starts a smooth transition from `from` to `to` over `DEFAULT_PALETTE_GLIDE_SECS`.
    #[must_use]
    pub fn start(from: [u8; 3], to: [u8; 3]) -> Self {
        Self {
            from,
            to,
            elapsed: 0.0,
            duration: DEFAULT_PALETTE_GLIDE_SECS,
        }
    }

    /// Advances the glide by `dt_secs` and returns the eased `[r, g, b]`.
    pub fn step(&mut self, dt_secs: f32) -> [u8; 3] {
        if dt_secs.is_finite() && dt_secs > 0.0 {
            self.elapsed = (self.elapsed + dt_secs).min(self.duration);
        }
        let t = if self.duration <= 1e-4 {
            1.0
        } else {
            (self.elapsed / self.duration).clamp(0.0, 1.0)
        };
        smooth_step_rgb(self.from, self.to, t)
    }

    /// True once the glide has reached `to`.
    #[must_use]
    pub fn is_done(&self) -> bool {
        self.elapsed >= self.duration
    }
}

/// Smoothstep RGB interpolation (`t * t * (3 - 2 * t)`) between `from` and `to`.
#[must_use]
pub fn smooth_step_rgb(from: [u8; 3], to: [u8; 3], t: f32) -> [u8; 3] {
    let clamped = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let ease = clamped * clamped * (3.0 - 2.0 * clamped);
    [
        lerp_u8(from[0], to[0], ease),
        lerp_u8(from[1], to[1], ease),
        lerp_u8(from[2], to[2], ease),
    ]
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    let fa = f32::from(a);
    let fb = f32::from(b);
    (fa + (fb - fa) * t).round().clamp(0.0, 255.0) as u8
}

#[derive(Debug, Clone)]
struct ApplyRoomPaletteCmd {
    before_lamp: LightbarConfig,
    after_lamp: LightbarConfig,
    before_sources: Vec<Source>,
    after_sources: Vec<Source>,
    before_extra: toml::Table,
    after_extra: toml::Table,
}

impl Command<Project> for ApplyRoomPaletteCmd {
    fn apply(&self, p: &mut Project) {
        p.game.lightbar = self.after_lamp;
        p.sources.clone_from(&self.after_sources);
        p.extra.clone_from(&self.after_extra);
    }

    fn revert(&self, p: &mut Project) {
        p.game.lightbar = self.before_lamp;
        p.sources.clone_from(&self.before_sources);
        p.extra.clone_from(&self.before_extra);
    }

    fn coalesce_key(&self) -> Option<String> {
        Some(PALETTE_COALESCE_KEY.to_string())
    }

    fn merge(&mut self, later: &dyn Command<Project>) -> bool {
        match later.as_any().downcast_ref::<Self>() {
            Some(next) => {
                self.after_lamp = next.after_lamp;
                self.after_sources.clone_from(&next.after_sources);
                self.after_extra.clone_from(&next.after_extra);
                true
            }
            None => false,
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl Editor {
    /// Applies a 3-colour phone palette across Room Lamp, Room Edge glow, and Ambient accent
    /// tint as a single coalesced undo step, while recording the borrowed swatch in
    /// `Project::extra["borrow_colour"]`.
    pub fn apply_room_palette(&mut self, input: &RoomPaletteApply) -> PaletteApplyResult {
        if self.show_mode && !self.wall_can_be_borrowed() {
            return PaletteApplyResult::default();
        }
        let mut staged = self.project.clone();
        let mut result = PaletteApplyResult::default();

        if input.apply_lamp {
            result.lamp_updated = update_lamp(&mut staged.game.lightbar, input.primary);
        }
        if input.apply_edge {
            result.edges_updated = update_edge_sources(&mut staged, input.accent);
        }
        if input.apply_ambient {
            result.ambient_sources_updated = update_ambient_sources(&mut staged, input.shadow);
        }
        if input.apply_lamp || input.apply_edge || input.apply_ambient {
            result.swatch_recorded = record_palette_swatch(&mut staged.extra, input);
        }

        let changed = staged.game.lightbar != self.project.game.lightbar
            || staged.sources != self.project.sources
            || staged.extra != self.project.extra;
        if !changed {
            return result;
        }
        result.changed = true;

        let cmd = ApplyRoomPaletteCmd {
            before_lamp: self.project.game.lightbar,
            after_lamp: staged.game.lightbar,
            before_sources: self.project.sources.clone(),
            after_sources: staged.sources.clone(),
            before_extra: self.project.extra.clone(),
            after_extra: staged.extra.clone(),
        };
        let prev_sources = std::mem::replace(&mut self.project.sources, staged.sources);
        self.project.game.lightbar = staged.game.lightbar;
        self.project.extra = staged.extra;

        self.history
            .push_applied(Some("Apply phone palette".to_string()), Box::new(cmd));
        self.dirty = true;
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
        if prev_sources != self.project.sources {
            self.sources.sync(&self.project);
        }
        if self.show_mode {
            self.autosave_now();
            self.keep_ambient_live();
        }
        self.keep_room_ambient();
        result
    }
}

fn update_lamp(lamp: &mut LightbarConfig, rgb: [u8; 3]) -> bool {
    let before = *lamp;
    if lamp.lamp_mode == LampMode::Off {
        lamp.lamp_mode = LampMode::Ambient;
    }
    if lamp.ambient_lamp == AmbientLampMode::Off {
        lamp.ambient_lamp = AmbientLampMode::Fixed;
    }
    lamp.ambient_rgb = rgb;
    lamp.rgb = rgb;
    *lamp != before
}

fn update_edge_sources(project: &mut Project, rgb: [u8; 3]) -> usize {
    let edge_source_ids: HashSet<String> = project
        .surfaces
        .iter()
        .filter(|s| s.room_edge.is_some())
        .map(|s| s.source.clone())
        .collect();
    let f = rgb_to_f32(rgb);
    let mut updated = 0_usize;
    for src in &mut project.sources {
        let is_edge_kind = matches!(
            src.kind,
            SourceKind::RoomEdges { .. } | SourceKind::Room { .. }
        );
        if (is_edge_kind || edge_source_ids.contains(&src.id)) && tint_source_kind(&mut src.kind, f)
        {
            updated += 1;
        }
    }
    updated
}

fn update_ambient_sources(project: &mut Project, rgb: [u8; 3]) -> usize {
    let ambient_ids: HashSet<String> = project
        .ambient
        .pieces
        .iter()
        .map(|p| p.source.clone())
        .collect();
    let f = rgb_to_f32(rgb);
    let mut updated = 0_usize;
    for src in &mut project.sources {
        let is_ambient = src.id.starts_with(OWN_SOURCE) || ambient_ids.contains(&src.id);
        if is_ambient && tint_source_kind(&mut src.kind, f) {
            updated += 1;
        }
    }
    updated
}

fn tint_source_kind(kind: &mut SourceKind, rgb: [f32; 3]) -> bool {
    let Some(color) = source_color_mut(kind) else {
        return false;
    };
    let next = [rgb[0], rgb[1], rgb[2], color[3]];
    if color.iter().zip(next).all(|(a, b)| (a - b).abs() <= 1e-6) {
        return false;
    }
    *color = next;
    true
}

fn source_color_mut(kind: &mut SourceKind) -> Option<&mut [f32; 4]> {
    match kind {
        SourceKind::Solid { color }
        | SourceKind::Room { color, .. }
        | SourceKind::Paint { color, .. }
        | SourceKind::RoomEdges { color, .. }
        | SourceKind::Generator { color, .. }
        | SourceKind::Clock { color, .. }
        | SourceKind::Notifications { color, .. }
        | SourceKind::NoticeGlow { color, .. } => Some(color),
        _ => None,
    }
}

fn rgb_to_f32(rgb: [u8; 3]) -> [f32; 3] {
    [
        f32::from(rgb[0]) / 255.0,
        f32::from(rgb[1]) / 255.0,
        f32::from(rgb[2]) / 255.0,
    ]
}

fn hex_str(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

fn make_swatch_table(rgb: [u8; 3]) -> toml::Table {
    let f = rgb_to_f32(rgb);
    let mut t = toml::Table::new();
    t.insert(
        "rgb".into(),
        toml::Value::Array(vec![
            toml::Value::Float(f64::from(f[0])),
            toml::Value::Float(f64::from(f[1])),
            toml::Value::Float(f64::from(f[2])),
        ]),
    );
    t.insert("hex".into(), toml::Value::String(hex_str(rgb)));
    t.insert("name".into(), toml::Value::String("palette".into()));
    t.insert("origin".into(), toml::Value::String("phone_palette".into()));
    t
}

fn record_palette_swatch(extra: &mut toml::Table, input: &RoomPaletteApply) -> bool {
    let mut root = extra
        .get(BORROW_COLOUR_EXTRA_KEY)
        .and_then(toml::Value::as_table)
        .cloned()
        .unwrap_or_default();
    let keeps = root
        .get("keeps")
        .and_then(toml::Value::as_integer)
        .map_or(2_usize, |k| k.clamp(1, MAX_KEPT_SWATCHES as i64) as usize);

    let primary_tbl = make_swatch_table(input.primary);
    let secondary_tbl = make_swatch_table(input.accent);
    let primary_hex = hex_str(input.primary);

    let mut history: Vec<toml::Value> = root
        .get("history")
        .and_then(toml::Value::as_array)
        .cloned()
        .unwrap_or_default();
    history.retain(|item| {
        item.get("hex")
            .and_then(toml::Value::as_str)
            .is_none_or(|h| h != primary_hex)
    });
    history.insert(0, toml::Value::Table(primary_tbl.clone()));
    history.truncate(keeps);

    root.entry("ring")
        .or_insert_with(|| toml::Value::String("right".into()));
    root.entry("boost_pct")
        .or_insert_with(|| toml::Value::Float(50.0));
    root.entry("keeps")
        .or_insert_with(|| toml::Value::Integer(keeps as i64));
    root.entry("seam")
        .or_insert_with(|| toml::Value::Float(0.5));
    root.insert("primary".into(), toml::Value::Table(primary_tbl));
    root.insert("secondary".into(), toml::Value::Table(secondary_tbl));
    root.insert("history".into(), toml::Value::Array(history));

    extra.insert(BORROW_COLOUR_EXTRA_KEY.into(), toml::Value::Table(root));
    true
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::geom::Vec2;
    use lumap_core::project::{demo_project, EdgeLook, Piece};

    fn test_editor() -> Editor {
        let mut p = demo_project();
        let out_id = p.outputs[0].id.clone();
        let surface_id = p.surfaces[0].id.clone();
        p.sources.push(Source {
            id: "amb-wall".into(),
            kind: SourceKind::Solid {
                color: [0.1, 0.1, 0.1, 1.0],
            },
        });
        p.ambient
            .pieces
            .push(Piece::new("bg", &surface_id, "amb-wall"));
        p.sources.push(Source {
            id: "room-edges".into(),
            kind: SourceKind::RoomEdges {
                projector: out_id.clone(),
                color: [1.0, 1.0, 1.0, 1.0],
                speed: 1.0,
            },
        });
        p.light_edge(
            "shelf-edge",
            &out_id,
            "Shelf",
            [
                Vec2::new(0.1, 0.2),
                Vec2::new(0.9, 0.2),
                Vec2::new(0.9, 0.22),
                Vec2::new(0.1, 0.22),
            ],
            EdgeLook::Warm,
        );
        Editor::new(p, None)
    }

    #[test]
    fn apply_room_palette_updates_all_targets_and_coalesces_into_one_undo_step() {
        let mut ed = test_editor();
        let before_lamp = ed.project.game.lightbar;

        let first = RoomPaletteApply {
            primary: [240, 160, 40],
            accent: [40, 200, 210],
            shadow: [28, 36, 72],
            apply_lamp: true,
            apply_edge: true,
            apply_ambient: true,
        };
        let r1 = ed.apply_room_palette(&first);
        assert!(
            r1.changed
                && r1.lamp_updated
                && r1.edges_updated >= 1
                && r1.ambient_sources_updated >= 1
                && r1.swatch_recorded
        );
        assert_eq!(ed.project.game.lightbar.ambient_rgb, [240, 160, 40]);
        assert_eq!(ed.history.undo_len(), 1);

        // Consecutive palette apply coalesces into the same undo step.
        let second = RoomPaletteApply {
            primary: [120, 220, 90],
            accent: [210, 80, 140],
            shadow: [20, 45, 35],
            apply_lamp: true,
            apply_edge: true,
            apply_ambient: true,
        };
        let r2 = ed.apply_room_palette(&second);
        assert!(r2.changed);
        assert_eq!(ed.history.undo_len(), 1);
        assert_eq!(ed.project.game.lightbar.ambient_rgb, [120, 220, 90]);
        assert!(ed.project.extra.contains_key(BORROW_COLOUR_EXTRA_KEY));

        // Single undo reverts lamp, edges, ambient, and recorded swatch together.
        assert!(ed.undo());
        assert_eq!(ed.project.game.lightbar, before_lamp);
        assert!(!ed.project.extra.contains_key(BORROW_COLOUR_EXTRA_KEY));
    }

    #[test]
    fn smooth_step_rgb_glides_between_colours() {
        let mut glide = PaletteGlide::start([0, 100, 200], [200, 200, 100]);
        assert_eq!(glide.step(0.0), [0, 100, 200]);
        let mid = glide.step(DEFAULT_PALETTE_GLIDE_SECS * 0.5);
        assert_eq!(mid, [100, 150, 150]);
        let end = glide.step(DEFAULT_PALETTE_GLIDE_SECS);
        assert_eq!(end, [200, 200, 100]);
        assert!(glide.is_done());
    }
}
