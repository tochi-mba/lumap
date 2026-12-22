//! Keeping every projector on its own display, whatever the system calls that display today.
//!
//! A placement names a display, and names move. Before the projector windows are drawn, each
//! placement is held against what is known of the monitors ([`DisplayBook`]):
//!
//! 1. The projector's own monitor, on the connection it had, wins over any name.
//! 2. Failing that, a monitor of the same model on another connection is taken for it.
//! 3. Failing that, another monitor of its size in its place is, and a person is asked.
//! 4. Failing that, its window waits, even when another display carries its old name.
//!
//! During a show, 2 and 3 wait for a person as well: the projector's own monitor is the only one
//! its picture comes back on by itself, and a picture stays on the display it is already on. While
//! the displays are being read, or when the system does not say which is which, it is dark too.
//!
//! Nothing here is a guess onto the computer's own screen, a display made by a program, or the
//! display the editor is on: a projector is only ever there because somebody put it there. A
//! show without marks goes by names, places and sizes as it always did, and is marked once two
//! of those agree.

use super::{best_fit, placed_on_index, placement, same_name, DisplayAsk, DisplayBook, Doubt};
use super::{Fits, MonitorInfo};
use crate::state::Editor;
use lumap_core::project::{
    same_shape, DisplayIdentity, DisplayMark, Output, Placement, Project, Standing,
};
use lumap_sources::live_input::display_id::Kind;
use std::time::Instant;

/// Why a display was taken for a projector's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    /// It is the one.
    Same,
    /// The same model, on another connection.
    OtherSocket,
    /// The same model on another connection, and there are more of them.
    LookAlike,
    /// Another monitor, where the projector was.
    NewDisplay,
}

/// What was found out about one projector's display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Found {
    /// It is the display at this place in the list.
    At(usize, How),
    /// Nothing more is known than the placement says.
    AsPlaced,
    /// It may be the display at this place in the list, but a show runs: a person says so first.
    Held(usize),
    /// Not known yet.
    Looking,
    /// Not known yet, and its picture was on none of them: during a show it stays dark.
    Unsure,
    /// It is none of them.
    Away,
}

/// The displays, and what is known of them.
struct Desk<'a> {
    monitors: &'a [MonitorInfo],
    editor: Option<&'a str>,
    book: &'a DisplayBook,
    looking: bool,
    live: bool,
}

