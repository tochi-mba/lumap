//! Whether a camera's bigger picture suits the film, measured rather than believed.
//!
//! A camera that offers 1920 by 1080 may send it at half the pace, over a cable or a hub that
//! cannot carry it, or cut from another part of its chip, which a scan made before would not fit.
//! So the usual picture is looked at first, then the bigger one: it is kept when it comes about
//! as often and, brought down to the usual size, shows the same room in the same place.
//!
//! [`stays_big`] says when a camera whose bigger picture is known to suit is opened at it.

use lumap_sources::live_input::camera::CameraStream;
use lumap_sources::Frame;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long each picture is looked at: long enough to count, and for what moves on the wall to
/// even out.
const LOOK: Duration = Duration::from_secs(4);
/// How often a picture of it is taken in.
const EVERY: Duration = Duration::from_millis(200);
/// How long a camera that was just opened is left to set its light.
const SETTLE: Duration = Duration::from_secs(2);
/// How long the camera may take to come back at the other size.
const OPENS: Duration = Duration::from_secs(20);
/// Pictures a second that are always enough for a film...
const PLENTY: f64 = 20.0;
/// ...and the share of the usual pace that is enough for a slower camera.
const NEARLY: f64 = 0.8;
/// How alike the two pictures are, 0 to 1, when they show the same place.
const ALIKE: f64 = 0.92;
/// The size the pictures are compared at.
const SMALL: (u32, u32) = (96, 54);

/// What came of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// It suits: films are made from it.
    Good,
    /// It comes too seldom.
    Slow,
    /// It is of another part of the room, or too much changed to tell.
    Unlike,
    /// The camera did not come back with it, or sent nothing.
    Nothing,
}

/// What to do now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// Go on calling.
    Busy,
    /// Open the camera at its bigger picture.
    OpenBig,
    /// It is over.
    Done(Fit),
}

/// One picture size looked at.
struct Look {
    since: Instant,
    first: u64,
    next: Instant,
    sum: Vec<f64>,
}

impl Look {
    fn new(stream: &dyn CameraStream, now: Instant) -> Self {
        Self {
            since: now,
            first: stream.frames_seen(),
            next: now,
            sum: vec![0.0; (SMALL.0 * SMALL.1) as usize],
        }
    }

    /// The pictures a second and what they showed on the whole, once it was looked at for long
    /// enough.
    fn tick(&mut self, stream: &dyn CameraStream, now: Instant) -> Option<(f64, Vec<f64>)> {
        if now >= self.next {
            self.next = now + EVERY;
            if let Some(picture) = stream.latest() {
                for (sum, v) in self.sum.iter_mut().zip(small(&picture)) {
                    *sum += v;
                }
            }
        }
        let long = now.saturating_duration_since(self.since);
        (long >= LOOK).then(|| {
            let sent = stream.frames_seen().saturating_sub(self.first);
            (
                sent as f64 / long.as_secs_f64(),
                std::mem::take(&mut self.sum),
            )
        })
    }
}

/// `picture` in grey at [`SMALL`], each place the mean of a few of its pixels.
fn small(picture: &Frame) -> Vec<f64> {
    let (w, h) = SMALL;
    let mut out = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            // Four places in each: the same shares of a picture of any size.
            let mut sum = 0.0;
            for (dx, dy) in [(1, 1), (3, 1), (1, 3), (3, 3)] {
                let at = |v: u32, d: u32, n: u32, size: u32| {
                    (u64::from(size) * u64::from(v * 4 + d) / u64::from(n * 4)) as u32
                };
                let (px, py) = (at(x, dx, w, picture.width), at(y, dy, h, picture.height));
                let [r, g, b, _] = picture.pixel(i64::from(px), i64::from(py));
                sum += f64::from(r) + f64::from(g) + f64::from(b);
            }
            out.push(sum / 12.0);
        }
    }
    out
}

