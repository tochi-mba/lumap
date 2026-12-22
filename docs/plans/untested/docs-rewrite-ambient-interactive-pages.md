# Ambient pages rewritten as tasks (docs-rewrite-ambient-interactive-pages)

Written 2026-12-22 from the source. No cargo command was run, and nothing was tried in the app.

## Files changed

- Rewritten in `docs/ambient/`: `room-switch.md`, `atmospheres.md`, `pieces.md`, `day-parts.md`,
  `sound.md`, `notifications.md`, `automations.md`, `presence.md`, `after-a-restart.md`, `power.md`.
  Partly changed: `room-lamp.md`. Not changed: `controller-lamps.md`, which already has the shape.
- New in `docs/ambient/`: `first-evening.md`, `room-behaviors.md`, `last-light.md`, `notice-banner.md`,
  `automation-recipes.md`, `automation-undo.md`, `smart-home.md`, `position-check.md`.
- `docs/nav.json`: the eight new pages. `todo/docs-rewrite-ambient-interactive-pages.md`: what is left.
- `site/docs.html`, `site/docs/` and `site/sitemap.xml` are NOT made again, so they are stale until the lead
  runs `cargo xtask docs`.

## Tests written

None: only Markdown changed. The checks to run, in this order:

- `cargo xtask docs` (then commit what it makes)
- `cargo xtask check-site-docs`
- `cargo xtask check-docs`
- `cargo xtask check-em-dashes`
- `cargo xtask site`
- `cargo test -p lumap-app help_topics` (help links must reach their page and heading)
- `python3 scripts/todo.py check`

A rough Python copy of the label, name, link and heading rules was run by the writer and found nothing at the
end. It is not the gate, it is not in the repository, and it may be more lenient than the gate.

## To check by hand in the app

- Follow `first-evening.md` from an empty show, with a clock beside it: is it five minutes, and does each step
  look as written?
- Build the three recipes in `automation-recipes.md` as written. Do *Try it* and *Keep it* do what it says? Does the
  sunset card keep "At sunrise", and does walking in after more than a minute put the scene up?
- `day-parts.md`: does one piece fade into the next in the last minutes before a part ends?
- `room-behaviors.md`: each card, one after another.

## To check on the real rig

- The doorbell recipe with a real doorbell through Home Assistant.
- Presence: the badge while walking in, sitting still and leaving.
- `position-check.md`: move the projector a little, and then a lot.
- `after-a-restart.md`: restart the computer with the projector off, then turn it on.

## Least sure of

Written from reading, inferred, or kept from the old page without finding it in the source:

- `first-evening.md`: that the first atmosphere on an empty show is "one plain surface over the whole picture".
- `automations.md`: that a rule still holds something after a restart, kept from the old page. The "ten minutes or less" of a missed schedule too.
- `automation-undo.md`: everything about what is left in Undo while live is kept from the old page.
- `smart-home.md`: most of the section about what a show may call, the token's file and who can read it. The labels
  are in the source; the behaviour is kept from the old page.
- `notifications.md`: login codes, 6:00 for *Friends are here*, that only a person turns it off, stars for digits.
  Kept from the old page. "lumap is not an alarm" is new advice.
- `position-check.md`: "the camera has to stand where it stood for the scan" is inferred.
- `presence.md`: "leave a small light on, or raise *Resting brightness*" for Cannot see is advice, not tested.
- `after-a-restart.md`: the note that Windows has to sign in is inferred from "when you sign in".
- `last-light.md`: the behaviour under a show, and with games, is kept from the old page.
- `room-behaviors.md`: "The camera has to see you" for a follower is inferred.
- `sound.md`: how speakers sound and that a sound comes back after the speakers were unplugged, from the old page.
- `power.md`: "rumble is halved" is kept from the old page. Its "at most 15 % when the controller's battery is
  dying" was left out.

Labels that changed since the old pages: *Hold it off* is *Keep the scene off*; the scene's level is *Scene
brightness* on the Ambient workspace; *Re-fit*, *Redesign* and *Ignore* are *Put it back*, *Choose new places* and
*Leave it where it is*; the parts of the day on the Day strip cannot be dragged, as the old page said.

Starter and Studio are still in the code, and "Show technical details" is not. No control on the Ambient cards is
behind either, so no page has a Studio mark.

Sentences to read again when these to-dos land:

- `nobody-means-nobody`: in `presence.md` the badge table, "When the camera drops out", "Empty-room rules" and the
  one camera it uses; in `automations.md` the rows Room empty, Someone comes in and Presence, and the
  sentence under the table about what they need; in `automation-recipes.md` the whole recipe for walking in;
  in `last-light.md` "an empty room brings the evening forward".
