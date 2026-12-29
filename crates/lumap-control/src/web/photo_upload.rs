//! Reusable photo upload door (`POST /api/photo/upload`) shared by one-more-look,
//! phone-camera stills, and phone filming.
//!
//! Leaves the 64 KB JSON body limit on normal remote routes untouched. Enforces role checks
//! (`Full` and `Room`), same-origin checks, explicit `Content-Length` bounds, image magic-byte
//! validation (JPEG, PNG, WebP), and safe temp-file streaming with bounded inbox eviction.
//! Works over both HTTPS and plain LAN HTTP so a phone's native file/camera button works
//! without trusting a self-signed certificate.

use super::intake::Gate;
use super::roles::RemoteRole;
use super::routes::post_same_origin;
use super::{send_http_text_opt, RequestMeta, FORBIDDEN};
use crate::InputWake;
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// HTTP route path for raw photo uploads.
pub const UPLOAD_PATH: &str = "/api/photo/upload";

/// Maximum accepted photo upload size (16 MiB).
pub const MAX_PHOTO_UPLOAD_BYTES: usize = 16 * 1024 * 1024;

/// Maximum queued photos kept in memory before the oldest is dropped and removed from disk.
pub const MAX_INBOX_PHOTOS: usize = 32;

/// Maximum accepted photo uploads per sender within [`UPLOAD_WINDOW_SECS`].
pub const MAX_UPLOADS_PER_WINDOW: usize = 12;

/// Sliding rate-limit window (seconds) for phone photo uploads.
pub const UPLOAD_WINDOW_SECS: u64 = 60;

/// Maximum header length for `X-Lumap-Photo-Tag`.
const MAX_TAG_LEN: usize = 64;

/// Maximum sanitized filename length.
const MAX_FILENAME_LEN: usize = 128;

/// Chunk size used when streaming uploads to disk.
const STREAM_BUF_LEN: usize = 64 * 1024;

static NEXT_PHOTO_ID: AtomicU64 = AtomicU64::new(1);

fn next_photo_id() -> String {
    format!("photo-{}", NEXT_PHOTO_ID.fetch_add(1, Ordering::Relaxed))
}

fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Which feature asked for the uploaded photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PhotoPurpose {
    /// One extra look requested after a room scan.
    NextLook,
    /// Numbered or still frame from a phone acting as the scan camera.
    Scan,
    /// Clip still or snapshot from phone filming.
    Film,
    /// Generic live camera frame from a phone.
    Camera,
    /// Photo flicked from a phone onto a wall surface (`media-flick-it-at-the-wall`).
    Flick,
    /// Unspecified upload purpose.
    #[default]
    General,
}

impl PhotoPurpose {
    /// Parses the `X-Lumap-Photo-Purpose` header value.
    #[must_use]
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "next_look" | "next-look" | "nextlook" => Self::NextLook,
            "scan" => Self::Scan,
            "film" => Self::Film,
            "camera" => Self::Camera,
            "flick" | "wall_throw" | "throw" => Self::Flick,
            _ => Self::General,
        }
    }

    /// Wire slug returned in the JSON upload acknowledgement.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::NextLook => "next_look",
            Self::Scan => "scan",
            Self::Film => "film",
            Self::Camera => "camera",
            Self::Flick => "flick",
            Self::General => "general",
        }
    }
}

/// Supported image formats verified from magic bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhotoFormat {
    /// JPEG (`FF D8 FF`).
    Jpeg,
    /// PNG (`89 50 4E 47 0D 0A 1A 0A`).
    Png,
    /// WebP (`RIFF....WEBP`).
    Webp,
}

impl PhotoFormat {
    /// Canonical MIME type for the detected image format.
    #[must_use]
    pub const fn mime(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
        }
    }

    /// File extension without leading dot.
    #[must_use]
    pub const fn ext(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Webp => "webp",
        }
    }
}

