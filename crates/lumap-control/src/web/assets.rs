//! Embedded Phone Remote extension scripts (`remote-pointer.js`, `remote-wall.js` and the
//! others), and the term list behind the page's "?" marks (`/remote-terms.json`).
//!
//! Coordinator hook for `crates/lumap-control/src/web/mod.rs`:
//! 1. Add `mod assets;`
//! 2. In `static_asset(path)`, fall back to `assets::static_asset(path)` (or match
//!    `"/remote-pointer.js"` and `"/remote-wall.js"` directly).

/// How a live update meets a person's hands (fields, lists, sheets), served at `/remote-live.js`.
pub const PAGE_LIVE_JS: &str = include_str!("../../assets/remote-live.js");

/// The lock card, and what the page does while lumap is out of reach, served at `/remote-link.js`.
pub const PAGE_LINK_JS: &str = include_str!("../../assets/remote-link.js");

/// How a phone comes in by an invitation from Known phones, served at `/remote-invite.js`.
pub const PAGE_INVITE_JS: &str = include_str!("../../assets/remote-invite.js");

/// The Show tab's cue list, GO, Back and transport, served at `/remote-show.js`.
pub const PAGE_SHOW_JS: &str = include_str!("../../assets/remote-show.js");

/// The Game tab: Play, the seat, the drag pad and the crowd's card, served at `/remote-play.js`.
pub const PAGE_PLAY_JS: &str = include_str!("../../assets/remote-play.js");

/// A web page on a surface, and a shared window worked from the phone, served at
/// `/remote-window.js`.
pub const PAGE_WINDOW_JS: &str = include_str!("../../assets/remote-window.js");

/// A photo or a film for a wall, seen before it goes, served at `/remote-photo.js`.
pub const PAGE_PHOTO_JS: &str = include_str!("../../assets/remote-photo.js");

/// The Room tab's first screen, its More groups and what a guest is welcomed with, served at
/// `/remote-home.js`.
pub const PAGE_HOME_JS: &str = include_str!("../../assets/remote-home.js");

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

/// The button on a one-tap link's page (`/go/<id>`), served at `/remote-go.js`.
pub const PAGE_GO_JS: &str = include_str!("../../assets/remote-go.js");

/// Screen Cover bar, 60 Hz OS Trackpad & Couch Keyboard script, served at `/remote-trackpad.js`.
pub const PAGE_TRACKPAD_JS: &str = include_str!("../../assets/remote-trackpad.js");

/// Walk-the-Room 3-step phone calibration & Known Phones UI script, served at `/remote-room-walk.js`.
pub const PAGE_ROOM_WALK_JS: &str = include_str!("../../assets/remote-room-walk.js");

/// Crowd voting & cheering pad script, served at `/remote-crowd.js`.
pub const PAGE_CROWD_JS: &str = include_str!("../../assets/remote-crowd.js");

/// The "?" marks on the cards: what a named thing is, from the same list as the docs, served at
/// `/remote-terms.js`.
pub const PAGE_TERMS_JS: &str = include_str!("../../assets/remote-terms.js");

/// One term as the phone page gets it: the name, its older names, the sentence of
/// `docs/terms.json` and the public docs address of its `goes_to`.
#[derive(serde::Serialize)]
struct PhoneTerm<'a> {
    name: &'a str,
    also: &'a [String],
    says: &'a str,
    url: String,
}

static TERMS_FOR_PHONE: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// The whole of `docs/terms.json` for the phone's "?" marks, served at `/remote-terms.json`.
/// Made once from `lumap_core::terms`, so the phone says what the docs and the editor say.
#[must_use]
pub fn terms_json() -> &'static str {
    TERMS_FOR_PHONE.get_or_init(|| {
        let terms: Vec<PhoneTerm<'_>> = lumap_core::terms::all()
            .iter()
            .map(|t| PhoneTerm {
                name: &t.name,
                also: &t.also,
                says: &t.says,
                url: lumap_core::terms::online_url(&t.goes_to),
            })
            .collect();
        serde_json::to_string(&terms).unwrap_or_else(|_| "[]".into())
    })
}

