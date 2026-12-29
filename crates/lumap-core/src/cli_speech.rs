//! Plain-text, Windows-safe CLI diagnostic formatting, JSON-lines output, and `render` target
//! validation (`cli-speaks-on-windows`).
//!
//! Keeps terminal messages understandable without colour, safe for Windows pipes and terminals
//! (no raw ANSI escapes when stdout is not a terminal), and free of new dependencies:
//! - Formats `file:line:column: message` lines and one-object-per-line `--json` records for
//!   `lumap validate`.
//! - Validates `lumap render` flags (`--cue`, `--at`, `--ambient`) so conflicting flags fail
//!   clearly and missing cues list which cues exist.
//! - Normalises terminal text without emitting raw control characters or em dashes.
//!
//! Note: Windows `AttachConsole` itself belongs strictly in the platform module
//! (`lumap-sources/src/live_input/os.rs`), not in `lumap-core`.

use crate::cues::Cue;
use std::fmt::Write as _;

/// Plain-English error when `--cue` and `--at` are supplied together.
pub const CUE_AND_AT_CONFLICT_MSG: &str = "Choose either --cue or --at, not both.";
/// Plain-English error when `--cue` or `--at` is combined with `--ambient`.
pub const AMBIENT_CONFLICT_MSG: &str = "Cannot use --cue or --at together with --ambient.";
/// Plain-English note explaining that saving from the editor drops TOML comments.
pub const COMMENTS_LOST_NOTE: &str = "lumap rewrites this file when you save. Comments are lost.";

/// Severity level for a single CLI diagnostic entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DiagnosticLevel {
    /// Hard fault that makes `lumap validate` exit non-zero.
    Error,
    /// Non-fatal warning that does not block opening the file.
    Warning,
}

impl DiagnosticLevel {
    /// Stable lowercase slug used in text and `--json` output.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
        }
    }
}

/// One validation fault or warning with optional source position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliDiagnostic {
    /// Path or display name of the checked file.
    pub file: String,
    /// Optional 1-based line number.
    pub line: Option<u32>,
    /// Optional 1-based column number.
    pub column: Option<u32>,
    /// Severity (`error` or `warning`).
    pub level: DiagnosticLevel,
    /// Plain-English explanation first, then any field detail (no quoted secret values).
    pub message: String,
}

impl CliDiagnostic {
    /// Formats `file:line:col: message` (or `file: message` when position is unknown).
    #[must_use]
    pub fn format_text_line(&self) -> String {
        let prefix = match (self.line, self.column) {
            (Some(line), Some(col)) => format!("{}:{line}:{col}", self.file),
            (Some(line), None) => format!("{}:{line}", self.file),
            (None, _) => self.file.clone(),
        };
        let clean_msg = sanitize_terminal_text(&self.message, false);
        match self.level {
            DiagnosticLevel::Error => format!("{prefix}: {clean_msg}"),
            DiagnosticLevel::Warning => format!("{prefix}: warning: {clean_msg}"),
        }
    }

    /// Formats one compact JSON object per line for `lumap validate --json`.
    #[must_use]
    pub fn format_json_line(&self) -> String {
        let is_error = matches!(self.level, DiagnosticLevel::Error);
        let line_json = self
            .line
            .map_or_else(|| "null".to_string(), |n| n.to_string());
        let col_json = self
            .column
            .map_or_else(|| "null".to_string(), |n| n.to_string());
        format!(
            "{{\"file\":\"{}\",\"line\":{line_json},\"column\":{col_json},\"error\":{is_error},\"message\":\"{}\"}}",
            escape_json_str(&self.file),
            escape_json_str(&self.message),
        )
    }
}

/// Renders all diagnostics as plain text or JSON lines and returns the process exit code.
///
/// Returns `(formatted_output, exit_code)` where `exit_code` is `0` when there are no errors
/// and `1` when at least one error is present.
#[must_use]
pub fn format_validation_report(diagnostics: &[CliDiagnostic], as_json: bool) -> (String, u8) {
    let has_error = diagnostics
        .iter()
        .any(|d| matches!(d.level, DiagnosticLevel::Error));
    let mut lines = Vec::with_capacity(diagnostics.len());
    for diag in diagnostics {
        if as_json {
            lines.push(diag.format_json_line());
        } else {
            lines.push(diag.format_text_line());
        }
    }
    let exit_code = u8::from(has_error);
    (lines.join("\n"), exit_code)
}

