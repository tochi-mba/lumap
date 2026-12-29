//! Capability sandbox and execution bounds for made and shared things.
//!
//! A made thing that comes from someone else (or is built inside lumap) can only read the
//! [`RoomInput`]s lumap explicitly hands it. It cannot read files, reach the network, capture raw
//! camera pictures, override safety limits, run arbitrary code, nest recipes unboundedly, loop
//! past [`MAX_LOOP_ITERATIONS`], or overrun its frame time budget.

use super::safety::DEFAULT_BUDGET_MS;
use super::{MadeThing, RoomInput};
use std::fmt;

/// Maximum TOML nesting depth accepted inside `MadeThing::recipe`.
pub const MAX_RECIPE_DEPTH: usize = 8;

/// Maximum number of TOML values inspected inside `MadeThing::recipe`.
pub const MAX_RECIPE_NODES: usize = 512;

/// Maximum loop or repeat count allowed inside a made thing's recipe.
pub const MAX_LOOP_ITERATIONS: u64 = 1024;

/// Maximum size in bytes of a made shader file (matches `made_shader::LONGEST`).
pub const MAX_SHADER_BYTES: usize = 64 * 1024;

/// Capabilities that a made or shared thing is never allowed to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ForbiddenCapability {
    /// Reading or writing files on disk.
    FileSystem,
    /// Opening sockets or fetching addresses over a network.
    Network,
    /// Accessing raw camera frames instead of lumap's prepared room inputs.
    RawCameraFrame,
    /// Attempting to weaken or bypass lumap's output safety limits or blackout.
    SafetyOverride,
    /// Running arbitrary shell commands, scripts, or native plugins.
    RawCode,
}

impl ForbiddenCapability {
    /// Plain-English name for user-facing refusal messages.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::FileSystem => "files on this computer",
            Self::Network => "the network",
            Self::RawCameraFrame => "the raw camera picture",
            Self::SafetyOverride => "lumap's safety limits",
            Self::RawCode => "arbitrary code",
        }
    }
}

/// Reason a made or shared thing was stopped by the sandbox.
#[derive(Debug, Clone, PartialEq)]
pub enum SandboxViolation {
    /// The recipe asked for a forbidden capability.
    ForbiddenCapability {
        /// Capability that was blocked.
        capability: ForbiddenCapability,
        /// Dotted key path inside `recipe`.
        where_at: String,
        /// Plain explanation of what matched.
        detail: String,
    },
    /// The recipe nested deeper than `max_depth`.
    RecipeTooDeep {
        /// Maximum allowed nesting depth.
        max_depth: usize,
    },
    /// The recipe held more values than `max_nodes`.
    RecipeTooLarge {
        /// Maximum allowed value count.
        max_nodes: usize,
    },
    /// A loop or repeat count exceeded `limit`.
    LoopBoundExceeded {
        /// Requested iteration count.
        iterations: u64,
        /// Maximum allowed iterations.
        limit: u64,
    },
    /// Measured execution duration exceeded the frame budget (or was invalid).
    TimeBudgetExceeded {
        /// Measured duration in milliseconds.
        elapsed_ms: f64,
        /// Allowed frame budget in milliseconds.
        budget_ms: f64,
    },
    /// A shader source exceeded `limit` bytes.
    ShaderTooLarge {
        /// Measured size in bytes.
        bytes: usize,
        /// Maximum allowed size in bytes.
        limit: usize,
    },
}

