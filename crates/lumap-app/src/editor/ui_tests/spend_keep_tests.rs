//! The frame after a message to the companion never waits for the disk to save what the
//! Co-Pilot spent (`todo/freeze-after-telling-the-companion`).

use super::*;
use crate::editor::spend_keep::SpendKeep;
use crate::settings::spend::{Kept, Spend};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const DAY: u64 = 20_000;

/// A writer stuck the way a busy disk is, until the test lets it go; it says each spend it
/// was given.
fn stuck_writer() -> (SpendKeep, Sender<()>, Receiver<Spend>) {
    let (go, gate) = channel::<()>();
    let gate = Mutex::new(gate);
    let (said, heard) = channel::<Spend>();
    let said = Mutex::new(said);
    let keep = SpendKeep::with_writer(Arc::new(move |spend, _settings| {
        let _ = said
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .send(spend);
        let _ = gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .recv_timeout(Duration::from_secs(30));
        Ok(Kept::Written)
    }));
    (keep, go, heard)
}

fn spent(h: &mut Harness<'static, LumapApp>, usd: f64) {
    let app = h.state_mut();
    app.live.assistant.today_day = DAY;
    app.live.assistant.today_cost_usd = usd;
}

#[test]
fn a_frame_goes_on_while_the_spend_is_still_being_written() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let (keep, go, heard) = stuck_writer();
    {
        let app = h.state_mut();
        app.settings_applied = true;
        app.live.spend_keep = keep;
        app.live.assistant.set_day_clock(Arc::new(|| Some(DAY)));
    }
    spent(&mut h, 0.002);
    let started = Instant::now();
    h.run_steps(1);
    // The writer has the spend and is stuck on it; the frame came back all the same.
    let first = heard.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(
        first,
        Spend {
            day: DAY,
            usd: 0.002
        }
    );
    spent(&mut h, 0.004);
    h.run_steps(1);
    spent(&mut h, 0.006);
    h.run_steps(1);
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "three frames took {:?} while the writer was stuck",
        started.elapsed()
    );
    // The settings in memory have the newest spend, for every other save to carry.
    assert_eq!(h.state().settings.assistant.today_day, DAY);
    assert!((h.state().settings.assistant.today_cost_usd - 0.006).abs() < 1e-9);
    // Let the disk go: the spend overtaken while it waited is never written, the newest is.
    go.send(()).unwrap();
    let next = heard.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(
        next,
        Spend {
            day: DAY,
            usd: 0.006
        }
    );
    go.send(()).unwrap();
    assert!(heard.recv_timeout(Duration::from_millis(200)).is_err());
}

#[test]
fn closing_saves_the_spend_itself_when_the_writer_is_still_stuck() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let (keep, go, heard) = stuck_writer();
    {
        let app = h.state_mut();
        app.settings_applied = true;
        app.live.spend_keep = keep;
        app.live.assistant.set_day_clock(Arc::new(|| Some(DAY)));
    }
    spent(&mut h, 0.003);
    h.run_steps(1);
    heard.recv_timeout(Duration::from_secs(10)).unwrap();
    // The writer is stuck on the disk; lumap closes.
    h.state_mut().close_confirmed = true;
    h.run_steps(1);
    let saved = crate::settings::Settings::load_from(&config_dir().join("settings.toml")).unwrap();
    assert_eq!(saved.assistant.today_day, DAY);
    assert!((saved.assistant.today_cost_usd - 0.003).abs() < 1e-9);
    go.send(()).unwrap();
}
