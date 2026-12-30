//! Scan persistence (`scan.toml` + PNG maps) and background `ScanStore` loader.

#[path = "room_model_io.rs"]
pub mod room_model_io;

use super::data::ScanData;
use super::fits::Fits;
use super::names;
use super::reorient::{self, Misfit, Wanted};
use super::times::{CameraTimes, How, Timing};
use super::whole::Way;
use lumap_core::camview::CameraView;
use lumap_core::project::CameraSetup;
use lumap_vision::correspondence::{Correspondence, ProjectorMap};
use lumap_vision::{find, screen, Gray, Rgba};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

/// Each found surface's stretch over the main wall's.
pub(super) fn stretches(
    map: &ProjectorMap,
    found: &[find::Suggestion],
    wall: Option<&screen::Wall>,
    corr: &Correspondence,
    lens: Option<&lumap_vision::lens::LensDistortion>,
) -> Vec<Option<f64>> {
    use lumap_vision::square;
    let middle =
        lumap_core::geom::Vec2::new(f64::from(corr.proj_w) / 2.0, f64::from(corr.proj_h) / 2.0);
    let Some(base) = wall.and_then(|w| square::stretch(&w.map, middle)) else {
        return vec![None; found.len()];
    };
    found
        .iter()
        .map(|s| {
            let (plane, _) = square::face_with_lens(map, &s.points, lens)?;
            let n = s.points.len().max(1) as f64;
            let centre = s
                .points
                .iter()
                .fold(lumap_core::geom::Vec2::default(), |a, p| a + *p)
                .scale(1.0 / n);
            square::stretch(&plane, centre).map(|v| ((v / base) * 100.0).round() / 100.0)
        })
        .collect()
}

pub(super) fn save_rgba(path: &Path, img: &Rgba) -> Result<(), String> {
    let expected = (img.width as usize)
        .saturating_mul(img.height as usize)
        .saturating_mul(4);
    if img.data.len() != expected {
        return Err("image has the wrong size".to_string());
    }
    image::save_buffer(
        path,
        &img.data,
        img.width,
        img.height,
        image::ExtendedColorType::Rgba8,
    )
    .map_err(|e| e.to_string())
}

pub(super) fn save_gray(path: &Path, img: &Gray) -> Result<(), String> {
    let expected = (img.width as usize).saturating_mul(img.height as usize);
    if img.data.len() != expected {
        return Err("image has the wrong size".to_string());
    }
    image::save_buffer(
        path,
        &img.data,
        img.width,
        img.height,
        image::ExtendedColorType::L8,
    )
    .map_err(|e| e.to_string())
}

pub(super) fn load_gray(path: &Path) -> Result<Gray, String> {
    let g = image::open(path).map_err(|e| e.to_string())?.into_luma8();
    Ok(Gray {
        width: g.width(),
        height: g.height(),
        data: g.into_raw(),
    })
}

/// The largest projector side a scan may say it has, as a show's outputs may be.
const MOST_PIXELS: u32 = 16_384;

/// A saved projector size that can be true: a damaged or hand-edited `scan.toml` may say any.
pub(super) fn sane_projector((w, h): (u32, u32)) -> Result<(u32, u32), String> {
    let fits = |side: u32| (1..=MOST_PIXELS).contains(&side);
    if fits(w) && fits(h) {
        Ok((w, h))
    } else {
        Err(format!(
            "the scan says its projector is {w} by {h} pixels, which cannot be right: scan \
             this projector again"
        ))
    }
}

/// Ok when the picture `name` is `want` pixels, as its scan's map is.
pub(super) fn same_size(name: &str, got: (u32, u32), want: (u32, u32)) -> Result<(), String> {
    if got == want {
        return Ok(());
    }
    Err(format!(
        "{name} is {} by {} pixels but the scan's map is {} by {}, so the files are from \
         different scans: scan this projector again",
        got.0, got.1, want.0, want.1
    ))
}

