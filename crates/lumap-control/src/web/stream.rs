//! The event stream, `GET /api/v1/events`: server-sent events that keep a page in step with
//! the show without it asking twice a second.
//!
//! A stream opens with the whole state as its role sees it (`state`), then sends only what
//! changed (`patch`), the assistant's new steps (`ask`, full role only), a `ping` when it has
//! been quiet for a while so the page can tell a dead link from a still show, and `bye` when
//! the remote stops. Each stream has a thread of its own, because `tiny_http` answers one
//! request at a time and a stream never finishes.

use super::roles::RemoteRole;
use super::wire::{ask_batch, diff_wire, wire_state_for_caller};
use super::RemoteState;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long a quiet stream goes before it says it is still there.
pub(super) const HEARTBEAT: Duration = Duration::from_secs(3);

/// Streams served at once. A phone that lost its Wi-Fi leaves one behind until the OS gives
/// up on it, so this is well above the phones a room has.
pub(super) const MAX_STREAMS: usize = 28;

/// Of those, the places only the people running the show (the full and show links) may take,
/// so a room full of guests never leaves the owner's phone without live state.
pub(super) const KEPT_STREAMS: usize = 4;

/// Of the rest, the places a visitor or a player (the guest and game links) may not take, so
/// the household's room link is not shut out by a party's guests: it is not one of them.
pub(super) const ROOM_STREAMS: usize = 4;

/// The streams visitors and players may hold between them.
pub(super) const GUEST_STREAMS: usize = MAX_STREAMS - KEPT_STREAMS - ROOM_STREAMS;

/// Whose place a stream takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// The full and show links: any place, the kept ones too.
    Kept,
    /// The room link: any place but the kept ones.
    Room,
    /// The guest and game links: at most [`GUEST_STREAMS`], and never a kept one.
    Guest,
}

impl Place {
    fn of(role: RemoteRole) -> Self {
        if role.runs_the_show() {
            Self::Kept
        } else if role.ends_at_party() {
            Self::Guest
        } else {
            Self::Room
        }
    }
}

/// The response head. The body is chunked so the stream can end cleanly, and the connection
/// closes with it so a browser never reuses it for a request nobody will answer.
const HEAD: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nX-Accel-Buffering: no\r\nConnection: close\r\nTransfer-Encoding: chunked\r\n\r\n";

/// The chunk that ends a chunked body.
const LAST_CHUNK: &[u8] = b"0\r\n\r\n";

#[derive(Debug, Clone)]
pub(super) struct DoneEvent {
    id: String,
    error: Option<String>,
}

struct Published {
    version: u64,
    state: Arc<RemoteState>,
    closed: bool,
    next_stream_id: u64,
    done: HashMap<String, VecDeque<DoneEvent>>,
}

/// The latest published state, and everyone waiting for the next one.
pub(super) struct Hub {
    inner: Mutex<Published>,
    changed: Condvar,
    streams: AtomicUsize,
    /// How many of those are from links that may not take a kept place.
    shared: AtomicUsize,
    /// How many of those are from visitors and players.
    guests: AtomicUsize,
}

/// One of the [`MAX_STREAMS`] places, given back when dropped.
pub(super) struct Slot {
    hub: Arc<Hub>,
    id: String,
    /// Whose place it is, so the right counts are given back.
    place: Place,
}

impl Slot {
    pub(super) fn stream_id(&self) -> &str {
        &self.id
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.hub.lock().done.remove(&self.id);
        self.hub.give_back(self.place);
    }
}

