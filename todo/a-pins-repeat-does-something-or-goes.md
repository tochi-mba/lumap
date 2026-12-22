---
id: a-pins-repeat-does-something-or-goes
title: A memory pin marked daily comes back daily, or the mark goes
status: open
priority: 3
area: ambient
files: [crates/lumap-core/src/memory_pins.rs, crates/lumap-sources/src/widget/memory_pin.rs, crates/lumap-session/src/state/ambient_ask.rs]
depends: []
added: 2026-12-22
---
Split out of night-defaults-dim-and-wind-down-ends on 2026-12-22; checked against the code at 8f95c5cd by reading, nothing was run.

**What is true today.** A pin has a `recurrence` label such as `daily` (memory_pins.rs:52). The pin draws it in its footer (widget/memory_pin.rs, about line 283), and no code was found that brings a pin back by it. Every caller of `add_memory_pin` in the app passes `None`, so only a show file written by hand can hold one, and it then promises something that does not happen.

**Wanted.** Decide one: a pin that repeats (due again the next day, silent in the quiet hours), or the label no longer drawn. Taking the field out of the file changes the show file's format, which is never written first; not drawing it does not.

**Done looks like.** Either a session test lets a daily pin come due, dismisses it and sees it again the next day, or a picture test finds no repeat label.

## Docs & ADRs to update

- The page that describes memory pins, if it says they repeat.
- `CHANGELOG.md` if a person would notice.
