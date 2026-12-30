//! Pure hardware/driver/power probing and readiness evaluation for Kinect v1 and v2 sensors.
//!
//! All `cfg(target_os)` branches for `PnP` probing and opening driver download pages live here so
//! higher crates stay platform-agnostic.

/// Archived mirror of Microsoft's Authenticode-signed full Kinect for Windows SDK v1.8 installer.
/// Full SDK v1.8 (not Runtime-only) is required so Xbox 360 Kinect sensors do not report `DeviceNotSupported`.
/// Microsoft retired the legacy `download.microsoft.com` CDN domain.
pub const KINECT_V1_DRIVER_URL: &str =
    "https://archive.org/download/Kinect-v1-Software-Drivers-SDK/STEP%201%20KinectSDK-v1.8-Setup.exe";
/// Wayback mirror of Microsoft's Authenticode-signed Kinect SDK v2.0 installer (Xbox One).
/// Microsoft retired the legacy `download.microsoft.com` CDN domain.
pub const KINECT_V2_DRIVER_URL: &str =
    "https://web.archive.org/web/20251127064338id_/https://download.microsoft.com/download/f/2/d/f2d1012e-3bc6-49c5-b8b3-5acff58af7b8/KinectSDK-v2.0_1409-Setup.exe";

/// Supported Kinect hardware generations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KinectModel {
    /// Original Kinect for Xbox 360 / Kinect for Windows v1.
    V1,
    /// Kinect for Xbox One / Kinect for Windows v2.
    V2,
}

impl KinectModel {
    /// Plain-English hardware name.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::V1 => "Kinect v1 (Xbox 360)",
            Self::V2 => "Kinect v2 (Xbox One)",
        }
    }

    /// Plain-English SDK/driver package name.
    #[must_use]
    pub const fn driver_label(self) -> &'static str {
        match self {
            Self::V1 => "Kinect for Windows SDK v1.8",
            Self::V2 => "Kinect for Windows SDK v2.0",
        }
    }

    /// Official Microsoft download URL for this model's runtime and drivers.
    #[must_use]
    pub const fn driver_url(self) -> &'static str {
        match self {
            Self::V1 => KINECT_V1_DRIVER_URL,
            Self::V2 => KINECT_V2_DRIVER_URL,
        }
    }

    /// Value passed to `--sensor` when launching the bridge sidecar.
    #[cfg(test)]
    #[must_use]
    pub const fn sensor_flag(self) -> &'static str {
        match self {
            Self::V1 => "v1",
            Self::V2 => "v2",
        }
    }
}

/// Logical USB function exposed by a Kinect sensor over USB.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KinectUsbRole {
    /// Tilt motor control interface (`PID_02B0` on v1).
    Motor,
    /// Depth/IR/RGB camera interface (`PID_02AE` on v1).
    Camera,
    /// Microphone array audio interface (`PID_02AD` on v1).
    Audio,
    /// Combined sensor/device interface (`PID_02BF`/`02C2`/`02BB` on v1, `02C4`/`02D8`/`02D9` on v2).
    Sensor,
}

/// A single non-phantom Kinect USB `PnP` device entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KinectUsbDevice {
    /// Hardware generation implied by the USB PID.
    pub model: KinectModel,
    /// USB function implied by the USB PID.
    pub role: KinectUsbRole,
    /// `PnP` status column (for example `OK` or `Error`).
    pub status: String,
    /// `PnP` problem code (for example `CM_PROB_NONE` or `CM_PROB_FAILED_INSTALL`).
    pub problem: String,
    /// OS friendly name.
    pub friendly_name: String,
    /// OS device instance identifier.
    pub instance_id: String,
}

/// Snapshot of connected Kinect USB devices and installed vendor runtimes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KinectHardwareProbe {
    /// Connected (non-phantom) Kinect USB devices.
    pub devices: Vec<KinectUsbDevice>,
    /// True when the Kinect v1.8 runtime DLLs were found on this machine.
    pub runtime_v1: bool,
    /// True when Kinect v1.8 runtime is present without the full SDK v1.8 installation.
    pub v1_runtime_only: bool,
    /// True when the Kinect v2.0 runtime DLLs were found on this machine.
    pub runtime_v2: bool,
}

