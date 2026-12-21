//! A rename reaching the tables a feature keeps in [`Project::extra`] instead of a typed field.
//!
//! Those tables are plain TOML (their types live in other modules and sometimes other crates),
//! so they are edited as TOML here: only the fields that hold an id change and everything else,
//! unknown fields included, stays exactly as it was. A table that is missing or of an
//! unexpected shape is left alone.

use super::rewrite::{rewrite_param_address, IdKind};
use super::Project;
use toml::{Table, Value};

impl Project {
    /// Renames `old` -> `new` of `kind` in every table of [`Project::extra`] that names it.
    pub(super) fn rewrite_extra_ids(&mut self, kind: IdKind, old: &str, new: &str) {
        Renamer { kind, old, new }.extra(&mut self.extra);
    }
}

#[derive(Clone, Copy)]
struct Renamer<'a> {
    kind: IdKind,
    old: &'a str,
    new: &'a str,
}

/// The tables inside an array, skipping anything that is not a table.
fn tables(v: Option<&mut Value>) -> impl Iterator<Item = &mut Table> {
    v.and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
        .filter_map(Value::as_table_mut)
}

fn table(v: Option<&mut Value>) -> Option<&mut Table> {
    v.and_then(Value::as_table_mut)
}

fn kind_of(t: &Table) -> &str {
    t.get("kind").and_then(Value::as_str).unwrap_or_default()
}

