#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::*;

    #[test]
    fn only_a_real_rig_move_fires_the_projector_moved_rule() {
        use MoveCause;
        let m = seen(6.0, 1.0, 0.8);
        assert!(says_rig_moved(Some(&m), None));
        assert!(!says_rig_moved(None, None));
        assert!(says_rig_moved(None, Some(&MoveCause::ProjectorMoved)));
        assert!(!says_rig_moved(Some(&m), Some(&MoveCause::DaylightChanged)));
        let one = MoveCause::CameraMoved {
            camera_id: "side".into(),
        };
        assert!(!says_rig_moved(Some(&m), Some(&one)));
        assert!(says_rig_moved(Some(&m), Some(&MoveCause::Steady)));
    }

    fn seen(dx: f64, dy: f64, score: f64) -> Seen {
        Seen::of("p", Shift { dx, dy, score })
    }

    #[test]
    fn two_checks_must_agree_on_a_real_move() {
        let moved = agreed(&[seen(5.0, 1.0, 0.8)], &[seen(5.5, 1.2, 0.7)]).unwrap();
        assert!((moved.dx - 5.5).abs() < 1e-9 && moved.sure);
        // They disagree, one is unsure, or the move is too small to matter.
        assert_eq!(agreed(&[seen(5.0, 1.0, 0.8)], &[seen(9.0, 1.0, 0.8)]), None);
        assert_eq!(agreed(&[seen(5.0, 1.0, 0.1)], &[seen(5.0, 1.0, 0.8)]), None);
        assert_eq!(agreed(&[seen(1.0, 0.5, 0.8)], &[seen(1.0, 0.5, 0.8)]), None);
        assert_eq!(agreed(&[], &[seen(5.0, 1.0, 0.8)]), None);
    }

    #[test]
    fn the_notice_comes_after_two_checks_and_goes_with_a_still_one() {
        let mut w = Watch::default();
        let feed = |w: &mut Watch, all: Vec<Seen>| {
            let (tx, rx) = channel();
            tx.send(Check {
                seen: all,
                cause: None,
            })
            .unwrap();
            w.running = Some(rx);
            w.receive()
        };
        assert!(!feed(&mut w, vec![seen(6.0, -3.0, 0.7)]));
        assert_eq!(w.notice(), None);
        assert!(feed(&mut w, vec![seen(6.2, -3.1, 0.7)]));
        assert_eq!(w.notice().unwrap(), "Camera moved 7 px since the scan");
        w.shifting = true;
        assert!(w.notice().unwrap().starts_with("Re-aligning"));
        w.shifting = false;
        assert!(feed(&mut w, vec![seen(0.2, 0.1, 0.9)]));
        assert_eq!(w.notice(), None);
        // Nothing running, nothing to take in.
        assert!(!w.receive());
    }

    #[test]
    fn a_shifted_scan_sees_the_same_projector_pixel_where_the_camera_now_sees_it() {
        let mut scan = crate::editor::wall::tests::leaning_scan("p");
        scan.folder = std::env::temp_dir().join(format!("lumap-moved-{}", std::process::id()));
        let photo = lumap_vision::Rgba::from_gray(&scan.white);
        scan.save(&photo).unwrap();
        let moved = scan.shifted(5.2, -2.0).unwrap();
        for (x, y) in [(60, 40), (100, 30), (40, 60)] {
            assert_eq!(moved.corr.get(x + 5, y - 2), scan.corr.get(x, y), "{x},{y}");
        }
        // What came in from beyond the old picture's edge was not seen.
        assert_eq!(moved.corr.get(0, 45), None);
        assert_eq!(moved.white.get(0, 45), 0);
        assert_eq!(moved.white.get(60, 40), scan.white.get(55, 42));
        // Saved: it loads back the same.
        let back = ScanData::load("p", &scan.folder).unwrap();
        // (The map is kept as 16-bit numbers: a hundredth of a pixel either way.)
        let near = |a: Option<lumap_core::geom::Vec2>, b: Option<lumap_core::geom::Vec2>| {
            a.zip(b).is_some_and(|(a, b)| a.distance(b) < 0.05)
        };
        assert!(near(back.corr.get(65, 38), scan.corr.get(60, 40)));
        // The store shifts every ready scan on a thread and takes them back in.
        let mut store = crate::editor::scan::ScanStore::default();
        store.put(back);
        assert_eq!(store.shift_all(-5.0, 2.0), 1);
        assert!(store.any_loading());
        // Shifting is seconds of work on a thread: a debug build under load takes its time.
        let deadline = Instant::now() + Duration::from_mins(1);
        while store.any_loading() && Instant::now() < deadline {
            store.receive();
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!store.any_loading(), "the shifted scan never came back");
        let again = store.get("p").unwrap();
        assert!(near(again.corr.get(60, 40), scan.corr.get(60, 40)));
        let _ = std::fs::remove_dir_all(&scan.folder);
    }

    #[test]
    fn moved_check_uses_main_camera_and_ignores_desk_webcam() {
        let mut scan = crate::editor::wall::tests::leaning_scan("p");
        scan.stats.camera = "wall-cam".into();
        for y in 15..55 {
            for x in 20..70 {
                let v = if (35..55).contains(&x) && (25..45).contains(&y) {
                    40
                } else {
                    220
                };
                scan.white.set(x, y, v);
            }
        }
        let scans = vec![Arc::new(scan)];
        let altered_desk = Frame::solid(
            scans[0].white.width,
            scans[0].white.height,
            [200, 10, 10, 255],
        );
        assert!(
            compare_for_camera(&scans, "desk-cam", &altered_desk).is_empty(),
            "frames from desk-cam must not be compared against wall-cam scans"
        );
        let white_rgba = lumap_vision::Rgba::from_gray(&scans[0].white);
        let matching_wall = Frame {
            width: white_rgba.width,
            height: white_rgba.height,
            rgba: white_rgba.data,
        };
        let seen_wall = compare_for_camera(&scans, "wall-cam", &matching_wall);
        assert_eq!(seen_wall.len(), 1);
        assert!(seen_wall[0].moved < 0.5);
    }

    #[test]
    fn multicam_move_tells_projector_camera_and_daylight_apart() {
        let mut base = Gray::from_fn(48, 36, |x, y| {
            if (14..32).contains(&x) && (10..26).contains(&y) {
                200
            } else {
                30
            }
        });
        base.set(16, 12, 50);
        let shifted = Gray::from_fn(48, 36, |x, y| {
            base.get(x.saturating_sub(5), y.saturating_sub(1))
        });
        let brighter = Gray::from_fn(48, 36, |x, y| base.get(x, y).saturating_add(30));

        let to_frame = |g: &Gray| {
            let rgba = lumap_vision::Rgba::from_gray(g);
            Frame {
                width: rgba.width,
                height: rgba.height,
                rgba: rgba.data,
            }
        };

        // 1. Both shifted -> projector moved.
        let both = vec![
            observe_camera("main", &base, &to_frame(&shifted)).unwrap(),
            observe_camera("side", &base, &to_frame(&shifted)).unwrap(),
        ];
        assert_eq!(diagnose_multicam_move(&both), MoveCause::ProjectorMoved);

        // 2. Only side shifted -> side camera moved.
        let one = vec![
            observe_camera("main", &base, &to_frame(&base)).unwrap(),
            observe_camera("side", &base, &to_frame(&shifted)).unwrap(),
        ];
        assert_eq!(
            diagnose_multicam_move(&one),
            MoveCause::CameraMoved {
                camera_id: "side".into()
            }
        );

        // 3. Neither shifted, room brightness rose -> daylight.
        let day = vec![
            observe_camera("main", &base, &to_frame(&brighter)).unwrap(),
            observe_camera("side", &base, &to_frame(&brighter)).unwrap(),
        ];
        assert_eq!(diagnose_multicam_move(&day), MoveCause::DaylightChanged);
    }
}

