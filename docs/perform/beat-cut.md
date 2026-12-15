---
updated: 2026-12-15
related: [recording.md, music.md]
---
# Takes and beat cut

Cut a recording on the bars of the music, and delete the takes you do not want.

Under the recording card, *Takes and beat cut* lists the show's takes in the recording folders,
newest first, and cuts the one you choose on the bars of the show's music.

- **What a take needs.** When a recording that heard the show's music ends, lumap keeps
  `<show> - take NN.beats.json` beside it: where the music sits in the film. A take recorded
  without music, or by an older lumap, has none and cannot be cut. The show's music must have
  been listened to (making the show to music does that), so its bars are known.
- **The plan.** The bars of the music become stretches of the film, and a picture under the
  choices shows them: bright for loud bars, dim for quiet ones, the stretches the cut keeps
  underlined and a line at each cut. *Quiet below* sets how quiet a bar must be to count as
  quiet. With one camera the cut is the take from its first bar to its last; *Leave out quiet
  bars* makes it a highlight of the loud bars only. A take filmed by several cameras
  (`<show> - take NN - <camera>.mp4`) lists each with a *Wide* tick: quiet bars hold the wide
  camera and loud bars step through the others (the cameras are taken to have started
  together; lining them up by the projector's flash is still to come).
- **Making it.** *Make the beat cut* copies each piece out of the film and joins them into
  `<show> - take NN - cut.mp4` beside the take. Nothing is encoded again: every recording has a
  keyframe on each whole second, and each cut moves to the nearest one, so a cut is within half
  a second of its bar line. A take that has its music brings it along; one whose music could not
  be added gets the songs laid under the cut. A bar shows the progress; *Cancel the cut* gives
  it up and leaves nothing behind. The cut waits while a show is live or a recording runs.
- **Deleting a take.** Right-click the chosen take's *Film* line, its *Cut* line or the last
  recording's line for *Delete this take*. A dialog names the film and its size and says it
  cannot be undone; *Keep it* is the default (Enter and Escape keep the file), *Delete for good*
  removes the take's films and their beat maps, and its beat cut only when *Delete its beat cut
  too* is ticked. A take being recorded or cut cannot be deleted until that is over.