- `night-a-restart-does-not-wake-the-room`: in `room-behaviors.md` "Movement, a touch or *Wake room* wakes it in
  about two seconds. A start of lumap wakes it too."; in `after-a-restart.md` the table row "The show"; in
  `room-switch.md` "A sleeping room is quiet" and "In the morning"; in `last-light.md` "It never jumps" and "When a
  show has the wall".
- `rooms-each-room-keeps-its-own`: in `room-switch.md` the section "Kept in the room", above all "There is one such
  scene for each computer"; in `after-a-restart.md` "The scene is safe".
- `parts-of-the-day-cross-over`: in `day-parts.md` "One piece fades into the next in the last minutes before a part
  ends" and the sentence after it.

## Left on the to-do

- The pages in `docs/interactive/`, and `companion.md` and `game-kit.md` in `docs/developers/`.
- Pictures for the Ambient pages, which wait for `docs-screenshots-five-workspaces`.
- The three recipes built once in the app.
- The stale names in `docs/terms.json` and `docs/ordinary-names.txt`.

## Second reading

Read on 2026-12-22 by somebody who did not write it. No cargo command was run and nothing was tried in the app.

What was checked: every changed page against its old text, and its labels, times and behaviour against
`lumap-app`, `lumap-session` and `lumap-core`; the documentation gates by reading `xtask/src/`, and a Python copy of
them. The copy found nothing new. `scripts/todo.py check` and `scripts/check_site.py` pass, but the second reads the
old `site/`.

The eight new pages: the to-do asks for `first-evening.md` and `automation-recipes.md`. The other six are parts moved
out of pages that were too long. No old heading that another page or a help topic links to is gone.

Put right:

- `automation-recipes.md:27`: the doorbell recipe could not work with a real doorbell. The
  card waits for a notification, and a webhook is another trigger. The steps now set WHEN to *Inbound webhook*.
- `automation-recipes.md:19`: the card offers only the first surface.
- `automation-recipes.md:47`: the line with the next run is at the top, not under the card.
- `automation-recipes.md:63`: the exact choice, and that a notice is not asked when it ends.
- `automation-recipes.md:10`, `automation-undo.md:11`, `automations.md:49`: *Try it* is off
  while live, not only while a show runs.
- `automations.md:134`: what a rule holds is kept in the show, so it outlives a restart only when saved.
- `position-check.md:29`: a big slide hides the pieces, and *Leave it where it is* does not bring them back.
- `pieces.md:65`: an atmosphere turns *Adapt to room light* on.
- `last-light.md:69`: the settings are locked while live.
- `room-behaviors.md:21`: the room sleeps only while the wind-down is on.
- `room-behaviors.md:47`: a follower only moves with *Wake on camera motion* on, which the steps did not say.
- `presence.md:20`: which switch the badge is beside. `presence.md:30`: a scene with no clock.
- `notifications.md:90`: *Safety alert sources* shows with Focus off, so turning it on was a needless step
  that also softens alerts.
- `smart-home.md:11`: the URL needs the phone remote. `smart-home.md:93`: a wrong secret is not
  shown in lumap.

Privacy and safety sentences that the rewrite had dropped, put back shorter: in `notifications.md` the two minutes
after a code, what the app list holds, the twelve hours, Windows' own do-not-disturb, words such as "fire", and an older show's
list; in `notice-banner.md` that a phone gets a login code whole; in `smart-home.md` the blocked cloud addresses, what
a yes covers, the check before going live, a phone that can only say no, a token held but not used, and a home address
kept on this computer; in `room-switch.md` that nothing is a safety source until listed, and that such an alert wakes the room.

Settled from the source, of what the writer was least sure of: one plain surface on an empty show; a missed schedule; no
undo steps while live but for an atmosphere; 6:00 and twelve hours for *Friends are here*; stars in a safety alert; the two
minutes after a code; the camera that must not move; rumble halved; games counted for two minutes. No control adds the Path Light rule.

Not decided:

- How speakers sound was not followed to the end in the source.
- `automations.md` and `room-switch.md` are a little over the 1,200 words the to-do asks for.
- In the app: after *Leave it where it is* the pieces stay hidden. That may be a fault rather than a choice.
- In the app: only tests call `feed_follower_position`, so a follower goes by presence alone, and *Stay before switching*
  seems to do nothing. The page no longer promises it.

For the lead, to take together with the sentence "Older guides call these" in `position-check.md`: line 168 of
`docs/terms.json` (`Re-fit`) and line 908 of `docs/ordinary-names.txt` (`Ignore`). With only the sentence gone the copy of
the gate complains of exactly those two. `Redesign`, line 169 of `docs/terms.json`, stays in use in `docs/rig/alignment.md`, but
the button it describes is now *Choose new places*.

Tests: there are none in this change, so none can fail without it.

Verdict: ready for the lane, once `cargo xtask docs` has been run.
