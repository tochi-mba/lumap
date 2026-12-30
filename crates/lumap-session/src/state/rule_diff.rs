//! A change to the show kept as only the values it touched, for a rule's step in Undo.
//!
//! The show is compared as the values it saves (`toml`): every table key, list place and list
//! entry with an `id` (a surface, a source, an output) that differs is one [`Change`] with its
//! value before and after. Putting it back writes those values and nothing else, so a value a
//! controller moved after the rule fired, anywhere the rule did not touch, stays as it is. A
//! list whose entries have no ids and changed length is one change, whole.
//!
//! The rules' own record of what they hold (`extra.rules_held`) is never part of a change: it
//! follows the running rules, not the history.

use lumap_core::project::{Project, SourceKind};
use lumap_core::rules::held::RULES_HELD_EXTRA_KEY;
use toml::Value;

/// One step down into a saved value.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Seg {
    /// A table's key.
    Key(String),
    /// A place in a list whose entries have no ids.
    At(usize),
    /// The entry with this `id` in a list.
    Id(String),
}

/// One value the change touched. `None` is a value that was not there.
#[derive(Debug, Clone, PartialEq)]
struct Change {
    path: Vec<Seg>,
    before: Option<Value>,
    after: Option<Value>,
    /// Where an entry with an id sat in its list before and after, to put it back in place.
    before_at: usize,
    after_at: usize,
}

impl Change {
    fn target(&self, forward: bool) -> (Option<&Value>, usize) {
        if forward {
            (self.after.as_ref(), self.after_at)
        } else {
            (self.before.as_ref(), self.before_at)
        }
    }
}

/// What changed in the show between two moments, as the values touched.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct ShowDiff {
    changes: Vec<Change>,
}

impl ShowDiff {
    /// What changed from `before` to `after`; `None` when either cannot be written as values
    /// (it could not be saved either).
    pub(super) fn between(before: &Project, after: &Project) -> Option<Self> {
        let (Value::Table(a), Value::Table(b)) =
            (Value::try_from(before).ok()?, Value::try_from(after).ok()?)
        else {
            return None;
        };
        let mut d = Self::default();
        for k in keys(&a, &b) {
            if k != RULES_HELD_EXTRA_KEY {
                d.slot(vec![Seg::Key(k.clone())], a.get(&k), b.get(&k), 0, 0);
            }
        }
        Some(d)
    }