impl KinectHardwareProbe {
    /// True when at least one device of `model` is connected.
    #[must_use]
    pub fn has_model(&self, model: KinectModel) -> bool {
        self.devices.iter().any(|d| d.model == model)
    }

    /// True when at least one device matching both `model` and `role` is connected.
    #[must_use]
    pub fn has_role(&self, model: KinectModel, role: KinectUsbRole) -> bool {
        self.devices
            .iter()
            .any(|d| d.model == model && d.role == role)
    }

    /// Primary detected model, preferring v1 when present, otherwise v2.
    #[cfg(test)]
    #[must_use]
    pub fn primary_model(&self) -> Option<KinectModel> {
        if self.has_model(KinectModel::V1) {
            Some(KinectModel::V1)
        } else if self.has_model(KinectModel::V2) {
            Some(KinectModel::V2)
        } else {
            None
        }
    }

    /// True when connected v1 hardware is an Xbox 360 Kinect rather than commercial Kinect for Windows.
    #[must_use]
    pub fn is_xbox_360_v1(&self) -> bool {
        let has_xbox_role = self.devices.iter().any(|d| {
            d.model == KinectModel::V1
                && matches!(
                    d.role,
                    KinectUsbRole::Camera | KinectUsbRole::Motor | KinectUsbRole::Audio
                )
        });
        let has_commercial_pid = self.devices.iter().any(|d| {
            if d.model != KinectModel::V1 {
                return false;
            }
            let upper = d.instance_id.to_ascii_uppercase();
            contains_pid(&upper, "PID_02BF") || contains_pid(&upper, "PID_02C2")
        });
        has_xbox_role && !has_commercial_pid
    }

    fn needs_restart(&self, model: KinectModel) -> bool {
        self.devices.iter().any(|d| {
            d.model == model
                && d.problem
                    .to_ascii_uppercase()
                    .contains("CM_PROB_NEED_RESTART")
        })
    }
}

/// Actionable readiness state derived from a [`KinectHardwareProbe`] and sidecar availability.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KinectReadiness {
    /// No connected Kinect USB devices were found.
    NotConnected,
    /// A Kinect is plugged in, but its vendor SDK/driver runtime is missing.
    NeedsDriver {
        /// Detected sensor generation.
        model: KinectModel,
        /// True when a v1 sensor shows only the motor interface (hinting power may also be unplugged).
        also_check_power: bool,
    },
    /// An Xbox 360 Kinect v1 is plugged in with only the Runtime package installed instead of SDK v1.8.
    NeedsXbox360Sdk,
    /// Runtime is installed, but a v1 motor shows without its camera interface (power adapter missing).
    NeedsPower {
        /// Detected sensor generation.
        model: KinectModel,
    },
    /// Windows reports `CM_PROB_NEED_RESTART` for a device of `model`.
    NeedsRestart {
        /// Detected sensor generation.
        model: KinectModel,
    },
    /// Hardware and runtime are ready, but `lumap-kinect-bridge` is not installed beside `lumap`.
    NeedsBridgeBinary {
        /// Detected sensor generation.
        model: KinectModel,
    },
    /// Both v1 and v2 sensors are connected and both runtimes are installed.
    MultipleDetected,
    /// Hardware, runtime, and bridge binary are all ready.
    Ready {
        /// Detected sensor generation.
        model: KinectModel,
    },
}

fn contains_pid(upper_id: &str, pid: &str) -> bool {
    let mut search_from = 0;
    while let Some(offset) = upper_id[search_from..].find(pid) {
        let end = search_from + offset + pid.len();
        let next_is_hex = upper_id[end..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_hexdigit());
        if !next_is_hex {
            return true;
        }
        search_from += offset + pid.len();
    }
    false
}

