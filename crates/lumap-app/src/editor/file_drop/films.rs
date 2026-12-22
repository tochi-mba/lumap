//! Films on their way to the wall: each is looked at first, on a thread, so lumap says what is
//! lost (its sound, a part of its size, its end) as it goes up, and one it cannot read never takes the
//! place of a picture that works.

use super::super::panels::file_sheet::{self, FilmPress};
use super::super::LumapApp;
use lumap_core::project::{Project, SourceKind};
use lumap_session::state::dropped::{Handed, Place};
use lumap_session::state::source_kind_for;
use lumap_sources::video::check::{look_at, Checked};
use lumap_sources::video::Tools;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// How long files wait for their films to be looked at. After that they go up unasked, as a
/// film on a drive that sleeps would otherwise never arrive.
const LONGEST: Duration = Duration::from_secs(8);
/// Looking that takes longer than this is said.
const SLOW: Duration = Duration::from_secs(1);
/// Why a film is left out, in words that follow its name.
const UNREADABLE: &str = "is a kind of film lumap cannot play, or it is damaged or not all \
                          there yet. If it has finished copying, save it as MP4 (H.264) in \
                          another program and drop that.";

/// Files that wait until the films among them were looked at.
pub(super) struct Looking {
    media: Vec<PathBuf>,
    place: Place,
    /// lumap saw where they were let go.
    seen: bool,
    /// The show they were let go on.
    session: u64,
    since: Instant,
    said: bool,
    found: HashMap<PathBuf, Checked>,
    answers: Receiver<(PathBuf, Checked)>,
}

/// A film that loses something on the wall.
pub(super) struct Losing {
    file: PathBuf,
    /// Its path as the show keeps it.
    stored: String,
    says: String,
    sound: bool,
}

impl Losing {
    fn is_in(&self, project: &Project) -> bool {
        project
            .sources
            .iter()
            .any(|s| matches!(&s.kind, SourceKind::Video { path, .. } if *path == self.stored))
    }

    /// Its sound could still join the music.
    fn offers_sound(&self, project: &Project) -> bool {
        let tracks = &project.soundtrack.tracks;
        self.sound && !tracks.iter().any(|t| t.path == self.stored)
    }
}

fn is_film(path: &Path) -> bool {
    matches!(source_kind_for(path), Some(SourceKind::Video { .. }))
}

/// What the film called `name` loses, in a sentence or two; `None` when nothing.
fn loses(name: &str, checked: Checked) -> Option<String> {
    let sound = matches!(checked, Checked::Plays { sound: true, .. });
    let smaller = checked.smaller().map(|((w, h), own)| {
        let shown = if w.min(h) == 1080 {
            "1080p".to_string()
        } else {
            format!("{w} by {h}")
        };
        format!(
            "is shown at {shown}, smaller than its own {} by {}",
            own.0, own.1
        )
    });
    let changed = match (sound, smaller) {
        (true, Some(smaller)) => Some(format!("\"{name}\" plays without its sound and {smaller}.")),
        (true, None) => Some(format!("\"{name}\" plays without its sound.")),
        (false, Some(smaller)) => Some(format!("\"{name}\" {smaller}.")),
        (false, None) => None,
    };
    let cut = matches!(checked, Checked::Plays { cut_off: true, .. }).then(|| {
        format!("The file of \"{name}\" looks cut off, so the film ends too soon. Copy it again.")
    });
    let all: Vec<String> = cut.into_iter().chain(changed).collect();
    (!all.is_empty()).then(|| all.join(" "))
}

impl LumapApp {
    /// Puts `media` at `place` once the films among them were looked at; at once when there are
    /// none.
    pub(super) fn look_at_films(&mut self, media: Vec<PathBuf>, place: Place, seen: bool) {
        let films: Vec<PathBuf> = media.iter().filter(|p| is_film(p)).cloned().collect();
        let (tx, answers) = channel();
        let looking = !films.is_empty()
            && std::thread::Builder::new()
                .name("lumap-film-check".into())
                .spawn(move || {
                    let tools = Tools::from_env();
                    for film in films {
                        let found = look_at(&tools, &film);
                        if tx.send((film, found)).is_err() {
                            break;
                        }
                    }
                })
                .is_ok();
        if !looking {
            self.put_where(media, place, seen);
            return;
        }
        self.files.looking.push(Looking {
            media,
            place,
            seen,
            session: self.editor.session_id,
            since: Instant::now(),
            said: false,
            found: HashMap::new(),
            answers,
        });
    }