/// The watch through the app with two camera streams, a main camera and a side one, each
/// against its own view in the scan.
#[allow(clippy::unwrap_used)]
mod multicam_tests {
    use super::super::*;
    use crate::editor::scan::multicam::AuxScanView;
    use crate::editor::Editor;
    use lumap_core::project::{demo_project, CameraKind, CameraRole, CameraSlot};
    use lumap_sources::live_input::camera::{CameraBackend, CameraInfo, FakeCamera, FakeRig};
    use lumap_vision::graycode::ScanStats;
    use lumap_vision::{Gray, Rgba};
    use std::sync::Mutex;

    const W: u32 = 200;
    const H: u32 = 120;

    /// A room with plenty to match on, seen moved by `(dx, dy)` camera pixels.
    fn room(dx: i64, dy: i64) -> Gray {
        Gray::from_fn(W, H, |x, y| {
            let (bx, by) = (
                (i64::from(x) - dx).div_euclid(6),
                (i64::from(y) - dy).div_euclid(5),
            );
            let h = (bx.wrapping_mul(2_654_435_761) ^ by.wrapping_mul(40_503))
                .wrapping_mul(2_246_822_519);
            (30 + (h >> 7).rem_euclid(200)) as u8
        })
    }

    fn frame(g: &Gray) -> Frame {
        let rgba = Rgba::from_gray(g);
        Frame {
            width: rgba.width,
            height: rgba.height,
            rgba: rgba.data,
        }
    }