/// Metadata for a validated photo stored on disk by the upload door.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadedPhoto {
    /// Unique identifier (`photo-1`, `photo-2`, ...).
    pub id: String,
    /// Purpose declared by the uploader.
    pub purpose: PhotoPurpose,
    /// Optional caller tag (for example a scan pattern index).
    pub tag: Option<String>,
    /// Optional caller sequence number.
    pub seq: Option<u64>,
    /// Sanitized original filename, if supplied.
    pub filename: String,
    /// Detected image format.
    pub format: PhotoFormat,
    /// Exact byte length written to `path`.
    pub bytes: usize,
    /// Path to the validated temporary image file.
    pub path: PathBuf,
    /// Upload timestamp in seconds since Unix epoch.
    pub received_secs: u64,
}

/// Bounded queue holding recently uploaded photos until the app drains them, plus the
/// per-sender sliding-window rate limiter enforcing [`MAX_UPLOADS_PER_WINDOW`] per minute.
#[derive(Debug, Default)]
pub struct PhotoUploadInbox {
    items: Mutex<VecDeque<UploadedPhoto>>,
    limiter: Mutex<PhotoRateLimiter>,
}

impl PhotoUploadInbox {
    /// Returns `true` and records an upload when `sender` is under [`MAX_UPLOADS_PER_WINDOW`]
    /// within the last [`UPLOAD_WINDOW_SECS`] seconds.
    pub fn allow_upload(&self, sender: &str, now_secs: u64) -> bool {
        self.limiter
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .allow(sender, now_secs)
    }

    /// Appends a photo, removing the oldest temp file if the queue exceeds [`MAX_INBOX_PHOTOS`].
    pub fn push(&self, photo: UploadedPhoto) {
        let mut guard = self.items.lock().unwrap_or_else(PoisonError::into_inner);
        while guard.len() >= MAX_INBOX_PHOTOS {
            if let Some(old) = guard.pop_front() {
                let _ = std::fs::remove_file(&old.path);
            }
        }
        guard.push_back(photo);
    }

    /// Drains all queued uploaded photos in FIFO order.
    #[must_use]
    pub fn drain(&self) -> Vec<UploadedPhoto> {
        let mut guard = self.items.lock().unwrap_or_else(PoisonError::into_inner);
        guard.drain(..).collect()
    }

    /// Number of photos currently waiting to be drained.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// True when no uploaded photos are waiting.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Drop for PhotoUploadInbox {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.items.lock() {
            for item in guard.drain(..) {
                let _ = std::fs::remove_file(&item.path);
            }
        }
    }
}

/// HTTP response produced by the photo upload validator and streamer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhotoUploadReply {
    /// HTTP status code (`200`, `400`, `401`, `403`, `413`, `415`, or `500`).
    pub status: u16,
    /// Response MIME type.
    pub mime: &'static str,
    /// JSON response body.
    pub body: String,
}

fn json_error(status: u16, message: &str) -> PhotoUploadReply {
    PhotoUploadReply {
        status,
        mime: "application/json",
        body: serde_json::json!({ "error": message }).to_string(),
    }
}

/// Role check for the photo upload door (`Full` and `Room` only).
#[must_use]
pub const fn role_may_upload(role: RemoteRole) -> bool {
    matches!(role, RemoteRole::Full | RemoteRole::Room)
}

/// Role check for flicking a photo at a wall: `Full` and `Room` always; `Guest` only when the
/// host enabled `"Guests, with my OK"`. `Show` and `Game` links may never flick photos.
#[must_use]
pub const fn role_may_flick(role: RemoteRole, guests_allowed: bool) -> bool {
    matches!(role, RemoteRole::Full | RemoteRole::Room)
        || (guests_allowed && matches!(role, RemoteRole::Guest))
}

/// Whether a photo uploaded by `role` must wait for host approval before appearing on a wall.
#[must_use]
pub const fn needs_host_approval(role: RemoteRole) -> bool {
    matches!(role, RemoteRole::Guest)
}

/// Bounded sliding-window rate limiter guarding phone photo uploads against floods.
#[derive(Debug, Default)]
pub struct PhotoRateLimiter {
    recent: std::collections::HashMap<String, VecDeque<u64>>,
}