pub(super) fn load_rgba(path: &Path) -> Result<Rgba, String> {
    let g = image::open(path).map_err(|e| e.to_string())?.into_rgba8();
    Ok(Rgba {
        width: g.width(),
        height: g.height(),
        data: g.into_raw(),
    })
}

/// A scan being loaded or ready.
enum Slot {
    /// Being read from its folder.
    Loading(PathBuf),
    /// Being moved along with its camera. The scan before the move, which is no longer true.
    Moving(Arc<ScanData>),
    Ready(Kept),
    /// Being turned the way the camera's picture is set upright now. The scan as it was taken.
    Turning(Arc<ScanData>),
    Failed(String),
    /// It cannot be turned that way: kept as it was taken, not used, until it can.
    Unfit(Arc<ScanData>, Misfit),
}

impl Slot {
    /// The scan as it was taken.
    fn taken(&self) -> Option<&Arc<ScanData>> {
        match self {
            Self::Ready(kept) => Some(kept.taken()),
            Self::Turning(scan) | Self::Unfit(scan, _) => Some(scan),
            Self::Loading(_) | Self::Moving(_) | Self::Failed(_) => None,
        }
    }

    /// Whether it is, or would be, the scan in `folder`.
    fn is_in(&self, folder: &Path) -> bool {
        match self {
            Self::Loading(path) => path == folder,
            Self::Ready(kept) => kept.now.folder == folder && kept.taken().folder == folder,
            Self::Moving(scan) | Self::Turning(scan) | Self::Unfit(scan, _) => {
                scan.folder == folder
            }
            Self::Failed(_) => true,
        }
    }
}

/// A scan in use.
struct Kept {
    /// As the camera's picture is set upright now.
    now: Arc<ScanData>,
    /// As it was taken, when that is another way: every turn starts from this one, so that
    /// turning back gives the very scan and a cut never costs what it cut off.
    taken: Option<Arc<ScanData>>,
}

impl Kept {
    fn taken(&self) -> &Arc<ScanData> {
        self.taken.as_ref().unwrap_or(&self.now)
    }
}

/// What a thread made of a projector's scan.
struct Made {
    projector: String,
    folder: PathBuf,
    result: Result<ScanData, String>,
    from: Origin,
}

/// What it was made from.
enum Origin {
    /// Its folder.
    Files,
    /// The scan that was in use, whose found areas the names given this session are for: it
    /// was moved along with its camera and is as good as taken anew.
    Moved(Arc<ScanData>),
    /// The scan as it was taken, turned.
    Turned(Arc<ScanData>),
}

/// The scans of a show's projectors, loaded in the background from their folders.
#[derive(Default)]
pub struct ScanStore {
    slots: HashMap<String, Slot>,
    inbox: Option<(Sender<Made>, Receiver<Made>)>,
    /// How the show's cameras are set upright now.
    wanted: Wanted,
    /// Whether the main camera still sends the picture the scans were taken in.
    pub(super) fits: Fits,
    /// Names the user gave found surfaces this session, by projector and place in its list.
    names: HashMap<(String, usize), String>,
    /// The found surfaces a person switched on or off for mapping, for as long as their scan is
    /// the projector's (see `scan::map_room`).
    switched: HashMap<(String, usize), bool>,
    /// How far each camera runs behind the projectors.
    times: CameraTimes,
    /// What the extra cameras read of each projector in the last quick (coarse) check, by
    /// projector, with when it landed: Place by light judges a camera's new spot from it.
    coarse: HashMap<String, Coarse>,
    /// Every scan folder the show named, or was given, this session: in the file it was opened
    /// from, in any step of its undo history, or taken in. What is not among them, nor named by
    /// the show's file or its autosave, may be cleared (see `scan::takes`).
    named: std::collections::HashSet<PathBuf>,
    /// The scan folders this window made this session (scans taken in, spots applied): the
    /// only ones saving may remove (see `scan::takes`).
    created: std::collections::HashSet<PathBuf>,
}

