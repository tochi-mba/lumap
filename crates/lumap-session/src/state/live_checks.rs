//! The lines of the check before going live that are about the night itself rather than the
//! show's making: a blackout left on, the master pulled down, media that is no longer on the
//! disk, sound that has no player, controllers that are not listening, a computer that is
//! saving power, and cameras that send no picture.

use super::readiness::names;
use super::{Check, Editor, Fix};
use lumap_core::words::count;
use lumap_sources::camera_hub::{CameraStatus, Health, Reason};

/// Live status of one screen source mapped onto a wall surface, for Go-live preflight checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenLiveStatus {
    /// Screen source id.
    pub source_id: String,
    /// Human-readable screen / window name (e.g. `"Film"`).
    pub name: String,
    /// Surface display name (e.g. `"Wall"`).
    pub surface: String,
    /// True when currently covered by `CoverScreensState`.
    pub covered: bool,
}

/// Go-live check row for a screen on a wall, carrying an optional `"Cover"` action beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenLiveCheck {
    /// Screen source id.
    pub source_id: String,
    /// Current cover state.
    pub covered: bool,
    /// Underlying readiness check (`Check::ok` when covered, `Check::fix` when uncovered).
    pub check: Check,
    /// Button label beside the line when uncovered (`Some("Cover")`).
    pub action_label: Option<&'static str>,
}

/// Formats one screen's Go-live privacy line (`"Film on Wall: uncovered, guests will see it"`).
#[must_use]
pub fn screen_live_line(name: &str, surface: &str, covered: bool) -> String {
    if covered {
        format!("{name} on {surface}: covered")
    } else {
        format!("{name} on {surface}: uncovered, guests will see it")
    }
}

/// The MIDI line: a port that would not open, controls mapped with no port open, a controller
/// that has been unplugged since, or ready. `None` when MIDI is not used at all. `ports` are
/// the MIDI inputs the computer has now, when they are known.
pub fn midi_check(
    open: Option<&str>,
    error: Option<&str>,
    mapped: usize,
    ports: Option<&[String]>,
) -> Option<Check> {
    if let Some(error) = error {
        return Some(Check::fix(
            format!("The MIDI port did not open: {error}"),
            Fix::Control,
        ));
    }
    let controls = count(mapped, "control");
    match open {
        None if mapped == 0 => None,
        None => Some(Check::fix(
            format!("{controls} mapped, but no MIDI port is open"),
            Fix::Control,
        )),
        Some(name) if ports.is_some_and(|all| !all.iter().any(|p| p == name)) => Some(Check::fix(
            format!("The MIDI controller {name} is no longer connected"),
            Fix::Control,
        )),
        Some(name) => Some(Check::ok(format!("MIDI ready: {name}, {controls} mapped"))),
    }
}

impl Editor {
    /// Blackout and master: a wall that would stay dark when the show goes live.
    pub fn preflight_levels(&self) -> Vec<Check> {
        let mut out = Vec::new();
        if self.project.blackout {
            out.push(Check::fix(
                "Blackout is on: the wall stays dark until it is lifted",
                Fix::BlackoutOff,
            ));
        }
        if self.project.master <= 0.001 {
            out.push(Check::fix(
                "The master is at 0: nothing will be seen",
                Fix::MasterFull,
            ));
        }
        if out.is_empty() {
            out.push(Check::ok(format!(
                "Blackout is off and the master is at {:.0} %",
                self.project.master * 100.0
            )));
        }
        out
    }

