---
id: osc-on-the-network-asks-who
title: OSC on the network: only senders the owner allowed, and wall text needs its own yes
status: open
priority: 1
area: security
files: [crates/lumap-control/src/lib.rs, crates/lumap-session/src/state/osc_queue.rs, crates/lumap-session/src/settings.rs]
depends: []
added: 2026-12-22
---
What is left of the security audit of 2026-12-22 about OSC. The dangerous kind: a second agent
reviews it, and it is built and tested before it lands.

Written already, not run (docs/plans/untested/osc-on-the-network-asks-who.md): OSC never starts
a recording, from this computer or another, and says why; a frame runs at most eight of GO, Back,
resume and seek, with Blackout first and outside that. A stop or pause runs in the frame it
arrives and drops every GO, Back and resume before it that has not run.

What is true today, by reading. OSC listens on this computer only until *Accept messages from
other devices on this network* is ticked (`osc_lan` in `lumap-session/src/settings.rs`,
`set_osc_port_with_bind` in `state/control.rs`). Ticked, any device on the Wi-Fi can black out,
GO, move every value and put words on the wall (`/notify`, the text of a source), and nobody is
told who. The server knows the sender (`recv_from` in `lumap-control/src/lib.rs`) and throws it
away, so the queue cannot tell one device from another.

Still to do, in this order, each a change of its own:

1. **Who is sending.** The server hands over the sender's address with each message. The OSC card
   lists who has sent since lumap started: the address, how many, when last, the newest refusal.
   At most 32 are kept, the quietest let go. No new setting.
2. **Only who was allowed.** Settings of this computer, never the show file: a list of
   `{ address, name, may_write }`, empty at first, and emptied by `settings_cautious.rs` when it
   cannot be read. This computer is always allowed. A message from any other address that is not
   in the list is counted, not run and not queued (so a stranger cannot fill the queue), and the
   card shows the device with **Allow** and **Block**. Refusals of strangers must not push the
   owner's own controller's refusals off the status line.
   To decide first:
   - an update must not silence a tablet that works today in the middle of a show: ask once
     before going live for whoever is sending, or allow who sent in the first minute?
   - does a Blackout from a device not allowed yet work? Proposed: no, like the rest.
   - addresses change (DHCP): a tablet that comes back with a new one asks again.
   Say in the guide that UDP senders can be forged on the same network: the list keeps out
   mistakes and curious guests, not somebody who sets out to pretend.
3. **Words on the wall need their own yes.** One switch for each allowed device, *May write on
   the wall*, off: without it `/notify`, `/notify/<topic>` and every value that is text shown on
   the wall are refused with a sentence. Take the addresses from one function beside
   `owner_only_address`, with a test that every text address in `OSC_ADDRESSES` is in it.
4. **A switch for this computer's own controllers.** OSC may not start a recording from this
   computer either, for now: the queue does not know who sent a message. Somebody who starts one
   from a Stream Deck through Bitfocus Companion lost that button (a MIDI button, `R` and the phone
   remote still work). Once 1 is there, a message from this computer can be told apart: *Programs on
   this computer may start a recording*, off, in Settings and never in the show file. A program is
   not a person (D2, D12), so ask the lead before writing it. From the network: never.

The other ways to start a recording without a person, a rule that an OSC message sets off among
them, are `a-recording-starts-only-from-a-person`.

Tests go through the real UDP server. Loopback is always allowed, so the check itself takes an
address and is tested with one that is not this computer's.

The rest of the audit is on the list by itself: `phone-uploads-have-a-limit`,
`phone-remote-page-headers`, `uninstall-says-what-it-keeps`, `small-doors-have-limits`,
`advisories-are-checked-on-a-schedule` and `update-download-size-and-host`.

## Docs & ADRs to update

- User documentation pages: `docs/perform/control.md`, `docs/reference/troubleshooting.md`.
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D2 decided: OSC from the network never starts a recording, so there is no 'may record' switch; title and UI sentence changed. Zero-money rule: the updater stays on GitHub Releases; code signing and the host of update-download-size-and-host stay with the owner.

Note (2026-12-22, worktree-agent-aaf1aa1de2ffaefd1): Decision D2 (owner-decisions-2026-12-22: a recording starts only from a person) was broken until this change, confirmed by reading: run_osc (state/osc_queue.rs) -> handle_control -> record_control (state/control.rs) set record_ask for /record/start, /record/toggle and /record/active 1 from any OSC message, and record/app.rs ran it as By::Hand. OSC is refused there now.

Note (2026-12-22, worktree-agent-aaf1aa1de2ffaefd1): Written 2026-12-22, not built or run: see docs/plans/untested/osc-on-the-network-asks-who.md

Note (2026-12-22, worktree-agent-aaf1aa1de2ffaefd1): Last reading, for a later change: urgency() in state/osc_queue.rs copies every waiting text value several times a frame (work out 'pressed' only for /cue/pause); the OSC server's channel has no bound between frames; a refused pause still drops the GOs before it, and only the log says so. See 'The last reading' in the untested file.
