---
id: make-my-room-a-show
title: One call, or one button: make this room a show
status: open
priority: 2
area: lab
files: [crates/lumap-session/src/assistant_tools.rs, docs/developers/lab.md]
depends: [every-surface-knows-its-part]
added: 2026-12-15
---

The plan: One call: make this room a show.

What: `POST /lab/make_room_show {"projector": "wall", "mood": "calm", "minutes": 5}` scans, maps
the things found, proves and corrects them, designs, checks glare, saves and hands back pictures.
The same job is a button, **Make my room a show**, and a tool for the Co-Pilot. Why the user would
notice: one sentence to the assistant, or one press, ends with a show that fits the furniture.
How: a job with six stages over code that exists: preflight (window open, camera awake, dark
enough) -> scan -> take the found surfaces whose `score` is good, which are not `shallow` and not
inside another; map each with `outline_surface` from its outline, up to eight -> `align_check`
with `auto` -> `balance_levels`, then scenes from the mood words (`design_from_prompt` in
`assistant_tools.rs`), or `make_show` when there are songs -> a photo per scene and the sheet of
`proof-sheet`. It answers at once with `{"job": 7}`; `GET /lab/job/7` gives the stage, a sentence,
a share done and what it decided ("left out the mirror: light grazes it"). Each stage can be asked
alone or skipped (`"from": "map"`). What fails leaves the stages before it saved, and one undo
step takes the whole thing back. Files: a new `crates/lumap-app/src/editor/lab/room_show.rs` with
a pure planner in `crates/lumap-core` (which found surfaces to keep, in what order, with tests),
`crates/lumap-control/src/lab/routes/`, the scan sheet's done page, `docs/developers/lab.md`, and a much
shorter `SKILL.md`. Needs: `lab-never-locks-itself-out`, and `proof-sheet` for the pictures. Risk
and fallback: a poor scan makes poor surfaces: anything whose check stays over 4 camera pixels is
dropped and named, and with none left it offers one straight screen. Done when: with the made-up
room used by the scan tests, one call ends with three or more surfaces within 2 pixels and cues
that run; on the rig a fresh show takes one call and under ten minutes. Size: large. Value 5. Sure
4.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/developers/lab.md` -- local HTTP /lab routes and automation contracts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
