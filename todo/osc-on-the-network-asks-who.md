---
id: osc-on-the-network-asks-who
title: OSC on the network: only senders the owner allowed, recording refused, and wall text needs its own yes
status: open
priority: 2
area: security
files: []
depends: []
added: 2026-12-22
---
Security audit 2026-12-22, read from the code, not run. No critical finding. OSC is loopback by default (sound). Once 'on the network' is ticked (lumap-session state/control.rs 341) any device on the Wi-Fi can blackout, GO, put text on the wall and start a camera recording (control.rs 103). Phone uploads have no total quota and are never cleaned: %TEMP%\lumap-cast-uploads (lumap-control web/cast.rs 204) and lumap-photo-uploads (photo_upload.rs 317); a Room link can fill the disk with 250 MB films and guests' photos outlive the party. The remote binds 0.0.0.0 whichever network is picked (web/intake.rs 192, web/tls/mod.rs 92); the one-tap cookie has no Secure (auth.rs 316); the page sends no CSP, frame or referrer headers (web/mod.rs 153-156). A silent local client stalls the depth bridge (depth_bridge.rs 162); image::open runs without limits on one path (lumap-sources local_path.rs 251). Uninstall offers only %APPDATA%\lumap (installer/lumap.iss 230): the widget's signed-in browser profile, logs, updates, temp uploads and the password-store entries stay. No scheduled advisory scan and no ffmpeg advisory tracking (ci.yml 9-14). update-download-size-and-host is parked as later and is worth reopening: the hash comes from the same origin as the unsigned installer. UI/UX: ticking 'on the network' shows who has sent so far with Allow / Block and one switch 'may write on the wall', off; a recording is never started by OSC from the network (decided, D2: only a key or button on this computer or the owner's phone link), so `/record/start` from another machine is refused with an answer; uploads show 'Guests' photos: 1.2 GB, Clear' and clear when the party ends; uninstall lists what it keeps and offers to remove it. Split when taken.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D2 decided: OSC from the network never starts a recording, so there is no 'may record' switch; title and UI sentence changed. Zero-money rule: the updater stays on GitHub Releases; code signing and the host of update-download-size-and-host stay with the owner.

Note (2026-12-22, lane-text): Second reading 2026-12-22 (crew 3's readers; read, not run). Still true at this commit: OSC listens on port 9000 from the first start (`osc_port: 9000`, session settings.rs 659), on this computer only (`osc_lan: false`, 660; `set_osc_port_with_bind`, state/control.rs 335 to 341). One tick, 'Accept messages from other devices on this network' (panels/steps/controllers.rs 22 and 777), binds 0.0.0.0 with no list of senders, and then anybody on the Wi-Fi can GO, stop, black out, and start or stop a recording (`dispatch_control` and `record_control`, state/control.rs 78 and 259). The box's hover names tablets but does not say that everybody else gets in too: the words at the tick are part of this task. The rule about recording has one owner for every way in now, a-recording-starts-only-from-a-person: use its gate here instead of a second check. Dangerous kind (OSC from the network): build it and have a second reviewer.