    /// Pictures, films and sequences that a surface shows and that are no longer on the disk, or
    /// are there and cannot be shown. `None` when no surface shows a file.
    pub fn preflight_files(&self) -> Option<Check> {
        let base = self.base_dir();
        let shown: Vec<(&str, &str)> = self
            .project
            .sources
            .iter()
            .filter(|s| self.project.surfaces.iter().any(|f| f.source == s.id))
            .filter_map(|s| s.kind.path().map(|path| (s.id.as_str(), path)))
            .collect();
        if shown.is_empty() {
            return None;
        }
        let missing: Vec<String> = shown
            .iter()
            .filter(|(_, path)| !lumap_sources::resolve(path, &base).exists())
            .map(|(id, path)| format!("{path} ({id})"))
            .collect();
        let broken: Vec<(String, String)> = shown
            .iter()
            .filter(|(_, path)| lumap_sources::resolve(path, &base).exists())
            .filter_map(|(id, path)| {
                let why = self.trouble_with(id)?.why;
                Some((format!("{path} ({id})"), why))
            })
            .collect();
        Some(if missing.is_empty() && broken.is_empty() {
            let are = if shown.len() == 1 { "is" } else { "are" };
            Check::ok(format!(
                "{} {are} on the disk",
                count(shown.len(), "media file")
            ))
        } else {
            let mut said = Vec::new();
            if !missing.is_empty() {
                said.push(format!("Missing on the disk: {}", names(&missing)));
            }
            match broken.as_slice() {
                [] => {}
                [(one, why)] => said.push(format!("Cannot be shown: {one}: {why}")),
                many => {
                    let many: Vec<String> = many.iter().map(|(one, _)| one.clone()).collect();
                    said.push(format!("Cannot be shown: {}", names(&many)));
                }
            }
            Check::fix(said.join(". "), Fix::Content)
        })
    }

    /// The room's own sounds, when the ambient scene has any and they are switched on: a sound
    /// whose file is gone, a player that is not there, or ready.
    pub fn preflight_ambient_sound(&self) -> Option<Check> {
        let ambient = &self.project.ambient;
        if !ambient.sound {
            return None;
        }
        let base = self.base_dir();
        let sounds: Vec<(&str, &std::path::Path)> = ambient
            .pieces
            .iter()
            .filter_map(|p| p.sound.as_ref().map(|s| (p.id.as_str(), s.path.as_path())))
            .collect();
        if sounds.is_empty() {
            return None;
        }
        let missing: Vec<String> = sounds
            .iter()
            .filter(|(_, path)| {
                // A built-in soundscape is made in code: it has no file to lose.
                let built_in = lumap_sources::soundscape::Soundscape::of(path).is_some();
                let path = path.to_string_lossy();
                !built_in && !lumap_sources::resolve(&path, &base).is_file()
            })
            .map(|(id, _)| (*id).to_string())
            .collect();
        Some(if !missing.is_empty() {
            Check::fix(
                format!("An ambient sound has lost its file: {}", names(&missing)),
                Fix::Ambient,
            )
        } else if !self.ambient_sound.can_play() {
            Check::fix(
                "The ambient sound needs ffplay beside ffmpeg, and lumap cannot find it",
                Fix::Settings,
            )
        } else {
            Check::ok(format!(
                "Ambient sound ready: {}",
                count(sounds.len(), "sound")
            ))
        })
    }

    /// OSC: a port that would not open, or listening. `None` when OSC is switched off.
    pub fn preflight_osc(&self) -> Option<Check> {
        if let Some(error) = &self.osc_error {
            return Some(Check::fix(
                format!("OSC is not listening: {error}"),
                Fix::Control,
            ));
        }
        self.osc.as_ref().map(|server| {
            Check::ok(format!(
                "OSC listening on port {}",
                server.local_addr().port()
            ))
        })
    }

    /// MIDI: a port that would not open, controls mapped with no port open, a controller that
    /// has been unplugged since, or ready. `ports` are the MIDI inputs the computer has now,
    /// when known.
    pub fn preflight_midi(&self, ports: Option<&[String]>) -> Option<Check> {
        midi_check(
            self.midi
                .as_ref()
                .map(lumap_control::midi::MidiListener::name),
            self.midi_error.as_deref(),
            self.project.midi.mappings.len(),
            ports,
        )
    }

    /// Power saving: `None` unless Eco is on or the laptop's battery is low.
    pub fn preflight_power(&self) -> Option<Check> {
        let power = &self.power;
        if power.laptop_low {
            let left = power
                .laptop_percent
                .map_or_else(String::new, |p| format!(" at {p} %"));
            return Some(Check::fix(
                format!("The laptop is on battery{left}: plug it in before the show"),
                Fix::Settings,
            ));
        }
        power.eco_active.then(|| {
            Check::fix(
                format!(
                    "Eco is on ({}): the ambient picture is dimmed and previews are slowed",
                    power.reason
                ),
                Fix::Settings,
            )
        })
    }