impl Desk<'_> {
    fn identity(&self, index: usize) -> Option<&DisplayIdentity> {
        self.book.identity(&self.monitors.get(index)?.name)
    }

    /// True for a display a projector may be put on without a person asking for it.
    fn for_a_projector(&self, m: &MonitorInfo) -> bool {
        self.book.kind(&m.name) == Kind::Plain
            && !self.editor.is_some_and(|e| same_name(e, &m.name))
    }

    /// The display that is the very monitor `output` was on.
    fn own(&self, output: &Output) -> Option<usize> {
        let mark = output.display_mark()?.identity.as_ref()?;
        (0..self.monitors.len()).find(|i| self.identity(*i) == Some(mark))
    }

    /// The displays a projector may be put on that no other projector has.
    fn open_ones<'s>(
        &'s self,
        taken: &'s [usize],
    ) -> impl Iterator<Item = (usize, &'s MonitorInfo)> + 's {
        let desk: &'s Desk<'s> = self;
        desk.monitors
            .iter()
            .enumerate()
            .filter(move |(i, m)| !taken.contains(i) && desk.for_a_projector(m))
    }

    /// The display the editor is on, when it looks like `output`'s own on another connection:
    /// never taken without a person, but offered.
    fn under_the_editor(&self, output: &Output, used: &[usize]) -> Option<String> {
        let mark = output.display_mark()?.identity.as_ref()?;
        let here = self.monitors.iter().enumerate().find(|(i, m)| {
            !used.contains(i)
                && self.book.kind(&m.name) == Kind::Plain
                && self
                    .identity(*i)
                    .is_some_and(|found| found.same_model(mark))
        });
        here.map(|(_, m)| m.name.clone())
    }

    /// `owned` are the displays whose own projector is known, `taken` those and every display
    /// another projector has been given.
    fn find(&self, output: &Output, owned: &[usize], taken: &[usize]) -> Found {
        if let Some(index) = self.own(output) {
            return Found::At(index, How::Same);
        }
        if self.looking {
            return Found::Looking;
        }
        let anything = (0..self.monitors.len()).any(|i| self.identity(i).is_some());
        match output.display_mark().and_then(|m| m.identity.as_ref()) {
            Some(mark) if anything => self.instead_of(output, mark, owned, taken),
            _ => self.by_name(output, taken),
        }
    }

    /// The display of a projector whose own monitor, `mark`, is not on its connection.
    fn instead_of(
        &self,
        output: &Output,
        mark: &DisplayIdentity,
        owned: &[usize],
        taken: &[usize],
    ) -> Found {
        let Some(placed) = placement(output) else {
            return Found::AsPlaced;
        };
        let same_model = |i: &usize| {
            self.identity(*i)
                .is_some_and(|found| found.same_model(mark))
        };
        let away = |m: &MonitorInfo| {
            i64::from(m.x).abs_diff(placed.x.into()) + i64::from(m.y).abs_diff(placed.y.into())
        };
        let nearest = self
            .open_ones(taken)
            .filter(|(i, _)| same_model(i))
            .min_by_key(|(_, m)| away(m));
        if let Some((index, _)) = nearest {
            let alike = self.open_ones(owned).filter(|(i, _)| same_model(i)).count();
            let how = if alike > 1 {
                How::LookAlike
            } else {
                How::OtherSocket
            };
            return Found::At(index, how);
        }
        let in_its_place = |m: &MonitorInfo| {
            let fits = Fits::of(output, placed, m);
            fits.place && fits.size
        };
        if let Some((index, _)) = self.open_ones(taken).find(|(_, m)| in_its_place(m)) {
            return Found::At(index, How::NewDisplay);
        }
        // The system said nothing of the display that has the name, so the name may be right.
        match best_fit(output, self.monitors.iter().enumerate()) {
            Some((index, m)) if self.identity(index).is_none() && self.for_a_projector(m) => {
                Found::AsPlaced
            }
            _ => Found::Away,
        }
    }

    /// The display of a projector nothing is remembered of, or when the system said nothing.
    fn by_name(&self, output: &Output, taken: &[usize]) -> Found {
        let (Some(placed), Some((index, m))) = (
            placement(output),
            best_fit(output, self.monitors.iter().enumerate()),
        ) else {
            return Found::AsPlaced;
        };
        let fits = Fits::of(output, placed, m);
        // Two of the three agree, and one of them is not just the size every screen has: put
        // there by hand, the computer's own screen included.
        if fits.name && fits.place {
            return Found::At(index, How::Same);
        }
        if self.for_a_projector(m) {
            return if fits.size {
                Found::At(index, How::Same)
            } else {
                Found::AsPlaced
            };
        }
        // A screen no show belongs on has the projector's name today.
        best_fit(output, self.open_ones(taken))
            .map_or(Found::Away, |(index, _)| Found::At(index, How::Same))
    }

    /// The display `output` was last put on, when it is still there.
    fn last_display(&self, output: &Output) -> Option<usize> {
        let on = self.book.last_on(&output.id)?;
        let still = |(i, m): (usize, &MonitorInfo)| match (&on.identity, self.identity(i)) {
            (Some(was), Some(is)) => was == is,
            (Some(_), None) => same_name(&on.name, &m.name) && !self.book.has_come(&m.name),
            (None, _) => same_name(&on.name, &m.name),
        };
        self.monitors.iter().enumerate().position(still)
    }

    /// True when `found`, the display at `index`, was only taken for the display of `output`: by
    /// its model or its place, or by its name when lumap knows the projector's own monitor or
    /// the display came during the show.
    fn may_be_another(&self, output: &Output, found: Found, index: usize) -> bool {
        matches!(found, Found::At(_, how) if how != How::Same)
            || output.display_mark().is_some_and(|m| m.identity.is_some())
            || self
                .monitors
                .get(index)
                .is_some_and(|m| self.book.has_come(&m.name))
    }

    /// `found`, but during a show no display is taken for a projector's own that may be another
    /// one: the picture stays where it is, or stays dark until a person says so. That holds
    /// while the displays are being read, and when the system does not say which is which.
    fn unless_live(&self, output: &Output, found: Found, taken: &[usize]) -> Found {
        if !self.live || self.own(output).is_some() {
            return found;
        }
        let on = self.last_display(output);
        let index = match found {
            Found::Looking => {
                return on.map_or(Found::Unsure, |on| Found::At(on, How::NewDisplay));
            }
            Found::At(index, _) => index,
            Found::AsPlaced => match best_fit(output, self.monitors.iter().enumerate()) {
                Some((index, _)) => index,
                None => return found,
            },
            Found::Held(_) | Found::Unsure | Found::Away => return found,
        };
        if on == Some(index) || !self.may_be_another(output, found, index) {
            return found;
        }
        let for_a_projector = |i: usize| {
            self.monitors
                .get(i)
                .is_some_and(|m| self.for_a_projector(m))
        };
        match on {
            Some(on) if !taken.contains(&on) && for_a_projector(on) => {
                Found::At(on, How::NewDisplay)
            }
            _ if for_a_projector(index) => Found::Held(index),
            _ => Found::Away,
        }
    }

    /// What was found out about every projector, in the show's order; `None` for one that is on
    /// no display by name.
    fn find_all(&self, project: &Project) -> Vec<Option<Found>> {
        let owned: Vec<usize> = project.outputs.iter().filter_map(|o| self.own(o)).collect();
        let mut taken = owned.clone();
        project
            .outputs
            .iter()
            .map(|o| {
                placement(o)?;
                let found = self.unless_live(o, self.find(o, &owned, &taken), &taken);
                if let Found::At(index, _) | Found::Held(index) = found {
                    taken.push(index);
                }
                Some(found)
            })
            .collect()
    }
}

