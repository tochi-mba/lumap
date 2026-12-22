//! One phone cannot use up the crowd's places, proved over the real socket with phones at
//! different addresses, and a real crowd behind one router all gets in.

use super::*;
use crowd::{CheerResult, CrowdAggregator, CrowdRouteAction, VoteResult, MAX_CROWD_SLOTS};
use lumap_core::arcade::crowd::{Choice, CrowdPrompt};
use std::net::IpAddr;

fn at(n: u8) -> IpAddr {
    [192, 0, 2, n].into()
}

fn prompt(round_id: u64) -> CrowdPrompt {
    CrowdPrompt {
        round_id,
        prompt: "Crowd vote".into(),
        choices: [Choice::new("fast", "Fast"), Choice::new("slow", "Slow")],
        seconds_left: 10.0,
    }
}

/// `count` phones at `ip`, each with no cookie yet, press Watch. Returns each one's headers with
/// the seat cookie it was given. Six at a time, as each request waits for the server's door.
fn watch(server: &RemoteServer, ip: IpAddr, count: usize) -> Vec<String> {
    let door = server.tls_relay_port;
    let guest = bearer(&server.role_token(RemoteRole::Guest));
    let one = || {
        let path = "/api/game/crowd/watch";
        let (status, head, body) = http_from(door, ip, path, &guest, r#"{"watch":true}"#);
        assert_eq!(status, 200, "{body}");
        let set = head
            .lines()
            .filter_map(|line| line.split_once(':'))
            .find(|(name, _)| name.eq_ignore_ascii_case("Set-Cookie"))
            .map(|(_, value)| cookie_pair(value))
            .unwrap();
        format!("{guest}{set}")
    };
    let mut phones = Vec::new();
    while phones.len() < count {
        let batch = (count - phones.len()).min(6);
        std::thread::scope(|s| {
            let asked: Vec<_> = (0..batch).map(|_| s.spawn(one)).collect();
            phones.extend(asked.into_iter().map(|t| t.join().unwrap()));
        });
    }
    phones
}

fn vote(server: &RemoteServer, ip: IpAddr, headers: &str, choice: usize) {
    let body = json!({ "round_id": 1, "choice": choice }).to_string();
    let door = server.tls_relay_port;
    let (status, _, said) = http_from(door, ip, "/api/game/crowd/vote", headers, &body);
    assert_eq!(status, 200, "{said}");
}

/// Does with `crowd` what the editor does with the crowd actions `server` has queued.
fn take_in(server: &RemoteServer, crowd: &CrowdAggregator) {
    for command in server.drain() {
        let RemoteCommand::Crowd(CrowdRouteAction::From { address, action }) =
            command.without_party()
        else {
            panic!("a crowd action says its address: {command:?}");
        };
        crowd.admit(action.phone_id(), *address);
        match &**action {
            CrowdRouteAction::Vote {
                phone_id,
                round_id,
                choice,
            } => {
                let _ = crowd.cast_vote(phone_id, *round_id, *choice);
            }
            CrowdRouteAction::Watch {
                phone_id, watching, ..
            } => {
                crowd.set_watching(phone_id, *watching);
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_script_that_fills_the_crowd_leaves_a_whole_party_behind_one_router_its_places() {
    let server = RemoteServer::bind(0).unwrap();
    server.publish(show("Crowd", 1.0));
    let crowd = CrowdAggregator::new();
    crowd.start_round(1, prompt(1));
    assert_eq!(watch(&server, at(1), 300).len(), 300);
    take_in(&server, &crowd);
    assert_eq!(crowd.snapshot().crowd_size, MAX_CROWD_SLOTS);

    // Forty phones, all at the router's address, come later. Every vote counts.
    for phone in watch(&server, at(2), 40) {
        vote(&server, at(2), &phone, 0);
    }
    take_in(&server, &crowd);
    assert_eq!(crowd.snapshot().tally.votes, [40, 0]);
    // The script comes back under more names: nobody who voted loses a place.
    let _ = watch(&server, at(1), 60);
    take_in(&server, &crowd);
    assert_eq!(crowd.snapshot().tally.votes, [40, 0]);
    assert_eq!(crowd.snapshot().crowd_size, MAX_CROWD_SLOTS);
}

/// Every place taken by a phone at `ip` that voted for the second choice in round 1.
fn filled_by(ip: IpAddr) -> CrowdAggregator {
    let crowd = CrowdAggregator::new();
    crowd.start_round(1, prompt(1));
    for i in 0..MAX_CROWD_SLOTS {
        let id = format!("script-{i}");
        assert!(crowd.admit(&id, ip));
        assert_eq!(crowd.cast_vote(&id, 1, 1), VoteResult::Accepted);
    }
    crowd
}

#[test]
fn places_that_vote_go_to_other_addresses_only_until_the_shares_are_even() {
    let crowd = filled_by(at(1));
    assert!(!crowd.admit("script-more", at(1)), "its share is used up");
    assert_eq!(
        crowd.cast_vote("script-more", 1, 1),
        VoteResult::CapacityFull
    );
    let half = MAX_CROWD_SLOTS / 2;
    for i in 0..half {
        let id = format!("guest-{i}");
        assert!(crowd.admit(&id, at(2)), "{id}");
        assert_eq!(crowd.cast_vote(&id, 1, 0), VoteResult::Accepted);
    }
    // A vote goes with its place, so there is never more than one a place.
    assert_eq!(crowd.snapshot().tally.votes, [half as u32, half as u32]);
    assert!(!crowd.admit("guest-more", at(2)));
    assert!(!crowd.admit("script-more", at(1)));
}

#[test]
fn a_full_crowd_of_single_phones_turns_nobody_out() {
    let crowd = CrowdAggregator::new();
    crowd.start_round(1, prompt(1));
    for i in 0..MAX_CROWD_SLOTS {
        let ip = [198, 18, 0, i as u8].into();
        assert!(crowd.admit(&format!("p{i}"), ip));
        assert_eq!(
            crowd.cast_vote(&format!("p{i}"), 1, 0),
            VoteResult::Accepted
        );
    }
    assert!(!crowd.admit("late", at(1)));
    assert_eq!(crowd.cast_vote("late", 1, 0), VoteResult::CapacityFull);
    assert_eq!(crowd.cast_vote("p0", 1, 0), VoteResult::AlreadyVoted);
}

#[test]
fn a_place_gone_quiet_is_given_to_a_new_phone_even_at_the_same_address() {
    let crowd = filled_by(at(1));
    assert!(crowd.poll_10hz(100_000).is_some());
    crowd.start_round(3, prompt(3));
    assert!(!crowd.admit("late", at(1)), "it voted two rounds ago");
    // One phone cheers; the others let the third round go by too.
    assert_eq!(crowd.send_cheer("script-0", 100_000), CheerResult::Accepted);
    crowd.start_round(4, prompt(4));
    for i in 1..MAX_CROWD_SLOTS {
        let id = format!("late-{i}");
        assert!(crowd.admit(&id, at(1)), "{id}");
        assert_eq!(crowd.cast_vote(&id, 4, 0), VoteResult::Accepted);
    }
    assert!(
        !crowd.admit("one-more", at(1)),
        "the one that cheered stays"
    );
    assert_eq!(crowd.cast_vote("script-0", 4, 1), VoteResult::Accepted);
}
