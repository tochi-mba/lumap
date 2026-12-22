---
id: night-defaults-dim-and-wind-down-ends
title: Night: a new room dims and sleeps by itself, wind-down ends, and there is one set of night hours
status: later
priority: 2
area: ambient
files: []
depends: []
added: 2026-12-22
---
Split on 2026-12-22 into tasks one change can finish each. Nothing is left to do under this id; it is parked so the ids that name it still lead somewhere. Take these instead:

- night-the-clock-does-not-wake-a-sleeper: first, but only once the lead has settled what the morning does, for it and for night-a-restart-does-not-wake-the-room together.
- night-a-hand-set-wind-down-ends: waits for the one above.
- night-when-do-you-sleep: the one question that sets every night feature; waits for the first.
- focus-asks-for-how-long: Focus with an end.
- companion-hush-kept-over-a-restart: hush and *go away* kept over a restart.
- updates-in-the-sleep-hours: the updater.
- dock-sunrise-wake-says-what-it-needs, safety-sources-picked-from-a-list and a-pins-repeat-does-something-or-goes: the smaller finds of the same audit.
- night-path-light-where-you-walk (it was already on the list): which surfaces the Path Light lights.

The defaults at night.rs:72 and night.rs:77 must NOT be flipped to do this: a show file with no `[night_mode]` table loads them, so old shows would start dimming and sleeping by themselves.

Written on 2026-12-22, not built or run: the mended paragraph in docs/ambient/notifications.md and the sign-in words in the *Keep the room running* note. See docs/plans/untested/night-defaults-dim-and-wind-down-ends.md.

## Docs & ADRs to update

- None here: each task above names its own.

Note (2026-12-22, crew4-night): The audit's claims, checked by reading the code at 8f95c5cd, not run. TRUE: a new room never dims or sleeps (lumap-core night.rs:72, :77); a hand-set wind-down never ends (night.rs:165) and is kept over a restart (lumap-session state/ambient_room.rs:725 asserts it); Focus has no end (lumap-core focus.rs:39) and comes back on at open (ambient_room.rs, hydrate_room_extras_from_project); companion hush and go-away are only in memory (state/notify.rs, manners_store); the Path Light's surfaces are stored and never read (state/ambient_night.rs:352); the dock's Sunrise Wake only writes Last Light's wake (state/bedside_dock.rs:182); safety sources are a typed box (steps/ambient/focus.rs:131); notifications.md had a spliced paragraph (79-84); Keep the room running is an HKCU Run key (lumap-sources live_input/startup.rs:17). FALSE OR OVERSTATED: three nights have hours, not five (wind-down, quiet hours, Last Light; Focus and the companion have none, and the dock edits Last Light's); a pin's recurrence is read, it is drawn as a label (lumap-sources widget/memory_pin.rs:283), but nothing found brings a pin back by it; an always-live room does look for and fetch an update when it idles (lumap-app editor/idle.rs), and only installing waits, on purpose (update/flow.rs:170); the guide did say it needs a sign-in (docs/ambient/after-a-restart.md), only the Settings note did not.
