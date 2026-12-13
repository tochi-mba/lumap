//! OS-specific helpers for `lumap-control` (file mode on Unix, `ListenAddr` unwrapping).

use std::net::SocketAddr;
use std::path::Path;

/// Restricts `path` to owner read/write (`0o600`) on Unix. No-op on Windows.
pub(crate) fn restrict_owner_only(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// Extracts an IP socket address from a `tiny_http::ListenAddr`.
#[allow(clippy::unnecessary_wraps, clippy::needless_pass_by_value)]
pub(crate) fn listen_addr_ip(addr: tiny_http::ListenAddr) -> Result<SocketAddr, String> {
    #[cfg_attr(not(unix), allow(clippy::infallible_destructuring_match))]
    match addr {
        tiny_http::ListenAddr::IP(a) => Ok(a),
        #[cfg(unix)]
        tiny_http::ListenAddr::Unix(_) => Err("unix socket".into()),
    }
}
