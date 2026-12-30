//! Remembered camera and projector lenses in `rig.toml` inside the per-user settings folder.
//!
//! Stores optical parameters learned from trusted (rung 1) scans so later scans can start from
//! them as loose guesses, rescues flat-wall scans, and notices zoom, keystone, or pose changes.
//! Never stores a camera's name or serial number: entries are keyed only by a 128-bit
//! [`fingerprint`] of the device id and picture size.

use lumap_vision::calib::focal::{FocalEstimate, FocalSource};
use lumap_vision::calib::upgrade::ProjectorShape;
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Current `rig.toml` format version.
pub const VERSION: u32 = 1;
/// File name inside the platform settings folder.
pub const FILE_NAME: &str = "rig.toml";
/// Maximum number of recent lens entries kept per device fingerprint.
pub const MAX_ENTRIES: usize = 3;
/// Relative focal-length widening added when turning a remembered lens into a loose guess (2%).
pub const WIDEN_FOCAL_SHARE: f64 = 0.02;
/// Principal-axis widening (pixels) added when turning a remembered projector into a loose guess.
pub const WIDEN_AXIS_PX: f64 = 10.0;
/// Chi-squared 1% threshold for 2 degrees of freedom (camera `focal_px`, `k1`).
pub const CHI2_1PCT_2DOF: f64 = 9.210;
/// Chi-squared 1% threshold for 4 degrees of freedom (projector `focal_x`, `focal_y`, `squash`, `lean`).
pub const CHI2_1PCT_4DOF: f64 = 13.277;
/// Maximum per-pair misfit (pixels) at which an old pose still counts as unmoved.
pub const SAME_POSE_MAX_MISFIT: f64 = 1.0;

/// Plain-English result line when remembered lenses helped a scan.
pub const USED_LEARNED_LINE: &str =
    "Used what lumap learned about this camera and projector last time.";
/// Plain-English notice when zoom changed.
pub const ZOOM_CHANGED_NOTICE: &str =
    "The projector's zoom changed, so lumap is learning it again.";
/// Plain-English notice when keystone or aspect changed.
pub const SHAPE_CHANGED_NOTICE: &str = "The picture's shape changed (keystone or aspect).";
/// Plain-English notice when only pose moved.
pub const MOVED_NOTICE: &str = "The projector or the camera moved.";
/// Settings label for forgetting learned lenses.
pub const FORGET_CONFIRM_TITLE: &str = "Forget what lumap learned about lenses";
/// Confirmation body for forgetting learned lenses.
pub const FORGET_CONFIRM_BODY: &str = "lumap will learn them again at the next scan";

/// Returns the default `rig.toml` path (`LUMAP_CONFIG_DIR` or platform config dir).
#[must_use]
pub fn rig_path() -> Option<PathBuf> {
    rig_path_in(std::env::var_os("LUMAP_CONFIG_DIR"))
}

/// [`rig_path`] with an explicit override directory (test-friendly, avoids mutating env).
#[must_use]
pub fn rig_path_in(override_dir: Option<OsString>) -> Option<PathBuf> {
    Some(crate::folders::config_dir_in(override_dir)?.join(FILE_NAME))
}

/// Deterministic 128-bit hex fingerprint of `(device_id, width, height)`.
///
/// Never echoes the raw device name, serial number, or path.
#[must_use]
pub fn fingerprint(device_id: &str, width: u32, height: u32) -> String {
    let mut hi: u64 = 0xcbf2_9ce4_8422_2325;
    let mut lo: u64 = 0xaf63_dc4c_8601_ec8c;
    let mix = |hi: &mut u64, lo: &mut u64, byte: u8| {
        *hi = (*hi ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        *lo = (*lo ^ u64::from(byte).wrapping_add(0x9e)).wrapping_mul(0x0100_0000_01b3);
        *lo ^= (*hi).rotate_left(17);
    };
    for &b in b"lumap-rig-v1\0" {
        mix(&mut hi, &mut lo, b);
    }
    for &b in device_id.as_bytes() {
        mix(&mut hi, &mut lo, b);
    }
    mix(&mut hi, &mut lo, 0);
    for &b in &width.to_le_bytes() {
        mix(&mut hi, &mut lo, b);
    }
    for &b in &height.to_le_bytes() {
        mix(&mut hi, &mut lo, b);
    }
    format!("{hi:016x}{lo:016x}")
}

/// Remembered intrinsic parameters for a camera at one picture size.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CameraLens {
    /// Focal length in pixels.
    pub focal_px: f64,
    /// One-sigma uncertainty on `focal_px`, in pixels.
    pub focal_err_px: f64,
    /// First radial distortion coefficient.
    pub k1: f64,
    /// One-sigma uncertainty on `k1`.
    pub k1_err: f64,
    /// Epoch day when this entry was recorded (0 if unspecified).
    #[serde(default)]
    pub date_day: u64,
}

