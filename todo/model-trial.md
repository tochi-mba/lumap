---
id: model-trial
title: One page of numbers decides which vision network comes in
status: open
priority: 2
area: scan
files: [installer/fetch-models.ps1, crates/lumap-vision/Cargo.toml]
depends: [scan-bench]
added: 2026-12-15
---
First question: does tract run them at all? The study could check operator names only. The licence
rule in the plan stands: nothing for research only, and the owner sells lumap.

The plan: Model trial and model pack: in or out on numbers.

What: Before anything is built on a network, one command loads the file in `tract`, checks its
answers against stored ones, times it and prints yes or no. Files that pass ship like the hand
models do.
Why: Every claim about running these in `tract` is unproven. A day's work prevents a month of it.
How:
1. List the graph's operators; load with a fixed input size (1024x576 and 640x384 for wide photos
   saves about 40 % against squares, if the export allows it) and a fixed number of points, which
   avoids `tract`'s trouble spots with unknown sizes.
2. Compare with reference numbers made once outside lumap on a drawn test picture: masks overlap
   over 0.99, scores within 0.01.
3. Limits: encoder under 10 s, each question under 0.3 s, under 1 GB of memory, on 4 cores. Try in
   order EdgeTAM, MobileSAM, EfficientViT-SAM L0. Then EoMT-S. If all fail, RTen.
4. Ship: pinned revision and SHA-256 in `installer/fetch-models.ps1`, origin and licence in
   `models/NOTICE.txt`. Use the authors' own weights and our own export, not a stranger's
   conversion. Size about 137 MB at full precision; storing half precision and widening on load
   makes it about 68 MB **[guess that this loses nothing]**. Offer it as a tick box in the
   installer.
5. Everything runs on this computer. No photo, mask or name leaves it.
Files: `models/NOTICE.txt`, `installer/{fetch-models.ps1,build.ps1,lumap.iss}`,
`crates/lumap-vision/Cargo.toml`, new `crates/lumap-vision/tests/nets.rs`, `docs/platforms.json`.
Needs: nothing. Gives `segmenter-as-a-vote` and `names-a-person-would-use` their go or no-go.
Risk and fallback: a model fails: that feature stays off, 1 to 3 and 7 to 9 are untouched.
Done when: a CI job prints the table (loads, right, seconds, MB) for each file.
Size: small to medium. Value: 4. Sure: 5 that it is needed, 3 that both pass.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done; read from the code, not run)

As the code stands. `installer/fetch-models.ps1` and `models/NOTICE.txt` exist (the hand
models ship that way); `crates/lumap-vision/tests/nets.rs` does not. `docs/platforms.json` is
the capability matrix a shipped model must be added to.

UI/UX. Mostly none: "one command prints yes or no" is for the developer. Two things reach a
person, later, and are decided here:
- The installer's tick box. Its words, plain: "Better at finding furniture (68 MB more)",
  off or on by default is the owner's choice. Without it everything works as today.
- Privacy, said where the model is used: "Runs on this computer. No photo leaves it."
No model is switched on in the app by this to-do, so nothing a person sees changes until
`segmenter-as-a-vote` or `names-a-person-would-use` uses one.

A new model file and a licence are decisions for the owner: nothing "for research only", and
the origin and licence go in `models/NOTICE.txt`. Downloads in CI come from pinned revisions
with a SHA-256.

Done looks like: `cargo test -p lumap-vision --test nets` (or the xtask command chosen)
prints the table (loads, right, seconds, MB) for each file and CI runs it; a model that
fails is recorded as failed in this to-do's hand-back with the number that failed, and its
feature stays off.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D9 (which models may ship, under which licences, and whether a helper program outside the no-unsafe rule may ship; all must be free to use and ship).