/// How alike two pictures are however bright each is: their correlation, 1 for the same.
fn alike(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len()).max(1) as f64;
    let mean = |v: &[f64]| v.iter().sum::<f64>() / n;
    let (ma, mb) = (mean(a), mean(b));
    let (mut both, mut va, mut vb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        both += (x - ma) * (y - mb);
        va += (x - ma) * (x - ma);
        vb += (y - mb) * (y - mb);
    }
    // Two pictures with nothing in them are the same nothing.
    let plain = |v: f64| v < 1e-6 * n;
    match (plain(va), plain(vb)) {
        (true, true) => 1.0,
        (false, false) => both / (va * vb).sqrt(),
        _ => 0.0,
    }
}

enum Step {
    Usual(Option<Look>),
    Opening,
    Big(Look),
}

/// Tries a camera's bigger picture: call [`SizeTry::tick`] every frame.
pub struct SizeTry {
    step: Step,
    since: Instant,
    /// When the bigger picture first came.
    came: Option<Instant>,
    /// The usual picture: how often it came, and what it showed.
    usual: (f64, Vec<f64>),
}

impl SizeTry {
    /// Begins with the usual picture, which the camera sends now.
    #[must_use]
    pub fn new(now: Instant) -> Self {
        Self {
            step: Step::Usual(None),
            since: now,
            came: None,
            usual: (0.0, Vec::new()),
        }
    }

    /// Goes on with what the camera sends now.
    pub fn tick(&mut self, stream: Option<&Arc<dyn CameraStream>>, now: Instant) -> Next {
        let stream = stream.filter(|s| s.error().is_none());
        if stream.is_none() || matches!(self.step, Step::Opening) {
            if now.saturating_duration_since(self.since) >= OPENS {
                return Next::Done(Fit::Nothing);
            }
        } else {
            self.since = now;
        }
        let Some(stream) = stream.map(|s| &**s) else {
            return Next::Busy;
        };
        match &mut self.step {
            Step::Usual(look) => {
                let look = look.get_or_insert_with(|| Look::new(stream, now));
                if let Some(seen) = look.tick(stream, now) {
                    self.usual = seen;
                    self.step = Step::Opening;
                    self.since = now;
                    return Next::OpenBig;
                }
            }
            Step::Opening => {
                if stream.latest().is_some() {
                    let came = *self.came.get_or_insert(now);
                    if now.saturating_duration_since(came) >= SETTLE {
                        // It came back as it was: the camera does not send the bigger one.
                        if stream.full_size() == stream.size() {
                            return Next::Done(Fit::Slow);
                        }
                        self.step = Step::Big(Look::new(stream, now));
                    }
                }
            }
            Step::Big(look) => {
                if let Some((pace, showed)) = look.tick(stream, now) {
                    let (usual, before) = &self.usual;
                    log::info!("film picture: {pace:.1} a second, the usual one {usual:.1}");
                    return Next::Done(if pace < PLENTY.min(usual * NEARLY) || pace < 1.0 {
                        Fit::Slow
                    } else if alike(before, &showed) < ALIKE {
                        Fit::Unlike
                    } else {
                        Fit::Good
                    });
                }
            }
        }
        Next::Busy
    }
}

/// What goes on while a camera's picture size is decided.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct Around {
    /// A film is made or about to be.
    pub wanted: bool,
    /// Its pictures are being written.
    pub rolling: bool,
    /// A scan runs.
    pub scanning: bool,
    /// The show is live.
    pub live: bool,
    /// Something else uses the camera.
    pub shared: bool,
}

