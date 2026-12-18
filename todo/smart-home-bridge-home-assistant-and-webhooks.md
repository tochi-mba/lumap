---
id: smart-home-bridge-home-assistant-and-webhooks
title: Connect room zones, wall buttons and show states to Home Assistant, MQTT or local webhooks
status: open
priority: 2
area: remote
files: [crates/lumap-core/src/project/mod.rs, crates/lumap-session/src/state/control.rs, crates/lumap-app/src/editor/panels/steps/controllers.rs, crates/lumap-app/src/editor/panels/steps/rules_actions.rs]
depends: []
added: 2026-12-17
---
Smart-home tinkerers and Home Assistant users want the room to talk both ways with lights, blinds, and sensors: turning off overhead bulbs when lumap enters Movie/Night mode, dimming real lamps from a bedside wall button, or flashing a quiet wall ripple when the doorbell rings or laundry finishes - without cloud accounts or external brokers.

The plan: Strictly LAN-local inbound + outbound Home Assistant / webhook bridge with secret-safe storage.

**What:** New `crates/lumap-control/src/webhook.rs` supporting:
1. Outbound rule actions: Home Assistant REST service calls (`POST /api/services/...`) or generic local JSON webhooks triggered by lumap zone entry/exit, wall buttons, controller clicks, or cue fires.
2. Inbound triggers: authenticated local HTTP endpoints (`/api/hook/<id>`) mapped into lumap rules, cues, atmosphere shifts, or companion announcements.
3. Security & reliability guardrails: restrict outbound targets to loopback + RFC1918/link-local LAN hosts by default (with explicit opt-in toggle if ever overridden), strict short HTTP timeouts on a background worker so a slow smart hub never stalls the frame loop, and clean bearer-token redaction in UI, exports, and logs.

**Files:** new `crates/lumap-control/src/webhook.rs`, `lumap-core/src/project/mod.rs` (`#[serde(default)]` webhook/HA targets), `lumap-session/src/state/control.rs`, `lumap-app/src/editor/panels/steps/{controllers.rs,rules_actions.rs}`.

**Needs:** Nothing new; fits directly beside MIDI/DMX/OSC rules in `rules_actions.rs`.

**Done when:** Unit tests verify LAN-only host validation (rejecting arbitrary public/metadata IPs), bounded timeout handling on a stalled mock HTTP server, outbound HA payload generation, inbound webhook rule trigger, and token redaction in serialized diagnostics.
