# 0002: Universal Wi-Fi Camera UI, Guided Probing, Adapter Binding, and Credential Redaction

- **Status:** Accepted
- **Date:** 2026-12-18
- **Related todo / PR:** `wifi-camera-ui-rename-and-guided-setup`

## Context

Earlier lumap releases labeled every wireless camera `"Action camera (Wi-Fi)"` / `"Action camera Wi-Fi"`, filtered Wi-Fi scans exclusively to `ActionCam_*` and `Sightline_*` SSIDs, provided no WPA2 passphrase prompt (needed for body/action cameras such as `ZC_M11_*` using `12345678`), offered no RTSP/HTTP URL or ONVIF LAN discovery UI, and displayed Generalplus-specific `"pull its battery out"` / `"one live picture per power-on"` warnings for all wireless cameras.

At the same time, connecting multiple hotspot cameras introduces real networking constraints:
1. Camera hotspots often use identical private subnets (`192.168.100.1`, `192.168.169.1`), requiring per-adapter socket binding so streams do not route out the wrong interface.
2. Wi-Fi passphrases and RTSP/HTTP passwords must never leak into `.lumap.toml`, stream hub keys, logs, or copied probe reports.
3. Legacy `CameraKind::ActionCam` (Generalplus firmware `20240708 V1.3`) genuinely gives one RTSP stream per power-on and must preserve its safety confirmation and exposure/SD-clip controls, whereas `CameraKind::WifiCam` streams are standard reconnectable network streams.

## Decision

1. **Terminology & Strict Separation of `ActionCam` vs `WifiCam`:**
   - Rename user-facing chooser and section headings in `lumap-app` from `"Action camera (Wi-Fi)"` / `"Action camera Wi-Fi"` to `"Wi-Fi camera"` / `"Wi-Fi cameras"`.
   - Gate `"one live picture per power-on"` / `"pull its battery out"` warnings, `may_start` prompts, exposure controls, and SD card clip pulling strictly on `slot.is_actioncam()` (`CameraKind::ActionCam` / `actioncam://`).
   - For `CameraKind::WifiCam`, show live protocol/resolution badges (`RTSP 1280x720`, `HTTP MJPEG`, etc. via `stream_metadata`), redacted URLs, adapter/IP status, and plain-English network recovery hints (`"Check the camera is powered on and on the same network"`).

2. **Two-Tab Guided Setup (`camera_wifi.rs`, `camera_wifi_hotspot.rs`, `camera_wifi_netcam.rs`):**
   - **Tab 1 ("Camera hotspot (Wi-Fi)"):**
     - Automatic fast-path banner when `list_adapters()` sees an already-connected camera-like SSID or non-internet hotspot with a detected/inferred gateway IP, offering 1-click **"Detect & connect stream"**.
     - Non-blocking `list_all_networks()` scan grouped into **Likely cameras** (`CameraSsidHint` badge + signal %) and a collapsible, live-filterable **Other nearby Wi-Fi** list.
     - Explicit adapter selector when multiple Wi-Fi adapters exist (pre-selecting the safest adapter from `plan_wifi_join`), preserving `cuts_off` warnings and `show_mode` / open projector output guards.
     - Inline masked WPA2 password drawer with Show/Hide toggle and 1-click **"Use 12345678"** chip, keeping the drawer open on auth failure.
     - Asynchronous `netcam_probe::probe_camera` against the detected (editable) gateway IP, displaying live step progress, a 1-frame `ProbePreview` thumbnail on success, or a diagnostic failure card explaining open ports (such as port `8899` proprietary P2P protocols), **"Copy probe report"**, **"Enter custom RTSP/HTTP URL manually"**, and USB webcam / **"Use my phone"** fallbacks.
   - **Tab 2 ("Network camera / URL"):**
     - ONVIF WS-Discovery via `discover_lan_cameras` with **"Use this"** and **"Test"** actions.
     - Editable Stream URL, `WifiCamProtocol` selector, optional Username + masked Password, optional Wi-Fi adapter bind, **"Auto-probe IP"**, **"Test stream"** (1-frame preview), and **"Add camera"**.

3. **Adapter Binding & Credential Redaction:**
   - Store only the adapter name or local IPv4 address in `CameraKind::WifiCam::adapter` and emit `wificam://open?...&adapter=...` / `bind=...` hub keys so multi-adapter routing stays deterministic across identical camera gateway IPs.
   - Strip inline `user:pass@` segments before creating `CameraKind::WifiCam` or stream keys via `strip_url_credentials`; keep passwords strictly in process memory via `set_stream_credentials` (and clear transient UI password buffers on cancel or add).
   - Changed 2026-12-22: a person may also have a password remembered on the computer, in the OS password store (`lumap_control::platform`), for one scheme, host and port. It is still never in a show, a settings file or a log; `this-computer.toml` lists only the places. A password that a camera refused is sent once and then waits for a person.
   - Keep `SCHEMA_VERSION` unchanged (`CameraKind::WifiCam` uses optional serde defaults alongside existing `CameraKind::Device` and `CameraKind::ActionCam`).

## Alternatives Considered

- **Auto-joining camera hotspots without confirmation:** Rejected because single-adapter laptops lose internet, phone remote, and main Wi-Fi webcams immediately; explicit click + `cuts_off` warning + live-show lock remain mandatory.
- **Saving RTSP/Wi-Fi passwords in `.lumap.toml`:** Rejected to avoid plaintext secrets in shared/checked-in show files; session-only memory credentials + `redact_url` keep show files and logs safe.
- **Showing Generalplus restart warnings on all wireless cameras:** Rejected because standard RTSP/HTTP/MJPEG cameras reconnect cleanly when `Reopener` retries.

## Consequences

- Existing `ActionCam` shows, safety guards, exposure controls, and SD clip pulls continue working unchanged.
- Any Wi-Fi bodycam, action cam, ONVIF LAN camera, or phone IP camera app can be discovered, probed with 1-frame visual proof, assigned to any role (including `Main`), and edited/re-tested inline without exposing secrets or blocking the UI thread.
- All OS Wi-Fi commands (`netsh`) stay isolated inside `lumap-sources/src/live_input`; `lumap-app` stays free of platform `cfg` gates.
