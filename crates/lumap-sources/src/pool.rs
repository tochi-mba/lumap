//! Persistent worker pool and recycled stripe buffers for [`crate::Frame::from_fn_shared`].

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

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
        let mut g = cnt
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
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
        let count = super::MOST_WORKERS.saturating_sub(1).max(1);
        for i in 0..count {
            let w = Arc::clone(&inner);
            let res = std::thread::Builder::new()
                .name(format!("lumap-src-pool-{i}"))
                .spawn(move || loop {
                    let job = {
                        let mut q = w
                            .queue
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        while q.is_empty() {
                            q = w
                                .wake
                                .wait(q)
                                .unwrap_or_else(std::sync::PoisonError::into_inner);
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
        .unwrap_or_else(std::sync::PoisonError::into_inner)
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
        .unwrap_or_else(std::sync::PoisonError::into_inner);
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
    if workers < 2 {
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
        let mut q = pool
            .queue
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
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
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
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
        let mut g = cnt
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while *g > 0 {
            g = cv
                .wait(g)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }

    let mut done_stripes = results
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for (byte_start, byte_len, stripe) in done_stripes.drain(..) {
        rgba[byte_start..byte_start + byte_len].copy_from_slice(&stripe[..byte_len]);
        return_stripe(pool, stripe);
    }
}
