//! Bundled `ffmpeg` low-latency decoder for RTSP and HTTP network camera streams.
//!
//! A camera password reaches `ffmpeg` in the stream URL's userinfo (`scheme://user:pass@host`).
//! lumap checks that URL with the one camera URL parser first, so `ffmpeg` is only handed a URL
//! whose host is unambiguous and is the camera's. What `ffmpeg` then does when the camera answers
//! with a redirect (HTTP 30x, or an RTSP redirect) is `ffmpeg`'s own behaviour, and lumap does not
//! control it: `-reconnect` does not govern redirects, and not every `ffmpeg` build has an option
//! that forbids following them, so none is passed here. Unlike lumap's own HTTP readers, this path
//! is not promised never to follow a redirect.

use super::super::parse::Banner;
use super::super::reap;
use super::super::{lock, Slot};
use super::{
    classify_ffmpeg_failure, redact_url, CameraCredentials, MetadataEntry, NetCamStream,
    StreamTransport, MAX_DIM_PIXELS,
};
use crate::video::Tools;
use crate::Frame;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read};
use std::process::{ChildStdout, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

const FFMPEG_LOG_LINES: usize = 12;
pub(super) const FFMPEG_TIMEOUT_US: &str = "5000000";

/// Builds `ffmpeg` CLI arguments for decoding a network RTSP or HTTP stream to raw RGBA on stdout.
#[must_use]
pub fn build_ffmpeg_args(url: &str, rtsp_transport: Option<&str>, fps: Option<u32>) -> Vec<String> {
    let mut args: Vec<String> = [
        "-hide_banner",
        "-nostdin",
        "-nostats",
        "-loglevel",
        "info",
        "-fflags",
        "nobuffer",
        "-flags",
        "low_delay",
        "-analyzeduration",
        "1000000",
        "-probesize",
        "500000",
    ]
    .into_iter()
    .map(String::from)
    .collect();

    if let Some(transport) = rtsp_transport {
        args.extend([
            "-rtsp_transport".into(),
            transport.into(),
            "-timeout".into(),
            FFMPEG_TIMEOUT_US.into(),
        ]);
    } else {
        args.extend(["-rw_timeout".into(), FFMPEG_TIMEOUT_US.into()]);
    }
    args.extend(["-i".into(), url.to_string(), "-an".into(), "-sn".into()]);
    if let Some(fps) = fps {
        args.extend(["-r".into(), fps.to_string()]);
    }
    args.extend(["-pix_fmt", "rgba", "-f", "rawvideo", "-"].map(String::from));
    args
}

/// True when `ffmpeg` failed an RTSP TCP attempt with `461 Unsupported Transport` and should
/// retry over UDP.
pub(super) fn should_retry_rtsp_udp(err: &str) -> bool {
    let lower = err.to_ascii_lowercase();
    lower.contains("461") || lower.contains("unsupported transport")
}

#[allow(clippy::too_many_arguments)]
pub(super) fn start_ffmpeg_process(
    tools: &Tools,
    redacted_url: &str,
    launch_url: &str,
    transport: StreamTransport,
    rtsp_transport: Option<&str>,
    fps: Option<u32>,
    creds: Option<&CameraCredentials>,
    start_timeout: Duration,
) -> Result<Arc<NetCamStream>, String> {
    let args = build_ffmpeg_args(launch_url, rtsp_transport, fps);
    // The last ffmpeg of this camera may still be going: many cameras answer one stream at a
    // time, so it is let go first, here on the opener's thread and for a while at most.
    let name = redact_url(redacted_url);
    reap::wait_gone(&name, reap::GONE_WAIT);
    let mut child = crate::live_input::background(&tools.ffmpeg)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run {}: {e}", tools.ffmpeg.display()))?;

    let log_buf = Arc::new(Mutex::new(VecDeque::new()));
    let (size_tx, size_rx) = channel();
    let drain = child
        .stderr
        .take()
        .and_then(|stderr| spawn_ffmpeg_log_drain(stderr, Arc::clone(&log_buf), size_tx));

    let stdout = child.stdout.take();
    let answer = size_rx.recv_timeout(start_timeout);
    if let (Ok((w, h)), Some(stdout)) = (answer, stdout) {
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > MAX_DIM_PIXELS {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("invalid stream dimensions {w}x{h}"));
        }
        let slot = Arc::new(Slot::default());
        let stop = Arc::new(AtomicBool::new(false));
        let metadata = Arc::new(MetadataEntry::new(transport, Some((w, h))));

        let r_slot = Arc::clone(&slot);
        let r_stop = Arc::clone(&stop);
        let r_meta = Arc::clone(&metadata);
        let r_creds = creds.cloned();
        let _ = std::thread::Builder::new()
            .name("lumap-netcam-ffmpeg".into())
            .spawn(move || {
                read_ffmpeg_frames(
                    stdout,
                    (w, h),
                    &r_slot,
                    &r_stop,
                    &r_meta,
                    &log_buf,
                    r_creds.as_ref(),
                    drain,
                );
            });

        Ok(Arc::new(NetCamStream {
            name,
            initial_size: (w, h),
            slot,
            stop,
            child: Mutex::new(Some(Box::new(child))),
            socket: None,
            metadata,
        }))
    } else {
        let _ = child.kill();
        let _ = child.wait();
        if let Some(d) = drain {
            let _ = d.join();
        }
        if matches!(answer, Err(RecvTimeoutError::Timeout)) {
            Err(format!(
                "timed out waiting for stream from {}",
                redact_url(redacted_url)
            ))
        } else {
            Err(classify_ffmpeg_failure(&last_ffmpeg_words(&log_buf), creds))
        }
    }
}

