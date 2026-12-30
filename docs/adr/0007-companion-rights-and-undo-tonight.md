# 0007: One rights table for the companion, and undo by opposite change

- **Status:** Accepted
- **Date:** 2026-12-20
- **Updated:** 2026-12-21
- **Related todo / PR:** `companion-rights-and-undo-tonight`

## Context

The companion can be asked to change the room by the owner, from phones (including guests'),
by voice, by an outside AI and by the Co-Pilot. Each road had its own idea of what it may do; most
changes needed an approval card, even "be quiet" or "go to the door", and undo only reached back one
Co-Pilot run. The owner wants to let friends talk to it without worry, and to take back everything
it did tonight without losing their own edits made in between.

## Decision

1. **One table in core.** `crates/lumap-core/src/companion/rights.rs` sorts every `Command` into
   `CompanionRight::DoesIt`, `AsksFirst` or `Never` with an exhaustive match and no wildcard, so a new
   command does not compile until it is classified. `set_param` is sorted by address (forbidden
   prefixes first: camera, scan, record, network, remote, sharing, auth, keys, files, the companion's
   own rights and vision), and sound is `DoesIt` only when it goes down or stays (since 2026-12-21 any rise asks first,
   judged against that sound's own level; before, a rise of up to `0.15` ran).
   `RightContext` can raise a `DoesIt` to `AsksFirst` (a light on a person, a cost over one cent).
   `companion_command_right` and `local_intent_right` classify the HTTP companion commands and the
   offline phrases with the same groups.
2. **Who asked travels with the change.** `Actor::Companion(CompanionAsker)` names the asker. The bus
   (`command_bus_tonight.rs`, `check_companion_dispatch_rights`) refuses `Never`, holds `AsksFirst`
   until `dispatch_approved`, refuses `AsksFirst` from a guest's phone, and limits each guest to one
   `DoesIt` change every 20 seconds (`GuestCooldown`). Five bus commands of its own
   (`CompanionMove`, `CompanionMood`, `CompanionLookAt`, `CompanionQuiet`, `CompanionCard`) let the
   companion be itself without `set_param`.
3. **Undo tonight never rolls back.** Each companion change is kept with its evening
   (`lumap_core::undo::evening_key`, rolling over at 06:00 local time), time, asker and a sentence.
   *Undo what it did tonight* reverses the ticked entries newest first by making the opposite change:
   a three-way JSON merge of the project before and after the step against the project now, so a
   value the owner touched since is kept and named. Runtime-only changes (position, mood, card,
   quiet) are reverted only if nothing changed them afterwards.

## Alternatives Considered

- **A list per road.** Rejected: the lists drift apart, and an outside assistant would get rights the
  in-app companion lacks or the other way round.
- **Undo by rolling the history back to before the first companion step.** Rejected: it would take
  away the owner's own edits made in between.
- **Ask for everything.** Rejected: an approval card for "be quiet" makes the companion useless in a
  room full of people.

## Consequences

- Adding a `Command` variant forces a choice of group at compile time.
- The wiring gap recorded when this was accepted is closed (2026-12-20): every road in reaches one
  gate, `Editor::companion_verdict` (`state/companion_rights.rs`). Offline phrases use
  `local_intent_right`; a Claude run answering the companion runs each step on the bus as
  `Actor::Companion(asker)` (never refused with a plain sentence before any card); the phone wraps
  its companion requests in `RemoteCommand::Asked` with the link's asker and the phone's id, so a
  guest's 20 seconds are enforced per phone; a companion request without it (MCP, the HTTP
  companion API's ambient changes) is an outside AI's and uses `companion_command_right`. A Claude
  run is priced before it starts and asks first over a cent. What asks first off the bus waits in
  one `CompanionAsk` for a yes from the owner, a room phone or a voice.
- Keep-out places (`AvoidPin`, `AddDeadZone`) and "stay here" (`PinHere`) moved from `AsksFirst`
  to `DoesIt`: they are the companion itself. Deleting keep-out places still asks first.
- A road that cannot say who asked is treated as a guest's phone, never as the owner.
- Closing the holes a review found (2026-12-20): a full or room token is an owner or room phone
  only when it comes from a paired phone; without one it is an outside AI, which may ask but never
  say yes, and the companion's own settings (vision, surfaces, face, keep-out deletions) stay with
  the owner in lumap. Guests are told apart by a paired phone only, never a seat code, and
  unpaired guests share one 20 seconds. A guest never starts a Claude run, and a guest's "stop"
  leaves the owner's run alone. A question lapses after 60 seconds, is never replaced by an
  outside AI or the Co-Pilot, and the Yes and No buttons answer the question they were drawn for.
  A Claude-run step skips its card only when the table, weighed with the room (a light on a
  person, the sound level), says it may, and runs with the owner's yes only when the owner
  approved its card. Ambient changes over HTTP pass the same gate with who asked.
- Answering a Co-Pilot card from the phone (2026-12-21): `POST /remote/assistant/approve` is
  wrapped in `RemoteCommand::Asked` like the companion requests, so its Yes or Skip is taken only
  from someone who may say yes (`may_say_yes`): the owner's paired phone on the full link. The
  full link with no paired phone is an outside AI and is refused in a plain sentence; a room,
  show, guest or game link may not send an answer at all; a bare answer that cannot say who sent
  it is never taken (`state/copilot_card.rs`). A card is what a companion run's step waits on
  before `dispatch_approved`, so without this a program holding the full token could approve the
  companion's own request.
- The tonight list is kept in memory for the session; it is not saved with the show. It holds
  only the current evening, and only its newest 200 lines keep what undoing them needs (two copies
  of the show for a project change); older lines are listed as too old to undo and are never
  reversed, and the list keeps at most 1,000 lines (2026-12-20, after a review found it grew for
  as long as the app ran).
- A yes that dispatch refused (2026-12-21): the table listed fifteen commands under `AsksFirst`
  whose scope is `AuthScope::LocalUi`, which `Actor::allows_scope` never grants a companion
  asker, so the companion asked, the owner said yes, and the bus still refused it as not
  authorized (on a Claude run the dry-run preview was refused the same way, so no card was ever
  shown). Now `Editor::scope_allows` lets a companion command past the scope check for one
  dispatch only when the table says `AsksFirst` and the owner's yes for that command is waiting
  (`dispatch_approved`, consumed once by `check_companion_dispatch_rights`) or it is a dry run;
  a guest's phone never passes, `allows_scope` itself is unchanged, and the live rules still
  apply after the yes. Store cue, select, add and rename a surface, apply a look, a calibration
  pattern, and opening or closing one projector window now really run after a yes. Going live,
  leaving show mode, undo and redo moved to `Never` (show mode is the owner's alone, and undo
  would take back the owner's own work; *Undo what it did tonight* takes back the companion's).
  Save moved to `Never` (it writes the show's file), and showing or hiding every projector window
  and a room effect moved to `Never` because the bus only clears them for lumap's own window to
  do (`deferred-to-shell`), so a yes would run nothing. A test walks `command_examples` and
  fails when an `AsksFirst` command is refused as not authorized after a yes, or when a `Never`
  runs with or without one.
- Only a yes at the computer opens lumap's own controls (2026-12-21, after review): with the
  change above a paired Full phone could ask, get a card for its own step and approve it, so the
  companion route reached further than `Actor::PhoneRemote` and `Actor::Assistant`, which can
  never invoke `LocalUi`. Who said yes now travels with it: `dispatch_approved` takes a
  `YesFrom` (`Computer` for the Co-Pilot panel's Approve buttons and for `CompanionAsker::Owner`,
  which is the Yes button and a yes typed in lumap's own box; `Away` for a phone or a voice), and
  `scope_allows` passes `LocalUi` only for `Computer`. A phone's yes on such a card is refused
  in a plain sentence (`NEEDS_YES_AT_COMPUTER`) and the card stays up for the computer.
  `AsksFirst` commands of any other scope keep the earlier rule: a paired phone's yes counts.
  Selecting a surface moved to `Never`: it moves the owner's editor selection, so the owner's
  next edit could land on a surface they did not pick, and nothing the companion does needs it.
- **A spoken yes answers only an ask raised by voice or in lumap (2026-12-22, decision (b) from
  D12):** `may_say_yes(answerer, raiser)` checks both who answers and who raised the ask. A spoken
  yes (`Voice`) approves only asks raised by `Voice` or `Owner`; an ask raised by `GuestPhone`,
  `OutsideAi`, `Phone`, or `CoPilot` stays waiting and replies with
  *"I heard yes. This one needs a tap: open lumap or your phone and press Allow."* The owner in
  lumap or on an owner's paired phone can still approve any waiting ask (subject to the `LocalUi`
  rule above). Co-Pilot cards require `Owner` or `Phone`, never `Voice`.
