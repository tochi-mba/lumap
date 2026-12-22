//! What Last Light reads of the room, told to the show's sources once a frame from the
//! ambient tick: how many whole minutes the camera has seen the room empty (which starts the
//! sunset early, see [`lumap_core::last_light::LastLightConfig::evaluate_at`]) and, for each
//! Last Light source, the scan of the projector it is shown on, whose shelves hold the last of
//! the light. And what the room's night (Evening wind-down, its sleep, the Path Light) does to
//! the wall at this moment, so that the two make one night: nothing is dimmed twice, and a wall
//! that sleep kept black comes back dark, not lit.
//!
//! A Last Light fills its projector (the Design tile puts it on a surface over the whole
//! picture), so the scan's room fields, in the projector's pixels, are its own `[0, 1]^2`.

use crate::room::fields::fields_for;
use crate::room::source_size;
use crate::scan::ScanData;
use crate::Editor;
use lumap_core::last_light::{LastLightScan, LedgeSpan, NightOver};
use lumap_core::project::Project;
use lumap_sources::last_light_src::{is_last_light_source, LastLightRoom};
use lumap_sources::live_input::localtime;
use lumap_vision::room_fields::RoomFields;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

/// The widest relief grid handed to Last Light: it only lifts proud things a little, so a
/// coarse grid draws the same and is cheap to compare.
const RELIEF_MOST: u32 = 64;

impl Editor {
    /// True while a Last Light is shown on a visible surface.
    #[must_use]
    pub fn last_light_on_the_wall(&self) -> bool {
        self.project
            .surfaces
            .iter()
            .any(|s| s.visible && s.opacity > 0.0 && is_last_light_source(&self.project, &s.source))
    }

    /// Whole minutes the camera has seen the room empty (0 while someone is there, or while
    /// no camera watches it): what starts Last Light's sunset early. A short gap in the
    /// pictures holds them where they were.
    #[must_use]
    pub fn empty_room_minutes(&self) -> u32 {
        let watched = self.presence.seeing || self.presence_held_through_gap();
        if self.project.ambient.presence.enabled && watched {
            self.presence.empty_minutes
        } else {
            0
        }
    }

    /// Tells the show's sources what Last Light reads of the room now (see the module's
    /// notes), and with it what Borrow a Colour does and how each Mote that follows the room
    /// feels. Nothing is sent on when nothing in it changed.
    pub fn tell_last_light(&mut self) {
        let mut scans = HashMap::new();
        for source in &self.project.sources {
            if !is_last_light_source(&self.project, &source.id) {
                continue;
            }
            let scan = self
                .project
                .surfaces
                .iter()
                .filter(|s| s.source == source.id && s.visible)
                .find_map(|s| self.scans.get(&s.output));
            if let Some(scan) = scan {
                scans.insert(source.id.clone(), last_light_scan(&scan));
            }
        }
        let shown = self.last_light_in_the_show();
        let (asleep, over) = if shown {
            self.night_over_the_wall()
        } else {
            (false, NightOver::default())
        };
        let borrow = self.tell_borrow();
        let pets = self.tell_pets();
        let room = LastLightRoom {
            empty_minutes: self.empty_room_minutes(),
            // An hour held by hand needs no clock.
            clock_waits: self.held_hour.is_none()
                && self.known_hour().is_none()
                && !localtime::unknown(),
            asleep,
            over,
            scans,
            borrow,
            pets,
        };
        self.sources.set_last_light_room(room);
    }

    /// True while the show has a Last Light, on the wall or not.
    #[must_use]
    pub fn last_light_in_the_show(&self) -> bool {
        let sources = &self.project.sources;
        sources
            .iter()
            .any(|s| is_last_light_source(&self.project, &s.id))
    }

