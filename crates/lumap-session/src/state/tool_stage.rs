//! Tool stage: pixel-for-pixel calibration overlays shown over a running show via
//! `Editor::scan_pattern` without modifying the show or entering `show_mode`.
//!
//! A tool goes up with one click on a Set up tile, takes controller/keyboard/phone remote button
//! navigation, hands back at most one saved result as a single undo step, and comes down on a
//! second click leaving the show unchanged.

use super::Editor;
use lumap_core::project::TestPattern;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// Key under `Project::extra` storing saved tool-stage alignment results.
pub const TOOL_STAGE_EXTRA_KEY: &str = "tool_stage_results";
const CURSOR_STEP: f32 = 0.025;

/// Which calibration tool currently holds the tool stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolKind {
    /// A Set up test pattern drawn pixel-for-pixel at the projector's native resolution.
    Pattern(TestPattern),
}

impl ToolKind {
    /// Human-readable label for status messages.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pattern(TestPattern::Grid) => "Grid",
            Self::Pattern(TestPattern::Bars) => "Colour bars",
            Self::Pattern(TestPattern::Checker) => "Checker",
            Self::Pattern(TestPattern::Ramp) => "Grey ramp",
        }
    }
}

/// Button events from a controller, keyboard, or phone remote while the tool stage is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolButton {
    /// Move tool cursor up.
    Up,
    /// Move tool cursor down.
    Down,
    /// Move tool cursor left.
    Left,
    /// Move tool cursor right.
    Right,
    /// Save the current tool reading as one undo step.
    Select,
    /// Dismiss the tool stage without changing the show.
    Back,
}

/// Saved calibration result handed back from the tool stage as one undo step.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolResult {
    /// Tool that produced the result.
    pub kind: ToolKind,
    /// Target projector id.
    pub projector: String,
    /// Normalised `[x, y]` cursor position recorded by the user.
    pub cursor: [f32; 2],
}

/// Read-only snapshot of the active tool stage for UI badges and overlays.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolStageSnapshot {
    /// True while a tool is on the wall.
    pub active: bool,
    /// Active tool kind.
    pub kind: Option<ToolKind>,
    /// Target projector id.
    pub projector: Option<String>,
    /// Normalised cursor position in `[0.0, 1.0]^2`.
    pub cursor: [f32; 2],
}

#[derive(Debug, Clone)]
struct ActiveTool {
    kind: ToolKind,
    projector: String,
    cursor: [f32; 2],
}

fn tool_store() -> &'static Mutex<HashMap<u64, ActiveTool>> {
    static STORE: OnceLock<Mutex<HashMap<u64, ActiveTool>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn read_tool<R>(session_id: u64, f: impl FnOnce(Option<&ActiveTool>) -> R) -> R {
    let Ok(guard) = tool_store().lock() else {
        return f(None);
    };
    f(guard.get(&session_id))
}

fn write_tool<R>(_session_id: u64, f: impl FnOnce(&mut HashMap<u64, ActiveTool>) -> R) -> R {
    let Ok(mut guard) = tool_store().lock() else {
        let mut fallback = HashMap::new();
        return f(&mut fallback);
    };
    f(&mut guard)
}

impl Editor {
    /// True when the calibration tool stage is currently displayed over the wall.
    #[must_use]
    pub fn tool_stage_active(&self) -> bool {
        read_tool(self.session_id, |t| t.is_some()) && self.scan_pattern.is_some()
    }

    /// Snapshot of the current tool stage state.
    #[must_use]
    pub fn tool_stage_snapshot(&self) -> ToolStageSnapshot {
        read_tool(self.session_id, |tool| match tool {
            Some(t) if self.scan_pattern.is_some() => ToolStageSnapshot {
                active: true,
                kind: Some(t.kind),
                projector: Some(t.projector.clone()),
                cursor: t.cursor,
            },
            _ => ToolStageSnapshot {
                active: false,
                kind: None,
                projector: None,
                cursor: [0.5, 0.5],
            },
        })
    }

    /// Opens `kind` pixel-for-pixel on `projector` via `scan_pattern` without modifying the show.
    /// Always refused in `show_mode`.
    pub fn enter_tool_stage(&mut self, projector: &str, kind: ToolKind) -> bool {
        if self.show_mode {
            self.problem("Leave show mode before opening a Set up tool.");
            return false;
        }
        let Some(output) = self.project.output(projector) else {
            self.problem(format!("No projector {projector}."));
            return false;
        };
        let ToolKind::Pattern(pattern) = kind;
        let frame = Arc::new(lumap_sources::pattern::generate(
            pattern,
            output.width.max(1),
            output.height.max(1),
        ));
        write_tool(self.session_id, |map| {
            map.insert(
                self.session_id,
                ActiveTool {
                    kind,
                    projector: projector.to_string(),
                    cursor: [0.5, 0.5],
                },
            );
        });
        self.scan_pattern = Some((projector.to_string(), frame));
        self.scan_generation = self.scan_generation.saturating_add(1);
        self.status = format!(
            "{} on {projector} (pixel-for-pixel tool stage; click again to return to show)",
            kind.label()
        );
        true
    }

    /// Dismisses the tool stage, leaving the show and undo history completely unchanged.
    pub fn exit_tool_stage(&mut self) -> bool {
        let removed = write_tool(self.session_id, |map| map.remove(&self.session_id));
        let Some(prev) = removed else {
            return false;
        };
        if self
            .scan_pattern
            .as_ref()
            .is_some_and(|(p, _)| p == &prev.projector)
        {
            self.scan_pattern = None;
        }
        self.status = format!("{} taken off: show unchanged.", prev.kind.label());
        true
    }

