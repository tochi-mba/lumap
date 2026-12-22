//! Puts the saved speaker set-up to use when lumap starts, so sound comes from the right
//! speakers without anybody opening Settings.

use super::speakers_card::SpeakerProfiles;
use lumap_core::room_sound::{
    active_speaker_setup_version, set_active_speaker_setup, SpeakerSetup, SpeakerTopology,
};
use lumap_sources::live_input::os::{audio_output_formats, AudioOutputFormat};
use std::thread::JoinHandle;

/// Reads this computer's saved speakers and, once the sound outputs are known, plays through
/// them. Returns at once: asking the system for its outputs takes a moment, so that is done on
/// a thread, and sound is plain stereo until it answers.
#[expect(
    dead_code,
    reason = "waits for its one line in the start-up path: todo/surround-live-after-restart.md"
)]
pub fn use_saved_speakers() {
    use_saved_speakers_with(audio_output_formats);
}

/// [`use_saved_speakers`] with the reading of the outputs passed in. No thread is started when
/// nothing was ever saved.
fn use_saved_speakers_with(
    outputs: impl FnOnce() -> Vec<AudioOutputFormat> + Send + 'static,
) -> Option<JoinHandle<()>> {
    let profiles = SpeakerProfiles::load();
    if profiles.profiles.is_empty() {
        return None;
    }
    let at_start = active_speaker_setup_version();
    std::thread::Builder::new()
        .name("lumap-saved-speakers".into())
        .spawn(move || {
            let (_, setup, note) = profiles.resolve_outputs(&outputs());
            if let Some(note) = note {
                log::info!("speakers: {note}");
            }
            // Speakers set up by hand in the meantime are newer than what was saved.
            if active_speaker_setup_version() == at_start {
                profiles.play_through(&setup);
            }
        })
        .ok()
}

impl SpeakerProfiles {
    /// [`Self::resolve`] for the outputs the system lists, with the layout of the default one.
    #[must_use]
    pub fn resolve_outputs(
        &self,
        outputs: &[AudioOutputFormat],
    ) -> (SpeakerTopology, SpeakerSetup, Option<String>) {
        let detected = outputs
            .iter()
            .find(|o| o.is_default)
            .or_else(|| outputs.first())
            .map_or(SpeakerTopology::Stereo, AudioOutputFormat::topology);
        let names: Vec<String> = outputs.iter().map(|o| o.name.clone()).collect();
        let (setup, note) = self.resolve(&names, detected);
        (detected, setup, note)
    }

    /// Has all sound play through `setup`, which [`Self::resolve`] gave. Nothing changes on a
    /// computer where no speakers were ever saved.
    pub fn play_through(&self, setup: &SpeakerSetup) {
        if !self.profiles.is_empty() {
            set_active_speaker_setup(Some(setup.clone()));
        }
    }

    /// What to say when surround speakers were set up here and only one or two are found now.
    #[must_use]
    pub fn not_found_note(&self, detected: SpeakerTopology) -> Option<String> {
        let playing_in = match detected {
            SpeakerTopology::Mono => "mono",
            SpeakerTopology::Stereo => "stereo",
            _ => return None,
        };
        let speakers = self
            .profiles
            .iter()
            .filter(|p| p.calibrated && p.topology.pcm_channels() > 2)
            .map(|p| p.speakers.iter().filter(|s| !s.omitted).count())
            .max()?;
        Some(format!(
            "Your {speakers} speakers were not found. Playing in {playing_in}. Plug them in and \
             press Refresh outputs."
        ))
    }
}

