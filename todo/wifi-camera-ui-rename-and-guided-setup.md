---
id: wifi-camera-ui-rename-and-guided-setup
title: Rename Action camera to Wi-Fi camera and build guided hotspot, password, URL, and probe UI
status: open
priority: 1
area: ui
files: [crates/lumap-app/src/editor/panels/steps/camera_wifi.rs, crates/lumap-app/src/editor/panels/steps/camera_slots.rs, crates/lumap-app/src/editor/panels/steps/camera.rs, crates/lumap-app/src/editor/panels/steps/camera_light.rs, crates/lumap-app/src/editor/panels/scan/preflight.rs, crates/lumap-app/src/editor/ui_tests/camera_tests.rs]
depends: []
added: 2026-12-18
---

Today lumap calls its wireless camera section "Action camera (Wi-Fi)" and "Action camera Wi-Fi", hides every Wi-Fi network that does not start with `ActionCam_` or `Sightline_`, gives users no way to enter a WPA2 password (such as `12345678` printed on `ZC_M11_*`), offers no RTSP/HTTP URL or ONVIF LAN camera box, and warns every wireless camera with Generalplus-only "pull the battery out" copy.

Redesign the UI & UX across Rig, Calibration Studio, `+ Add camera`, and Pre-Flight so connecting ANY Wi-Fi camera (action cam, body cam, IP/RTSP cam, ONVIF cam, phone IP Webcam app) feels effortless, honest, and transparent:

1. Universal "Wi-Fi camera" terminology:
   - Rename `ACTION_CAMERA` display text in `camera_slots.rs` (`"+ Add camera"` -> `Device` dropdown) from `"Action camera (Wi-Fi)"` to `"Wi-Fi camera"` (keep internal code/tests clean; check if any existing string constants should update cleanly alongside UI tests).
   - Rename `camera_wifi.rs` collapsing header from `"Action camera Wi-Fi (...)"` to `"Wi-Fi cameras (...)"` and update subtitle copy to explain that this works with Wi-Fi body cameras, action cameras, RTSP/ONVIF IP cameras, and phone IP camera apps.
   - Update `camera.rs`, `camera_light.rs`, and `preflight.rs` so copy only says `"pull its battery out"` / `"one live picture per power-on"` when `slot.is_actioncam()` (`CameraKind::ActionCam`), NEVER on generic `CameraKind::WifiCam` slots or UI headers! On `CameraKind::WifiCam`, show a crisp protocol/resolution pill (`RTSP 1280x720`, `HTTP MJPEG`, `ONVIF`, etc.), adapter/IP status, and clean recovery hints ("Check the camera is powered on and on the same network").