    /// True when nothing the show saves changed.
    pub(super) fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    /// How many values it touches.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.changes.len()
    }

    /// Writes the change into `p` (`forward`) or takes it back out (`!forward`), touching only
    /// its own values. Returns false, leaving `p` as it was, if the show cannot be read back.
    pub(super) fn put(&self, p: &mut Project, forward: bool) -> bool {
        let Ok(v) = Value::try_from(&*p) else {
            log::warn!("undo: the show could not be written as values");
            return false;
        };
        let mut slot = Some(v);
        let all: Vec<&Change> = self.changes.iter().collect();
        write_all(&all, &mut slot, 0, forward);
        if let Some(Ok(mut back)) = slot.map(Value::try_into::<Project>) {
            carry_restarts(&mut back, p);
            *p = back;
            true
        } else {
            log::warn!("undo: the show could not be read back");
            false
        }
    }

    /// Adds `later`, a change made just after this one, so that this one goes from before
    /// both to after both. Where one touched a whole value and the other a part of it, the
    /// whole value is compared again.
    pub(super) fn then(&mut self, later: &Self) {
        let paths: Vec<&Vec<Seg>> = self
            .changes
            .iter()
            .chain(&later.changes)
            .map(|c| &c.path)
            .collect();
        let mut roots: Vec<Vec<Seg>> = Vec::new();
        for p in &paths {
            let inside = paths.iter().any(|q| q.len() < p.len() && starts_with(p, q));
            if !inside && !roots.contains(p) {
                roots.push((*p).clone());
            }
        }
        let mut out = Self::default();
        for r in roots {
            let under = |d: &Self| -> Vec<Change> {
                d.changes
                    .iter()
                    .filter(|c| starts_with(&c.path, &r))
                    .cloned()
                    .collect()
            };
            let (first, second) = (under(self), under(later));
            let exact = |cs: &[Change]| cs.iter().find(|c| c.path == r).cloned();
            let (b, b_at, a, a_at) = match (exact(&first), exact(&second)) {
                (Some(c1), Some(c2)) => (c1.before, c1.before_at, c2.after, c2.after_at),
                (Some(c1), None) => {
                    let mut a = c1.after.clone();
                    write_all(&second.iter().collect::<Vec<_>>(), &mut a, r.len(), true);
                    (c1.before, c1.before_at, a, c1.after_at)
                }
                (None, Some(c2)) => {
                    let mut b = c2.before.clone();
                    write_all(&first.iter().collect::<Vec<_>>(), &mut b, r.len(), false);
                    (b, c2.before_at, c2.after, c2.after_at)
                }
                (None, None) => continue,
            };
            out.slot(r, b.as_ref(), a.as_ref(), b_at, a_at);
        }
        *self = out;
    }

    fn slot(
        &mut self,
        path: Vec<Seg>,
        a: Option<&Value>,
        b: Option<&Value>,
        a_at: usize,
        b_at: usize,
    ) {
        match (a, b) {
            (None, None) => {}
            (Some(x), Some(y)) => self.values(path, x, y, a_at, b_at),
            _ => self.whole(path, a, b, a_at, b_at),
        }
    }

    fn whole(
        &mut self,
        path: Vec<Seg>,
        a: Option<&Value>,
        b: Option<&Value>,
        ia: usize,
        ib: usize,
    ) {
        self.changes.push(Change {
            path,
            before: a.cloned(),
            after: b.cloned(),
            before_at: ia,
            after_at: ib,
        });
    }

    fn values(&mut self, path: Vec<Seg>, x: &Value, y: &Value, ia: usize, ib: usize) {
        if x == y {
            return;
        }
        let down = |s: Seg| {
            let mut p = path.clone();
            p.push(s);
            p
        };
        match (x, y) {
            (Value::Table(tx), Value::Table(ty)) => {
                for k in keys(tx, ty) {
                    self.slot(down(Seg::Key(k.clone())), tx.get(&k), ty.get(&k), 0, 0);
                }
            }
            (Value::Array(ax), Value::Array(ay)) => match (ids(ax), ids(ay)) {
                (Some(ix), Some(iy)) if same_order(&ix, &iy) => {
                    for (i, id) in ix.iter().enumerate() {
                        let j = iy.iter().position(|o| o == id);
                        let to = j.map(|j| &ay[j]);
                        self.slot(
                            down(Seg::Id(id.clone())),
                            Some(&ax[i]),
                            to,
                            i,
                            j.unwrap_or(0),
                        );
                    }
                    for (j, id) in iy.iter().enumerate() {
                        if !ix.contains(id) {
                            self.slot(down(Seg::Id(id.clone())), None, Some(&ay[j]), 0, j);
                        }
                    }
                }
                _ if ax.len() == ay.len() => {
                    for (i, (vx, vy)) in ax.iter().zip(ay).enumerate() {
                        self.values(down(Seg::At(i)), vx, vy, 0, 0);
                    }
                }
                _ => self.whole(path, Some(x), Some(y), ia, ib),
            },
            _ => self.whole(path, Some(x), Some(y), ia, ib),
        }
    }
}

/// Every key of either table, `a`'s first.
fn keys(a: &toml::Table, b: &toml::Table) -> Vec<String> {
    let mut out: Vec<String> = a.keys().cloned().collect();
    out.extend(b.keys().filter(|k| !a.contains_key(*k)).cloned());
    out
}

/// The `id` of a list entry that is a table with a text `id`.
fn id_of(v: &Value) -> Option<&str> {
    v.as_table()?.get("id")?.as_str()
}

/// The ids of a list whose every entry has its own, different id.
fn ids(list: &[Value]) -> Option<Vec<String>> {
    let mut out: Vec<String> = Vec::with_capacity(list.len());
    for v in list {
        let id = id_of(v)?.to_string();
        if out.contains(&id) {
            return None;
        }
        out.push(id);
    }
    Some(out)
}

/// True when the ids both lists have come in the same order in each.
fn same_order(a: &[String], b: &[String]) -> bool {
    let common = |x: &[String], y: &[String]| -> Vec<String> {
        x.iter().filter(|i| y.contains(i)).cloned().collect()
    };
    common(a, b) == common(b, a)
}