/// The set-up in use and the saved file belong to the whole process: one test at a time.
#[cfg(test)]
pub(super) fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let guard = ONE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    set_active_speaker_setup(None);
    guard
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::speakers_card::{FakeSpeakerPlayer, SpeakersCardState};
    use super::*;
    use lumap_core::room_sound::active_speaker_setup;
    use std::sync::Arc;

    fn receiver(channels: u16) -> Vec<AudioOutputFormat> {
        vec![AudioOutputFormat {
            name: "AVR HDMI".into(),
            channels,
            channel_mask: 0,
            sample_rate: 48_000,
            is_default: true,
        }]
    }

    /// A calibrated 5.1 set on [`receiver`], with one speaker where no default puts it.
    fn calibrated() -> SpeakerSetup {
        let mut setup = SpeakerSetup::from_topology_and_devices(
            SpeakerTopology::Surround51,
            &["AVR HDMI".into()],
        );
        setup.speakers[4].angle_deg = -150.0;
        setup.calibrated = true;
        setup
    }

    fn saved(setup: SpeakerSetup) -> SpeakerProfiles {
        let mut profiles = SpeakerProfiles::default();
        profiles.upsert(setup);
        profiles
    }

    fn save_file(profiles: &SpeakerProfiles) {
        profiles.save_to(&SpeakerProfiles::path().unwrap()).unwrap();
    }

    #[test]
    fn saved_surround_is_in_use_after_a_start_with_no_settings_opened() {
        let _alone = alone();
        save_file(&saved(calibrated()));
        use_saved_speakers_with(|| receiver(6))
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(active_speaker_setup(), Some(calibrated()));
    }

    #[test]
    fn a_start_never_replaces_speakers_set_up_while_the_outputs_were_read() {
        let _alone = alone();
        save_file(&saved(calibrated()));
        let mut by_hand = calibrated();
        by_hand.flip_lr = true;
        let during = by_hand.clone();
        use_saved_speakers_with(move || {
            set_active_speaker_setup(Some(during));
            receiver(6)
        })
        .unwrap()
        .join()
        .unwrap();
        assert_eq!(active_speaker_setup(), Some(by_hand));
    }

    #[test]
    fn a_start_with_nothing_saved_reads_no_outputs_and_changes_nothing() {
        let _alone = alone();
        save_file(&SpeakerProfiles::default());
        assert!(use_saved_speakers_with(|| receiver(6)).is_none());
        assert_eq!(active_speaker_setup(), None);
    }

    #[test]
    fn missing_surround_plays_in_stereo_and_the_card_says_so() {
        let _alone = alone();
        let mut st = SpeakersCardState::with_player(
            Arc::new(FakeSpeakerPlayer::default()),
            saved(calibrated()),
        );
        st.apply_detected_outputs(receiver(2));
        assert!(active_speaker_setup().unwrap().is_plain_stereo());
        assert_eq!(
            st.status_line.as_deref(),
            Some(
                "Your 6 speakers were not found. Playing in stereo. Plug them in and press \
                 Refresh outputs."
            )
        );

        st.apply_detected_outputs(receiver(6));
        assert_eq!(active_speaker_setup(), Some(calibrated()));
        assert_eq!(st.status_line, None);
    }

    #[test]
    fn opening_the_speakers_card_leaves_the_sound_as_it_is() {
        let _alone = alone();
        save_file(&saved(calibrated()));
        set_active_speaker_setup(Some(calibrated()));
        let st = SpeakersCardState::default();
        assert_eq!(st.setup, calibrated());
        assert_eq!(active_speaker_setup(), Some(calibrated()));
    }

    #[test]
    fn with_one_output_gone_no_speaker_is_left_on_a_channel_that_is_not_there() {
        let mut both = SpeakerSetup::from_topology_and_devices(
            SpeakerTopology::Surround51,
            &["AVR HDMI".into(), "Bluetooth Orb".into()],
        );
        both.calibrated = true;
        let (detected, setup, note) = saved(both).resolve_outputs(&receiver(2));
        assert_eq!(detected, SpeakerTopology::Stereo);
        let channels: Vec<usize> = setup.speakers.iter().map(|s| s.channel_index).collect();
        assert_eq!(channels, [0, 1]);
        assert!(note.unwrap().contains("Bluetooth Orb"));
    }
}
