use super::*;

#[test]
fn ffplay_is_told_where_to_start_stop_and_fade() {
    let whole = arguments(&Play {
        from: 0.0,
        end: 169.0,
        fade_in: 0.0,
        fade_out: 0.0,
        looping: false,
        volume: 1.0,
    });
    assert_eq!(
        whole.join(" "),
        "-hide_banner -loglevel error -stats -nodisp -autoexit -vn -sn -t 169.000"
    );
    let faded = arguments(&Play {
        from: 0.0,
        end: 100.0,
        fade_in: 4.0,
        fade_out: 6.0,
        looping: false,
        volume: 1.0,
    })
    .join(" ");
    assert!(
        faded.ends_with("-af afade=t=in:st=0:d=4.000,afade=t=out:st=94.000:d=6.000"),
        "{faded}"
    );
    let resumed = arguments(&Play {
        from: 30.5,
        end: 100.0,
        fade_in: 4.0,
        fade_out: 0.0,
        looping: false,
        volume: 1.0,
    })
    .join(" ");
    assert!(resumed.contains("-ss 30.500 -t 69.500"), "{resumed}");
    assert!(!resumed.contains("afade"), "past the fade in, no fade");
    let odd = arguments(&Play {
        from: -3.0,
        end: -1.0,
        fade_in: 0.0,
        fade_out: 9.0,
        looping: false,
        volume: 1.0,
    })
    .join(" ");
    assert!(
        odd.contains("-t 0.050") && odd.contains("st=0.000"),
        "{odd}"
    );
}

#[test]
fn positions_are_read_from_status_lines_only() {
    let line = "  31.34 M-A:  0.000 fd=   0 aq=    0KB vq=    0KB sq=    0B ";
    assert_eq!(position_in(line), Some(31.34));
    assert_eq!(
        position_in("    nan    :  0.000 fd=   0 aq=    0KB vq=    0KB sq=    0B "),
        None
    );
    assert_eq!(position_in("  2026 is not a status line"), None);
    assert_eq!(position_in(""), None);
    assert_eq!(position_in("   "), None);
}

#[test]
fn the_reader_keeps_the_newest_position() {
    let heard = Mutex::new(None);
    let text = "    nan    :  0.000 fd=   0 aq=    0KB\r   1.20 M-A:  0.000 fd=   0 aq=    \
                4KB\r   1.26 M-A: -0.000 fd=   0 aq=    4KB\rjunk\n";
    follow(text.as_bytes(), &heard);
    assert_eq!(heard.lock().unwrap().unwrap().1, 1.26);
    let none = Mutex::new(None);
    follow(&b"no status here\r\n"[..], &none);
    assert!(none.lock().unwrap().is_none());
}

#[test]
fn the_fake_player_keeps_a_list_and_tells_the_time() {
    let out = FakeOut::new(0.3);
    out.set_now(10.0);
    let play = Play {
        from: 5.0,
        end: 8.0,
        fade_in: 0.0,
        fade_out: 0.0,
        looping: false,
        volume: 1.0,
    };
    let mut voice = out.start(Path::new("a.flac"), &play).unwrap();
    assert_eq!(voice.position(), None, "not heard yet");
    assert!(!voice.finished());
    out.set_now(11.3);
    assert!((voice.position().unwrap() - 6.0).abs() < 1e-9);
    out.set_now(13.5);
    assert!(voice.finished());
    assert_eq!(out.started().len(), 1);
    assert_eq!(out.started()[0].at, 10.0);
    assert_eq!(out.stopped(), 0);
    drop(voice);
    assert_eq!(out.stopped(), 1);
    let broken = FakeOut::broken("no speakers");
    assert_eq!(
        broken.start(Path::new("a.flac"), &play).err().unwrap(),
        "no speakers"
    );
    assert!(out.available() && !broken.available());
    let mute = FakeOut::mute();
    let mut unheard = mute.start(Path::new("a.flac"), &play).unwrap();
    mute.set_now(99.0);
    assert!(unheard.finished());
    assert_eq!(unheard.position(), None);
}

