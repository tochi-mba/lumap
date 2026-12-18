---
id: nfc-stickers-and-home-screen-shortcuts
title: NFC stickers, deep links, and one-tap home-screen shortcuts
status: open
priority: 2
area: control
files: [crates/lumap-core/src, crates/lumap-control/src/web/routes.rs, crates/lumap-control/src/web/types.rs, crates/lumap-control/assets/remote.html, crates/lumap-control/assets, crates/lumap-session/src/state/control.rs, crates/lumap-app/src/editor/panels/steps/ambient/snapshots.rs, tests/remote]
depends: []
added: 2026-12-18
---
Let users stick cheap NFC tags around their room (doorframe -> `"Welcome Home"`, desk -> `"3-screen Work Mode"`, nightstand -> `"Bedtime"`, studio -> `"Focus / DND"`) or pin one-tap icons onto their iOS/Android home screen to fire any Atmosphere, Cue, Focus toggle, Wind-Down, or Wall Action without even opening the browser UI.

**What to build & every edge case to handle:**

1. **Scoped, Revocable Shortcut Tokens (Never Expose Master Token on NFC Tags):**
   - Create a dedicated `RoomShortcut` registry (`id`, `label`, `secret_token`, `target` = `RecallAtmosphere | CueGo | ToggleFocus | SetWindDown | ToggleBlackout | PathLight | TriggerWallButton`, `enabled`, optional `rate_limit_ms`) persisted cleanly without bumping `SCHEMA_VERSION`.
   - Expose `/go/<id>?k=<secret>` (returns a tiny lightweight confirmation HTML card or triggers via `POST /api/shortcut/<id>`) that ONLY authorizes that single mapped room action -- never granting full show/settings/admin access if a physical sticker is scanned by a guest!
   - One click in desktop **Room Shortcuts** revokes or regenerates an individual tag's key cleanly.

2. **Desktop & Phone Builder + Apple Shortcuts / Android / Web NFC:**
   - Clean progressive-disclosure card in Desktop & Phone Remote: pick action -> preview local URL -> buttons for:
     - **Copy Webhook / iOS Shortcut URL** (`POST /api/shortcut/<id>`),
     - **Copy NFC NDEF URL** (`/go/<id>?k=...`),
     - **Write NFC Tag** button (automatically shown when Chrome Android `NDEFReader` Web NFC API is supported over HTTPS, with graceful message + URL copy everywhere else),
     - **Pin to Home Screen** helper page with clean app icon metadata (`apple-touch-icon` / web manifest shortcut link).

3. **Safety, Anti-Bounce & Spatial Feedback:**
   - Built-in debounce cooldown (default 1.5 s) so accidentally hovering a phone twice over an NFC sticker does not double-toggle Focus or re-trigger a crossfade mid-fade.
   - Confirms each successful tag tap with a subtle spatial audio cue (`LayoutRecall` / soft chime) on the target wall + brief toast.
   - Test scoped auth rejection (`wrong secret`, `revoked shortcut`, `escalating to /api/cue/go`), cooldown debouncing, and builder UI in Rust + `tests/remote/shortcuts.test.mjs`.
