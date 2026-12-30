//! Bundled `ffmpeg` low-latency decoder for RTSP and HTTP network camera streams.
//!
//! For `http://` and `https://` streams with credentials, lumap routes `ffmpeg` through a small
//! loopback proxy (`HttpAuthProxy` / `HttpsAuthProxy`) authenticated with a per-stream token, so
//! the camera's password stays off `ffmpeg`'s command line and `3xx` redirects are refused. For
//! `https://`, `HttpsAuthProxy` pins certificates against the caller's `scope`.
//!
//! For `rtsp://` and `rtsps://` streams, `ffmpeg` has no header option for credentials, so the
//! password still reaches `ffmpeg` in the stream URL's userinfo (`scheme://user:pass@host`).
//! lumap checks that URL with the one camera URL parser first, so `ffmpeg` is only handed a URL
//! whose host is unambiguous and is the camera's.
//!
//! A person said yes to that address, not to wherever it points next. So over HTTP `ffmpeg` may
//! only speak HTTP, reads only a stream and never a playlist (which names other addresses), and
//! follows no redirect where the build can be told so (`stays_put`; the bundled one can). An
//! RTSP camera that answers with a redirect after login is still followed: `ffmpeg` has no option
//! against it.

use super::super::parse::Banner;
use super::super::reap;
use super::super::{lock, Slot};
use super::http_proxy::HttpAuthProxy;
use super::https_proxy::HttpsAuthProxy;
use super::{
    classify_ffmpeg_failure, inject_url_credentials, is_rtsp, redact_url, CameraCredentials,
    MetadataEntry, NetCamStream, StreamTransport, MAX_DIM_PIXELS,
};
use crate::video::Tools;
use crate::Frame;
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{ChildStdout, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::Duration;

/// Loopback authenticating proxy for either plain `http://` or TOFU-pinned `https://` cameras.
pub(super) enum AuthProxy {
    Http(HttpAuthProxy),
    Https(HttpsAuthProxy),
}

impl AuthProxy {
    pub(super) fn last_error(&self) -> Option<String> {
        match self {
            Self::Http(p) => p.last_error(),
            Self::Https(p) => p.last_error(),
        }
    }

    pub(super) fn error_handle(&self) -> Arc<Mutex<Option<String>>> {
        match self {
            Self::Http(p) => p.error_handle(),
            Self::Https(p) => p.error_handle(),
        }
    }
}

const FFMPEG_LOG_LINES: usize = 12;
pub(super) const FFMPEG_TIMEOUT_US: &str = "5000000";

/// Builds `ffmpeg` CLI arguments for decoding a network RTSP or HTTP stream to raw RGBA on stdout.
///
/// What `ffmpeg` may do is picked by `url` alone: `rtsp_transport` is how an RTSP address is
/// carried, and no other address is freed of its limits by it.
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

    if is_rtsp(url) {
        let transport = rtsp_transport.unwrap_or("tcp");
        args.extend([
            "-rtsp_transport".into(),
            transport.into(),
            "-timeout".into(),
            FFMPEG_TIMEOUT_US.into(),
            "-protocol_whitelist".into(),
            "rtp,rtsp,rtsps,tcp,udp,crypto,tls".into(),
        ]);
    } else {
        args.extend(["-rw_timeout".into(), FFMPEG_TIMEOUT_US.into()]);
        let secure = url
            .get(..8)
            .is_some_and(|start| start.eq_ignore_ascii_case("https://"));
        let speaks = if secure {
            "https,tls,tcp,httpproxy"
        } else {
            "http,tcp,httpproxy"
        };
        args.extend(["-protocol_whitelist", speaks, "-format_whitelist"].map(String::from));
        args.push(crate::local_path::MEDIA_ONLY.into());
    }
    args.extend(["-i".into(), url.to_string(), "-an".into(), "-sn".into()]);
    if let Some(fps) = fps {
        args.extend(["-r".into(), fps.to_string()]);
    }
    args.extend(["-pix_fmt", "rgba", "-f", "rawvideo", "-"].map(String::from));
    args
}

