//! A party: a show of its own in the mapped room, over whatever the person had open. Their
//! editor is set aside whole (its undo, its unsaved edits, its place in a show) and comes back
//! when the party is over, so a party started by mistake costs nothing.
//!
//! The party begins at once with a first show made for music nobody has heard. With songs, they
//! are read and listened to meanwhile, and the show made to them fades in over it, also live:
//! this is the one show that never waits for itself to be over. With music from another app the
//! first show is the show, and its look waits when that music stops.

use super::super::{Editor, CROSSFADE};
use super::NewShow;
use crate::party::{CODE_SECONDS, QUIET_SECONDS};
use crate::versions::one_file;
use lumap_control::web::{qr_modules, RemoteRole};
use lumap_core::autoshow::{build_party, Score, PARTY_SECONDS, PREFIX};
use lumap_core::cues::start_times;
use lumap_core::params::ParamValue;
use lumap_core::project::Project;
use lumap_core::soundtrack::Track;
use lumap_core::undo::History;
use lumap_sources::SourceSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

/// Quieter than this nothing plays.
const SILENT: f32 = 0.01;
/// How long the show made to the songs takes to fade in over the first one, in seconds.
const FADE_IN: f64 = 4.0;

/// The party that is on.
#[allow(clippy::struct_excessive_bools)]
pub struct Party {
    /// The person's own editor, as it was.
    before: Box<Editor>,
    /// Songs of theirs play; else it follows what another app plays.
    songs: bool,
    /// How often *Party's over* had been said when it began: once more ends it.
    parties: u64,
    /// The phone remote was off and was started for the party.
    started_remote: bool,
    /// Since when nothing plays.
    quiet_since: Option<f64>,
    /// The look on the wall waits for the music.
    held: bool,
    /// Somebody let a held show run on: it is theirs until music is heard again.
    left_alone: bool,
    /// The guests' code, and until when it is on the wall.
    code: Option<(f64, usize, Vec<bool>)>,
}

impl Editor {
    /// True while a party is on.
    #[must_use]
    pub fn party_on(&self) -> bool {
        self.waiting.party.is_some()
    }

    /// True when `path` is the file of the show that waits behind the party.
    pub(in crate::state) fn waits_behind_the_party(&self, path: &Path) -> bool {
        let party = self.waiting.party.as_ref();
        party
            .and_then(|p| p.before.path.as_deref())
            .is_some_and(|mine| one_file(mine, path))
    }