/// Whether a camera is to be open at its bigger picture, which `suits` it or not, when it is
/// `big` now. Changing that starts it again, so it is done when nobody misses its picture: never
/// under a scan or a film that rolls, and in a live show only while nothing else watches the
/// room. A show that ends brings it back.
#[must_use]
pub const fn stays_big(suits: bool, big: bool, around: Around) -> bool {
    if around.scanning {
        big
    } else if big {
        around.wanted || around.live
    } else {
        suits && around.wanted && !around.rolling && !(around.live && around.shared)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_sources::live_input::camera::{
        set_film_size, shared, CameraInfo, CaptureSettings, FakeCamera, FILM_SIZE,
    };

    /// A room with a lamp and a door in it, `zoom` times as large.
    fn room(size: (u32, u32), zoom: f64) -> Frame {
        Frame::from_fn(size.0, size.1, |x, y| {
            let at = |v: u32, n: u32| (f64::from(v) / f64::from(n) - 0.5) / zoom + 0.5;
            let (x, y) = (at(x, size.0), at(y, size.1));
            let v = if (0.2..0.35).contains(&x) && y > 0.4 {
                180
            } else if (0.6..0.7).contains(&x) && (0.2..0.3).contains(&y) {
                250
            } else {
                (30.0 + 40.0 * x) as u8
            };
            [v, v, v, 255]
        })
    }

    /// Tries the camera called `name`, whose bigger picture is `big` and comes with every
    /// `every`th step of a twentieth of a second.
    fn tried(name: &str, big: Frame, every: u32) -> Fit {
        let usual = room((1280, 720), 1.0);
        let camera = FakeCamera::stepped(
            vec![CameraInfo::new(name, name)],
            Arc::new(move |_| usual.clone()),
        )
        .with_film(Vec::new(), Arc::new(move |_| big.clone()));
        let settings = CaptureSettings::default();
        let mut stream = shared(&camera, name, &settings).unwrap();
        let mut now = Instant::now();
        let mut size = SizeTry::new(now);
        let mut opened = false;
        for step in 0..1000u32 {
            now += Duration::from_millis(50);
            if !opened || step.is_multiple_of(every) {
                camera.advance();
            }
            match size.tick(Some(&stream), now) {
                Next::Busy => {}
                Next::OpenBig => {
                    opened = true;
                    stream.stop("opened again");
                    set_film_size(name, Some(FILM_SIZE));
                    stream = shared(&camera, name, &settings).unwrap();
                }
                Next::Done(fit) => {
                    set_film_size(name, None);
                    return fit;
                }
            }
        }
        panic!("it never ended");
    }

    #[test]
    fn a_bigger_picture_is_kept_when_it_is_as_quick_and_of_the_same_place() {
        assert_eq!(
            tried("quick (film try)", room(FILM_SIZE, 1.0), 1),
            Fit::Good
        );
        // Four times as seldom.
        assert_eq!(tried("slow (film try)", room(FILM_SIZE, 1.0), 4), Fit::Slow);
        // Cut from the middle of its chip: a scan would not fit it.
        assert_eq!(
            tried("other (film try)", room(FILM_SIZE, 1.5), 1),
            Fit::Unlike
        );
        // It says 1080p and sends the usual picture.
        assert_eq!(
            tried("same (film try)", room((1280, 720), 1.0), 1),
            Fit::Slow
        );
    }

    #[test]
    fn a_camera_is_started_again_only_when_nobody_misses_its_picture() {
        let film = Around {
            wanted: true,
            ..Around::default()
        };
        assert!(stays_big(true, false, film));
        assert!(
            !stays_big(false, false, film),
            "its bigger picture does not suit"
        );
        assert!(
            !stays_big(true, false, Around::default()),
            "nothing is filmed"
        );
        let rolling = Around {
            rolling: true,
            ..film
        };
        assert!(
            !stays_big(true, false, rolling),
            "never in the middle of a film"
        );
        assert!(stays_big(true, true, rolling));
        let live = Around { live: true, ..film };
        assert!(stays_big(true, false, live));
        let hands = Around {
            shared: true,
            ..live
        };
        assert!(
            !stays_big(true, false, hands),
            "hands are followed in a live show"
        );
        // A film stopped in a show leaves the camera as it is until the show is over.
        let after = Around {
            wanted: false,
            ..hands
        };
        assert!(stays_big(true, true, after));
        assert!(!stays_big(true, true, Around::default()));
        for big in [true, false] {
            let scan = Around {
                scanning: true,
                ..film
            };
            assert_eq!(stays_big(true, big, scan), big);
        }
    }
}