impl PhotoRateLimiter {
    /// Returns `true` and records the upload if `sender` is under [`MAX_UPLOADS_PER_WINDOW`]
    /// within the last [`UPLOAD_WINDOW_SECS`] seconds; prunes expired entries automatically.
    pub fn allow(&mut self, sender: &str, now_secs: u64) -> bool {
        let cutoff = now_secs.saturating_sub(UPLOAD_WINDOW_SECS);
        self.recent.retain(|_, q| {
            while q.front().is_some_and(|&t| t <= cutoff) {
                q.pop_front();
            }
            !q.is_empty()
        });
        let q = self.recent.entry(sender.to_string()).or_default();
        if q.len() >= MAX_UPLOADS_PER_WINDOW {
            return false;
        }
        q.push_back(now_secs);
        true
    }
}

/// Checks whether the declared `Content-Type` header is acceptable for raw photo uploads.
/// Magic bytes are always checked separately regardless of header value.
#[must_use]
pub fn content_type_allowed(content_type: Option<&str>) -> bool {
    let Some(raw) = content_type else {
        return true;
    };
    let mime = raw
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    matches!(
        mime.as_str(),
        "" | "image/jpeg" | "image/jpg" | "image/png" | "image/webp" | "application/octet-stream"
    )
}

/// Detects JPEG, PNG, or WebP format strictly from leading magic bytes.
#[must_use]
pub fn sniff_image_format(head: &[u8]) -> Option<PhotoFormat> {
    if head.len() >= 3 && head[0] == 0xFF && head[1] == 0xD8 && head[2] == 0xFF {
        return Some(PhotoFormat::Jpeg);
    }
    if head.len() >= 8 && head[..8] == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
        return Some(PhotoFormat::Png);
    }
    if head.len() >= 12 && &head[0..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        return Some(PhotoFormat::Webp);
    }
    None
}

/// Sanitizes an optional upload tag (keeps ASCII alphanumeric, `-`, `_`, capped at 64 chars).
#[must_use]
pub fn sanitize_tag(raw: &str) -> Option<String> {
    let clean: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(MAX_TAG_LEN)
        .collect();
    (!clean.is_empty()).then_some(clean)
}

/// Sanitizes an optional upload filename to a safe ASCII basename.
#[must_use]
pub fn sanitize_filename(raw: &str, fallback_ext: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("").trim();
    let cleaned: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == '.')
        .take(MAX_FILENAME_LEN)
        .collect();
    let trimmed = cleaned.trim_matches('.');
    if trimmed.is_empty() {
        format!("photo.{fallback_ext}")
    } else {
        trimmed.to_string()
    }
}

/// Metadata headers passed into [`accept_stream`].
#[derive(Debug, Clone, Default)]
pub struct PhotoHeaders<'a> {
    /// Declared `Content-Type` header.
    pub content_type: Option<&'a str>,
    /// Optional `X-Lumap-Photo-Purpose` header.
    pub purpose: Option<&'a str>,
    /// Optional `X-Lumap-Photo-Tag` header.
    pub tag: Option<&'a str>,
    /// Optional `X-Lumap-Photo-Filename` header.
    pub filename: Option<&'a str>,
    /// Optional `X-Lumap-Photo-Seq` header.
    pub seq: Option<&'a str>,
}

/// Validates and streams a photo upload from `reader` into a temp file.
#[must_use]
pub fn accept_stream(
    role: RemoteRole,
    headers: &PhotoHeaders<'_>,
    declared_len: Option<usize>,
    reader: &mut dyn Read,
) -> (PhotoUploadReply, Option<UploadedPhoto>) {
    accept_stream_to(
        role,
        headers,
        declared_len,
        reader,
        &std::env::temp_dir().join("lumap-photo-uploads"),
    )
}