impl CameraLens {
    /// Builds a remembered camera entry from a [`FocalEstimate`] and radial bend `k1`.
    #[must_use]
    pub fn from_estimate(est: &FocalEstimate, k1: f64, k1_err: f64, date_day: u64) -> Self {
        let focal_err_px = (est.focal_px * est.error_share).abs().max(1e-3);
        Self {
            focal_px: est.focal_px,
            focal_err_px,
            k1,
            k1_err: k1_err.abs().max(1e-4),
            date_day,
        }
    }

    /// True when the stored numbers are finite and physically plausible.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.focal_px.is_finite()
            && self.focal_px > 1.0
            && self.focal_err_px.is_finite()
            && self.focal_err_px >= 0.0
            && self.k1.is_finite()
            && self.k1.abs() <= 0.6
            && self.k1_err.is_finite()
            && self.k1_err >= 0.0
    }

    /// Returns a loose starting guess widened by 2% of focal length.
    #[must_use]
    pub fn loose_guess(&self) -> Self {
        Self {
            focal_err_px: self.focal_err_px + self.focal_px.abs() * WIDEN_FOCAL_SHARE,
            ..*self
        }
    }

    /// Converts the widened guess into a [`FocalEstimate`] for `calib::focal`.
    #[must_use]
    pub fn loose_focal_estimate(&self) -> FocalEstimate {
        let wide = self.loose_guess();
        let share = (wide.focal_err_px / wide.focal_px.max(1e-6)).clamp(0.005, 0.25);
        FocalEstimate {
            focal_px: wide.focal_px,
            error_share: share,
            source: FocalSource::Combined,
            k1: Some(wide.k1),
        }
    }
}

/// Remembered pose-independent parameters for a projector at one picture size.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ProjectorLens {
    /// Horizontal focal scale in pixels.
    pub focal_x: f64,
    /// Vertical focal scale in pixels.
    pub focal_y: f64,
    /// Aspect ratio `focal_y / focal_x`.
    pub squash: f64,
    /// Horizontal-vertical lean angle in degrees from 90.
    pub lean_deg: f64,
    /// Principal axis horizontal coordinate in pixels.
    pub axis_x_px: f64,
    /// Principal axis vertical coordinate in pixels.
    pub axis_y_px: f64,
    /// One-sigma uncertainty on focal scale in pixels.
    pub focal_err_px: f64,
    /// One-sigma uncertainty on principal axis in pixels.
    pub axis_err_px: f64,
    /// Epoch day when this entry was recorded (0 if unspecified).
    #[serde(default)]
    pub date_day: u64,
}

impl ProjectorLens {
    /// Builds a remembered projector entry from an upgraded [`ProjectorShape`].
    #[must_use]
    pub fn from_shape(
        shape: &ProjectorShape,
        height: u32,
        axis_x_px: f64,
        focal_err_px: f64,
        axis_err_px: f64,
        date_day: u64,
    ) -> Self {
        Self {
            focal_x: shape.focal_x,
            focal_y: shape.focal_y,
            squash: shape.squash,
            lean_deg: shape.lean_deg,
            axis_x_px,
            axis_y_px: shape.axis_y_share * (f64::from(height) * 0.5),
            focal_err_px: focal_err_px.abs().max(1e-3),
            axis_err_px: axis_err_px.abs().max(1e-3),
            date_day,
        }
    }

    /// True when the stored numbers are finite and physically plausible.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.focal_x.is_finite()
            && self.focal_y.is_finite()
            && self.focal_x > 1.0
            && self.focal_y > 1.0
            && self.squash.is_finite()
            && self.squash > 0.2
            && self.squash < 5.0
            && self.lean_deg.is_finite()
            && self.lean_deg.abs() < 45.0
            && self.axis_x_px.is_finite()
            && self.axis_y_px.is_finite()
            && self.focal_err_px.is_finite()
            && self.focal_err_px >= 0.0
            && self.axis_err_px.is_finite()
            && self.axis_err_px >= 0.0
    }

    /// Returns a loose starting guess widened by 2% of focal scale and 10 px of axis.
    #[must_use]
    pub fn loose_guess(&self) -> Self {
        let f_ref = self.focal_x.abs().max(self.focal_y.abs());
        Self {
            focal_err_px: self.focal_err_px + f_ref * WIDEN_FOCAL_SHARE,
            axis_err_px: self.axis_err_px + WIDEN_AXIS_PX,
            ..*self
        }
    }
}