fn starts_with(p: &[Seg], r: &[Seg]) -> bool {
    p.len() >= r.len() && p[..r.len()] == *r
}

/// Writes `changes` (their paths below the first `skip` steps) into `slot`: what goes away
/// first, then the rest, entries put back into lists in order of their places.
fn write_all(changes: &[&Change], slot: &mut Option<Value>, skip: usize, forward: bool) {
    for c in changes {
        if c.target(forward).0.is_none() {
            set(slot, &c.path[skip..], None, 0);
        }
    }
    let mut rest: Vec<&&Change> = changes
        .iter()
        .filter(|c| c.target(forward).0.is_some())
        .collect();
    rest.sort_by_key(|c| c.target(forward).1);
    for c in rest {
        let (v, at) = c.target(forward);
        set(slot, &c.path[skip..], v, at);
    }
}

fn set(slot: &mut Option<Value>, path: &[Seg], value: Option<&Value>, at: usize) {
    let Some((last, up)) = path.split_last() else {
        *slot = value.cloned();
        return;
    };
    let Some(parent) = slot.as_mut().and_then(|v| down_mut(v, up)) else {
        return;
    };
    match (last, parent, value) {
        (Seg::Key(k), Value::Table(t), Some(v)) => {
            t.insert(k.clone(), v.clone());
        }
        (Seg::Key(k), Value::Table(t), None) => {
            t.remove(k);
        }
        (Seg::At(i), Value::Array(list), Some(v)) => {
            if let Some(e) = list.get_mut(*i) {
                *e = v.clone();
            }
        }
        (Seg::Id(id), Value::Array(list), value) => {
            let found = list.iter().position(|e| id_of(e) == Some(id.as_str()));
            match (value, found) {
                (Some(v), Some(i)) => list[i] = v.clone(),
                (Some(v), None) => list.insert(at.min(list.len()), v.clone()),
                (None, Some(i)) => {
                    list.remove(i);
                }
                (None, None) => {}
            }
        }
        _ => {}
    }
}

fn down_mut<'a>(v: &'a mut Value, path: &[Seg]) -> Option<&'a mut Value> {
    path.iter().try_fold(v, |v, s| match s {
        Seg::Key(k) => v.as_table_mut()?.get_mut(k),
        Seg::At(i) => v.as_array_mut()?.get_mut(*i),
        Seg::Id(id) => v
            .as_array_mut()?
            .iter_mut()
            .find(|e| id_of(e) == Some(id.as_str())),
    })
}