    /// Hand signs line for shows that use hand signs or hand-gesture rules.
    pub fn preflight_hands(&self) -> Option<Check> {
        let uses_hands = self
            .project
            .camera
            .map
            .mappings
            .iter()
            .any(|m| matches!(m.key, lumap_core::cammap::CamKey::Gesture { .. }))
            || self.project.rules.iter().any(|r| {
                r.enabled
                    && matches!(
                        r.trigger,
                        lumap_core::rules::RuleTrigger::HandGesture { .. }
                    )
            })
            || self.project.sources.iter().any(|s| {
                matches!(
                    s.kind,
                    lumap_core::project::SourceKind::Paint {
                        input: lumap_core::project::PaintInput::Hand,
                        ..
                    }
                )
            });
        if !uses_hands {
            return None;
        }
        Some(if self.hands_enabled() {
            Check::ok("Hand signs are on (press H in a live show to pause them)")
        } else {
            Check::ok("Hand signs are off (zones and Blackout still work)")
        })
    }

    /// The cameras of the show: every one that is in trouble is named, with what is wrong.
    /// `status` says what the camera the hub opens by a key is doing. A camera nothing asks for
    /// is idle, not broken.
    pub fn preflight_cameras(&self, status: impl Fn(&str) -> CameraStatus) -> Option<Check> {
        let slots = self.project.camera.all_slots();
        if slots.is_empty() {
            return None;
        }
        let bad: Vec<String> = slots
            .iter()
            .filter_map(|slot| {
                let reason = Health::of(&status(&slot.hub_key())).reason;
                let what = match reason {
                    Reason::NeedsRestart => "take its battery out and put it back",
                    _ => reason.pill(),
                };
                reason
                    .is_trouble()
                    .then(|| format!("{} ({what})", slot.name))
            })
            .collect();
        Some(if bad.is_empty() {
            Check::ok(format!("{} set up", count(slots.len(), "camera")))
        } else {
            Check::fix(format!("Camera trouble: {}", names(&bad)), Fix::Setup)
        })
    }

    /// Go-live lines for every screen on the wall: names uncovered screens with a `Cover` action.
    #[must_use]
    pub fn preflight_screens(&self, screens: &[ScreenLiveStatus]) -> Vec<ScreenLiveCheck> {
        screens
            .iter()
            .map(|s| {
                let text = screen_live_line(&s.name, &s.surface, s.covered);
                if s.covered {
                    ScreenLiveCheck {
                        source_id: s.source_id.clone(),
                        covered: true,
                        check: Check::ok(text),
                        action_label: None,
                    }
                } else {
                    ScreenLiveCheck {
                        source_id: s.source_id.clone(),
                        covered: false,
                        check: Check::fix(text, Fix::Content),
                        action_label: Some("Cover"),
                    }
                }
            })
            .collect()
    }

    /// Every line of this file's checks, in the order the sheet shows them.
    pub fn preflight_live(
        &self,
        midi_ports: Option<&[String]>,
        camera: impl Fn(&str) -> CameraStatus,
    ) -> Vec<Check> {
        let mut out = self.preflight_levels();
        out.extend(self.preflight_files_cached());
        out.extend(self.preflight_ambient_sound_cached());
        out.extend(self.preflight_osc());
        out.extend(self.preflight_midi(midi_ports));
        out.extend(self.preflight_power());
        out.extend(self.preflight_hands());
        out.extend(self.preflight_cameras(camera));
        out
    }

    /// [`Self::preflight_files`], cached for two seconds per show, file list and which of them
    /// cannot be shown, so the Go live sheet does not stat every picture and video sixty times a
    /// second.
    fn preflight_files_cached(&self) -> Option<Check> {
        type FilesKey = (std::path::PathBuf, Vec<(String, String)>, Vec<String>);
        type FilesEntry = (std::time::Instant, FilesKey, Option<Check>);
        const DISK_CHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(2);
        static FILES_CHECK: std::sync::Mutex<Vec<(u64, FilesEntry)>> =
            std::sync::Mutex::new(Vec::new());

        let shown: Vec<(String, String)> = self
            .project
            .sources
            .iter()
            .filter(|s| self.project.surfaces.iter().any(|f| f.source == s.id))
            .filter_map(|s| s.kind.path().map(|path| (s.id.clone(), path.to_string())))
            .collect();
        if shown.is_empty() {
            return None;
        }
        let broken = shown
            .iter()
            .filter(|(id, _)| self.trouble_with(id).is_some())
            .map(|(id, _)| id.clone())
            .collect();
        let key = (self.base_dir(), shown, broken);
        let now = std::time::Instant::now();
        {
            let cache = FILES_CHECK
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some((_, (at, cached_key, check))) =
                cache.iter().find(|(sid, _)| *sid == self.session_id)
            {
                if *cached_key == key && now.saturating_duration_since(*at) < DISK_CHECK_EVERY {
                    return check.clone();
                }
            }
        }
        let check = self.preflight_files();
        let mut cache = FILES_CHECK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((_, entry)) = cache.iter_mut().find(|(sid, _)| *sid == self.session_id) {
            *entry = (now, key, check.clone());
        } else {
            if cache.len() >= 64 {
                cache.remove(0);
            }
            cache.push((self.session_id, (now, key, check.clone())));
        }
        check
    }