/// Writes down where `output`'s display stands when it has not been found.
fn stand(output: &mut Output, standing: Standing) {
    if let Some(mark) = output.display_mark().cloned() {
        if mark.standing != standing {
            output.display = Some(DisplayMark { standing, ..mark });
        }
        return;
    }
    output.display = match (standing, placement(output)) {
        (Standing::Placed, _) | (_, None) => None,
        (_, Some(placed)) => Some(DisplayMark {
            called: placed.monitor.clone(),
            standing,
            ..DisplayMark::default()
        }),
    };
}

/// Puts `output` on the display `m` it was found on, under the name that display has today.
fn settle_on(output: &mut Output, m: &MonitorInfo, how: How, book: &mut DisplayBook) {
    let mut mark = output.display_mark().cloned().unwrap_or_default();
    if !placement(output).is_some_and(|p| same_name(&p.monitor, &m.name)) {
        log::info!("projector {} is on the display {} now", output.id, m.name);
        output.placement = Some(Placement {
            monitor: m.name.clone(),
            x: m.x,
            y: m.y,
        });
    }
    if let Some(placed) = placement(output) {
        mark.called.clone_from(&placed.monitor);
    }
    mark.standing = Standing::Placed;
    if matches!(how, How::Same | How::OtherSocket) {
        if let Some(identity) = book.identity(&m.name) {
            mark.identity = Some(identity.clone());
        }
    }
    if how == How::OtherSocket {
        book.other_socket.retain(|(id, _)| *id != output.id);
        book.other_socket.push((output.id.clone(), m.name.clone()));
    }
    let (was, now) = ((mark.width, mark.height), (m.width, m.height));
    if was.0 == 0 || was.1 == 0 {
        (mark.width, mark.height) = now;
    } else if was != now && same_shape(was, now) {
        (mark.width, mark.height) = now;
        book.resized.push((output.id.clone(), now));
    }
    if output.display.as_ref() != Some(&mark) {
        output.display = Some(mark);
    }
}

