# newcomer-reaches-first-light: the guide leads a new person to Light up my wall, and says what to do when it goes wrong

The documents half only. No code was changed, nothing was built and nothing was run in the app.

## Files changed

- `docs/get-started/first-light.md`: what **Not now** does, which display is named, where help is.
- `docs/get-started/window.md`: the welcome screen leads with Light up my wall; "Built-in help" says
  what `F1`, `?` and the help links do today.
- `docs/get-started/top-bar.md`: two labels of the output pill that no longer exist.
- `docs/reference/troubleshooting.md`: new entries (first light, party, notifications, quiet hours,
  companion), nine missing go-live lines, two dead labels.
- `docs/ordinary-names.txt`: `Show on wall` taken out, because no page says it now and the check
  refuses an entry that nothing uses.
- `CHANGELOG.md`, `todo/newcomer-reaches-first-light.md`,
  `todo/notifications-page-has-a-paragraph-twice.md` (a fault seen on the way).

What the lane must do, in this order: `cargo xtask docs` (it makes `site/docs.html`, `site/docs/` and
`site/sitemap.xml`; commit them), then `cargo xtask check-docs`, then `cargo xtask check-site-docs`.

The labels the changed text names, and where each is in the code. `E` is
`crates/lumap-app/src/editor`, `S` is `crates/lumap-session/src`, `W` is
`E/panels/first_light/words.rs`.

| Label | Where |
|---|---|
| Light up my wall / Go on lighting up my wall / Not now | `W` 10, 12, 14 |
| I need help / Go on without a camera / Look again | `W` 18, 20, 22 |
| Save it somewhere else | `W` 28 |
| The projector is gone / Plug in your projector | `W` 74, 84 |
| Try another display / Is your wall glowing? / No light on my wall | `W` 78, 91, 95 |
| Let lumap see your wall / Look for a camera again | `W` 160, 171 |
| The camera does not see the light / That did not work | `W` 112, 122 |
| Turn the camera a little / Good enough / The camera is not ready | `W` 191, 195, 199 |
| Start from the demo / One projector only | `E/panels/start.rs` 35, 37 |
| Practice wall | `E/panels/show_mode.rs` 134, `E/panels/output_pill.rs` 371 |
| Turn the wall off / Turn the wall on | `E/panels/output_pill.rs` 306, 310 |
| Help for this | `E/panels/param_menu.rs` 34 |
| Help, Documentation, Troubleshooting, Show keyboard shortcuts | `E/panels/shell.rs` 692, 708, 720, 730 |
| Copy link | `E/help_topics.rs` 481 |
| Party now / Whatever is playing / Use the whole wall for now / Show the guests' code | `E/party.rs` 25, 27, 33, 45 |
| lumap does not know your room yet / Scan my room | `E/party.rs` 777, 787 |
| No projector found. / Songs need ffmpeg and ffplay, ... | `E/party.rs` 685, 734 |
| Friends are here / What each app may show... / Got it | `E/panels/steps/ambient/notices.rs` 16, 18, 78 |
| Quiet until 7:00 / Lift it for tonight / Quiet hours / Quiet from / Quiet to | `E/panels/steps/ambient/quiet.rs` 26, 50, 81, 87, 88 |
| Evening wind-down | `E/panels/steps/ambient/night.rs` 22 |
| Enable AI Companion / Pause during running shows | `E/panels/steps/companion_ui.rs` 57, 703 |
| Yes, do it / No, leave it | `E/panels/steps/companion_tell_ui.rs` 13, 15 |
| Answer now, Scan again, Cut the bars again, Open Design, Open Control, Open Settings | `S/state/readiness.rs`, `Fix::label` |
| This show waits for your say on ... | `S/state/private_here.rs` 454 |
| The room scan of ... is missing. | `S/state/readiness.rs`, `scan_missing` |
| ... so the scan does not fit | `S/scan/reorient.rs` 47 to 56 |
| On the wall, ... | `S/state/wall_check.rs` 171 |
| Waiting for the camera - wake the phone and open its camera app | `S/lab/warm.rs` 21 |
| The ambient sound needs ffplay ... / ... no MIDI port is open / uncovered, guests will see it / Cover | `S/state/live_checks.rs` 185, 66, 43, 296 |
| lumap is drawing without a graphics card | `E/flight.rs` 202 |