fn classify_kinect_pid(instance_id: &str) -> Option<(KinectModel, KinectUsbRole)> {
    let upper = instance_id.to_ascii_uppercase();
    if contains_pid(&upper, "PID_02B0") {
        Some((KinectModel::V1, KinectUsbRole::Motor))
    } else if contains_pid(&upper, "PID_02AE") {
        Some((KinectModel::V1, KinectUsbRole::Camera))
    } else if contains_pid(&upper, "PID_02AD") {
        Some((KinectModel::V1, KinectUsbRole::Audio))
    } else if contains_pid(&upper, "PID_02BF")
        || contains_pid(&upper, "PID_02C2")
        || contains_pid(&upper, "PID_02BB")
    {
        Some((KinectModel::V1, KinectUsbRole::Sensor))
    } else if contains_pid(&upper, "PID_02C4")
        || contains_pid(&upper, "PID_02D8")
        || contains_pid(&upper, "PID_02D9")
    {
        Some((KinectModel::V2, KinectUsbRole::Sensor))
    } else {
        None
    }
}

/// Parses pipe-delimited `Status|Problem|FriendlyName|InstanceId` `PnP` output into connected
/// Kinect USB devices, skipping blank lines, headers, phantom devices, and `Unknown` status rows.
#[must_use]
pub fn parse_kinect_pnp_output(text: &str) -> Vec<KinectUsbDevice> {
    let mut devices = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let mut parts = line.splitn(4, '|');
        let (Some(status), Some(problem), Some(friendly_name), Some(instance_id)) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let status = status.trim();
        let problem = problem.trim();
        let friendly_name = friendly_name.trim();
        let instance_id = instance_id.trim();

        if status.eq_ignore_ascii_case("status") && instance_id.eq_ignore_ascii_case("instanceid") {
            continue;
        }
        if status.eq_ignore_ascii_case("unknown")
            || problem.to_ascii_uppercase().contains("CM_PROB_PHANTOM")
        {
            continue;
        }
        let Some((model, role)) = classify_kinect_pid(instance_id) else {
            continue;
        };
        devices.push(KinectUsbDevice {
            model,
            role,
            status: status.to_string(),
            problem: problem.to_string(),
            friendly_name: friendly_name.to_string(),
            instance_id: instance_id.to_string(),
        });
    }
    devices
}

/// Evaluates actionable Kinect readiness from a hardware probe and whether the bridge binary is
/// installed beside `lumap`.
#[must_use]
pub fn evaluate_readiness(probe: &KinectHardwareProbe, bridge_installed: bool) -> KinectReadiness {
    if probe.devices.is_empty() {
        return KinectReadiness::NotConnected;
    }
    let has_v1 = probe.has_model(KinectModel::V1);
    let has_v2 = probe.has_model(KinectModel::V2);
    if has_v1 && probe.needs_restart(KinectModel::V1) {
        return KinectReadiness::NeedsRestart {
            model: KinectModel::V1,
        };
    }
    if has_v2 && probe.needs_restart(KinectModel::V2) {
        return KinectReadiness::NeedsRestart {
            model: KinectModel::V2,
        };
    }
    if has_v1 && has_v2 && probe.runtime_v1 && probe.runtime_v2 {
        if !bridge_installed {
            return KinectReadiness::NeedsBridgeBinary {
                model: KinectModel::V1,
            };
        }
        return KinectReadiness::MultipleDetected;
    }
    let model = if has_v1 && has_v2 {
        if probe.runtime_v2 && !probe.runtime_v1 {
            KinectModel::V2
        } else {
            KinectModel::V1
        }
    } else if has_v1 {
        KinectModel::V1
    } else {
        KinectModel::V2
    };
    let runtime_installed = match model {
        KinectModel::V1 => probe.runtime_v1,
        KinectModel::V2 => probe.runtime_v2,
    };
    let v1_motor_only = model == KinectModel::V1
        && probe.has_role(KinectModel::V1, KinectUsbRole::Motor)
        && !probe.has_role(KinectModel::V1, KinectUsbRole::Camera);
    if !runtime_installed {
        return KinectReadiness::NeedsDriver {
            model,
            also_check_power: v1_motor_only,
        };
    }
    if v1_motor_only {
        return KinectReadiness::NeedsPower {
            model: KinectModel::V1,
        };
    }
    if model == KinectModel::V1 && probe.v1_runtime_only && probe.is_xbox_360_v1() {
        return KinectReadiness::NeedsXbox360Sdk;
    }
    if !bridge_installed {
        return KinectReadiness::NeedsBridgeBinary { model };
    }
    KinectReadiness::Ready { model }
}

