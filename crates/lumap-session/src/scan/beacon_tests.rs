#![allow(clippy::float_cmp, clippy::unwrap_used)]
use super::*;
use crate::state::pad_live::Light;
use lumap_core::haptics::ControllerRole;
use lumap_core::project::demo_project;
use lumap_sources::live_input::camera::FakeCamera;
use lumap_sources::live_input::gamepad::{ControllerDevice, ControllerKey, GamepadState};
use std::collections::HashMap;
use std::sync::Arc;

const SIZE: (u32, u32) = (80, 60);

fn device(n: u8, light: Option<u8>) -> ControllerDevice {
    ControllerDevice {
        key: ControllerKey::Mac([n, 0, 0, 0, 0, 1]),
        slot: n,
        rumble_slot: Some(n),
        light,
        state: GamepadState {
            connected: true,
            ..GamepadState::default()
        },
    }
}

fn id(n: u8) -> String {
    ControllerKey::Mac([n, 0, 0, 0, 0, 1]).id()
}

/// A room: the controllers in it, each with where the camera sees its light (or not).
struct Room {
    editor: Editor,
    pads: Vec<ControllerDevice>,
    at: HashMap<u8, [u32; 2]>,
    lit: HashMap<u8, Light>,
    now: Instant,
    seen: u64,
}

impl Room {
    /// Lamps 1, 2, 3... at `at` in the camera's picture, through light links of the same
    /// number.
    fn with(at: &[Option<[u32; 2]>]) -> Self {
        let mut editor = Editor::new(demo_project(), None);
        let mut room = HashMap::new();
        let mut pads = Vec::new();
        for (n, place) in (1u8..).zip(at) {
            pads.push(device(n, Some(n)));
            editor.bind_pad_role(&id(n), ControllerRole::RoomLamp);
            if let Some(p) = place {
                room.insert(n, *p);
            }
        }
        editor.set_pads(&pads);
        Self {
            editor,
            pads,
            at: room,
            lit: HashMap::new(),
            now: Instant::now(),
            seen: 0,
        }
    }

    fn picture(&self) -> Rgba {
        let (w, h) = SIZE;
        let mut out = Rgba {
            width: w,
            height: h,
            data: [40, 40, 40, 255].repeat((w * h) as usize),
        };
        for (link, (rgb, _, _)) in &self.lit {
            let Some([x, y]) = self.at.get(link) else {
                continue;
            };
            for (px, py) in (0..9).map(|i| (x + i % 3, y + i / 3)) {
                let i = ((py * w + px) * 4) as usize;
                for (c, v) in rgb.iter().enumerate() {
                    out.data[i + c] = 40u8.saturating_add(*v);
                }
            }
        }
        out
    }

    /// Runs `scan` to its end, a thirtieth of a second at a time, calling `each` before every
    /// frame. Returns how many frames showed more than one lamp lit.
    fn run(&mut self, mut scan: BeaconScan, mut each: impl FnMut(&mut Self, &BeaconScan)) -> usize {
        let mut crowded = 0;
        for _ in 0..2000 {
            each(self, &scan);
            self.now += Duration::from_millis(33);
            self.seen += 1;
            self.editor.set_pads_at(&self.pads, self.now);
            for (link, light) in self.editor.pad_lights(&scan.lighting(), true, self.now) {
                self.lit.insert(link, light);
            }
            let shining = self.lit.values().filter(|(rgb, _, _)| *rgb != [0; 3]);
            crowded += usize::from(shining.count() > 1);
            let picture = self.picture();
            let step = scan.look(
                &mut self.editor,
                self.seen,
                || Some(picture),
                Duration::ZERO,
                self.now,
            );
            let next = match step {
                Step::Going => true,
                Step::Next(r) => scan.turn_to_next(&mut self.editor, r, self.now),
                Step::Over(why) => panic!("{why}"),
            };
            if !next {
                scan.sum_up(&mut self.editor);
                return crowded;
            }
        }
        panic!("it never ended");
    }

    fn locate_all(&mut self) -> BeaconScan {
        BeaconScan::start(self.editor.lamps_to_locate(), self.now)
    }

    fn place(&self, n: u8) -> Option<[f64; 2]> {
        Some(self.editor.project.game.place_of(&id(n))?.camera_pos)
    }
}