/// One projector's extra-camera views from a quick check, and when it landed.
#[derive(Clone)]
pub struct Coarse {
    /// When it landed.
    pub at: std::time::Instant,
    /// What each extra camera read, by camera slot.
    pub views: Arc<HashMap<String, super::multicam::AuxScanView>>,
}

impl ScanStore {
    /// Makes the store match the show: starts loading scans it names and has not got, and
    /// forgets scans of projectors that are gone or point elsewhere.
    pub fn sync(&mut self, project: &lumap_core::Project, base: &Path) {
        self.wanted = Wanted::of(&project.camera, self.wanted.raw);
        let wanted: HashMap<String, PathBuf> = project
            .outputs
            .iter()
            .filter_map(|o| {
                o.scan
                    .as_deref()
                    .map(|s| (o.id.clone(), lumap_sources::resolve(s, base)))
            })
            .collect();
        if wanted.is_empty() && self.slots.is_empty() {
            return;
        }
        self.named.extend(wanted.values().cloned());
        self.slots.retain(|id, slot| match (wanted.get(id), slot) {
            (Some(path), slot) => slot.is_in(path),
            (None, _) => false,
        });
        for (id, path) in wanted {
            if self.slots.contains_key(&id) {
                continue;
            }
            let (tx, _) = self.inbox.get_or_insert_with(channel);
            let tx = tx.clone();
            // Another scan: what was named or switched off in the one before says nothing about
            // it. The names it was given itself are read with it.
            self.forget_areas(&id);
            self.slots.insert(id.clone(), Slot::Loading(path.clone()));
            std::thread::spawn(move || {
                let result = ScanData::load(&id, &path);
                // Finding the room's faces in an older scan takes a while: here, not in a frame.
                if let Ok(scan) = &result {
                    let _ = scan.room_model();
                }
                let _ = tx.send(Made {
                    projector: id,
                    folder: path,
                    result,
                    from: Origin::Files,
                });
            });
        }
        self.follow_all();
        self.sync_done_check();
    }

    /// Turns every scan the way the show's cameras are set upright now, each on a thread of its
    /// own; one that is that way already, or was when it was taken, is in use at once. A scan
    /// on its way in follows when it arrives. Returns how many are being turned.
    pub fn follow_cameras(&mut self, camera: &CameraSetup) -> usize {
        self.wanted = Wanted::of(camera, self.wanted.raw);
        self.follow_all()
    }

    /// Notes the size of the picture the main camera itself sends (before it is cut and
    /// turned): scans that waited to know it follow now.
    pub fn note_raw_size(&mut self, raw: (u32, u32)) {
        if self.wanted.raw != Some(raw) {
            self.wanted.raw = Some(raw);
            self.follow_all();
        }
    }

    /// The size of the picture the main camera itself sends, when it is known.
    #[must_use]
    pub fn raw_size(&self) -> Option<(u32, u32)> {
        self.wanted.raw
    }

    fn follow_all(&mut self) -> usize {
        let due: Vec<(String, Arc<ScanData>)> = self
            .slots
            .iter()
            .filter_map(|(id, slot)| match slot {
                Slot::Ready(kept) if !self.wanted.met_by(&kept.now) => {
                    Some((id.clone(), Arc::clone(kept.taken())))
                }
                Slot::Unfit(scan, _) => Some((id.clone(), Arc::clone(scan))),
                // One being turned arrives, is seen not to fit, and is turned again.
                Slot::Turning(scan) if self.wanted.met_by(scan) => {
                    Some((id.clone(), Arc::clone(scan)))
                }
                _ => None,
            })
            .collect();
        for (id, scan) in due {
            self.follow(id, scan);
        }
        self.slots
            .values()
            .filter(|s| matches!(s, Slot::Turning(_)))
            .count()
    }

