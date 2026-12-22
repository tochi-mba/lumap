---
updated: 2026-12-22
related: [after-a-restart.md, ../rig/controllers.md]
---
# Power and battery

Save power on a laptop without dimming the projectors.

lumap saves power in the editor window, on your controllers and, if you ask, in the ambient scene. The
projector windows always run at full speed.

**Before you start:** decide whether the laptop will be on its charger for the show. If it will, you need
nothing here.

## Choose when to save power

1. Open **Menu > Settings...** and open **Power & battery**.
2. Pick a *Power mode*:

| Power mode | When it saves power |
|---|---|
| *Automatic (Energy Saver & low battery)* | When Windows Energy Saver is on, or the laptop is unplugged and low |
| *Always Eco* | Always |
| *Off (full performance)* | Never |

*Low laptop battery threshold* is what counts as low (laptop default `25 %`).

## Choose what gets less

- **The controller's light.** It dims to *Eco controller lightbar level* (lightbar default `25 %`), and its rumble is
  halved. The same happens when the controller's own battery is low. Each of the two has its own tick box.
- **The editor.** It draws less often with *Cap editor preview at 30 fps while Eco mode is active*, and stops
  its heavier previews with *Pause heavy background previews (blur & web PNG) in Eco mode*.
- **The ambient scene.** It gets dimmer only if you tick *Dim room Ambient level while Eco mode is active* (ambient
  default `60 %`).

You should see the Room Lamp card say that the light is dimmed while power is being saved.

## If it goes wrong

- **The controller's light is dim and you want it bright:** pick *Off (full performance)*, or untick the box for the
  light. *Power settings* on the Room Lamp card leads here too.
- **The show stutters:** see [The show stutters](../reference/troubleshooting.md#the-show-stutters).

## Related

- [Keep the room running](after-a-restart.md)
- [Controllers](../rig/controllers.md)