impl Renamer<'_> {
    fn extra(self, extra: &mut Table) {
        self.surface_tables(extra);
        self.source_tables(extra);
        if self.kind == IdKind::Output {
            // Saved alignments of the Set up tool stage, one per projector.
            self.rekey(extra.get_mut("tool_stage_results"));
        }
        if let Some(buttons) = table(extra.get_mut("wall_buttons")) {
            for b in tables(buttons.get_mut("buttons")) {
                self.field(b, "surface_id", IdKind::Surface);
                if let Some(action) = table(b.get_mut("action")) {
                    self.rule_action(action);
                }
            }
        }
        for s in tables(extra.get_mut("room_shortcuts")) {
            if let Some(target) = table(s.get_mut("target")) {
                if kind_of(target) == "cue_go" {
                    self.field(target, "id", IdKind::Cue);
                }
            }
        }
        for a in tables(extra.get_mut("custom_atmospheres")) {
            self.pieces(a.get_mut("pieces"));
            if self.kind == IdKind::Surface {
                for pin in table(a.get_mut("follower_pins"))
                    .into_iter()
                    .flat_map(|t| t.iter_mut().map(|(_, v)| v))
                {
                    self.value(pin);
                }
            }
            for s in tables(a.get_mut("owned_sources")) {
                self.source(s);
            }
        }
        if let Some(held) = table(extra.get_mut("rules_held")) {
            for hold in tables(held.get_mut("holds")) {
                self.held(hold);
            }
        }
    }

    /// Tables that name a surface: the feature settings kept per wall.
    fn surface_tables(self, extra: &mut Table) {
        if self.kind != IdKind::Surface {
            return;
        }
        if let Some(cast) = table(extra.get_mut("cast_rules")) {
            for rule in tables(cast.get_mut("rules")) {
                self.field(rule, "surface_id", IdKind::Surface);
            }
        }
        if let Some(dock) = table(extra.get_mut("bedside_dock")) {
            if let Some(path) = table(dock.get_mut("path_light")) {
                self.list(path, "surfaces", IdKind::Surface);
            }
        }
        if let Some(sketch) = table(extra.get_mut("sketchpad")) {
            self.list(sketch, "allowed_surfaces", IdKind::Surface);
            for stroke in tables(sketch.get_mut("strokes")) {
                self.field(stroke, "surface_id", IdKind::Surface);
            }
        }
        if let Some(borrow) = table(extra.get_mut("borrow_colour")) {
            if let Some(ring) = table(borrow.get_mut("ring")) {
                self.field(ring, "surface", IdKind::Surface);
            }
        }
        for l in tables(extra.get_mut("soundboard_loops")) {
            self.field(l, "surface_id", IdKind::Surface);
        }
        for dome in table(extra.get_mut("snow_dome"))
            .into_iter()
            .flat_map(|t| t.iter_mut().map(|(_, v)| v))
            .filter_map(Value::as_table_mut)
        {
            self.field(dome, "object", IdKind::Surface);
        }
        self.rekey(extra.get_mut("surface_zones"));
    }

    /// Tables that name a source: lists of sources a feature drives and settings per source.
    fn source_tables(self, extra: &mut Table) {
        if self.kind != IdKind::Source {
            return;
        }
        for key in ["borrow_colour_sources", "last_light_sources"] {
            if let Some(Value::Array(ids)) = extra.get_mut(key) {
                for id in ids {
                    self.value(id);
                }
            }
        }
        for key in ["solid_light", "hidden_strip_lights", "snow_dome"] {
            self.rekey(extra.get_mut(key));
        }
    }

    /// One held rule: what started it and the things it changed.
    fn held(self, hold: &mut Table) {
        if let Some(trigger) = table(hold.get_mut("trigger")) {
            match kind_of(trigger) {
                "cue_go" => self.field(trigger, "cue", IdKind::Cue),
                "camera_zone" => self.field(trigger, "zone", IdKind::Zone),
                _ => {}
            }
        }
        for change in tables(hold.get_mut("changes")) {
            if let Some(target) = table(change.get_mut("target")) {
                match kind_of(target) {
                    "surface_visible" => self.field(target, "surface", IdKind::Surface),
                    "param" => self.address(target),
                    _ => {}
                }
            }
            for side in ["before", "applied"] {
                let Some(value) = table(change.get_mut(side)) else {
                    continue;
                };
                if kind_of(value) != "ambient_snapshot" {
                    continue;
                }
                if let Some(snap) = table(value.get_mut("snapshot")) {
                    if let Some(ambient) = table(snap.get_mut("ambient")) {
                        self.pieces(ambient.get_mut("pieces"));
                    }
                    for s in tables(snap.get_mut("owned_sources")) {
                        self.source(s);
                    }
                }
            }
        }
    }

    /// A rule action kept as TOML (the same ids [`Project::rules`] actions are renamed in).
    fn rule_action(self, action: &mut Table) {
        match kind_of(action) {
            "show_surface" | "flash_surface" => self.field(action, "surface", IdKind::Surface),
            "path_light" => self.list(action, "surfaces", IdKind::Surface),
            "cue_go" => self.field(action, "cue", IdKind::Cue),
            "param" => self.address(action),
            _ => {}
        }
    }

    /// Ambient pieces kept as TOML: the wall each sits on and the sources it and its layers draw.
    fn pieces(self, pieces: Option<&mut Value>) {
        for piece in tables(pieces) {
            self.field(piece, "surface", IdKind::Surface);
            self.field(piece, "source", IdKind::Source);
            for layer in tables(piece.get_mut("layers")) {
                self.field(layer, "source", IdKind::Source);
            }
        }
    }

    /// A source kept as TOML: its own id and the projector, content or viewpoint it names.
    fn source(self, s: &mut Table) {
        self.field(s, "id", IdKind::Source);
        match kind_of(s) {
            "room" | "paint" | "room_edges" => self.field(s, "projector", IdKind::Output),
            "room_view" => self.field(s, "content", IdKind::Source),
            "illusion" => self.field(s, "viewpoint", IdKind::Viewpoint),
            _ => {}
        }
    }

    fn address(self, t: &mut Table) {
        let Some(Value::String(addr)) = t.get_mut("address") else {
            return;
        };
        if let Some(updated) = rewrite_param_address(addr, self.kind, self.old, self.new) {
            *addr = updated;
        }
    }

    fn field(self, t: &mut Table, key: &str, kind: IdKind) {
        if kind == self.kind {
            if let Some(v) = t.get_mut(key) {
                self.value(v);
            }
        }
    }

    fn list(self, t: &mut Table, key: &str, kind: IdKind) {
        if kind != self.kind {
            return;
        }
        if let Some(Value::Array(items)) = t.get_mut(key) {
            for item in items {
                self.value(item);
            }
        }
    }

    fn value(self, v: &mut Value) {
        if v.as_str() == Some(self.old) {
            *v = Value::String(self.new.to_string());
        }
    }

    /// Moves the entry kept under `old` in a table keyed by id to `new`. The moved entry wins
    /// over a leftover one already under `new`, since the renamed thing is the one in the show.
    fn rekey(self, v: Option<&mut Value>) {
        let Some(t) = table(v) else {
            return;
        };
        if let Some(entry) = t.remove(self.old) {
            t.insert(self.new.to_string(), entry);
        }
    }
}