#[cfg(any(target_os = "windows", test))]
fn parse_probe_script_output(text: &str) -> KinectHardwareProbe {
    let mut runtime_v1 = false;
    let mut v1_runtime_only = false;
    let mut runtime_v2 = false;
    let mut pnp_lines = String::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(val) = trimmed.strip_prefix("RUNTIME_V1|") {
            runtime_v1 = val.trim().eq_ignore_ascii_case("true");
        } else if let Some(val) = trimmed.strip_prefix("RUNTIME_V1_ONLY|") {
            v1_runtime_only = val.trim().eq_ignore_ascii_case("true");
        } else if let Some(val) = trimmed.strip_prefix("RUNTIME_V2|") {
            runtime_v2 = val.trim().eq_ignore_ascii_case("true");
        } else if !trimmed.is_empty() {
            pnp_lines.push_str(trimmed);
            pnp_lines.push('\n');
        }
    }
    KinectHardwareProbe {
        devices: parse_kinect_pnp_output(&pnp_lines),
        runtime_v1,
        v1_runtime_only,
        runtime_v2,
    }
}

/// Opens the official Microsoft driver download page for `model` in the default browser without
/// blocking the caller.
pub fn open_kinect_driver_page(model: KinectModel) {
    super::os::open_url(model.driver_url());
}

#[cfg(any(target_os = "windows", test))]
fn format_probe_error(err: &crate::SourceError) -> String {
    match err {
        crate::SourceError::Video(_, message) => message.clone(),
        other => other.to_string(),
    }
}

