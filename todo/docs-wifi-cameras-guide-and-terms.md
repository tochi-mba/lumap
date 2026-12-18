---
id: docs-wifi-cameras-guide-and-terms
title: Update docs, troubleshooting, and terms dictionary for universal Wi-Fi cameras
status: open
priority: 2
area: docs
files: [docs/rig/action-camera.md, docs/rig/several-cameras.md, docs/reference/troubleshooting.md, docs/terms.json, docs/ordinary-names.txt]
depends: [wifi-camera-ui-rename-and-guided-setup]
added: 2026-12-18
---

Once the Wi-Fi camera UI and backend land, the documentation still refers to everything as "Action camera (Wi-Fi)" and assumes `ActionCam_*` / `192.168.100.1`. Update docs and terminology checks cleanly:

1. Update `docs/rig/action-camera.md` (keep the filename/slug valid or add a clear pointer so existing incoming links never break, and title/rewrite it cleanly as **Wi-Fi cameras**):
   - Cover all supported wireless cameras: Wi-Fi body cameras (such as `ZC_*` / Viidure / Roadcam style cameras with printed SSID + `12345678` WPA2), action cameras (`ActionCam_*` / `Sightline_*`, Novatek, SJCAM, GoPro/AKASO), LAN RTSP / HTTP MJPEG / ONVIF IP cameras, and phone IP Webcam apps.
   - Document both setup paths clearly: **Camera hotspot (Wi-Fi)** (scanning all nearby Wi-Fi, 2nd USB Wi-Fi adapter recommendation so internet + phone remote stay up, entering printed WPA2, auto-detecting the camera's gateway & probing RTSP/HTTP) and **Network camera / Stream URL** (ONVIF LAN discovery, `rtsp://` / `http://` entry, session-only passwords).
   - Keep the existing honest section on legacy Generalplus `ActionCam_*` cameras (the "one picture per power-on / take battery out" quirk), clearly scoped ONLY to that hardware model, plus a practical troubleshooting note when a budget white-label camera only speaks a proprietary encrypted phone-app protocol (what the Camera probe report shows, trying USB PC-Cam mode, or using **Use my phone**).

2. Update cross-references in `docs/rig/several-cameras.md` and `docs/reference/troubleshooting.md` from `*Action camera (Wi-Fi)*` to `*Wi-Fi camera*` / `*Wi-Fi cameras*`.

3. Update `docs/terms.json` and `docs/ordinary-names.txt` for any new exact UI labels, regenerate `site/` (`xtask docs`), and verify both `xtask check-docs` and `xtask check-site-docs` pass with zero errors.

Done: Docs match every new Wi-Fi camera UI label, explain hotspots/RTSP/ONVIF/probe reports clearly while scoping Generalplus quirks accurately, `site/` is rebuilt, and `xtask check-docs` + `xtask check-site-docs` pass cleanly.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/action-camera.md` -- wireless / Wi-Fi camera setup, gateway probing, password join, and Generalplus scope.
  - `docs/rig/several-cameras.md` -- multi-camera chooser wording and camera role notes.
  - `docs/reference/troubleshooting.md` -- already named in task; update behavior and examples to match final code.
  - `docs/terms.json` -- already named in task; update behavior and examples to match final code.
  - `docs/ordinary-names.txt` -- already named in task; update behavior and examples to match final code.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-docs-wifi-cameras-guide-and-terms.md -- record protocol/probe selection, adapter binding for shared camera AP subnets, and redaction of Wi-Fi/RTSP credentials.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
