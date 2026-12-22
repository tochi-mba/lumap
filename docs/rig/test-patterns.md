---
updated: 2026-12-22
related: [edge-blending.md, colour.md, ../design/corner-pin.md]
---
# Test cards and test patterns

Put one card on a projector and see from the wall whether its picture is right, and what to press
when it is not.

## The four test cards

Each card is named by its question. The card says in large letters what good looks like, what to
do if it is not good, and which projector it is on.

| Card | Good | If not |
|---|---|---|
| *Is it straight?* | The circles are round, and the white line is on the wall on all four sides | Turn the projector to face the wall. Then drag the corners in Design |
| *Is it sharp?* | You see lines, not grey, in the two boxes the card names, and the grey dot in the middle of every star is tiny | Turn the ring on the lens, or press Focus on the projector's remote |
| *Dark and bright?* | You can count 5 squares or more on black, and 5 on white | Dark ones missing: darken the room, or turn the projector's Brightness up. Bright ones missing: turn its Contrast down |
| *Are the colours right?* | Each bar is the colour it says, and the greys have no tint | Pick Standard or Movie on the projector. Then set **Colour & white balance** in Rig |

Do them in this order: a projector that is moved has to be focused again.

1. Open **Design > Library** and press a card under *Set up*. It fills the projector the canvas
   shows. If the projector's window was closed, it opens for the card and closes again after.
2. Walk to the wall and read the card.
3. Press **Next card**, beside the line about the wall, for the next question.
4. Press `Esc` in lumap or in the projector's window to take the card off. Your show is as it was.

The same four are in the output pill's menu, in a projector's **Test pattern** picker in Rig, in
the menu of its card there, and in the command palette (type "test card").

**One surface.** Drag a card onto a surface. With a card up, you can also select a surface and press
the button beside the line about the wall that has its name. The card takes that surface's shape, with black round it. The white
line of *Is it straight?* then lies on the real edge when the corners are right. Drag a corner and
the card follows when you let it rest. **On the whole projector** makes it large again.

**What a card shows is what the projector does.** A card on the whole projector is drawn one pixel
for one pixel of its window. The size it says is that window's size: when it is not the projector's
own, the display is set to another resolution in Windows. The cards about light and colour go
through the projector's **Colour & white balance**, so you see on the wall what you set there. The
other two do not.

A card is never saved in the show, and there is nothing to undo.

## Patterns that stay

Under the cards, **Test pattern** has four plain pictures: *Grid*, *Grey steps*,
*Blend check (white)* and *Black*. Use them when you need a picture up for longer, as when you
[blend two projectors](edge-blending.md). The choice is saved with the projector, and *Off* or
**Take it away** ends it. A pattern reaches the wall through the projector's window. While that is closed,
the inspector offers **Open its window**.

A show saved with a crosshair, colour bars or a checker still opens with it and shows its name until
you take it away. *Is it straight?*, *Are the colours right?* and *Is it sharp?* do their work now.

Only one thing is up at a time: a pattern chosen here takes a card off first. Neither ever shows in
show mode. A scan takes a card off before it starts, so it is never in the scan.
