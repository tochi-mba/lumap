# Architecture Decision Records (ADRs)

Lightweight records capturing *why* significant architectural, protocol, schema, safety, and multi-crate boundaries were chosen in lumap.

Like `docs/plans/`, ADRs live for developers and contributors rather than end users.

## File Naming & Template

Name files `NNNN-short-kebab-title.md` (for example `0001-universal-wifi-camera-probing.md`). Use plain ASCII (`-`/`--`, standard quotes).

```markdown
# NNNN: Short Decision Title

- **Status:** Proposed | Accepted | Superseded by NNNN
- **Date:** YYYY-MM-DD
- **Related todo / PR:** `<todo-id>` / PR #...

## Context
What problem, constraint, or hardware reality forced a design choice?

## Decision
What did we choose, and where does the boundary live in code?

## Alternatives Considered
What other options were evaluated and why were they rejected?

## Consequences
What becomes easier, what becomes harder or requires ongoing invariants (e.g. `SCHEMA_VERSION` compatibility, platform isolation, privacy/redaction)?
```

## Index

- [0022-know-what-kind-of-room-it-is.md](0022-know-what-kind-of-room-it-is.md): One `Knows` enum and `others_off_deg` check before any stage trusts depth or sizes from a scan.
- [0023-creases-and-steps-meet-exactly.md](0023-creases-and-steps-meet-exactly.md): Shared creases from three-number planes, three-crease corners, epipolar step jump search, and `"edge guessed"` fallback.
