---
updated: 2026-12-22
related: [projectors.md, alignment.md]
---
# Room spots

Save how the projectors fit a room, and bring it back later or on another computer.

A room spot holds where the projectors are, their edge blends, the shapes of the surfaces, masks, pins and the scans. It does not
hold what the surfaces show.

## Saved room spots, export & import

**Before you start:** the show fits the room as you want it.

### Save a spot

1. Press **Menu > Room mappings > Save current spot...**. In Design it is also under **Tools > Mappings**, and under
   **Saved room spots** below the layers.
2. Type a name, such as the name of the room, and press **Save spot**.

**You should see:** the spot in the list, with how many projectors and surfaces it has, and "scanned" when it holds a scan.

### Bring a spot back

1. Put the projector back about where it stood.
2. **Recall a spot**: open **Menu > Room mappings** and press it. For a new show, choose it on the welcome page, under **Start from a saved spot**.
3. [Check the alignment](alignment.md), to put every corner back on the real edges.

**You should see:** your surfaces on the wall again. A surface with the same name as in the spot keeps its content. A new one gets a
grid.

### Take a spot to another computer

**Export & Import** packs a spot in a file.

1. Open **Menu > Room mappings** and press **Export mapping...**.
2. Copy the `.lumap-map.toml` file and the `.scan` folder beside it. They belong together.
3. On the other computer press **Import mapping...**, or drop the file onto the window.

**If it goes wrong:**

- lumap refuses to save a spot over the scans it is made of: choose another name or another folder, or save the show first.
- Nothing lands where it should: the projector stands somewhere else. [Scan the room](scan.md) again.
- You deleted a spot by mistake: bring it back from the welcome page before lumap closes.

<details>
<summary>How it works</summary>

Spots are kept in the `mappings` folder of lumap's settings folder, each as a `.lumap-map.toml` file with a `<name>.scan/` folder. A spot
keeps each scan whole, with its error map and the extra cameras' views.

Surfaces keep their content by their id. The spot's scans are copied whole into the show. A saved show gets each in a new folder of its
own in its scan folder, so recalling another spot brings nothing of the first along, and Undo finds the scans the show had. A show with
no file keeps its copy in a waiting folder until its first save. Whatever the show then does to its scans (a camera moved or turned, a
close-up) changes its copy, never the saved spot.

Saving a spot again copies its scans beside the old ones and swaps them in only once the copy is whole. A spot is never saved over the
folder that holds the scans it saves, nor over the open show's own scan folder.

From the command line: `lumap export-mapping`, `lumap import-mapping` and `lumap mappings`.

</details>
