---
id: bedside-dock-winddown-focus-and-pins
title: Bedside Nightstand Dock, Wind-down, Focus/Quiet Hours, Wall Buttons, Pins, and Home Assistant
status: untested
priority: 2
area: ambient
gear: [projector, phone, home-assistant]
session: overnight-ambient
todos: [bedside-nightstand-dock-and-path-light, projector-friendly-night-and-sleep-winddown, adaptive-ambient-focus-and-quiet-hours, wall-action-buttons-and-bedside-controls, spatial-memory-pins, smart-home-bridge-home-assistant-and-webhooks]
added: 2026-12-18
last_tested: ""
---

## Setup

- Connect the projector in a dark bedroom/living room setup, open `/dock` on a bedside phone (OLED screen ideal), and optionally have a Home Assistant instance or local test webhook server on the LAN.

## Steps to try

1. Open `/dock` (**Nightstand Dock**) on the phone: check pure `#000000` zero-blue OLED glyphs, 4 giant thumb quadrants, the accidental-tap **Blackout** hold/confirm guard, **Path Light** (60-second floor glow + `night_standup_path_light` preset), and Sunrise Wake fractional slider sync.
2. Enable **Evening wind-down** and test warm amber shift, **Max brightness ceiling**, stillness sleep, and soft floor sliver.
3. Toggle **Focus / Do Not Disturb** from Desktop and Phone Remote: verify followers freeze, companion/clock chimes mute, and only a calm corner alert dot remains.
4. Place a **Wall Action Button** (anti-bounce bedside/doorway trigger) and a **Memory Pin** with a short 1-minute timer; watch **Wall notes** countdowns on the Phone Remote and due chime.
5. In **Automations / Smart Home**, click **+ Add Home Assistant** (or add a LAN webhook), run **Test connection**, trigger an inbound `POST /api/hook/<id>` with Bearer secret, and run a *Call webhook / Home Assistant* action.

## What good looks like

- `/dock` emits near-zero screen glare in a dark room, responds cleanly to sleepy thumb taps, and prevents accidental full-room Blackout on a single brush.
- **Evening wind-down** and **Max brightness ceiling** keep projected light comfortable for eyes without sudden white pops.
- Memory Pin timers count down in sync across wall and Phone Remote, and Home Assistant/webhook actions execute reliably while blocking SSRF/cloud-metadata URLs.

## Edge cases to poke

- Try adding a cloud-metadata IP (`169.254.169.254`) or loopback restriction target in the webhook bridge and verify the SSRF guard rejects it cleanly.
- Tap a **Wall Action Button** twice rapidly to verify anti-bounce prevents double-toggling lights.
- Let a Memory Pin timer expire while **Focus / Do Not Disturb** is active and verify audio stays muted while the calm alert indicator updates.
