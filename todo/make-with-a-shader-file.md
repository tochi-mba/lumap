---
id: make-with-a-shader-file
title: Make your own, step 6: a shader file that lumap watches, with the room, the beat, hands and faces handed to it
status: open
priority: 2
area: render
files: []
depends: [make-your-own-one-door, made-things-eyes-speed-and-reach]
added: 2026-12-22
---
Owner 2026-12-22: 'we should have a way for users to make their own masks and room fx ... from the simple user to the most complex dev should be able to use it and customise as they want'. Part of one ladder (make-your-own-one-door): every made thing - look, room effect, face mask, game, Wall app - is made the same way, at whichever step suits the person, and a thing made at one step can be opened at the next. For the developer: a look, room effect or mask can be one WGSL file (lumap-render already draws with WGSL in src/shaders/). lumap gives it documented inputs: time, the beat and bar phase, loudness, the surface's size, the scan's edge and depth pictures, the people mask, up to eight hands, face points, lamps, the previous frame (for trails), and up to eight named sliders declared in a comment at the top that appear as real sliders with parameter addresses. It reloads when the file is saved; a compile error is shown in the Library and on the editor's preview with the line and a plain first sentence, and the last good version keeps running on the wall - never a black wall in a show. A ShaderToy-style main is accepted with a one-line shim so existing shaders come across. The CPU oracle cannot run arbitrary shaders: user shaders are outside gpu_matches_software_oracle and say so in the docs; lumap render --look file.wgsl --at 3 writes a PNG so they can be tested headless. UI/UX: 'Write it' on the door makes the file from the thing you were making at step 5 and opens the folder; a frame-time meter and 'what lumap gives you' sheet sit beside the preview. Done: a hello shader in docs/developers/shaders.md is on the wall in five minutes; an error test; a hot-reload test; naga validation runs before anything reaches the GPU.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D7 decided: a shader goes through the one output limiter of made-things-stay-safe and cannot lift it; added to depends.
