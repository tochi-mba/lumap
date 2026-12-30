//! Optional RGB camera backend fed by `lumap-kinect-bridge` (`LMCF` v1 frames over TCP).
//!
//! Microsoft's Kinect SDKs do not register Kinect v1/v2 RGB sensors as standard `DirectShow`
//! webcams. The bridge streams `LMCF` v1 RGBA frames alongside `LMDP` depth frames so `lumap`
//! can list `Kinect v1 Camera` / `Kinect v2 Camera` in the Camera dropdown, open them through
//! [`super::camera::CompositeCameraBackend`], preview them, aim them, and run room scans.

use super::camera::{camera_error, CameraInfo, CameraStream};
use super::kinect_probe::KinectModel;
use crate::{Frame, SourceError};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// Camera dropdown name for a Kinect v1 (Xbox 360) RGB sensor.
pub const KINECT_V1_CAMERA_NAME: &str = "Kinect v1 Camera";
/// Camera dropdown name for a Kinect v2 (Xbox One) RGB sensor.
pub const KINECT_V2_CAMERA_NAME: &str = "Kinect v2 Camera";
/// Four-byte magic identifying an `LMCF` v1 RGB frame payload.
pub const COLOR_MAGIC: [u8; 4] = *b"LMCF";
/// Byte length of the `LMCF` v1 header before RGBA pixels.
pub const COLOR_HEADER_BYTES: usize = 24;

const COLOR_PROTOCOL_VERSION: u16 = 1;
const MAX_COLOR_WIDTH: u32 = 1920;
const MAX_COLOR_HEIGHT: u32 = 1080;
const COLOR_FRESHNESS_SECS: u64 = 3;

/// Returns the canonical Camera dropdown name for `model`.
#[must_use]
pub const fn camera_name_for_model(model: KinectModel) -> &'static str {
    match model {
        KinectModel::V1 => KINECT_V1_CAMERA_NAME,
        KinectModel::V2 => KINECT_V2_CAMERA_NAME,
    }
}

/// Parses a Kinect camera name or `kinect://v1` / `kinect://v2` key into its [`KinectModel`].
#[must_use]
pub fn model_for_device(device: &str) -> Option<KinectModel> {
    let trimmed = device.trim();
    if trimmed.eq_ignore_ascii_case(KINECT_V1_CAMERA_NAME)
        || trimmed.eq_ignore_ascii_case("kinect://v1")
    {
        Some(KinectModel::V1)
    } else if trimmed.eq_ignore_ascii_case(KINECT_V2_CAMERA_NAME)
        || trimmed.eq_ignore_ascii_case("kinect://v2")
    {
        Some(KinectModel::V2)
    } else {
        None
    }
}

/// True when `device` refers to a Kinect RGB camera fed by `lumap-kinect-bridge`.
#[must_use]
pub fn is_kinect_bridge_camera(device: &str) -> bool {
    model_for_device(device).is_some()
}

