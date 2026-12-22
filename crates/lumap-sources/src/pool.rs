//! Persistent worker pool and recycled stripe buffers for [`crate::Frame::from_fn_shared`].

use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};

thread_local! {
    /// True while a thread is executing a look-level batch job (or content-thread worker job),
    /// telling nested [`fill_shared_into`] calls to draw rows directly on this thread instead of
    /// enqueueing back onto the same pool and waiting.
    static IN_BATCH_JOB: Cell<bool> = const { Cell::new(false) };
}

struct BatchFlagGuard(bool);

impl Drop for BatchFlagGuard {
    fn drop(&mut self) {
        IN_BATCH_JOB.with(|c| c.set(self.0));
    }
}

fn enter_batch_job() -> BatchFlagGuard {
    let prev = IN_BATCH_JOB.with(|c| c.replace(true));
    BatchFlagGuard(prev)
}

type Job = Box<dyn FnOnce() + Send>;
type StripeResult = (usize, usize, Vec<u8>);

struct SharedInner {
    queue: Mutex<VecDeque<Job>>,
    wake: Condvar,
    free_stripes: Mutex<Vec<Vec<u8>>>,
    worker_count: AtomicUsize,
}

struct DoneGuard(Arc<(Mutex<usize>, Condvar)>);

impl Drop for DoneGuard {
    fn drop(&mut self) {
        let (cnt, cv) = &*self.0;
        let mut g = cnt.lock().unwrap_or_else(PoisonError::into_inner);
        *g = g.saturating_sub(1);
        if *g == 0 {
            cv.notify_one();
        }
    }
}

fn worker_pool() -> &'static Arc<SharedInner> {
    static INSTANCE: OnceLock<Arc<SharedInner>> = OnceLock::new();
    INSTANCE.get_or_init(|| {
        let inner = Arc::new(SharedInner {
            queue: Mutex::new(VecDeque::new()),
            wake: Condvar::new(),
            free_stripes: Mutex::new(Vec::new()),
            worker_count: AtomicUsize::new(0),
        });
        let mut spawned = 0usize;
        let cores = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
        let count = super::MOST_WORKERS
            .saturating_sub(1)
            .max(cores.saturating_sub(1))
            .clamp(3, 7);
        for i in 0..count {
            let w = Arc::clone(&inner);
            let res = std::thread::Builder::new()
                .name(format!("lumap-src-pool-{i}"))
                .spawn(move || loop {
                    let job = {
                        let mut q = w.queue.lock().unwrap_or_else(PoisonError::into_inner);
                        while q.is_empty() {
                            q = w.wake.wait(q).unwrap_or_else(PoisonError::into_inner);
                        }
                        q.pop_front()
                    };
                    if let Some(job) = job {
                        job();
                    }
                });
            if res.is_ok() {
                spawned += 1;
            }
        }
        inner.worker_count.store(spawned, Ordering::Release);
        inner
    })
}

fn take_stripe(pool: &SharedInner, len: usize) -> Vec<u8> {
    let reused = pool
        .free_stripes
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .pop();
    let mut v = reused.unwrap_or_else(|| Vec::with_capacity(len));
    v.resize(len, 0);
    v
}

fn return_stripe(pool: &SharedInner, mut v: Vec<u8>) {
    if v.capacity() > 4 * 1024 * 1024 {
        return;
    }
    v.clear();
    let mut free = pool
        .free_stripes
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if free.len() < 12 {
        free.push(v);
    }
}

