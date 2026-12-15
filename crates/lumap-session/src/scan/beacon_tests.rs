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
    assert!(trouble(&room).unwrap().contains("Place it by hand"));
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
    };
    assert_eq!(
        describe_location(&loc),
        "Controller located on wall-left (left: 25%, 50%)"
    );
    assert!(describe_place("Shelf", &loc).starts_with("Shelf located on wall-left"));
}
