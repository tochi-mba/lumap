---
updated: 2026-12-22
related: [automations.md, smart-home.md, presence.md]
---
# Three automations to start with

Flash the wall when the doorbell rings, dim the room at sunset, and wake it when someone walks in.

**Before you start:** open the **Ambient** workspace, and find **Automations** at the top of the right panel. If
you already have a rule, the ready-made ones are under *Add an automation*. You cannot try a rule while you are
live.

## Flash the wall when the doorbell rings

You need a mapped surface, and a doorbell or an app that can tell lumap it rang.

1. Find the card that begins "When any alert arrives".
2. Change "any alert" to "a doorbell alert".
3. Change "show a notice on the wall" to the choice that flashes a surface. It is the first surface of your show. For
   another one, press *Change* on the rule once you have kept it.
4. Press *Try it*. The surface flashes.
5. Press *Keep it*.

To test it from start to finish, open *Connect other things*, type `doorbell` in *Alert name*, and press
*Send test alert (for real)*. You should see the wall flash.

To connect a real doorbell through Home Assistant or another service:

1. Make a webhook for it and give its address and secret to the service: see
   [Let another service start a rule](smart-home.md#let-another-service-start-a-rule).
2. In Automations, press *Change* on the rule, and set its **WHEN** to *Inbound webhook*. Pick your webhook beside it.
3. Ring the bell. You should see the wall flash.

From then on the rule waits for the webhook, and no longer for the test alert.

**At night:** on a dark wall the flash is only a faint glow, because of the [quiet hours](room-switch.md#quiet-hours). To let the
doorbell through, open **Evening wind-down** under **Room behaviors** and pick it in *Let through*.

## Dim the room at sunset

1. Find the card that begins "When the sun sets".
2. Change "the evening scene" to "the Calm night look": stars, a dim clock and a violet lamp.
3. Under *And when does it end?*, keep "At sunrise".
4. Press *Try it* and look at the wall.
5. Press *Keep it*.

You should see a line at the top of Automations that says when it runs next.

Sunset is 18:00 all year until you tell lumap to follow the sun: see
[Follow the real sun](day-parts.md#follow-the-real-sun).

**Tip:** to keep your own scene and only make it warmer and dimmer, you need no rule. Use the schedule of the
[evening wind-down](room-behaviors.md#dim-the-room-in-the-evening).

## Wake the room when someone walks in

You need a camera that sees the room.

1. In the left panel, under **Room behaviors**, turn on *Wake on camera motion*. This is how lumap knows that
   the room is empty.
2. In Automations, open *More ideas*.
3. Find the card that begins "When someone comes in".
4. Choose what to put up: the ambient scene, the Warm room look, or a welcome wall notice.
5. If it asks *And when does it end?*, pick "After 30 minutes", or keep "When a show starts". It does not ask for a
   notice, which goes by itself.
6. Press *Try it*, then *Keep it*.

Leave the room for more than a minute and walk back in. You should see the scene come up.

**Note:** if you only want the scene to dim in an empty room and brighten when you come back,
*Wake on camera motion* does that by itself. See [Presence](presence.md).

## If it goes wrong

- **The card is not there:** look under *More ideas*. It says what the room still needs.
- **The rule never runs:** read the live trace on its card.
- **Nothing happens when you walk in:** look at the badge beside *Wake on camera motion*. If it does not say
  that the room is active, the camera did not see you: see [If it goes wrong](presence.md#if-it-goes-wrong).
- **It runs, but the scene does not change:** you may have changed the room by hand. Press *Resume Auto*.

## Related

- [Automations](automations.md): every trigger and action
- [Connect your smart home](smart-home.md)