/// Fills `rgba` (resized to `w * h * 4`) using persistent workers + recycled row stripes.
pub(crate) fn fill_shared_into<F>(rgba: &mut Vec<u8>, w: u32, h: u32, workers: usize, f: F)
where
    F: Fn(u32, u32) -> [u8; 4] + Send + Sync + 'static,
{
    if w == 0 || h == 0 {
        rgba.clear();
        return;
    }
    let total = (w as usize) * (h as usize) * 4;
    rgba.resize(total, 0);
    if workers < 2 || IN_BATCH_JOB.with(Cell::get) {
        super::fill_rows(rgba, w, 0, &f);
        return;
    }
    let pool = worker_pool();
    if pool.worker_count.load(Ordering::Acquire) == 0 {
        super::fill_rows(rgba, w, 0, &f);
        return;
    }
    let rows = (h as usize).div_ceil(workers);
    let band_bytes = rows * (w as usize) * 4;
    let total_bands = total.div_ceil(band_bytes);
    if total_bands < 2 {
        super::fill_rows(rgba, w, 0, &f);
        return;
    }
    let f = Arc::new(f);
    let remaining = total_bands - 1;
    let done = Arc::new((Mutex::new(remaining), Condvar::new()));
    let results: Arc<Mutex<Vec<StripeResult>>> =
        Arc::new(Mutex::new(Vec::with_capacity(remaining)));

    {
        let mut q = pool.queue.lock().unwrap_or_else(PoisonError::into_inner);
        for i in 1..total_bands {
            let start_row = i * rows;
            let byte_start = start_row * (w as usize) * 4;
            let byte_len = (total - byte_start).min(band_bytes);
            let mut buf = take_stripe(pool, byte_len);
            let f_w = Arc::clone(&f);
            let done_guard = DoneGuard(Arc::clone(&done));
            let res_w = Arc::clone(&results);
            q.push_back(Box::new(move || {
                let _guard = done_guard;
                super::fill_rows(&mut buf, w, start_row as u32, &*f_w);
                res_w
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push((byte_start, byte_len, buf));
            }));
        }
        pool.wake.notify_all();
    }

    // Caller thread renders band 0 directly into `rgba`.
    let band0_len = total.min(band_bytes);
    super::fill_rows(&mut rgba[..band0_len], w, 0, &*f);

    {
        let (cnt, cv) = &*done;
        let mut g = cnt.lock().unwrap_or_else(PoisonError::into_inner);
        while *g > 0 {
            g = cv.wait(g).unwrap_or_else(PoisonError::into_inner);
        }
    }

    let mut done_stripes = results.lock().unwrap_or_else(PoisonError::into_inner);
    for (byte_start, byte_len, stripe) in done_stripes.drain(..) {
        rgba[byte_start..byte_start + byte_len].copy_from_slice(&stripe[..byte_len]);
        return_stripe(pool, stripe);
    }
}