/// What to ask about the open projectors, one question for each at most.
fn asks(
    project: &Project,
    open: &[String],
    desk: &Desk<'_>,
    found: &[Option<Found>],
) -> Vec<DisplayAsk> {
    if desk.looking {
        return Vec::new();
    }
    let used: Vec<usize> = project
        .outputs
        .iter()
        .filter_map(|o| placed_on_index(o, desk.monitors).map(|(i, _)| i))
        .collect();
    // A display held for one projector is not offered to another.
    let held = found.iter().filter_map(|f| match f {
        Some(Found::Held(index)) => Some(*index),
        _ => None,
    });
    let spoken_for: Vec<usize> = used.iter().copied().chain(held).collect();
    let free: Vec<String> = desk
        .open_ones(&spoken_for)
        .map(|(_, m)| m.name.clone())
        .collect();
    let alike: Vec<&str> = project
        .outputs
        .iter()
        .zip(found)
        .filter(|(_, f)| matches!(f, Some(Found::At(_, How::LookAlike))))
        .map(|(o, _)| o.id.as_str())
        .collect();
    let mut for_the_missing = free.iter();
    let mut all = Vec::new();
    for (o, found) in project.outputs.iter().zip(found) {
        let (Some(found), true) = (found, open.contains(&o.id)) else {
            continue;
        };
        let Some((_, m)) = placed_on_index(o, desk.monitors) else {
            let free = match found {
                Found::Held(index) => desk.monitors.get(*index).map(|m| m.name.clone()),
                _ => for_the_missing.next().cloned(),
            };
            if let Some(free) = free.or_else(|| desk.under_the_editor(o, &used)) {
                all.push(DisplayAsk {
                    output: o.id.clone(),
                    doubt: Doubt::NotHere { free },
                });
            }
            continue;
        };
        let (on, other) = (m.name.clone(), free.first().cloned());
        let moved = desk
            .book
            .other_socket
            .iter()
            .any(|(id, name)| *id == o.id && same_name(name, &m.name));
        let shape = shape_kept(o, m);
        let doubt = match (found, shape) {
            (Found::At(_, How::LookAlike), _) => Doubt::LookAlike {
                on,
                with: alike
                    .iter()
                    .find(|id| **id != o.id)
                    .map(|id| (*id).to_string()),
                free: other,
            },
            (Found::At(_, How::NewDisplay), _) => Doubt::NewDisplay { on, free: other },
            _ if moved => Doubt::OtherSocket { on, free: other },
            (_, Some(was)) => Doubt::OtherShape {
                on,
                was,
                now: (m.width, m.height),
            },
            _ => continue,
        };
        all.push(DisplayAsk {
            output: o.id.clone(),
            doubt,
        });
    }
    all.retain(|ask| !desk.book.put_away.contains(ask));
    // Two that may have changed places are one question.
    let mut paired: Vec<String> = Vec::new();
    all.retain(|ask| {
        if let Doubt::LookAlike {
            with: Some(with), ..
        } = &ask.doubt
        {
            if paired.contains(&ask.output) {
                return false;
            }
            paired.push(with.clone());
        }
        true
    });
    all
}