/// Escapes special characters for safe single-line JSON string output (no external deps).
#[must_use]
pub fn escape_json_str(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let code = u32::from(c);
                let _ = write!(out, "\\u{code:04x}");
            }
            c => out.push(c),
        }
    }
    out
}

/// Strips ANSI escape sequences and non-newline control characters when `allow_ansi` is false.
#[must_use]
pub fn sanitize_terminal_text(text: &str, allow_ansi: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            if allow_ansi {
                out.push(ch);
                continue;
            }
            if chars.peek() == Some(&'[') {
                let _ = chars.next();
                for esc in chars.by_ref() {
                    if esc.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        if ch.is_control() && ch != '\n' && ch != '\t' {
            continue;
        }
        out.push(ch);
    }
    out
}

/// Normalises bare LF line endings to CRLF for plain Windows terminals.
#[must_use]
pub fn to_crlf(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut prev_cr = false;
    for ch in text.chars() {
        if ch == '\n' && !prev_cr {
            out.push('\r');
        }
        out.push(ch);
        prev_cr = ch == '\r';
    }
    out
}

/// Resolved target requested by `lumap render`.
#[derive(Debug, Clone, PartialEq)]
pub enum RenderTarget {
    /// Default live opening state of the show.
    ShowStart,
    /// Ambient room scene shown between shows.
    Ambient,
    /// Specific cue index (0-based into `Project::cues`).
    CueIndex(usize),
    /// Specific show timestamp in seconds (`>= 0.0`).
    AtSeconds(f64),
}

/// Validates `--cue`, `--at`, and `--ambient` together and resolves any cue selector.
///
/// # Errors
///
/// Returns a plain-English explanation when flags conflict, `--at` is negative or non-finite,
/// or `--cue` does not match any cue in `cues`.
pub fn resolve_render_target(
    cues: &[Cue],
    cue_arg: Option<&str>,
    at_arg: Option<f64>,
    ambient: bool,
) -> Result<RenderTarget, String> {
    if cue_arg.is_some() && at_arg.is_some() {
        return Err(CUE_AND_AT_CONFLICT_MSG.to_string());
    }
    if ambient && (cue_arg.is_some() || at_arg.is_some()) {
        return Err(AMBIENT_CONFLICT_MSG.to_string());
    }
    if ambient {
        return Ok(RenderTarget::Ambient);
    }
    if let Some(secs) = at_arg {
        if !secs.is_finite() || secs < 0.0 {
            return Err("--at must be a number of seconds of 0 or more.".to_string());
        }
        return Ok(RenderTarget::AtSeconds(secs));
    }
    if let Some(selector) = cue_arg {
        return resolve_cue_selector(cues, selector).map(RenderTarget::CueIndex);
    }
    Ok(RenderTarget::ShowStart)
}

fn resolve_cue_selector(cues: &[Cue], selector: &str) -> Result<usize, String> {
    let trimmed = selector.trim();
    if cues.is_empty() {
        return Err("This show has no cues yet.".to_string());
    }
    if let Ok(one_based) = trimmed.parse::<usize>() {
        if one_based >= 1 && one_based <= cues.len() {
            return Ok(one_based - 1);
        }
    }
    if let Some(idx) = cues
        .iter()
        .position(|c| c.id == trimmed || c.name.eq_ignore_ascii_case(trimmed))
    {
        return Ok(idx);
    }
    let available: Vec<String> = cues
        .iter()
        .enumerate()
        .map(|(i, c)| {
            if c.name.trim().is_empty() {
                format!("{} ({})", i + 1, c.id)
            } else {
                format!("{} ({})", i + 1, c.name)
            }
        })
        .collect();
    Err(format!(
        "No cue named '{trimmed}'. Available cues: {}.",
        available.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn cue(id: &str, name: &str) -> Cue {
        Cue {
            id: id.to_string(),
            name: name.to_string(),
            fade_seconds: 1.0,
            follow_seconds: None,
            wait_for_go: false,
            role: None,
            values: BTreeMap::new(),
        }
    }

    #[test]
    fn formats_text_and_json_lines_and_sets_nonzero_exit_on_error() {
        let diags = vec![
            CliDiagnostic {
                file: "show.lumap.toml".to_string(),
                line: Some(14),
                column: Some(9),
                level: DiagnosticLevel::Error,
                message: "'opacity' must be a number from 0 to 1".to_string(),
            },
            CliDiagnostic {
                file: "show.lumap.toml".to_string(),
                line: None,
                column: None,
                level: DiagnosticLevel::Warning,
                message: "unused source".to_string(),
            },
        ];
        let (text, code) = format_validation_report(&diags, false);
        assert_eq!(code, 1);
        assert!(text.contains("show.lumap.toml:14:9: 'opacity' must be a number from 0 to 1"));
        assert!(text.contains("show.lumap.toml: warning: unused source"));

        let (json, json_code) = format_validation_report(&diags, true);
        assert_eq!(json_code, 1);
        let lines: Vec<&str> = json.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("\"line\":14,\"column\":9,\"error\":true"));
        assert!(lines[1].contains("\"line\":null,\"column\":null,\"error\":false"));
    }

    #[test]
    fn warnings_only_exit_zero_and_escape_json_safely() {
        let diags = vec![CliDiagnostic {
            file: "c:\\shows\\a.toml".to_string(),
            line: Some(2),
            column: Some(1),
            level: DiagnosticLevel::Warning,
            message: "bad \"quote\"\nline".to_string(),
        }];
        let (json, code) = format_validation_report(&diags, true);
        assert_eq!(code, 0);
        assert!(json.contains("c:\\\\shows\\\\a.toml"));
        assert!(json.contains("bad \\\"quote\\\"\\nline"));
    }

    #[test]
    fn strips_ansi_escapes_and_normalises_crlf() {
        let colored = "\x1b[31mError\x1b[0m: missing file";
        assert_eq!(
            sanitize_terminal_text(colored, false),
            "Error: missing file"
        );
        assert_eq!(sanitize_terminal_text(colored, true), colored);
        assert_eq!(to_crlf("a\nb\r\nc"), "a\r\nb\r\nc");
    }

    #[test]
    fn resolves_render_targets_and_names_available_cues_when_missing() {
        let cues = vec![cue("c1", "Opening"), cue("c2", "Finale")];
        assert_eq!(
            resolve_render_target(&cues, Some("2"), None, false),
            Ok(RenderTarget::CueIndex(1))
        );
        assert_eq!(
            resolve_render_target(&cues, Some("opening"), None, false),
            Ok(RenderTarget::CueIndex(0))
        );
        assert_eq!(
            resolve_render_target(&cues, None, Some(12.5), false),
            Ok(RenderTarget::AtSeconds(12.5))
        );
        assert_eq!(
            resolve_render_target(&cues, None, None, true),
            Ok(RenderTarget::Ambient)
        );
        assert_eq!(
            resolve_render_target(&cues, Some("1"), Some(5.0), false),
            Err(CUE_AND_AT_CONFLICT_MSG.to_string())
        );
        assert_eq!(
            resolve_render_target(&cues, Some("1"), None, true),
            Err(AMBIENT_CONFLICT_MSG.to_string())
        );
        let missing = resolve_render_target(&cues, Some("99"), None, false);
        assert!(matches!(missing, Err(ref msg) if msg.contains("1 (Opening), 2 (Finale)")));
    }

    #[test]
    fn all_copy_has_no_em_dashes() {
        for s in [
            CUE_AND_AT_CONFLICT_MSG,
            AMBIENT_CONFLICT_MSG,
            COMMENTS_LOST_NOTE,
        ] {
            assert!(!s.contains('\u{2014}'));
        }
    }
}
