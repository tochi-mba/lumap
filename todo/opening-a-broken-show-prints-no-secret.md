---
id: opening-a-broken-show-prints-no-secret
title: Secrets: a show that does not open is told without quoting its line or its value
status: open
priority: 1
area: security
files: [crates/lumap-core/src/private_parts.rs, crates/lumap-core/src/project/repair.rs, crates/lumap-app/src/cli.rs, crates/lumap-core/src/project/widget.rs]
depends: []
added: 2026-12-22
---
The dangerous kind: secrets. Found 2026-12-22 by the second reading of cli-speaks-on-windows, seen in a run of the built program. When a show does not open, `lumap render`, `lumap migrate` and every other command but `validate`, the editor and the log file print why in the TOML reader words, and those can hold a token. (1) parse_words (lumap-core private_parts.rs) leaves out the picture of the broken line only when the file holds the word bearer_token: a broken line with an inbound webhook secret or a shortcut key is printed whole. (2) The reason itself quotes a value of the wrong kind: `bearer_token = 123456789` prints: invalid type: integer 123456789, expected a string, in smart_home.targets.bearer_token (from_toml_repaired in project/repair.rs, the try_into), and parse_words does so for a number too long for TOML. `lumap validate` no longer does either: without_value, place and unreadable in crates/lumap-app/src/cli.rs. Done: that code moves to lumap-core, from_toml_repaired makes every reason with it (place, kind of value, field, never the line or the value), parse_words goes away and validate uses the same; the shelf, room files, mappings and anything else that reads toml of a person (grep toml::from_str) are looked at too; tests: a marker in a broken line, in a wrong-kind value and as a bare number is in neither the error, the status line nor the log, through migrate, render and the editor opening the file.

## Docs & ADRs to update

- User documentation pages: docs/reference/troubleshooting.md, only if what the editor says of a file it cannot open changes shape.
- UI copy, glossary & validation: none expected.
- Architecture Decision Record: none expected.
