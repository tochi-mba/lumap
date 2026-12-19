#![allow(clippy::unwrap_used)]

use super::*;
use lumap_core::companion::{PrivacyTier, SpeechBubble};
use lumap_core::project::demo_project;

struct Rig {
    ed: Editor,
    hub: CompanionMicHub,
    fake: FakeMicStt,
}
impl Rig {
    fn new() -> Self {
        let (mut ed, fake, mut hub) = (
            Editor::new(demo_project(), None),
            FakeMicStt::default(),
            CompanionMicHub::default(),
        );
        ed.project.companion.enabled = true;
        ed.project.companion.name = "Nova".into();
        ed.project.companion.speak_audio = false;
        hub.set_bridge(Box::new(fake.clone()));
        Self { ed, hub, fake }
    }
    fn poll(&mut self, t: f64, want: usize) {
        self.hub.set_clock_for_test(t);
        assert_eq!(self.ed.poll_companion_mic(&mut self.hub), want);
    }
    fn ptt(&mut self, t: f64, held: bool) {
        self.hub.set_clock_for_test(t);
        self.hub.set_push_to_talk(held);
        self.poll(t, 0);
    }
    fn say(&mut self, t: f64, msg: &str, s: f64, e: f64, want: usize) {
        self.fake.push_final(msg, Some(s), Some(e));
        self.poll(t, want);
    }
    fn batch(&mut self, msgs: &[&str], ptt: bool, want: usize) {
        let v = msgs.iter().map(|s| (*s).to_string()).collect();
        self.hub
            .set_bridge(Box::new(FakeMicStt::with_transcripts(v, ptt)));
        assert_eq!(self.ed.poll_companion_mic(&mut self.hub), want);
    }
}

#[test]
fn wake_word_ptt_mute_and_show_pause_gate_companion_mic_events() {
    let mut r = Rig::new();
    let m = &mut r.ed.project.companion.mic;
    (m.enabled, m.push_to_talk, m.wake_word) = (true, false, "Nova".into());
    r.batch(&["chatter", "Nova, dim the doorway"], false, 1);
    let j = r.ed.cached_companion_events_json();
    let evs = j["events"].as_array().unwrap();
    assert_eq!(
        (evs.len(), evs[0]["data"]["transcript"].as_str()),
        (1, Some("dim the doorway"))
    );

    r.ed.project.companion.mic.muted = true;
    r.batch(&["Nova, turn brighter"], false, 0);
    r.ed.project.companion.mic.muted = false;
    r.ed.project.companion.mic.push_to_talk = true;
    r.hub.set_push_to_talk(true);
    r.batch(&["switch to night look"], true, 1);
}

#[test]
fn private_tier_never_starts_and_ptt_sound_stamps_and_wake_rename_and_deaf_work() {
    let mut r = Rig::new();
    r.fake.push_final("Nova, dim the doorway", None, None);
    PrivacyTier::Private.apply(&mut r.ed.project.companion);
    r.poll(1.0, 0);
    assert_eq!(r.fake.with_state(|s| s.start_count), 0);
    PrivacyTier::Open.apply(&mut r.ed.project.companion);
    // A transcript received while private must not leak into the next session.
    r.poll(2.0, 0);
    r.say(2.1, "Nova, dim the doorway", 2.0, 2.1, 1);
    assert_eq!(r.fake.with_state(|s| s.start_count), 1);
    PrivacyTier::Private.apply(&mut r.ed.project.companion);
    r.poll(3.0, 0);
    assert_eq!(r.fake.with_state(|s| (s.stop_count, s.running)), (1, false));

    PrivacyTier::AskFirst.apply(&mut r.ed.project.companion);
    r.ptt(10.0, true);
    r.ptt(12.0, false);
    r.say(13.0, "dim the doorway", 9.8, 12.4, 1);
    r.say(13.0, "chatter", 13.0, 14.0, 0);

    PrivacyTier::Open.apply(&mut r.ed.project.companion);
    r.ed.project.companion.name = "Lumen".into();
    (r.ed.companion.speech, r.ed.project.companion.speak_audio) = (None, true);
    r.ed.companion.turn.finish();
    r.say(15.0, "Hey Lumen", 14.5, 15.0, 0);
    assert_eq!(r.ed.companion.mood, CompanionMood::Listening);
    r.say(19.0, "dimmer", 18.2, 18.9, 1);
    r.ed.companion.speech = Some(SpeechBubble {
        text: "Hi!".into(),
        speaking: true,
        started_at: 0.0,
        expires_at: 30.0,
    });
    r.poll(22.0, 0);
    r.ed.companion.speech = None;
    r.say(23.0, "Lumen, dimmer", 22.4, 23.2, 0);
    r.ed.companion.turn.ask_you("Which shelf?", 40.0);
    r.poll(24.0, 0);
    r.say(26.0, "the left shelf", 25.4, 25.9, 1);
}

#[test]
fn background_model_downloader_rejects_bad_sha256_and_clears_error() {
    struct BadDl;
    impl VoiceModelDownloader for BadDl {
        fn download(&self, _u: &str, d: &Path, _c: &AtomicBool) -> Result<(), String> {
            std::fs::write(d, b"bad").map_err(|e| e.to_string())
        }
        fn unpack_tar_bz2(&self, _a: &Path, _d: &Path) -> Result<(), String> {
            Ok(())
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let mut ed = Editor::new(demo_project(), None);
    ed.start_voice_model_download_with(Box::new(BadDl), dir.path().to_path_buf());
    let is_failed = |e: &Editor| matches!(e.ears_snapshot().models, VoiceModelStage::Failed { .. });
    for _ in 0..40 {
        ed.poll_companion_mic(&mut CompanionMicHub::default());
        if is_failed(&ed) {
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    assert!(is_failed(&ed));
    ed.clear_ears_error();
    assert!(matches!(
        ed.ears_snapshot().models,
        VoiceModelStage::Missing { .. }
    ));
}