/// Decodes a validated `LMCF` v1 RGBA frame payload from the bridge TCP stream.
#[must_use]
pub fn decode_color_frame(bytes: &[u8]) -> Option<(KinectModel, Frame)> {
    if bytes.len() < COLOR_HEADER_BYTES || bytes.get(..4)? != COLOR_MAGIC {
        return None;
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != COLOR_PROTOCOL_VERSION {
        return None;
    }
    let model = match bytes[6] {
        2 => KinectModel::V2,
        _ => KinectModel::V1,
    };
    let width = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    let height = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
    if width == 0 || height == 0 || width > MAX_COLOR_WIDTH || height > MAX_COLOR_HEIGHT {
        return None;
    }
    let px = (width as usize).checked_mul(height as usize)?;
    let rgba_len = px.checked_mul(4)?;
    let expected = COLOR_HEADER_BYTES.checked_add(rgba_len)?;
    if bytes.len() != expected {
        return None;
    }
    Some((
        model,
        Frame {
            width,
            height,
            rgba: bytes[COLOR_HEADER_BYTES..].to_vec(),
        },
    ))
}

/// Encodes an RGBA [`Frame`] as an `LMCF` v1 payload (for tests).
#[cfg(test)]
#[must_use]
pub fn encode_color_frame(model: KinectModel, ts_ms: u64, frame: &Frame) -> Vec<u8> {
    let mut out = Vec::with_capacity(COLOR_HEADER_BYTES + frame.rgba.len());
    out.extend_from_slice(&COLOR_MAGIC);
    out.extend_from_slice(&COLOR_PROTOCOL_VERSION.to_le_bytes());
    out.push(match model {
        KinectModel::V1 => 1,
        KinectModel::V2 => 2,
    });
    out.push(0);
    out.extend_from_slice(&frame.width.to_le_bytes());
    out.extend_from_slice(&frame.height.to_le_bytes());
    out.extend_from_slice(&ts_ms.to_le_bytes());
    out.extend_from_slice(&frame.rgba);
    out
}

#[derive(Default)]
struct ModelSlot {
    latest: Option<Arc<Frame>>,
    last_arrival: Option<Instant>,
}

#[derive(Default)]
struct KinectFeedState {
    available: Vec<KinectModel>,
    v1: ModelSlot,
    v2: ModelSlot,
}

impl KinectFeedState {
    fn slot_mut(&mut self, model: KinectModel) -> &mut ModelSlot {
        match model {
            KinectModel::V1 => &mut self.v1,
            KinectModel::V2 => &mut self.v2,
        }
    }

    fn slot(&self, model: KinectModel) -> &ModelSlot {
        match model {
            KinectModel::V1 => &self.v1,
            KinectModel::V2 => &self.v2,
        }
    }
}

struct KinectFeed {
    state: Mutex<KinectFeedState>,
    v1_seen: AtomicU64,
    v2_seen: AtomicU64,
    wanted_streams: AtomicUsize,
}

impl Default for KinectFeed {
    fn default() -> Self {
        Self {
            state: Mutex::new(KinectFeedState::default()),
            v1_seen: AtomicU64::new(0),
            v2_seen: AtomicU64::new(0),
            wanted_streams: AtomicUsize::new(0),
        }
    }
}

impl KinectFeed {
    fn seen_counter(&self, model: KinectModel) -> &AtomicU64 {
        match model {
            KinectModel::V1 => &self.v1_seen,
            KinectModel::V2 => &self.v2_seen,
        }
    }

    fn set_available(&self, models: &[KinectModel]) {
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        guard.available.clear();
        for &model in models {
            if !guard.available.contains(&model) {
                guard.available.push(model);
            }
        }
    }

    fn is_slot_connected(guard: &KinectFeedState, model: KinectModel) -> bool {
        let fresh = Duration::from_secs(COLOR_FRESHNESS_SECS);
        let listed = guard.available.contains(&model);
        let recently_seen = guard
            .slot(model)
            .last_arrival
            .is_some_and(|at| at.elapsed() <= fresh);
        listed || recently_seen
    }

    fn is_connected(&self, model: KinectModel) -> bool {
        let guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        Self::is_slot_connected(&guard, model)
    }

    fn available_infos(&self) -> Vec<CameraInfo> {
        let guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let mut out = Vec::new();
        for model in [KinectModel::V1, KinectModel::V2] {
            if Self::is_slot_connected(&guard, model) {
                let name = camera_name_for_model(model);
                out.push(CameraInfo::new(name, name));
            }
        }
        out
    }

    fn publish(&self, model: KinectModel, frame: Frame) {
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let slot = guard.slot_mut(model);
        slot.latest = Some(Arc::new(frame));
        slot.last_arrival = Some(Instant::now());
        drop(guard);
        self.seen_counter(model).fetch_add(1, Ordering::AcqRel);
    }

    fn clear_frames(&self) {
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        guard.v1 = ModelSlot::default();
        guard.v2 = ModelSlot::default();
    }

    fn latest(&self, model: KinectModel) -> Option<Arc<Frame>> {
        let guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        guard.slot(model).latest.clone()
    }
}

fn global_feed() -> &'static KinectFeed {
    static FEED: OnceLock<KinectFeed> = OnceLock::new();
    FEED.get_or_init(KinectFeed::default)
}

