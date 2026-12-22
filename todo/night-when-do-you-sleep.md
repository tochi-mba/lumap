---
id: night-when-do-you-sleep
title: One question, *When do you sleep?*, sets the hours of every night feature
status: open
priority: 2
area: ambient
files: [crates/lumap-app/src/editor/panels/settings.rs, crates/lumap-session/src/state/quiet.rs, crates/lumap-core/src/quiet.rs, crates/lumap-core/src/last_light.rs, crates/lumap-core/src/night.rs]
depends: [night-the-clock-does-not-wake-a-sleeper]
added: 2026-12-22
---
Split out of night-defaults-dim-and-wind-down-ends on 2026-12-22; checked against the code at 8f95c5cd by reading, nothing was run.

**Light and people.** The answer dims the room and puts it to sleep: built, tested and read by a second agent before it lands, never written first (docs/plans/untested/README.md).

**What is true today.** A new room never dims or sleeps until somebody finds the settings, and the sleep time is inside a closed header. Three features keep hours of their own: the wind-down (`start_hour`, `end_hour`, 21 to 7), the quiet hours (`from`, `to`, 23:00 to 7:00, on by default) and Last Light (`bedtime`, `wake_me`). Focus and the companion have none (the companion goes by `night_status().active`), and the bedside dock writes Last Light's wake.

**Wanted.** The first time a room is kept running (Settings, *Keep the room running*), one question, *When do you sleep?*, with 23:00 to 7:00 filled in. The answer sets all three at once (Last Light's wake only as the cautions say) through `edit_night_mode`, `edit_quiet_hours` and `LastLightConfig`; each can still be changed in its own place. A new module in lumap-session can hold it with no line in night.rs or ambient_night.rs, which the first crew held on 2026-12-22.

**Cautions.**
- Never brighter than today. The wind-down starts at 21:00, so where its schedule is already on, taking 23:00 would brighten 21:00 to 23:00: keep the earlier start. The same goes for its end, and for quiet hours that are already on: never a later start or an earlier end.
- Last Light can get brighter too. With no `wake_me` it stays dark until sunrise or 08:00, whichever is later (last_light/plan.rs, `night_without_wake`); setting `wake_me` to 7:00 brings light from 6:30. A bedtime of *Real sunset* or an earlier one, replaced by 23:00, keeps the light on longer. So keep an earlier bedtime, and leave `wake_me` alone unless the question says in words that light comes at that time.
- The wind-down keeps whole hours, the other two hours and minutes: say what 22:30 becomes, and round towards darker.
- It lands after the morning is settled (night-the-clock-does-not-wake-a-sleeper), or every room that answers wakes to full light in two seconds at 7:00.
- The answer has to choose a stillness time too (0 is never sleep). No number is decided.

**Done looks like.** A UI test ticks *Keep the room running*, answers the one question, and finds the wind-down schedule on, the sleep time set, the wind-down and quiet hours following it, and Last Light's bedtime at 23:00. A second test has the schedule on from 21:00, answers 23:00, and finds 21:00 kept. A person who closes the question has every setting as it was, and it does not come back by itself.

**UI/UX.** One line and two times, on the laptop only, never on the wall. Every field has an accessible name.

**Do not flip the defaults.** `schedule_enabled: false` (night.rs:72) and `sleep_after_minutes: 0` (night.rs:77) must stay. A show file with no `[night_mode]` table loads `Default`, and default settings are left out when saving, so flipping them would make old shows start dimming and sleeping by themselves.

## Docs & ADRs to update

- `docs/ambient/day-parts.md`, `docs/ambient/after-a-restart.md`.
- `docs/terms.json` and `docs/ordinary-names.txt` for the new words on screen.
- `CHANGELOG.md`, and `docs/reference/whats-new/0-16.md` under 0.16.1.
