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

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