/// Updates the list of Kinect RGB cameras advertised in the system camera dropdown.
pub fn set_available_kinect_cameras(models: &[KinectModel]) {
    global_feed().set_available(models);
}

/// Returns [`CameraInfo`] entries for connected or recently streaming Kinect RGB cameras.
#[must_use]
pub fn available_kinect_camera_infos() -> Vec<CameraInfo> {
    global_feed().available_infos()
}

/// Publishes the newest decoded RGB frame for `model`.
pub fn publish_color_frame(model: KinectModel, frame: Frame) {
    global_feed().publish(model, frame);
}

/// Drops cached Kinect RGB frames when the bridge receiver stops.
pub fn clear_color_frames() {
    global_feed().clear_frames();
}

/// True while at least one live `KinectCameraStream` handle is open and not stopped.
#[must_use]
pub fn kinect_camera_wanted() -> bool {
    global_feed().wanted_streams.load(Ordering::Acquire) > 0
}

struct KinectCameraStream {
    feed: &'static KinectFeed,
    model: KinectModel,
    name: &'static str,
    stopped: Mutex<Option<String>>,
}

impl KinectCameraStream {
    fn new(feed: &'static KinectFeed, model: KinectModel) -> Self {
        feed.wanted_streams.fetch_add(1, Ordering::AcqRel);
        Self {
            feed,
            model,
            name: camera_name_for_model(model),
            stopped: Mutex::new(None),
        }
    }

    fn default_size(model: KinectModel) -> (u32, u32) {
        match model {
            KinectModel::V1 => (640, 480),
            KinectModel::V2 => (960, 540),
        }
    }
}