    /// [`Self::preflight_ambient_sound`], cached for two seconds per show/sound-list so the Go
    /// live sheet does not stat every sound file sixty times a second.
    fn preflight_ambient_sound_cached(&self) -> Option<Check> {
        type SoundKey = (std::path::PathBuf, Vec<(String, std::path::PathBuf)>, bool);
        type SoundEntry = (std::time::Instant, SoundKey, Option<Check>);
        const DISK_CHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(2);
        static SOUND_CHECK: std::sync::Mutex<Vec<(u64, SoundEntry)>> =
            std::sync::Mutex::new(Vec::new());

        let ambient = &self.project.ambient;
        if !ambient.sound {
            return None;
        }
        let sounds: Vec<(String, std::path::PathBuf)> = ambient
            .pieces
            .iter()
            .filter_map(|p| p.sound.as_ref().map(|s| (p.id.clone(), s.path.clone())))
            .collect();
        if sounds.is_empty() {
            return None;
        }
        let key = (self.base_dir(), sounds, self.ambient_sound.can_play());
        let now = std::time::Instant::now();
        {
            let cache = SOUND_CHECK
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some((_, (at, cached_key, check))) =
                cache.iter().find(|(sid, _)| *sid == self.session_id)
            {
                if *cached_key == key && now.saturating_duration_since(*at) < DISK_CHECK_EVERY {
                    return check.clone();
                }
            }
        }
        let check = self.preflight_ambient_sound();
        let mut cache = SOUND_CHECK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((_, entry)) = cache.iter_mut().find(|(sid, _)| *sid == self.session_id) {
            *entry = (now, key, check.clone());
        } else {
            if cache.len() >= 64 {
                cache.remove(0);
            }
            cache.push((self.session_id, (now, key, check.clone())));
        }
        check
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::midimap::{MidiKey, MidiMode};
    use lumap_core::project::ambient_sound::PieceSound;
    use lumap_core::project::{
        demo_project, CameraKind, CameraRole, CameraSlot, Piece, Source, SourceKind,
    };
    use lumap_sources::camera_hub::{WENT_PAUSED, WENT_QUIET};
    use lumap_sources::live_input::camera::actioncam::ACTIONCAM_SPENT_ADVICE;

    fn editor() -> Editor {
        Editor::new(demo_project(), None)
    }

    #[test]
    fn a_dark_wall_is_caught_before_the_show() {
        let mut e = editor();
        let ok = e.preflight_levels();
        assert_eq!(ok.len(), 1);
        assert!(ok[0].ok);
        assert_eq!(ok[0].text, "Blackout is off and the master is at 100 %");

        e.project.blackout = true;
        let checks = e.preflight_levels();
        assert_eq!(checks.len(), 1);
        assert!(!checks[0].ok);
        assert_eq!(checks[0].fix, Some(Fix::BlackoutOff));
        assert_eq!(Fix::BlackoutOff.label(), "Lift the blackout");

        e.project.master = 0.0;
        let checks = e.preflight_levels();
        assert_eq!(checks.len(), 2, "both are said");
        assert_eq!(checks[1].text, "The master is at 0: nothing will be seen");
        assert_eq!(checks[1].fix, Some(Fix::MasterFull));
        assert_eq!(Fix::MasterFull.label(), "Master to full");

        // A master that is low but not out is a choice, and is said as it is.
        e.project.blackout = false;
        e.project.master = 0.4;
        assert_eq!(
            e.preflight_levels()[0].text,
            "Blackout is off and the master is at 40 %"
        );
    }

    #[test]
    fn media_that_left_the_disk_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let mut e = editor();
        assert_eq!(e.preflight_files(), None, "the demo shows no files");
        e.path = Some(dir.path().join("show.lumap.toml"));
        std::fs::write(dir.path().join("here.png"), b"png").unwrap();
        e.project.sources.push(Source {
            id: "here".into(),
            kind: SourceKind::Image {
                path: "here.png".into(),
            },
        });
        e.project.sources.push(Source {
            id: "gone".into(),
            kind: SourceKind::Image {
                path: "gone.png".into(),
            },
        });
        // A file no surface shows is nobody's problem.
        assert_eq!(e.preflight_files(), None);
        e.project.surfaces[0].source = "here".into();
        let check = e.preflight_files().unwrap();
        assert!(check.ok);
        assert_eq!(check.text, "1 media file is on the disk");
        e.project.surfaces[1].source = "gone".into();
        let check = e.preflight_files().unwrap();
        assert!(!check.ok);
        assert_eq!(check.text, "Missing on the disk: gone.png (gone)");
        assert_eq!(check.fix, Some(Fix::Content));
        std::fs::write(dir.path().join("gone.png"), b"png").unwrap();
        assert_eq!(
            e.preflight_files().unwrap().text,
            "2 media files are on the disk"
        );
    }