/// Recent lens entries stored for one camera fingerprint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RigCameraEntry {
    /// Fingerprint from [`fingerprint`], never a device name.
    pub fingerprint: String,
    /// Picture width in pixels.
    pub width: u32,
    /// Picture height in pixels.
    pub height: u32,
    /// Up to [`MAX_ENTRIES`] most recent entries (newest first).
    #[serde(default)]
    pub entries: Vec<CameraLens>,
}

/// Recent lens entries stored for one projector fingerprint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RigProjectorEntry {
    /// Fingerprint from [`fingerprint`], never a device name.
    pub fingerprint: String,
    /// Picture width in pixels.
    pub width: u32,
    /// Picture height in pixels.
    pub height: u32,
    /// Up to [`MAX_ENTRIES`] most recent entries (newest first).
    #[serde(default)]
    pub entries: Vec<ProjectorLens>,
}

/// Classification of how a new scan relates to a remembered lens entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LensChange {
    /// Shared lens parameters fit (and pose is unmoved if checked).
    Same,
    /// Lenses still match, but the projector or camera moved.
    Moved,
    /// All focal numbers scaled alike (zoom changed).
    ZoomChanged,
    /// Aspect ratio or lean changed (keystone or picture shape).
    ShapeChanged,
}

impl LensChange {
    /// Plain-English notice for the user, or `None` when nothing changed.
    #[must_use]
    pub const fn notice(self) -> Option<&'static str> {
        match self {
            Self::Same => None,
            Self::Moved => Some(MOVED_NOTICE),
            Self::ZoomChanged => Some(ZOOM_CHANGED_NOTICE),
            Self::ShapeChanged => Some(SHAPE_CHANGED_NOTICE),
        }
    }
}

/// Tests whether a remembered camera lens can be joined with a new estimate using the
/// chi-squared 1% threshold for 2 degrees of freedom (`focal_px`, `k1`).
#[must_use]
pub fn classify_camera_change(shared_chi2: f64, apart_chi2: f64) -> LensChange {
    let rise = shared_chi2 - apart_chi2;
    if rise.is_finite() && rise <= CHI2_1PCT_2DOF {
        LensChange::Same
    } else {
        LensChange::ZoomChanged
    }
}

/// Tests whether a remembered projector lens can be joined with a new estimate and classifies
/// what changed (zoom vs keystone/aspect vs pose move only).
#[must_use]
pub fn classify_projector_change(
    old: &ProjectorLens,
    new: &ProjectorLens,
    shared_chi2: f64,
    apart_chi2: f64,
    old_pose_misfit: Option<f64>,
) -> LensChange {
    let rise = shared_chi2 - apart_chi2;
    if rise.is_finite() && rise <= CHI2_1PCT_4DOF {
        return match old_pose_misfit {
            Some(m) if !m.is_finite() || m >= SAME_POSE_MAX_MISFIT => LensChange::Moved,
            _ => LensChange::Same,
        };
    }
    let rx = new.focal_x / old.focal_x.max(1e-6);
    let ry = new.focal_y / old.focal_y.max(1e-6);
    let squash_diff = (new.squash - old.squash).abs();
    let lean_diff = (new.lean_deg - old.lean_deg).abs();
    if squash_diff > 0.015 || lean_diff > 0.5 || (rx - ry).abs() > 0.015 {
        LensChange::ShapeChanged
    } else if (rx - 1.0).abs() > 0.01 && (ry - 1.0).abs() > 0.01 {
        LensChange::ZoomChanged
    } else {
        LensChange::ShapeChanged
    }
}

/// True when `old_pose_misfit` proves nothing moved so readings may be pooled directly.
#[must_use]
pub fn can_reuse_pose(old_pose_misfit: f64, change: LensChange) -> bool {
    change == LensChange::Same
        && old_pose_misfit.is_finite()
        && old_pose_misfit < SAME_POSE_MAX_MISFIT
}

