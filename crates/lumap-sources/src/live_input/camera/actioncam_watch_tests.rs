//! A watcher of an action camera that was stopped, by a turn-off say, while somebody still
//! holds it: it gives no picture and no longer keeps the stream's pictures decoded.

use super::{watch, Session};
use crate::live_input::camera::TURNED_OFF;
use crate::Frame;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

fn session() -> Arc<Session> {
    Arc::new(Session {
        slot: super::Slot::default(),
        watchers: AtomicUsize::new(0),
        hand_over: Mutex::new(None),
        called: "actioncam://192.0.2.1:8080".into(),
        taken_back: AtomicBool::new(false),
    })
}

fn picture() -> Arc<Frame> {
    Arc::new(Frame::solid(4, 2, [200, 10, 10, 255]))
}

#[test]
fn a_stopped_watcher_still_held_gives_no_picture_and_stops_the_decoding() {
    let session = session();
    let held = watch(&session, "Action camera (watch test)".into());
    let other = watch(&session, "Action camera (watch test)".into());
    session.slot.publish(picture());
    assert!(held.latest().is_some());
    assert_eq!(session.watchers.load(Ordering::Acquire), 2);

    held.stop(TURNED_OFF);
    assert!(
        held.latest().is_none(),
        "a stopped watcher gives no picture"
    );
    assert!(held.raw().is_none(), "not even as the camera sent it");
    assert_eq!(held.error().as_deref(), Some(TURNED_OFF));
    assert_eq!(
        session.watchers.load(Ordering::Acquire),
        1,
        "it no longer counts as watching"
    );
    assert!(other.latest().is_some(), "a watcher not stopped still sees");

    session.slot.publish(picture());
    assert!(held.latest().is_none(), "nor any picture that comes later");
    held.stop(TURNED_OFF);
    assert_eq!(session.watchers.load(Ordering::Acquire), 1, "stopped once");

    other.stop(TURNED_OFF);
    assert_eq!(
        session.watchers.load(Ordering::Acquire),
        0,
        "nobody watches: nothing is decoded"
    );
    assert!(
        session.slot.latest().is_none(),
        "and the last picture is gone"
    );

    drop(held);
    drop(other);
    assert_eq!(
        session.watchers.load(Ordering::Acquire),
        0,
        "dropping a stopped watcher counts nothing twice"
    );
}