    /// Whether the room's night keeps the wall black now, and what it does to a picture on it:
    /// read off what it lays over an empty show, by the one rule it has.
    fn night_over_the_wall(&self) -> (bool, NightOver) {
        let mut wall = Project {
            night_mode: self.project.night_mode.clone(),
            master: 1.0,
            ..Project::default()
        };
        let laid = self.lay_night_over(&mut wall);
        let night = wall.night_mode.sanitised();
        let cap = if night.enabled {
            night.max_luminance
        } else {
            1.0
        };
        let path_light = if laid && night.enabled {
            self.path_light_level(self.sources.time())
        } else {
            0.0
        };
        // Sleep fades the whole picture out, and the picture lets it. A Path Light lifts it
        // again, to just the light it asks for.
        let dims_to = if path_light > 0.0 {
            cap * wall.master as f32
        } else {
            cap
        };
        let asleep = wall.blackout || wall.master < 0.5;
        let over = NightOver {
            dims_to,
            path_light,
        };
        (asleep, over)
    }
}

/// Each scan's Last Light shape, kept while the scan lives.
type Kept = Mutex<Vec<(Weak<ScanData>, Arc<LastLightScan>)>>;

/// The shapes kept, shared by every editor in the process.
fn kept() -> &'static Kept {
    static KEPT: OnceLock<Kept> = OnceLock::new();
    KEPT.get_or_init(|| Mutex::new(Vec::new()))
}

/// What Last Light reads of `scan`: its level ledges and a coarse relief grid, worked out once
/// per scan.
#[must_use]
pub fn last_light_scan(scan: &Arc<ScanData>) -> Arc<LastLightScan> {
    {
        let mut all = kept().lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|(s, _)| s.strong_count() > 0);
        if let Some((_, shape)) = all
            .iter()
            .find(|(s, _)| std::ptr::eq(s.as_ptr(), Arc::as_ptr(scan)))
        {
            return Arc::clone(shape);
        }
    }
    let shape = Arc::new(shape_of(&fields_for(scan, source_size(Some(scan)))));
    kept()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push((Arc::downgrade(scan), Arc::clone(&shape)));
    shape
}

/// The level ledges of `fields` in `[0, 1]^2`, and its relief at no more than
/// [`RELIEF_MOST`] across (none when the scan found nothing standing off the wall).
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn shape_of(fields: &RoomFields) -> LastLightScan {
    let (w, h) = (fields.width.max(1), fields.height.max(1));
    let (wf, hf) = (w as f32, h as f32);
    let norm = |p: [f32; 2]| [(p[0] / wf).clamp(0.0, 1.0), (p[1] / hf).clamp(0.0, 1.0)];
    let ledges = fields
        .anchors
        .ledges
        .iter()
        .filter(|r| r.is_level())
        .map(|r| LedgeSpan {
            a: norm(r.a),
            b: norm(r.b),
            score: if r.score.is_finite() {
                r.score.clamp(0.0, 1.0)
            } else {
                0.0
            },
        })
        .collect();
    let relief = &fields.relief;
    let whole = relief.width == w
        && relief.height == h
        && relief.data.len() == (w as usize) * (h as usize)
        && relief.data.iter().any(|v| *v > 0.0);
    let relief = whole.then(|| {
        let rw = w.min(RELIEF_MOST);
        let rh = ((u64::from(h) * u64::from(rw)) / u64::from(w)).clamp(1, u64::from(h));
        let rh = u32::try_from(rh).unwrap_or(1);
        let mut data = Vec::with_capacity((rw as usize) * (rh as usize));
        for y in 0..rh {
            let sy = ((u64::from(y) * u64::from(h)) / u64::from(rh)) as usize;
            for x in 0..rw {
                let sx = ((u64::from(x) * u64::from(w)) / u64::from(rw)) as usize;
                let v = relief.data[sy * (w as usize) + sx];
                data.push(if v.is_finite() {
                    v.clamp(0.0, 1.0)
                } else {
                    0.0
                });
            }
        }
        (rw, rh, data)
    });
    LastLightScan { ledges, relief }
}

#[cfg(test)]
#[path = "last_light_room_tests.rs"]
mod tests;