/// Runs `f` over all `items` using the persistent worker pool plus the calling thread, waiting
/// once at the end for all items to complete.
///
/// When `items.len() == 1`, runs directly on the calling thread without setting [`IN_BATCH_JOB`]
/// so a single heavy look keeps row-level parallelism in [`fill_shared_into`].
pub(crate) fn run_batch<T, R, F>(items: Vec<T>, f: F) -> Vec<R>
where
    T: Send + 'static,
    R: Send + 'static,
    F: Fn(T) -> R + Send + Sync + 'static,
{
    let len = items.len();
    if len == 0 {
        return Vec::new();
    }
    if len == 1 {
        return items.into_iter().map(f).collect();
    }
    let pool = worker_pool();
    let workers = pool.worker_count.load(Ordering::Acquire);
    if workers == 0 {
        return items.into_iter().map(f).collect();
    }
    let shared_items = Arc::new(Mutex::new(VecDeque::from(items)));
    let results = Arc::new(Mutex::new(Vec::with_capacity(len)));
    let f = Arc::new(f);
    let helpers = workers.min(len - 1);
    let done = Arc::new((Mutex::new(helpers), Condvar::new()));

    {
        let mut q = pool.queue.lock().unwrap_or_else(PoisonError::into_inner);
        for _ in 0..helpers {
            let items_w = Arc::clone(&shared_items);
            let res_w = Arc::clone(&results);
            let f_w = Arc::clone(&f);
            let guard = DoneGuard(Arc::clone(&done));
            q.push_back(Box::new(move || {
                let _done = guard;
                let _flag = enter_batch_job();
                loop {
                    let next = items_w
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .pop_front();
                    let Some(item) = next else { break };
                    let out = f_w(item);
                    res_w
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(out);
                }
            }));
        }
        pool.wake.notify_all();
    }

    {
        let _flag = enter_batch_job();
        loop {
            let next = shared_items
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .pop_front();
            let Some(item) = next else { break };
            let out = f(item);
            results
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(out);
        }
    }

    {
        let (cnt, cv) = &*done;
        let mut g = cnt.lock().unwrap_or_else(PoisonError::into_inner);
        while *g > 0 {
            g = cv.wait(g).unwrap_or_else(PoisonError::into_inner);
        }
    }

    let mut out = results.lock().unwrap_or_else(PoisonError::into_inner);
    std::mem::take(&mut *out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::Frame;

    #[test]
    fn batch_draws_26_nested_shared_frames_with_one_wait_and_exact_bytes() {
        assert!(run_batch::<u32, u32, _>(Vec::new(), |x| x).is_empty());
        let single = run_batch(vec![7u32], |n| {
            assert!(!IN_BATCH_JOB.with(Cell::get));
            n * 2
        });
        assert_eq!(single, vec![14]);

        let items: Vec<u32> = (0..26).collect();
        let mut out = run_batch(items, |i| {
            assert!(IN_BATCH_JOB.with(Cell::get));
            let frame = Frame::from_fn_shared(256, 256, move |x, y| {
                [((x + i) & 0xff) as u8, (y & 0xff) as u8, i as u8, 255]
            });
            (i, frame)
        });
        out.sort_by_key(|(i, _)| *i);
        assert_eq!(out.len(), 26);
        for (i, frame) in out {
            let expected = Frame::from_fn(256, 256, |x, y| {
                [((x + i) & 0xff) as u8, (y & 0xff) as u8, i as u8, 255]
            });
            assert_eq!(frame, expected, "frame {i} mismatch");
        }
    }

    #[test]
    fn twenty_six_generators_with_one_wait_give_the_same_bytes() {
        use lumap_core::project::{GeneratorKind, Project, Source, SourceKind};
        use std::path::Path;

        let kinds = [
            GeneratorKind::Plasma,
            GeneratorKind::Noise,
            GeneratorKind::ColorCycle,
            GeneratorKind::Radar,
            GeneratorKind::GridPulse,
            GeneratorKind::EdgeChase,
            GeneratorKind::Bricks,
            GeneratorKind::Water,
            GeneratorKind::Fire,
            GeneratorKind::Aurora,
            GeneratorKind::Stars,
            GeneratorKind::Kaleidoscope,
            GeneratorKind::SolarNebula,
        ];
        let mut p = Project::default();
        for i in 0..26 {
            let kind = kinds[i % kinds.len()];
            p.sources.push(Source {
                id: format!("g{i:02}"),
                kind: SourceKind::Generator {
                    pattern: kind,
                    speed: 1.0 + (i as f32) * 0.05,
                    color: [1.0, 0.8, 0.6, 1.0],
                    audio_reactive: false,
                    beats_per_cycle: None,
                    dial: None,
                    restart_token: 0,
                    own: lumap_core::project::LookTuning::default(),
                },
            });
        }

        let (mut set, errors) = crate::SourceSet::open(&p, Path::new("."));
        assert!(errors.is_empty(), "{errors:?}");
        set.poll_at(1.25);

        for s in &p.sources {
            let mut single = crate::open_source(s, Path::new(".")).unwrap();
            let expected = single.frame(1.25).unwrap();
            let got = set.frame(&s.id).unwrap();
            assert_eq!(got.width, expected.width, "width mismatch for {}", s.id);
            assert_eq!(got.height, expected.height, "height mismatch for {}", s.id);
            assert_eq!(got.rgba, expected.rgba, "pixel mismatch for {}", s.id);
        }
    }

    #[test]
    #[allow(clippy::expect_used)]
    fn content_thread_slow_300ms_source_leaves_fast_source_on_time_and_poll_under_1ms() {
        use crate::{FrameSource, SourceSet};
        use lumap_core::project::Project;
        use std::path::Path;
        use std::sync::atomic::AtomicU32;
        use std::time::{Duration, Instant};

        struct SlowSleepSource(Arc<AtomicU32>, std::sync::mpsc::Receiver<()>);
        impl FrameSource for SlowSleepSource {
            fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
                std::thread::sleep(Duration::from_millis(300));
                // A preempted test thread may resume after the sleep. Keep this frame
                // in flight until the test has checked the fast source.
                let _ = self.1.recv_timeout(Duration::from_secs(5));
                let n = self.0.fetch_add(1, Ordering::Relaxed) + 1;
                Some(Arc::new(Frame::solid(
                    4,
                    4,
                    [(n & 0xff) as u8, t as u8, 0, 255],
                )))
            }
            fn is_live(&self) -> bool {
                true
            }
        }

        struct FastCounterSource(Arc<AtomicU32>);
        impl FrameSource for FastCounterSource {
            fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
                let n = self.0.fetch_add(1, Ordering::Relaxed) + 1;
                Some(Arc::new(Frame::solid(
                    4,
                    4,
                    [(n & 0xff) as u8, 10, 20, 255],
                )))
            }
            fn is_live(&self) -> bool {
                true
            }
        }

        let (mut set, _) = SourceSet::open(&Project::default(), Path::new("."));
        let (release, wait) = std::sync::mpsc::channel();
        let slow_calls = Arc::new(AtomicU32::new(0));
        let fast_calls = Arc::new(AtomicU32::new(0));
        set.insert(
            "fast".into(),
            Box::new(FastCounterSource(Arc::clone(&fast_calls))),
        );
        set.enable_content_thread();
        // Ensure lumap-content and its worker threads are running before timing under loaded CI.
        set.set_time(0.0);
        set.poll_now();
        fast_calls.store(0, Ordering::Relaxed);

        set.insert(
            "slow".into(),
            Box::new(SlowSleepSource(Arc::clone(&slow_calls), wait)),
        );

        for i in 1..=7u32 {
            set.set_time(f64::from(i) * 0.016);
            let t0 = Instant::now();
            set.poll();
            let dt = t0.elapsed();
            assert!(
                dt < Duration::from_millis(1),
                "poll took too long on frame {i}: {dt:?}"
            );
            std::thread::sleep(Duration::from_millis(16));
        }
        set.poll();
        assert!(
            fast_calls.load(Ordering::Relaxed) >= 4,
            "fast source must keep drawing while slow sleeps: {}",
            fast_calls.load(Ordering::Relaxed)
        );
        let fast_frame = set.frame("fast").expect("fast frame should arrive on time");
        assert!(fast_frame.pixel(0, 0)[0] >= 3);
        assert!(
            set.frame("slow").is_none(),
            "slow source must not publish a frame before release"
        );

        release.send(()).expect("slow source still connected");
        let deadline = Instant::now() + Duration::from_secs(3);
        while set.frame("slow").is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            set.poll();
        }
        assert!(set.frame("slow").is_some(), "slow frame arrives once ready");
        assert_eq!(slow_calls.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn a_new_room_light_reaches_the_wall_from_the_content_thread_and_nothing_goes_dark() {
        use crate::room_light::LightAdaptation;
        use crate::{FrameSource, SourceSet};
        use lumap_core::project::Project;
        use std::path::Path;
        use std::time::{Duration, Instant};

        /// Draws white once the room's light was told, and grey before.
        struct Lamp(bool);
        impl FrameSource for Lamp {
            fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
                let v = if self.0 { 255 } else { 90 };
                Some(Arc::new(Frame::solid(4, 4, [v, v, v, 255])))
            }
            fn is_live(&self) -> bool {
                true
            }
            fn set_room_light(&mut self, adapt: Option<LightAdaptation>) {
                self.0 = adapt.is_some();
            }
        }

        /// Polls until the lamp shows `v`, with a picture on the wall all the time.
        fn shows(set: &mut SourceSet, v: u8) -> bool {
            let end = Instant::now() + Duration::from_secs(5);
            while Instant::now() < end {
                set.poll();
                if set.frame("lamp").unwrap().pixel(0, 0)[0] == v {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            false
        }

        let (mut set, _) = SourceSet::open(&Project::default(), Path::new("."));
        set.insert("lamp".into(), Box::new(Lamp(false)));
        set.poll_now();
        set.enable_content_thread();
        assert!(shows(&mut set, 90));
        // The show itself does not change: only the light in the room does, and back.
        set.set_room_light(Some(LightAdaptation::for_luma(0.9)));
        assert!(shows(&mut set, 255), "drawn in the new light");
        set.set_room_light(None);
        assert!(shows(&mut set, 90), "and in the old one again");
    }

    #[test]
    fn content_thread_latest_frame_wins_and_cleanup_on_drop_is_immediate() {
        use crate::{FrameSource, SourceSet};
        use lumap_core::project::Project;
        use std::path::Path;
        use std::sync::atomic::{AtomicBool, AtomicU32};
        use std::time::{Duration, Instant};

        struct FastCounterSource(Arc<AtomicU32>);
        impl FrameSource for FastCounterSource {
            fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
                let n = self.0.fetch_add(1, Ordering::Relaxed) + 1;
                Some(Arc::new(Frame::solid(
                    4,
                    4,
                    [(n & 0xff) as u8, 10, 20, 255],
                )))
            }
            fn is_live(&self) -> bool {
                true
            }
        }

        struct DropFlag(Arc<AtomicBool>);
        impl FrameSource for DropFlag {
            fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
                Some(Arc::new(Frame::solid(2, 2, [1, 2, 3, 255])))
            }
        }
        impl Drop for DropFlag {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Release);
            }
        }

        let (mut set, _) = SourceSet::open(&Project::default(), Path::new("."));
        let dropped = Arc::new(AtomicBool::new(false));
        let fast_calls = Arc::new(AtomicU32::new(0));
        set.insert(
            "fast".into(),
            Box::new(FastCounterSource(Arc::clone(&fast_calls))),
        );
        set.insert("drop_me".into(), Box::new(DropFlag(Arc::clone(&dropped))));
        set.enable_content_thread();

        set.set_time(1.0);
        set.poll();
        set.set_time(2.0);
        set.poll_now();
        let f1 = set.frame("fast").unwrap().pixel(0, 0)[0];
        assert!(f1 >= 1);
        assert_eq!(set.frame("drop_me").unwrap().pixel(0, 0), [1, 2, 3, 255]);

        let t0 = Instant::now();
        drop(set);
        assert!(t0.elapsed() < Duration::from_secs(1));
        assert!(
            dropped.load(Ordering::Acquire),
            "sources dropped on ContentThread drop"
        );
    }
}