    /// Puts projector `id`'s scan, as it was `taken`, in use the way it is wanted now.
    fn follow(&mut self, id: String, taken: Arc<ScanData>) {
        if self.wanted.met_by(&taken) {
            let kept = Kept {
                now: taken,
                taken: None,
            };
            self.slots.insert(id, Slot::Ready(kept));
            return;
        }
        if let Err(why) = reorient::can_follow(&taken, &self.wanted) {
            log::warn!("{id}: {}", why.told());
            self.slots.insert(id, Slot::Unfit(taken, why));
            return;
        }
        let (tx, _) = self.inbox.get_or_insert_with(channel);
        let (tx, wanted) = (tx.clone(), self.wanted.clone());
        self.slots
            .insert(id.clone(), Slot::Turning(Arc::clone(&taken)));
        std::thread::spawn(move || {
            let result = reorient::follow(&taken, &wanted).map_err(|why| why.told().to_string());
            let _ = tx.send(Made {
                projector: id,
                folder: taken.folder.clone(),
                result,
                from: Origin::Turned(taken),
            });
        });
    }

    /// Forgets the scans that did not load, so that the next [`ScanStore::sync`] tries them
    /// again: a folder that was missing is there now.
    pub fn look_again(&mut self) {
        self.slots
            .retain(|_, slot| !matches!(slot, Slot::Failed(_)));
    }

    fn sync_done_check(&mut self) {
        let _ = self.receive();
    }

    /// Takes in scans that finished loading. Returns `true` when at least one scan updated.
    pub fn receive(&mut self) -> bool {
        let mut any = false;
        while let Some(made) = self.inbox.as_ref().and_then(|(_, rx)| rx.try_recv().ok()) {
            any |= self.take_in(made);
        }
        any
    }

    /// Takes in one scan a thread made, unless the show has another by now.
    fn take_in(&mut self, made: Made) -> bool {
        let Made {
            projector: id,
            folder,
            result,
            from,
        } = made;
        let slot = self.slots.get(&id);
        let awaited = match &from {
            Origin::Turned(taken) => {
                matches!(slot, Some(Slot::Turning(t)) if Arc::ptr_eq(t, taken))
            }
            // A folder read before its scan was put in and moved holds the scan before the move.
            Origin::Moved(before) => {
                matches!(slot, Some(Slot::Moving(m)) if Arc::ptr_eq(m, before))
            }
            Origin::Files => matches!(slot, Some(Slot::Loading(p)) if *p == folder),
        };
        if !awaited {
            return false;
        }
        match (result, from) {
            (Ok(scan), Origin::Turned(taken)) => {
                if self.wanted.met_by(&scan) {
                    let kept = Kept {
                        now: Arc::new(scan),
                        taken: Some(taken),
                    };
                    self.slots.insert(id, Slot::Ready(kept));
                } else {
                    // Turned again while it was being turned.
                    self.follow(id, taken);
                }
            }
            (Ok(scan), Origin::Files) => {
                self.read_names(&scan);
                self.follow(id, Arc::new(scan));
            }
            (Ok(scan), Origin::Moved(before)) => {
                self.carry_areas(&before, &scan);
                self.follow(id, Arc::new(scan));
            }
            (Err(e), _) => {
                log::warn!("the scan in {} did not load: {e}", folder.display());
                self.slots.insert(id, Slot::Failed(e));
            }
        }
        true
    }

    /// Forgets what a person said of the areas of `projector`'s scan.
    fn forget_areas(&mut self, projector: &str) {
        self.names.retain(|(p, _), _| p != projector);
        self.switched.retain(|(p, _), _| p != projector);
    }

    /// Takes up the names kept with `scan`.
    fn read_names(&mut self, scan: &ScanData) {
        for (index, name) in names::of(scan) {
            self.names
                .entry((scan.projector.clone(), index))
                .or_insert(name);
        }
    }