/// The size of the display the picture of `output` was made for, when its display `m` has
/// another shape: until a person says otherwise the picture keeps its own.
pub fn shape_kept(output: &Output, m: &MonitorInfo) -> Option<(u32, u32)> {
    let mark = output.display_mark()?;
    let was = (mark.width, mark.height);
    (was.0 > 0 && was.1 > 0 && !same_shape(was, (m.width, m.height))).then_some(was)
}

/// True when a window of `output` belongs open now: its display is there, or lumap is just
/// reading which display is which, and the window opens by itself as soon as it knows.
pub fn has_a_display(output: &Output, monitors: &[MonitorInfo]) -> bool {
    placed_on_index(output, monitors).is_some()
        || output
            .display_mark()
            .is_some_and(|m| matches!(m.standing, Standing::Looking | Standing::Unsure))
}

/// True while `output` has a named display that is not known to be there: being read, or known
/// to be none of the connected ones.
pub fn in_doubt(output: &Output) -> bool {
    output
        .display_mark()
        .is_some_and(|m| m.standing != Standing::Placed)
}

impl Editor {
    /// Finds each projector's own display among `monitors` and puts its placement on it, so that
    /// everything that asks where a projector is gets the same answer. Called every frame before
    /// the projector windows are drawn, as an undo or another show brings old names back.
    ///
    /// It is no edit: nothing is undone by it, and it does not make the show unsaved.
    pub fn settle_displays(&mut self, monitors: &[MonitorInfo], now: Instant) {
        self.screens.displays.listen(now);
        if !self.screens.displays.in_use() || monitors.is_empty() {
            return;
        }
        if self.screens.displays.listed != monitors {
            self.screens.displays.listed = monitors.to_vec();
        }
        let looking = self.screens.displays.looking(now);
        let live = self.show_mode;
        let mut book = std::mem::take(&mut self.screens.displays);
        if !live {
            book.came.clear();
        }
        // Until it is known, the first display, as `free_displays_excluding` takes it.
        let editor = self
            .screens
            .editor_monitor
            .as_deref()
            .or_else(|| monitors.first().map(|m| m.name.as_str()));
        let desk = Desk {
            monitors,
            editor,
            book: &book,
            looking,
            live,
        };
        let found = desk.find_all(&self.project);
        for (output, found) in self.project.outputs.iter_mut().zip(&found) {
            match found {
                Some(Found::At(index, how)) => {
                    if let Some(m) = monitors.get(*index) {
                        settle_on(output, m, *how, &mut book);
                    }
                }
                Some(Found::AsPlaced) | None => stand(output, Standing::Placed),
                Some(Found::Looking) => stand(output, Standing::Looking),
                Some(Found::Unsure) => stand(output, Standing::Unsure),
                Some(Found::Held(_) | Found::Away) => stand(output, Standing::Away),
            }
        }
        // Live, a display that is still being read may be another one than it was.
        if !(live && looking) {
            for output in &self.project.outputs {
                if let Some((_, m)) = placed_on_index(output, monitors) {
                    book.is_on(&output.id, &m.name);
                }
            }
        }
        let desk = Desk {
            monitors,
            editor,
            book: &book,
            looking,
            live,
        };
        book.asks = asks(&self.project, &self.open_outputs, &desk, &found);
        self.screens.displays = book;
    }

    /// True when the answer `ask` offers may be pressed now. A press that moves a picture waits
    /// until no show runs; one that lights a projector that is dark has nothing to lose.
    pub fn may_answer_display(&self, ask: &DisplayAsk) -> bool {
        matches!(ask.doubt, Doubt::NotHere { .. }) || self.wall_can_be_borrowed()
    }