    fn nothing_mapped() -> lumap_vision::correspondence::Correspondence {
        lumap_vision::correspondence::Correspondence {
            cam_w: W,
            cam_h: H,
            proj_w: 160,
            proj_h: 90,
            proj: vec![[f32::NAN; 2]; (W * H) as usize],
            confidence: vec![255; (W * H) as usize],
            band: Vec::new(),
        }
    }

    fn scan_of(
        folder: std::path::PathBuf,
        camera: &str,
        corr: lumap_vision::correspondence::Correspondence,
    ) -> ScanData {
        let white = room(0, 0);
        ScanData::build(
            "left",
            folder,
            camera,
            corr,
            white.clone(),
            white.clone(),
            &Rgba::from_gray(&white),
            &ScanStats {
                valid_fraction: 1.0,
                mean_contrast: 0.8,
                bits_x: 7,
                bits_y: 6,
            },
        )
    }

    struct TwoCameras {
        app: LumapApp,
        rig: Arc<FakeRig>,
        main: Arc<Mutex<Frame>>,
        side: Arc<Mutex<Frame>>,
        _dirs: (tempfile::TempDir, tempfile::TempDir),
    }

    fn two_cameras(main_name: &str, side_name: &str) -> TwoCameras {
        two_cameras_with_corr(main_name, side_name, nothing_mapped())
    }

    /// The app with a scan of `left` seen by both cameras, both cameras on.
    fn two_cameras_with_corr(
        main_name: &str,
        side_name: &str,
        corr: lumap_vision::correspondence::Correspondence,
    ) -> TwoCameras {
        let dirs = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let mut scan = scan_of(dirs.0.path().to_path_buf(), main_name, corr.clone());
        let side_scan = scan_of(dirs.1.path().to_path_buf(), side_name, corr);
        scan.views.insert(
            "side".into(),
            AuxScanView {
                camera_id: "side".into(),
                camera_name: "Side".into(),
                role: CameraRole::SecondView,
                corr: side_scan.corr.clone(),
                map: side_scan.map.clone(),
                white: side_scan.white.clone(),
                black: side_scan.black.clone(),
                stats: side_scan.stats.clone(),
                lag_ms: 0,
            },
        );
        let mut p = demo_project();
        p.camera.device = main_name.into();
        p.camera.views.push(CameraSlot {
            id: "side".into(),
            name: "Side".into(),
            kind: CameraKind::Device {
                device: side_name.into(),
            },
            role: CameraRole::SecondView,
            view: lumap_core::camview::CameraView::default(),
            beam_dimming: false,
            looks_at: None,
        });
        let mut e = Editor::new(p, None);
        e.scans.put(scan);
        let mut app = crate::editor::ui_tests::app(e);

        let still = frame(&room(0, 0));
        let main = Arc::new(Mutex::new(still.clone()));
        let side = Arc::new(Mutex::new(still));
        let camera = |name: &str, shown: &Arc<Mutex<Frame>>| {
            let shown = Arc::clone(shown);
            FakeCamera::stepped(
                vec![CameraInfo::new(name, name)],
                Arc::new(move |_| shown.lock().unwrap().clone()),
            )
        };
        let rig = Arc::new(FakeRig::new(vec![
            camera(main_name, &main),
            camera(side_name, &side),
        ]));
        let backend: Arc<dyn CameraBackend> = rig.clone();
        app.editor.cameras = Arc::clone(&backend);
        app.camera =
            crate::editor::camera::fakes::listed(crate::editor::camera::CameraHub::new(backend));
        let opened = crate::editor::camera::fakes::eventually(|| {
            let now = Instant::now();
            let a = app.camera.ensure(main_name, now).is_some();
            let b = app.camera.ensure(side_name, now).is_some();
            a && b
        });
        assert!(opened, "the cameras never opened");
        TwoCameras {
            app,
            rig,
            main,
            side,
            _dirs: dirs,
        }
    }