#[test]
fn every_lamp_is_found_by_its_own_light_while_the_others_are_dark() {
    // Two of them side by side: only one is ever lit, so they cannot be mixed up.
    let mut room = Room::with(&[Some([10, 10]), Some([14, 10]), Some([60, 40])]);
    let scan = room.locate_all();
    let crowded = room.run(scan, |_, _| {});
    assert_eq!(crowded, 0, "one light at a time");
    for (n, x, y) in [(1, 11.5, 11.5), (2, 15.5, 11.5), (3, 61.5, 41.5)] {
        let [u, v] = room.place(n).unwrap();
        assert!(
            (u * 80.0 - x).abs() < 0.1 && (v * 60.0 - y).abs() < 0.1,
            "{n}: {u} {v}"
        );
    }
    assert_eq!(room.editor.status, "All 3 lamps are located.");
    assert!(room.editor.game.beacon_view.is_none());
    // The room's light comes back on every one of them.
    let after = Lighting::Room(([200, 100, 0], 0, 0));
    let told = room.editor.pad_lights(&after, true, room.now);
    assert_eq!(told.len(), 3);
    assert!(told.iter().all(|(_, (rgb, _, _))| *rgb == [200, 100, 0]));
}

#[test]
fn one_out_of_sight_says_so_and_the_others_are_still_found() {
    let mut room = Room::with(&[Some([10, 10]), None, Some([60, 40])]);
    room.editor.rename_pad(&id(2), "Shelf");
    let scan = room.locate_all();
    room.run(scan, |_, _| {});
    assert!(room.place(1).is_some() && room.place(2).is_none() && room.place(3).is_some());
    let said = "2 of 3 lamps located. Not found: Shelf.";
    assert_eq!(room.editor.status, said);
    assert_eq!(
        room.editor.game.beacon_view,
        Some(BeaconView::Failed(said.into()))
    );
    let trouble = |r: &Room, n| r.editor.game.pads.live.get(&id(n)).unwrap().trouble.clone();
    assert!(trouble(&room, 2)
        .unwrap()
        .contains("did not see Shelf's light"));
    assert_eq!(trouble(&room, 1), None);
    // Turned to the camera and located on its own: the trouble is over.
    room.at.insert(2, [30, 30]);
    room.run(BeaconScan::start(vec![id(2)], room.now), |_, _| {});
    assert!(room.place(2).is_some());
    assert_eq!(trouble(&room, 2), None);
    assert!(room
        .editor
        .status
        .starts_with("Shelf located in camera view"));
}

#[test]
fn a_lamp_unplugged_half_way_does_not_stop_the_rest() {
    let mut room = Room::with(&[Some([10, 10]), Some([30, 10]), Some([60, 40])]);
    let scan = room.locate_all();
    room.run(scan, |room, scan| {
        if scan.looking_for() == id(2) {
            room.pads.retain(|p| p.id() != id(2));
        }
    });
    assert!(room.place(1).is_some() && room.place(2).is_none() && room.place(3).is_some());
    let trouble = room
        .editor
        .game
        .pads
        .live
        .get(&id(2))
        .unwrap()
        .trouble
        .clone();
    assert!(trouble.unwrap().contains("went away"));
}

#[test]
fn a_lamp_with_no_light_is_to_be_placed_by_hand() {
    let mut room = Room::with(&[Some([10, 10]), Some([30, 10])]);
    room.pads[1].light = None;
    let scan = room.locate_all();
    room.run(scan, |_, _| {});
    let trouble = |room: &Room| {
        room.editor
            .game
            .pads
            .live
            .get(&id(2))
            .unwrap()
            .trouble
            .clone()
    };
    assert!(trouble(&room).unwrap().contains("Press Place it"));
    let by_hand = room.editor.project.game.place_of(&id(1)).cloned().unwrap();
    assert!(room.editor.place_lamp(&id(2), by_hand.clone()));
    assert_eq!(room.editor.project.game.place_of(&id(2)), Some(&by_hand));
    assert_eq!(trouble(&room), None);
    room.editor.undo();
    assert_eq!(room.place(2), None);
    assert!(room.place(1).is_some(), "each lamp undoes on its own");
}

#[test]
fn nothing_to_look_with_is_said_at_once() {
    let mut editor = Editor::new(demo_project(), None);
    let mut camera = CameraHub::new(Arc::new(FakeCamera::solid(
        "no camera (beacon test)",
        8,
        8,
        [0, 0, 0, 255],
    )));
    let now = Instant::now();
    let mut slot = Some(BeaconScan::start(editor.lamps_to_locate(), now));
    assert!(tick(&mut slot, &mut editor, &mut camera, None, None, now));
    assert!(slot.is_none());
    let Some(BeaconView::Failed(why)) = &editor.game.beacon_view else {
        panic!("{:?}", editor.game.beacon_view);
    };
    assert!(why.contains("Choose a camera"));
    assert!(!tick(&mut slot, &mut editor, &mut camera, None, None, now));
}

