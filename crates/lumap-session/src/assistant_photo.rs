//! Room-photo consent gate and attachment helper for Co-Pilot tool results.
//!
//! Split from `assistant_bus.rs` to keep both files well under the line limit. A photograph is
//! attached only when a tool call explicitly asks for one **and** both explicit per-run photo
//! consent (`allow_photos`) and the show's `companion.allow_camera_view` switch are enabled.

use super::super::assistant_loop::{ImageAttachment, ToolCall};
use super::super::Editor;

/// Plain-English refusal appended when a tool call asks for a room photo without consent.
pub const ROOM_PHOTO_REFUSED: &str =
    "Room photo was not attached: allow sending room photos first.";

/// True when `call` explicitly asks to attach a room photo (`include_photo: true`).
#[must_use]
pub fn wants_room_photo(call: &ToolCall) -> bool {
    call.name == "lumap_query"
        && (call.input["query"]["include_photo"].as_bool() == Some(true)
            || call.input["include_photo"].as_bool() == Some(true))
}

/// Attaches a PNG room photo only when `call` asks for one **and** both explicit per-run
/// photo consent (`allow_photos`) and `companion.allow_camera_view` are enabled.
#[must_use]
pub fn attach_room_photo(
    editor: &Editor,
    call: &ToolCall,
    allow_photos: bool,
    pending_png: Option<(&[u8], u32, u32)>,
) -> (Option<ImageAttachment>, Option<&'static str>) {
    if !wants_room_photo(call) {
        return (None, None);
    }
    if !allow_photos || !editor.project.companion.allow_camera_view {
        return (None, Some(ROOM_PHOTO_REFUSED));
    }
    let Some((png, width, height)) = pending_png else {
        return (None, None);
    };
    if png.is_empty() || width == 0 || height == 0 {
        return (None, None);
    }
    (Some(ImageAttachment::from_png(png, width, height)), None)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod companion_query_tests {
    use super::super::*;
    use lumap_core::companion::CompanionEventKind;
    use lumap_core::project::demo_project;

    #[test]
    fn room_photo_attachment_requires_explicit_consent_and_camera_permission() {
        let mut e = Editor::new(demo_project(), None);
        let photo_call = ToolCall {
            id: "p1".into(),
            name: QUERY_TOOL.into(),
            input: json!({ "query": { "query": "ambient", "include_photo": true } }),
        };
        let plain_call = ToolCall {
            id: "p2".into(),
            name: QUERY_TOOL.into(),
            input: json!({ "query": { "query": "ambient" } }),
        };
        let fake_png: &[u8] = b"\x89PNG\r\n\x1a\nfake";

        // Non-photo query attaches nothing and emits no refusal.
        let (att, note) = attach_room_photo(&e, &plain_call, false, Some((fake_png, 2, 2)));
        assert!(att.is_none() && note.is_none());

        // Missing both consents: refused and no photo attached.
        let (att, note) = attach_room_photo(&e, &photo_call, false, Some((fake_png, 2, 2)));
        assert!(att.is_none());
        assert_eq!(note, Some(ROOM_PHOTO_REFUSED));

        // Per-run consent without companion camera permission: still refused.
        let (att, note) = attach_room_photo(&e, &photo_call, true, Some((fake_png, 2, 2)));
        assert!(att.is_none());
        assert_eq!(note, Some(ROOM_PHOTO_REFUSED));

        // Camera permission without per-run consent: still refused (also via execute_for).
        e.companion_settings(|c| c.allow_camera_view = true);
        let (att, note) = attach_room_photo(&e, &photo_call, false, Some((fake_png, 2, 2)));
        assert!(att.is_none());
        assert_eq!(note, Some(ROOM_PHOTO_REFUSED));

        let mut ledger = Vec::new();
        let mut tools = BusTools {
            editor: &mut e,
            ledger: &mut ledger,
            auto_approve_read_only: false,
            now: 0.0,
        };
        let unconsented = tools.execute_for(&photo_call, false);
        assert!(unconsented.attachment.is_none());
        assert!(unconsented.content.contains(ROOM_PHOTO_REFUSED));

        // Both consents enabled + PNG bytes: attaches image payload.
        let consented = tools.execute_with_photo(
            &photo_call,
            false,
            Actor::Assistant,
            None,
            None,
            true,
            Some((fake_png, 2, 2)),
        );
        let att = consented.attachment.unwrap();
        assert_eq!(att.media_type, "image/png");
        assert_eq!((att.width, att.height), (2, 2));
        assert!(!att.base64_data.is_empty());
        assert!(!consented.content.contains(ROOM_PHOTO_REFUSED));
    }

    #[test]
    fn companion_zones_and_events_queries_return_live_zones_and_events() {
        let mut editor = Editor::new(demo_project(), None);
        editor.companion_settings(|c| c.enabled = true);
        editor.push_companion_event(
            CompanionEventKind::UserMessage,
            "keep away from the light switch",
            None,
            None,
        );
        let zones = answer_query(&editor, &Query::CompanionZones);
        assert!(zones.get("surfaces").is_some(), "{zones}");
        assert!(zones.get("dead_zones").is_some(), "{zones}");
        assert!(zones.get("safe_spots").is_some(), "{zones}");

        let all_events = answer_query(&editor, &Query::CompanionEvents { since: None });
        let arr = all_events["events"].as_array().unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["message"], "keep away from the light switch");

        let seq = arr[0]["seq"].as_u64().unwrap();
        let none_after = answer_query(&editor, &Query::CompanionEvents { since: Some(seq) });
        assert!(none_after["events"].as_array().unwrap().is_empty());
    }

    #[test]
    fn keep_away_from_light_switch_resolves_pin_and_adds_undoable_dead_zone() {
        use lumap_core::project::Pin;
        let mut e = Editor::new(demo_project(), None);
        e.project.surfaces[0].pins.push(Pin {
            name: "light switch".into(),
            at: Vec2::new(0.25, 0.50),
        });
        let before_undo = e.history.undo_len();
        let dz = e
            .companion_avoid_pin("keep away from the light switch", None)
            .unwrap();
        assert!(dz.label.contains("light switch"));
        assert_eq!(e.project.companion.dead_zones.len(), 1);
        assert_eq!(e.history.undo_len(), before_undo + 1);
        assert!(e.undo());
        assert!(e.project.companion.dead_zones.is_empty());
    }

    #[test]
    fn memory_pin_lifecycle_safemap_nudge_zone_wake_and_dismiss_undo() {
        use lumap_core::memory_pins::{AWAKE_PIN_ALPHA, DIM_PIN_ALPHA};
        use lumap_core::project::Pin;
        let mut e = Editor::new(demo_project(), None);
        e.project.surfaces[0].pins.push(Pin {
            name: "light switch".into(),
            at: Vec2::new(0.50, 0.50),
        });
        let placed = e
            .add_memory_pin(
                "wall-left",
                [0.50, 0.50],
                "Grab keys",
                Some("front-door".into()),
                Some(2_000_000_000),
                Some("daily".into()),
            )
            .unwrap();
        assert!(placed.nudged);
        assert_eq!(placed.reason.as_deref(), Some("light switch"));

        e.tick_memory_pins(1_999_999_900, &[]);
        let dim = e.list_memory_pins(false);
        assert_eq!(dim.len(), 1);
        assert!((dim[0].brightness - DIM_PIN_ALPHA).abs() < 1e-6);

        e.tick_memory_pins(2_000_000_005, &["front-door".into()]);
        let awake = e.list_memory_pins(false);
        assert!((awake[0].brightness - AWAKE_PIN_ALPHA).abs() < 1e-6);
        assert!(awake[0].due);

        assert!(e.dismiss_memory_pin(&placed.pin.id));
        assert!(e.list_memory_pins(false).is_empty());
        assert!(e.undo());
        assert_eq!(e.list_memory_pins(false).len(), 1);
        assert!(e.dismiss_memory_pin(&placed.pin.id));
        assert!(e.restore_memory_pin(&placed.pin.id));
        assert_eq!(e.list_memory_pins(false).len(), 1);
    }

    #[test]
    fn scrub_local_paths_covers_json_escaped_backslashes_and_runs_for_full_copilot() {
        let mut e = Editor::new(demo_project(), None);
        e.path = Some(std::path::PathBuf::from(r"C:\Users\alice\night.lumap.toml"));
        e.companion_settings(|c| c.avatar_path = r"C:\Users\alice\face.png".into());
        let p = r#"{"s":"C:\\Users\\alice\\night.lumap.toml","f":"C:\\Users\\alice\\face.png"}"#;
        let c = scrub_local_paths(&e, p);
        assert!(!c.contains("alice") && c.contains("[show]") && c.contains("[face]"));
        assert_eq!(scrub_local_paths(&e, "C:/Users/alice/face.png"), "[face]");
        let mut ledger = Vec::new();
        let mut tools = BusTools {
            editor: &mut e,
            ledger: &mut ledger,
            auto_approve_read_only: false,
            now: 0.0,
        };
        let call = ToolCall {
            id: "t1".into(),
            name: HAND_OVER_TOOL.into(),
            input: json!({ "reason": r"open C:\Users\alice\night.lumap.toml" }),
        };
        let res = tools.execute_for(&call, false);
        assert!(!res.content.contains("alice") && res.content.contains("[show]"));
    }
}
