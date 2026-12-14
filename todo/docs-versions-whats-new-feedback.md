---
id: docs-versions-whats-new-feedback
title: Docs say which version they describe, a What's new page per release, and a way to report a wrong page
status: open
priority: 3
area: docs
files: [CHANGELOG.md, CONTRIBUTING.md, site/index.html, site/docs.html, xtask/src/main.rs, scripts/check_site.py, crates/lumap-app/src/editor/panels/settings.rs, .github/workflows/release.yml]
depends: [docs-site-generator]
added: 2026-12-14
---
From the docs review of 2026-12-14.

What is wrong:
- The version is typed by hand: "v0.13.0" appears twice in `site/index.html` and twice in
  `site/docs.html`. It matches `Cargo.toml` today only because someone remembered.
- The only release notes are `CHANGELOG.md` on GitHub: 829 lines in the words of commits.
  A user who updates has no page that says what is new for them, and the app's "What's new"
  link (`crates/lumap-app/src/editor/panels/settings.rs`) goes to the GitHub release.
- No page says which version it describes or when it was last changed.
- A reader who finds a page wrong has no way to say so.
What the others do: Photoshop's help opens with "What's new", every page has "Last updated"
and "Was this page helpful?"; QLab has "What's New in QLab 5", a change log, and a stamp on
the manual's front page ("Updated ... for QLab 5.6.5").

Changes:
1. The version on the site comes from the workspace `Cargo.toml`: the docs generator stamps
   it into every generated page ("These docs describe lumap X.Y.Z"), and a check fails when
   `site/index.html` or `site/docs.html` names another version. Releasing then cannot leave
   the site behind.
2. "What's new", one page per minor version, in the user's words: three to six changes that
   matter, each with a picture and a link to its docs page, then a link to the full
   changelog. Write the pages for the last three releases from `CHANGELOG.md` to start.
   Add "write the What's new page" to the release steps (`CONTRIBUTING.md`, and a line in the
   notes `release.yml` prints).
3. The app's "What's new" link opens that page (through the help topic table of
   `app-help-opens-docs` when it exists).
4. Older versions: the site documents the newest release only. Say so on the docs front
   page, and say that the installed app carries the docs for its own version (if
   `app-help-opens-docs` bundles them).
5. Reporting a wrong page, with no tracking (the site promises none, so no analytics and no
   third-party widget): a link at the foot of every docs page, "Something wrong on this
   page?", that opens a new GitHub issue with the page's title and address filled in and a
   `docs` label. "Edit this page" from `docs-site-page-furniture` sits beside it.
6. "Last updated": settle the question raised in `docs-site-page-furniture` (front matter or
   git date) in one place and use it here.

Done looks like:
- Bumping the version in `Cargo.toml` without regenerating fails `cargo xtask ci` and names
  the files that still show the old version.
- What's new pages exist for the current and the two previous minor versions and are linked
  from the docs front page and from the app.
- Every docs page has the report link, and it opens an issue form with the page named.