    #[test]
    fn ambient_sound_needs_its_files_and_a_player() {
        let dir = tempfile::tempdir().unwrap();
        let mut e = editor();
        e.path = Some(dir.path().join("show.lumap.toml"));
        assert_eq!(e.preflight_ambient_sound(), None, "no piece makes a sound");
        let surface = e.project.surfaces[0].id.clone();
        let source = e.project.sources[0].id.clone();
        let mut piece = Piece::new("bird", &surface, &source);
        piece.sound = Some(PieceSound::new("chirp.wav"));
        e.project.ambient.put(piece);
        e.project.ambient.sound = true;
        let check = e.preflight_ambient_sound().unwrap();
        assert_eq!(check.text, "An ambient sound has lost its file: bird");
        assert_eq!(check.fix, Some(Fix::Ambient));
        assert_eq!(Fix::Ambient.label(), "Open Ambient");

        std::fs::write(dir.path().join("chirp.wav"), b"riff").unwrap();
        let fake = lumap_sources::audio::player::FakeOut::new(0.0);
        e.ambient_sound = lumap_sources::ambient_sound::AmbientSound::new(
            std::sync::Arc::new(fake),
            std::sync::Arc::new(|_| Ok(())),
            dir.path().to_path_buf(),
        );
        let check = e.preflight_ambient_sound().unwrap();
        assert!(check.ok, "{check:?}");
        assert_eq!(check.text, "Ambient sound ready: 1 sound");

        // No player: Settings is where ffmpeg and ffplay are set.
        e.ambient_sound = lumap_sources::ambient_sound::AmbientSound::new(
            std::sync::Arc::new(lumap_sources::audio::player::FakeOut::broken("no ffplay")),
            std::sync::Arc::new(|_| Ok(())),
            dir.path().to_path_buf(),
        );
        let check = e.preflight_ambient_sound().unwrap();
        assert_eq!(check.fix, Some(Fix::Settings));
        assert!(check.text.contains("ffplay"));

        // Switched off: the room is meant to be silent.
        e.project.ambient.sound = false;
        assert_eq!(e.preflight_ambient_sound(), None);
    }

    #[test]
    fn osc_that_would_not_listen_is_said() {
        let mut e = editor();
        assert_eq!(e.preflight_osc(), None, "off is a choice");
        let port = e.start_ephemeral_osc();
        let check = e.preflight_osc().unwrap();
        assert!(check.ok);
        assert_eq!(check.text, format!("OSC listening on port {port}"));

        // A second server on the port the first one holds cannot listen: it is remembered.
        let mut other = editor();
        let err = other.set_osc_port_with_bind(port, false).unwrap_err();
        assert_eq!(other.osc_error.as_deref(), Some(err.as_str()));
        let check = other.preflight_osc().unwrap();
        assert!(!check.ok);
        assert!(
            check.text.starts_with("OSC is not listening: "),
            "{check:?}"
        );
        assert_eq!(check.fix, Some(Fix::Control));
        assert_eq!(Fix::Control.label(), "Open Control");
        // Switching it off forgets the trouble.
        other.set_osc_port_with_bind(0, false).unwrap();
        assert_eq!(other.osc_error, None);
        assert_eq!(other.preflight_osc(), None);
    }