/// Probes connected Kinect USB devices and installed SDK runtimes, returning `None` if the
/// OS probe command could not run or timed out.
///
/// On Windows this runs a single hidden `PowerShell` command checking `Get-PnpDevice` filtered to
/// `VID_045E` and `Test-Path` for the Kinect v1.8 and v2.0 runtime DLLs. On non-Windows platforms
/// it returns `Some(KinectHardwareProbe::default())`.
#[must_use]
pub fn try_probe_kinect_hardware() -> Option<KinectHardwareProbe> {
    #[cfg(target_os = "windows")]
    {
        let script = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; \
            $v1_sdk = (Test-Path 'C:\\Program Files\\Microsoft SDKs\\Kinect\\v1.8\\Assemblies\\Microsoft.Kinect.dll') -or \
                      (($env:KINECTSDK10_DIR) -and (Test-Path (Join-Path $env:KINECTSDK10_DIR 'Assemblies\\Microsoft.Kinect.dll'))); \
            $v1 = $v1_sdk -or \
                  (Test-Path 'C:\\Windows\\System32\\Kinect10.dll') -or \
                  (Test-Path 'C:\\Windows\\Microsoft.NET\\assembly\\GAC_MSIL\\Microsoft.Kinect\\v4.0_1.8.0.0__31bf3856ad364e35\\Microsoft.Kinect.dll'); \
            $v1_only = $v1 -and (-not $v1_sdk); \
            $v2 = (Test-Path 'C:\\Windows\\System32\\Kinect20.dll') -or \
                  (Test-Path 'C:\\Program Files\\Microsoft SDKs\\Kinect\\v2.0_1409\\Assemblies\\Microsoft.Kinect.dll') -or \
                  (Test-Path 'C:\\Windows\\Microsoft.NET\\assembly\\GAC_MSIL\\Microsoft.Kinect\\v4.0_2.0.0.0__31bf3856ad364e35\\Microsoft.Kinect.dll'); \
            \"RUNTIME_V1|$v1\"; \
            \"RUNTIME_V1_ONLY|$v1_only\"; \
            \"RUNTIME_V2|$v2\"; \
            Get-PnpDevice -ErrorAction SilentlyContinue | \
                Where-Object { $_.InstanceId -like '*VID_045E*' } | \
                ForEach-Object { \"$($_.Status)|$($_.Problem)|$($_.FriendlyName)|$($_.InstanceId)\" }";
        let mut cmd = super::background("powershell");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", script])
            .stdin(std::process::Stdio::null());
        match crate::video::probe::run_with_timeout(
            &mut cmd,
            std::time::Duration::from_secs(6),
            std::path::Path::new(""),
            std::path::Path::new("powershell"),
        ) {
            Ok(out) => Some(parse_probe_script_output(&String::from_utf8_lossy(
                &out.stdout,
            ))),
            Err(e) => {
                log::warn!("Kinect hardware probe failed: {}", format_probe_error(&e));
                None
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        Some(KinectHardwareProbe::default())
    }
}

/// Probes connected Kinect USB devices and installed SDK runtimes, falling back to an empty
/// probe when the OS command fails or times out.
#[must_use]
pub fn probe_kinect_hardware() -> KinectHardwareProbe {
    try_probe_kinect_hardware().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_output_is_not_connected() {
        let probe = parse_probe_script_output("RUNTIME_V1|False\nRUNTIME_V2|False\n\n");
        assert!(probe.devices.is_empty());
        assert_eq!(probe.primary_model(), None);
        assert_eq!(
            evaluate_readiness(&probe, true),
            KinectReadiness::NotConnected
        );
    }

    #[test]
    fn phantom_and_unknown_and_header_rows_are_ignored() {
        let text = "\
Status|Problem|FriendlyName|InstanceId
Unknown|CM_PROB_PHANTOM|Xbox NUI Camera|USB\\VID_045E&PID_02AE\\1234
OK|CM_PROB_PHANTOM|Xbox NUI Motor|USB\\VID_045E&PID_02B0\\5678
Unknown|CM_PROB_NONE|Xbox NUI Audio|USB\\VID_045E&PID_02AD\\9999
OK|CM_PROB_NONE|Some Mouse|USB\\VID_045E&PID_00CB\\0001
";
        let devices = parse_kinect_pnp_output(text);
        assert!(devices.is_empty());
    }

    #[test]
    fn motor_only_without_runtime_reports_needs_driver_with_power_hint() {
        let text =
            "Error|CM_PROB_FAILED_INSTALL|Xbox NUI Motor|USB\\VID_045E&PID_02B0\\6&16ADFDC&0&2";
        let probe = KinectHardwareProbe {
            devices: parse_kinect_pnp_output(text),
            runtime_v1: false,
            v1_runtime_only: false,
            runtime_v2: false,
        };
        assert_eq!(probe.devices.len(), 1);
        assert!(probe.has_role(KinectModel::V1, KinectUsbRole::Motor));
        assert!(!probe.has_role(KinectModel::V1, KinectUsbRole::Camera));
        assert_eq!(probe.primary_model(), Some(KinectModel::V1));
        assert_eq!(
            evaluate_readiness(&probe, true),
            KinectReadiness::NeedsDriver {
                model: KinectModel::V1,
                also_check_power: true,
            }
        );
    }

    #[test]
    fn v1_motor_only_with_runtime_reports_needs_power() {
        let text = "OK|CM_PROB_NONE|Xbox NUI Motor|USB\\VID_045E&PID_02B0\\6&16ADFDC&0&2";
        let probe = KinectHardwareProbe {
            devices: parse_kinect_pnp_output(text),
            runtime_v1: true,
            v1_runtime_only: false,
            runtime_v2: false,
        };
        assert_eq!(
            evaluate_readiness(&probe, true),
            KinectReadiness::NeedsPower {
                model: KinectModel::V1,
            }
        );
    }

    #[test]
    fn v1_motor_and_camera_without_runtime_reports_needs_driver_without_power_hint() {
        let text = "\
Error|CM_PROB_FAILED_INSTALL|Xbox NUI Motor|USB\\VID_045E&PID_02B0\\1
Error|CM_PROB_FAILED_INSTALL|Xbox NUI Camera|USB\\VID_045E&PID_02AE\\2
";
        let probe = KinectHardwareProbe {
            devices: parse_kinect_pnp_output(text),
            runtime_v1: false,
            v1_runtime_only: false,
            runtime_v2: false,
        };
        assert_eq!(
            evaluate_readiness(&probe, true),
            KinectReadiness::NeedsDriver {
                model: KinectModel::V1,
                also_check_power: false,
            }
        );
    }

    #[test]
    fn v1_motor_and_camera_with_runtime_is_ready() {
        let text = "\
OK|CM_PROB_NONE|Xbox NUI Motor|USB\\VID_045E&PID_02B0\\1
OK|CM_PROB_NONE|Xbox NUI Camera|USB\\VID_045E&PID_02AE\\2
OK|CM_PROB_NONE|Xbox NUI Audio|USB\\VID_045E&PID_02AD\\3
";
        let probe = KinectHardwareProbe {
            devices: parse_kinect_pnp_output(text),
            runtime_v1: true,
            v1_runtime_only: false,
            runtime_v2: false,
        };
        assert_eq!(
            evaluate_readiness(&probe, true),
            KinectReadiness::Ready {
                model: KinectModel::V1,
            }
        );
    }

    #[test]
    fn need_restart_and_missing_bridge_are_reported() {
        let restart_text = "Error|CM_PROB_NEED_RESTART|Xbox NUI Camera|USB\\VID_045E&PID_02AE\\2";
        let restart_probe = KinectHardwareProbe {
            devices: parse_kinect_pnp_output(restart_text),
            runtime_v1: false,
            v1_runtime_only: false,
            runtime_v2: false,
        };
        assert_eq!(
            evaluate_readiness(&restart_probe, true),
            KinectReadiness::NeedsRestart {
                model: KinectModel::V1,
            }
        );

        let ready_text = "\
OK|CM_PROB_NONE|Xbox NUI Motor|USB\\VID_045E&PID_02B0\\1
OK|CM_PROB_NONE|Xbox NUI Camera|USB\\VID_045E&PID_02AE\\2
";
        let no_bridge_probe = KinectHardwareProbe {
            devices: parse_kinect_pnp_output(ready_text),
            runtime_v1: true,
            v1_runtime_only: false,
            runtime_v2: false,
        };
        assert_eq!(
            evaluate_readiness(&no_bridge_probe, false),
            KinectReadiness::NeedsBridgeBinary {
                model: KinectModel::V1,
            }
        );
    }

    #[test]
    fn v2_ready_and_multiple_detected() {
        let v2_text = "OK|CM_PROB_NONE|Kinect for Windows Sensor|USB\\VID_045E&PID_02C4\\9";
        let v2_probe = KinectHardwareProbe {
            devices: parse_kinect_pnp_output(v2_text),
            runtime_v1: false,
            v1_runtime_only: false,
            runtime_v2: true,
        };
        assert_eq!(v2_probe.primary_model(), Some(KinectModel::V2));
        assert_eq!(
            evaluate_readiness(&v2_probe, true),
            KinectReadiness::Ready {
                model: KinectModel::V2,
            }
        );

        let v2_no_driver = KinectHardwareProbe {
            runtime_v2: false,
            ..v2_probe.clone()
        };
        assert_eq!(
            evaluate_readiness(&v2_no_driver, true),
            KinectReadiness::NeedsDriver {
                model: KinectModel::V2,
                also_check_power: false,
            }
        );

        let both_text = "\
OK|CM_PROB_NONE|Xbox NUI Camera|USB\\VID_045E&PID_02AE\\1
OK|CM_PROB_NONE|Kinect v2 Sensor|USB\\VID_045E&PID_02D8\\2
";
        let both_probe = KinectHardwareProbe {
            devices: parse_kinect_pnp_output(both_text),
            runtime_v1: true,
            v1_runtime_only: false,
            runtime_v2: true,
        };
        assert_eq!(
            evaluate_readiness(&both_probe, true),
            KinectReadiness::MultipleDetected
        );
        assert_eq!(
            evaluate_readiness(&both_probe, false),
            KinectReadiness::NeedsBridgeBinary {
                model: KinectModel::V1,
            }
        );

        let only_v2_runtime = KinectHardwareProbe {
            runtime_v1: false,
            runtime_v2: true,
            ..both_probe.clone()
        };
        assert_eq!(
            evaluate_readiness(&only_v2_runtime, true),
            KinectReadiness::Ready {
                model: KinectModel::V2,
            }
        );

        let both_v2_restart = KinectHardwareProbe {
            devices: parse_kinect_pnp_output(
                "OK|CM_PROB_NONE|Xbox NUI Camera|USB\\VID_045E&PID_02AE\\1\n\
                 Error|CM_PROB_NEED_RESTART|Kinect v2 Sensor|USB\\VID_045E&PID_02D8\\2\n",
            ),
            runtime_v1: true,
            v1_runtime_only: false,
            runtime_v2: true,
        };
        assert_eq!(
            evaluate_readiness(&both_v2_restart, true),
            KinectReadiness::NeedsRestart {
                model: KinectModel::V2,
            }
        );
    }

    #[test]
    fn xbox_360_v1_with_runtime_only_needs_full_sdk_but_commercial_is_ready() {
        let xbox_output = "\
RUNTIME_V1|True
RUNTIME_V1_ONLY|True
RUNTIME_V2|False
OK|CM_PROB_NONE|Kinect for Windows Camera|USB\\VID_045E&PID_02AE\\B00365215148114B
OK|CM_PROB_NONE|Kinect for Windows Device|USB\\VID_045E&PID_02B0\\6&14249081&0&2
OK|CM_PROB_NONE|USB Composite Device|USB\\VID_045E&PID_02BB\\B44883104456114B
";
        let xbox_probe = parse_probe_script_output(xbox_output);
        assert!(xbox_probe.v1_runtime_only);
        assert!(xbox_probe.is_xbox_360_v1());
        assert_eq!(
            evaluate_readiness(&xbox_probe, true),
            KinectReadiness::NeedsXbox360Sdk
        );

        let commercial_output = "\
RUNTIME_V1|True
RUNTIME_V1_ONLY|True
RUNTIME_V2|False
OK|CM_PROB_NONE|Kinect for Windows Camera|USB\\VID_045E&PID_02AE\\1
OK|CM_PROB_NONE|Kinect for Windows Device|USB\\VID_045E&PID_02BF\\2
";
        let commercial_probe = parse_probe_script_output(commercial_output);
        assert!(commercial_probe.v1_runtime_only);
        assert!(!commercial_probe.is_xbox_360_v1());
        assert_eq!(
            evaluate_readiness(&commercial_probe, true),
            KinectReadiness::Ready {
                model: KinectModel::V1,
            }
        );
    }

    #[test]
    fn model_helpers_and_additional_pids() {
        assert_eq!(KinectModel::V1.label(), "Kinect v1 (Xbox 360)");
        assert_eq!(KinectModel::V2.label(), "Kinect v2 (Xbox One)");
        assert_eq!(
            KinectModel::V1.driver_label(),
            "Kinect for Windows SDK v1.8"
        );
        assert_eq!(
            KinectModel::V2.driver_label(),
            "Kinect for Windows SDK v2.0"
        );
        assert_eq!(KinectModel::V1.driver_url(), KINECT_V1_DRIVER_URL);
        assert_eq!(KinectModel::V2.driver_url(), KINECT_V2_DRIVER_URL);
        assert_eq!(KinectModel::V1.sensor_flag(), "v1");
        assert_eq!(KinectModel::V2.sensor_flag(), "v2");

        let extra = "\
OK|CM_PROB_NONE|Sensor BF|USB\\VID_045E&PID_02BF\\1
OK|CM_PROB_NONE|Sensor C2|USB\\VID_045E&PID_02C2\\2
OK|CM_PROB_NONE|Sensor BB|USB\\VID_045E&PID_02BB\\3
OK|CM_PROB_NONE|Sensor D9|USB\\VID_045E&PID_02D9\\4
OK|CM_PROB_NONE|Not Kinect|USB\\VID_045E&PID_02B01\\5
";
        let parsed = parse_kinect_pnp_output(extra);
        assert_eq!(parsed.len(), 4);
        assert_eq!(parsed[0].model, KinectModel::V1);
        assert_eq!(parsed[0].role, KinectUsbRole::Sensor);
        assert_eq!(parsed[1].model, KinectModel::V1);
        assert_eq!(parsed[1].role, KinectUsbRole::Sensor);
        assert_eq!(parsed[2].model, KinectModel::V1);
        assert_eq!(parsed[2].role, KinectUsbRole::Sensor);
        assert_eq!(parsed[3].model, KinectModel::V2);
        assert_eq!(parsed[3].role, KinectUsbRole::Sensor);
    }

    #[test]
    fn format_probe_error_strips_video_wrapper() {
        let timeout = crate::SourceError::Video(
            std::path::PathBuf::new(),
            "powershell timed out after 6.0 s".into(),
        );
        assert_eq!(
            format_probe_error(&timeout),
            "powershell timed out after 6.0 s"
        );
    }
}
