//! OSC through the real server on localhost: a blackout behind a flood, and what is answered
//! when a message is refused.

use super::super::editor_ops::{OSC_PER_FRAME, OSC_TRANSPORT_PER_FRAME, OSC_WAITING_MAX};
use super::super::tests::rosc_packet;
use super::*;
use crate::record::Ask;
use lumap_control::OscServer;
use lumap_core::project::demo_project;
use std::net::{SocketAddr, UdpSocket};

fn osc_editor() -> (Editor, UdpSocket, SocketAddr) {
    let mut e = Editor::new(demo_project(), None);
    e.osc = Some(OscServer::bind("127.0.0.1:0").unwrap());
    let addr = e.osc.as_ref().unwrap().local_addr();
    (e, UdpSocket::bind("127.0.0.1:0").unwrap(), addr)
}

/// One datagram holding `messages` as a bundle.
fn bundle(messages: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"#bundle\0".to_vec();
    out.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 1]);
    for m in messages {
        out.extend_from_slice(&u32::try_from(m.len()).unwrap().to_be_bytes());
        out.extend_from_slice(m);
    }
    out
}

/// A message with no value, or with one text value.
fn message(addr: &str, text: Option<&str>) -> Vec<u8> {
    fn pad(mut s: Vec<u8>) -> Vec<u8> {
        s.push(0);
        while !s.len().is_multiple_of(4) {
            s.push(0);
        }
        s
    }
    let mut out = pad(addr.as_bytes().to_vec());
    match text {
        Some(t) => {
            out.extend(pad(b",s".to_vec()));
            out.extend(pad(t.as_bytes().to_vec()));
        }
        None => out.extend(pad(b",".to_vec())),
    }
    out
}

