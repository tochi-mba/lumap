---
id: release-needs-a-person
title: A release goes out only when the owner says so
status: open
priority: 1
area: release
files: [.github/workflows/ci.yml, .github/workflows/release.yml, .github/workflows/pages.yml]
depends: []
added: 2026-12-20
---
Written 2026-12-22, not yet run on GitHub: the publish job in `ci.yml` runs only in a run started
by hand on main with the version typed in, waits on the `release` environment, is not cancelled
by a newer run, and refuses a wrong version or one whose release or tag exists. CONTRIBUTING.md
"Releasing" and CLAUDE.md say so. main is protected since 2026-12-20 (pull request and Lumap CI).

What is left:

1. The owner's, in the repository's settings (steps in owner-decisions-2026-12-22): make the
   `release` environment with the owner as required reviewer. Then watch one release wait for
   approval, and check the updater finds it and its `.sha256`.
2. Before anything else, the owner deletes the seven old runs that could still publish by themselves (listed in
   owner-decisions-2026-12-22).
3. Still to write, for the owner to read: a `CODEOWNERS` file for `.github/`, `installer/`,
   `deny.toml`, `Cargo.*`, `CLAUDE.md`, `.claude/` (the owner then turns on code owner review in
   branch protection).
4. Still to write: split build from publish in `release.yml` and `pages.yml`, so the job that
   builds cannot write, with `persist-credentials: false` on checkouts that do not push.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D5 decided: the next version is 0.16.1 (the owner, 2026-12-22; it was to be 0.17.0) and its notes go under a 0.16.1 heading in docs/reference/whats-new/0-16.md (todo/README.md, rule 8).

Note (2026-12-22, worktree-agent-a3c8488e257292e80): Written 2026-12-22, not run (cannot be run here): see docs/plans/untested/release-needs-a-person.md
