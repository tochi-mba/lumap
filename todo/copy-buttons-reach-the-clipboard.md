---
id: copy-buttons-reach-the-clipboard
title: Every *Copy* button puts its text on the computer's clipboard
status: open
priority: 1
area: app
files: [Cargo.toml]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**Why priority 1.** If it is true, every *Copy* button lies, and an invite link is how a phone gets in; the first step is a two-minute check on Windows, and the priority drops if the copy arrives.

**What is true today.** `Cargo.toml` takes eframe with `default-features = false` and lists `accesskit`, `default_fonts`, `wgpu`, `x11` and `wayland`, not `clipboard`. In eframe that feature is what turns on egui-winit's clipboard. About 20 places call `copy_text` (invite links, controllers, recording, the companion, help). Not proved by running: first check on Windows whether a copied link arrives in another program.

**What a person meets.** The person presses *Copy link*, lumap says it is copied, and pasting in a chat gives nothing or what was there before. Pasting text into lumap from another program is likely affected too.

**Done looks like.** The feature is on. Copy from lumap and paste in another program, and the other way round, work on Windows and Linux: written on a try-out card, since a kittest sees only egui's own output. A build check that fails when the feature goes missing again (xtask reading `Cargo.toml` is enough). `cargo deny` stays green with what the feature brings.

**UI/UX.** The words after a press stay ("Copied"), and they are said only when the copy was asked for. A link that lets a phone in is copied by a press only, never by itself. Nothing of this is ever drawn on the projector.

**Owner decision.** none of D1 to D14 binds it; it is a plain fault.

## Docs & ADRs to update

- `docs/reference/troubleshooting.md`; a card in `tryout/`.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
