---
id: prove-what-was-written-first
title: Prove what was written first: every change in docs/plans/untested reaches 'tests pass', then the rig
status: open
priority: 1
area: tests
files: [docs/plans/untested/README.md]
depends: []
added: 2026-12-22
---
Owner 2026-12-22: 'write as much code as we can ... make a list of everything we need to test and then do it at the end, and if stuff needs to retweak then it can, and we keep going like that', and, with a research review of AI-written software attached: 'make sure everything is still perfect, don't fall for vibe coding traps'. docs/plans/untested/README.md is the rule that holds both: writers do not wait on builds; each machine keeps a proving lane that compiles, tests and reviews what was written; the dangerous kinds of work (light and people, Blackout, saving, secrets and doors, installer and updater, the CI gate) are never written-first. This task is the proving: for every file in docs/plans/untested/, run the commands it names, paste each summary line into the table in the README, fix what fails or send it back to a writer, have a second agent review it, and when it stands at 'tests pass' and 'reviewed' delete its file, close its to-do if nothing is left, and move its hand and rig checks into a try-out sheet under tryout/. UI/UX: none of its own; what it protects is that nothing reaches the owner as 'done' that was never run. Done: the folder holds only the README, its table is empty, cargo xtask ci passes on the branch, and CI on the pull request is green on Linux, Windows and macOS.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