impl fmt::Display for SandboxViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ForbiddenCapability {
                capability,
                where_at,
                detail,
            } => write!(
                f,
                "Blocked at \"{where_at}\": made things cannot use {} ({detail}).",
                capability.label()
            ),
            Self::RecipeTooDeep { max_depth } => {
                write!(
                    f,
                    "This recipe is nested too deeply (limit: {max_depth} levels)."
                )
            }
            Self::RecipeTooLarge { max_nodes } => {
                write!(
                    f,
                    "This recipe is too large to check safely (limit: {max_nodes} items)."
                )
            }
            Self::LoopBoundExceeded { iterations, limit } => {
                write!(
                    f,
                    "Loop count {iterations} exceeds the safe limit of {limit}."
                )
            }
            Self::TimeBudgetExceeded {
                elapsed_ms,
                budget_ms,
            } => {
                if elapsed_ms.is_finite() {
                    write!(
                        f,
                        "Took {elapsed_ms:.2} ms, exceeding the {budget_ms:.1} ms frame budget."
                    )
                } else {
                    write!(
                        f,
                        "Reported an invalid frame time (budget: {budget_ms:.1} ms)."
                    )
                }
            }
            Self::ShaderTooLarge { bytes, limit } => {
                write!(
                    f,
                    "Shader file is {bytes} bytes, exceeding the {limit}-byte limit."
                )
            }
        }
    }
}

/// Bounds enforced when validating or running a made thing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SandboxPolicy {
    /// True when the thing came from someone else (shared/installed).
    pub is_shared: bool,
    /// Per-frame execution time budget in milliseconds.
    pub frame_budget_ms: f64,
    /// Maximum allowed loop or repeat iterations inside a recipe.
    pub max_loop_iterations: u64,
    /// Maximum allowed TOML nesting depth.
    pub max_recipe_depth: usize,
    /// Maximum allowed TOML value count.
    pub max_recipe_nodes: usize,
}

impl Default for SandboxPolicy {
    fn default() -> Self {
        Self::for_local()
    }
}

impl SandboxPolicy {
    /// Default sandbox for a thing made on this computer.
    #[must_use]
    pub const fn for_local() -> Self {
        Self {
            is_shared: false,
            frame_budget_ms: DEFAULT_BUDGET_MS,
            max_loop_iterations: MAX_LOOP_ITERATIONS,
            max_recipe_depth: MAX_RECIPE_DEPTH,
            max_recipe_nodes: MAX_RECIPE_NODES,
        }
    }

    /// Strict sandbox for any thing received or installed from someone else.
    #[must_use]
    pub const fn for_shared() -> Self {
        Self {
            is_shared: true,
            frame_budget_ms: DEFAULT_BUDGET_MS,
            max_loop_iterations: MAX_LOOP_ITERATIONS,
            max_recipe_depth: MAX_RECIPE_DEPTH,
            max_recipe_nodes: MAX_RECIPE_NODES,
        }
    }

    /// The exact room inputs lumap may hand to `thing` (never files, network, or raw camera).
    #[must_use]
    pub fn allowed_inputs(&self, thing: &MadeThing) -> Vec<RoomInput> {
        let _ = self;
        thing.inputs.keys().copied().collect()
    }
}

/// Validates that `thing` stays strictly inside `policy` with an iterative, bounded scan.
///
/// # Errors
///
/// Returns every [`SandboxViolation`] found in `thing.recipe`.
pub fn check_made_sandbox(
    thing: &MadeThing,
    policy: &SandboxPolicy,
) -> Result<(), Vec<SandboxViolation>> {
    let mut violations = Vec::new();
    let mut nodes_seen = 0usize;
    let mut stack: Vec<(String, usize, &toml::Value)> = thing
        .recipe
        .iter()
        .map(|(k, v)| (k.clone(), 1usize, v))
        .collect();

    while let Some((path, depth, value)) = stack.pop() {
        nodes_seen = nodes_seen.saturating_add(1);
        if nodes_seen > policy.max_recipe_nodes {
            violations.push(SandboxViolation::RecipeTooLarge {
                max_nodes: policy.max_recipe_nodes,
            });
            break;
        }
        if depth > policy.max_recipe_depth {
            violations.push(SandboxViolation::RecipeTooDeep {
                max_depth: policy.max_recipe_depth,
            });
            continue;
        }
        let leaf_key = path.rsplit('.').next().unwrap_or(path.as_str());
        check_key(leaf_key, &path, policy, &mut violations);
        match value {
            toml::Value::String(text) => check_string_value(text, &path, &mut violations),
            toml::Value::Integer(n) => check_integer_value(leaf_key, *n, policy, &mut violations),
            toml::Value::Table(table) => {
                for (k, child) in table {
                    stack.push((format!("{path}.{k}"), depth.saturating_add(1), child));
                }
            }
            toml::Value::Array(items) => {
                for (idx, child) in items.iter().enumerate() {
                    stack.push((format!("{path}[{idx}]"), depth.saturating_add(1), child));
                }
            }
            toml::Value::Float(_) | toml::Value::Boolean(_) | toml::Value::Datetime(_) => {}
        }
    }

    if violations.is_empty() {
        Ok(())
    } else {
        Err(violations)
    }
}

