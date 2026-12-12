---
id: overhaul-p0-security-trust-updater
title: Add Phone Remote QR auth, harden OSC/Lab/Updater/Recovery, and fix ISS PATH removal
status: open
priority: 1
area: security
files: [crates/lumap-control/src/web/mod.rs, crates/lumap-control/src/lab/server.rs, crates/lumap-control/src/mcp.rs, crates/lumap-app/src/main.rs, crates/lumap-app/src/settings.rs, crates/lumap-app/src/recover.rs, crates/lumap-app/src/watchdog.rs, crates/lumap-app/src/update/worker.rs, crates/lumap-app/src/update/offer.rs, installer/lumap.iss]
depends: []
added: 2026-12-12
---
Close critical LAN exposure, crash-recovery, auto-updater, and installer defects.

What & Why:
- Phone Remote (`web/mod.rs:398-420,561`) binds `0.0.0.0` with zero authentication; `frame.rs:73-83` lets phone approvals bypass `allow_photos` consent; `mcp.rs:525` & `main.rs:183` default `mcp-companion --remote` to `9001` instead of `8080`.
- OSC binds `0.0.0.0:9000` on every launch without auth (`settings.rs:291`, `lumap-control/src/lib.rs:321` omits `SO_EXCLUSIVEADDRUSE` on Windows); startup bind errors are swallowed in `log::warn!`.
- `LabServer` (`lab/server.rs:239-263`) uses `RandomState` for tokens, omits `0600` Unix perms and `Drop` removal of `session.json`, and shares a 4-worker pool that can stall `/lab/ping`; `lab_progress.rs:29-41` Stop ignores `Wait::Scan`/`Act`/`Beacon`.
- Auto-updater (`update/worker.rs:113,123`, `offer.rs:93,279`) allocates ~200-400 MB RAM hashing full installers into `Vec<u8>`, skips install-time SHA-256 re-verification & filename sanitization, and downloads Windows `.exe`s on macOS/Linux.
- `Settings::save_to` (`settings.rs:352`) is non-atomic; untitled shows have 0 autosave; `recover::graphics()` (`recover.rs:56-60`) ignores `egui_wgpu`/`lumap-render`; `RestorePlan` (`startup.rs:132-185`) is dead; `Watchdog::drop` (`watchdog.rs:92-99`) blocks exit up to 7.5s and lacks retry caps; `installer/lumap.iss:164` passes index 0 on 1-based Pascal `Delete` when removing the first `PATH` item.

Changes:
1. Add per-session QR token + 6-digit PIN cookie auth (`HttpOnly; SameSite=Strict`) to `RemoteServer`, enforce `allow_photos` on phone approvals, and fix `mcp-companion` default port `9001 -> 8080`.
2. Default OSC to loopback or explicit opt-in LAN with `SO_EXCLUSIVEADDRUSE` and UI bind-error reporting; harden `LabServer` (`getrandom` token, `0600` perms, `Drop` cleanup, non-blocking `/lab/ping`, Stop for all `Wait` variants).
3. Stream SHA-256 in O(1) RAM, sanitize `installer_name`, store/re-verify digest on install, OS-gate installer downloads, make `Settings::save_to` atomic, add untitled draft autosave, expand `recover::graphics()`, wire `RestorePlan`, fix `Watchdog` with `Condvar` + retry cap, and fix `EnvRemovePath` split/filter in `lumap.iss`.

Done looks like:
- Tests for Phone Remote `401`/PIN-pair cookie flow, `allow_photos` enforcement, `LabServer` session cleanup + ping under load, streaming SHA-256 + `Pending` re-verify, Condvar fast watchdog drop, and atomic `Settings` save.