    /// Puts right what `ask` says, with its one press: the projector goes on the display it
    /// names, two projectors change places, or the picture takes the whole of its display.
    /// Returns false when there is nothing it can do.
    pub fn answer_display(&mut self, ask: &DisplayAsk) -> bool {
        if !self.may_answer_display(ask) {
            return false;
        }
        if let Doubt::LookAlike {
            with: Some(with), ..
        } = &ask.doubt
        {
            return self.swap_displays(&ask.output, with);
        }
        let target = match &ask.doubt {
            Doubt::NotHere { free } => Some(free),
            Doubt::OtherShape { on, .. } => Some(on),
            Doubt::OtherSocket { free, .. }
            | Doubt::NewDisplay { free, .. }
            | Doubt::LookAlike { free, .. } => free.as_ref(),
        };
        let found = target.and_then(|name| self.screens.displays.display(name).cloned());
        let Some(m) = found else {
            return false;
        };
        let done = self.place_output_even_live(&ask.output, &m);
        self.screens
            .displays
            .other_socket
            .retain(|(id, _)| *id != ask.output);
        done
    }

    /// The display is the right one: lumap knows it from now on, and asks no more.
    pub fn display_is_right(&mut self, ask: &DisplayAsk) {
        let mut ids = vec![ask.output.clone()];
        if let Doubt::LookAlike {
            with: Some(with), ..
        } = &ask.doubt
        {
            ids.push(with.clone());
        }
        if matches!(
            ask.doubt,
            Doubt::LookAlike { .. } | Doubt::NewDisplay { .. }
        ) {
            // Nothing is remembered of its old monitor: the next look marks this one.
            for id in &ids {
                let mark = self.project.output_mut(id).and_then(|o| o.display.as_mut());
                if let Some(mark) = mark {
                    mark.identity = None;
                }
            }
        }
        // What is remembered now goes into the show's file, unless there is nothing new.
        self.dirty |= !matches!(ask.doubt, Doubt::NotHere { .. } | Doubt::OtherShape { .. });
        self.screens.displays.put_away(ask);
    }

    fn swap_displays(&mut self, one: &str, other: &str) -> bool {
        let places = (
            self.project.output(one).map(|o| o.placement.clone()),
            self.project.output(other).map(|o| o.placement.clone()),
        );
        let (Some(first), Some(second)) = places else {
            return false;
        };
        self.edit_repair(format!("Swap projectors {one} and {other}"), |p| {
            for (id, placement) in [(one, second), (other, first)] {
                if let Some(o) = p.output_mut(id) {
                    o.placement = placement;
                    o.display = None;
                }
            }
        })
    }

    /// [`Self::place_output`], also during a show for a projector that is dark because its
    /// display is not there.
    fn place_output_even_live(&mut self, id: &str, m: &MonitorInfo) -> bool {
        if !self.show_mode {
            self.place_output(id, Some(m));
            return true;
        }
        let Some(o) = self.project.output_mut(id) else {
            return false;
        };
        o.placement = Some(Placement {
            monitor: m.name.clone(),
            x: m.x,
            y: m.y,
        });
        o.display = None;
        (o.width, o.height) = (m.width, m.height);
        // A person said so, whatever the system says of that display.
        self.screens.displays.is_on(id, &m.name);
        self.dirty = true;
        true
    }

    /// Puts the projectors that have no display on free ones, but not one whose own display
    /// lumap knows and cannot find: that one waits, and a person is asked. Returns how many it
    /// placed.
    pub fn place_new_projectors(
        &mut self,
        monitors: &[MonitorInfo],
        editor_monitor: Option<&str>,
    ) -> usize {
        let new: Vec<String> = self
            .unplaced_projectors(monitors)
            .into_iter()
            .filter(|id| !self.project.output(id).is_some_and(in_doubt))
            .collect();
        let free: Vec<MonitorInfo> = self
            .free_displays_excluding(monitors, editor_monitor)
            .into_iter()
            .cloned()
            .collect();
        for (id, m) in new.iter().zip(&free) {
            self.place_output(id, Some(m));
            if !self.show_mode {
                self.screens.displays.is_on(id, &m.name);
            }
        }
        new.len().min(free.len())
    }
}

#[cfg(test)]
#[path = "settle_tests.rs"]
mod tests;
