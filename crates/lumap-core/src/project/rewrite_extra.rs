//! A rename or a delete reaching the tables a feature keeps in [`Project::extra`] instead of a
//! typed field.
//!
//! Those tables are plain TOML (their types live in other modules and sometimes other crates),
//! so they are edited as TOML here: only the fields that hold an id change and everything else,
//! unknown fields included, stays exactly as it was. A table that is missing or of an
//! unexpected shape is left alone.
//!
//! One walk describes which fields hold an id and serves both: a rename rewrites the id, and a
//! delete takes it out. What taking out means depends on the field:
//!
//! - an entry that exists for the id (a cast rule, a sketch stroke, a sound loop, a wall button,
//!   a room shortcut, an ambient piece or layer, an owned source, a held change, a held rule's
//!   hold) is dropped;
//! - a list of ids loses the id; a wall button whose path light loses its last wall is dropped,
//!   and a guest sketch list that loses its last wall turns guest sketching off (an empty list
//!   would mean every wall);
//! - a table keyed by id loses that entry;
//! - an optional setting goes back to its default (a snow dome's object, the colour ring's
//!   wall, which goes back to the right of the camera).

use super::rewrite::{rewrite_param_address, IdKind};
use super::Project;
use toml::{Table, Value};

impl Project {
    /// Renames `old` -> `new` of `kind` in every table of [`Project::extra`] that names it.
    pub(super) fn rewrite_extra_ids(&mut self, kind: IdKind, old: &str, new: &str) {
        Walk {
            kind,
            old,
            op: Op::Rename(new),
        }
        .extra(&mut self.extra);
    }

    /// Takes the deleted `id` of `kind` out of every table of [`Project::extra`] that names it
    /// (see the module notes for what each table loses). Call it in the same edit that deletes
    /// the thing, so one undo brings both back.
    pub fn forget_extra_ids(&mut self, kind: IdKind, id: &str) {
        Walk {
            kind,
            old: id,
            op: Op::Delete,
        }
        .extra(&mut self.extra);
    }
}

#[derive(Clone, Copy)]
enum Op<'a> {
    Rename(&'a str),
    Delete,
}

/// One pass over the tables for one id. Every method that meets an id returns true only when a
/// delete found the gone id there, so the caller can drop what holds it; a rename never does.
#[derive(Clone, Copy)]
struct Walk<'a> {
    kind: IdKind,
    old: &'a str,
    op: Op<'a>,
}

/// The tables inside an array, skipping anything that is not a table.
fn tables(v: Option<&mut Value>) -> impl Iterator<Item = &mut Table> {
    v.and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
        .filter_map(Value::as_table_mut)
}

/// Visits every table in an array and drops each one `gone` says names the deleted id.
/// Anything in the array that is not a table stays.
fn sweep(v: Option<&mut Value>, mut gone: impl FnMut(&mut Table) -> bool) {
    if let Some(items) = v.and_then(Value::as_array_mut) {
        items.retain_mut(|item| !item.as_table_mut().is_some_and(&mut gone));
    }
}

fn table(v: Option<&mut Value>) -> Option<&mut Table> {
    v.and_then(Value::as_table_mut)
}

/// Two entries of one table at once.
fn two<'t>(t: &'t mut Table, a: &str, b: &str) -> (Option<&'t mut Value>, Option<&'t mut Value>) {
    let (mut first, mut second) = (None, None);
    for (k, v) in t.iter_mut() {
        if k == a {
            first = Some(v);
        } else if k == b {
            second = Some(v);
        }
    }
    (first, second)
}

fn kind_of(t: &Table) -> &str {
    t.get("kind").and_then(Value::as_str).unwrap_or_default()
}