/// Inverse-variance merge of two compatible numbers `(val, sigma)`.
fn merge_var(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let wa = 1.0 / a.1.max(1e-6).powi(2);
    let wb = 1.0 / b.1.max(1e-6).powi(2);
    let w = wa + wb;
    ((wa * a.0 + wb * b.0) / w, (1.0 / w).sqrt())
}

/// Joins two compatible [`CameraLens`] estimates by inverse variance.
#[must_use]
pub fn join_camera(old: &CameraLens, new: &CameraLens) -> CameraLens {
    let (focal_px, focal_err_px) = merge_var(
        (old.focal_px, old.focal_err_px),
        (new.focal_px, new.focal_err_px),
    );
    let (k1, k1_err) = merge_var((old.k1, old.k1_err), (new.k1, new.k1_err));
    CameraLens {
        focal_px,
        focal_err_px,
        k1,
        k1_err,
        date_day: new.date_day.max(old.date_day),
    }
}

/// Joins two compatible [`ProjectorLens`] estimates by inverse variance.
#[must_use]
pub fn join_projector(old: &ProjectorLens, new: &ProjectorLens) -> ProjectorLens {
    let (focal_x, fx_err) = merge_var(
        (old.focal_x, old.focal_err_px),
        (new.focal_x, new.focal_err_px),
    );
    let (focal_y, fy_err) = merge_var(
        (old.focal_y, old.focal_err_px),
        (new.focal_y, new.focal_err_px),
    );
    let (axis_x_px, ax_err) = merge_var(
        (old.axis_x_px, old.axis_err_px),
        (new.axis_x_px, new.axis_err_px),
    );
    let (axis_y_px, ay_err) = merge_var(
        (old.axis_y_px, old.axis_err_px),
        (new.axis_y_px, new.axis_err_px),
    );
    let (squash, _) = merge_var((old.squash, 0.01), (new.squash, 0.01));
    let (lean_deg, _) = merge_var((old.lean_deg, 0.5), (new.lean_deg, 0.5));
    ProjectorLens {
        focal_x,
        focal_y,
        squash,
        lean_deg,
        axis_x_px,
        axis_y_px,
        focal_err_px: fx_err.max(fy_err),
        axis_err_px: ax_err.max(ay_err),
        date_day: new.date_day.max(old.date_day),
    }
}

/// Persisted contents of `rig.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RigMemory {
    /// Format version (always [`VERSION`] when saved).
    pub version: u32,
    /// Remembered camera entries, keyed by fingerprint.
    #[serde(default)]
    pub cameras: Vec<RigCameraEntry>,
    /// Remembered projector entries, keyed by fingerprint.
    #[serde(default)]
    pub projectors: Vec<RigProjectorEntry>,
}

impl Default for RigMemory {
    fn default() -> Self {
        Self {
            version: VERSION,
            cameras: Vec::new(),
            projectors: Vec::new(),
        }
    }
}

impl RigMemory {
    /// Loads `rig.toml` from the default settings folder.
    #[must_use]
    pub fn load() -> Self {
        rig_path().map_or_else(Self::default, |p| Self::load_from(&p))
    }