    /// Puts up the files whose films were looked at, leaving out those lumap cannot read.
    pub(super) fn settle_films(&mut self, now: Instant) {
        if self.editor.show_mode && !self.files.looking.is_empty() {
            self.files.looking.clear();
            // Says that the show is live.
            self.editor.may_take_files();
        }
        let Some(first) = self.files.looking.first_mut() else {
            return;
        };
        let done = loop {
            match first.answers.try_recv() {
                Ok((film, found)) => {
                    first.found.insert(film, found);
                }
                Err(TryRecvError::Empty) => break false,
                Err(TryRecvError::Disconnected) => break true,
            }
        };
        let waited = now.duration_since(first.since);
        if !done && waited < LONGEST {
            if waited > SLOW && !first.said {
                first.said = true;
                self.editor.status = format!("Looking at {}...", super::what(&first.media));
            }
            return;
        }
        let Looking {
            mut media,
            place,
            seen,
            session,
            found,
            ..
        } = self.files.looking.remove(0);
        if session != self.editor.session_id {
            self.editor.status = "The show changed. Add the film again.".into();
            return;
        }
        let mut refused = Vec::new();
        let mut losing = Vec::new();
        media.retain(|file| {
            let Some(&checked) = found.get(file) else {
                return true;
            };
            let name = super::what(std::slice::from_ref(file));
            if checked == Checked::Unreadable {
                refused.push((name, UNREADABLE.to_string()));
                return false;
            }
            if let Some(says) = loses(&name, checked) {
                losing.push(Losing {
                    file: file.clone(),
                    stored: self.editor.relative_path(file),
                    says,
                    sound: matches!(checked, Checked::Plays { sound: true, .. }),
                });
            }
            true
        });
        let left_out = Handed {
            refused,
            ..Handed::default()
        }
        .left_out();
        if let Some(why) = left_out {
            self.editor.problem(why);
        }
        if media.is_empty() {
            return;
        }
        self.put_where(media, place, seen);
        if let Some(ask) = &mut self.files.ask {
            ask.films.extend(losing.iter().map(|f| f.says.clone()));
        }
        let again = |old: &Losing| losing.iter().any(|new| new.stored == old.stored);
        self.files.losing.retain(|old| !again(old));
        self.files.losing.extend(losing);
    }

    /// The card that says what the films that just went up lose, until it is put away.
    pub(super) fn film_card(&mut self, ctx: &egui::Context) {
        if self.files.losing.is_empty() || self.files.ask.is_some() {
            // While lumap asks about several files, the question says it.
            return;
        }
        if self.editor.show_mode {
            self.files.losing.clear();
            return;
        }
        if self.panels.home || self.panels.first_light.is_some() {
            return;
        }
        let project = &self.editor.project;
        // Undone, taken out, or another show.
        self.files.losing.retain(|f| f.is_in(project));
        if self.files.losing.is_empty() {
            return;
        }
        let says: Vec<&str> = self.files.losing.iter().map(|f| f.says.as_str()).collect();
        let songs: Vec<PathBuf> = (self.files.losing.iter())
            .filter(|f| f.offers_sound(project))
            .map(|f| f.file.clone())
            .collect();
        let over_toasts = !self.panels.toasts.is_empty() || self.panels.error.is_some();
        match file_sheet::film_card(ctx, &says, !songs.is_empty(), over_toasts) {
            None => {}
            Some(FilmPress::AddSound) => {
                self.editor.add_songs(&songs);
                self.files.losing.clear();
            }
            Some(FilmPress::Close) => self.files.losing.clear(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_film_loses_is_one_sentence() {
        let plays = |sound, own, shown| Checked::Plays {
            sound,
            own,
            shown,
            cut_off: false,
        };
        let hd = (1920, 1080);
        assert_eq!(loses("a.mp4", plays(false, hd, hd)), None);
        assert_eq!(
            loses("a.mp4", plays(true, hd, hd)).as_deref(),
            Some("\"a.mp4\" plays without its sound.")
        );
        assert_eq!(
            loses("a.mp4", plays(false, (2160, 3840), (1080, 1920))).as_deref(),
            Some("\"a.mp4\" is shown at 1080p, smaller than its own 2160 by 3840.")
        );
        assert_eq!(
            loses("a.mp4", plays(true, (4096, 1716), (1920, 804))).as_deref(),
            Some(
                "\"a.mp4\" plays without its sound and is shown at 1920 by 804, smaller than \
                 its own 4096 by 1716."
            )
        );
        assert_eq!(loses("a.mp4", Checked::Unknown), None);
        let cut = |sound| Checked::Plays {
            sound,
            own: hd,
            shown: hd,
            cut_off: true,
        };
        let says = "The file of \"a.mp4\" looks cut off, so the film ends too soon. Copy it again.";
        assert_eq!(loses("a.mp4", cut(false)).as_deref(), Some(says));
        assert_eq!(
            loses("a.mp4", cut(true)),
            Some(format!("{says} \"a.mp4\" plays without its sound."))
        );
    }
}
