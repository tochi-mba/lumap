//! Process-wide active speaker configuration published by desktop Settings (`SpeakersCard`)
//! so live mixers, Game Kit exports, and Vision OSC audio pointers share calibrated surround
//! geometry without coupling UI state directly into audio sinks.

use super::{Layout, SpeakerSetup};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

static ACTIVE_VERSION: AtomicU64 = AtomicU64::new(0);

fn store() -> &'static Mutex<Option<SpeakerSetup>> {
    static SETUP: OnceLock<Mutex<Option<SpeakerSetup>>> = OnceLock::new();
    SETUP.get_or_init(|| Mutex::new(None))
}

/// Returns the active calibrated [`SpeakerSetup`], if one has been published by Settings.
#[must_use]
pub fn active_speaker_setup() -> Option<SpeakerSetup> {
    store()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Returns the spatial [`Layout`] for the active calibrated speaker setup, falling back to stereo.
#[must_use]
pub fn active_room_layout() -> Layout {
    active_speaker_setup().map_or_else(Layout::stereo, |s| s.to_directional_layout().0)
}

/// Updates the active calibrated [`SpeakerSetup`] and bumps [`active_speaker_setup_version`].
pub fn set_active_speaker_setup(setup: Option<SpeakerSetup>) {
    *store().lock().unwrap_or_else(PoisonError::into_inner) = setup;
    ACTIVE_VERSION.fetch_add(1, Ordering::Release);
}

/// Monotonic change counter incremented on every [`set_active_speaker_setup`] update.
#[must_use]
pub fn active_speaker_setup_version() -> u64 {
    ACTIVE_VERSION.load(Ordering::Acquire)
}
