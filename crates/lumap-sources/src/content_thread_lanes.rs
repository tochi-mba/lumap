//! Who draws what on `lumap-content`: looks have workers of their own, and films, cameras and
//! shared screens have others.
//!
//! A look is worked out picture by picture and may take a tenth of a second. A film or a camera
//! only hands over a picture that is ready, but that picture is old a moment later. In one
//! queue a few heavy looks would hold every film and camera up; here they hold up only looks.

use super::{lock_unpoison, wait_unpoison};
use lumap_core::project::SourceKind;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};

/// How many workers the films and cameras have. They mostly copy, so few are enough; two, so
/// one that is held up does not hold the others.
const FEED_WORKERS: usize = 2;

pub(super) type Job = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct Queue {
    jobs: VecDeque<Job>,
    shutdown: bool,
}

/// One queue, first come first served, and the workers that wait at it.
#[derive(Default)]
pub(super) struct Lane {
    queue: Mutex<Queue>,
    wake: Condvar,
}

impl Lane {
    fn start(workers: usize, name: &str) -> Arc<Self> {
        let lane = Arc::new(Self::default());
        for i in 0..workers {
            let lane = Arc::clone(&lane);
            let _ = std::thread::Builder::new()
                .name(format!("{name}-{i}"))
                .spawn(move || lane.work());
        }
        lane
    }

    fn work(&self) {
        loop {
            let job = {
                let mut q = lock_unpoison(&self.queue);
                while q.jobs.is_empty() && !q.shutdown {
                    q = wait_unpoison(&self.wake, q);
                }
                if q.shutdown {
                    return;
                }
                q.jobs.pop_front()
            };
            if let Some(job) = job {
                job();
            }
        }
    }

    /// Queues `job` for the next worker that is free. Once the lane is shut it is dropped: no
    /// worker would come for it, and it holds its content (a film's decoder, a camera) open.
    pub(super) fn give(&self, job: Job) {
        let mut q = lock_unpoison(&self.queue);
        if q.shutdown {
            return;
        }
        q.jobs.push_back(job);
        self.wake.notify_one();
    }

    fn shut(&self) {
        let mut q = lock_unpoison(&self.queue);
        q.shutdown = true;
        q.jobs.clear();
        self.wake.notify_all();
    }
}

/// The workers that draw, in their two lanes.
pub(super) struct Lanes {
    looks: Arc<Lane>,
    feeds: Arc<Lane>,
}

impl Lanes {
    pub(super) fn start() -> Self {
        let cores = std::thread::available_parallelism().map_or(2, std::num::NonZeroUsize::get);
        Self {
            looks: Lane::start(cores.clamp(2, 4), "lumap-content-w"),
            feeds: Lane::start(FEED_WORKERS, "lumap-content-feed"),
        }
    }

    /// The lane that draws content of this `kind`.
    pub(super) fn of(&self, kind: Option<&SourceKind>) -> &Lane {
        if kind.is_some_and(is_feed) {
            &self.feeds
        } else {
            &self.looks
        }
    }

    /// Ends the workers once each has finished what it is drawing; what still waits is dropped.
    pub(super) fn shut(&self) {
        self.looks.shut();
        self.feeds.shut();
    }
}

/// True for content whose pictures are made elsewhere (a decoder, a device, another program)
/// and only collected here.
fn is_feed(kind: &SourceKind) -> bool {
    matches!(
        kind,
        SourceKind::Video { .. }
            | SourceKind::Camera { .. }
            | SourceKind::Spout { .. }
            | SourceKind::Screen(_)
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::{Frame, FrameSource, SourceSet};
    use lumap_core::project::{Playback, Project, Source};
    use std::path::Path;
    use std::sync::RwLock;
    use std::time::{Duration, Instant};

    /// A look that takes until the gate is opened to draw.
    struct Stuck(Arc<RwLock<()>>);
    impl FrameSource for Stuck {
        fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
            drop(self.0.read());
            Some(Arc::new(Frame::solid(2, 2, [1, 1, 1, 255])))
        }
        fn is_live(&self) -> bool {
            true
        }
    }

    /// Stands in for a playing film.
    struct Film;
    impl FrameSource for Film {
        fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
            Some(Arc::new(Frame::solid(2, 2, [9, 9, 9, 255])))
        }
        fn is_live(&self) -> bool {
            true
        }
    }

    #[test]
    fn a_film_keeps_playing_while_slow_looks_hold_every_look_worker() {
        let mut project = Project::default();
        project.sources.push(Source {
            id: "film".into(),
            kind: SourceKind::Video {
                path: "not-here.mp4".into(),
                playback: Playback::default(),
            },
        });
        // The file is not there: a stand-in takes its place, still content of a film's kind.
        let (mut set, _) = SourceSet::open(&project, Path::new("."));
        let gate = Arc::new(RwLock::new(()));
        let shut = gate.write().unwrap();
        for i in 0..8 {
            set.insert(format!("look{i}"), Box::new(Stuck(Arc::clone(&gate))));
        }
        set.enable_content_thread();
        // One picture with only looks to draw, so that they have every look worker first.
        set.set_time(0.0);
        set.poll_shown(|id| id != "film");
        std::thread::sleep(Duration::from_millis(50));
        set.insert("film".into(), Box::new(Film));

        let deadline = Instant::now() + Duration::from_secs(10);
        let mut t = 0.0;
        while set.frame("film").is_none() && Instant::now() < deadline {
            t += 0.016;
            set.set_time(t);
            set.poll();
            std::thread::sleep(Duration::from_millis(16));
        }
        let film = set.frame("film").map(|f| f.pixel(0, 0));
        let look = set.frame("look0").is_some();
        drop(shut);
        assert_eq!(film, Some([9, 9, 9, 255]), "the film waited for the looks");
        assert!(!look, "the looks were still being drawn all the while");
    }
}
