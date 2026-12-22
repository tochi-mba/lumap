//! Reading a show's earlier versions for the list, on a thread of its own: what each holds and
//! how it differs from the show as it is now, then a picture of each, one after another. Nothing
//! here ever makes a frame wait, and it all stops the moment the list is closed.

use super::{picture, words, Store, Version, Why};
use image::RgbaImage;
use lumap_core::project::Project;
use lumap_sources::live_input::localtime;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

/// How long the list waits for the computer to say its time zone, before it is given in UTC.
const ZONE_WAIT: Duration = Duration::from_secs(3);

/// One earlier version, as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The copy's file.
    pub file: PathBuf,
    /// When the show was like this, in words; no two rows say the same.
    pub when: String,
    /// Why it was kept.
    pub why: Why,
    /// What putting it back changes, in words.
    pub what: String,
    /// It is the show as it is now.
    pub same: bool,
    /// It is from the show this file held before another was saved over it.
    pub former: bool,
    /// The projectors whose room scan is not on this computer any more.
    pub no_scan: Vec<String>,
    /// Why this one cannot be put back.
    pub broken: Option<String>,
}

/// What the thread has read.
#[derive(Debug)]
pub enum News {
    /// Every version, newest first, or why they cannot be listed.
    Rows(Result<Vec<Row>, String>),
    /// The picture of the version in this file; `None` when it cannot be drawn.
    Picture(PathBuf, Option<RgbaImage>),
}

/// The thread that reads one show's versions. Dropped, it stops after the one it is at.
#[derive(Debug)]
pub struct Reader {
    news: Receiver<News>,
    stop: Arc<AtomicBool>,
}

impl Reader {
    /// Starts reading the versions of the show at `show`, compared with `open` (the show as it
    /// is open now) or, without it, with the file itself. `wake` is called after each piece of
    /// news.
    pub fn start(show: PathBuf, open: Option<Project>, wake: impl Fn() + Send + 'static) -> Self {
        let (tell, news) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (told, failed) = (Arc::clone(&stop), tell.clone());
        let started = std::thread::Builder::new()
            .name("lumap-versions-list".into())
            .spawn(move || {
                let say = |news| {
                    let heard = tell.send(news).is_ok();
                    wake();
                    heard && !told.load(Ordering::Relaxed)
                };
                localtime::wait_ready(ZONE_WAIT);
                read(&Store::of(&show), open, super::now_secs(), &say);
            });
        if let Err(e) = started {
            let _ = failed.send(News::Rows(Err(e.to_string())));
        }
        Self { news, stop }
    }

    /// What was read since the last look.
    pub fn news(&self) -> Vec<News> {
        self.news.try_iter().collect()
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Reads everything of `store` and tells it to `say`, which answers whether to go on.
fn read(store: &Store, open: Option<Project>, now: u64, say: &dyn Fn(News) -> bool) {
    let listed = match store.listed() {
        Ok(listed) => listed,
        Err(why) => {
            say(News::Rows(Err(why)));
            return;
        }
    };
    let open = open.or_else(|| Project::load(store.show()).ok());
    let base = lumap_sources::local_path::show_folder(Some(store.show()));
    let mut said = BTreeSet::new();
    let mut rows = Vec::new();
    let mut shows = Vec::new();
    for (version, former) in listed {
        let read = super::body_of(&version.file)
            .and_then(|text| Project::from_toml(&text).map_err(|e| e.to_string()));
        let mut row = row(&version, former, &read, open.as_ref(), &base);
        row.when = a_name_of_its_own(&version, now, store.offset(), &mut said);
        rows.push(row);
        shows.push((version.file, read.ok()));
    }
    if !say(News::Rows(Ok(rows))) {
        return;
    }
    for (file, show) in shows {
        let drawn = show.and_then(|show| picture_of(&file, &show, &base));
        if !say(News::Picture(file, drawn)) {
            return;
        }
    }
}

/// When `version` is from, told apart from the ones in `said`: with its seconds when another
/// says the same minute, and numbered when even those are the same.
fn a_name_of_its_own(
    version: &Version,
    now: u64,
    offset: i32,
    said: &mut BTreeSet<String>,
) -> String {
    let short = words::when(version.at, now, offset, false);
    let exact = words::when(version.at, now, offset, true);
    let numbered = (2..).map(|n| format!("{exact} ({n})"));
    let free = [short, exact.clone()]
        .into_iter()
        .chain(numbered)
        .find(|name| !said.contains(name))
        .unwrap_or_default();
    said.insert(free.clone());
    free
}

fn row(
    version: &Version,
    former: bool,
    read: &Result<Project, String>,
    open: Option<&Project>,
    base: &Path,
) -> Row {
    let mut row = Row {
        file: version.file.clone(),
        when: String::new(),
        why: version.why,
        what: String::new(),
        same: false,
        former,
        no_scan: Vec::new(),
        broken: None,
    };
    match read {
        Err(why) => row.broken = Some(format!("lumap cannot read this one: {why}")),
        Ok(old) => {
            if let Some(open) = open {
                let differs = words::differs(open, old);
                row.same = differs.is_none();
                row.what = differs.unwrap_or_else(|| words::SAME.to_string());
            }
            row.no_scan = without_scan(old, base);
        }
    }
    row
}

/// The projectors of `project` whose scan folder, named from `base`, is not there.
pub(crate) fn without_scan(project: &Project, base: &Path) -> Vec<String> {
    let named = project.outputs.iter().filter_map(|o| {
        let scan = o.scan.as_deref().filter(|s| !s.is_empty())?;
        (!lumap_sources::resolve(scan, base).exists()).then(|| o.id.clone())
    });
    named.collect()
}

/// The picture of the version in `file`: the one drawn before, or drawn now and kept beside it
/// (where it can be; one that cannot is drawn again the next time).
fn picture_of(file: &Path, show: &Project, base: &Path) -> Option<RgbaImage> {
    let kept = super::picture_beside(file);
    if let Ok(picture) = image::open(&kept) {
        return Some(picture.to_rgba8());
    }
    let drawn = picture::draw(show, base)?;
    let mut bytes = std::io::Cursor::new(Vec::new());
    let made = drawn.write_to(&mut bytes, image::ImageFormat::Png);
    // Never without the copy it is of: that may have gone while this was drawn.
    if made.is_ok() && file.is_file() {
        if let Err(e) = super::write_whole(&kept, &bytes.into_inner()) {
            log::info!("the picture of an earlier version is not kept: {e}");
        }
    }
    Some(drawn)
}
