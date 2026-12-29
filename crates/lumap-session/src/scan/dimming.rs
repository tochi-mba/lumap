//! lumap's own light, turned down when it burns the camera's picture.
//!
//! A camera that cannot lower its exposure far enough (a phone in a dark room, an action
//! camera) photographs a white wall as pure white, and nothing can be read there. After the
//! white and black photos the scan looks for that. It then shows white and every stripe at a
//! lower level and looks again, at most [`STEPS`] times, and keeps the level that burnt least.
//! Only when that is not enough is the person asked.

use super::{sync, Editor, Gray, Instant, Kind, Rgba, ScanSession};
use lumap_vision::doubt::{CLIPPED_DIMMER, CLIPPED_LEVEL};
use lumap_vision::framing::{Framing, BURNT_SHARE};
use lumap_vision::graycode::PatternFrame;

/// The projector's full light.
const FULL: u8 = 255;
/// Times the light is turned down before the person is asked.
const STEPS: u8 = 3;
/// The dimmest the light is turned to: below it a camera reads more noise than light.
const LEAST: u8 = 20;
/// Burnt over more than this, the light starts further down.
const MOSTLY: f64 = 0.6;

/// How bright the projector being scanned shows its pictures, and what came of it.
#[derive(Debug, Clone)]
pub(super) struct Dimming {
    level: u8,
    /// Times it was turned down since the person last changed something.
    steps: u8,
    /// Nothing more is tried.
    settled: bool,
    /// The least share that was burnt so far, and the level it was at.
    best: Option<(f64, u8)>,
    /// A picture of the white wall while it is burnt, and when it was taken: what the places
    /// that are not burnt are compared with.
    pub(super) anchor: Option<(Vec<u8>, Instant)>,
    /// What the scan has to say about the camera's place once it is done.
    notes: Vec<String>,
}

impl Default for Dimming {
    fn default() -> Self {
        Self {
            level: FULL,
            steps: 0,
            settled: false,
            best: None,
            anchor: None,
            notes: Vec::new(),
        }
    }
}

impl Dimming {
    /// The level white is shown at.
    pub(in crate::scan) fn level(&self) -> u8 {
        self.level
    }

    /// Takes in how the white photo came out: burnt over a share of what the projector lights,
    /// or so `faint` that it hardly shows. True when the level changed, so that white and black
    /// have to be photographed again.
    pub(super) fn judge(&mut self, burnt: Option<f64>, faint: bool) -> bool {
        if self.settled {
            return false;
        }
        let was = self.level;
        let Some(share) = burnt else {
            if faint && was < FULL {
                // Turned down too far: half-way back, and no more of it.
                self.level = was.saturating_mul(2);
                self.settled = true;
            }
            return self.level != was;
        };
        if self.best.is_none_or(|(least, _)| share < least) {
            self.best = Some((share, was));
        }
        if self.steps < STEPS && was > LEAST {
            self.steps += 1;
            self.level = if was < FULL {
                (was / 2).max(LEAST)
            } else if share > MOSTLY {
                CLIPPED_DIMMER
            } else {
                CLIPPED_LEVEL
            };
        } else {
            self.level = self.best.map_or(FULL, |(_, level)| level);
            self.settled = true;
        }
        self.level != was
    }

    /// The camera never showed the dimmed white: back to a level it did show. False when the
    /// light was not turned down, so that is not why.
    pub(super) fn unseen(&mut self) -> bool {
        if self.level == FULL {
            return false;
        }
        self.level = self
            .best
            .map(|(_, level)| level)
            .filter(|&level| level > self.level)
            .unwrap_or(FULL);
        self.settled = true;
        true
    }

    /// The person changed something: the same level, and as many tries as at the start.
    pub(super) fn again(&mut self) {
        (self.steps, self.settled, self.best) = (0, false, None);
    }

    /// Full light for the next projector. What there is to say is kept.
    pub(super) fn next_projector(&mut self) {
        *self = Self {
            notes: std::mem::take(&mut self.notes),
            ..Self::default()
        };
    }

    /// A pattern as bright as the light is now.
    pub(super) fn dim(&self, pattern: &mut Gray) {
        if self.level < FULL {
            for v in &mut pattern.data {
                *v = (u16::from(*v) * u16::from(self.level) / u16::from(FULL)) as u8;
            }
        }
    }
}

impl ScanSession {
    pub(in crate::scan) fn dimming_level(&self) -> u8 {
        self.dimming.level()
    }

    /// Whether lumap turned its own light down for the projector being scanned.
    pub fn dimmed(&self) -> bool {
        self.dimming.level < FULL
    }