impl Walk<'_> {
    fn extra(self, extra: &mut Table) {
        self.surface_tables(extra);
        self.source_tables(extra);
        if self.kind == IdKind::Output {
            // Saved alignments of the Set up tool stage, one per projector.
            self.rekey(extra.get_mut("tool_stage_results"));
        }
        if let Some(buttons) = table(extra.get_mut("wall_buttons")) {
            sweep(buttons.get_mut("buttons"), |b| {
                let on_gone_wall = self.field(b, "surface_id", IdKind::Surface);
                let action_gone = table(b.get_mut("action")).is_some_and(|a| self.rule_action(a));
                on_gone_wall || action_gone
            });
        }
        sweep(extra.get_mut("room_shortcuts"), |s| {
            table(s.get_mut("target"))
                .is_some_and(|t| kind_of(t) == "cue_go" && self.field(t, "id", IdKind::Cue))
        });
        for a in tables(extra.get_mut("custom_atmospheres")) {
            self.atmosphere(a);
        }
        if let Some(held) = table(extra.get_mut("rules_held")) {
            sweep(held.get_mut("holds"), |hold| self.held(hold));
        }
    }

    /// Tables that name a surface: the feature settings kept per wall.
    fn surface_tables(self, extra: &mut Table) {
        if self.kind != IdKind::Surface {
            return;
        }
        if let Some(cast) = table(extra.get_mut("cast_rules")) {
            sweep(cast.get_mut("rules"), |rule| {
                self.field(rule, "surface_id", IdKind::Surface)
            });
        }
        if let Some(dock) = table(extra.get_mut("bedside_dock")) {
            if let Some(path) = table(dock.get_mut("path_light")) {
                self.list(path, "surfaces", IdKind::Surface);
            }
        }
        if let Some(sketch) = table(extra.get_mut("sketchpad")) {
            if self.list(sketch, "allowed_surfaces", IdKind::Surface) {
                sketch.insert("allow_guest_sketch".into(), Value::Boolean(false));
            }
            sweep(sketch.get_mut("strokes"), |stroke| {
                self.field(stroke, "surface_id", IdKind::Surface)
            });
        }
        if let Some(borrow) = table(extra.get_mut("borrow_colour")) {
            let ring_gone = table(borrow.get_mut("ring"))
                .is_some_and(|ring| self.field(ring, "surface", IdKind::Surface));
            if ring_gone {
                borrow.insert("ring".into(), Value::String("right".into()));
            }
        }
        sweep(extra.get_mut("soundboard_loops"), |l| {
            self.field(l, "surface_id", IdKind::Surface)
        });
        for dome in table(extra.get_mut("snow_dome"))
            .into_iter()
            .flat_map(|t| t.iter_mut().map(|(_, v)| v))
            .filter_map(Value::as_table_mut)
        {
            if self.field(dome, "object", IdKind::Surface) {
                dome.remove("object");
            }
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
                self.ids(ids);
            }
        }
        for key in ["solid_light", "hidden_strip_lights", "snow_dome"] {
            self.rekey(extra.get_mut(key));
        }
    }

    /// A saved atmosphere: its pieces, the sources it owns and the walls its followers pin to.
    /// The atmosphere itself stays, even when a delete leaves it empty.
    fn atmosphere(self, a: &mut Table) {
        if self.kind == IdKind::Surface {
            if let Some(pins) = table(a.get_mut("follower_pins")) {
                let gone: Vec<String> = pins
                    .iter_mut()
                    .filter_map(|(slot, wall)| self.value(wall).then(|| slot.clone()))
                    .collect();
                for slot in gone {
                    pins.remove(&slot);
                }
            }
        }
        let (pieces, owned) = two(a, "pieces", "owned_sources");
        self.scene(pieces, owned);
    }

    /// One held rule: what started it and the things it changed. True when a delete took away
    /// the cue or zone that started it: the hold is dropped and what it changed stays as it is.
    fn held(self, hold: &mut Table) -> bool {
        let started_by_gone = table(hold.get_mut("trigger")).is_some_and(|t| match kind_of(t) {
            "cue_go" => self.field(t, "cue", IdKind::Cue),
            "camera_zone" => self.field(t, "zone", IdKind::Zone),
            _ => false,
        });
        sweep(hold.get_mut("changes"), |change| self.change(change));
        started_by_gone
    }

    /// One change a held rule made. True when a delete took away the wall or the address it
    /// changed, so there is nothing left to put back.
    fn change(self, change: &mut Table) -> bool {
        let target_gone = table(change.get_mut("target")).is_some_and(|t| match kind_of(t) {
            "surface_visible" => self.field(t, "surface", IdKind::Surface),
            "param" => self.address(t),
            _ => false,
        });
        for side in ["before", "applied"] {
            let Some(value) = table(change.get_mut(side)) else {
                continue;
            };
            if kind_of(value) != "ambient_snapshot" {
                continue;
            }
            if let Some(snap) = table(value.get_mut("snapshot")) {
                let (ambient, owned) = two(snap, "ambient", "owned_sources");
                self.scene(table(ambient).and_then(|a| a.get_mut("pieces")), owned);
            }
        }
        target_gone
    }

    /// A rule action kept as TOML (the same ids [`Project::rules`] actions are renamed in).
    /// True when a delete took away the only thing it acts on.
    fn rule_action(self, action: &mut Table) -> bool {
        match kind_of(action) {
            "show_surface" | "flash_surface" => self.field(action, "surface", IdKind::Surface),
            "path_light" => self.list(action, "surfaces", IdKind::Surface),
            "cue_go" => self.field(action, "cue", IdKind::Cue),
            "param" => self.address(action),
            _ => false,
        }
    }

    /// Ambient pieces and the sources they own, kept as TOML. On a delete an owned source that
    /// names the gone id goes, and so does every piece or layer that drew a source that went
    /// (followed until nothing more goes, since a room view can show another owned source).
    fn scene(self, mut pieces: Option<&mut Value>, mut owned: Option<&mut Value>) {
        let mut gone: Vec<String> = Vec::new();
        self.owned(owned.as_deref_mut(), &mut gone);
        self.pieces(pieces.as_deref_mut());
        let mut next = 0;
        while let Some(id) = gone.get(next).cloned() {
            next += 1;
            let walk = Walk {
                kind: IdKind::Source,
                old: &id,
                op: Op::Delete,
            };
            walk.owned(owned.as_deref_mut(), &mut gone);
            walk.pieces(pieces.as_deref_mut());
        }
    }

    fn owned(self, owned: Option<&mut Value>, gone: &mut Vec<String>) {
        sweep(owned, |s| {
            let dropped = self.source(s);
            if dropped {
                if let Some(id) = s.get("id").and_then(Value::as_str) {
                    gone.push(id.to_string());
                }
            }
            dropped
        });
    }

    /// The wall each piece sits on and the sources it and its layers draw.
    fn pieces(self, pieces: Option<&mut Value>) {
        sweep(pieces, |piece| {
            let wall_gone = self.field(piece, "surface", IdKind::Surface);
            let source_gone = self.field(piece, "source", IdKind::Source);
            sweep(piece.get_mut("layers"), |layer| {
                self.field(layer, "source", IdKind::Source)
            });
            wall_gone || source_gone
        });
    }

    /// A source kept as TOML: its own id and the projector, content or viewpoint it names.
    /// Of every source kind only these name another thing by id; the rest hold paths, devices,
    /// senders or looks.
    fn source(self, s: &mut Table) -> bool {
        let own_gone = self.field(s, "id", IdKind::Source);
        let named_gone = match kind_of(s) {
            "room" | "paint" | "room_edges" => self.field(s, "projector", IdKind::Output),
            "room_view" => self.field(s, "content", IdKind::Source),
            "illusion" => self.field(s, "viewpoint", IdKind::Viewpoint),
            _ => false,
        };
        own_gone || named_gone
    }

    fn address(self, t: &mut Table) -> bool {
        let Some(Value::String(addr)) = t.get_mut("address") else {
            return false;
        };
        let new = match self.op {
            Op::Rename(new) => new,
            Op::Delete => self.old,
        };
        let Some(updated) = rewrite_param_address(addr, self.kind, self.old, new) else {
            return false;
        };
        match self.op {
            Op::Rename(_) => {
                *addr = updated;
                false
            }
            Op::Delete => true,
        }
    }

    fn field(self, t: &mut Table, key: &str, kind: IdKind) -> bool {
        kind == self.kind && t.get_mut(key).is_some_and(|v| self.value(v))
    }

    /// True when a delete emptied the list by taking the gone id out.
    fn list(self, t: &mut Table, key: &str, kind: IdKind) -> bool {
        if kind != self.kind {
            return false;
        }
        match t.get_mut(key) {
            Some(Value::Array(items)) => self.ids(items),
            _ => false,
        }
    }

    /// Renames or takes out the id in a list; true when a delete left the list empty.
    fn ids(self, items: &mut Vec<Value>) -> bool {
        let before = items.len();
        items.retain_mut(|v| !self.value(v));
        items.len() < before && items.is_empty()
    }

    fn value(self, v: &mut Value) -> bool {
        if v.as_str() != Some(self.old) {
            return false;
        }
        match self.op {
            Op::Rename(new) => {
                *v = Value::String(new.to_string());
                false
            }
            Op::Delete => true,
        }
    }

    /// Moves the entry kept under `old` in a table keyed by id to `new`, or drops it on a
    /// delete. A moved entry wins over a leftover one already under `new`, since the renamed
    /// thing is the one in the show.
    fn rekey(self, v: Option<&mut Value>) {
        let Some(t) = table(v) else {
            return;
        };
        if let Some(entry) = t.remove(self.old) {
            if let Op::Rename(new) = self.op {
                t.insert(new.to_string(), entry);
            }
        }
    }
}