fn spawn_ffmpeg_log_drain(
    stderr: std::process::ChildStderr,
    log_buf: Arc<Mutex<VecDeque<String>>>,
    size_tx: std::sync::mpsc::Sender<(u32, u32)>,
) -> Option<JoinHandle<()>> {
    std::thread::Builder::new()
        .name("lumap-netcam-log".into())
        .spawn(move || {
            let mut banner = Banner::default();
            let mut size_tx = Some(size_tx);
            let mut reader = BufReader::new(stderr);
            let mut buf = Vec::new();
            while reader.read_until(b'\n', &mut buf).is_ok_and(|n| n > 0) {
                let text = String::from_utf8_lossy(&buf).into_owned();
                buf.clear();
                for line in text.split(['\r', '\n']).map(str::trim) {
                    if line.is_empty() {
                        continue;
                    }
                    let mut log = lock(&log_buf);
                    if log.len() == FFMPEG_LOG_LINES {
                        log.pop_front();
                    }
                    log.push_back(line.to_string());
                    if let Some(size) = banner.feed(line) {
                        if let Some(tx) = size_tx.take() {
                            let _ = tx.send(size);
                        }
                    }
                }
            }
        })
        .ok()
}

fn last_ffmpeg_words(log_buf: &Mutex<VecDeque<String>>) -> String {
    let log = lock(log_buf);
    if log.is_empty() {
        return "ffmpeg produced no output".to_string();
    }
    let skip = log.len().saturating_sub(3);
    log.iter()
        .skip(skip)
        .cloned()
        .collect::<Vec<_>>()
        .join(" / ")
}

#[allow(clippy::too_many_arguments)]
fn read_ffmpeg_frames(
    mut out: ChildStdout,
    (width, height): (u32, u32),
    slot: &Slot,
    stop: &AtomicBool,
    metadata: &MetadataEntry,
    log_buf: &Mutex<VecDeque<String>>,
    creds: Option<&CameraCredentials>,
    drain: Option<JoinHandle<()>>,
) {
    let Some(bytes) = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
    else {
        slot.fail(format!("frame size {width}x{height} overflows buffer"));
        return;
    };
    let mut spare: Option<Arc<Frame>> = None;
    while !stop.load(Ordering::Acquire) {
        let mut rgba = spare
            .take()
            .and_then(|f| Arc::try_unwrap(f).ok())
            .filter(|f| f.rgba.len() == bytes)
            .map_or_else(|| vec![0; bytes], |f| f.rgba);
        if out.read_exact(&mut rgba).is_err() {
            break;
        }
        metadata.record_frame(width, height);
        spare = slot.publish(Arc::new(Frame {
            width,
            height,
            rgba,
        }));
    }
    if let Some(d) = drain {
        let _ = d.join();
    }
    if !stop.load(Ordering::Acquire) {
        let msg = classify_ffmpeg_failure(&last_ffmpeg_words(log_buf), creds);
        slot.fail(format!("network stream ended: {msg}"));
    }
}