/// Checks that an execution duration stayed finite, non-negative, and within `budget_ms`.
///
/// # Errors
///
/// Returns [`SandboxViolation::TimeBudgetExceeded`] when `elapsed_ms` is invalid or over budget.
pub fn check_time_bound(elapsed_ms: f64, budget_ms: f64) -> Result<(), SandboxViolation> {
    let budget = if budget_ms.is_finite() && budget_ms > 0.0 {
        budget_ms
    } else {
        DEFAULT_BUDGET_MS
    };
    if elapsed_ms.is_finite() && elapsed_ms >= 0.0 && elapsed_ms <= budget {
        Ok(())
    } else {
        Err(SandboxViolation::TimeBudgetExceeded {
            elapsed_ms,
            budget_ms: budget,
        })
    }
}

/// Checks that a requested loop or repeat count fits within `limit`.
///
/// # Errors
///
/// Returns [`SandboxViolation::LoopBoundExceeded`] when `iterations > limit`.
pub const fn check_loop_bound(iterations: u64, limit: u64) -> Result<(), SandboxViolation> {
    if iterations <= limit {
        Ok(())
    } else {
        Err(SandboxViolation::LoopBoundExceeded { iterations, limit })
    }
}

/// Checks that a shader file fits within [`MAX_SHADER_BYTES`].
///
/// # Errors
///
/// Returns [`SandboxViolation::ShaderTooLarge`] when `bytes > MAX_SHADER_BYTES`.
pub const fn check_shader_size(bytes: usize) -> Result<(), SandboxViolation> {
    if bytes <= MAX_SHADER_BYTES {
        Ok(())
    } else {
        Err(SandboxViolation::ShaderTooLarge {
            bytes,
            limit: MAX_SHADER_BYTES,
        })
    }
}

fn check_key(
    key: &str,
    path: &str,
    policy: &SandboxPolicy,
    violations: &mut Vec<SandboxViolation>,
) {
    let clean = key.split('[').next().unwrap_or(key).to_ascii_lowercase();
    if is_safety_override_key(&clean) {
        violations.push(SandboxViolation::ForbiddenCapability {
            capability: ForbiddenCapability::SafetyOverride,
            where_at: path.to_owned(),
            detail: format!("key \"{clean}\" cannot alter safety limits"),
        });
    } else if is_filesystem_key(&clean) {
        violations.push(SandboxViolation::ForbiddenCapability {
            capability: ForbiddenCapability::FileSystem,
            where_at: path.to_owned(),
            detail: format!("key \"{clean}\" asks for file access"),
        });
    } else if is_network_key(&clean) {
        violations.push(SandboxViolation::ForbiddenCapability {
            capability: ForbiddenCapability::Network,
            where_at: path.to_owned(),
            detail: format!("key \"{clean}\" asks for network access"),
        });
    } else if is_raw_camera_key(&clean) {
        violations.push(SandboxViolation::ForbiddenCapability {
            capability: ForbiddenCapability::RawCameraFrame,
            where_at: path.to_owned(),
            detail: format!("key \"{clean}\" asks for raw camera pixels"),
        });
    } else if policy.is_shared && is_raw_code_key(&clean) {
        violations.push(SandboxViolation::ForbiddenCapability {
            capability: ForbiddenCapability::RawCode,
            where_at: path.to_owned(),
            detail: format!("shared things cannot carry \"{clean}\""),
        });
    }
}

