---
updated: 2026-12-22
related: [automations.md, automation-recipes.md]
---
# Automations, tries and Undo

What happens to your show when you try a rule, when one runs by itself, and when you undo.

## What a try does

A try is real, and it is one step in Undo. You cannot try anything while you are live.

- **You change something during a try:** lumap leaves the room as it is, so that your change is not lost,
  and says *Not put back*. A controller, the phone or a GO counts as a change too.
- **You go live or save during a try:** it is put back first.
- **It called your smart home:** that cannot be called back, and the status line says so.

## What a rule leaves in Undo

While you edit, what a rule changed is one step in Undo, named *Automation:* and the rule's name. While you are
live, rules leave no steps in Undo and do not mark the show as changed. An atmosphere is the exception:
you can undo it after the show.

If you delete a wall, a projector or something in the Library, rules lose the actions that only used it,
and a rule with nothing left to do goes. One undo brings it all back.

## A cue, a fader or the phone

Undo puts back what the rule changed and nothing else. A fader you moved from a controller or the phone after the
rule ran stays where you moved it.

## Related

- [Automations](automations.md)
- [Undo and what is moved live](../perform/control.md#undo-and-what-is-moved-live)
