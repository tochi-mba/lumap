//! Embedded Phone Remote extension scripts (`remote-pointer.js` and `remote-wall.js`).
//!
//! Coordinator hook for `crates/lumap-control/src/web/mod.rs`:
//! 1. Add `mod assets;`
//! 2. In `static_asset(path)`, fall back to `assets::static_asset(path)` (or match
//!    `"/remote-pointer.js"` and `"/remote-wall.js"` directly).

/// Phone gyroscope / dark-room touchpad pointer script, served at `/remote-pointer.js`.
pub const PAGE_POINTER_JS: &str = include_str!("../../assets/remote-pointer.js");

/// Phone "On the Wall" room map & contextual bottom sheet script, served at `/remote-wall.js`.
pub const PAGE_WALL_JS: &str = include_str!("../../assets/remote-wall.js");

/// Phone Cast links, media upload, Aim-and-Flick & `WidgetControlDeck` renderer, served at `/remote-cast.js`.
pub const PAGE_CAST_JS: &str = include_str!("../../assets/remote-cast.js");

/// Phone camera palette sampler script, served at `/remote-palette.js`.
pub const PAGE_PALETTE_JS: &str = include_str!("../../assets/remote-palette.js");

/// Offline Phone Pocket, Private Second Screen & Touchpad player pad script, served at `/remote-pocket.js`.
pub const PAGE_POCKET_JS: &str = include_str!("../../assets/remote-pocket.js");

/// Live Phone Wall Sketchpad & Laser Ink script, served at `/remote-sketchpad.js`.
pub const PAGE_SKETCHPAD_JS: &str = include_str!("../../assets/remote-sketchpad.js");

/// Mini-map Spatial Soundboard script, served at `/remote-soundboard.js`.
pub const PAGE_SOUNDBOARD_JS: &str = include_str!("../../assets/remote-soundboard.js");

/// NFC Stickers & Home-Screen Shortcuts builder script, served at `/remote-shortcuts.js`.
pub const PAGE_SHORTCUTS_JS: &str = include_str!("../../assets/remote-shortcuts.js");

/// Screen Cover bar, 60 Hz OS Trackpad & Couch Keyboard script, served at `/remote-trackpad.js`.
pub const PAGE_TRACKPAD_JS: &str = include_str!("../../assets/remote-trackpad.js");

/// Walk-the-Room 3-step phone calibration & Known Phones UI script, served at `/remote-room-walk.js`.
pub const PAGE_ROOM_WALK_JS: &str = include_str!("../../assets/remote-room-walk.js");

/// Crowd voting & cheering pad script, served at `/remote-crowd.js`.
pub const PAGE_CROWD_JS: &str = include_str!("../../assets/remote-crowd.js");

/// Resolves embedded extension assets by request path.
#[must_use]
pub fn static_asset(path: &str) -> Option<(&'static str, &'static str)> {
    match path {
        "/dock" => Some(("text/html; charset=utf-8", super::dock::PAGE_DOCK_HTML)),
        "/remote-dock.js" => Some(("text/javascript; charset=utf-8", super::dock::PAGE_DOCK_JS)),
        "/remote-pointer.js" => Some(("text/javascript; charset=utf-8", PAGE_POINTER_JS)),
        "/remote-wall.js" => Some(("text/javascript; charset=utf-8", PAGE_WALL_JS)),
        "/remote-cast.js" => Some(("text/javascript; charset=utf-8", PAGE_CAST_JS)),
        "/remote-palette.js" => Some(("text/javascript; charset=utf-8", PAGE_PALETTE_JS)),
        "/remote-pocket.js" => Some(("text/javascript; charset=utf-8", PAGE_POCKET_JS)),
        "/remote-sketchpad.js" => Some(("text/javascript; charset=utf-8", PAGE_SKETCHPAD_JS)),
        "/remote-soundboard.js" => Some(("text/javascript; charset=utf-8", PAGE_SOUNDBOARD_JS)),
        "/remote-shortcuts.js" => Some(("text/javascript; charset=utf-8", PAGE_SHORTCUTS_JS)),
        "/remote-trackpad.js" => Some(("text/javascript; charset=utf-8", PAGE_TRACKPAD_JS)),
        "/remote-room-walk.js" => Some(("text/javascript; charset=utf-8", PAGE_ROOM_WALK_JS)),
        "/remote-crowd.js" => Some(("text/javascript; charset=utf-8", PAGE_CROWD_JS)),
        _ => None,
    }
}