2. Perfect guided two-tab Wi-Fi camera setup UI in `camera_wifi.rs` (split into small focused helper modules if approaching the 1000-line file limit):
   - Mode segmented toggle at top of `"Wi-Fi cameras (...)"`:
     * Tab 1: **Camera hotspot (Wi-Fi)** (for cameras that broadcast their own Wi-Fi SSID, like `ZC_M11_10651999fd36`, `ActionCam_*`, `SJCAM_*`, `Novatek_*`)
     * Tab 2: **Network camera / URL** (for IP/ONVIF cameras on the router/LAN, phone IP Webcam apps, or manual `rtsp://` / `http://` testing)

   - **Tab 1 ("Camera hotspot (Wi-Fi)") perfect UI/UX:**
     a) **Already-connected fast-path banner:** If `wifi::list_adapters()` detects an adapter currently connected to a camera-like SSID (or non-internet hotspot with a valid gateway IP), highlight a clean green-tinted inline card right at the top: `"Connected to ZC_M11_10651999fd36 on Wi-Fi 2 (gateway 192.168.169.1)"` with a single primary **"Detect & connect stream"** button so users who already joined in Windows are 1 click away!
     b) **Scan & smart-grouped picker:** `"Scan nearby Wi-Fi"` (non-blocking thread) lists:
        - **Likely cameras** group first (showing signal bar percentage + badge like `Body / Action cam`, `Sightline / Generalplus`, `IP camera`).
        - Collapsible **"Other nearby Wi-Fi (<n>)"** section with a live text filter box so even an obscure brand SSID with a random name is always findable in 2 seconds!
     c) **Adapter selector & safety clarity:**
        - Show a clean adapter summary + let the user pick which Wi-Fi adapter to use when >= 2 exist, pre-selecting the safest adapter from `plan_join`.
        - Preserve the hard safety guards: show `cuts_off` warning confirmation before disconnecting the internet/main-camera adapter, and block switching adapters while `editor.show_mode` or `!editor.open_outputs.is_empty()` with clear disabled hover/inline explanation.
     d) **Inline WPA2 password drawer (only when joining an unjoined SSID):**
        - Clicking `"Join <ssid>"` opens an inline row with a masked Password field (`password(true)`), a **Show/Hide** eye/text toggle button, and a 1-click **"Use 12345678"** quick-fill chip (since 90% of white-label body/action cams print `12345678` on screen!) plus `"Connect"` and `"Cancel"`.
        - If joining without a password fails with auth error, keep the drawer open with a gentle `"Needs the Wi-Fi password printed on the camera"` prompt.
     e) **Automatic gateway detection + live auto-probe + 1-frame proof preview:**
        - Immediately after joining (or clicking `"Detect & connect stream"`), auto-read the adapter's gateway IP (editable if the camera uses a non-gateway IP) and run `netcam_probe::probe_camera` asynchronously, showing step-by-step progress (`Checking gateway 192.168.169.1...`, `Testing RTSP / HTTP streams...`).
        - On success: render an inline **1-frame preview thumbnail** with detected pill (`RTSP 192.168.169.1:5000 - 1280x720`), default editable camera Name (pre-filled from SSID), Role picker (`Second view`, `Main`, `Audience view`, `Drawing`, `Film only`), and primary button **"Add Wi-Fi camera"**! Also allow making a Wi-Fi camera the Main camera cleanly via Role = `Main` or camera picker!
        - On failure (camera uses proprietary encrypted P2P/mobile app protocol): render a calm, helpful **"Camera didn't expose a standard stream"** card displaying which ports answered, plain-English meaning (e.g. `"This camera has port 8899 open, which usually means a phone-app-only protocol"`), a **1-click `"Copy probe report"`** button, **"Enter custom RTSP/HTTP URL manually"** shortcut, and a **fallback tip**: `"Plug the camera in via USB PC-Cam/Webcam mode (if supported) or use your phone via Use my phone above"`.

   - **Tab 2 ("Network camera / URL") perfect UI/UX:**
     * **"Find cameras on this network"** button calling `discover_lan_cameras` (ONVIF WS-Discovery), listing discovered cameras with friendly name, IP, and `"Use this"` / `"Test"` buttons.
     * Editable **Stream URL** box with helpful subtle placeholder (`rtsp://192.168.1.50:554/stream1 or http://192.168.1.25:8080/video`), **Protocol** selector (`Auto`, `RTSP`, `HTTP MJPEG`, `JPEG Snapshot`, `Generalplus ActionCam`), optional **Username** & masked **Password** (with Show/Hide toggle; password kept session-only in memory and NEVER saved into `.lumap.toml` or logs!), optional **Wi-Fi adapter** bind selector, **"Auto-probe IP"** button (if user only knows an IP like `192.168.1.50`), **"Test stream"** button (shows live 1-frame thumbnail preview + latency/size), and primary **"Add camera"** button.

3. `camera_slots.rs` slot management polish:
   - In `"+ Add camera"`, selecting `"Wi-Fi camera"` reveals clean inline URL / Protocol / Probe-or-Wi-Fi shortcut fields (pointing seamlessly to the `Wi-Fi cameras` section or entering a direct URL right there).
   - For `CameraKind::WifiCam` rows under `Additional & role cameras`: show badge (`Wi-Fi camera - RTSP` / `HTTP MJPEG` / etc.), redacted URL, `"Edit / Re-test"` inline toggle, Rotate/Mirror, `"Look through it"`, and Role switcher. No battery-pull warning or non-functional Generalplus exposure menu on non-ActionCam Wi-Fi cameras!

4. Quality, layout, accessibility & screenshots:
   - Keep keyboard navigation (`labelled_by`, `WidgetInfo`), >= 24 pt click targets, ASCII-only strings (`-` / `--`), `cargo fmt`, zero clippy warnings, every file <= 1000 lines, and functions < 100 lines.
   - Update `crates/lumap-app/src/editor/ui_tests/camera_tests.rs` (and any `camera_use_tests.rs` / `live_tests.rs` string assertions) to thoroughly test: tab switching, `ZC_M11_*` likely-camera grouping, WPA2 `12345678` chip & password join flow, probe success preview -> `Add camera`, proprietary-failure diagnostic card & report text, LAN ONVIF selection, and no battery-pull text on `CameraKind::WifiCam`.

Done: Rig and Studio show `"Wi-Fi camera"` / `"Wi-Fi cameras"`, users can scan ANY nearby Wi-Fi network, enter a WPA2 password (with 1-click `12345678`), auto-probe RTSP/HTTP/MJPEG/bodycams or add ONVIF/manual stream URLs with 1-frame preview verification, existing `ActionCam` workflows still pass unchanged, and `lumap-app` UI tests + `LUMAP_PICTURES` captures are green.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/action-camera.md` -- wireless / Wi-Fi camera setup, gateway probing, password join, and Generalplus scope.
  - `docs/rig/several-cameras.md` -- multi-camera chooser wording and camera role notes.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - Keep `docs/rig/action-camera.md` filename/URL intact or cross-linked if retitled 'Wi-Fi cameras' in `docs/nav.json`.
  - `docs/reference/troubleshooting.md` -- add symptoms, diagnostic hints, and recovery steps for new failure/fallback states.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-wifi-camera-ui-rename-and-guided-setup.md -- record protocol/probe selection, adapter binding for shared camera AP subnets, and redaction of Wi-Fi/RTSP credentials.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
