use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};

fn spend(usd: f64) -> Spend {
    Spend { day: 1, usd }
}

/// A writer stuck the way a busy disk is until the test lets it go; it says each spend.
fn stuck() -> (SpendKeep, Sender<()>, Receiver<Spend>) {
    let (go, gate) = channel::<()>();
    let gate = Mutex::new(gate);
    let (said, heard) = channel::<Spend>();
    let said = Mutex::new(said);
    let keep = SpendKeep::with_writer(Arc::new(move |spend, _: &Settings| {
        said.lock().unwrap().send(spend).unwrap();
        let _ = gate.lock().unwrap().recv_timeout(Duration::from_secs(30));
        Ok(Kept::Written)
    }));
    (keep, go, heard)
}

#[test]
fn keeping_never_waits_and_only_the_newest_waiting_spend_is_written() {
    let (mut keep, go, heard) = stuck();
    let settings = Settings::default();
    let started = Instant::now();
    keep.keep(spend(0.1), &settings);
    let first = heard.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(first, spend(0.1));
    keep.keep(spend(0.2), &settings);
    keep.keep(spend(0.3), &settings);
    assert!(started.elapsed() < Duration::from_secs(5));
    go.send(()).unwrap();
    let next = heard.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(next, spend(0.3));
    go.send(()).unwrap();
    assert!(heard.recv_timeout(Duration::from_millis(200)).is_err());
    assert!(keep.finish(Duration::from_secs(5)));
}

#[test]
fn a_spend_the_disk_refused_is_tried_again() {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&calls);
    let mut keep = SpendKeep::with_writer(Arc::new(move |_, _: &Settings| {
        if seen.fetch_add(1, Ordering::SeqCst) < 2 {
            Err(NotKept::Failed(
                "the file is open in another program".into(),
            ))
        } else {
            Ok(Kept::Written)
        }
    }));
    keep.keep(spend(0.1), &Settings::default());
    let until = Instant::now() + Duration::from_secs(10);
    while calls.load(Ordering::SeqCst) < 3 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    assert!(keep.finish(Duration::from_secs(5)));
}

#[test]
fn a_writer_thread_that_ended_is_started_again() {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&calls);
    let written = Arc::new(Mutex::new(Vec::new()));
    let into = Arc::clone(&written);
    let mut keep = SpendKeep::with_writer(Arc::new(move |spend, _: &Settings| {
        assert!(
            seen.fetch_add(1, Ordering::SeqCst) > 0,
            "the first write dies"
        );
        into.lock().unwrap().push(spend);
        Ok(Kept::Written)
    }));
    keep.keep(spend(0.1), &Settings::default());
    let until = Instant::now() + Duration::from_secs(10);
    while !keep.thread.as_ref().is_some_and(JoinHandle::is_finished) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    keep.keep(spend(0.2), &Settings::default());
    assert!(keep.finish(Duration::from_secs(5)));
    assert_eq!(written.lock().unwrap().as_slice(), &[spend(0.2)]);
}

#[test]
fn closing_says_when_the_spend_could_not_be_written_in_time() {
    let (mut keep, go, heard) = stuck();
    keep.keep(spend(0.1), &Settings::default());
    heard.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(!keep.finish(Duration::from_millis(100)));
    go.send(()).unwrap();
}

#[test]
fn closing_says_when_every_spend_is_kept() {
    let mut keep = SpendKeep::with_writer(Arc::new(|_, _: &Settings| Ok(Kept::Written)));
    keep.keep(spend(0.1), &Settings::default());
    assert!(keep.finish(Duration::from_secs(5)));
    let mut idle = SpendKeep::with_writer(Arc::new(|_, _: &Settings| Ok(Kept::Written)));
    assert!(idle.finish(Duration::from_millis(10)));
}
