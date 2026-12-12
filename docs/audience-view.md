# Looks Right From Here (`AudienceView`)

When a secondary camera carries the **`AudienceView`** role (for instance, a phone placed on the sofa or a viewer's seat), `lumap` builds its whole-room (`room_view`) warp mesh directly from the audience camera's projector correspondence map instead of Main's wall camera.

```
   Projector (P)                          Audience Camera (A)
  +-------------+                        +--------------------+
  |  warps via  | ---- light rays ---->  | Sees wall, box,    |
  | aux.map (A) |                        | and corners aligned|
  +-------------+                        +--------------------+
        ^                                          |
        +---- content drawn in A's picture --------+
              lands anamorphically across every surface!
```

## How It Works

1. Add a second camera in **Setup → Cameras** and set its role to **`Audience view`** (`Looks right from here`).
2. Scan the room: `lumap` captures both Main and the Audience camera simultaneously from a single set of Gray-code projections (`<projector>/views/<camera_id>/`).
3. Put content across the room (`room_view` in **Content → Room**).
4. `preferred_room_view()` selects the `AudienceView` camera's `ProjectorMap` and depth steps to build the projector mesh (`RoomViews::sync`), so the image lines up seamlessly across corners, bowls, and doorways from that viewer's eye, and `audience_preview_photo()` feeds both the editor and the phone remote with that camera's view.