/// Same as [`accept_stream`], writing validated files under `dir`.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn accept_stream_to(
    role: RemoteRole,
    headers: &PhotoHeaders<'_>,
    declared_len: Option<usize>,
    reader: &mut dyn Read,
    dir: &std::path::Path,
) -> (PhotoUploadReply, Option<UploadedPhoto>) {
    if !role_may_upload(role) {
        return (json_error(403, "this link is not allowed to do that"), None);
    }
    if !content_type_allowed(headers.content_type) {
        return (
            json_error(
                415,
                "That is not a photo lumap can show (use JPEG, PNG, or WebP).",
            ),
            None,
        );
    }
    let Some(size) = declared_len.filter(|n| *n > 0 && *n <= MAX_PHOTO_UPLOAD_BYTES) else {
        return (
            json_error(
                413,
                "That photo is too big (must be between 1 byte and 16 MB with Content-Length set).",
            ),
            None,
        );
    };

    let mut head = [0u8; 16];
    let head_want = size.min(head.len());
    if let Err(err) = reader.read_exact(&mut head[..head_want]) {
        return (
            json_error(400, &format!("Could not read photo header: {err}")),
            None,
        );
    }
    let Some(format) = sniff_image_format(&head[..head_want]) else {
        return (
            json_error(
                415,
                "That is not a photo lumap can show (use JPEG, PNG, or WebP).",
            ),
            None,
        );
    };

    if let Err(err) = std::fs::create_dir_all(dir) {
        return (
            json_error(500, &format!("Could not prepare photo folder: {err}")),
            None,
        );
    }
    let purpose = headers
        .purpose
        .map_or(PhotoPurpose::General, PhotoPurpose::parse);

    let tag = headers.tag.and_then(sanitize_tag);
    let seq = headers.seq.and_then(|s| s.trim().parse::<u64>().ok());
    let filename = sanitize_filename(headers.filename.unwrap_or(""), format.ext());
    // A name of its own: another lumap's upload, or one kept from an earlier run, is never
    // truncated by this one ([`super::cast::create_fresh`]).
    let (id, path, mut file) = match super::cast::create_fresh(dir, &filename, next_photo_id) {
        Ok(fresh) => fresh,
        Err(err) => {
            return (
                json_error(500, &format!("Could not save uploaded photo: {err}")),
                None,
            );
        }
    };
    if let Err(err) = file.write_all(&head[..head_want]) {
        drop(file);
        let _ = std::fs::remove_file(&path);
        return (
            json_error(500, &format!("Could not write photo header: {err}")),
            None,
        );
    }

    let mut written = head_want;
    let mut buf = vec![0u8; STREAM_BUF_LEN];
    while written < size {
        let remain = size - written;
        let to_read = remain.min(buf.len());
        match reader.read(&mut buf[..to_read]) {
            Ok(0) => {
                drop(file);
                let _ = std::fs::remove_file(&path);
                return (json_error(400, "Incomplete photo upload."), None);
            }
            Ok(n) => {
                if written + n > MAX_PHOTO_UPLOAD_BYTES {
                    drop(file);
                    let _ = std::fs::remove_file(&path);
                    return (json_error(413, "Photo exceeded the 16 MB limit."), None);
                }
                if let Err(err) = file.write_all(&buf[..n]) {
                    drop(file);
                    let _ = std::fs::remove_file(&path);
                    return (
                        json_error(500, &format!("Could not write photo data: {err}")),
                        None,
                    );
                }
                written += n;
            }
            Err(err) => {
                drop(file);
                let _ = std::fs::remove_file(&path);
                return (
                    json_error(400, &format!("Photo upload interrupted: {err}")),
                    None,
                );
            }
        }
    }
    if let Err(err) = file.flush() {
        drop(file);
        let _ = std::fs::remove_file(&path);
        return (
            json_error(500, &format!("Could not finish writing photo: {err}")),
            None,
        );
    }

    let mut reply_json = serde_json::json!({
        "ok": true,
        "id": id,
        "purpose": purpose.slug(),
        "mime": format.mime(),
        "bytes": written,
    });
    if let Some(t) = &tag {
        reply_json["tag"] = serde_json::Value::String(t.clone());
    }
    if let Some(s) = seq {
        reply_json["seq"] = serde_json::Value::Number(s.into());
    }
    let photo = UploadedPhoto {
        id,
        purpose,
        tag,
        seq,
        filename,
        format,
        bytes: written,
        path,
        received_secs: unix_secs(),
    };
    (
        PhotoUploadReply {
            status: 200,
            mime: "application/json",
            body: reply_json.to_string(),
        },
        Some(photo),
    )
}