/// Keeps the count each source's Start again has reached (never saved, so not in the values).
pub(in crate::state) fn carry_restarts(to: &mut Project, from: &Project) {
    for s in &mut to.sources {
        let Some(old) = from.sources.iter().find(|o| o.id == s.id) else {
            continue;
        };
        if let (Some(pb), Some(was)) = (s.kind.playback_mut(), old.kind.playback()) {
            pb.restart_token = was.restart_token;
        }
        if let (
            SourceKind::Generator {
                restart_token, own, ..
            },
            SourceKind::Generator {
                restart_token: was,
                own: had,
                ..
            },
        ) = (&mut s.kind, &old.kind)
        {
            *restart_token = *was;
            own.moment_token = had.moment_token;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn a_change_touches_only_its_own_values_and_lists_keep_their_order() {
        let mut p = demo_project();
        let before = p.clone();
        p.surfaces[2].visible = !p.surfaces[2].visible;
        let gone = p.sources.remove(0);
        let mut extra = p.sources[0].clone();
        extra.id = "new-one".into();
        p.sources.insert(0, extra);
        p.extra
            .insert(RULES_HELD_EXTRA_KEY.into(), Value::String("held".into()));
        let after = p.clone();
        let d = ShowDiff::between(&before, &after).unwrap();
        assert_eq!(d.len(), 3, "{d:?}");
        // A controller moves something else after the change.
        p.surfaces[0].opacity = 0.25;
        assert!(d.put(&mut p, false));
        assert_eq!(p.surfaces[2].visible, before.surfaces[2].visible);
        assert_eq!(p.sources[0], gone, "put back in its place");
        assert_eq!(p.sources.len(), before.sources.len());
        assert!((p.surfaces[0].opacity - 0.25).abs() < 1e-6, "left alone");
        assert!(p.extra.contains_key(RULES_HELD_EXTRA_KEY), "not undo's");
        assert!(d.put(&mut p, true));
        assert_eq!(p.sources, after.sources);
        assert_eq!(p.surfaces[2].visible, after.surfaces[2].visible);
    }

    /// `d` takes `to` back to `from` and `from` forward to `to`.
    fn joins(d: &ShowDiff, from: &Project, to: &Project) {
        let mut p = to.clone();
        assert!(d.put(&mut p, false));
        assert_eq!(&p, from);
        assert!(d.put(&mut p, true));
        assert_eq!(&p, to);
    }

    #[test]
    fn changes_one_after_another_add_up_whatever_their_size() {
        let pin = |name: &str, x: f64| lumap_core::project::Pin {
            name: name.into(),
            at: lumap_core::geom::Vec2 { x, y: x },
        };
        let p0 = demo_project();
        // A list without ids that changes length is one whole change.
        let mut p1 = p0.clone();
        p1.surfaces[0].pins.push(pin("a", 0.1));
        p1.master = 0.5;
        // The second touches a part of the first's whole list, and its master again.
        let mut p2 = p1.clone();
        p2.surfaces[0].pins[0] = pin("b", 0.2);
        p2.master = 0.25;
        let mut d = ShowDiff::between(&p0, &p1).unwrap();
        d.then(&ShowDiff::between(&p1, &p2).unwrap());
        joins(&d, &p0, &p2);
        assert_eq!(d.len(), 2);
        // The other way round: a part first, then the whole list.
        let mut p3 = p2.clone();
        p3.surfaces[0].pins.push(pin("c", 0.3));
        let mut d = ShowDiff::between(&p1, &p2).unwrap();
        d.then(&ShowDiff::between(&p2, &p3).unwrap());
        joins(&d, &p1, &p3);
        // Changes that cancel out leave nothing.
        let mut d = ShowDiff::between(&p0, &p1).unwrap();
        d.then(&ShowDiff::between(&p1, &p0).unwrap());
        assert!(d.is_empty());
    }

    #[test]
    fn writing_skips_what_is_not_there_and_keeps_start_again_counts() {
        let mut slot = Some(Value::Table(toml::Table::new()));
        let gone = [Seg::Key("a".into()), Seg::At(3)];
        set(&mut slot, &gone, Some(&Value::Integer(1)), 0);
        set(&mut slot, &[Seg::Id("x".into())], None, 0);
        assert_eq!(slot, Some(Value::Table(toml::Table::new())));
        let mut list = Some(Value::Array(vec![Value::Integer(1)]));
        set(&mut list, &[Seg::At(0)], Some(&Value::Integer(2)), 0);
        set(&mut list, &[Seg::At(5)], Some(&Value::Integer(9)), 0);
        set(&mut list, &[Seg::Id("y".into())], None, 0);
        assert_eq!(list, Some(Value::Array(vec![Value::Integer(2)])));
        assert!(ids(&[Value::Integer(1)]).is_none());
        let mut twice = toml::Table::new();
        twice.insert("id".into(), Value::String("a".into()));
        assert!(ids(&[Value::Table(twice.clone()), Value::Table(twice)]).is_none());

        let mut p = demo_project();
        p.sources.push(lumap_core::project::Source {
            id: "film".into(),
            kind: crate::state::source_kind_for(std::path::Path::new("film.mp4")).unwrap(),
        });
        let before = p.clone();
        p.master = 0.5;
        let d = ShowDiff::between(&before, &p).unwrap();
        for s in &mut p.sources {
            if let Some(pb) = s.kind.playback_mut() {
                pb.restart_token = 7;
            }
            if let SourceKind::Generator { restart_token, .. } = &mut s.kind {
                *restart_token = 7;
            }
        }
        let tokens = |p: &Project| -> Vec<u32> {
            p.sources
                .iter()
                .map(|s| match &s.kind {
                    SourceKind::Generator { restart_token, .. } => *restart_token,
                    k => k.playback().map_or(7, |pb| pb.restart_token),
                })
                .collect()
        };
        assert!(d.put(&mut p, false));
        assert!((p.master - before.master).abs() < 1e-9);
        assert!(tokens(&p).iter().all(|t| *t == 7), "{:?}", tokens(&p));
    }
}
