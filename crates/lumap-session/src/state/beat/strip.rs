//! What a person puts right on the song strip: where a part begins, and which beat is the one.
//! Each is one undo step, and all presses of one go are one too.

use super::super::Editor;
use lumap_core::beatmap::SongBeat;
use lumap_core::soundtrack::clock;

/// The name of the undo step of "This is one".
pub const ONE_STEP: &str = "This is one";
/// Presses further apart than this, in seconds, are two goes (or than a bar and a bit, when
/// that is more: some press once a bar).
const GO_GAP: f64 = 2.0;
/// The most presses of one go that count: the newest.
const PRESSES: usize = 16;

/// One go at "This is one": the presses so far, and the song as it was before the first.
#[derive(Debug, Clone, Default)]
pub struct TapGo {
    taps: Vec<f64>,
    before: Option<SongBeat>,
    /// What the go has made of the song, and the length of the undo history with its step.
    made: Option<(SongBeat, usize)>,
}

impl TapGo {
    /// How many presses count so far.
    #[must_use]
    pub fn presses(&self) -> usize {
        self.taps.len()
    }

    /// Whether a press at `at` seconds into the song belongs to this go.
    fn goes_on(&self, path: &str, at: f64) -> bool {
        let Some(before) = self.before.as_ref().filter(|b| b.path == path) else {
            return false;
        };
        let bar = before.median_bar_seconds().unwrap_or(0.0);
        self.taps
            .last()
            .is_some_and(|last| at > *last && at - last <= GO_GAP.max(bar * 1.25))
    }
}

impl Editor {
    /// "This is one", pressed `into` seconds into song `track`: the bars begin there. Presses
    /// that follow on in `go` are taken together (tapping along) and stay one undo step. False
    /// when the editor is locked or the song was not heard.
    pub fn this_is_one(&mut self, track: usize, into: f64, go: &mut TapGo) -> bool {
        if self.show_mode || !into.is_finite() {
            return false;
        }
        let Some(song) = self.song_beat(track).cloned() else {
            return false;
        };
        // Anything else done to the song (or undone) meanwhile ends the go.
        let ours = go
            .made
            .as_ref()
            .map_or(go.before.as_ref() == Some(&song), |(made, steps)| {
                *made == song && *steps == self.history.undo_len()
            });
        if !ours || !go.goes_on(&song.path, into) {
            *go = TapGo {
                before: Some(song.clone()),
                ..TapGo::default()
            };
        }
        go.taps.push(into);
        let extra = go.taps.len().saturating_sub(PRESSES);
        go.taps.drain(..extra);
        let before = go.before.clone().unwrap_or_else(|| song.clone());
        let new = before.fit_taps(&go.taps);
        if new != song {
            // The step of the presses before this one makes way for the step of them all.
            if go.made.take().is_some() {
                self.undo();
            }
            if new != before {
                let kept = new.clone();
                if !self.edit_named(ONE_STEP, move |p| p.beatmap.set(kept)) {
                    return false;
                }
                go.made = Some((new.clone(), self.history.undo_len()));
            }
        }
        self.status = if new.has_clear_beat() {
            let first = new.bars.iter().find(|b| **b >= into - 0.5).unwrap_or(&into);
            format!(
                "The bars begin here, at {} of the song. Press again on the next one to be surer.",
                clock(*first)
            )
        } else {
            "No steady beat was heard in this song: tap along for four beats.".into()
        };
        true
    }

    /// Moves the cut that opens part `cut` of song `track` to the bar nearest `to` seconds into
    /// the song. False when the editor is locked or the cut cannot go there.
    pub fn move_cut(&mut self, track: usize, cut: usize, to: f64) -> bool {
        self.edit_cut(track, cut, "Move a part of the song", |b| {
            b.with_cut(cut, to)
        })
    }

    /// Puts the cut that opens part `cut` of song `track` back where it was heard.
    pub fn put_cut_back(&mut self, track: usize, cut: usize) -> bool {
        self.edit_cut(track, cut, "Put a part back", |b| b.with_cut_back(cut))
    }

    fn edit_cut(
        &mut self,
        track: usize,
        cut: usize,
        name: &str,
        f: impl FnOnce(&SongBeat) -> SongBeat,
    ) -> bool {
        if self.show_mode {
            return false;
        }
        let Some(old) = self.song_beat(track) else {
            return false;
        };
        let new = f(old);
        if new == *old {
            return false;
        }
        let said = new.parts.get(cut).map(|part| {
            let next = if self.has_made_show() {
                " Rebuild show to follow it."
            } else {
                ""
            };
            format!(
                "{} begins at {} now. Listening again keeps it.{next}",
                part.kind.label(),
                clock(part.from)
            )
        });
        let ok = self.edit_named(name, move |p| p.beatmap.set(new));
        if let Some(said) = said.filter(|_| ok) {
            self.status = said;
        }
        ok
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "strip_tests.rs"]
mod tests;
