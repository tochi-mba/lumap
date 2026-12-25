---
id: make-your-own-one-door
title: Make your own: one door for looks, room effects, masks, games and apps, with a step for everyone
status: open
priority: 1
area: library
files: [crates/lumap-core/src/made/mod.rs]
depends: [wall-apps-a-third-kind]
added: 2026-12-22
---
Owner 2026-12-22: 'we should have a way for users to make their own masks and room fx ... from the simple user to the most complex dev should be able to use it and customise as they want'. Part of one ladder (make-your-own-one-door): every made thing - look, room effect, face mask, game, Wall app - is made the same way, at whichever step suits the person, and a thing made at one step can be opened at the next. This task is the door and the shared parts, not the makers. A 'Make your own' tile at the start of every kind's row, and 'Change this' on every tile. It offers the steps in order, plainest first: 1 Change one I like (sliders) - make-remix-any-tile; 2 Say what I want (the Co-Pilot) - make-by-saying-it; 3 Fill in a sentence - app-make-your-own-in-a-sentence and the game sentence; 4 Draw or bring a picture - mask-make-your-own, face-paint-it-on-the-phone; 5 Build from blocks - make-from-blocks; 6 Write it (a shader file) - make-with-a-shader-file; 7 Bring another program - app-kit-for-developers, game-kit-in-ten-minutes, the TouchDesigner kit. Shared by all: the one saved form (crates/lumap-core/src/made/, text only: nothing in the app reads or writes it yet) kept in a file with its pictures, with the show and in 'Mine' in the Library, a live preview on the wall while making, undo, 'Open at the next step' (a remix opens as blocks, blocks open as the shader they make), a name and tile picture taken from the wall, and the safety limits of made-things-stay-safe. UI/UX: no step is called by a technical name; each says in one line what you will do and how long it takes ('Move three sliders - a minute'); the expert can jump straight to any step, and Ctrl+K has 'Make a room effect'. Nothing made can change a live show until it is kept. Done: the door exists on every kind, a UI test makes one thing at step 1 and opens it at step 5, the guide has docs/make/ with a page per step.

What is left, now that the form itself is written: (1) the file: its name and folder, a safe save, its pictures and their paths (the refusal list is app-share-and-install's), an ADR for the form; (2) the door in the Library ('Make your own' tile, 'Change this', Ctrl+K), undo, the live preview, the tile picture and 'needs' words from `MadeThing::needs` and `better_with`; (3) each step's `recipe` section, read and refused by the step that owns it (the form carries it unchecked); (4) the values: one place that fills the inputs of `RoomInput::fields` each frame from what lumap measures (RoomFields, Lamps, AudioPulse, people's shadows, hands, the companion's mood); (5) docs/make/. Not in the form yet, each a new form number when its maker lands: face points, widgets, tools, lights, pets, companions, media treatments, whole shows. True today: lumap meters loudness and beats, not frequency bands, and a lamp has a colour and a trigger, not a brightness.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D10 decided: the name 'Wall apps' is settled; the helper in the editor is 'Co-Pilot', the character in the room is 'companion'.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: the shelf of a person's own things has three names: 'Mine' (make-your-own-one-door), 'Yours and recent' (library-a-tile-does-what-you-expect) and today's 'In this show'. One shelf name, chosen by whichever lands first and added to one-word-for-one-thing.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Owner 2026-12-22 asked: 'a room fx that is dynamic, different in each room and includes lamps and stuff - how as a simple user and as a god-tier dev?' So every way of making (remix, saying it, blocks, shader file) gets the same named inputs of the room, and this task owns the list: the room's edges and surfaces from the scan, depth where there is one, people and hands, the lamps (crates/lumap-vision/src/room_fx/lamps.rs: Lamp, Lamps, up to MAX_LAMPS, where each is and how bright), the music (level, bands, beat), the time of day, and the room's mood. A made effect with no scan or no lamps still draws something good and the tile says what it is missing. Done adds: a test makes one effect by each way that gathers light round a lamp, moves the lamp, and sees the light follow.

Note (2026-12-22, worktree-agent-aafaedc73804552d7): Written 2026-12-22, not built or run (the saved form only): see docs/plans/untested/make-your-own-one-door.md
