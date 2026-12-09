# Opening a project and its projector window in the same lab batch panics egui

When `lumap --lab` is on the Home screen and a single `POST /lab/act` batch sends `{"do": "open", ...}` followed immediately by `{"do": "open_window", "projector": "..."}`, `egui-0.37.0` panics at `egui/src/context.rs:4714` (`egui backend is implemented incorrectly - the user callback was never called`).

## What to fix

- Defer `open_window` (or viewport creation) by one frame after `open` transitions out of the Home screen so the new viewport's callback is always registered on a normal editor frame.
- Add a regression test exercising `open` + `open_window` in one lab batch from the Home screen.