#[test]
fn point_in_surface_and_describe_location_behave_cleanly() {
    let proj = demo_project();
    let left = proj.surfaces.iter().find(|s| s.id == "wall-left").unwrap();
    assert!(point_in_surface(left, Vec2::new(0.5, 0.5)));

    let loc = ControllerLocation {
        camera_pos: [0.4, 0.6],
        projector: Some("left".into()),
        projector_pos: Some([0.5, 0.5]),
        stage_pos: [0.25, 0.5],
        surface_id: Some("wall-left".into()),
        confidence: 0.9,
        by_hand: false,
    };
    assert_eq!(
        describe_location(&loc),
        "Controller located on wall-left (projector left: 25%, 50%)"
    );
    assert!(describe_place("Shelf", &loc).starts_with("Shelf located on wall-left"));
}

/// The rule: where a controller was found belongs to the show and the scan it was found
/// in. It goes with its surface, its projector or its scan, and no other show has it.
#[test]
fn a_found_controller_is_forgotten_with_its_surface_its_scan_or_its_show() {
    let located = || {
        let mut e = Editor::new(demo_project(), None);
        e.edit(|p| p.outputs[0].scan = Some("left.lumap-scan".into()));
        let (projector, surface) = (e.project.outputs[0].id.clone(), "wall-left".to_string());
        e.edit(|p| {
            p.game.controller_location = Some(ControllerLocation {
                camera_pos: [0.4, 0.6],
                projector: Some(projector),
                projector_pos: Some([0.5, 0.5]),
                stage_pos: [0.25, 0.5],
                surface_id: Some(surface),
                confidence: 0.9,
                by_hand: false,
            });
        });
        e
    };
    let found = |e: &Editor| e.project.game.controller_location.is_some();

    let mut e = located();
    e.edit(|p| p.master = 0.5);
    assert!(found(&e), "another edit leaves it");
    e.edit(|p| p.surfaces.retain(|s| s.id != "wall-left"));
    assert!(!found(&e), "its surface went");
    e.undo();
    assert!(found(&e), "and came back with it");
    e.edit(|p| p.outputs[0].scan = None);
    assert!(!found(&e), "its scan went");

    // Saved with its show, and opened again or with another name: it says nothing.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("second.lumap.toml");
    located().project.save(&path).unwrap();
    assert!(!found(&Editor::open(&path).unwrap()));
}

/// A lamp stands in the room whatever the show does: it keeps its place when the show is saved
/// and opened again, or a surface is deleted. Without its projector or its scan nothing says
/// where that is.
#[test]
fn a_lamp_keeps_its_place_and_names_no_surface_that_went() {
    let mut e = Editor::new(demo_project(), None);
    e.edit(|p| p.outputs[0].scan = Some("left.lumap-scan".into()));
    let projector = e.project.outputs[0].id.clone();
    let at = |projector: &str, surface: &str| ControllerLocation {
        camera_pos: [0.4, 0.6],
        projector: Some(projector.into()),
        projector_pos: Some([0.5, 0.5]),
        stage_pos: [0.25, 0.5],
        surface_id: Some(surface.into()),
        confidence: 0.9,
        by_hand: false,
    };
    for (n, surface) in [(1, "wall-left"), (2, "wall-right")] {
        assert!(e.bind_pad_role(&id(n), ControllerRole::RoomLamp));
        assert!(e.place_lamp(&id(n), at(&projector, surface)));
    }
    let place = |e: &Editor, n: u8| e.project.game.place_of(&id(n)).cloned();
    let surface = |e: &Editor, n: u8| place(e, n).unwrap().surface_id;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("lamps.lumap.toml");
    e.project.save(&path).unwrap();
    let next_day = Editor::open(&path).unwrap();
    assert_eq!(
        place(&next_day, 1),
        place(&e, 1),
        "still there the next day"
    );
    assert_eq!(place(&next_day, 2), place(&e, 2));

    e.edit(|p| p.surfaces.retain(|s| s.id != "wall-left"));
    assert_eq!(place(&e, 1).unwrap().projector_pos, Some([0.5, 0.5]));
    assert_eq!(surface(&e, 1), None, "it names no surface that went");
    assert!(surface(&e, 2).is_some(), "the other is as it was");
    e.undo();
    assert_eq!(surface(&e, 1).as_deref(), Some("wall-left"));

    e.edit(|p| p.outputs[0].scan = None);
    assert_eq!((place(&e, 1), place(&e, 2)), (None, None), "its scan went");
    assert!(e.project.game.is_lamp(&id(1)), "it is a lamp all the same");

    // A show that names what it does not have is put right as it opens.
    let mut odd = next_day.project.clone();
    odd.game.lamps[0].location = Some(at("no-such-projector", "wall-left"));
    odd.game.lamps[1].location = Some(at(&projector, "no-such-surface"));
    let odd = Editor::new(odd, None);
    assert_eq!(place(&odd, 1), None);
    assert_eq!(surface(&odd, 2), None);
}

