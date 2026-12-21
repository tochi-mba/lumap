//! Content opened on a thread of its own: a photo ([`crate::still::StillSource`]) or a GIF or
//! folder of pictures ([`crate::sequence_late::LateSequence`]). Until it is ready the surface
//! keeps what it showed; a file that will not open shows the magenta "missing" picture and
//! says why.

use crate::{missing_frame, Frame, SourceError};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::Arc;

/// Run on the opening thread just before a picture is decoded: a test holds the decode here
/// until it lets it go, the way a stand-in `ffprobe` holds a film's probe (see
/// [`crate::SourceSet::hold_pictures`]).
#[derive(Clone)]
pub struct Hold(Arc<dyn Fn(&Path) + Send + Sync>);

impl Hold {
    /// A hold that runs `wait` with the picture's path.
    #[must_use]
    pub fn new(wait: impl Fn(&Path) + Send + Sync + 'static) -> Self {
        Self(Arc::new(wait))
    }

    fn wait(&self, path: &Path) {
        (self.0)(path);
    }
}

impl std::fmt::Debug for Hold {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Hold")
    }
}

/// Where content opening on a thread is.
enum State<T> {
    /// Opening on its thread.
    Waiting(Receiver<Result<T, SourceError>>),
    /// Ready.
    Ready(T),
    /// It would not open: the missing picture, and why.
    Failed(Arc<Frame>, String),
}

/// Content of type `T` opening on a thread of its own.
pub(crate) struct Late<T> {
    path: PathBuf,
    /// What it is, for the log ("photo", "picture sequence").
    what: &'static str,
    state: State<T>,
}

impl<T: Send + 'static> Late<T> {
    /// Runs `open` with `path` on a thread named `thread`, after `hold` when there is one, and
    /// returns at once.
    pub(crate) fn spawn(
        what: &'static str,
        thread: &str,
        path: &Path,
        hold: Option<Hold>,
        open: impl FnOnce(&Path) -> Result<T, SourceError> + Send + 'static,
    ) -> Self {
        let (tx, rx) = sync_channel(1);
        let file = path.to_path_buf();
        let started = std::thread::Builder::new()
            .name(thread.into())
            .spawn(move || {
                if let Some(hold) = hold {
                    hold.wait(&file);
                }
                let _ = tx.send(open(&file));
            });
        let mut late = Self::from_channel(what, path, rx);
        if let Err(e) = started {
            late.fail(&SourceError::Image(path.to_path_buf(), e.to_string()));
        }
        late
    }

    /// Content whose opened value (or error) arrives on `rx`.
    pub(crate) fn from_channel(
        what: &'static str,
        path: &Path,
        rx: Receiver<Result<T, SourceError>>,
    ) -> Self {
        Self {
            path: path.to_path_buf(),
            what,
            state: State::Waiting(rx),
        }
    }

    fn fail(&mut self, e: &SourceError) {
        log::warn!("{} {}: {e}", self.what, self.path.display());
        self.state = State::Failed(Arc::new(missing_frame()), e.to_string());
    }

    /// Takes the opened value when it has arrived, without waiting. True on the call it arrives.
    pub(crate) fn settle(&mut self) -> bool {
        let State::Waiting(rx) = &self.state else {
            return false;
        };
        match rx.try_recv() {
            Ok(Ok(value)) => {
                self.state = State::Ready(value);
                return true;
            }
            Ok(Err(e)) => self.fail(&e),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.fail(&SourceError::Image(
                self.path.clone(),
                "the decoder stopped".into(),
            )),
        }
        false
    }

    /// True while it is still opening.
    pub(crate) fn is_waiting(&self) -> bool {
        matches!(self.state, State::Waiting(_))
    }

    /// The opened value, once it is ready.
    pub(crate) fn ready(&self) -> Option<&T> {
        match &self.state {
            State::Ready(value) => Some(value),
            _ => None,
        }
    }

    /// The opened value to change, once it is ready.
    pub(crate) fn ready_mut(&mut self) -> Option<&mut T> {
        match &mut self.state {
            State::Ready(value) => Some(value),
            _ => None,
        }
    }

    /// The missing picture, once it has failed.
    pub(crate) fn missing(&self) -> Option<&Arc<Frame>> {
        match &self.state {
            State::Failed(frame, _) => Some(frame),
            _ => None,
        }
    }

    /// Why it would not open, once it has failed.
    pub(crate) fn why(&self) -> Option<&str> {
        match &self.state {
            State::Failed(_, why) => Some(why.as_str()),
            _ => None,
        }
    }
}