impl Drop for KinectCameraStream {
    fn drop(&mut self) {
        let already_stopped = self
            .stopped
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some();
        if !already_stopped {
            self.feed.wanted_streams.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

impl CameraStream for KinectCameraStream {
    fn latest(&self) -> Option<Arc<Frame>> {
        if self.error().is_some() {
            return None;
        }
        self.feed.latest(self.model)
    }

    fn frames_seen(&self) -> u64 {
        self.feed.seen_counter(self.model).load(Ordering::Acquire)
    }

    fn size(&self) -> (u32, u32) {
        self.feed
            .latest(self.model)
            .map_or_else(|| Self::default_size(self.model), |f| (f.width, f.height))
    }

    fn name(&self) -> &str {
        self.name
    }

    fn error(&self) -> Option<String> {
        self.stopped
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn stop(&self, why: &str) {
        let mut guard = self.stopped.lock().unwrap_or_else(PoisonError::into_inner);
        if guard.is_none() {
            *guard = Some(why.to_string());
            self.feed.wanted_streams.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

fn open_from_feed(
    feed: &'static KinectFeed,
    device: &str,
) -> Result<Arc<dyn CameraStream>, SourceError> {
    let model =
        model_for_device(device).ok_or_else(|| camera_error(device, "unknown Kinect camera"))?;
    if !feed.is_connected(model) {
        return Err(camera_error(device, "Kinect sensor is not connected"));
    }
    Ok(Arc::new(KinectCameraStream::new(feed, model)))
}

/// Opens a live stream handle for a Kinect RGB camera (`Kinect v1 Camera` / `Kinect v2 Camera`).
pub fn open_kinect_camera_stream(device: &str) -> Result<Arc<dyn CameraStream>, SourceError> {
    open_from_feed(global_feed(), device)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode_color_frame_roundtrip_and_bounds() {
        let frame = Frame {
            width: 2,
            height: 2,
            rgba: vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 10, 20, 30, 255,
            ],
        };
        let encoded = encode_color_frame(KinectModel::V2, 1234, &frame);
        let (model, decoded) = decode_color_frame(&encoded).unwrap();
        assert_eq!(model, KinectModel::V2);
        assert_eq!(decoded, frame);

        // Wrong magic, wrong version, truncated payload, oversized dimensions all return None.
        assert!(decode_color_frame(b"LMDP").is_none());
        let mut bad_ver = encoded.clone();
        bad_ver[4] = 2;
        assert!(decode_color_frame(&bad_ver).is_none());
        assert!(decode_color_frame(&encoded[..encoded.len() - 1]).is_none());
        let mut huge = vec![0u8; COLOR_HEADER_BYTES];
        huge[..4].copy_from_slice(&COLOR_MAGIC);
        huge[4..6].copy_from_slice(&1u16.to_le_bytes());
        huge[8..12].copy_from_slice(&4000u32.to_le_bytes());
        huge[12..16].copy_from_slice(&4000u32.to_le_bytes());
        assert!(decode_color_frame(&huge).is_none());
    }

    #[test]
    fn stream_delivers_published_frames_and_tracks_wanted_flag() {
        assert_eq!(model_for_device("Kinect v1 Camera"), Some(KinectModel::V1));
        assert_eq!(model_for_device("kinect://v2"), Some(KinectModel::V2));
        assert!(is_kinect_bridge_camera("KINECT V1 CAMERA"));
        assert!(!is_kinect_bridge_camera("Logitech C920"));

        let feed = Box::leak(Box::new(KinectFeed::default()));
        let stream = KinectCameraStream::new(feed, KinectModel::V1);
        assert_eq!(feed.wanted_streams.load(Ordering::Acquire), 1);
        assert_eq!(stream.size(), (640, 480));
        assert!(stream.latest().is_none());

        let frame = Frame::solid(4, 2, [12, 34, 56, 255]);
        feed.publish(KinectModel::V1, frame.clone());
        assert_eq!(stream.frames_seen(), 1);
        assert_eq!(stream.size(), (4, 2));
        assert_eq!(*stream.latest().unwrap(), frame);

        stream.stop("closed");
        assert_eq!(feed.wanted_streams.load(Ordering::Acquire), 0);
        assert!(stream.latest().is_none());
        assert_eq!(stream.error().as_deref(), Some("closed"));
        drop(stream);
        assert_eq!(feed.wanted_streams.load(Ordering::Acquire), 0);
    }

    #[test]
    fn open_from_feed_refuses_disconnected_and_allows_available_or_fresh() {
        let feed = Box::leak(Box::new(KinectFeed::default()));
        let err = match open_from_feed(feed, KINECT_V1_CAMERA_NAME) {
            Ok(_) => panic!("disconnected Kinect must fail to open"),
            Err(err) => err.to_string(),
        };
        assert!(err.contains("Kinect sensor is not connected"), "got: {err}");
        assert_eq!(feed.wanted_streams.load(Ordering::Acquire), 0);

        // Advertising V2 must not allow opening V1.
        feed.set_available(&[KinectModel::V2]);
        assert!(open_from_feed(feed, KINECT_V1_CAMERA_NAME).is_err());

        // Advertising V1 allows opening V1 even before the first frame arrives.
        let v2_stream = open_from_feed(feed, KINECT_V2_CAMERA_NAME).unwrap();
        assert_eq!(v2_stream.name(), KINECT_V2_CAMERA_NAME);
        assert_eq!(feed.wanted_streams.load(Ordering::Acquire), 1);

        // A freshly published frame also allows opening even when not listed in `available`.
        feed.set_available(&[]);
        feed.publish(KinectModel::V1, Frame::solid(2, 2, [0, 0, 0, 255]));
        let v1_stream = open_from_feed(feed, KINECT_V1_CAMERA_NAME).unwrap();
        assert_eq!(v1_stream.name(), KINECT_V1_CAMERA_NAME);
        assert_eq!(feed.wanted_streams.load(Ordering::Acquire), 2);
    }
}
