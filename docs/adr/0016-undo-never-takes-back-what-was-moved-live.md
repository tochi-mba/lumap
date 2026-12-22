# 0016: Undo never takes back what was moved live

- **Status:** Accepted
- **Date:** 2026-12-22
- **Related todo / PR:** `setlist-edits-while-running`

## Context

Values reach the show two ways. A person edits, and each edit is a step in Undo. A controller, a
phone, the desk (OSC) and the cues move values live, with no step. Many steps put a whole show, or
a whole part of it, back, so undoing an old edit also turned every fader back to where it stood then.
On a stage that is a jump nobody asked for.

## Decision

- The rule, for a person: **Undo takes back what you edited; a value that was moved live since stays
  where it is now.** Redo is the same rule the other way.
- What counts as live is how the value came, never which value it is: everything that goes through
  `Editor::handle_control` (OSC, MIDI, the phones, the camera's zones, a rule's own commands) and
  what a cue or its fade writes. The inspector, the canvas and the lab edit: those have a step.
- `state/undo_live.rs` is the one place. It remembers the addresses moved live. After a step it
  compares the show of a moment ago with the show as the step had left it; a remembered value that
  differs came later, and is put back. So a value edited after a live move goes back like any other.
- What a cue moved last goes with that cue: when Undo takes the cue away (*Make the show*, run and
  then undone), the value goes back to what the step says, also when another cue names it. The
  cue's id is remembered beside the address while the show is open, never in the show's file. A hand
  on the value since makes it an ordinary live value again. Redo of a step that deletes a cue leaves
  the wall as it is, as deleting it did.
- When the step itself would have changed a value that is kept, the status line says it stays.
- A value of a thing that goes with the step waits aside and comes back with it, until a new edit
  is made. A renamed surface, projector or content keeps its live values under its other name.
- Game Mode is switched whole, with its receiver, and is not part of this.

## Alternatives Considered

- A step in Undo for every live value: a minute of a fader is hundreds of steps, and Ctrl+Z after
  a show would play the evening backwards.
- Making every step hold only the values it changed: right for a rule's step (`rule_diff.rs`), but
  a value edited and then moved live would still jump, and dozens of kinds of step would each need it.
- A fixed list of live values (brightness, opacity): the same fader is an edit from the inspector.

## Consequences

- A new way for something outside to write a value goes through `handle_control`, or calls
  `note_live_values` (`note_cue_values` when a cue wrote it).
- Undo on a value that was moved live since seems to do nothing: that is why it is said.
- Two extra copies of the show for each Undo, never while playing.
