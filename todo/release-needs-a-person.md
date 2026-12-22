---
id: release-needs-a-person
title: A release goes out only when the owner says so
status: open
priority: 1
area: release
files: [.github/workflows/ci.yml]
depends: []
added: 2026-12-20
---
Review 2026-12-20. A version bump merged to main publishes a public release with no decision by a person (ci.yml 403-436); CONTRIBUTING.md Releasing describes a tag flow that does not exist. main is protected since 2026-12-20 (pull request and Lumap CI). Still to do: environment: release with the owner as required reviewer on publish; CODEOWNERS for .github/, installer/, deny.toml, Cargo.*, CLAUDE.md, .claude/; split build from publish in release.yml and pages.yml and set persist-credentials false; make CONTRIBUTING say what really happens; ci.yml 21 can cancel a main run mid-publish. The owner decides each.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): `.github/workflows/ci.yml` (`concurrency` with
`cancel-in-progress: true` at 19-21; the publish job near the end), `release.yml`,
`pages.yml` (already has `environment:` at 29 and `cancel-in-progress: false`),
`CONTRIBUTING.md` "Releasing", and CLAUDE.md's line that ci.yml "publishes `v<version>` from
main when the version is new".

No app UI: nothing in lumap's window changes. The people who notice are the owner (who gets a
"Review deployment" request on GitHub and presses Approve) and users (who no longer get a
release nobody decided on).

The task says "the owner decides each". So it has two halves:
1. Needs the owner (an agent must not do these alone): create the `release` environment with
   the owner as required reviewer; turn on CODEOWNERS review in branch protection. These are
   repository settings, not files.
2. Can be prepared in one pull request for the owner to read: `environment: release` on the
   publish job; a `CODEOWNERS` file for `.github/`, `installer/`, `deny.toml`, `Cargo.*`,
   `CLAUDE.md`, `.claude/`; build split from publish in `release.yml` and `pages.yml` with
   `persist-credentials: false` on checkouts that do not push; the publish job in a
   concurrency group that is never cancelled; CONTRIBUTING and CLAUDE.md say what really
   happens.

Done looks like: a version bump merged to main builds and then waits, visibly, for the owner's
approval; a run on main is never cancelled mid-publish (push two commits and watch); the
updater still finds the release and its `.sha256` (the rules in
`crates/lumap-session/src/update/` do not change); CONTRIBUTING matches. Workflow changes are
"what can hurt": reviewed by someone who did not write them.

Size: one pull request plus the owner's settings.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D5 decided: the next version is 0.17.0 and its notes go in docs/reference/whats-new/0-17.md; unreleased work moves off the 0.16 page.

Note (2026-12-22, prove): Written, read by a second agent and held out of batch 2 on the lead's word, to land by itself once the pull request is green: a todos/ branch cannot prove a workflow file. It is the merge 86554b4a (branch worktree-agent-a3c8488e257292e80, its plan with it): ci.yml, release.yml, CONTRIBUTING.md, CLAUDE.md, tests/site/test_release_publish.py, a CHANGELOG line. Until it lands, a green push to main with a version that has no release publishes it by itself.