    #[test]
    fn midi_that_is_mapped_but_not_there_is_said() {
        let ports = vec!["Pad".to_string(), "Keys".to_string()];
        assert_eq!(midi_check(None, None, 0, Some(&ports)), None);
        let check = midi_check(None, None, 2, None).unwrap();
        assert_eq!(check.text, "2 controls mapped, but no MIDI port is open");
        assert_eq!(check.fix, Some(Fix::Control));
        let check = midi_check(None, Some("no such port"), 0, None).unwrap();
        assert_eq!(check.text, "The MIDI port did not open: no such port");
        let check = midi_check(Some("Pad"), None, 1, Some(&ports)).unwrap();
        assert!(check.ok);
        assert_eq!(check.text, "MIDI ready: Pad, 1 control mapped");
        // Unplugged since it was opened.
        let check = midi_check(Some("Fader box"), None, 1, Some(&ports)).unwrap();
        assert!(!check.ok);
        assert_eq!(
            check.text,
            "The MIDI controller Fader box is no longer connected"
        );
        // The ports are not known: an open port is taken at its word.
        assert!(midi_check(Some("Fader box"), None, 1, None).unwrap().ok);

        // Through the editor: a mapping with no port, and a port that would not open.
        let mut e = editor();
        assert_eq!(e.preflight_midi(None), None);
        e.project.midi.learn(
            MidiKey::Cc {
                channel: 0,
                controller: 7,
            },
            "/show/master",
            MidiMode::Fader,
        );
        assert_eq!(
            e.preflight_midi(None).unwrap().text,
            "1 control mapped, but no MIDI port is open"
        );
        assert!(e
            .set_midi_port(Some("a port lumap's tests never have"))
            .is_err());
        assert!(e.midi_error.is_some());
        assert!(e
            .preflight_midi(None)
            .unwrap()
            .text
            .starts_with("The MIDI port did not open: "));
        e.set_midi_port(None).unwrap();
        assert_eq!(e.midi_error, None);
    }

    #[test]
    fn power_saving_is_said_only_when_it_is_on() {
        let mut e = editor();
        assert_eq!(e.preflight_power(), None);
        e.power.eco_active = true;
        e.power.reason = "Energy Saver";
        let check = e.preflight_power().unwrap();
        assert!(!check.ok);
        assert_eq!(
            check.text,
            "Eco is on (Energy Saver): the ambient picture is dimmed and previews are slowed"
        );
        assert_eq!(check.fix, Some(Fix::Settings));
        e.power.laptop_low = true;
        e.power.laptop_percent = Some(18);
        assert_eq!(
            e.preflight_power().unwrap().text,
            "The laptop is on battery at 18 %: plug it in before the show"
        );
        e.power.laptop_percent = None;
        assert_eq!(
            e.preflight_power().unwrap().text,
            "The laptop is on battery: plug it in before the show"
        );
    }

    fn slot(id: &str, role: CameraRole) -> CameraSlot {
        CameraSlot {
            id: id.into(),
            name: id.into(),
            kind: CameraKind::Device {
                device: format!("{id} device"),
            },
            role,
            view: lumap_core::camview::CameraView::default(),
            beam_dimming: false,
            looks_at: None,
            night_vision: lumap_core::project::NightVisionMode::default(),
        }
    }

    #[test]
    fn cameras_that_send_no_picture_are_named_when_the_show_has_several() {
        let mut e = editor();
        let off = |_: &str| CameraStatus::Off;
        assert_eq!(e.preflight_cameras(off), None, "no camera");
        e.project.camera.views = vec![slot("main", CameraRole::Main)];
        let one = e.preflight_cameras(off).unwrap();
        assert!(one.ok);
        assert_eq!(one.text, "1 camera set up");
        let locked = |_: &str| CameraStatus::Failed(WENT_PAUSED.into());
        let one = e.preflight_cameras(locked).unwrap();
        assert!(!one.ok);
        assert_eq!(one.text, "Camera trouble: main (paused)");
        e.project
            .camera
            .views
            .push(slot("side", CameraRole::SecondView));
        let check = e.preflight_cameras(off).unwrap();
        assert!(check.ok);
        assert_eq!(check.text, "2 cameras set up");
        let check = e
            .preflight_cameras(|device| match device {
                "side device" => CameraStatus::Failed(WENT_QUIET.into()),
                _ => CameraStatus::Frozen {
                    name: device.into(),
                    same_frames: 40,
                },
            })
            .unwrap();
        assert!(!check.ok);
        assert_eq!(
            check.text,
            "Camera trouble: main (frozen) and side (no new pictures)"
        );
        assert_eq!(check.fix, Some(Fix::Setup));
    }

