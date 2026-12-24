use super::{lock_unpoison, wait_unpoison, Arc, Frame, HashMap, Shared, SourceCore, WorkerState};

pub(super) enum ControlFlow {
    Continue,
    Dirty,
    Shutdown,
}

pub(super) fn run_worker(
    shared: &Arc<Shared>,
    core: SourceCore,
    cache: HashMap<String, Arc<Frame>>,
) {
    let mut state = WorkerState::new(core, cache);
    let doing = lumap_core::flight::thread("content", "starting");
    loop {
        doing.now("waiting for work");
        let (done, cmds, tick) = {
            let mut inbox = lock_unpoison(&shared.inbox);
            while inbox.done_q.is_empty() && inbox.cmds.is_empty() && inbox.pending_tick.is_none() {
                inbox = wait_unpoison(&shared.wake, inbox);
            }
            (
                std::mem::take(&mut inbox.done_q),
                std::mem::take(&mut inbox.cmds),
                inbox.pending_tick.take(),
            )
        };
        doing.now("drawing sources");
        let mut dirty = state.drain_done(done, shared);
        for cmd in cmds {
            match state.apply_cmd(cmd, shared) {
                ControlFlow::Continue => {}
                ControlFlow::Dirty => dirty = true,
                ControlFlow::Shutdown => return,
            }
        }
        if let Some(req) = tick {
            state.dispatch_tick(&req, shared);
        } else if dirty {
            state.publish(shared);
        }
    }
}
