---
id: make-my-room-a-show
title: One call, or one button: make this room a show
status: open
priority: 2
area: lab
files: [crates/lumap-session/src/assistant_tools.rs, docs/developers/lab.md]
depends: [every-surface-knows-its-part, the-room-appears-already-mapped]
added: 2026-12-15
---
The plan: One call: make this room a show.

What: `POST /lab/make_room_show {"projector": "wall", "mood": "calm", "minutes": 5}` scans, maps
the things found, proves and corrects them, designs, checks glare, saves and hands back pictures.
The same job is a button, **Make my room a show**, and a tool for the Co-Pilot. Why the user would
notice: one sentence to the assistant, or one press, ends with a show that fits the furniture.
How: a job with six stages over code that exists: preflight (window open, camera awake, dark
enough) -> scan -> take the surfaces from the list of the-room-appears-already-mapped, the ones it calls *Sure* (its trust
words, never the finder's `score`, which is about size and flatness), as many as that list offers; map
each with `outline_surface` from its outline -> `align_check`
with `auto` -> `balance_levels`, then scenes from the mood words (`design_from_prompt` in
`assistant_tools.rs`), or `make_show` when there are songs -> a photo per scene and the sheet of
`proof-sheet`. It answers at once with `{"job": 7}`; `GET /lab/job/7` gives the stage, a sentence,
a share done and what it decided ("left out the mirror: light grazes it"). Each stage can be asked
alone or skipped (`"from": "map"`). What fails leaves the stages before it saved, and one undo
step takes the whole thing back. The lab and the CLI may run it unattended; in the app, the design is a
card with Keep / Undo like every Co-Pilot change set (copilot-first-use-errors-and-memory). Files: a new `crates/lumap-app/src/editor/lab/room_show.rs` with
a pure planner in `crates/lumap-core` (which found surfaces to keep, in what order, with tests),
`crates/lumap-control/src/lab/routes/`, the scan sheet's done page, `docs/developers/lab.md`, and a much
shorter `SKILL.md`. Needs: `lab-never-locks-itself-out` (not on the list: done or renamed), and `proof-sheet` (not on the list: done or renamed) for the pictures. Risk
and fallback: a poor scan makes poor surfaces: anything whose check stays over the closeness the-room-appears-already-mapped sets (1 camera pixel) is
not *Sure*, is dropped and named, and with none left it offers one straight screen. Done when: with the made-up
room used by the scan tests, one call ends with three or more surfaces within that closeness and cues
that run; on the rig a fresh show takes one call and under ten minutes. Size: large. Value 5. Sure
4.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done, split; read from the code, not run)

As the code stands. Not built: grep for `make_room_show` and "Make my room a show" in
`crates/` finds nothing. What it joins is there: the lab's actions `outline_surface`,
`align_check` and `balance_levels` (`crates/lumap-control/src/lab/actions.rs`, run by
`crates/lumap-app/src/editor/lab/act.rs`), `design_from_prompt` in
`crates/lumap-session/src/assistant_tools.rs`, `make_show` in
`crates/lumap-session/src/state/music.rs`. The lab's routes are in
`crates/lumap-control/src/lab/routes/`, not under `lumap-app`. `lab-never-locks-itself-out`
and `proof-sheet` are no longer on the list (done or renamed: check what they left).

UI/UX for the button.
- Where: the scan's done page (`crates/lumap-app/src/editor/panels/scan/done.rs`) and the
  welcome screen, as one primary button, "Make my room a show". Decide with the owner how it
  sits beside "Light up my wall" (`crates/lumap-app/src/editor/panels/first_light/`), which
  is the newcomer's first button today: two big buttons that sound alike will confuse.
- Before it starts, one question in plain words: "What mood?" (calm, party, cosy, or type a
  few words) and "How long?" (5 minutes). Then it runs with no more questions.
- While it runs: one line that says the stage in a person's words ("Looking at the room",
  "Finding your furniture", "Checking the fit", "Choosing the pictures", "Taking photos"), a
  share done, and "Stop". Stopping keeps what the finished stages made.
- When it ends: the pictures it took, a sentence for each thing it decided ("Left out the
  mirror: the light grazes it"), and two buttons, "Play it" and "Undo all of it". One undo
  step takes the whole job back, as the to-do says.
- Failures, each with a next step: no projector window ("Open the projector first" with the
  button); camera asleep ("Wake the camera"); room too bright ("Too bright to scan. Draw the
  curtains, or scan in the evening."); nothing fitted ("lumap could not fit anything in this
  room. It made one straight screen instead.").
- It never starts during a show, and it puts only scan patterns and content on the projector.
  Blackout stops it.
- Every button has a spoken name; the stage is text, not a bar alone.
- The expert's way: `POST /lab/make_room_show`, `GET /lab/job/<n>` and the Co-Pilot's tool.
- Phone remote: nothing in this change.
- Words to update: `docs/developers/lab.md`, `docs/get-started/` where the first show is
  told, `.claude/skills/lumap-show/SKILL.md` made shorter, `CHANGELOG.md`.

This spends minutes of the projector and writes a person's show, so it gets a reviewer who
did not write it.

Done looks like: the planner's unit tests in `lumap-core`; an HTTP test posts the route
against the made-up room of the scan tests and polls the job to three or more surfaces within
2 pixels and cues that run; a UI test presses the button with the fake camera and reaches
"Play it", then "Undo all of it" leaves the show as it was; a failing stage leaves the earlier
ones saved. "On the rig in under ten minutes" is a card in `tryout/`.

Split when taken (the to-do says large).
1. The pure planner in `lumap-core`: which found surfaces to keep and in what order.
2. The job and the two routes, each stage askable alone.
3. The button, its progress line and its end page.
4. The Co-Pilot's tool and the shorter skill.

## Docs & ADRs to update

- User documentation pages:
  - `docs/developers/lab.md` -- local HTTP /lab routes and automation contracts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C19 and C20: the in-app path shows the Keep / Undo card (only the lab and CLI run unattended); the surfaces, their trust (Sure / Check this / Guess, never the finder's score), how many and how close come from the-room-appears-already-mapped (added to depends) instead of 'score is good, up to eight, 4 px, 2 px'.