impl Hub {
    pub(super) fn new() -> Self {
        Self {
            inner: Mutex::new(Published {
                version: 1,
                state: Arc::new(RemoteState::default()),
                closed: false,
                next_stream_id: 1,
                done: HashMap::new(),
            }),
            changed: Condvar::new(),
            streams: AtomicUsize::new(0),
            shared: AtomicUsize::new(0),
            guests: AtomicUsize::new(0),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Published> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The state as last published.
    pub(super) fn snapshot(&self) -> Arc<RemoteState> {
        Arc::clone(&self.lock().state)
    }

    /// Publishes `state`. The same state again wakes nobody.
    pub(super) fn publish(&self, state: RemoteState) {
        let mut inner = self.lock();
        if *inner.state == state {
            return;
        }
        inner.state = Arc::new(state);
        inner.version += 1;
        drop(inner);
        self.changed.notify_all();
    }

    /// Ends every stream: the remote is stopping.
    pub(super) fn close(&self) {
        self.lock().closed = true;
        self.changed.notify_all();
    }

    /// Streams being served now.
    pub(super) fn streams(&self) -> usize {
        self.streams.load(Ordering::SeqCst)
    }

    /// Delivers the outcome of a tracked tap to the phone stream that sent it.
    pub(super) fn send_done(&self, stream_id: Option<&str>, id: &str, result: Result<(), String>) {
        let Some(sid) = stream_id else {
            return;
        };
        let mut inner = self.lock();
        let Some(queue) = inner.done.get_mut(sid) else {
            return;
        };
        while queue.len() >= 64 {
            queue.pop_front();
        }
        queue.push_back(DoneEvent {
            id: id.to_string(),
            error: result.err(),
        });
        drop(inner);
        self.changed.notify_all();
    }

    /// Takes a place for one more stream from a link for `role`, or `None` when the places
    /// that role may take are all taken. Only the show's own links may take the last
    /// [`KEPT_STREAMS`], and visitors and players hold at most [`GUEST_STREAMS`] between them,
    /// which leaves [`ROOM_STREAMS`] they cannot fill for the room link.
    pub(super) fn claim(self: &Arc<Self>, role: RemoteRole) -> Option<Slot> {
        // Each kind is counted by itself, so the show's own links holding their kept places
        // never cost the others one of theirs.
        let place = Place::of(role);
        let taken = |count: &AtomicUsize, most: usize| {
            let had = count.fetch_add(1, Ordering::SeqCst);
            if had >= most {
                count.fetch_sub(1, Ordering::SeqCst);
            }
            had < most
        };
        if place == Place::Guest && !taken(&self.guests, GUEST_STREAMS) {
            return None;
        }
        if place != Place::Kept && !taken(&self.shared, MAX_STREAMS - KEPT_STREAMS) {
            if place == Place::Guest {
                self.guests.fetch_sub(1, Ordering::SeqCst);
            }
            return None;
        }
        if !taken(&self.streams, MAX_STREAMS) {
            self.give_back_shared(place);
            return None;
        }
        let mut inner = self.lock();
        let id = format!("s{}", inner.next_stream_id);
        inner.next_stream_id += 1;
        inner.done.insert(id.clone(), VecDeque::new());
        drop(inner);
        Some(Slot {
            hub: Arc::clone(self),
            id,
            place,
        })
    }

    /// Gives back every count a stream in `place` held.
    fn give_back(&self, place: Place) {
        self.streams.fetch_sub(1, Ordering::SeqCst);
        self.give_back_shared(place);
    }

    /// Gives back what a stream in `place` held of the shared and the guests' counts.
    fn give_back_shared(&self, place: Place) {
        if place != Place::Kept {
            self.shared.fetch_sub(1, Ordering::SeqCst);
        }
        if place == Place::Guest {
            self.guests.fetch_sub(1, Ordering::SeqCst);
        }
    }

    /// Waits until the state is no longer version `seen`, a targeted `done` arrives, the hub
    /// closes, or `timeout` passes.
    fn wait_for(
        &self,
        seen: u64,
        stream_id: &str,
        timeout: Duration,
    ) -> (u64, Arc<RemoteState>, bool, Vec<DoneEvent>) {
        let deadline = Instant::now() + timeout;
        let mut inner = self.lock();
        while !inner.closed
            && inner.version == seen
            && inner.done.get(stream_id).is_none_or(VecDeque::is_empty)
        {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            inner = match self.changed.wait_timeout(inner, left) {
                Ok((guard, _)) => guard,
                Err(poisoned) => poisoned.into_inner().0,
            };
        }
        let done = inner
            .done
            .get_mut(stream_id)
            .map(|q| q.drain(..).collect())
            .unwrap_or_default();
        (inner.version, Arc::clone(&inner.state), inner.closed, done)
    }

    /// Waits until the state is no longer version `seen`, the hub closes, or `timeout` passes.
    /// Returns the version, the state and whether the hub is closed.
    #[cfg(test)]
    fn wait(&self, seen: u64, timeout: Duration) -> (u64, Arc<RemoteState>, bool) {
        let (v, s, c, _) = self.wait_for(seen, "", timeout);
        (v, s, c)
    }
}

/// One server-sent event as one HTTP chunk. `data` must be a single line, which JSON from
/// `serde_json` always is.
fn frame(event: &str, data: &str) -> Vec<u8> {
    let body = format!("event: {event}\ndata: {data}\n\n");
    let mut out = format!("{:x}\r\n", body.len()).into_bytes();
    out.extend_from_slice(body.as_bytes());
    out.extend_from_slice(b"\r\n");
    out
}

fn send<W: Write>(out: &mut W, event: &str, data: &str) -> std::io::Result<()> {
    out.write_all(&frame(event, data))?;
    out.flush()
}

/// Writes one stream to `out` until the hub closes (`Ok`) or the client goes away (`Err`).
/// `ask_seq` is the last assistant step the page already has.
#[cfg(test)]
pub(super) fn run_stream<W: Write>(
    out: &mut W,
    hub: &Hub,
    role: RemoteRole,
    ask_seq: u64,
    heartbeat: Duration,
) -> std::io::Result<()> {
    run_stream_for(out, hub, role, ask_seq, heartbeat, "", None)
}

/// Writes one identified stream to `out` so targeted `done` events and per-seat private hands
/// reach only this phone.
#[cfg(test)]
pub(super) fn run_stream_for<W: Write>(
    out: &mut W,
    hub: &Hub,
    role: RemoteRole,
    ask_seq: u64,
    heartbeat: Duration,
    stream_id: &str,
    caller_seat: Option<u8>,
) -> std::io::Result<()> {
    run_stream_guarded(
        out,
        hub,
        role,
        ask_seq,
        heartbeat,
        stream_id,
        caller_seat,
        None,
    )
}

/// What ends a phone's event stream before the phone goes: its remembered phone removed or
/// swept, or **Party's over** while the stream holds a guest or game link
/// ([`RemoteRole::ends_at_party`]), whose token that made new.
pub(super) struct StreamGuard {
    auth: Arc<super::auth::RemoteAuth>,
    store: Arc<super::phones::PhoneStore>,
    phone: Option<String>,
    party_at_open: u64,
    gen_at_open: u64,
}

impl StreamGuard {
    /// A guard for a stream asked for by `phone` if it is a remembered one, whose token was
    /// checked after the `party_at`th **Party's over** and at `gen_at_open` for its role.
    pub(super) fn new(
        auth: &Arc<super::auth::RemoteAuth>,
        store: &Arc<super::phones::PhoneStore>,
        phone: Option<&super::phones::KnownPhoneSummary>,
        role: RemoteRole,
        party_at: u64,
    ) -> Self {
        Self {
            auth: Arc::clone(auth),
            store: Arc::clone(store),
            phone: phone.map(|p| p.id.clone()),
            party_at_open: party_at,
            gen_at_open: auth.role_generation(role),
        }
    }

    /// The **Party's over** count a stream held to `role` tells its page, which the page sends
    /// back with what it asks for (a join, a move, a sketch stroke, a vote): only for a guest
    /// or game link, the links a party
    /// ends (the owner's seat stays at **Party's over**, so its page needs none).
    fn party_for(&self, role: RemoteRole) -> Option<u64> {
        role.ends_at_party().then_some(self.party_at_open)
    }

    /// Whether the stream held to `role` must end now. A remembered phone's open stream is
    /// its phone being heard from ([`super::phones::PhoneStore::heard_on_stream`]).
    fn ended(&self, role: RemoteRole) -> bool {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        self.phone
            .as_deref()
            .is_some_and(|id| self.store.heard_on_stream(id, now))
            || (role.ends_at_party() && self.store.parties() != self.party_at_open)
            || self.auth.role_generation(role) != self.gen_at_open
    }
}

/// The first `state` a stream sends: the wire state, the stream's `client` id, and the
/// **Party's over** count of a party's link ([`StreamGuard::party_for`]). Both are said once:
/// a party's stream ends at its **Party's over**, and the page keeps them until it reconnects.
fn first_state(wire: &Value, stream_id: &str, party: Option<u64>) -> Value {
    let mut init = wire.clone();
    if let Some(obj) = init.as_object_mut() {
        if !stream_id.is_empty() {
            obj.insert("client".into(), Value::String(stream_id.to_string()));
        }
        if let Some(party) = party {
            obj.insert("party".into(), Value::from(party));
        }
    }
    init
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run_stream_guarded<W: Write>(
    out: &mut W,
    hub: &Hub,
    role: RemoteRole,
    mut ask_seq: u64,
    heartbeat: Duration,
    stream_id: &str,
    caller_seat: Option<u8>,
    guard: Option<&StreamGuard>,
) -> std::io::Result<()> {
    out.write_all(HEAD.as_bytes())?;
    out.flush()?;
    let mut seen = 0;
    let mut last: Option<Value> = None;
    let mut last_private_hand: Option<String> = None;
    let mut spoke = Instant::now();
    loop {
        if guard.is_some_and(|g| g.ended(role)) {
            send(out, "bye", r#"{"reason":"revoked"}"#)?;
            out.write_all(LAST_CHUNK)?;
            return out.flush();
        }
        let mut wait_cap = heartbeat.saturating_sub(spoke.elapsed());
        if guard.is_some() {
            wait_cap = wait_cap.min(Duration::from_millis(250));
        }
        let (version, state, closed, done) = hub.wait_for(seen, stream_id, wait_cap);
        let revoked = guard.is_some_and(|g| g.ended(role));
        if closed || revoked {
            let reason = if revoked {
                r#"{"reason":"revoked"}"#
            } else {
                "{}"
            };
            send(out, "bye", reason)?;
            out.write_all(LAST_CHUNK)?;
            return out.flush();
        }
        let mut said = false;
        if version != seen {
            seen = version;
            let is_paired = guard.is_some_and(|g| g.phone.is_some());
            let wire = wire_state_for_caller(&state, role, caller_seat, is_paired);
            let event = match &last {
                None => {
                    let party = guard.and_then(|g| g.party_for(role));
                    Some(("state", first_state(&wire, stream_id, party).to_string()))
                }
                Some(prev) => diff_wire(prev, &wire).map(|patch| ("patch", patch.to_string())),
            };
            if let Some((name, data)) = event {
                send(out, name, &data)?;
                said = true;
            }
            last = Some(wire);
            let seat_hand =
                caller_seat.and_then(|s| state.player_hands.iter().find(|h| h.seat == s));
            if let Some((ev_name, ev_data)) =
                super::second_screen::player_private_sse_event(seat_hand, role, caller_seat)
            {
                if last_private_hand.as_deref() != Some(ev_data.as_str()) {
                    send(out, ev_name, &ev_data)?;
                    last_private_hand = Some(ev_data);
                    said = true;
                }
            }
            if role == RemoteRole::Full {
                if let Some(batch) = ask_batch(state.assistant.as_ref(), &mut ask_seq) {
                    send(out, "ask", &batch.to_string())?;
                    said = true;
                }
            }
        }
        for ev in done {
            let data = match ev.error {
                None => serde_json::json!({ "id": ev.id, "ok": true }),
                Some(err) => serde_json::json!({ "id": ev.id, "ok": false, "error": err }),
            };
            send(out, "done", &data.to_string())?;
            said = true;
        }
        if said {
            spoke = Instant::now();
        } else if spoke.elapsed() >= heartbeat {
            send(out, "ping", "1")?;
            spoke = Instant::now();
        }
    }
}

/// What a phone past its limit is told, in the stream's own words or in the refusal's.
pub(super) const ROOM_FULL: &str = "The room is full - try again in a moment";

/// What a page that asked for an event stream gets when there is no place for it: one `full`
/// event on a stream that ends at once. A page can read that; it cannot read a 503, which its
/// browser only reports as a link that failed, so it would say "Reconnecting..." for ever.
const FULL_STREAM: &str = "retry: 5000\nevent: full\ndata: {}\n\n";

/// True when the request says it reads event streams, as a browser's `EventSource` does.
fn reads_event_streams(request: &tiny_http::Request) -> bool {
    request.headers().iter().any(|h| {
        h.field.equiv("Accept")
            && h.value
                .as_str()
                .to_ascii_lowercase()
                .contains("text/event-stream")
    })
}

/// Answers `request` with an event stream on a thread of its own. When the places its role
/// may take are all taken, a page is told so in a `full` event it can read ([`FULL_STREAM`])
/// and anything else gets a 503 that says the same.
pub(super) fn serve(
    request: tiny_http::Request,
    hub: &Arc<Hub>,
    role: RemoteRole,
    ask_seq: u64,
    caller_seat: Option<u8>,
    guard: StreamGuard,
) {
    let Some(slot) = hub.claim(role) else {
        if reads_event_streams(&request) {
            super::send_http_text_opt(
                request,
                200,
                "text/event-stream",
                FULL_STREAM.into(),
                None,
                true,
            );
        } else {
            super::send_http_text_opt(
                request,
                503,
                "application/json",
                serde_json::json!({ "error": ROOM_FULL, "room_full": true }).to_string(),
                None,
                true,
            );
        }
        return;
    };
    let hub = Arc::clone(hub);
    // If the thread cannot start, the request is dropped with the closure and tiny_http
    // answers 500 for it.
    let _ = std::thread::Builder::new()
        .name("lumap-remote-events".into())
        .spawn(move || {
            let mut out = request.into_writer();
            if let Err(e) = run_stream_guarded(
                &mut out,
                &hub,
                role,
                ask_seq,
                HEARTBEAT,
                slot.stream_id(),
                caller_seat,
                Some(&guard),
            ) {
                log::debug!("phone remote: an event stream ended: {e}");
            }
            drop(slot);
        });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::params::ParamValue;
    use serde_json::json;

    /// A client that reacts to what it is sent: `on_event` runs after every write, with
    /// everything written so far, and may publish or close.
    struct Client<'a, F: FnMut(&Hub, &str)> {
        hub: &'a Hub,
        seen: Vec<u8>,
        on_event: F,
    }

    impl<F: FnMut(&Hub, &str)> Write for Client<'_, F> {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.seen.extend_from_slice(buf);
            let text = String::from_utf8_lossy(&self.seen).into_owned();
            (self.on_event)(self.hub, &text);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    struct Gone;

    impl Write for Gone {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn named(name: &str, master: f64) -> RemoteState {
        let mut state = RemoteState {
            name: name.into(),
            ..RemoteState::default()
        };
        state
            .params
            .insert("/show/master".into(), ParamValue::Number(master));
        state
    }

    #[test]
    fn an_event_is_one_chunk() {
        let bytes = frame("ping", "1");
        assert_eq!(bytes, b"15\r\nevent: ping\ndata: 1\n\n\r\n");
        let text = String::from_utf8(frame("state", "{\"a\":1}")).unwrap();
        let (size, rest) = text.split_once("\r\n").unwrap();
        let body = rest.strip_suffix("\r\n").unwrap();
        assert_eq!(usize::from_str_radix(size, 16).unwrap(), body.len());
        assert_eq!(body, "event: state\ndata: {\"a\":1}\n\n");
    }

    #[test]
    fn publishing_the_same_state_wakes_nobody() {
        let hub = Hub::new();
        let (v0, state, closed) = hub.wait(0, Duration::ZERO);
        assert_eq!((v0, closed), (1, false));
        assert_eq!(*state, RemoteState::default());
        hub.publish(RemoteState::default());
        assert_eq!(hub.wait(v0, Duration::ZERO).0, v0, "nothing new");
        hub.publish(named("One", 1.0));
        let (v1, state, _) = hub.wait(v0, Duration::from_secs(5));
        assert_eq!(v1, v0 + 1);
        assert_eq!(state.name, "One");
        assert_eq!(hub.snapshot().name, "One");
        hub.publish(named("One", 1.0));
        assert_eq!(hub.wait(v1, Duration::from_millis(5)).0, v1);
        hub.close();
        assert!(hub.wait(v1, Duration::from_secs(5)).2);
    }

    #[test]
    fn only_so_many_streams_at_once() {
        let hub = Arc::new(Hub::new());
        let mut slots: Vec<Slot> = (0..MAX_STREAMS)
            .map(|_| hub.claim(RemoteRole::Full).unwrap())
            .collect();
        assert_eq!(hub.streams(), MAX_STREAMS);
        assert!(hub.claim(RemoteRole::Full).is_none(), "one too many");
        assert_eq!(hub.streams(), MAX_STREAMS, "a refusal takes no place");
        slots.pop();
        assert_eq!(hub.streams(), MAX_STREAMS - 1);
        assert!(hub.claim(RemoteRole::Full).is_some());
        drop(slots);
        assert_eq!(hub.streams(), 0);
    }

    #[test]
    fn a_room_full_of_guests_leaves_streams_for_the_show_and_for_the_room() {
        let hub = Arc::new(Hub::new());
        let mut guests: Vec<Slot> = (0..GUEST_STREAMS)
            .map(|i| {
                let role = if i % 2 == 0 {
                    RemoteRole::Guest
                } else {
                    RemoteRole::Game
                };
                hub.claim(role).unwrap()
            })
            .collect();
        assert!(
            hub.claim(RemoteRole::Guest).is_none(),
            "a guest took a place that is not a guest's"
        );
        assert!(hub.claim(RemoteRole::Game).is_none());
        assert_eq!(hub.streams(), GUEST_STREAMS, "a refusal takes no place");
        // The room link is not a guest: its places are still there, and only those.
        let rooms: Vec<Slot> = (0..ROOM_STREAMS)
            .map(|_| hub.claim(RemoteRole::Room).unwrap())
            .collect();
        assert!(
            hub.claim(RemoteRole::Room).is_none(),
            "the room link took a kept place"
        );
        assert_eq!(hub.streams(), MAX_STREAMS - KEPT_STREAMS);
        // The owner's and the show link's places were kept.
        let kept: Vec<Slot> = (0..KEPT_STREAMS)
            .map(|i| {
                let role = if i % 2 == 0 {
                    RemoteRole::Full
                } else {
                    RemoteRole::Show
                };
                hub.claim(role).unwrap()
            })
            .collect();
        assert!(hub.claim(RemoteRole::Full).is_none(), "one too many");
        assert_eq!(hub.streams(), MAX_STREAMS);
        guests.pop();
        assert!(
            hub.claim(RemoteRole::Guest).is_some(),
            "a freed guest place"
        );
        drop((kept, rooms, guests));
        assert_eq!(hub.streams(), 0);
        // Every count went back: the room can fill again exactly as before.
        let again: Vec<Slot> = (0..GUEST_STREAMS)
            .map(|_| hub.claim(RemoteRole::Guest).unwrap())
            .collect();
        assert!(hub.claim(RemoteRole::Guest).is_none());
        assert!(hub.claim(RemoteRole::Room).is_some());
        drop(again);
    }

    #[test]
    fn a_stream_sends_the_state_then_only_what_changed_then_goodbye() {
        let hub = Hub::new();
        let mut first = named("Studio", 1.0);
        first.assistant = Some(json!({
            "running": true,
            "latest_seq": 1,
            "events": [{ "seq": 1, "kind": "prompt", "title": "Asked", "detail": "Align" }],
        }));
        hub.publish(first.clone());
        let mut step = 0;
        let mut client = Client {
            hub: &hub,
            seen: Vec::new(),
            on_event: |hub: &Hub, text: &str| {
                // Each step waits for its event, then causes the next one.
                if step == 0 && text.contains("event: ask") {
                    step = 1;
                    let mut next = first.clone();
                    next.params
                        .insert("/show/master".into(), ParamValue::Number(0.25));
                    hub.publish(next);
                } else if step == 1 && text.contains("event: patch") {
                    step = 2;
                } else if step == 2 && text.contains("event: ping") {
                    step = 3;
                    hub.close();
                }
            },
        };
        run_stream(
            &mut client,
            &hub,
            RemoteRole::Full,
            0,
            Duration::from_millis(20),
        )
        .unwrap();
        let text = String::from_utf8(client.seen).unwrap();
        assert_eq!(step, 3, "every step happened");
        assert!(text.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(text.contains("Content-Type: text/event-stream\r\n"));
        assert!(text.contains("Transfer-Encoding: chunked\r\n"));
        let order: Vec<usize> = [
            "event: state",
            "event: ask",
            "event: patch",
            "event: ping",
            "event: bye",
        ]
        .iter()
        .map(|needle| text.find(needle).unwrap_or(usize::MAX))
        .collect();
        assert!(order.iter().all(|at| *at != usize::MAX), "{text}");
        assert!(
            order.windows(2).all(|w| w[0] < w[1]),
            "out of order: {text}"
        );
        assert_eq!(text.matches("event: state").count(), 1, "the state once");
        assert!(text.contains(r#""name":"Studio""#) && text.contains(r#""role":"full""#));
        assert!(
            text.contains(r#"data: {"params":{"/show/master":0.25}}"#),
            "the patch names the one value that changed: {text}"
        );
        assert!(text.contains(r#""title":"Asked""#));
        assert!(text.ends_with("0\r\n\r\n"), "the chunked body is ended");
    }

    #[test]
    fn a_scoped_stream_never_carries_what_its_role_may_not_see() {
        let hub = Hub::new();
        let mut state = named("Studio", 1.0);
        state.assistant =
            Some(json!({ "latest_seq": 1, "events": [{ "seq": 1, "title": "Secret" }] }));
        hub.publish(state.clone());
        let mut changed = false;
        let mut client = Client {
            hub: &hub,
            seen: Vec::new(),
            on_event: |hub: &Hub, text: &str| {
                if !changed && text.contains("event: state") {
                    changed = true;
                    // The master moves, which a guest is not told: no patch, only a ping.
                    let mut next = state.clone();
                    next.params
                        .insert("/show/master".into(), ParamValue::Number(0.1));
                    hub.publish(next);
                } else if text.contains("event: ping") {
                    hub.close();
                }
            },
        };
        run_stream(
            &mut client,
            &hub,
            RemoteRole::Guest,
            0,
            Duration::from_millis(20),
        )
        .unwrap();
        let text = String::from_utf8(client.seen).unwrap();
        assert!(changed);
        assert!(text.contains(r#""role":"guest""#));
        for hidden in ["Secret", "event: ask", "event: patch", "/show/master"] {
            assert!(!text.contains(hidden), "a guest was sent {hidden}: {text}");
        }
        assert!(text.contains("event: bye"));
    }

    #[test]
    fn a_client_that_went_away_ends_its_stream() {
        let hub = Hub::new();
        let err = run_stream(&mut Gone, &hub, RemoteRole::Full, 0, HEARTBEAT).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::BrokenPipe);
    }

    #[test]
    fn a_closed_hub_says_goodbye_at_once() {
        let hub = Hub::new();
        hub.close();
        let mut out = Vec::new();
        run_stream(&mut out, &hub, RemoteRole::Show, 0, HEARTBEAT).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("event: bye\ndata: {}\n\n"));
        assert!(!text.contains("event: state"));
        assert!(text.ends_with("0\r\n\r\n"));
    }
}