/// Handles `POST /api/photo/upload` inside the live HTTP server.
pub(super) fn handle_http(
    mut request: tiny_http::Request,
    gate: &Gate,
    wake: &InputWake,
    inbox: &PhotoUploadInbox,
    meta: &RequestMeta,
    role: Option<RemoteRole>,
) {
    let peer_addr = request.remote_addr().copied();
    let Some(role) = role else {
        gate.close_upload(peer_addr);
        send_http_text_opt(
            request,
            401,
            "application/json",
            r#"{"error":"authentication required"}"#.into(),
            None,
            true,
        );
        return;
    };
    if !post_same_origin(&meta.method, meta.header("Origin"), meta.header("Host")) {
        gate.close_upload(peer_addr);
        send_http_text_opt(
            request,
            403,
            "application/json",
            FORBIDDEN.into(),
            None,
            true,
        );
        return;
    }
    if !role_may_upload(role) {
        gate.close_upload(peer_addr);
        send_http_text_opt(
            request,
            403,
            "application/json",
            FORBIDDEN.into(),
            None,
            true,
        );
        return;
    }
    let sender = peer_addr.map_or_else(|| "unknown".to_string(), |a| a.ip().to_string());
    if !inbox.allow_upload(&sender, unix_secs()) {
        gate.close_upload(peer_addr);
        send_http_text_opt(
            request,
            429,
            "application/json",
            serde_json::json!({
                "error": "Too many photo uploads. Wait a minute before sending another."
            })
            .to_string(),
            None,
            true,
        );
        return;
    }
    if !gate.begin_upload(peer_addr) {
        gate.close_upload(peer_addr);
        send_http_text_opt(
            request,
            503,
            "application/json",
            super::intake::UPLOADS_BUSY.into(),
            None,
            true,
        );
        return;
    }
    let headers = PhotoHeaders {
        content_type: meta.header("Content-Type"),
        purpose: meta.header("X-Lumap-Photo-Purpose"),
        tag: meta.header("X-Lumap-Photo-Tag"),
        filename: meta.header("X-Lumap-Photo-Filename"),
        seq: meta.header("X-Lumap-Photo-Seq"),
    };
    let declared_len = request.body_length();
    let (reply, uploaded) = accept_stream(role, &headers, declared_len, request.as_reader());
    if !gate.complete(&request) {
        if let Some(photo) = uploaded {
            let _ = std::fs::remove_file(&photo.path);
        }
        gate.drop_addr(peer_addr);
        return;
    }
    if let Some(photo) = uploaded {
        inbox.push(photo);
        wake.notify();
    }
    send_http_text_opt(
        request,
        reply.status,
        reply.mime,
        reply.body,
        None,
        reply.status != 200,
    );
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const MIN_JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F'];
    const MIN_PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];
    const MIN_WEBP: &[u8] = b"RIFF\x10\x00\x00\x00WEBPVP8 ";

    #[test]
    fn magic_byte_sniffing_accepts_jpeg_png_webp_only() {
        assert_eq!(sniff_image_format(MIN_JPEG), Some(PhotoFormat::Jpeg));
        assert_eq!(sniff_image_format(MIN_PNG), Some(PhotoFormat::Png));
        assert_eq!(sniff_image_format(MIN_WEBP), Some(PhotoFormat::Webp));
        assert_eq!(sniff_image_format(b"not an image file"), None);
        assert_eq!(sniff_image_format(&[0xFF, 0xD8]), None);
    }

    #[test]
    fn sanitizers_strip_paths_and_unsafe_chars() {
        assert_eq!(sanitize_tag("pat_04-a!@#"), Some("pat_04-a".into()));
        assert_eq!(sanitize_tag("   !!!   "), None);
        assert_eq!(
            sanitize_filename("../../evil/one look.JPG", "jpg"),
            "onelook.JPG"
        );
        assert_eq!(sanitize_filename("...", "png"), "photo.png");
    }

    #[test]
    fn accept_stream_enforces_role_size_type_and_magic_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let headers = PhotoHeaders {
            content_type: Some("image/jpeg"),
            purpose: Some("next_look"),
            tag: Some("shot-1"),
            filename: Some("look.jpg"),
            seq: Some("3"),
        };

        // Guest role is refused.
        let mut r = Cursor::new(MIN_JPEG);
        let (rep, item) = accept_stream_to(
            RemoteRole::Guest,
            &headers,
            Some(MIN_JPEG.len()),
            &mut r,
            dir.path(),
        );
        assert_eq!(rep.status, 403);
        assert!(item.is_none());

        // Missing or oversized Content-Length is refused with 413.
        let mut r = Cursor::new(MIN_JPEG);
        let (rep, item) = accept_stream_to(RemoteRole::Full, &headers, None, &mut r, dir.path());
        assert_eq!(rep.status, 413);
        assert!(item.is_none());
        let mut r = Cursor::new(MIN_JPEG);
        let (rep, item) = accept_stream_to(
            RemoteRole::Full,
            &headers,
            Some(MAX_PHOTO_UPLOAD_BYTES + 1),
            &mut r,
            dir.path(),
        );
        assert_eq!(rep.status, 413);
        assert!(item.is_none());

        // Spoofed Content-Type with bad magic bytes is refused with 415.
        let bad = b"<html>nope</html>";
        let mut r = Cursor::new(bad);
        let (rep, item) = accept_stream_to(
            RemoteRole::Room,
            &headers,
            Some(bad.len()),
            &mut r,
            dir.path(),
        );
        assert_eq!(rep.status, 415);
        assert!(item.is_none());

        // Truncated upload returns 400 and cleans up partial file.
        let mut r = Cursor::new(MIN_JPEG);
        let (rep, item) = accept_stream_to(
            RemoteRole::Full,
            &headers,
            Some(MIN_JPEG.len() + 20),
            &mut r,
            dir.path(),
        );
        assert_eq!(rep.status, 400);
        assert!(item.is_none());

        // Valid upload over plain bytes succeeds and persists exact content.
        let mut r = Cursor::new(MIN_JPEG);
        let (rep, item) = accept_stream_to(
            RemoteRole::Room,
            &headers,
            Some(MIN_JPEG.len()),
            &mut r,
            dir.path(),
        );
        assert_eq!(rep.status, 200);
        let photo = item.unwrap();
        assert_eq!(photo.purpose, PhotoPurpose::NextLook);
        assert_eq!(photo.format, PhotoFormat::Jpeg);
        assert_eq!(photo.tag.as_deref(), Some("shot-1"));
        assert_eq!(photo.seq, Some(3));
        assert_eq!(std::fs::read(&photo.path).unwrap(), MIN_JPEG);
        let _ = std::fs::remove_file(&photo.path);
    }

    #[test]
    fn http_upload_door_works_over_plain_http_above_64kb() {
        let server = super::super::RemoteServer::bind(0).unwrap();
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], server.addr().port()));
        let mut payload = Vec::with_capacity(96 * 1024);
        payload.extend_from_slice(MIN_JPEG);
        payload.resize(96 * 1024, 0xAB);

        let mut stream = std::net::TcpStream::connect(addr).unwrap();
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        write!(
            stream,
            "POST {UPLOAD_PATH} HTTP/1.1\r\n\
             Host: {addr}\r\n\
             Authorization: Bearer {}\r\n\
             Content-Type: image/jpeg\r\n\
             X-Lumap-Photo-Purpose: next_look\r\n\
             X-Lumap-Photo-Filename: phone-look.jpg\r\n\
             Content-Length: {}\r\n\
             Connection: close\r\n\r\n",
            server.token(),
            payload.len()
        )
        .unwrap();
        stream.write_all(&payload).unwrap();

        let mut resp = String::new();
        stream.read_to_string(&mut resp).unwrap();
        assert!(resp.starts_with("HTTP/1.1 200"), "{resp}");
        let drained = server.drain_photos();
        assert_eq!(drained.len(), 1);
        assert_eq!(drained[0].purpose, PhotoPurpose::NextLook);
        assert_eq!(drained[0].bytes, payload.len());
        let _ = std::fs::remove_file(&drained[0].path);
    }

    #[test]
    fn flick_purpose_and_guest_approval_policy() {
        assert_eq!(PhotoPurpose::parse("flick"), PhotoPurpose::Flick);
        assert_eq!(PhotoPurpose::parse("wall_throw"), PhotoPurpose::Flick);
        assert_eq!(PhotoPurpose::parse("throw"), PhotoPurpose::Flick);
        assert_eq!(PhotoPurpose::Flick.slug(), "flick");

        assert!(role_may_flick(RemoteRole::Full, false));
        assert!(role_may_flick(RemoteRole::Room, false));
        assert!(!role_may_flick(RemoteRole::Guest, false));
        assert!(role_may_flick(RemoteRole::Guest, true));
        assert!(!role_may_flick(RemoteRole::Show, true));
        assert!(!role_may_flick(RemoteRole::Game, true));
        assert!(needs_host_approval(RemoteRole::Guest));
        assert!(!needs_host_approval(RemoteRole::Room));
        assert!(!needs_host_approval(RemoteRole::Full));

        let dir = tempfile::tempdir().unwrap();
        let headers = PhotoHeaders {
            content_type: Some("image/jpeg"),
            purpose: Some("flick"),
            filename: Some("shelf.jpg"),
            ..PhotoHeaders::default()
        };
        let mut r = Cursor::new(MIN_JPEG);
        let (rep, item) = accept_stream_to(
            RemoteRole::Room,
            &headers,
            Some(MIN_JPEG.len()),
            &mut r,
            dir.path(),
        );
        assert_eq!(rep.status, 200);
        let photo = item.unwrap();
        assert_eq!(photo.purpose, PhotoPurpose::Flick);
        let _ = std::fs::remove_file(&photo.path);
    }

    #[test]
    fn inbox_evicts_oldest_and_deletes_temp_file_past_cap() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = PhotoUploadInbox::default();
        let mut paths = Vec::new();
        for i in 0..(MAX_INBOX_PHOTOS + 3) {
            let path = dir.path().join(format!("p-{i}.jpg"));
            std::fs::write(&path, MIN_JPEG).unwrap();
            paths.push(path.clone());
            inbox.push(UploadedPhoto {
                id: format!("photo-{i}"),
                purpose: PhotoPurpose::Flick,
                tag: None,
                seq: Some(i as u64),
                filename: format!("p-{i}.jpg"),
                format: PhotoFormat::Jpeg,
                bytes: MIN_JPEG.len(),
                path,
                received_secs: i as u64,
            });
        }
        assert_eq!(inbox.len(), MAX_INBOX_PHOTOS);
        for old in &paths[..3] {
            assert!(!old.exists(), "evicted temp file must be removed: {old:?}");
        }
        let drained = inbox.drain();
        assert_eq!(drained.len(), MAX_INBOX_PHOTOS);
        assert_eq!(drained[0].seq, Some(3));
        assert!(inbox.is_empty());
    }

    #[test]
    fn rate_limiter_bounds_bursts_and_recovers_after_window() {
        let mut lim = PhotoRateLimiter::default();
        for _ in 0..MAX_UPLOADS_PER_WINDOW {
            assert!(lim.allow("phone-a", 100));
        }
        assert!(!lim.allow("phone-a", 105));
        assert!(lim.allow("phone-b", 105), "separate sender stays allowed");
        assert!(lim.allow("phone-a", 100 + UPLOAD_WINDOW_SECS));
    }

    fn send_photo_http(
        addr: std::net::SocketAddr,
        token: Option<&str>,
        declared_len: usize,
        body: &[u8],
    ) -> (u16, String) {
        let mut stream = std::net::TcpStream::connect(addr).unwrap();
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let auth = token.map_or_else(String::new, |t| format!("Authorization: Bearer {t}\r\n"));
        write!(
            stream,
            "POST {UPLOAD_PATH} HTTP/1.1\r\n\
             Host: {addr}\r\n\
             {auth}\
             Content-Type: image/jpeg\r\n\
             X-Lumap-Photo-Purpose: flick\r\n\
             Content-Length: {declared_len}\r\n\
             Connection: close\r\n\r\n"
        )
        .unwrap();
        let _ = stream.write_all(body);
        let mut resp = String::new();
        let _ = stream.read_to_string(&mut resp);
        let status = resp
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        (status, resp)
    }

    #[test]
    fn http_upload_door_refuses_bad_file_oversized_and_scoped_tokens() {
        let server = super::super::RemoteServer::bind(0).unwrap();
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], server.addr().port()));

        // Missing token -> 401.
        assert_eq!(send_photo_http(addr, None, MIN_JPEG.len(), MIN_JPEG).0, 401);

        // Scoped roles that may not send -> 403.
        for role in [RemoteRole::Show, RemoteRole::Guest, RemoteRole::Game] {
            let tok = server.role_token(role);
            assert_eq!(
                send_photo_http(addr, Some(&tok), MIN_JPEG.len(), MIN_JPEG).0,
                403,
                "{role:?} must be refused"
            );
        }

        // Not a picture (spoofed JPEG Content-Type) -> 415 with plain phone message.
        let room_tok = server.role_token(RemoteRole::Room);
        let fake = b"definitely not a jpeg photo";
        let (st_fake, body_fake) = send_photo_http(addr, Some(&room_tok), fake.len(), fake);
        assert_eq!(st_fake, 415, "{body_fake}");
        assert!(body_fake.contains("That is not a photo lumap can show"));

        // Too big (Content-Length above 16 MiB) -> 413 with plain phone message.
        let (st_big, body_big) =
            send_photo_http(addr, Some(&room_tok), MAX_PHOTO_UPLOAD_BYTES + 1, &[]);
        assert_eq!(st_big, 413, "{body_big}");
        assert!(body_big.contains("That photo is too big"));

        // No refused upload entered the inbox.
        assert!(server.drain_photos().is_empty());

        // Valid Room flick upload still lands cleanly.
        let (st_ok, body_ok) = send_photo_http(addr, Some(&room_tok), MIN_JPEG.len(), MIN_JPEG);
        assert_eq!(st_ok, 200, "{body_ok}");
        let drained = server.drain_photos();
        assert_eq!(drained.len(), 1);
        assert_eq!(drained[0].purpose, PhotoPurpose::Flick);
        let _ = std::fs::remove_file(&drained[0].path);
    }

    #[test]
    fn http_upload_door_rate_limits_sender_with_429() {
        let server = super::super::RemoteServer::bind(0).unwrap();
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], server.addr().port()));
        let room_tok = server.role_token(RemoteRole::Room);

        for i in 0..MAX_UPLOADS_PER_WINDOW {
            let (st, body) = send_photo_http(addr, Some(&room_tok), MIN_JPEG.len(), MIN_JPEG);
            assert_eq!(st, 200, "upload {i} should pass: {body}");
        }
        let (st_limited, body_limited) =
            send_photo_http(addr, Some(&room_tok), MIN_JPEG.len(), MIN_JPEG);
        assert_eq!(st_limited, 429, "{body_limited}");
        assert!(body_limited.contains("Too many photo uploads"));

        for photo in server.drain_photos() {
            let _ = std::fs::remove_file(&photo.path);
        }
    }
}