    /// Loads from `path`. Missing files return empty defaults silently; broken or unknown-version
    /// files log one warning line and return empty defaults without panicking.
    #[must_use]
    pub fn load_from(path: &Path) -> Self {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Self::default(),
            Err(e) => {
                log::warn!("rig memory {} could not be read: {e}", path.display());
                return Self::default();
            }
        };
        let mut memory: Self = match toml::from_str(&text) {
            Ok(m) => m,
            Err(e) => {
                log::warn!(
                    "rig memory {} ignored (malformed TOML): {e}",
                    path.display()
                );
                return Self::default();
            }
        };
        if memory.version != VERSION {
            log::warn!(
                "rig memory {} ignored (version {}, expected {VERSION})",
                path.display(),
                memory.version
            );
            return Self::default();
        }
        memory.sanitize();
        memory
    }

    /// Saves to the default `rig.toml` path (logs on failure, never panics).
    pub fn save(&self) {
        if let Some(p) = rig_path() {
            if let Err(e) = self.save_to(&p) {
                log::warn!("cannot save rig memory to {}: {e}", p.display());
            }
        }
    }

    /// Atomically writes `rig.toml` to `path` (`temp -> sync_all -> rename`).
    ///
    /// # Errors
    /// Returns a human-readable error if serialization or file writing fails.
    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        crate::settings::write_whole(path, &text)
    }

    /// Deletes the default `rig.toml` file (**Forget what lumap learned about lenses**).
    ///
    /// # Errors
    /// Returns an error if the file exists and cannot be removed.
    pub fn forget() -> Result<bool, String> {
        let Some(path) = rig_path() else {
            return Ok(false);
        };
        Self::forget_at(&path)
    }

    /// Deletes `path` if it exists. Returns `Ok(true)` if removed, `Ok(false)` if already absent.
    ///
    /// # Errors
    /// Returns an error if the file exists and cannot be removed.
    pub fn forget_at(path: &Path) -> Result<bool, String> {
        match std::fs::remove_file(path) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(format!("cannot remove {}: {e}", path.display())),
        }
    }

    /// Removes invalid entries and enforces [`MAX_ENTRIES`] per device.
    fn sanitize(&mut self) {
        for cam in &mut self.cameras {
            cam.entries.retain(CameraLens::is_valid);
            cam.entries.truncate(MAX_ENTRIES);
        }
        self.cameras.retain(|c| !c.entries.is_empty());
        for proj in &mut self.projectors {
            proj.entries.retain(ProjectorLens::is_valid);
            proj.entries.truncate(MAX_ENTRIES);
        }
        self.projectors.retain(|p| !p.entries.is_empty());
    }

    /// Records a camera lens if `trusted_rung_one` is true and `lens` is valid.
    /// Keeps the last [`MAX_ENTRIES`] entries (newest first).
    pub fn record_camera(
        &mut self,
        device_id: &str,
        width: u32,
        height: u32,
        lens: CameraLens,
        trusted_rung_one: bool,
    ) -> bool {
        if !trusted_rung_one || !lens.is_valid() {
            return false;
        }
        let fp = fingerprint(device_id, width, height);
        if let Some(slot) = self.cameras.iter_mut().find(|c| c.fingerprint == fp) {
            slot.entries.insert(0, lens);
            slot.entries.truncate(MAX_ENTRIES);
        } else {
            self.cameras.push(RigCameraEntry {
                fingerprint: fp,
                width,
                height,
                entries: vec![lens],
            });
        }
        true
    }

    /// Records a projector lens if `trusted_rung_one` is true and `lens` is valid.
    /// Keeps the last [`MAX_ENTRIES`] entries (newest first).
    pub fn record_projector(
        &mut self,
        device_id: &str,
        width: u32,
        height: u32,
        lens: ProjectorLens,
        trusted_rung_one: bool,
    ) -> bool {
        if !trusted_rung_one || !lens.is_valid() {
            return false;
        }
        let fp = fingerprint(device_id, width, height);
        if let Some(slot) = self.projectors.iter_mut().find(|p| p.fingerprint == fp) {
            slot.entries.insert(0, lens);
            slot.entries.truncate(MAX_ENTRIES);
        } else {
            self.projectors.push(RigProjectorEntry {
                fingerprint: fp,
                width,
                height,
                entries: vec![lens],
            });
        }
        true
    }

    /// Most recent remembered lens for `(device_id, width, height)`.
    #[must_use]
    pub fn latest_camera(&self, device_id: &str, width: u32, height: u32) -> Option<&CameraLens> {
        self.camera_entries(device_id, width, height).first()
    }

    /// All remembered camera entries (newest first, at most [`MAX_ENTRIES`]).
    #[must_use]
    pub fn camera_entries(&self, device_id: &str, width: u32, height: u32) -> &[CameraLens] {
        let fp = fingerprint(device_id, width, height);
        self.cameras
            .iter()
            .find(|c| c.fingerprint == fp)
            .map_or(&[], |c| c.entries.as_slice())
    }

    /// Most recent remembered projector lens for `(device_id, width, height)`.
    #[must_use]
    pub fn latest_projector(
        &self,
        device_id: &str,
        width: u32,
        height: u32,
    ) -> Option<&ProjectorLens> {
        self.projector_entries(device_id, width, height).first()
    }

    /// All remembered projector entries (newest first, at most [`MAX_ENTRIES`]).
    #[must_use]
    pub fn projector_entries(&self, device_id: &str, width: u32, height: u32) -> &[ProjectorLens] {
        let fp = fingerprint(device_id, width, height);
        self.projectors
            .iter()
            .find(|p| p.fingerprint == fp)
            .map_or(&[], |p| p.entries.as_slice())
    }
}

#[cfg(test)]
#[path = "rig_tests.rs"]
mod tests;