    impl TwoCameras {
        /// Both cameras now see the room moved as given, and send that picture.
        fn see(&self, main: (i64, i64), side: (i64, i64)) {
            *self.main.lock().unwrap() = frame(&room(main.0, main.1));
            *self.side.lock().unwrap() = frame(&room(side.0, side.1));
            self.rig.camera(0).advance();
            self.rig.camera(1).advance();
        }

        /// Runs one check at `at` and takes in what it found.
        fn check(&mut self, at: Instant) {
            self.app.watch_camera(at);
            assert!(self.app.live.moved.running.is_some(), "no check started");
            let deadline = Instant::now() + Duration::from_secs(30);
            while self.app.live.moved.running.is_some() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(5));
                self.app.watch_camera(at);
            }
            assert!(
                self.app.live.moved.running.is_none(),
                "the check never ended"
            );
        }

        /// Two checks in a row, as the watch needs to believe a move.
        fn two_checks(&mut self) {
            let t0 = Instant::now();
            self.check(t0);
            self.check(t0 + EVERY);
        }
    }

    #[test]
    fn both_cameras_seeing_the_light_move_say_the_projector_shifted() {
        let mut t = two_cameras("Main cam, projector bumped", "Side cam, projector bumped");
        t.see((6, 1), (6, 1));
        t.two_checks();
        let w = &t.app.live.moved;
        assert!(w.moved.is_some(), "the main camera saw the move");
        assert_eq!(w.multicam_cause, Some(MoveCause::ProjectorMoved));
        assert!(w.notice().unwrap().starts_with("Projector shifted"));
    }

    #[test]
    fn only_the_main_camera_seeing_a_move_says_it_was_bumped() {
        let mut t = two_cameras("Main cam, bumped itself", "Side cam, held still");
        t.see((6, 1), (0, 0));
        t.two_checks();
        let w = &t.app.live.moved;
        assert_eq!(
            w.multicam_cause,
            Some(MoveCause::CameraMoved {
                camera_id: MAIN_CAMERA.into()
            })
        );
        assert!(w.notice().unwrap().starts_with("Main camera bumped"));
        assert!(
            !says_rig_moved(w.moved.as_ref(), w.multicam_cause.as_ref()),
            "a bumped camera is not a moved projector"
        );
    }

    #[test]
    fn only_the_side_camera_seeing_a_move_says_the_side_camera_was_bumped() {
        let mut t = two_cameras("Main cam, side bumped", "Side cam, bumped itself");
        t.see((0, 0), (-5, 2));
        t.two_checks();
        let w = &t.app.live.moved;
        assert_eq!(w.moved, None, "the main camera is where it was");
        assert_eq!(
            w.multicam_cause,
            Some(MoveCause::CameraMoved {
                camera_id: "Side".into()
            })
        );
        assert!(w.notice().unwrap().starts_with("Side camera bumped: Side"));
    }

    #[test]
    fn a_measured_move_is_forgotten_when_the_picture_is_turned() {
        let mut t = two_cameras("Main cam, turned", "Side cam, beside a turned one");
        t.see((5, 2), (0, 0));
        t.two_checks();
        assert!(t.app.live.moved.moved.is_some());
        // Five to the right would be five down in the turned picture: it is measured again.
        let turned = lumap_core::camview::CameraView::default().turned(90);
        t.app.editor.set_camera_view(turned, None);
        t.app.watch_camera(Instant::now());
        assert_eq!(t.app.live.moved.moved, None);
        assert_eq!(t.app.live.moved.notice(), None);
    }

    #[test]
    fn every_cause_has_a_plain_sentence_and_daylight_alone_says_nothing() {
        assert_eq!(diagnosis(&MoveCause::Steady), None);
        assert!(diagnosis(&MoveCause::MultipleCamerasMoved(vec![
            "A".into(),
            "B".into()
        ]))
        .unwrap()
        .contains("A, B"));
        assert!(diagnosis(&MoveCause::DaylightChanged)
            .unwrap()
            .starts_with("Daylight changed"));
        let mut w = Watch {
            multicam_cause: Some(MoveCause::DaylightChanged),
            ..Watch::default()
        };
        assert_eq!(w.notice(), None, "nothing moved, nothing to say");
        w.moved = Some(Seen::of(
            "p",
            Shift {
                dx: 5.0,
                dy: 0.0,
                score: 0.9,
            },
        ));
        assert!(w.notice().unwrap().starts_with("Daylight changed"));
        // Even with `moved == None`, a camera/projector multicam cause shows a notice.
        let cam_only = Watch {
            multicam_cause: Some(MoveCause::CameraMoved {
                camera_id: "Side".into(),
            }),
            ..Watch::default()
        };
        assert!(cam_only
            .notice()
            .is_some_and(|n| n.starts_with("Side camera bumped: Side")));
    }

    #[test]
    fn five_px_nudge_in_live_show_drops_main_and_hands_over_to_side_within_one_second() {
        let mut corr = nothing_mapped();
        corr.proj = vec![[80.0, 45.0]; (W * H) as usize];
        let mut t = two_cameras_with_corr("Main cam, nudge test", "Side cam, backup", corr);
        t.app.editor.show_mode = true;
        t.app.live.hands.at_the_wall = true;
        let t0 = Instant::now();
        t.app.watch_camera(t0);
        assert!(!t.app.live.moved.lost_proof("Main cam, nudge test"));
        t.see((5, 0), (0, 0));
        t.app.watch_camera(t0 + NUDGE_EVERY);
        assert!(t.app.live.moved.lost_proof("Main cam, nudge test"));
        assert!(!t.app.live.moved.lost_proof("Side cam, backup"));
        assert!(t
            .app
            .live
            .moved
            .notice()
            .is_some_and(|n| n == "Hands now through Side: the main one moved."));
        let hand = lumap_vision::gestures::HandPose {
            landmarks: [lumap_core::geom::Vec2::new(80.0, 45.0); 21],
            handedness: 1.0,
            score: 1.0,
            track: 1,
            carried: false,
        };
        let seen_of = |cam: &str| crate::editor::vision::Seen {
            camera: cam.into(),
            hands: vec![hand],
            size: (W, H),
            ..Default::default()
        };
        t.app.hand_cursor(&seen_of("Main cam, nudge test"));
        assert!(t.app.editor.hand_cursor.is_empty());
        t.app.hand_cursor(&seen_of("Side cam, backup"));
        assert!(t.app.editor.hand_cursor.contains_key("left"));
    }

    /// The app in a live show that follows hands at the wall, both cameras reading the wall from
    /// left to right.
    fn live_with_hands(main_name: &str, side_name: &str) -> TwoCameras {
        let mut corr = nothing_mapped();
        for (i, at) in corr.proj.iter_mut().enumerate() {
            let (x, y) = (i as u32 % W, i as u32 / W);
            *at = [x as f32 * 0.8, y as f32 * 0.75];
        }
        let mut t = two_cameras_with_corr(main_name, side_name, corr);
        t.see((0, 0), (0, 0));
        t.app.editor.show_mode = true;
        t.app.live.hands.at_the_wall = true;
        t
    }

    /// `camera` sees a hand `x` pixels across its picture. Gives how far across the wall the
    /// pointer is then, from 0 to 1.
    fn hand_at(t: &mut TwoCameras, camera: &str, x: f64) -> Option<f64> {
        let hand = lumap_vision::gestures::HandPose {
            landmarks: [lumap_core::geom::Vec2::new(x, 60.0); 21],
            handedness: 1.0,
            score: 1.0,
            track: 1,
            carried: false,
        };
        t.app.hand_cursor(&crate::editor::vision::Seen {
            camera: camera.into(),
            hands: vec![hand],
            size: (W, H),
            ..Default::default()
        });
        t.app.editor.hand_cursor.get("left").map(|(at, _)| at.x)
    }

    fn about(at: Option<f64>, x: f64) -> bool {
        at.is_some_and(|at| (at - x).abs() < 0.08)
    }

    #[test]
    fn a_hand_goes_over_to_the_second_camera_without_a_jump_and_comes_back_once() {
        let (main, side) = ("Main cam, knocked", "Side cam, sees the hand too");
        let mut t = live_with_hands(main, side);
        let t0 = Instant::now();
        t.app.watch_camera(t0);
        assert!(about(hand_at(&mut t, main, 60.0), 0.3));
        t.see((5, 0), (0, 0));
        t.app.watch_camera(t0 + NUDGE_EVERY);
        assert_eq!(t.app.live.moved.hands_through(), Some(side));
        // The check may take a while on a busy computer: the hand was seen a moment ago.
        let mut there = [("left".to_string(), lumap_core::geom::Vec2::new(0.3, 0.5))];
        t.app.carry_over(main, &mut there, false, Instant::now());
        // The main camera is not believed any more, and the other has not found the hand yet:
        // the pointer waits where it was.
        assert!(about(hand_at(&mut t, main, 180.0), 0.3));
        // The other camera has the hand further on: the pointer sets out from where it was.
        let first = hand_at(&mut t, side, 140.0).unwrap();
        assert!(first < 0.5, "it jumped to {first}");
        std::thread::sleep(Duration::from_millis(1100));
        assert!(about(hand_at(&mut t, side, 140.0), 0.7));
        // Put back: it is believed after two seconds, and not before.
        for (ms, through) in [(1000, Some(side)), (2500, Some(side)), (3100, None)] {
            t.see((0, 0), (0, 0));
            t.app.watch_camera(t0 + Duration::from_millis(ms));
            assert_eq!(t.app.live.moved.hands_through(), through, "after {ms} ms");
        }
        assert_eq!(t.app.live.moved.notice(), None);
        assert_eq!(t.app.editor.status, "Hands are with the main camera again.");
        std::thread::sleep(Duration::from_millis(1100));
        assert!(about(hand_at(&mut t, main, 60.0), 0.3));
    }

    #[test]
    fn a_main_camera_that_stops_hands_over_within_a_second() {
        let (main, side) = ("Main cam, unplugged", "Side cam, still there");
        let mut t = live_with_hands(main, side);
        let t0 = Instant::now();
        t.app.watch_camera(t0);
        t.rig.camera(0).fail_for_good("unplugged");
        t.app.watch_camera(t0 + Duration::from_millis(100));
        assert_eq!(t.app.live.moved.hands_through(), None, "it may be a moment");
        t.app.watch_camera(t0 + Duration::from_millis(700));
        assert_eq!(
            t.app.live.moved.notice().as_deref(),
            Some("Hands now through Side: the main one stopped.")
        );
        assert!(about(hand_at(&mut t, side, 140.0), 0.7));
        // What the main camera said last is not placed any more.
        assert!(!about(hand_at(&mut t, main, 60.0), 0.3));
    }

    #[test]
    fn the_second_camera_is_let_go_at_once_when_cameras_go_off_or_nothing_follows_hands() {
        for (main, side, off) in [
            ("Main cam, before off", "Side cam, turned off", true),
            ("Main cam, before hands end", "Side cam, not needed", false),
        ] {
            let mut t = live_with_hands(main, side);
            let t0 = Instant::now();
            t.app.watch_camera(t0);
            t.see((5, 0), (0, 0));
            t.app.watch_camera(t0 + NUDGE_EVERY);
            assert_eq!(t.app.live.moved.hands_through(), Some(side));
            if off {
                t.app.set_camera_busy(None, true);
            } else {
                t.app.live.hands.at_the_wall = false;
            }
            // Before the next check of the cameras is due.
            t.app
                .watch_camera(t0 + NUDGE_EVERY + Duration::from_millis(20));
            assert_eq!(t.app.live.moved.hands_through(), None, "{side}");
        }
    }

    #[test]
    fn a_second_camera_that_is_there_for_the_people_is_not_taken_for_hands() {
        let (main, side) = ("Main cam, knocked alone", "Side cam, for the people");
        let mut t = live_with_hands(main, side);
        let cameras = &mut t.app.editor.project.camera;
        cameras.set_looks_at(side, lumap_core::project::LooksAt::People);
        let t0 = Instant::now();
        t.app.watch_camera(t0);
        t.see((5, 0), (0, 0));
        t.app.watch_camera(t0 + NUDGE_EVERY);
        assert!(t.app.live.moved.lost_proof(main));
        assert_eq!(t.app.live.moved.hands_through(), None);
        assert_eq!(hand_at(&mut t, main, 60.0), None);
    }
}
