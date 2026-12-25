//! A guest's page is sent the sketchpad as a guest may see it: over the real socket, the first
//! state of the event stream and `GET /api/sketch` carry no labels of the wall items and
//! neither the names nor the strokes of walls the guest may not draw on, while the owner's
//! carry all of them.

use super::*;
use lumap_control::web::roles::RemoteRole;
use lumap_core::project::{demo_project, Piece};
use lumap_core::sketchpad::{SketchThickness, PROJECTOR_PALETTE};
use std::io::{Read, Write};

const LABEL: &str = "label-only-the-room-tab-sees";

fn token_in(url: &str) -> String {
    url.split("token=").nth(1).unwrap()[..32].to_string()
}

/// The `data:` of the first `event: state` the event stream sends to `token`'s link.
fn first_state(port: u16, token: &str) -> serde_json::Value {
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(std::time::Duration::from_secs(10)))
        .unwrap();
    write!(
        s,
        "GET /api/v1/events HTTP/1.1\r\nHost: x\r\nAccept: text/event-stream\r\nCookie: lumap_session={token}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut seen = String::new();
    let mut buf = [0u8; 8192];
    loop {
        if let Some(at) = seen.find("event: state") {
            let rest = &seen[at..];
            if let Some(end) = rest.find("\n\n") {
                let data: String = rest[..end]
                    .lines()
                    .filter_map(|l| l.strip_prefix("data:"))
                    .map(str::trim_start)
                    .collect();
                return serde_json::from_str(&data).unwrap();
            }
        }
        let n = s.read(&mut buf).unwrap();
        assert!(n > 0, "the stream ended before its state: {seen}");
        seen.push_str(&String::from_utf8_lossy(&buf[..n]));
    }
}

fn get_sketch(port: u16, token: &str) -> String {
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        s,
        "GET /api/sketch HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {token}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut resp = String::new();
    s.read_to_string(&mut resp).unwrap();
    assert!(resp.starts_with("HTTP/1.1 200"), "{resp}");
    resp.split_once("\r\n\r\n")
        .map_or("", |(_, b)| b)
        .to_string()
}

#[test]
fn a_guests_stream_carries_no_wall_item_labels_and_the_owners_does() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = Editor::new(demo_project(), None);
    e.use_phone_store_dir(dir.path());
    let open_wall = e.project.surfaces[0].id.clone();
    let closed_wall = e.project.surfaces[1].id.clone();
    let source = e.project.sources[0].id.clone();
    e.project
        .ambient
        .pieces
        .push(Piece::new(LABEL, &open_wall, &source));
    // Guests may draw on the first wall only; the owner has kept a stroke on the second.
    assert!(e.set_allow_guest_sketch(true));
    assert!(e.set_sketch_allowed_surfaces(vec![open_wall.clone()]));
    let kept = SketchStroke::new(
        "owners-stroke",
        &closed_wall,
        SketchBrush::KeepSketch,
        SketchThickness::Medium,
        PROJECTOR_PALETTE[1],
        vec![[0.2, 0.2], [0.8, 0.8]],
        "owner",
        0.0,
    );
    e.save_sketch_stroke(kept, 1.0).unwrap();

    e.start_ephemeral_remote();
    e.poll_remote(2.0);
    let port = e.remote.as_ref().unwrap().addr().port();
    let guest = token_in(&e.remote_role_url(RemoteRole::Guest).unwrap());
    let full = token_in(&e.remote_url().unwrap());

    let owners = first_state(port, &full);
    let owners_sketch = owners["sketch"].to_string();
    assert!(owners_sketch.contains(LABEL), "{owners_sketch}");
    assert!(owners_sketch.contains("owners-stroke"));
    assert_eq!(owners["sketch"]["can_clear"], true);

    let guests = first_state(port, &guest);
    let guests_sketch = guests["sketch"].to_string();
    assert!(
        guests["sketch"].is_object(),
        "a guest still gets the sketchpad"
    );
    assert!(!guests_sketch.contains(LABEL), "{guests_sketch}");
    assert!(
        guests["wall_items"].is_null(),
        "the Room tab's items are not sent"
    );
    assert!(!guests_sketch.contains("owners-stroke"));
    assert_eq!(guests["sketch"]["can_clear"], false);
    assert_eq!(guests["sketch"]["can_configure"], false);
    let walls = guests["sketch"]["surfaces"].as_array().unwrap();
    let allowed = |id: &str| {
        walls
            .iter()
            .find(|w| w["id"] == id)
            .map(|w| w["allowed"].clone())
    };
    assert_eq!(allowed(&open_wall), Some(serde_json::Value::Bool(true)));
    assert_eq!(
        allowed(&closed_wall),
        None,
        "a wall the guest may not draw on is not named"
    );
    assert_eq!(walls.len(), 1);
    assert_eq!(
        guests["sketch"]["allowed_surfaces"],
        serde_json::json!([open_wall.clone()])
    );
    assert!(guests["surface_names"].is_null());
    // The owner's view still names both walls.
    assert!(owners["sketch"]["surfaces"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["id"] == closed_wall.as_str()));

    // The sketchpad's own route says the same to each link.
    assert!(get_sketch(port, &full).contains(LABEL));
    let guest_get = get_sketch(port, &guest);
    assert!(!guest_get.contains(LABEL), "{guest_get}");
    assert!(!guest_get.contains("owners-stroke"));
    let guest_view: serde_json::Value = serde_json::from_str(&guest_get).unwrap();
    let ids: Vec<&str> = guest_view["surfaces"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|w| w["id"].as_str())
        .collect();
    assert_eq!(ids, vec![open_wall.as_str()]);
}