/// Resolves embedded extension assets by request path.
#[must_use]
pub fn static_asset(path: &str) -> Option<(&'static str, &'static str)> {
    match path {
        "/dock" => Some(("text/html; charset=utf-8", super::dock::PAGE_DOCK_HTML)),
        "/remote-dock.js" => Some(("text/javascript; charset=utf-8", super::dock::PAGE_DOCK_JS)),
        "/remote-live.js" => Some(("text/javascript; charset=utf-8", PAGE_LIVE_JS)),
        "/remote-link.js" => Some(("text/javascript; charset=utf-8", PAGE_LINK_JS)),
        "/remote-invite.js" => Some(("text/javascript; charset=utf-8", PAGE_INVITE_JS)),
        "/remote-show.js" => Some(("text/javascript; charset=utf-8", PAGE_SHOW_JS)),
        "/remote-play.js" => Some(("text/javascript; charset=utf-8", PAGE_PLAY_JS)),
        "/remote-window.js" => Some(("text/javascript; charset=utf-8", PAGE_WINDOW_JS)),
        "/remote-photo.js" => Some(("text/javascript; charset=utf-8", PAGE_PHOTO_JS)),
        "/remote-home.js" => Some(("text/javascript; charset=utf-8", PAGE_HOME_JS)),
        "/remote-pointer.js" => Some(("text/javascript; charset=utf-8", PAGE_POINTER_JS)),
        "/remote-wall.js" => Some(("text/javascript; charset=utf-8", PAGE_WALL_JS)),
        "/remote-cast.js" => Some(("text/javascript; charset=utf-8", PAGE_CAST_JS)),
        "/remote-palette.js" => Some(("text/javascript; charset=utf-8", PAGE_PALETTE_JS)),
        "/remote-pocket.js" => Some(("text/javascript; charset=utf-8", PAGE_POCKET_JS)),
        "/remote-sketchpad.js" => Some(("text/javascript; charset=utf-8", PAGE_SKETCHPAD_JS)),
        "/remote-soundboard.js" => Some(("text/javascript; charset=utf-8", PAGE_SOUNDBOARD_JS)),
        "/remote-go.js" => Some(("text/javascript; charset=utf-8", PAGE_GO_JS)),
        "/remote-shortcuts.js" => Some(("text/javascript; charset=utf-8", PAGE_SHORTCUTS_JS)),
        "/remote-trackpad.js" => Some(("text/javascript; charset=utf-8", PAGE_TRACKPAD_JS)),
        "/remote-room-walk.js" => Some(("text/javascript; charset=utf-8", PAGE_ROOM_WALK_JS)),
        "/remote-crowd.js" => Some(("text/javascript; charset=utf-8", PAGE_CROWD_JS)),
        "/remote-terms.js" => Some(("text/javascript; charset=utf-8", PAGE_TERMS_JS)),
        "/remote-terms.json" => Some(("application/json; charset=utf-8", terms_json())),
        _ => None,
    }
}

/// Resolves a binary static icon asset by request path (`180x180` & `512x512` PNGs).
#[must_use]
pub(super) fn static_binary_asset(path: &str) -> Option<(&'static str, &'static [u8])> {
    match path {
        "/apple-touch-icon.png" => Some(("image/png", super::phones::apple_touch_icon_png())),
        "/icon-512.png" => Some(("image/png", super::phones::manifest_icon_512_png())),
        _ => None,
    }
}

/// Sends a static binary asset response with long-lived icon caching headers.
pub(super) fn send_binary_asset(
    request: tiny_http::Request,
    mime: &str,
    bytes: &[u8],
    set_cookie: Option<String>,
) {
    let mut response = tiny_http::Response::from_data(bytes.to_vec()).with_status_code(200);
    for (name, value) in [
        ("Content-Type", Some(mime.to_string())),
        ("Cache-Control", Some("public, max-age=86400".to_string())),
        ("X-Content-Type-Options", Some("nosniff".to_string())),
        ("Set-Cookie", set_cookie),
    ] {
        if let Some(Ok(header)) = value.map(|v| tiny_http::Header::from_bytes(name, v.as_bytes())) {
            response = response.with_header(header);
        }
    }
    let _ = request.respond(response);
}

