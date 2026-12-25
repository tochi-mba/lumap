//! The lines a camera's helper is asked and answers with, and a helper that hangs.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::live_input::input_inject::Ender;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::time::Instant;

#[test]
fn a_camera_is_named_letter_for_letter_in_the_helpers_lines() {
    assert_eq!(list_line("Cam é"), "L 00430061006d002000e9");
    assert_eq!(
        set_line("C", ControlKind::Exposure, -6, false),
        "S 0043 exposure -6 M"
    );
    assert_eq!(
        set_line("C", ControlKind::Focus, 30, true),
        "S 0043 focus 30 A"
    );
}

#[test]
fn the_helpers_answers_are_read_and_what_makes_no_sense_is_left_out() {
    let controls = parse_reply(
        "OK focus,0,250,5,60,1,1,1 exposure,-11,-2,0,-6,0,1,1 zoom,1,2,3 gain,9,1,1,1,0,0,1\r\n",
    )
    .unwrap();
    assert_eq!(controls.len(), 2);
    assert_eq!(
        controls[0],
        Control {
            kind: ControlKind::Focus,
            min: 0,
            max: 250,
            step: 5,
            value: 60,
            auto: true,
            can_auto: true,
            can_manual: true,
        }
    );
    assert_eq!((controls[1].value, controls[1].step), (-6, 1));
    assert!(!controls[1].auto);
    assert_eq!(parse_reply("OK"), Ok(Vec::new()));
    assert!(parse_reply("GONE").unwrap_err().contains("not connected"));
    assert!(parse_reply("NO 80070490").unwrap_err().contains("80070490"));
    assert!(parse_reply("").is_err());
}

#[test]
fn the_mains_are_told_by_the_country_unless_it_has_both() {
    assert_eq!(mains_of("GB"), Some(1));
    assert_eq!(mains_of("US"), Some(2));
    assert_eq!(mains_of("JP"), None);
    assert_eq!(mains_of("001"), None);
    assert_eq!(mains_of(""), None);
}

#[test]
fn a_value_is_rounded_to_one_the_camera_has() {
    let focus = FakeControls::webcam().real(ControlKind::Focus).unwrap();
    assert_eq!(focus.nearest(62), 60);
    assert_eq!(focus.nearest(63), 65);
    assert_eq!(focus.nearest(-9), 0);
    assert_eq!(focus.nearest(9000), 250);
    let odd = Control {
        max: 252,
        step: 100,
        ..focus
    };
    assert_eq!(odd.nearest(252), 200);
}

/// A helper that answers its first question and is silent on the next, until it is ended.
struct Hangs {
    asked: usize,
    end: Sender<()>,
    ended: Receiver<()>,
}

impl LineHelper for Hangs {
    fn exchange(&mut self, _line: &str) -> Result<String, String> {
        self.asked += 1;
        if self.asked == 1 {
            return Ok("OK gain,0,255,1,64,0,0,1".into());
        }
        let _ = self.ended.recv();
        Err("the helper was ended".into())
    }

    fn ender(&self) -> Option<Ender> {
        let end = Mutex::new(self.end.clone());
        Some(Arc::new(move || {
            let _ = lock(&end).send(());
        }))
    }
}

#[test]
fn a_helper_that_hangs_is_ended_and_the_next_question_gets_a_fresh_one() {
    let start: HelperStarter = Arc::new(|| {
        let (end, ended) = channel();
        Ok(Box::new(Hangs {
            asked: 0,
            end,
            ended,
        }) as Box<dyn LineHelper>)
    });
    let mut controls = HelperControls::new("C", start);
    controls.patience = Duration::from_millis(100);
    assert_eq!(controls.list().unwrap()[0].value, 64);
    let asked = Instant::now();
    assert!(controls.set(ControlKind::Gain, 10, false).is_err());
    assert!(asked.elapsed() < Duration::from_secs(8));
    assert_eq!(controls.list().unwrap().len(), 1);
}