    /// What a person said of the areas of `old` holds for the same places of `new`, the same
    /// scan made again: they may be found in another order.
    fn carry_areas(&mut self, old: &ScanData, new: &ScanData) {
        let id = &new.projector;
        let there = |index: usize| {
            let area = &old.found.get(index)?.points;
            Some((id.clone(), names::same_area(area, &new.found)?))
        };
        let of_it = |(p, _): &(String, usize)| p == id;
        let named: Vec<_> = self.names.extract_if(|k, _| of_it(k)).collect();
        let switched: Vec<_> = self.switched.extract_if(|k, _| of_it(k)).collect();
        self.names.extend(
            named
                .into_iter()
                .filter_map(|((_, i), name)| Some((there(i)?, name))),
        );
        self.switched.extend(
            switched
                .into_iter()
                .filter_map(|((_, i), on)| Some((there(i)?, on))),
        );
    }

    /// Names the found surface at `index` of a projector's scan: the scan sheet and Map show
    /// it, a surface made from the area takes it, and it is kept with the scan. An empty name
    /// gives the scan's own name back.
    pub fn rename_found(&mut self, projector: &str, index: usize, name: &str) {
        let key = (projector.to_string(), index);
        let name = Some(name.trim()).filter(|n| !n.is_empty());
        let had = match name {
            Some(name) => self.names.insert(key, name.to_string()),
            None => self.names.remove(&key),
        };
        if name.is_none() && had.is_none() {
            return;
        }
        if let Some(Slot::Ready(kept)) = self.slots.get(projector) {
            // The one as it was taken last: its room is what the folder keeps.
            names::keep(&kept.now, index, name);
            if let Some(taken) = &kept.taken {
                names::keep(taken, index, name);
            }
        }
    }

    /// The name the user gave the found surface at `index` of a projector's scan, if any.
    #[must_use]
    pub fn found_name(&self, projector: &str, index: usize) -> Option<&str> {
        self.names
            .get(&(projector.to_string(), index))
            .map(String::as_str)
    }

    /// Switches the found surface at `index` of a projector's scan on or off for mapping the
    /// room.
    pub fn switch_found(&mut self, projector: &str, index: usize, on: bool) {
        self.switched.insert((projector.to_string(), index), on);
    }

    /// Whether a person switched the found surface at `index` on or off; `None` when nobody did.
    #[must_use]
    pub fn found_switch(&self, projector: &str, index: usize) -> Option<bool> {
        self.switched.get(&(projector.to_string(), index)).copied()
    }

    /// Keeps the cameras' delays in `file` from now on, and takes up what it holds.
    pub fn keep_times(&mut self, file: &Path) {
        self.times = CameraTimes::open(file);
    }

    /// Remembers `camera`'s lag behind the projectors, and what measured it.
    pub fn note_lag(&mut self, camera: &str, lag: std::time::Duration, how: How) {
        let now = std::time::SystemTime::now();
        self.times.note(camera, Timing::new(lag, how, now));
    }

    /// `camera`'s lag behind the projectors as it was last measured.
    pub fn lag(&self, camera: &str) -> Option<std::time::Duration> {
        self.timing(camera).map(Timing::lag)
    }

    /// The same with when and how it was measured.
    pub fn timing(&self, camera: &str) -> Option<&Timing> {
        self.times.get(camera)
    }

    /// Keeps what the extra cameras read of `projector` in a quick check.
    pub fn put_coarse(
        &mut self,
        projector: &str,
        views: HashMap<String, super::multicam::AuxScanView>,
        at: std::time::Instant,
    ) {
        self.coarse.insert(
            projector.to_string(),
            Coarse {
                at,
                views: Arc::new(views),
            },
        );
    }

    /// What the extra cameras read of `projector` in the last quick check.
    pub fn coarse(&self, projector: &str) -> Option<Coarse> {
        self.coarse.get(projector).cloned()
    }

