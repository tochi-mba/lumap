//! Temporary WLAN profile join and polling helpers for `actioncam_wifi`.

#[cfg(any(target_os = "windows", test))]
use super::WifiAdapter;
#[cfg(target_os = "windows")]
use super::{
    build_wlan_profile_xml, combined_output, friendly_netsh_join_error, list_adapters,
    list_all_networks, profile, WifiAuth,
};
use super::{validate_adapter_name, validate_ssid, MANUAL_JOIN_FALLBACK};

/// How long joining waits for Windows to connect with an IPv4 address.
#[cfg(target_os = "windows")]
pub(crate) const JOIN_WAIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);
/// How often joining polls Windows while waiting to connect.
#[cfg(target_os = "windows")]
pub(crate) const JOIN_WAIT_INTERVAL: std::time::Duration = std::time::Duration::from_millis(400);

/// Polls `list` until `adapter_name` is connected to `ssid` with an IPv4 address, or `timeout` ends.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn wait_for_join(
    adapter_name: &str,
    ssid: &str,
    timeout: std::time::Duration,
    interval: std::time::Duration,
    mut list: impl FnMut() -> Result<Vec<WifiAdapter>, String>,
    mut sleep: impl FnMut(std::time::Duration),
) -> Result<String, String> {
    let mut elapsed = std::time::Duration::ZERO;
    loop {
        if list().is_ok_and(|all| {
            all.iter().any(|a| {
                a.name == adapter_name
                    && super::is_connected_state(&a.state)
                    && a.ssid.as_deref() == Some(ssid)
                    && a.ipv4.is_some()
            })
        }) {
            return Ok(format!("Connected {adapter_name:?} to {ssid:?}"));
        }
        if elapsed >= timeout || interval.is_zero() {
            return Err(format!("Windows did not join {ssid}. The password may be wrong, or the camera is too far away."));
        }
        let step = interval.min(timeout.saturating_sub(elapsed));
        sleep(step);
        elapsed += step;
    }
}

/// Parses saved profile names from `netsh wlan show profiles` output.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn parse_profile_names(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|line| {
            let (label, val) = line.split_once(':')?;
            let l = label.trim().to_ascii_lowercase();
            let ok = l.contains("profile") || l.contains("profil") || l.contains("perfil");
            (ok && !val.trim().is_empty()).then(|| val.trim().to_string())
        })
        .collect()
}

#[cfg(target_os = "windows")]
fn profile_exists(adapter: &str, ssid: &str) -> bool {
    let if_arg = format!("interface={adapter}");
    let mut cmd = super::super::background("netsh");
    cmd.args(["wlan", "show", "profiles", &if_arg])
        .stdin(std::process::Stdio::null());
    let Ok(out) = super::super::run_with_timeout(&mut cmd, std::time::Duration::from_secs(10))
    else {
        return true; // Cannot tell: never delete a possibly pre-existing user profile.
    };
    !out.status.success()
        || parse_profile_names(&String::from_utf8_lossy(&out.stdout))
            .iter()
            .any(|p| p == ssid)
}