/// Makes `args`, for an HTTP camera, follow no redirect. `ffmpeg` builds from before the option
/// refuse to start with it, so it is given only to one that `knows` it.
pub(super) fn stays_put(args: &mut Vec<String>, knows: bool) {
    let http = args.iter().any(|a| a == "-rw_timeout");
    if let Some(at) = args
        .iter()
        .position(|a| a == "-i")
        .filter(|_| http && knows)
    {
        args.splice(at..at, ["-max_redirects".into(), "0".into()]);
    }
}

/// True when this `ffmpeg` can be told to follow no redirect. Asked once for each program, on the
/// opener's thread.
pub(super) fn knows_max_redirects(tools: &Tools) -> bool {
    static KNOWN: OnceLock<Mutex<HashMap<PathBuf, bool>>> = OnceLock::new();
    let known = KNOWN.get_or_init(Mutex::default);
    if let Some(known) = lock(known).get(&tools.ffmpeg) {
        return *known;
    }
    let mut ask = crate::live_input::background(&tools.ffmpeg);
    ask.args(["-hide_banner", "-h", "protocol=http"])
        .stdin(Stdio::null());
    let said = crate::video::probe::run_with_timeout(
        &mut ask,
        crate::video::PROBE_TIMEOUT,
        &tools.ffmpeg,
        &tools.ffmpeg,
    );
    let Ok(said) = said else {
        // It did not answer: asked again next time.
        return false;
    };
    let knows = String::from_utf8_lossy(&said.stdout).contains("-max_redirects");
    lock(known).insert(tools.ffmpeg.clone(), knows);
    knows
}

/// True when `ffmpeg` failed an RTSP TCP attempt with `461 Unsupported Transport` and should
/// retry over UDP.
pub(super) fn should_retry_rtsp_udp(err: &str) -> bool {
    let lower = err.to_ascii_lowercase();
    lower.contains("461") || lower.contains("unsupported transport")
}

/// Prepares the URL handed to `ffmpeg` and an optional loopback proxy for `http://` and `https://`
/// cameras with credentials so the password never appears on `ffmpeg`'s command line, pinning
/// `https://` camera certificates against `scope`.
fn prepare_ffmpeg_input_in(
    scope: u64,
    url: &str,
    creds: Option<&CameraCredentials>,
    connect_timeout: Duration,
) -> Result<(String, Option<AuthProxy>), String> {
    let has_creds = creds.is_some_and(|c| !c.username.is_empty() || !c.password.is_empty());
    let is_plain_http = url
        .get(..7)
        .is_some_and(|start| start.eq_ignore_ascii_case("http://"));
    let is_https = url
        .get(..8)
        .is_some_and(|start| start.eq_ignore_ascii_case("https://"));
    if is_plain_http && has_creds {
        let creds = creds.cloned().unwrap_or_default();
        let proxy = HttpAuthProxy::start(url, creds, connect_timeout)?;
        let local = proxy.local_url().to_string();
        return Ok((local, Some(AuthProxy::Http(proxy))));
    }
    if is_https && has_creds {
        let creds = creds.cloned().unwrap_or_default();
        let proxy = HttpsAuthProxy::start(scope, url, creds, connect_timeout)?;
        let local = proxy.local_url().to_string();
        return Ok((local, Some(AuthProxy::Https(proxy))));
    }
    Ok((inject_url_credentials(url, creds), None))
}