    /// The loaded scan of `projector` is kept in `folder` from now on: it need not load again.
    /// One that is in use this very moment does.
    pub fn relocate(&mut self, projector: &str, folder: &Path) {
        self.fits.forget(projector);
        self.named.insert(folder.to_path_buf());
        let scans = match self.slots.get_mut(projector) {
            Some(Slot::Ready(kept)) => vec![Some(&mut kept.now), kept.taken.as_mut()],
            Some(Slot::Unfit(scan, _)) => vec![Some(scan)],
            _ => Vec::new(),
        };
        for scan in scans.into_iter().flatten() {
            if let Some(scan) = Arc::get_mut(scan) {
                scan.folder = folder.to_path_buf();
            }
        }
    }

    /// Adopts a scan just taken. Names given to the old scan's found surfaces go with it. One
    /// taken with the camera's picture set upright another way than now is turned first.
    pub fn put(&mut self, data: ScanData) {
        self.put_shared(Arc::new(data));
    }

    /// Adopts a scan that is already shared: the one a repair replaced, back after an undo, or
    /// the repaired one again after a redo.
    pub fn put_shared(&mut self, data: Arc<ScanData>) {
        self.named.insert(data.folder.clone());
        self.forget_areas(&data.projector);
        // Only a room already looked at has names, and looking takes a while.
        if data.room.get().is_some() {
            self.read_names(&data);
        }
        self.follow(data.projector.clone(), data);
    }

    /// Adopts the projector's scan made again: with more read into it (a close-up), or moved
    /// along with what it shows (a projector put back). What a person said of its areas stays.
    pub fn put_again(&mut self, data: ScanData) {
        if let Some(before) = self.as_taken(&data.projector) {
            self.carry_areas(&before, &data);
        }
        if data.room.get().is_some() {
            self.read_names(&data);
        }
        self.named.insert(data.folder.clone());
        self.follow(data.projector.clone(), Arc::new(data));
    }

    /// Shifts every scan in use by a camera move (see [`ScanData::shifted`]), measured in the
    /// camera's picture as it is set upright now, on threads of their own; each is loading
    /// until it is done. The scan as it was taken is what moves, so nothing a cut took off is
    /// lost. Returns how many.
    pub fn shift_all(&mut self, dx: f64, dy: f64) -> usize {
        let moved: Vec<(Arc<ScanData>, (f64, f64))> = self
            .slots
            .values()
            .filter(|s| matches!(s, Slot::Ready(_) | Slot::Turning(_)))
            .filter_map(|s| {
                let scan = Arc::clone(s.taken()?);
                let way = Way::to(&scan, self.wanted.main, self.wanted.raw)?;
                Some((scan, way.shift((dx, dy))))
            })
            .collect();
        let count = moved.len();
        let (tx, _) = self.inbox.get_or_insert_with(channel);
        for (scan, (dx, dy)) in moved {
            let tx = tx.clone();
            self.slots
                .insert(scan.projector.clone(), Slot::Moving(Arc::clone(&scan)));
            std::thread::spawn(move || {
                let result = scan.shifted(dx, dy);
                if result.is_ok() {
                    super::tape::note_moved(&scan.folder, (dx, dy), scan.stats.view);
                }
                let _ = tx.send(Made {
                    projector: scan.projector.clone(),
                    folder: scan.folder.clone(),
                    result,
                    from: Origin::Moved(scan),
                });
            });
        }
        count
    }

    /// Every scan folder the show named, or was given, this session (see `scan::takes`).
    pub fn named(&self) -> impl Iterator<Item = &Path> {
        self.named.iter().map(PathBuf::as_path)
    }

    /// Notes that this window made the scan folder `folder` (see `scan::takes`).
    pub fn note_created(&mut self, folder: &Path) {
        self.created.insert(folder.to_path_buf());
    }

    /// Forgets that this window made the folders for which `written` is true: a file names
    /// them now, so they are never removed (see `scan::takes`).
    pub fn forget_created_where(&mut self, written: impl Fn(&Path) -> bool) {
        self.created.retain(|c| !written(c));
    }

    /// Forgets every folder this window made: what named them can no longer be read (the undo
    /// history was cleared), so they are all kept.
    pub fn forget_created(&mut self) {
        self.created.clear();
    }

