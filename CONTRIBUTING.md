# Contributing to lumap

## Before you push

```bash
cargo xtask ci
```

That is the CI gate, run locally: `cargo fmt --check`, `cargo clippy --all-targets
--all-features -D warnings`, `cargo doc` with warnings denied, `cargo deny check`, every test,
and the coverage floors (85 % of lines across the workspace, 95 % in `lumap-core`). CI runs the
same on Linux (with a software Vulkan driver, so the GPU tests are mandatory there) and on
Windows.

## Tests

- Unit and property tests live next to the code (`proptest` for geometry and the project
  format).
- `crates/lumap-render/tests/golden.rs` renders every case under `tests/golden/cases/` with the
  CPU oracle and compares with the committed PNGs, then compares the wgpu renderer with the
  oracle. See `.claude/skills/lumap-render/SKILL.md` for updating goldens.
- `crates/lumap-app/tests/cli.rs` runs the binary as a subprocess.
- `crates/lumap-app/src/editor/ui_tests/` drives the real egui UI through its accessibility
  tree with `egui_kittest`. Give every interactive widget an accessible name, use ASCII
  labels (the default font has no arrows or icons) and unique button texts.

## Style

- Pedantic clippy is on; prefer fixing over allowing. Allow only with a reason that fits on
  one line.
- No source file over 1000 lines (`cargo xtask file-lengths` enforces it). Split by concern
  into a module directory, as `editor/state/` and `lumap-core/src/project/` are.
- No `unsafe` outside a future native Spout module.
- Public items are documented. Doc comments say what and why, not how.
- Docs: read [docs/STYLE.md](docs/STYLE.md) before writing or changing a page in `docs/`, the README or the site; `cargo xtask check-docs` checks counts, labels, shortcuts and the word list.
- Commits: `lumap: <imperative summary>`, body explains the why. Keep `CHANGELOG.md` current
  under *Unreleased*.

## The docs

The guides are Markdown in `docs/`. `cargo xtask docs` makes the website's pages from them:
`site/docs.html`, everything in `site/docs/` and `site/sitemap.xml`. Change the Markdown, run the
command, and commit both. Never edit the generated files: CI runs `cargo xtask check-site-docs` and
fails when they are not what the Markdown makes. After a merge conflict in them, run the command
again instead of sorting it out by hand.

**Where pages are.** `docs/nav.json` is the tree: the sections, and the pages in each, in order. A
page's address follows its file: `docs/rig/scan.md` is `docs/rig/scan.html` on the site. To add a
page, write the file and give it an entry with `file`, `title` (the same words as the page's `#`
heading) and `description` (one sentence for its card). A Markdown file that is in no section has to
be in `left_out`, with the reason, or in `moved`.

**Do not move or rename a page** without leaving the old file behind as a short page that links each
old heading to its new place, listed in `moved`. People have bookmarks, and the app links here.

**Links.** Write ordinary relative links that work on GitHub: `[Scan](../rig/scan.md#aim-the-camera)`.
The command turns them into the site's links and fails on a page, heading or file that does not
exist. Heading ids are the ones GitHub makes. Link to a source file the same way; it becomes a link
to GitHub.

**Names.** Every bold or italic name on a page and every label in the app is explained, or is marked as
needing no explanation. When the check says "nothing says what ... is", explain the name on a page and
add it to `docs/terms.json` ([docs/STYLE.md](docs/STYLE.md) says how), or, when it says itself what it
does where it stands, add a line to `docs/ordinary-names.txt` under the reason. The same check refuses
an em dash in the docs, the site, the to-do list, the readme and the changelog: write a plain `-`.

**On a page.** One `#` heading, then `##` and `###` without skipping a level. What the site adds:

| You write | The site shows |
|---|---|
| a paragraph that starts `**Note:**`, `**Tip:**`, `**Warning:**` or `**Studio only:**` | a callout |
| a heading that ends `(Studio only)` | a Studio tag beside the heading |
| a key in backticks, such as `Ctrl+K` | a key cap |
| a picture from `docs/images/`, with words that say what it shows | the picture, copied to `site/images/` |

A page may start with front matter: `updated`, the day its words last changed,
and `related`, pages to read next, as paths from this page.

```text
---
updated: 2026-12-15
related: [scan.md, ../design/surfaces.md]
---
```

HTML in the Markdown is refused, except `<details>`, `<summary>`, `<br>`, `<sub>`, `<sup>` and
comments. [docs/STYLE.md](docs/STYLE.md) says how to write a page.

## Licence of contributions

lumap is free for non-commercial use ([LICENSE.md](LICENSE.md)), and REX Technologies also licenses
it commercially. By sending a change you agree that REX Technologies may use and license it under
both, and that it is yours to give.

## Releasing

1. Move *Unreleased* in `CHANGELOG.md` to a version heading and bump `version` in
   `Cargo.toml`.
2. For a new `X.Y`, write `docs/reference/whats-new/X-Y.md`: three to six changes that matter to the
   person using lumap, in their words, each with a link to its page and, when there is one, a
   picture. Add it to `docs/nav.json`.
3. Put the new version in `site/index.html`, then run `cargo xtask docs` and commit what it writes.
   `cargo xtask check-site-docs` fails until the site names the version of `Cargo.toml` and the
   What's new page exists.
4. Tag `vX.Y.Z` on `main` and push the tag. `release.yml` builds the Windows
   binary, zips it with the licences and examples, and publishes a GitHub Release with
   `SHA256SUMS.txt`.