    /// Toggles `kind` on `projector`: first click opens over the running show, second click
    /// removes it and restores the show unchanged. Returns `true` if now active.
    pub fn toggle_tool_stage(&mut self, projector: &str, kind: ToolKind) -> bool {
        let same = read_tool(self.session_id, |tool| {
            tool.is_some_and(|t| t.kind == kind && t.projector == projector)
        }) && self.scan_pattern.is_some();
        if same {
            self.exit_tool_stage();
            false
        } else {
            self.enter_tool_stage(projector, kind)
        }
    }

    /// Handles controller, keyboard, or phone remote navigation for the active tool stage.
    pub fn tool_stage_button(&mut self, button: ToolButton) -> bool {
        if !self.tool_stage_active() {
            return false;
        }
        match button {
            ToolButton::Back => return self.exit_tool_stage(),
            ToolButton::Select => {
                let snap = self.tool_stage_snapshot();
                if let (Some(kind), Some(projector)) = (snap.kind, snap.projector) {
                    return self.commit_tool_stage_result(&ToolResult {
                        kind,
                        projector,
                        cursor: snap.cursor,
                    });
                }
                return false;
            }
            ToolButton::Up | ToolButton::Down | ToolButton::Left | ToolButton::Right => {}
        }
        write_tool(self.session_id, |map| {
            let Some(tool) = map.get_mut(&self.session_id) else {
                return false;
            };
            match button {
                ToolButton::Up => tool.cursor[1] = (tool.cursor[1] - CURSOR_STEP).clamp(0.0, 1.0),
                ToolButton::Down => tool.cursor[1] = (tool.cursor[1] + CURSOR_STEP).clamp(0.0, 1.0),
                ToolButton::Left => tool.cursor[0] = (tool.cursor[0] - CURSOR_STEP).clamp(0.0, 1.0),
                ToolButton::Right => {
                    tool.cursor[0] = (tool.cursor[0] + CURSOR_STEP).clamp(0.0, 1.0);
                }
                ToolButton::Select | ToolButton::Back => {}
            }
            true
        })
    }

    /// Commits one saved tool-stage result into `Project::extra` as a single undo step and
    /// brings the tool stage down.
    pub fn commit_tool_stage_result(&mut self, result: &ToolResult) -> bool {
        if self.show_mode {
            return false;
        }
        let label = format!(
            "Save {} alignment on {}",
            result.kind.label(),
            result.projector
        );
        self.history.commit();
        let changed = self.edit_named(label, |p| {
            let root = p
                .extra
                .entry(TOOL_STAGE_EXTRA_KEY.to_string())
                .or_insert_with(|| toml::Value::Table(toml::Table::new()));
            if !root.is_table() {
                *root = toml::Value::Table(toml::Table::new());
            }
            if let Some(tbl) = root.as_table_mut() {
                let mut entry = toml::Table::new();
                entry.insert(
                    "tool".to_string(),
                    toml::Value::String(result.kind.label().to_string()),
                );
                entry.insert(
                    "cursor_x".to_string(),
                    toml::Value::Float(f64::from(result.cursor[0])),
                );
                entry.insert(
                    "cursor_y".to_string(),
                    toml::Value::Float(f64::from(result.cursor[1])),
                );
                tbl.insert(result.projector.clone(), toml::Value::Table(entry));
            }
        });
        self.history.commit();
        let _ = self.exit_tool_stage();
        changed
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn tool_stage_shows_pixel_for_pixel_over_show_and_second_click_restores_unchanged() {
        let mut e = Editor::new(demo_project(), None);
        let before_sources = e.project.sources.clone();
        let before_surfaces = e.project.surfaces.clone();
        let before_undo = e.history.undo_len();

        let out = e.project.outputs[0].clone();
        assert!(e.toggle_tool_stage(&out.id, ToolKind::Pattern(TestPattern::Grid)));
        assert!(e.tool_stage_active());
        let (pid, frame) = e.scan_pattern.as_ref().unwrap();
        assert_eq!(pid, &out.id);
        assert_eq!((frame.width, frame.height), (out.width, out.height));
        // Show itself is untouched.
        assert_eq!(e.project.sources, before_sources);
        assert_eq!(e.project.surfaces, before_surfaces);
        assert_eq!(e.history.undo_len(), before_undo);

        // Second click removes tool stage cleanly.
        assert!(!e.toggle_tool_stage(&out.id, ToolKind::Pattern(TestPattern::Grid)));
        assert!(!e.tool_stage_active());
        assert!(e.scan_pattern.is_none());
        assert_eq!(e.project.sources, before_sources);
        assert_eq!(e.project.surfaces, before_surfaces);
        assert_eq!(e.history.undo_len(), before_undo);
    }

    #[test]
    fn tool_stage_refuses_show_mode_and_saves_one_undo_step_on_select() {
        let mut e = Editor::new(demo_project(), None);
        let out_id = e.project.outputs[0].id.clone();
        e.show_mode = true;
        assert!(!e.toggle_tool_stage(&out_id, ToolKind::Pattern(TestPattern::Bars)));
        assert!(!e.tool_stage_active());
        e.show_mode = false;

        assert!(e.toggle_tool_stage(&out_id, ToolKind::Pattern(TestPattern::Checker)));
        let before_undo = e.history.undo_len();
        assert!(e.tool_stage_button(ToolButton::Right));
        assert!(e.tool_stage_button(ToolButton::Down));
        let snap = e.tool_stage_snapshot();
        assert!(snap.cursor[0] > 0.5 && snap.cursor[1] > 0.5);

        assert!(e.tool_stage_button(ToolButton::Select));
        assert!(!e.tool_stage_active());
        assert_eq!(e.history.undo_len(), before_undo + 1);
        assert!(e.project.extra.contains_key(TOOL_STAGE_EXTRA_KEY));
    }
}