    /// The scan folders this window made this session.
    pub fn created(&self) -> impl Iterator<Item = &Path> {
        self.created.iter().map(PathBuf::as_path)
    }

    /// True while any scan is loading (or being shifted or turned).
    pub fn any_loading(&self) -> bool {
        let busy = |s: &Slot| matches!(s, Slot::Loading(_) | Slot::Moving(_) | Slot::Turning(_));
        self.slots.values().any(busy)
    }

    /// A projector's scan, when ready.
    pub fn get(&self, projector: &str) -> Option<Arc<ScanData>> {
        match self.slots.get(projector) {
            Some(Slot::Ready(kept)) => Some(Arc::clone(&kept.now)),
            _ => None,
        }
    }

    /// The projector's scan as it was taken or put in, whatever way it is turned for use now.
    pub fn as_taken(&self, projector: &str) -> Option<Arc<ScanData>> {
        self.slots.get(projector)?.taken().cloned()
    }

    /// Every scan there is, as it was taken.
    pub(super) fn all_as_taken(&self) -> impl Iterator<Item = Arc<ScanData>> + '_ {
        self.slots.values().filter_map(|s| s.taken().cloned())
    }

    /// The projector's scan with the main camera's picture set upright as `view`, to compare
    /// with photos taken that way: the one in use when it is, else turned here and now.
    pub fn seen_as(&self, projector: &str, view: CameraView) -> Option<Arc<ScanData>> {
        self.get(projector)
            .filter(|s| s.stats.view == view)
            .or_else(|| reorient::seen_as(&self.as_taken(projector)?, view))
    }

    /// The scan [`ScanStore::seen_as`] starts from, for a thread to turn (`reorient::seen_as`):
    /// turning takes too long for a frame.
    pub(super) fn to_be_seen_as(&self, projector: &str, view: CameraView) -> Option<Arc<ScanData>> {
        self.get(projector)
            .filter(|s| s.stats.view == view)
            .or_else(|| self.as_taken(projector))
    }

    /// Why a projector's scan does not fit the camera's picture. One that cannot be turned as
    /// the picture is now is not in use; one the camera itself seems to have turned away from
    /// (see [`ScanStore::look_at`]) still is.
    pub fn unfit(&self, projector: &str) -> Option<Misfit> {
        match self.slots.get(projector)? {
            Slot::Unfit(_, why) => Some(*why),
            slot => self.fits.told(slot.taken()?),
        }
    }

    /// Why a projector's scan could not load.
    pub fn error(&self, projector: &str) -> Option<&str> {
        match self.slots.get(projector) {
            Some(Slot::Failed(e)) => Some(e),
            Some(Slot::Unfit(_, why)) => Some(why.told()),
            _ => None,
        }
    }

    /// True while a scan is still loading, or being moved or turned.
    pub fn loading(&self, projector: &str) -> bool {
        matches!(
            self.slots.get(projector),
            Some(Slot::Loading(_) | Slot::Moving(_) | Slot::Turning(_))
        )
    }

    /// Every ready scan.
    pub fn ready(&self) -> Vec<Arc<ScanData>> {
        self.slots
            .values()
            .filter_map(|s| match s {
                Slot::Ready(kept) => Some(Arc::clone(&kept.now)),
                _ => None,
            })
            .collect()
    }

    /// Drops the in-memory `camera_preview` from ready scans whose folder matches `folder`
    /// (both current and un-turned copies), so a deleted `camera.png` does not linger until
    /// reload.
    pub fn clear_camera_preview(&mut self, folder: &Path) {
        for slot in self.slots.values_mut() {
            if let Slot::Ready(kept) = slot {
                if kept.now.folder == folder && kept.now.camera_preview.is_some() {
                    kept.now = Arc::new(without_camera_preview(&kept.now));
                }
                if let Some(taken) = kept.taken.as_mut() {
                    if taken.folder == folder && taken.camera_preview.is_some() {
                        *taken = Arc::new(without_camera_preview(taken));
                    }
                }
            }
        }
    }
}