    /// Whether lumap turned its own light down for this projector and the picture stayed burnt.
    pub fn dimming_failed(&self) -> bool {
        self.dimming.steps > 0 && self.framing.as_ref().is_some_and(|f| f.burnt().is_some())
    }

    /// What could make the next scan better, though this one is done: a camera that is far off.
    pub fn notes(&self) -> &[String] {
        &self.dimming.notes
    }

    /// Turns the projector's light down (or back up a little) when the white photo came out
    /// `burnt` (or `faint`) and starts this projector again at white. True when it did.
    pub(super) fn turn_light(
        &mut self,
        editor: &mut Editor,
        burnt: Option<f64>,
        faint: bool,
    ) -> bool {
        if self.kind == Kind::Drift || !self.dimming.judge(burnt, faint) {
            return false;
        }
        log::info!(
            target: "lumap::scan",
            "white came out {}; looking again with the projector's light at {} of 255",
            burnt.map_or("faint".to_string(), |b| format!("burnt over {:.0} %", b * 100.0)),
            self.dimming.level
        );
        self.retry_visibility(editor);
        true
    }

    /// True while the camera is still lowering its exposure for a white wall that is burnt. The
    /// burnt part looks the same in every picture meanwhile, so it is the places that are not
    /// burnt that must hold still.
    pub(super) fn coming_down(&mut self, small: &[u8], now: Instant) -> bool {
        let burnt = self
            .reference
            .as_ref()
            .is_some_and(|before| sync::burnt(before, small) >= BURNT_SHARE);
        if !burnt || self.kind == Kind::Drift {
            self.dimming.anchor = None;
            return false;
        }
        if let Some((before, at)) = &self.dimming.anchor {
            if now.saturating_duration_since(*at) < sync::HOLD {
                return true;
            }
            if sync::rest_held(before, small) == Some(true) {
                return false;
            }
        }
        self.dimming.anchor = Some((small.to_vec(), now));
        true
    }

    /// White is photographed again part-way, after the black before it: every photo of white
    /// kept so far makes way for it, the one in colour too, and the stripes go on at `resume`.
    pub(super) fn retaken_white(
        &mut self,
        editor: &mut Editor,
        photo: &Rgba,
        gray: Gray,
        resume: usize,
    ) {
        let black = self
            .story
            .verify
            .retake_black
            .take()
            .or_else(|| self.black_gray.clone());
        let footprint = self.framing.as_ref().map(|f| f.footprint.clone());
        self.frame = resume;
        self.shown = false;
        self.last_pattern = None;
        if let (Some(black), Some(footprint)) = (black, footprint) {
            let burnt = lumap_vision::framing::check(&gray, &black).burnt();
            if self.turn_light(editor, burnt, false) {
                return;
            }
            self.story
                .verify
                .install_fresh_wb(&gray, &black, resume, &footprint);
            if let Some(d) = &mut self.decoder {
                d.add(0, &gray);
                d.add(1, &black);
            }
            self.tape_read(PatternFrame::White);
            self.tape_read(PatternFrame::Black);
            self.black_gray = Some(black);
        } else {
            self.story.verify.retaking_wb = None;
        }
        let (dx, dy) = self.story.verify.camera_shift;
        let colour = shifted_back(photo, dx, dy);
        if let Some(preview) = &mut self.preview {
            preview.recolour(&colour);
        }
        self.white_color = Some(colour);
        self.white_gray = Some(gray);
    }

    /// Keeps what there is to say about the camera's place for this projector's scan.
    pub(super) fn note_far(&mut self, id: &str) {
        let Some(advice) = self.framing.as_ref().and_then(Framing::far) else {
            return;
        };
        self.note_of(id, advice);
    }

    /// Keeps something to say about projector `id`'s scan once it is done, with its name when
    /// there are several.
    pub(super) fn note_of(&mut self, id: &str, note: String) {
        self.dimming.notes.push(if self.projectors.len() > 1 {
            format!("{id}: {note}")
        } else {
            note
        });
    }
}

/// A colour photo moved back by how far the camera moved, like the grey ones.
pub(super) fn shifted_back(photo: &Rgba, dx: f64, dy: f64) -> Rgba {
    let channel = |c: usize| {
        let plane = Gray {
            width: photo.width,
            height: photo.height,
            data: photo.data.iter().skip(c).step_by(4).copied().collect(),
        };
        super::verify::shift_back(&plane, dx, dy)
    };
    let (red, green, blue) = (channel(0), channel(1), channel(2));
    let data = red
        .data
        .iter()
        .zip(&green.data)
        .zip(&blue.data)
        .flat_map(|((r, g), b)| [*r, *g, *b, 255])
        .collect();
    Rgba {
        width: photo.width,
        height: photo.height,
        data,
    }
}

#[cfg(test)]
#[path = "dimming_tests.rs"]
mod tests;