#[cfg(test)]
fn build_http_ffmpeg_command_for_test(
    scope: u64,
    url: &str,
    creds: Option<&CameraCredentials>,
    fps: Option<u32>,
    spawner: &mut dyn FnMut(&[String]),
) -> Result<Option<AuthProxy>, String> {
    let (launch_url, proxy) = prepare_ffmpeg_input_in(scope, url, creds, Duration::from_secs(2))?;
    let mut args = build_ffmpeg_args(&launch_url, None, fps);
    stays_put(&mut args, true);
    spawner(&args);
    Ok(proxy)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn start_ffmpeg_process(
    scope: u64,
    tools: &Tools,
    redacted_url: &str,
    raw_launch_url: &str,
    transport: StreamTransport,
    rtsp_transport: Option<&str>,
    fps: Option<u32>,
    creds: Option<&CameraCredentials>,
    start_timeout: Duration,
) -> Result<Arc<NetCamStream>, String> {
    let (launch_url, proxy) = if is_rtsp(raw_launch_url) {
        (raw_launch_url.to_string(), None)
    } else {
        prepare_ffmpeg_input_in(scope, raw_launch_url, creds, Duration::from_secs(3))?
    };
    let mut args = build_ffmpeg_args(&launch_url, rtsp_transport, fps);
    if !is_rtsp(&launch_url) {
        stays_put(&mut args, knows_max_redirects(tools));
    }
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
            if let Some(d) = drain {
                let _ = d.join();
            }
            return Err(format!("invalid stream dimensions {w}x{h}"));
        }
        let slot = Arc::new(Slot::default());
        let stop = Arc::new(AtomicBool::new(false));
        let metadata = Arc::new(MetadataEntry::new(transport, Some((w, h))));

        let r_slot = Arc::clone(&slot);
        let r_stop = Arc::clone(&stop);
        let r_meta = Arc::clone(&metadata);
        let r_creds = creds.cloned();
        let r_proxy_error = proxy.as_ref().map(AuthProxy::error_handle);
        if let Err(e) = std::thread::Builder::new()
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
                    r_proxy_error.as_deref(),
                    drain,
                );
            })
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("cannot start network camera reader thread: {e}"));
        }

        Ok(Arc::new(NetCamStream {
            name,
            initial_size: (w, h),
            slot,
            stop,
            child: Mutex::new(Some(Box::new(child))),
            socket: None,
            _proxy: proxy,
            metadata,
        }))
    } else {
        let _ = child.kill();
        let _ = child.wait();
        if let Some(d) = drain {
            let _ = d.join();
        }
        if let Some(proxy_err) = proxy.as_ref().and_then(AuthProxy::last_error) {
            return Err(proxy_err);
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
    // The line that says why a playlist was refused is followed by others that only say it was.
    if let Some(why) = log.iter().find(|line| line.contains("not on whitelist")) {
        return why.clone();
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
    proxy_error: Option<&Mutex<Option<String>>>,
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
        if let Some(err) = proxy_error.and_then(|e| lock(e).clone()) {
            slot.fail(err);
        } else {
            let msg = classify_ffmpeg_failure(&last_ffmpeg_words(log_buf), creds);
            slot.fail(format!("network stream ended: {msg}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after<'a>(args: &'a [String], option: &str) -> Option<&'a str> {
        let at = args.iter().position(|a| a == option)?;
        args.get(at + 1).map(String::as_str)
    }

    #[test]
    fn an_http_camera_can_send_ffmpeg_nowhere_else() {
        let mut args = build_ffmpeg_args("http://192.0.2.7:81/live", None, None);
        assert_eq!(
            after(&args, "-protocol_whitelist"),
            Some("http,tcp,httpproxy")
        );
        let kinds = after(&args, "-format_whitelist").unwrap_or_default();
        assert!(kinds.split(',').any(|k| k == "mpjpeg"), "{kinds}");
        assert!(!kinds.split(',').any(|k| k == "hls" || k == "dash"));
        // An ffmpeg without the option would not start with it.
        stays_put(&mut args, false);
        assert_eq!(after(&args, "-max_redirects"), None);
        stays_put(&mut args, true);
        assert_eq!(after(&args, "-max_redirects"), Some("0"));
        assert_eq!(after(&args, "-i"), Some("http://192.0.2.7:81/live"));
        let input = args.iter().position(|a| a == "-i");
        for option in ["-max_redirects", "-protocol_whitelist", "-format_whitelist"] {
            assert!(args.iter().position(|a| a == option) < input, "{option}");
        }
    }

    #[test]
    fn why_a_playlist_was_refused_is_found_among_what_follows_it() {
        let log = [
            "[in#0 @ 0] Format not on whitelist 'mov,mp3'",
            "[in#0 @ 0] Error opening input: Invalid argument",
            "Error opening input file http://192.0.2.7/live.",
            "Error opening input files: Invalid argument",
        ];
        let log = Mutex::new(log.iter().map(ToString::to_string).collect());
        let said = classify_ffmpeg_failure(&last_ffmpeg_words(&log), None);
        assert!(said.contains("playlist"), "{said}");
        assert!(!said.contains("Invalid argument"), "{said}");
    }

    #[test]
    fn a_secure_camera_is_never_asked_in_the_clear() {
        let args = build_ffmpeg_args("HTTPS://camera.example.invalid/live", None, None);
        let speaks = after(&args, "-protocol_whitelist").unwrap_or_default();
        assert!(!speaks.split(',').any(|p| p == "http"), "{speaks}");
        // An RTSP camera's limits are not a web address's, whatever is asked of it.
        for asked in [Some("tcp"), Some("udp"), None] {
            let web = build_ffmpeg_args("http://192.0.2.7/live", asked, None);
            assert_eq!(after(&web, "-rtsp_transport"), None, "{asked:?}");
            assert_eq!(
                after(&web, "-protocol_whitelist"),
                Some("http,tcp,httpproxy")
            );
            assert!(after(&web, "-format_whitelist").is_some());
        }
        // RTSP restricts protocols so a 302 redirect cannot pivot to HTTP or local files.
        let rtsp = build_ffmpeg_args("rtsp://192.0.2.7/live", Some("tcp"), None);
        assert_eq!(
            after(&rtsp, "-protocol_whitelist"),
            Some("rtp,rtsp,rtsps,tcp,udp,crypto,tls")
        );
    }

    #[test]
    fn http_camera_password_stays_off_ffmpeg_command_line() {
        let creds = CameraCredentials {
            username: "camadmin".into(),
            password: "super-secret-http-pw".into(),
        };
        let encoded_pw = super::super::encode_userinfo(&creds.password);
        let b64 = super::super::super::netcam_wakeup::base64_encode(
            format!("{}:{}", creds.username, creds.password).as_bytes(),
        );
        let mut captured = Vec::new();
        let Ok(proxy) = build_http_ffmpeg_command_for_test(
            0,
            "http://192.0.2.7:81/live",
            Some(&creds),
            None,
            &mut |args| captured = args.to_vec(),
        ) else {
            panic!("proxy must start");
        };
        assert!(matches!(proxy, Some(AuthProxy::Http(_))));
        let joined = captured.join(" ");
        assert!(!joined.contains(&creds.password), "{joined}");
        assert!(!joined.contains(&encoded_pw), "{joined}");
        assert!(!joined.contains(&b64), "{joined}");
        assert!(
            !joined.to_ascii_lowercase().contains("authorization"),
            "{joined}"
        );
        assert!(!joined.contains("camadmin"), "{joined}");
        let input = after(&captured, "-i").unwrap_or_default();
        assert!(input.starts_with("http://127.0.0.1:"), "{input}");
        assert_eq!(after(&captured, "-max_redirects"), Some("0"));
        assert_eq!(
            after(&captured, "-protocol_whitelist"),
            Some("http,tcp,httpproxy")
        );
        drop(proxy);
    }

    #[test]
    fn https_camera_password_stays_off_ffmpeg_command_line() {
        let creds = CameraCredentials {
            username: "camadmin".into(),
            password: "super-secret-https-pw".into(),
        };
        let encoded_pw = super::super::encode_userinfo(&creds.password);
        let b64 = super::super::super::netcam_wakeup::base64_encode(
            format!("{}:{}", creds.username, creds.password).as_bytes(),
        );
        let mut captured = Vec::new();
        let Ok(proxy) = build_http_ffmpeg_command_for_test(
            42,
            "https://192.0.2.7:8443/live",
            Some(&creds),
            None,
            &mut |args| captured = args.to_vec(),
        ) else {
            panic!("https proxy must start");
        };
        assert!(matches!(proxy, Some(AuthProxy::Https(_))));
        let joined = captured.join(" ");
        assert!(!joined.contains(&creds.password), "{joined}");
        assert!(!joined.contains(&encoded_pw), "{joined}");
        assert!(!joined.contains(&b64), "{joined}");
        assert!(
            !joined.to_ascii_lowercase().contains("authorization"),
            "{joined}"
        );
        assert!(!joined.contains("camadmin"), "{joined}");
        let input = after(&captured, "-i").unwrap_or_default();
        assert!(input.starts_with("http://127.0.0.1:"), "{input}");
        assert_eq!(after(&captured, "-max_redirects"), Some("0"));
        assert_eq!(
            after(&captured, "-protocol_whitelist"),
            Some("http,tcp,httpproxy")
        );
        drop(proxy);
    }
}