    #[test]
    fn an_action_camera_is_checked_by_the_key_its_stream_runs_under() {
        let mut e = editor();
        let mut sofa = slot("sofa", CameraRole::SecondView);
        sofa.kind = CameraKind::ActionCam {
            address: "192.168.100.1".into(),
            adapter: Some("192.168.100.2".into()),
            exposure: None,
        };
        let key = sofa.hub_key();
        e.project.camera.views = vec![slot("main", CameraRole::Main), sofa];
        let only = |status: CameraStatus| {
            let key = key.clone();
            move |asked: &str| {
                if asked == key {
                    status.clone()
                } else {
                    CameraStatus::Off
                }
            }
        };
        let on = CameraStatus::On {
            name: key.clone(),
            size: (640, 360),
        };
        assert!(e.preflight_cameras(only(on)).unwrap().ok);
        let gone = e
            .preflight_cameras(only(CameraStatus::Failed("no such mode".into())))
            .unwrap();
        assert_eq!(gone.text, "Camera trouble: sofa (problem)");
        let ended = e
            .preflight_cameras(only(CameraStatus::NeedsRestart(
                ACTIONCAM_SPENT_ADVICE.into(),
            )))
            .unwrap();
        assert!(!ended.ok);
        assert_eq!(
            ended.text,
            "Camera trouble: sofa (take its battery out and put it back)"
        );
    }

    #[test]
    fn the_live_lines_come_in_order_and_only_when_they_apply() {
        let mut e = editor();
        let off = |_: &str| CameraStatus::Off;
        let checks = e.preflight_live(None, off);
        assert_eq!(checks.len(), 1, "{checks:?}");
        assert!(checks[0].ok);
        e.project.blackout = true;
        e.osc_error = Some("port 9000 is taken".into());
        e.power.eco_active = true;
        let texts: Vec<String> = e
            .preflight_live(None, off)
            .into_iter()
            .map(|c| c.text)
            .collect();
        assert_eq!(texts.len(), 3, "{texts:?}");
        assert!(texts[0].starts_with("Blackout is on"));
        assert!(texts[1].starts_with("OSC is not listening: port 9000 is taken"));
        assert!(texts[2].starts_with("Eco is on"));
    }

    #[test]
    fn preflight_live_caches_disk_checks_within_two_seconds() {
        let dir = tempfile::tempdir().unwrap();
        let mut e = editor();
        e.path = Some(dir.path().join("show.lumap.toml"));
        let img = dir.path().join("here.png");
        std::fs::write(&img, b"png").unwrap();
        e.project.sources.push(Source {
            id: "here".into(),
            kind: SourceKind::Image {
                path: "here.png".into(),
            },
        });
        e.project.surfaces[0].source = "here".into();

        let off = |_: &str| CameraStatus::Off;
        let first = e.preflight_live(None, off);
        assert!(first
            .iter()
            .any(|c| c.ok && c.text == "1 media file is on the disk"));

        // Removing the file does not re-stat disk within the 2 s cache window.
        std::fs::remove_file(&img).unwrap();
        let cached = e.preflight_live(None, off);
        assert!(cached
            .iter()
            .any(|c| c.ok && c.text == "1 media file is on the disk"));

        // Direct check sees it immediately.
        assert!(!e.preflight_files().unwrap().ok);
    }

    #[test]
    fn go_live_lists_every_screen_with_cover_button_when_uncovered() {
        let e = editor();
        let rows = e.preflight_screens(&[
            ScreenLiveStatus {
                source_id: "s1".into(),
                name: "Film".into(),
                surface: "Wall".into(),
                covered: false,
            },
            ScreenLiveStatus {
                source_id: "s2".into(),
                name: "Chat".into(),
                surface: "Side".into(),
                covered: true,
            },
        ]);
        assert_eq!(rows.len(), 2);
        assert!(!rows[0].check.ok);
        assert_eq!(
            rows[0].check.text,
            "Film on Wall: uncovered, guests will see it"
        );
        assert_eq!(rows[0].action_label, Some("Cover"));
        assert!(rows[1].check.ok);
        assert_eq!(rows[1].check.text, "Chat on Side: covered");
        assert_eq!(rows[1].action_label, None);
    }
}
