---
updated: 2026-12-15
related: [companion.md, ../developers/mcp.md]
---
# Co-Pilot

Ask Claude to change the show, and approve each change.

**Lumap Co-Pilot.** *Menu > Lumap Co-Pilot* opens a drawer where Claude reads the show and
changes it through the same commands as the editor (the `model` in the assistant settings,
`claude-opus-5-5` by default; the key comes from `ANTHROPIC_API_KEY`). The answer streams in as it is written.
Every change is tried first without touching the show: its card lists what would change
(`surfaces[logo].opacity: 1 -> 0.25`) and draws the touched surfaces as a translucent ghost
over the projector (and in place on the Map canvas and the Stage view), and nothing happens until you press **Approve** (or **Deny**). Read-only
looks can skip the card (*Settings > Auto-approve read-only Co-Pilot steps*). An approved step waits while you are
dragging or typing, is listed in the Lab activity as `Co-Pilot` with the ring pointing at the
control, and is refused by the show-mode rules like any other command. **Undo Co-Pilot
changes** takes back only what the Co-Pilot changed: an edit you made since stays. The same
loop runs from a terminal: `lumap assistant chat "dim the logo" --project show.lumap.toml`
(or `fix-scan`) prints each change and asks `y/N` (`--yes` approves all, `--read-only` only
looks, `--model` picks the model), then saves the show.
*Design from prompt* picks looks from the words of the prompt (themes such as ocean, ember,
winter, neon, night sky, romance and rain, any look named outright, or the look whose
description fits best) and adds an *Intro*, *Peak* and *Calm* cue after the cues you have.