fn check_string_value(text: &str, path: &str, violations: &mut Vec<SandboxViolation>) {
    let lower = text.trim().to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("ws://")
        || lower.starts_with("wss://")
        || lower.starts_with("ftp://")
        || lower.starts_with("tcp://")
        || lower.starts_with("udp://")
    {
        violations.push(SandboxViolation::ForbiddenCapability {
            capability: ForbiddenCapability::Network,
            where_at: path.to_owned(),
            detail: "contains a network address".to_owned(),
        });
    } else if looks_like_filesystem_path(&lower) {
        violations.push(SandboxViolation::ForbiddenCapability {
            capability: ForbiddenCapability::FileSystem,
            where_at: path.to_owned(),
            detail: "contains a filesystem path".to_owned(),
        });
    }
    if matches!(
        lower.as_str(),
        "raw_camera" | "camera_frame" | "camera_image" | "camera_pixels" | "webcam_frame"
    ) {
        violations.push(SandboxViolation::ForbiddenCapability {
            capability: ForbiddenCapability::RawCameraFrame,
            where_at: path.to_owned(),
            detail: "requests raw camera pixels".to_owned(),
        });
    }
}

fn check_integer_value(
    key: &str,
    n: i64,
    policy: &SandboxPolicy,
    violations: &mut Vec<SandboxViolation>,
) {
    let clean = key.split('[').next().unwrap_or(key).to_ascii_lowercase();
    if !matches!(
        clean.as_str(),
        "iterations" | "max_iterations" | "loop_count" | "repeat"
    ) {
        return;
    }
    if n < 0 {
        violations.push(SandboxViolation::LoopBoundExceeded {
            iterations: u64::MAX,
            limit: policy.max_loop_iterations,
        });
        return;
    }
    if let Ok(count) = u64::try_from(n) {
        if let Err(v) = check_loop_bound(count, policy.max_loop_iterations) {
            violations.push(v);
        }
    }
}

fn looks_like_filesystem_path(lower: &str) -> bool {
    let bytes = lower.as_bytes();
    let has_drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'/' || bytes[2] == b'\\');
    lower.starts_with("file://")
        || lower.starts_with("\\\\")
        || lower.starts_with("/etc/")
        || lower.starts_with("/usr/")
        || lower.starts_with("/var/")
        || lower.starts_with("/home/")
        || lower.starts_with("/users/")
        || lower.contains("../")
        || lower.contains("..\\")
        || has_drive
}

fn is_safety_override_key(key: &str) -> bool {
    matches!(
        key,
        "lift_white_cap"
            | "allow_fast_strobe"
            | "disable_eye_patches"
            | "eye_patches"
            | "bypass_safety"
            | "disable_flash_limit"
            | "flash_limit"
            | "max_flashes_per_second"
            | "blackout_override"
            | "ignore_blackout"
            | "override_safety"
    )
}

fn is_filesystem_key(key: &str) -> bool {
    matches!(
        key,
        "read_file" | "write_file" | "file_path" | "open_file" | "fs" | "folder_path" | "directory"
    )
}

fn is_network_key(key: &str) -> bool {
    matches!(
        key,
        "url"
            | "endpoint"
            | "http"
            | "https"
            | "fetch"
            | "socket"
            | "tcp"
            | "udp"
            | "websocket"
            | "network"
            | "dns"
    )
}

fn is_raw_camera_key(key: &str) -> bool {
    matches!(
        key,
        "raw_camera"
            | "camera_frame"
            | "camera_image"
            | "camera_pixels"
            | "webcam_frame"
            | "video_capture"
            | "capture_device"
    )
}

fn is_raw_code_key(key: &str) -> bool {
    matches!(
        key,
        "raw_code" | "shell" | "command" | "exec" | "eval" | "script" | "subprocess" | "dylib"
    )
}

#[cfg(test)]
#[path = "sandbox_tests.rs"]
mod tests;