/// Waits until the server has handed over `count` messages (they wait in the editor's queue),
/// without running any.
fn wait_for(e: &mut Editor, count: usize) {
    for _ in 0..500 {
        let server = e.osc.as_ref().unwrap();
        let got = server.drain();
        e.bus.osc_waiting.extend(got);
        if e.bus.osc_waiting.len() >= count {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("only {} of {count} arrived", e.bus.osc_waiting.len());
}

/// 5,100 fader values in bundles of 300 (small enough for every system to send), paced so the
/// socket never has to let one go.
fn flood(client: &UdpSocket, addr: SocketAddr) -> usize {
    let faders: Vec<Vec<u8>> = (0..300_u16)
        .map(|i| rosc_packet("/show/master", f32::from(i) / 1000.0))
        .collect();
    let datagram = bundle(&faders);
    for _ in 0..17 {
        client.send_to(&datagram, addr).unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    300 * 17
}

#[test]
fn a_blackout_behind_a_flood_of_faders_lands_in_the_next_frame() {
    let (mut e, client, addr) = osc_editor();
    let sent = flood(&client, addr);
    assert!(sent > OSC_WAITING_MAX, "more than the queue keeps");
    client
        .send_to(&rosc_packet("/show/blackout", 1.0), addr)
        .unwrap();
    wait_for(&mut e, sent + 1);
    assert!(!e.project.blackout);
    // One frame: the wall is black, though thousands of fader values came first.
    let ran = e.poll_osc();
    assert!(e.project.blackout, "blackout ran in the first frame");
    assert!(ran <= OSC_PER_FRAME + 1, "one frame ran {ran}");
    assert_eq!(
        e.bus.osc_waiting(),
        OSC_WAITING_MAX,
        "the oldest faders went"
    );
    let let_go = sent - OSC_PER_FRAME - OSC_WAITING_MAX;
    assert_eq!(
        e.bus.osc_refused().let_go_line(),
        Some(format!(
            "{let_go} OSC messages let go: they came faster than lumap could run them"
        ))
    );
    // And it stays black while the rest of the flood runs out.
    for _ in 0..200 {
        e.poll_osc();
        assert!(e.project.blackout);
        if e.bus.osc_waiting() == 0 {
            break;
        }
    }
    assert_eq!(e.bus.osc_waiting(), 0);
}

#[test]
fn a_blackout_at_the_end_of_one_big_bundle_runs_first() {
    let (mut e, client, addr) = osc_editor();
    let mut messages: Vec<Vec<u8>> = (0..300_u16)
        .map(|i| rosc_packet("/show/master", f32::from(i) / 1000.0))
        .collect();
    messages.push(message("/show/blackout", None));
    client.send_to(&bundle(&messages), addr).unwrap();
    wait_for(&mut e, 301);
    e.poll_osc();
    assert!(e.project.blackout, "a bare /show/blackout is a press");
    assert_eq!(e.bus.osc_waiting(), 300 - OSC_PER_FRAME);
}

#[test]
fn of_two_blackouts_in_one_frame_the_newer_is_the_one_that_stays() {
    let (mut e, client, addr) = osc_editor();
    for value in [1.0, 0.0] {
        client
            .send_to(&rosc_packet("/show/blackout", value), addr)
            .unwrap();
    }
    wait_for(&mut e, 2);
    e.poll_osc();
    assert!(!e.project.blackout, "on, then off: off");
    for value in [0.0, 1.0] {
        client
            .send_to(&rosc_packet("/show/blackout", value), addr)
            .unwrap();
    }
    wait_for(&mut e, 2);
    e.poll_osc();
    assert!(e.project.blackout, "off, then on: on");
}

#[test]
fn a_blackout_with_a_value_nobody_can_use_never_cancels_a_good_one() {
    let (mut e, client, addr) = osc_editor();
    client
        .send_to(&rosc_packet("/show/blackout", 1.0), addr)
        .unwrap();
    client
        .send_to(&message("/show/blackout", Some("maybe")), addr)
        .unwrap();
    wait_for(&mut e, 2);
    e.poll_osc();
    assert!(e.project.blackout);
    assert_eq!(
        e.bus.osc_refused().last(),
        Some("/show/blackout cannot take the text \"maybe\": it takes on or off (1 or 0)")
    );
}

#[test]
fn a_stop_behind_a_flood_runs_in_the_next_frame_and_is_not_let_go() {
    let (mut e, client, addr) = osc_editor();
    e.store_cue("first", 600.0);
    e.set_param("/show/master", ParamValue::Number(0.2));
    e.commit();
    e.store_cue("second", 600.0);
    let now = e.sources.time();
    assert!(e.cue_go(0, now));
    assert!(e.cues.is_fading(), "a long fade is running");
    let sent = flood(&client, addr);
    client.send_to(&message("/cue/stop", None), addr).unwrap();
    wait_for(&mut e, sent + 1);
    e.poll_osc();
    assert!(!e.cues.is_fading(), "stop ran in the first frame");
}

#[test]
fn the_queue_keeps_the_transport_and_lets_the_oldest_faders_go() {
    let patch = |addr: &str| ParamPatch {
        address: lumap_core::params::ParamAddress::parse(addr).unwrap(),
        value: ParamValue::Number(1.0),
    };
    let mut waiting: VecDeque<ParamPatch> = VecDeque::new();
    // More presses of GO than one frame runs, then more faders than the queue keeps.
    waiting.extend((0..OSC_TRANSPORT_PER_FRAME + 5).map(|_| patch("/cue/go")));
    waiting.extend((0..OSC_WAITING_MAX + OSC_PER_FRAME + 10).map(|_| patch("/show/master")));
    waiting.push_back(patch("/show/blackout"));
    let (run, let_go) = take_for_frame(&mut waiting);
    assert_eq!(run[0].address.to_string(), "/show/blackout");
    assert_eq!(run.len(), 1 + OSC_TRANSPORT_PER_FRAME + OSC_PER_FRAME);
    assert_eq!(let_go, 15);
    assert_eq!(waiting.len(), OSC_WAITING_MAX);
    assert_eq!(
        waiting.iter().filter(|p| urgency(p) == Urgency::Go).count(),
        5,
        "no GO was let go"
    );
    // A queue of nothing but the transport still ends at its limit.
    let mut only: VecDeque<ParamPatch> = (0..OSC_WAITING_MAX + OSC_TRANSPORT_PER_FRAME + 3)
        .map(|_| patch("/cue/go"))
        .collect();
    let (_, let_go) = take_for_frame(&mut only);
    assert_eq!((let_go, only.len()), (3, OSC_WAITING_MAX));
}

#[test]
fn an_older_blackout_never_runs_after_the_newest_however_full_the_queue_is() {
    let patch = |addr: &str, value: f64| ParamPatch {
        address: lumap_core::params::ParamAddress::parse(addr).unwrap(),
        value: ParamValue::Number(value),
    };
    // More GO than the queue keeps, with an off before and behind them, and the on sent last.
    let mut waiting: VecDeque<ParamPatch> = VecDeque::from([patch("/show/blackout", 0.0)]);
    waiting
        .extend((0..OSC_WAITING_MAX + OSC_TRANSPORT_PER_FRAME + 5).map(|_| patch("/cue/go", 1.0)));
    waiting.push_back(patch("/show/blackout", 0.0));
    waiting.push_back(patch("/show/blackout", 1.0));
    let (run, let_go) = take_for_frame(&mut waiting);
    assert_eq!(run[0], patch("/show/blackout", 1.0), "the newest, first");
    assert_eq!(run.len(), 1 + OSC_TRANSPORT_PER_FRAME);
    assert_eq!((let_go, waiting.len()), (5, OSC_WAITING_MAX));
    let later = run[1..].iter().chain(&waiting);
    assert_eq!(
        later.filter(|p| urgency(p) == Urgency::Blackout).count(),
        0,
        "no older one is left to run in this frame or a later one"
    );
}

#[test]
fn a_go_sent_with_a_blackout_moves_the_show_on_in_the_dark() {
    let (mut e, client, addr) = osc_editor();
    let id = e.store_cue("first", 0.0);
    let go = message(&format!("/cue/{id}/go"), None);
    let packet = bundle(&[message("/show/blackout", None), go]);
    client.send_to(&packet, addr).unwrap();
    wait_for(&mut e, 2);
    e.poll_osc();
    let live = e.cues.current.map(|i| e.project.cues[i].id.clone());
    assert_eq!(live, Some(id), "GO ran");
    assert!(e.project.blackout);
    e.tick_show(e.sources.time() + 1.0);
    assert!(
        e.project.blackout,
        "and its fade does not lift the blackout"
    );
}

#[test]
fn a_blackout_behind_forty_gos_lands_in_one_frame_and_every_go_still_runs_in_order() {
    let (mut e, client, addr) = osc_editor();
    let go_to: Vec<String> = (0..40)
        .map(|i| {
            let id = e.store_cue(&format!("go{i}"), 0.0);
            format!("/cue/{id}/go")
        })
        .collect();
    let mut messages: Vec<Vec<u8>> = go_to.iter().map(|a| message(a, None)).collect();
    messages.push(message("/show/blackout", None));
    client.send_to(&bundle(&messages), addr).unwrap();
    wait_for(&mut e, 41);
    // The blackout and the first eight.
    assert_eq!(e.poll_osc(), 1 + 8);
    assert!(e.project.blackout, "dark after one frame");
    let mut ran = 8;
    loop {
        let live = e.cues.current.map(|i| e.project.cues[i].id.clone());
        assert_eq!(
            live.map(|id| format!("/cue/{id}/go")).as_ref(),
            Some(&go_to[ran - 1]),
            "the last of the {ran} that ran"
        );
        let waiting: Vec<String> = e
            .bus
            .osc_waiting
            .iter()
            .map(|p| p.address.to_string())
            .collect();
        assert_eq!(waiting, go_to[ran..], "the rest wait in the order sent");
        assert!(e.project.blackout, "no GO lifts it");
        if waiting.is_empty() {
            break;
        }
        assert_eq!(e.poll_osc(), 8, "eight a frame");
        ran += 8;
    }
    assert_eq!(ran, 40);
    assert_eq!(e.bus.osc_refused().total(), 0);
}

/// The next `/lumap/error` on `listener`: the sentence and the count.
fn next_error(listener: &UdpSocket) -> Option<(String, i32)> {
    let mut buf = [0u8; 2048];
    let (n, _) = listener.recv_from(&mut buf).ok()?;
    let bytes = &buf[..n];
    assert!(bytes.starts_with(b"/lumap/error\0"), "{bytes:?}");
    // "/lumap/error" padded to 16, ",si" padded to 4, the string padded, a big-endian int.
    assert_eq!(&bytes[16..20], b",si\0");
    let text = &bytes[20..n - 4];
    let end = text.iter().position(|b| *b == 0).unwrap();
    let count = i32::from_be_bytes(bytes[n - 4..].try_into().unwrap());
    Some((String::from_utf8(text[..end].to_vec()).unwrap(), count))
}

#[test]
fn a_refused_message_is_counted_said_and_answered_at_most_once_a_second() {
    let (mut e, client, addr) = osc_editor();
    let listener = UdpSocket::bind("127.0.0.1:0").unwrap();
    listener
        .set_read_timeout(Some(Duration::from_millis(300)))
        .unwrap();
    e.set_feedback(&listener.local_addr().unwrap().to_string())
        .unwrap();

    // A good one first: nothing is refused, nothing is said.
    client
        .send_to(&rosc_packet("/show/master", 0.5), addr)
        .unwrap();
    wait_for(&mut e, 1);
    assert_eq!(e.poll_osc(), 1);
    assert_eq!(e.bus.osc_refused().total(), 0);
    let mut buf = [0u8; 256];
    let (n, _) = listener.recv_from(&mut buf).unwrap();
    assert!(
        buf[..n].starts_with(b"/show/master\0"),
        "the echo of the change"
    );

    // An address nobody has, the wrong kind of value, and a value OSC cannot carry to lumap.
    client
        .send_to(&rosc_packet("/surfce/logo/opacity", 0.5), addr)
        .unwrap();
    client
        .send_to(&message("/show/master", Some("loud")), addr)
        .unwrap();
    wait_for(&mut e, 2);
    client
        .send_to(&rosc_packet("/show/master", f32::NAN), addr)
        .unwrap();
    // Not a patch, so it never waits in the queue: give the server a moment to read it.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(e.poll_osc(), 0);
    let refused = e.bus.osc_refused();
    assert_eq!(refused.total(), 3);
    assert_eq!(
        refused.last(),
        Some("/show/master cannot take the text \"loud\": it takes a number")
    );
    assert_eq!(
        e.status,
        "3 OSC messages refused. Last: /show/master cannot take the text \"loud\": it takes a \
         number"
    );
    let (sentence, count) = next_error(&listener).unwrap();
    assert_eq!(
        sentence,
        "/show/master cannot take the text \"loud\": it takes a number"
    );
    assert_eq!(count, 3);
    assert!(next_error(&listener).is_none(), "one answer for the three");

    // Another within the second is counted and waits its turn.
    client
        .send_to(&rosc_packet("/surfce/logo/opacity", 0.5), addr)
        .unwrap();
    wait_for(&mut e, 1);
    e.status = "something else".into();
    e.poll_osc();
    assert_eq!(e.bus.osc_refused().total(), 4);
    assert_eq!(e.status, "something else");
    assert!(next_error(&listener).is_none());
    // A second later it is said.
    e.say_osc_refusals(Instant::now() + REFUSALS_SAID_EVERY);
    assert_eq!(
        e.status,
        "something else 4 OSC messages refused. Last: /surfce/logo/opacity is not an address \
         lumap knows",
        "after what was there, never instead of it"
    );
    assert_eq!(
        next_error(&listener).unwrap(),
        (
            "/surfce/logo/opacity is not an address lumap knows".to_string(),
            4
        )
    );
    // And nothing more until something else is refused.
    e.say_osc_refusals(Instant::now() + 3 * REFUSALS_SAID_EVERY);
    assert!(next_error(&listener).is_none());
    // The same wrong address again: answered, and the status line is not taken a second time.
    client
        .send_to(&rosc_packet("/surfce/logo/opacity", 0.5), addr)
        .unwrap();
    wait_for(&mut e, 1);
    e.status = "something else".into();
    e.poll_osc();
    e.say_osc_refusals(Instant::now() + 5 * REFUSALS_SAID_EVERY);
    assert_eq!(next_error(&listener).unwrap().1, 5);
    assert_eq!(e.status, "something else");
    // Half a minute on it is said again.
    client
        .send_to(&rosc_packet("/surfce/logo/opacity", 0.5), addr)
        .unwrap();
    wait_for(&mut e, 1);
    e.poll_osc();
    e.say_osc_refusals(Instant::now() + 2 * SAME_REFUSAL_SHOWN_EVERY);
    assert!(
        e.status
            .starts_with("something else 6 OSC messages refused."),
        "{}",
        e.status
    );
}

#[test]
fn what_cannot_be_done_now_says_so_and_lumaps_own_answer_is_left_alone() {
    let (mut e, client, addr) = osc_editor();
    // GO with no cue to go to, and uncovering the screens (OSC may only cover them).
    client
        .send_to(&message("/cue/nowhere/go", None), addr)
        .unwrap();
    wait_for(&mut e, 1);
    e.poll_osc();
    let first = e.bus.osc_refused().last().unwrap().to_string();
    assert!(first.contains("/cue/nowhere/go"), "{first}");
    client
        .send_to(&rosc_packet("/screens/cover", 0.0), addr)
        .unwrap();
    wait_for(&mut e, 1);
    e.poll_osc();
    let cover = e.bus.osc_refused().last().unwrap().to_string();
    assert!(cover.starts_with("/screens/cover: "), "{cover}");
    assert_eq!(e.bus.osc_refused().total(), 2);
    // lumap's answer coming back to its own port is not refused and answered again.
    client
        .send_to(&message("/lumap/error", Some("anything")), addr)
        .unwrap();
    wait_for(&mut e, 1);
    assert_eq!(e.poll_osc(), 0);
    assert_eq!(e.bus.osc_refused().total(), 2);
    assert_eq!(e.bus.osc_waiting(), 0);
}

#[test]
fn the_reason_the_status_line_would_give_is_the_one_said_and_only_at_its_pace() {
    let (mut e, client, addr) = osc_editor();
    // Back with nothing before it: the reason is the one the Back button gives, each time.
    for total in 1..=2 {
        client.send_to(&message("/cue/back", None), addr).unwrap();
        wait_for(&mut e, 1);
        e.poll_osc();
        assert_eq!(e.bus.osc_refused().total(), total);
        assert_eq!(e.status, "Back: already at the first cue");
        assert_eq!(
            e.bus.osc_refused().last(),
            Some("/cue/back: Back: already at the first cue")
        );
    }
    // Again within the second: counted, and the status line is not touched.
    e.status = "something else".into();
    client.send_to(&message("/cue/back", None), addr).unwrap();
    wait_for(&mut e, 1);
    e.poll_osc();
    assert_eq!(e.bus.osc_refused().total(), 3);
    assert_eq!(e.status, "something else");
}

#[test]
fn a_number_out_of_range_and_a_very_long_text_are_said_in_one_short_line() {
    let (mut e, client, addr) = osc_editor();
    client
        .send_to(&rosc_packet("/game/osc_port", 99_999.0), addr)
        .unwrap();
    wait_for(&mut e, 1);
    e.poll_osc();
    assert_eq!(
        e.bus.osc_refused().last(),
        Some(
            "/game/osc_port cannot take the number 99999: it is not one of the values it can have"
        )
    );
    let long = "loud\n".repeat(400);
    client
        .send_to(&message("/show/master", Some(&long)), addr)
        .unwrap();
    wait_for(&mut e, 1);
    e.poll_osc();
    let last = e.bus.osc_refused().last().unwrap();
    assert!(
        last.starts_with("/show/master cannot take the text"),
        "{last}"
    );
    let quoted = format!("\"{}\": it takes a number", "loud".repeat(8));
    assert!(last.ends_with(&quoted), "32 letters of it: {last}");
    // An address may be as long as a packet.
    let address = format!("/{}", "a".repeat(400));
    client.send_to(&rosc_packet(&address, 1.0), addr).unwrap();
    wait_for(&mut e, 1);
    e.poll_osc();
    let last = e.bus.osc_refused().last().unwrap();
    assert!(last.starts_with("/aaa") && last.ends_with("a..."), "{last}");
    assert_eq!(last.chars().count(), REFUSAL_LETTERS + 3);
}

#[test]
fn a_flood_of_wrong_messages_never_takes_a_failed_save_off_the_status_line() {
    let (mut e, client, addr) = osc_editor();
    e.status = "autosave failed: the disk is full".into();
    for i in 0..5_u32 {
        // Back gives its own reason on the line; the other is put there with the count.
        client.send_to(&message("/cue/back", None), addr).unwrap();
        client
            .send_to(&rosc_packet(&format!("/surfce/w{i}/opacity"), 0.5), addr)
            .unwrap();
        wait_for(&mut e, 2);
        e.poll_osc();
        e.say_osc_refusals(Instant::now() + REFUSALS_SAID_EVERY * (2 * i + 2));
        assert!(
            e.status.starts_with("autosave failed: the disk is full"),
            "{}",
            e.status
        );
    }
    assert_eq!(e.bus.osc_refused().total(), 10);
    assert!(e.status.contains("/surfce/w4/opacity"), "{}", e.status);
    assert!(e.status.chars().count() < 200, "one refusal: {}", e.status);
}

#[test]
fn a_controller_that_sends_its_state_again_is_not_refused() {
    let (mut e, client, addr) = osc_editor();
    e.set_focus_enabled(false);
    for (address, value) in [
        ("/ambient/focus", 1.0),
        ("/ambient/focus", 1.0),
        ("/show/master", 0.5),
        ("/show/master", 0.5),
        ("/ambient/grab", 0.0),
        ("/ambient/grab", 0.0),
    ] {
        client.send_to(&rosc_packet(address, value), addr).unwrap();
        wait_for(&mut e, 1);
        e.poll_osc();
        assert_eq!(e.bus.osc_refused().last(), None, "{address}");
    }
    assert!(e.is_focus_active());
    assert_eq!(e.bus.osc_refused().total(), 0);
    e.set_focus_enabled(false);
    // Nothing runs, so there is nothing to pause: that is still said.
    client.send_to(&message("/cue/pause", None), addr).unwrap();
    wait_for(&mut e, 1);
    e.poll_osc();
    assert_eq!(e.bus.osc_refused().total(), 1);
}

#[test]
fn a_go_never_runs_before_the_seek_sent_ahead_of_it() {
    let patch = |addr: &str, value: f64| ParamPatch {
        address: lumap_core::params::ParamAddress::parse(addr).unwrap(),
        value: ParamValue::Number(value),
    };
    // Behind more faders than a frame runs.
    let mut waiting: VecDeque<ParamPatch> = (0..2 * OSC_PER_FRAME)
        .map(|_| patch("/show/master", 0.5))
        .collect();
    waiting.extend((0..200_u32).map(|i| patch("/cue/seek", f64::from(i))));
    waiting.push_back(patch("/cue/go", 1.0));
    waiting.push_back(patch("/cue/seek", 7.0));
    waiting.push_back(patch("/cue/resume", 1.0));
    let (run, let_go) = take_for_frame(&mut waiting);
    let line: Vec<(String, ParamValue)> = run
        .iter()
        .filter(|p| urgency(p) != Urgency::Plain)
        .map(|p| (p.address.to_string(), p.value.clone()))
        .collect();
    assert_eq!(
        line,
        [
            ("/cue/seek", 199.0),
            ("/cue/go", 1.0),
            ("/cue/seek", 7.0),
            ("/cue/resume", 1.0)
        ]
        .map(|(a, v)| (a.to_string(), ParamValue::Number(v))),
        "a scrub is its newest place, and the order is the one sent"
    );
    assert_eq!((let_go, waiting.len()), (0, OSC_PER_FRAME));
}

#[test]
fn the_count_goes_on_when_another_show_is_opened() {
    let (mut e, client, addr) = osc_editor();
    client
        .send_to(&rosc_packet("/surfce/logo/opacity", 0.5), addr)
        .unwrap();
    wait_for(&mut e, 1);
    e.poll_osc();
    let mut next = Editor::new(demo_project(), None);
    next.adopt_services(&mut e);
    assert_eq!(next.bus.osc_refused().total(), 1);
}

#[test]
fn osc_never_starts_a_recording_and_says_why() {
    let (mut e, client, addr) = osc_editor();
    let listener = UdpSocket::bind("127.0.0.1:0").unwrap();
    listener
        .set_read_timeout(Some(Duration::from_millis(300)))
        .unwrap();
    e.set_feedback(&listener.local_addr().unwrap().to_string())
        .unwrap();
    let why = |address: &str| {
        format!(
            "{address} is refused: only a person can start a recording, on this computer or on the \
             phone remote. Send /record/stop to stop one"
        )
    };
    let tries = [
        ("/record/start", rosc_packet("/record/start", 1.0)),
        ("/record/start", message("/record/start", None)),
        ("/record/start", message("/record/start", Some("now"))),
        ("/record/toggle", rosc_packet("/record/toggle", 1.0)),
        ("/record/toggle", message("/record/toggle", None)),
        ("/record/active", rosc_packet("/record/active", 1.0)),
        ("/record/active", message("/record/active", Some("on"))),
    ];
    for (total, (address, packet)) in (1..).zip(&tries) {
        client.send_to(packet, addr).unwrap();
        wait_for(&mut e, 1);
        assert_eq!(e.poll_osc(), 0, "{address}");
        assert_eq!(
            e.recording_asked(),
            None,
            "{address} asks the recorder nothing"
        );
        assert_eq!(e.bus.osc_refused().total(), total);
        assert_eq!(e.bus.osc_refused().last(), Some(why(address).as_str()));
        if total == 1 {
            // The first is said at once, on the line and to whoever listens.
            let line = format!("1 OSC message refused. Last: {}", why(address));
            assert_eq!(e.bus.osc_refused().line(), Some(line.clone()));
            assert!(e.status.ends_with(&line), "{}", e.status);
            assert_eq!(next_error(&listener).unwrap(), (why(address), 1));
        }
    }
    // Letting go of a button that sends 0 then is nothing: not refused, not counted.
    for address in ["/record/start", "/record/toggle"] {
        client.send_to(&rosc_packet(address, 0.0), addr).unwrap();
        wait_for(&mut e, 1);
        e.poll_osc();
        assert_eq!(e.recording_asked(), None, "{address} 0");
    }
    assert_eq!(e.bus.osc_refused().total(), 7);
}

#[test]
fn osc_may_always_stop_a_recording() {
    let (mut e, client, addr) = osc_editor();
    for packet in [
        message("/record/stop", None),
        rosc_packet("/record/stop", 1.0),
        rosc_packet("/record/active", 0.0),
    ] {
        e.take_recording_ask();
        client.send_to(&packet, addr).unwrap();
        wait_for(&mut e, 1);
        e.poll_osc();
        assert_eq!(e.recording_asked(), Some(Ask::Stop));
    }
    // A start sent behind the stop does not take its place.
    e.take_recording_ask();
    let both = bundle(&[
        message("/record/stop", None),
        message("/record/start", None),
    ]);
    client.send_to(&both, addr).unwrap();
    wait_for(&mut e, 2);
    e.poll_osc();
    assert_eq!(e.recording_asked(), Some(Ask::Stop));
    assert_eq!(e.bus.osc_refused().total(), 1);
}

#[test]
fn no_spelling_of_a_recording_gets_past_osc() {
    let (mut e, client, addr) = osc_editor();
    // A message whose values are all in its type tags: T is on, F is off.
    let tagged = |address: &str, tags: &[u8; 4]| {
        let mut out = message(address, None);
        out.truncate(out.len() - 4);
        out.extend_from_slice(tags);
        out
    };
    let read = [
        tagged("/record/active", b",T\0\0"),
        // Of two values the first counts.
        tagged("/record/active", b",TF\0"),
        message("/record/active", None),
        message("/record/active", Some("1")),
        message("/record/active", Some(" ON ")),
        rosc_packet("/record/active", 0.4),
        message("/record/toggle", Some("stop")),
        // Not the recorder's addresses at all.
        message("/Record/Start", None),
        message("/record/start/now", None),
    ];
    // Patterns are not matched, and an empty part is no address.
    let unread = [
        "/record/*",
        "/record/{start,toggle}",
        "/rec?rd/start",
        "/record/start/",
        "//record/start",
    ];
    let all: Vec<Vec<u8>> = unread
        .iter()
        .map(|address| message(address, None))
        .chain(read.iter().cloned())
        .collect();
    // In a bundle inside a bundle.
    client.send_to(&bundle(&[bundle(&all)]), addr).unwrap();
    wait_for(&mut e, read.len());
    assert_eq!(e.poll_osc(), 0);
    assert_eq!(e.recording_asked(), None);
    assert_eq!(e.bus.osc_refused().total(), 14, "each one refused");
}

#[test]
fn a_recording_is_stopped_in_one_frame_behind_a_flood_of_faders() {
    for stop in [
        message("/record/stop", None),
        rosc_packet("/record/active", 0.0),
    ] {
        let (mut e, client, addr) = osc_editor();
        let sent = flood(&client, addr);
        client.send_to(&stop, addr).unwrap();
        wait_for(&mut e, sent + 1);
        e.poll_osc();
        assert_eq!(e.recording_asked(), Some(Ask::Stop));
    }
}

#[test]
fn a_stop_behind_forty_gos_stops_the_show_in_one_frame_and_no_go_runs_after_it() {
    for halt in ["/cue/stop", "/cue/pause"] {
        let (mut e, client, addr) = osc_editor();
        let ids: Vec<String> = (0..40)
            .map(|i| e.store_cue(&format!("go{i}"), 600.0))
            .collect();
        e.set_param("/show/master", ParamValue::Number(0.2));
        e.commit();
        let now = e.sources.time();
        assert!(e.cue_go_id(&ids[0], now));
        assert!(e.cues.is_fading(), "a long fade is running");
        let live = e.cues.current;
        let mut messages: Vec<Vec<u8>> = ids[1..]
            .iter()
            .map(|id| message(&format!("/cue/{id}/go"), None))
            .collect();
        messages.push(message("/cue/go", None));
        messages.push(message(halt, None));
        client.send_to(&bundle(&messages), addr).unwrap();
        wait_for(&mut e, 41);
        assert_eq!(e.poll_osc(), 1, "{halt} and nothing else");
        for _ in 0..10 {
            assert!(
                !e.cues.is_fading() || e.show_paused(),
                "{halt}: nothing moves"
            );
            assert_eq!(e.cues.current, live, "{halt}: no GO ran");
            assert_eq!(e.bus.osc_waiting(), 0);
            assert_eq!(e.poll_osc(), 0);
        }
    }
}

#[test]
fn what_a_stop_and_a_pause_drop_from_the_queue() {
    let patch = |(addr, value): (&str, f64)| ParamPatch {
        address: lumap_core::params::ParamAddress::parse(addr).unwrap(),
        value: ParamValue::Number(value),
    };
    // What one frame runs of `sent`, and how many are left waiting.
    let frame = |sent: Vec<(&str, f64)>| {
        let mut waiting: VecDeque<ParamPatch> = sent.into_iter().map(patch).collect();
        let (run, _) = take_for_frame(&mut waiting);
        let run: Vec<String> = run.iter().map(|p| p.address.to_string()).collect();
        (run.join(" "), waiting.len())
    };
    let twenty = |addr| vec![(addr, 1.0); 20];

    // A GO sent after the stop is a new one, and runs.
    let mut sent = twenty("/cue/go");
    sent.extend([("/cue/stop", 1.0), ("/cue/go", 1.0)]);
    assert_eq!(frame(sent), ("/cue/stop /cue/go".to_string(), 0));

    // A button let go drops nothing.
    for released in ["/cue/pause", "/cue/back"] {
        let mut sent = twenty("/cue/go");
        sent.push((released, 0.0));
        let (run, waiting) = frame(sent);
        assert_eq!(run, ["/cue/go"; OSC_TRANSPORT_PER_FRAME].join(" "));
        assert_eq!(waiting, 21 - OSC_TRANSPORT_PER_FRAME, "{released}");
    }

    // Many Backs are bounded as GOs are. A stop behind them runs now, and they never do.
    let mut sent = twenty("/cue/back");
    let (run, waiting) = frame(sent.clone());
    assert_eq!(run, ["/cue/back"; OSC_TRANSPORT_PER_FRAME].join(" "));
    assert_eq!(waiting, 20 - OSC_TRANSPORT_PER_FRAME);
    sent.push(("/cue/stop", 1.0));
    assert_eq!(frame(sent), ("/cue/stop".to_string(), 0));

    // A jump sent ahead of a pause still lands before it.
    let sent = vec![("/cue/seek", 90.0), ("/cue/go", 1.0), ("/cue/pause", 1.0)];
    assert_eq!(frame(sent), ("/cue/seek /cue/pause".to_string(), 0));
}

#[test]
fn a_back_keeps_its_place_among_the_gos() {
    let (mut e, client, addr) = osc_editor();
    for i in 0..40 {
        e.store_cue(&format!("go{i}"), 0.0);
    }
    let ids: Vec<String> = e.project.cues.iter().map(|c| c.id.clone()).collect();
    assert_eq!(ids.len(), 40);

    // A GO and the Back that undoes it, in one packet: the show is where it was.
    let now = e.sources.time();
    assert!(e.cue_go(5, now));
    let both = bundle(&[message("/cue/go", None), message("/cue/back", None)]);
    client.send_to(&both, addr).unwrap();
    wait_for(&mut e, 2);
    assert_eq!(e.poll_osc(), 2, "both ran");
    assert_eq!(e.cues.current, Some(5));

    // Forty GOs, one to each cue, then a Back: from the fortieth to the thirty-ninth.
    let mut messages: Vec<Vec<u8>> = ids
        .iter()
        .map(|id| message(&format!("/cue/{id}/go"), None))
        .collect();
    messages.push(message("/cue/back", None));
    client.send_to(&bundle(&messages), addr).unwrap();
    wait_for(&mut e, 41);
    for left in [33, 25, 17, 9, 1, 0] {
        e.poll_osc();
        assert_eq!(e.bus.osc_waiting(), left);
    }
    assert_eq!(e.cues.current, Some(38), "cue 39, never further back");
    assert_eq!(e.bus.osc_refused().total(), 0);
}
