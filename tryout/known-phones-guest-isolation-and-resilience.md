---
id: known-phones-guest-isolation-and-resilience
title: Known phones, guest invite isolation, tap feedback, firewall help, and server resilience
status: untested
priority: 1
area: remote
gear: [phone]
session: phone-remote-sofa
todos: [remote-knows-each-phone, remote-guest-link-stays-a-guest, remote-cannot-be-hung, remote-taps-land-and-say-so, remote-my-phone-cant-open-it]
added: 2026-12-18
last_tested: ""
---

## Setup

- Start lumap on the laptop and open the **Controllers / Phone Remote** panel.
- Have two phones on the same LAN (or one phone + a private browser tab to act as a Guest).
- Note the HTTPS QR code and the plain HTTP fallback link below it.

## Steps to try

1. Pair Phone A as an owner/known phone (`lumap_phone` cookie) using the 2-digit **Allow** confirmation; check its name and active status in the Known Phones list.
2. Create a 10-minute (or *Until I close it*) **Guest** invite link and open it on Phone B; verify Phone B is restricted to Guest controls and cannot elevate to Full/Owner settings or see private owner routes.
3. Tap several non-slider controls on Phone A (such as Blackout, Pause, or scene toggles) and watch the status feedback: `"sent"` until acknowledged, `aria-pressed` sync, and clear `"lumap is busy"` warning if held/slow.
4. Click **Remove** on Phone B (or **Party's over**) and confirm Phone B immediately receives SSE `event: bye` and loses access.
5. Open **"My phone can't open it"** in Controllers and review the LAN interface summary, Windows Private-network firewall check, and Mobile Hotspot shortcut.

## What good looks like

- Known phones persist across page reloads without re-prompting, while Guest links stay strictly sandboxed and expire cleanly on revocation.
- Taps give immediate visual confirmation (`sent` -> landed) and never silently drop.
- No PIN or invite secret leaks into hover tooltips or Guest DOM elements.

## Edge cases to poke

- Open a slow/stalled upload or idle SSE connection from a second client while tapping controls on Phone A to confirm the server cannot be hung.
- Enter wrong PINs repeatedly to verify PIN backoff and isolated guest pairing rate limits.
- Test reloading the Phone Remote page mid-show when the lamp is absent (lamp UI stays cleanly hidden).