/// A lamp put on a projector's picture by hand is where the person said, whatever a scan taken
/// afterwards makes of the camera's picture.
#[test]
fn a_scan_keeps_a_lamp_placed_by_hand_where_it_was_put() {
    let project = demo_project();
    let scans = [Arc::new(crate::scan::leaning_scan("left"))];
    let at = [0.3, 0.4];
    let put = place_by_hand(&project, "left", Vec2::new(at[0], at[1]), None);
    assert!(put.by_hand && put.camera_pos == at);
    let seen = remap_location(&project, &scans, &put).unwrap();
    assert_eq!(seen.projector_pos, Some(at));
    assert!(seen.by_hand);
    assert_ne!(seen.camera_pos, at, "now the camera's own picture is known");
    // Scanned once more, it is followed as one the camera found is, and is still by hand.
    let again = remap_location(&project, &scans, &seen).unwrap_or_else(|| seen.clone());
    let [x, y] = again.projector_pos.unwrap();
    assert!(
        (x - 0.3).abs() < 0.03 && (y - 0.4).abs() < 0.03,
        "{again:?}"
    );
    assert!(again.by_hand);
    assert!(describe_place("Shelf", &again).starts_with("Shelf placed by hand"));
}

/// A light at 30.6 pixels across is on pixel 30, not on 31: a picture turned half round, where
/// it is at `w - 30.6`, reads the very same pixel.
#[test]
fn a_light_is_read_at_the_pixel_it_is_on_whichever_way_the_picture_is_turned() {
    let scan = crate::scan::leaning_scan("left");
    let (w, h) = (scan.corr.cam_w, scan.corr.cam_h);
    let share = |x: f64, y: f64| Vec2::new(x / f64::from(w), y / f64::from(h));
    let there = lookup_corr(&scan.corr, share(80.6, 45.7)).unwrap();
    assert_eq!(Some(there), scan.corr.get(80, 45));
    let half = lumap_core::camview::CameraView::default().turned(180);
    let turned = crate::scan::reorient::reorient_scan(&scan, half).unwrap();
    let at = share(f64::from(w) - 80.6, f64::from(h) - 45.7);
    assert_eq!(lookup_corr(&turned.corr, at), Some(there));
}

#[test]
fn a_controller_is_found_through_a_camera_3s_late_skipping_stale_frames() {
    let mut room = Room::with(&[Some([20, 18])]);
    let mut scan = room.locate_all();
    let lag = Duration::from_secs(3);
    let mut history: VecDeque<(Instant, Rgba)> = VecDeque::new();
    let mut reads = 0usize;
    let mut found = false;
    for tick_idx in 0..400u32 {
        room.now += Duration::from_millis(50);
        // Send a new frame only on even ticks to verify unchanged frames are not re-read.
        if tick_idx % 2 == 0 {
            room.seen += 1;
        }
        room.editor.set_pads_at(&room.pads, room.now);
        for (link, light) in room.editor.pad_lights(&scan.lighting(), true, room.now) {
            room.lit.insert(link, light);
        }
        history.push_back((room.now, room.picture()));
        let delayed = history
            .iter()
            .rev()
            .find(|(t, _)| room.now.saturating_duration_since(*t) >= lag)
            .map_or_else(|| history[0].1.clone(), |(_, img)| img.clone());
        let step = scan.look(
            &mut room.editor,
            room.seen,
            || {
                reads += 1;
                Some(delayed.clone())
            },
            lag,
            room.now,
        );
        match step {
            Step::Going => {}
            Step::Next(res) => {
                assert!(res.is_ok(), "{res:?}");
                assert!(!scan.turn_to_next(&mut room.editor, res, room.now));
                scan.sum_up(&mut room.editor);
                found = true;
                break;
            }
            Step::Over(why) => panic!("{why}"),
        }
    }
    assert!(found, "3 s late camera should locate the controller");
    let [u, v] = room.place(1).unwrap();
    assert!((u * 80.0 - 21.5).abs() < 0.2 && (v * 60.0 - 19.5).abs() < 0.2);
    assert!(
        reads < 100,
        "expected duplicate unchanged frames to be skipped, got {reads} reads"
    );
}

#[test]
fn map_hit_to_location_for_camera_ignores_another_cameras_scan() {
    let project = demo_project();
    let mut scan = crate::scan::leaning_scan("left");
    scan.stats.camera = "cam-a".into();
    let scans = [Arc::new(scan)];
    let hit = BeaconHit {
        camera_pos: Vec2::new(0.5, 0.5),
        camera_px: [80, 45],
        confidence: 1.0,
    };
    let wrong = map_hit_to_location_for_camera(&project, &scans, Some("cam-b"), hit);
    assert!(wrong.projector.is_none());
    let right = map_hit_to_location_for_camera(&project, &scans, Some("cam-a"), hit);
    assert_eq!(right.projector.as_deref(), Some("left"));
}
