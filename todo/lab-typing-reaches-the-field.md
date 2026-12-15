---
id: lab-typing-reaches-the-field
title: The lab's type action finds the field its label names
status: open
priority: 2
area: lab
files: [crates/lumap-app/src/editor/lab/plugin.rs, crates/lumap-app/src/editor/lab/mod.rs]
depends: []
added: 2026-12-15
---
What is wrong: {"kind": "type", "label": "Name"} clicks the first widget with that text. A field that takes its name from a caption beside it (labelled_by, the rule for text fields in CLAUDE.md) has no text of its own in the tree, so the click lands on the caption, the typed text goes nowhere and the answer is still ok. Read from the code on 2026-12-15, not run.

What is wanted: widgets() in plugin.rs names a node after the captions it is labelled_by, and type picks a widget that takes text before one that does not. When no such field is there, the answer is an error that says so. A click by label still finds buttons as before.

Done when: a UI test types into a field by its caption's words and the value changes, and typing at a label with no field answers ok false with the reason.