#[cfg(target_os = "windows")]
fn add_temp_profile_and_connect(
    adapter_name: &str,
    ssid: &str,
    password: Option<&str>,
) -> Result<String, String> {
    let existed = profile_exists(adapter_name, ssid);
    let temp = profile::TempProfileFile::create(&build_wlan_profile_xml(ssid, password)?)?;
    let (file_arg, if_arg, name_arg) = (
        format!("filename={}", temp.path().to_string_lossy()),
        format!("interface={adapter_name}"),
        format!("name={ssid}"),
    );
    let mut add_cmd = super::super::background("netsh");
    add_cmd
        .args(["wlan", "add", "profile", &file_arg, &if_arg, "user=current"])
        .stdin(std::process::Stdio::null());
    let add = super::super::run_with_timeout(&mut add_cmd, std::time::Duration::from_secs(10))
        .map_err(|e| format!("netsh wlan add profile failed: {e}; {MANUAL_JOIN_FALLBACK}"))?;
    if !add.status.success() {
        return Err(friendly_netsh_join_error(
            adapter_name,
            ssid,
            &combined_output(&add),
        ));
    }
    let cleanup = || {
        if !existed {
            let mut del_cmd = super::super::background("netsh");
            del_cmd
                .args(["wlan", "delete", "profile", &name_arg, &if_arg])
                .stdin(std::process::Stdio::null());
            let _ =
                super::super::run_with_timeout(&mut del_cmd, std::time::Duration::from_secs(10));
        }
    };
    let mut conn_cmd = super::super::background("netsh");
    conn_cmd
        .args(["wlan", "connect", &name_arg, &if_arg])
        .stdin(std::process::Stdio::null());
    let conn = super::super::run_with_timeout(&mut conn_cmd, std::time::Duration::from_secs(10))
        .map_err(|e| {
            cleanup();
            format!("netsh wlan connect failed: {e}; {MANUAL_JOIN_FALLBACK}")
        })?;
    if !conn.status.success() {
        cleanup();
        return Err(friendly_netsh_join_error(
            adapter_name,
            ssid,
            &combined_output(&conn),
        ));
    }
    let res = wait_for_join(
        adapter_name,
        ssid,
        JOIN_WAIT_TIMEOUT,
        JOIN_WAIT_INTERVAL,
        list_adapters,
        std::thread::sleep,
    );
    if res.is_err() {
        cleanup();
    }
    res
}

/// Joins any user-chosen `ssid` on `adapter_name`, optionally installing a temporary Windows WLAN
/// profile for `password` (WPA2-PSK/AES) and deleting that temp file immediately via a `Drop`
/// guard. Never logs or embeds `password` in errors.
pub fn join_network_with_password(
    adapter_name: &str,
    ssid: &str,
    password: Option<&str>,
) -> Result<String, String> {
    validate_adapter_name(adapter_name)?;
    validate_ssid(ssid)?;
    let pass = password.filter(|p| !p.is_empty());
    if pass.is_some_and(|p| p.chars().any(char::is_control)) {
        return Err("Wi-Fi password contains invalid control characters.".into());
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(p) = pass {
            return add_temp_profile_and_connect(adapter_name, ssid, Some(p));
        }
        let (if_arg, name_arg) = (format!("interface={adapter_name}"), format!("name={ssid}"));
        let mut conn_cmd = super::super::background("netsh");
        conn_cmd
            .args(["wlan", "connect", &name_arg, &if_arg])
            .stdin(std::process::Stdio::null());
        let out = super::super::run_with_timeout(&mut conn_cmd, std::time::Duration::from_secs(10))
            .map_err(|e| format!("netsh wlan connect failed: {e}; {MANUAL_JOIN_FALLBACK}"))?;
        if out.status.success() {
            return wait_for_join(
                adapter_name,
                ssid,
                JOIN_WAIT_TIMEOUT,
                JOIN_WAIT_INTERVAL,
                list_adapters,
                std::thread::sleep,
            );
        }
        let raw = combined_output(&out);
        if profile::is_missing_profile_error(&raw)
            && list_all_networks()
                .ok()
                .and_then(|nets| nets.into_iter().find(|n| n.ssid == ssid))
                .is_some_and(|n| n.auth == WifiAuth::Open)
        {
            return add_temp_profile_and_connect(adapter_name, ssid, None);
        }
        Err(friendly_netsh_join_error(adapter_name, ssid, &raw))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (adapter_name, ssid, pass);
        Err(format!(
            "Automatic netsh Wi-Fi joining is Windows-only; {MANUAL_JOIN_FALLBACK}"
        ))
    }
}

/// Joins `ssid` on `adapter_name` using `netsh wlan connect` (without adding a new password).
pub fn join_network(adapter_name: &str, ssid: &str) -> Result<String, String> {
    join_network_with_password(adapter_name, ssid, None)
}