/// Rebuilds `scan` with `camera_preview` cleared so a deleted room photo is released from
/// memory.
fn without_camera_preview(scan: &ScanData) -> ScanData {
    let room = std::sync::OnceLock::new();
    if let Some(lock) = scan.room.get() {
        let state = lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _ = room.set(std::sync::Mutex::new(room_model_io::RoomState {
            model: state.model.clone(),
            notice: state.notice.clone(),
        }));
    }
    ScanData {
        projector: scan.projector.clone(),
        folder: scan.folder.clone(),
        corr: scan.corr.clone(),
        map: scan.map.clone(),
        white: scan.white.clone(),
        black: scan.black.clone(),
        photo: scan.photo.clone(),
        edges: scan.edges.clone(),
        found: scan.found.clone(),
        found_first: scan.found_first,
        found_nothing: scan.found_nothing,
        stretch: scan.stretch.clone(),
        snap: scan.snap.clone(),
        wall: scan.wall.clone(),
        relief: scan.relief.clone(),
        steps: scan.steps.clone(),
        stats: scan.stats.clone(),
        sharp: scan.sharp.clone(),
        light: scan.light.clone(),
        lit: scan.lit,
        features: scan.features.clone(),
        unreached: scan.unreached.clone(),
        creases: scan.creases.clone(),
        plane_corners: scan.plane_corners.clone(),
        metric_depth: scan.metric_depth.clone(),
        metric_analysis: scan.metric_analysis.clone(),
        views: scan.views.clone(),
        gives_back: scan.gives_back.clone(),
        camera_preview: None,
        optics_cache: std::sync::OnceLock::new(),
        shared_eyes: super::eyes::SharedEyes::default(),
        merged_cache: std::sync::Mutex::new(None),
        room3d_job: super::room3d::RoomJob::default(),
        room,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// The show names a scan's folder a moment before the scan itself is put in, so the folder
    /// is read as well. What that gives comes late, and holds the scan as it was.
    #[test]
    fn a_folder_read_late_is_never_taken_for_the_scan_that_was_moved_since() {
        let dir = tempfile::tempdir().unwrap();
        let mut scan = crate::scan::leaning_scan("left");
        scan.folder = dir.path().to_path_buf();
        scan.save(&Rgba::from_gray(&scan.white)).unwrap();
        let late = ScanData::load("left", dir.path()).unwrap();
        let before = scan.corr.clone();
        let mut store = ScanStore::default();
        store.put(scan);
        assert_eq!(store.shift_all(3.0, -2.0), 1);
        let took = store.take_in(Made {
            projector: "left".into(),
            folder: dir.path().to_path_buf(),
            result: Ok(late),
            from: Origin::Files,
        });
        assert!(
            !took && store.loading("left"),
            "it still waits for the move"
        );
        for _ in 0..12_000 {
            store.receive();
            if !store.loading("left") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let now = store.get("left").unwrap();
        assert!(before.get(80, 45).is_some());
        assert_eq!(now.corr.get(83, 43), before.get(80, 45));
    }

    #[test]
    fn a_found_surface_keeps_the_name_it_is_given_until_it_is_cleared() {
        let mut store = ScanStore::default();
        assert_eq!(store.found_name("left", 0), None);
        store.rename_found("left", 0, "  Fireplace ");
        store.rename_found("left", 2, "Bookshelf");
        assert_eq!(store.found_name("left", 0), Some("Fireplace"));
        assert_eq!(store.found_name("left", 2), Some("Bookshelf"));
        assert_eq!(store.found_name("right", 0), None);
        // An empty name gives the scan's own back, and touches no other.
        store.rename_found("left", 0, "   ");
        assert_eq!(store.found_name("left", 0), None);
        assert_eq!(store.found_name("left", 2), Some("Bookshelf"));
    }
}