#[test]
fn the_fake_player_holds_moves_and_ramps_its_voices_unless_it_is_fixed() {
    let out = FakeOut::new(0.5);
    assert!(out.live());
    out.set_now(0.0);
    let play = Play {
        from: 0.0,
        end: 60.0,
        fade_in: 0.0,
        fade_out: 0.0,
        looping: false,
        volume: 1.0,
    };
    let mut voice = out.start(Path::new("a.flac"), &play).unwrap();
    out.set_now(2.5);
    assert_eq!(voice.position(), Some(2.0));
    // Held: it stays where it is, however long; let go, it plays on from there.
    assert!(voice.set_paused(true));
    out.set_now(10.0);
    assert_eq!(voice.position(), Some(2.0));
    assert!(voice.set_paused(false));
    out.set_now(11.0);
    assert_eq!(voice.position(), Some(3.0));
    // Moved: the new place is heard after the player's latency, as a new song is.
    assert!(voice.seek(30.0));
    assert_eq!(voice.position(), None);
    out.set_now(11.5);
    assert_eq!(voice.position(), Some(30.0));
    // Moved while held: it waits at the new place.
    assert!(voice.set_paused(true));
    assert!(voice.seek(40.0));
    out.set_now(20.0);
    assert_eq!(voice.position(), Some(40.0));
    assert!(voice.set_volume_over(0.0, 0.4));
    assert_eq!(out.pauses(), [true, false, true]);
    assert_eq!(out.seeks(), [30.0, 40.0]);
    assert_eq!(out.ramps(), [(0.0, 0.4)]);
    // A fixed player can do none of it.
    let fixed = FakeOut::fixed(0.0);
    assert!(!fixed.live());
    let mut voice = fixed.start(Path::new("a.flac"), &play).unwrap();
    assert!(!voice.set_volume(0.5) && !voice.set_volume_over(0.5, 1.0));
    assert!(!voice.set_paused(true) && !voice.seek(3.0));
    assert!(!voice.set_place(Place::center()) && !voice.set_lowpass_hz(1500.0));
    assert!(fixed.volume_changes().is_empty() && fixed.pauses().is_empty());
    assert!(fixed.places().is_empty() && fixed.lowpasses().is_empty());
    // The real one-process-a-song player is not live either.
    assert!(!Ffplay.live());

    // A live fake records spatial place and low-pass updates.
    let mut live_v = out.start(Path::new("b.wav"), &play).unwrap();
    assert!(live_v.set_place(Place::at(-24.0, 0.4)));
    assert!(live_v.set_lowpass_hz(3200.0));
    assert_eq!(out.places(), [Place::at(-24.0, 0.4)]);
    assert_eq!(out.lowpasses(), [3200.0]);
}

#[test]
fn a_missing_ffplay_says_what_to_do() {
    // Whatever ffplay is on this machine, a file that does not exist plays nothing: the
    // voice either fails to start or finishes at once, and never reports a position.
    let play = Play {
        from: 0.0,
        end: 1.0,
        fade_in: 0.0,
        fade_out: 0.0,
        looping: false,
        volume: 1.0,
    };
    match Ffplay.start(Path::new("/nowhere/lumap-no-song.flac"), &play) {
        Err(why) => {
            assert!(why.contains("ffplay"), "{why}");
            assert!(
                !Ffplay.available(),
                "a player that will not start is not there"
            );
        }
        Ok(mut voice) => {
            let deadline = Instant::now() + Duration::from_secs(10);
            while !voice.finished() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(20));
            }
            assert!(voice.finished());
            assert_eq!(voice.position(), None);
        }
    }
}

#[test]
fn the_controllers_speaker_is_found_among_the_outputs() {
    let names = |list: &[&str]| list.iter().map(ToString::to_string).collect::<Vec<_>>();
    let usb_pad = names(&[
        "Speakers (Realtek(R) Audio)",
        "Headphones (Wireless Controller)",
        "Speakers (Wireless Controller)",
    ]);
    assert_eq!(
        controller_speaker(&usb_pad),
        Some("Speakers (Wireless Controller)")
    );
    let dualsense = names(&["Headset Earphone (DualSense Wireless Controller)"]);
    assert_eq!(
        controller_speaker(&dualsense),
        Some("Headset Earphone (DualSense Wireless Controller)")
    );
    // Over Bluetooth (or with no pad) there is none.
    assert_eq!(
        controller_speaker(&names(&["Speakers (Realtek(R) Audio)"])),
        None
    );
    assert_eq!(controller_speaker(&[]), None);
}

#[test]
fn a_fake_lists_its_outputs_and_plays_on_the_one_asked_for() {
    let fake = FakeOut::with_devices(&["Speakers (Room)", "Speakers (Wireless Controller)"]);
    assert_eq!(
        fake.output_devices(),
        ["Speakers (Room)", "Speakers (Wireless Controller)"]
    );
    assert!(fake.on_device("Speakers (Nowhere)").is_none());
    let pad = fake.on_device("Speakers (Wireless Controller)").unwrap();
    let play = Play {
        from: 0.0,
        end: 0.2,
        fade_in: 0.0,
        fade_out: 0.0,
        looping: false,
        volume: 1.0,
    };
    let _voice = pad.start(Path::new("beep.wav"), &play).unwrap();
    let _room = fake.start(Path::new("boop.wav"), &play).unwrap();
    // The device player shares the fake's list of what was played.
    let started = fake.started();
    assert_eq!(started.len(), 2);
    assert_eq!(
        started[0].device.as_deref(),
        Some("Speakers (Wireless Controller)")
    );
    assert_eq!(started[1].device, None);
    // A player that cannot choose an output lists none and makes no device player.
    assert!(FakeOut::new(0.0).output_devices().is_empty());
    let ffplay_on = FfplayOn::new("Speakers (Wireless Controller)");
    assert_eq!(ffplay_on.device, "Speakers (Wireless Controller)");
    assert!(Ffplay.on_device("Speakers (Wireless Controller)").is_some());
}

#[test]
fn dropping_ffplay_voice_never_waits_for_the_child() {
    use crate::live_input::{
        background,
        os::{host_platform, HostPlatform},
    };
    let (prog, args): (&str, &[&str]) = if host_platform() == HostPlatform::Windows {
        ("cmd", &["/C", "ping -n 30 127.0.0.1 >nul"])
    } else {
        ("sh", &["-c", "sleep 30"])
    };
    let child = background(prog)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut voice = FfplayVoice {
        child: Some(child),
        heard: Arc::new(Mutex::new(None)),
    };
    assert!(!voice.finished());
    let start = Instant::now();
    drop(voice);
    assert!(start.elapsed() < Duration::from_millis(200));
}