Pictures: none added. The ones on disk show the older editor. Named on
`docs-screenshots-five-workspaces` with the tutorial's.

## Tests written (name, and the exact command that runs them)

None: Markdown only. The checks are the three commands above. A hand-written copy of the label, name,
link and long-dash rules was run over the four pages while writing; it is not the real check.

## To check by hand in the app

1. Welcome screen, `F1`: the shortcuts list opens, and `F1` closes it.
2. Light up my wall, `F1` on any page: the tips open.
3. Light up my wall, pick a picture, **Not now**: the wall goes dark and the welcome screen offers to go
   on with the open show.
4. The output pill: the button says **Turn the wall on**, then **Turn the wall off**.

## To check on the real rig

- The first light page with the cable out, with the projector duplicated, and with the lens cap on:
  each row of the new table names a page that comes.
- A guest phone and **Show the guests' code**.

## Least sure of (...)

- "It should be the projector and not the screen you are reading." The page used to say lumap never
  lights its own display. When lumap cannot tell which display it is on it takes the first one as its
  own, so the promise is not certain.
- "The `?` on some of the cards": nine cards have help in `help_topics.rs`; not each was opened.
- "Rest the pointer on the button for any other reason" (Party now greyed out): read from
  `party_refused`, the hover not seen.
- The party's look waiting after 20 quiet seconds, "protects its sound", and the companion's one minute
  come from the existing guide pages, not re-read in the code.
- The order of "likeliest" causes for a missing notification is a judgement.

## Left on the to-do

The welcome link's target, F1, terms and card help, "Why?" on errors and its check: see
`todo/newcomer-reaches-first-light.md`.

## Second reading 2026-12-22

By a reader who did not write it. Read against the code at the base of the change; nothing was built
or run.

Checked: every label the changed text names, where the page says it is, each added row and entry, and
the claims under "Least sure of". The names, links, headings, banned words and long dashes went through a
hand-written copy of the rules of `check-docs` and `check-site-docs`. It is not the real check.

False, and changed:

- first-light.md, Light: "it should be the projector" left out what lumap does. It leaves out the display
  its own window is on, names the other one when there is one, asks when there are more, and takes the
  first display as its own when Windows does not say (`free_displays_excluding`). The page says that now.
- first-light.md: **Go on lighting up my wall** is offered only once a picture is on the wall and saved;
  the show that comes back after **Not now** is the saved one, or the demo.
- first-light.md and troubleshooting.md: **Good enough**, **Try another display** and **Look again** are
  not always there. "The camera is not ready" has only **Go on without a camera**.
- troubleshooting.md: **What each app may show...** is not in reach of everybody. The entry sends the
  reader to the *Notifications* card in Ambient.
- top-bar.md: *Simulated wall* and **Wall Sim** are both **Practice wall** on the screen. They were wrong
  before this change.
- `docs/ordinary-names.txt`: taking out `Show on wall` was right. `Extend` had to go too, for the same
  reason: no page sets it in italics now, and `check-site-docs` would have refused it.
- window.md: "it is the first card" read as if it meant Your first show. The sentences changed places.

Confirmed in the code: `F1` and `?` as window.md has them; the party's 20 quiet seconds and 20 seconds of
code, the line about protected sound, and the reasons in `party_refused`; the companion's one minute; the
quiet hours; Friends are here until 6:00; each added go-live line and its button. Nothing on the pages
describes work that has not landed.

Not confirmed: the order of the likeliest causes for a missing notification, which is a judgement; that
each page of first light comes with the cable out, the projector duplicated or the lens cap on; and a
guest's phone. Seen and left alone: wall-sim.md and go-live.md still call the button **Wall Sim**.
