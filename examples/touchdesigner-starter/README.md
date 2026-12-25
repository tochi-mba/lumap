# lumap: TouchDesigner starter

`lumap_touchdesigner.py` builds a small network in TouchDesigner: your picture goes to the mapped
wall over Spout, and the beat, hands, controllers and touches of your room come in as channels.
The whole guide is [TouchDesigner, step by step](https://tochi-mba.github.io/lumap/docs/developers/touchdesigner.html).

1. In lumap: **Interactive** > **Game Mode** > **For game developers** > **Export Complete Game
   Kit...**, with **TouchDesigner** ticked. The script in the kit's `touchdesigner/` folder already
   knows where your kit is. (The one in lumap's `examples` folder does not: put the folder between
   the quotes of its `KIT = ""` line, with `/` and not `\`.)
2. In TouchDesigner: make a Text DAT, paste the whole script into it, right-click it, Run Script.
   A component called `lumap` appears beside it.
3. In lumap: tick **Show a game's picture on the walls (Spout)**. The example picture is on the wall.
4. Drag your own TOP onto the TOP setting of `lumap/your_picture`.

Read the room anywhere in your project: `op('lumap/room')['beat']`.

The free TouchDesigner draws at most 1280 x 1280 and is not for paid work. Written from
Derivative's documentation for the 2025 builds; nobody at lumap has run it in TouchDesigner yet.