    /// Why no party can begin now; `None` when one can.
    #[must_use]
    pub fn party_refused(&self) -> Option<&'static str> {
        if self.party_on() {
            Some("The party is on already.")
        } else if self.show_mode {
            Some("A show is live. Unlock the editor first (Escape twice), then start the party.")
        } else {
            None
        }
    }

    /// Begins a party in `room` (see [`crate::party`]) with these songs, or, with none, to what
    /// another app plays. The first look is on from here; the caller opens the windows and goes
    /// live. This editor's own show is set aside until [`Editor::end_party`], its unsaved changes in
    /// its autosave first: a party that cannot keep them does not begin. On an error the show is
    /// open as it was.
    pub fn begin_party(&mut self, room: Project, songs: &[PathBuf]) -> Result<(), String> {
        if let Some(why) = self.party_refused() {
            return Err(why.into());
        }
        let mut project = room;
        project.outside_music = songs.is_empty();
        // Start the party at the open show's Master brightness and music volume.
        project.master = self.project.master;
        project.music_volume = self.project.music_volume;
        build_party(
            &mut project,
            &Score::unheard(PARTY_SECONDS),
            &self.soft_surfaces(),
            &self.surface_parts(),
        )?;
        self.keep_before_a_party()?;
        let now = self.sources.time();
        self.set_aside(now);
        let mut party = Self::with_cameras(project, None, Arc::clone(&self.cameras));
        party.sources.set_time(now);
        party.adopt_services(self);
        party.remote_host = self.remote_host;
        // Carry over ready scans matching the party's projectors so beam dimming works from frame 0.
        for output in &party.project.outputs {
            if let Some(scan) = self.scans.get(&output.id) {
                party.scans.put_shared(scan);
            }
        }
        party.remote_dirty = true;
        // The party has no ambient scene of its own to keep in the room's file.
        party.room_file = None;
        party.take_players(self);
        party.open_outputs.clone_from(&self.open_outputs);
        let outputs = &party.project.outputs;
        party
            .open_outputs
            .retain(|id| outputs.iter().any(|o| o.id == *id));
        let parties = party.phone_store().parties();
        let before = Box::new(std::mem::replace(self, party));
        self.waiting.party = Some(Party {
            before,
            songs: !songs.is_empty(),
            parties,
            started_remote: false,
            quiet_since: None,
            held: false,
            left_alone: false,
            code: None,
        });
        self.cue_go(0, now);
        self.add_songs(songs);
        self.status = "The party is on. Party's over brings back what you had open.".into();
        Ok(())
    }

    /// Writes what nobody has saved to this show's autosave, where it is found again however the
    /// party ends: from here until the party is over nothing else writes it.
    fn keep_before_a_party(&mut self) -> Result<(), String> {
        self.stop_trying();
        // What was only tried is not brought back as the show.
        if let Some(ended) = self.settle_try_for_the_show() {
            log::info!("before the party: {ended}");
        }
        if !self.dirty {
            return Ok(());
        }
        let why = match self.write_autosave(Instant::now()) {
            Ok(true) => {
                self.flush_disk_writer();
                if !self.autosave.is_failing() {
                    return Ok(());
                }
                self.status.clone()
            }
            Ok(false) => "other unsaved work is still kept in their place".to_string(),
            Err(e) => e,
        };
        Err(format!(
            "The party has not begun: your unsaved changes could not be kept first ({why}). Save \
             your show, then start the party."
        ))
    }

    /// Gets this editor ready to wait out a party: its show paused where it is, its sound off,
    /// and its films and cameras let go.
    fn set_aside(&mut self, now: f64) {
        self.exit_tool_stage();
        self.cancel_countdown();
        self.pause_show(now);
        self.ambient_sound.stop();
        self.close_sources(now);
    }

    fn close_sources(&mut self, now: f64) {
        self.sources = SourceSet::open_with(&Project::default(), &self.base_dir(), &self.cameras).0;
        self.sources.set_time(now);
    }

    /// Takes over the player and the ear of `from` when they have nothing to do there.
    fn take_players(&mut self, from: &mut Self) {
        if !from.jukebox.playing() && !from.jukebox.paused() {
            std::mem::swap(&mut self.jukebox, &mut from.jukebox);
        }
        if !from.maker.busy() {
            std::mem::swap(&mut self.maker, &mut from.maker);
        }
    }

    /// Ends the party: its music stops, live mode is left, a phone remote started for it is off
    /// again, its guests are sent home, and the editor is as it was before. False when none is on.
    pub fn end_party(&mut self) -> bool {
        self.end_party_handing_back().is_some()
    }

    /// [`Self::end_party`], handing back the party's own editor with its show in it, for a caller
    /// that still has to ask whether to save it. Nothing of it plays or listens any more.
    pub fn end_party_handing_back(&mut self) -> Option<Box<Self>> {
        let party = self.waiting.party.take()?;
        let now = self.sources.time();
        if self.show_mode {
            self.exit_show_mode();
        }
        self.jukebox.stop();
        // Ended by another show or by closing lumap: nobody said *Party's over* to the phones,
        // and a guest's link or key would let them in the next time the remote is on.
        if party.parties == self.phone_store().parties() {
            self.party_over();
        }
        if party.started_remote {
            if let Err(e) = self.set_remote_port(0) {
                log::warn!("the phone remote after the party: {e}");
            }
        }
        let mut before = party.before;
        before.adopt_services(self);
        before.remote_host = self.remote_host;
        if !before.jukebox.playing() && !before.jukebox.paused() {
            before.jukebox = std::mem::take(&mut self.jukebox);
        }
        if !before.maker.busy() && !self.maker.busy() {
            before.maker = std::mem::take(&mut self.maker);
        }
        let mut spent = Box::new(std::mem::replace(self, *before));
        spent.close_sources(now);
        self.sources.set_time(now);
        self.reload_sources();
        self.status = if self.show_paused() {
            "The party is over. Your show is back, paused where it was.".into()
        } else {
            "The party is over. What you had open is back as it was.".into()
        };
        Some(spent)
    }

    /// Does `f`, something the party does to its own show (a projector put on its display): it
    /// counts as nobody's change, so it is not asked about at the end.
    pub fn as_the_party(&mut self, f: impl FnOnce(&mut Self)) {
        let (dirty, steps) = (self.dirty, self.history.can_undo());
        f(self);
        self.dirty = dirty;
        if !steps {
            self.history = History::default();
        }
    }

    /// What somebody changed in the party's show that is in no file, in words: it goes with the
    /// party unless the show is saved. `None` when there is nothing.
    #[must_use]
    pub fn party_changes(&self) -> Option<String> {
        if !self.party_on() || !self.dirty {
            return None;
        }
        if self.path.is_some() {
            return Some("what was changed since it was saved".into());
        }
        let last = self.history.undo_label();
        Some(match (self.history.undo_len(), last) {
            (0, _) => "what was changed while it played".into(),
            (1, None) => "1 change".into(),
            (1, Some(last)) => format!("1 change ({last})"),
            (n, None) => format!("{n} changes"),
            (n, Some(last)) => format!("{n} changes (the last: {last})"),
        })
    }

    /// True once *Party's over* was said during this party, at the computer or on the owner's
    /// phone: the caller then ends it.
    #[must_use]
    pub fn party_is_over(&self) -> bool {
        self.waiting
            .party
            .as_ref()
            .is_some_and(|p| p.parties != self.phone_store().parties())
    }

    /// Notes that the phone remote was started for the party, so it stops with it.
    pub fn party_started_the_remote(&mut self) {
        if let Some(party) = &mut self.waiting.party {
            party.started_remote = true;
        }
    }

    /// Notes that somebody switched the phone remote on or off themselves during the party: it
    /// stays as they put it.
    pub fn party_leaves_the_remote(&mut self) {
        if let Some(party) = &mut self.waiting.party {
            party.started_remote = false;
        }
    }

    /// Puts the code of the Guest link on the wall for [`CODE_SECONDS`]. Only ever that link: a
    /// guest changes the lamp and plays, and anybody who sees a wall can use what is on it.
    /// False when no party is on or the phone remote is off.
    pub fn show_party_code(&mut self) -> bool {
        // The plain address first: a guest is not met by a warning about a certificate.
        let link = self
            .remote_plain_role_url(RemoteRole::Guest)
            .or_else(|| self.remote_role_url(RemoteRole::Guest));
        let until = self.sources.time() + CODE_SECONDS;
        let Some(party) = &mut self.waiting.party else {
            return false;
        };
        party.code = link
            .and_then(|link| qr_modules(&link))
            .map(|(side, dark)| (until, side, dark));
        party.code.is_some()
    }

    /// The guests' code while it is on the wall: how many dots wide, and which are dark.
    #[must_use]
    pub fn party_code(&self) -> Option<(usize, &[bool])> {
        let (_, side, dark) = self.waiting.party.as_ref()?.code.as_ref()?;
        Some((*side, dark))
    }

    /// How the party is doing, in a sentence.
    #[must_use]
    pub fn party_says(&self) -> Option<String> {
        let party = self.waiting.party.as_ref()?;
        Some(if party.songs {
            match (&self.maker.doing, self.project.soundtrack.is_empty()) {
                (Some(doing), true) => format!("{doing}. The first look is on until then."),
                (Some(doing), false) => {
                    format!("{doing}. The show made to your songs fades in by itself.")
                }
                (None, _) => "The show follows your songs, and starts again after the last.".into(),
            }
        } else if let Some(notice) = self.outside_music_notice() {
            notice.into()
        } else if party.held || party.quiet_since.is_some() {
            "Nothing is playing on this computer. Start your music in any app: the look waits \
             for it."
                .into()
        } else {
            "The looks follow what plays on this computer.".into()
        })
    }

    /// One moment of the party: the code comes off the wall when its time is up, and a look
    /// waits while the music of another app is silent, and goes on when it is back.
    pub(super) fn tick_party(&mut self) {
        let now = self.sources.time();
        let level = self.last_outside.level;
        let deaf = self.last_outside.protected_stream || !self.project.outside_music;
        let Some(party) = &mut self.waiting.party else {
            return;
        };
        if party.code.as_ref().is_some_and(|(until, ..)| now >= *until) {
            party.code = None;
        }
        let paused = self.cues.paused.is_some();
        // The show was let run on by hand, or a GO ended the wait.
        if party.held && !paused {
            party.held = false;
            party.left_alone = true;
        }
        // What cannot be heard is not silence: the show then runs on.
        if party.songs || deaf || level.is_none_or(|l| l > SILENT) {
            party.quiet_since = None;
            party.left_alone = false;
            if std::mem::take(&mut party.held) {
                self.cues.resume(now);
                self.remote_dirty = true;
            }
            return;
        }
        let since = *party.quiet_since.get_or_insert(now);
        let long = now - since >= QUIET_SECONDS;
        if long && !party.left_alone && !paused && !self.cues.is_fading() {
            party.held = self.cues.pause(now);
            self.remote_dirty = true;
        }
    }

    /// The songs of the party were read: they play from now, and are listened to meanwhile.
    pub(super) fn party_songs(&mut self, tracks: Vec<Track>, failed: &[String]) {
        if tracks.is_empty() {
            if self.project.soundtrack.is_empty() {
                // Nothing of theirs to play: the room still dances to whatever does.
                self.project.outside_music = true;
                if let Some(party) = &mut self.waiting.party {
                    party.songs = false;
                }
            }
            let why = failed.first().cloned().unwrap_or_default();
            self.problem(format!(
                "None of those files is a song lumap can play. {why}"
            ));
            return;
        }
        if let Some(why) = failed.first() {
            self.problem(why.clone());
        }
        if let Some(party) = &mut self.waiting.party {
            party.songs = true;
        }
        self.project.outside_music = false;
        let music = &mut self.project.soundtrack;
        let first = music.is_empty();
        music.crossfade = if first { CROSSFADE } else { music.crossfade };
        music.length = None;
        music.tracks.extend(tracks);
        // Songs added to a party that has some are somebody's change to its show.
        self.dirty |= !first;
        if first {
            let now = self.sources.time();
            self.jukebox.play(0.0, now);
        }
        let base = self.base_dir();
        let seconds = self.project.soundtrack.total_seconds();
        self.maker.listen(&self.project.soundtrack, &base, seconds);
        self.remote_dirty = true;
    }

    /// The songs were listened to: the show made to them fades in where the music is.
    pub(super) fn party_show(&mut self, new: NewShow) {
        let now = self.sources.time();
        let mut draft = self.project.clone();
        for beat in new.beats {
            draft.beatmap.set(beat);
        }
        let score = new.score.unwrap_or_else(|| Score::unheard(PARTY_SECONDS));
        if let Err(why) = build_party(
            &mut draft,
            &score,
            &self.soft_surfaces(),
            &self.surface_parts(),
        ) {
            self.problem(why);
            return;
        }
        if !draft.soundtrack.is_empty() {
            draft.beatmap.made_from = Some(draft.beatmap.fingerprint(&draft.soundtrack));
        }
        let leaving = keep_what_is_lit(&self.project, &mut draft);
        let paused = self.show_paused();
        let prev = std::mem::replace(&mut self.project, draft);
        // A step back would undo into a show that is gone.
        self.history = History::default();
        self.reconcile_after_project_change(&prev);
        if let Some(at) = self.jukebox.position(now) {
            self.fade_in_at(at, now, &leaving);
        } else {
            self.cue_go(0, now);
        }
        if paused {
            self.cues.pause(now);
        }
        if let Some(why) = new.failed.first() {
            self.problem(why.clone());
        }
        if !self.project.soundtrack.is_empty() {
            self.status = "The show made to your songs is on.".into();
        }
        self.remote_dirty = true;
    }

    /// Fades from what is lit to the look the list has `at` seconds in, and lets the list run
    /// on from there. The layers of `leaving` go dark with it.
    fn fade_in_at(&mut self, at: f64, now: f64, leaving: &[String]) {
        let times = start_times(&self.project.cues);
        let Some(last) = times.iter().rposition(|t| *t <= at) else {
            self.cue_go(0, now);
            return;
        };
        let part = lumap_core::cues::part_of(&self.project.cues, last).unwrap_or(last);
        let Some(mut look) = self.project.cues.get(part).cloned() else {
            return;
        };
        look.fade_seconds = FADE_IN;
        for id in leaving {
            look.values
                .insert(format!("/surface/{id}/opacity"), ParamValue::Number(0.0));
        }
        self.cues.stop();
        self.cues.go(&self.project, &look, last, now);
        // The fade begins now; what follows on does so when it is due in the music.
        self.cues.since = Some(now - (at - times[last]));
        self.selected_cue = Some(last);
        self.invalidate_frame_scenes();
    }
}