/// Keeps the existing session and removes the offered token from the page URL.
pub(super) fn redirect_to_kept_role(request: tiny_http::Request, role: super::RemoteRole) {
    let location = if role == super::RemoteRole::Full {
        "/?already=1".to_string()
    } else {
        format!("/?role={}&already=1", role.slug())
    };
    let mut response = tiny_http::Response::empty(303);
    for (name, value) in [
        ("Location", location.as_str()),
        ("Cache-Control", "no-store"),
        ("Referrer-Policy", "no-referrer"),
        ("X-Content-Type-Options", "nosniff"),
        ("X-Frame-Options", "DENY"),
    ] {
        if let Ok(header) = tiny_http::Header::from_bytes(name, value.as_bytes()) {
            response = response.with_header(header);
        }
    }
    let _ = request.respond(response);
}

pub(super) fn unix_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// QR code modules for a URL (true = dark), row-major with its width.
pub fn qr_modules(text: &str) -> Option<(usize, Vec<bool>)> {
    let code = qrcode::QrCode::new(text.as_bytes()).ok()?;
    let w = code.width();
    Some((
        w,
        code.to_colors()
            .into_iter()
            .map(|c| c == qrcode::Color::Dark)
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every name a card of the page asks to explain (`data-terms="A|B"`).
    fn page_terms() -> Vec<&'static str> {
        super::super::PAGE
            .split("data-terms=\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .flat_map(|names| names.split('|'))
            .map(str::trim)
            .collect()
    }

    #[test]
    fn every_name_the_page_explains_is_in_the_one_list() {
        let names = page_terms();
        for guests_meet in ["GO", "blackout", "Room Lamp", "Game pad", "game difficulty"] {
            assert!(
                names.contains(&guests_meet),
                "the page never explains {guests_meet}"
            );
        }
        for name in names {
            assert!(
                lumap_core::terms::lookup(name).is_some(),
                "the phone page names {name:?}, which docs/terms.json does not know"
            );
        }
        // The game pad also explains the game being played, by its title.
        assert!(super::super::PAGE.contains("data-term-from=\"game-title\""));
        assert!(super::super::PAGE.contains("<script src=\"/remote-terms.js\"></script>"));
    }

    #[test]
    fn the_phone_gets_the_docs_sentences_and_their_public_pages() {
        let served: Vec<serde_json::Value> =
            serde_json::from_str(terms_json()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(served.len(), lumap_core::terms::all().len());
        let go = served
            .iter()
            .find(|t| t["name"] == "GO")
            .unwrap_or_else(|| panic!("GO is served"));
        let term = lumap_core::terms::lookup("GO").unwrap_or_else(|| panic!("GO is a term"));
        assert_eq!(go["says"], term.says.as_str());
        assert_eq!(
            go["url"],
            lumap_core::terms::online_url(&term.goes_to).as_str()
        );
        let mote = served
            .iter()
            .find(|t| t["name"] == "Mote")
            .unwrap_or_else(|| panic!("Mote is served"));
        assert!(mote["also"]
            .as_array()
            .is_some_and(|a| a.iter().any(|n| n == "Mote Pet")));
        assert_eq!(
            static_asset("/remote-terms.json"),
            Some(("application/json; charset=utf-8", terms_json()))
        );
        assert_eq!(
            static_asset("/remote-terms.js").map(|(_, text)| text),
            Some(PAGE_TERMS_JS)
        );
    }

    #[test]
    fn the_question_mark_only_reads() {
        // It asks lumap for the list and nothing else: no POST, no parameter, no buzz.
        for never in ["method:", "POST", "/api/", "setParam", "post(", "vibrate"] {
            assert!(
                !PAGE_TERMS_JS.contains(never),
                "remote-terms.js uses {never}"
            );
        }
        assert!(PAGE_TERMS_JS.contains("'/remote-terms.json'"));
        assert!(PAGE_TERMS_JS.contains("aria-label"));
        assert!(PAGE_TERMS_JS.contains("noopener"));
    }
}
