---
id: automations
title: Automations: when this happens, do that (IFTTT-style rules)
status: open
priority: 1
area: app
files: []
depends: []
added: 2026-12-09
---
Users wire the room up themselves with simple rules in an Automations card (and from the phone remote): WHEN a trigger, IF optional conditions, DO actions. Triggers: a time or a sun event (sunset, sunrise), a day of the week, a notification from an app (by app name only), phone or laptop battery low or charging, Wi-Fi lost, someone walks in or the room is empty (camera motion), music starts or stops (media session), a song from the soundtrack, the weather changes (when the weather widget is on), an OSC or MIDI message, a lab or webhook call on localhost, the projector moved. Conditions: between times, ambient on, a show running or not. Actions: change or hold the ambient scene, show or hide a widget or piece, flash a surface (the hallway glow), go to a cue or start a show, set any parameter address, play a sound, show a message on the banner, dim or black out. Rules are saved in the project, can be switched off one by one, show when they last fired, and are tested with a 'Try it' button. A rule never runs during a show unless it says so. Built on parameter addresses, so OSC, MIDI, cues and rules share one path. Done: a rule engine with fake triggers and a clock, five built-in templates (sunset turns on the evening scene; a notification from Messages flashes the hallway; battery low shows the status panel; nobody home for an hour blacks out; Friday 9 pm starts the mix), a kittest that builds a rule.