/// Carries what is lit in `old` over to `new`, so the change can be a fade: a layer that shows the
/// same in both keeps its level, and any other comes along under a name of its own, to go dark
/// while the new look comes up. Returns the ids of those, which the next made show clears away.
fn keep_what_is_lit(old: &Project, new: &mut Project) -> Vec<String> {
    for surface in &mut new.surfaces {
        surface.opacity = 0.0;
    }
    let mut leaving = Vec::new();
    for lit in old.surfaces.iter().filter(|s| s.opacity > 0.0) {
        let Some(source) = old.source(&lit.source) else {
            continue;
        };
        let shows_the_same = new.source(&lit.source) == Some(source);
        if let Some(same) = new.surface_mut(&lit.id) {
            if shows_the_same && same.source == lit.source {
                same.opacity = lit.opacity;
                continue;
            }
        }
        let mut going = lit.clone();
        let n = leaving.len() + 1;
        going.id = format!("{PREFIX}before-{n}");
        if !shows_the_same {
            let mut content = source.clone();
            content.id = format!("{PREFIX}before-{n}-content");
            going.source.clone_from(&content.id);
            new.sources.push(content);
        }
        leaving.push(going.id.clone());
        new.surfaces.push(going);
    }
    leaving
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "party_tests.rs"]
mod tests;
