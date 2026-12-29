//! Tests for OSC priority ordering, fader coalescing, refused replies, and cue feedback.

use super::*;
use crate::state::Editor;
use lumap_control::feedback::OscFeedback;
use lumap_control::{recv_from_datagram, OscRecv, OscServer};
use lumap_core::cues::Cue;
use lumap_core::params::{ParamAddress, ParamValue};
use lumap_core::project::demo_project;
use std::collections::BTreeMap;
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

fn encode(addr: &str, value: ParamValue) -> Vec<u8> {
    OscFeedback::encode_patch(&ParamPatch {
        address: ParamAddress::parse(addr).unwrap(),
        value,
    })
    .unwrap()
}

fn editor_with_osc() -> (Editor, SocketAddr) {
    let mut e = Editor::new(demo_project(), None);
    let server = OscServer::bind("127.0.0.1:0").unwrap();
    let addr = server.local_addr();
    e.osc = Some(server);
    (e, addr)
}

#[test]
fn priority_blackout_beats_a_flood_of_5000_faders_in_one_frame() {
    let (mut e, addr) = editor_with_osc();
    let client = UdpSocket::bind("127.0.0.1:0").unwrap();
    let surface_id = e.project.surfaces[0].id.clone();
    let opacity_addr = format!("/surface/{surface_id}/opacity");

    for i in 0..5_000u32 {
        let v = f64::from(i % 100) / 100.0;
        let _ = client.send_to(&encode(&opacity_addr, ParamValue::Number(v)), addr);
        // Pace bursts so Windows' default 64 KiB UDP receive buffer does not overflow and drop
        // packets before the listener thread moves them into its unbounded channel. `poll_osc` is
        // still withheld until after blackout is sent, so all 5,000 faders queue ahead of it.
        if i % 250 == 249 {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    std::thread::sleep(Duration::from_millis(50));
    client
        .send_to(&encode("/show/blackout", ParamValue::Bool(true)), addr)
        .unwrap();

    // Wait until the UDP listener thread has buffered blackout, then verify poll_osc applies it
    // on the very first frame it runs.
    let deadline = Instant::now() + Duration::from_secs(5);
    while !e.project.blackout && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
        e.poll_osc();
        if e.project.blackout {
            break;
        }
    }
    assert!(
        e.project.blackout,
        "blackout must take effect immediately even behind 5,000 fader messages"
    );
}

#[test]
fn faders_coalesce_per_address_and_priority_is_never_dropped() {
    let mut q = OscQueue::default();
    for i in 0..5_000u32 {
        q.push(
            OscQueued {
                patch: ParamPatch {
                    address: ParamAddress::parse("/surface/wall/opacity").unwrap(),
                    value: ParamValue::Number(f64::from(i) / 5_000.0),
                },
                from: None,
            },
            16,
        );
    }
    // Many other faders fill the normal queue beyond its limit.
    for i in 0..40u32 {
        q.push(
            OscQueued {
                patch: ParamPatch {
                    address: ParamAddress::parse(&format!("/surface/s{i}/opacity")).unwrap(),
                    value: ParamValue::Number(0.5),
                },
                from: None,
            },
            16,
        );
    }
    // Priority blackout arrives last and must drain first.
    q.push(
        OscQueued {
            patch: ParamPatch {
                address: ParamAddress::parse("/show/blackout").unwrap(),
                value: ParamValue::Bool(true),
            },
            from: None,
        },
        16,
    );
    let batch = q.drain_frame(64);
    assert_eq!(batch[0].patch.address.to_string(), "/show/blackout");
    assert_eq!(batch[0].patch.value, ParamValue::Bool(true));

    // Coalescing unit check: 50 updates to one fader produce 1 entry with the latest value.
    let mut single = OscQueue::default();
    for i in 0..50u32 {
        single.push(
            OscQueued {
                patch: ParamPatch {
                    address: ParamAddress::parse("/show/master").unwrap(),
                    value: ParamValue::Number(f64::from(i) / 49.0),
                },
                from: None,
            },
            16,
        );
    }
    assert_eq!(single.len(), 1);
    let got = single.drain_frame(64);
    assert_eq!(got.len(), 1);
    assert!((got[0].patch.value.as_f64().unwrap() - 1.0).abs() < 1e-9);
}

#[test]
fn refused_osc_is_counted_and_answered_on_lumap_error() {
    let (mut e, addr) = editor_with_osc();
    let client = UdpSocket::bind("127.0.0.1:0").unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    client
        .send_to(
            &encode("/surfce/door/opacity", ParamValue::Number(0.5)),
            addr,
        )
        .unwrap();

    let deadline = Instant::now() + Duration::from_secs(3);
    while e.osc_refused_count() == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
        e.poll_osc();
    }
    assert_eq!(e.osc_refused_count(), 1);
    let expected = "/surfce/door/opacity is not an address lumap knows";
    assert_eq!(e.osc_refused_last(), Some(expected));
    assert_eq!(
        refused_summary(e.osc_refused_count(), expected),
        "1 OSC message refused. Last: /surfce/door/opacity is not an address lumap knows"
    );

    let mut buf = [0u8; 1024];
    let (n, from) = client.recv_from(&mut buf).unwrap();
    let items = recv_from_datagram(&buf[..n], from).unwrap();
    let [OscRecv::Patch(reply)] = items.as_slice() else {
        panic!("expected single OSC reply patch, got {items:?}");
    };
    assert_eq!(reply.patch.address.to_string(), "/lumap/error");
    assert_eq!(reply.patch.value, ParamValue::Text(expected.to_string()));
}

#[test]
fn cue_go_back_and_stop_emit_cue_active_and_cue_next_feedback() {
    let mut project = demo_project();
    project.cues = vec![
        Cue {
            id: "intro".into(),
            name: "Intro".into(),
            fade_seconds: 0.0,
            follow_seconds: None,
            wait_for_go: false,
            role: None,
            values: BTreeMap::new(),
        },
        Cue {
            id: "verse".into(),
            name: "Verse".into(),
            fade_seconds: 0.0,
            follow_seconds: None,
            wait_for_go: false,
            role: None,
            values: BTreeMap::new(),
        },
    ];
    let mut e = Editor::new(project, None);
    let rx = UdpSocket::bind("127.0.0.1:0").unwrap();
    rx.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    e.feedback = Some(OscFeedback::new(rx.local_addr().unwrap()).unwrap());

    assert!(e.cue_go(0, 0.0));
    let mut msgs = Vec::new();
    let mut buf = [0u8; 512];
    for _ in 0..2 {
        let (n, from) = rx.recv_from(&mut buf).unwrap();
        for item in recv_from_datagram(&buf[..n], from).unwrap() {
            if let OscRecv::Patch(p) = item {
                msgs.push((p.patch.address.to_string(), p.patch.value));
            }
        }
    }
    assert!(msgs.contains(&("/cue/active".into(), ParamValue::Text("intro".into()))));
    assert!(msgs.contains(&("/cue/next".into(), ParamValue::Text("verse".into()))));

    e.cue_stop();
    let mut stop_msgs = Vec::new();
    for _ in 0..2 {
        let (n, from) = rx.recv_from(&mut buf).unwrap();
        for item in recv_from_datagram(&buf[..n], from).unwrap() {
            if let OscRecv::Patch(p) = item {
                stop_msgs.push((p.patch.address.to_string(), p.patch.value));
            }
        }
    }
    assert!(stop_msgs.contains(&("/cue/active".into(), ParamValue::Text(String::new()))));
}
