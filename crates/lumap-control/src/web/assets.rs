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

/// Resolves embedded extension assets by request path.
#[must_use]
pub fn static_asset(path: &str) -> Option<(&'static str, &'static str)> {
    match path {
        "/remote-pointer.js" => Some(("text/javascript; charset=utf-8", PAGE_POINTER_JS)),
        "/remote-wall.js" => Some(("text/javascript; charset=utf-8", PAGE_WALL_JS)),
        "/remote-cast.js" => Some(("text/javascript; charset=utf-8", PAGE_CAST_JS)),
        _ => None,
    }
}
