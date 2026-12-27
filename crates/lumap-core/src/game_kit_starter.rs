//! Starter-project manifest validation, template file metadata, "Check my game" diagnostics,
//! and ten-minute guide steps for Unity and Godot exports.
//!
//! Reuses [`crate::game::DEFAULT_SPOUT_SENDER`], [`crate::game::DEFAULT_OSC_HOST`], and
//! [`crate::game::DEFAULT_OSC_PORT`] directly (zero duplication). Refuses unsafe export paths
//! (`..`, absolute paths, control characters), checks that Unity exports include the KlakSpout
//! registry inside `Packages/manifest.json`, and keeps engine-verification claims strictly
//! honest until someone runs the starter project inside Unity or Godot.

use crate::game::{DEFAULT_OSC_HOST, DEFAULT_OSC_PORT, DEFAULT_SPOUT_SENDER};
use serde::{Deserialize, Serialize};

/// Format version for exported starter manifests.
pub const STARTER_MANIFEST_VERSION: u32 = 1;
/// KlakSpout scoped registry host required inside Unity's `Packages/manifest.json`.
pub const KLAKSPOUT_REGISTRY_URL: &str = "https://registry.npmjs.com";
/// KlakSpout package name referenced in Unity's `Packages/manifest.json`.
pub const KLAKSPOUT_PACKAGE: &str = "jp.keijiro.klak.spout";
/// Opening step required at the start of both engine guides.
pub const GUIDE_OPENING_STEP: &str = "Open lumap, go to Interactive, open the Game card, open For game developers, and press Export Complete Game Kit.";

/// Target game engine for a starter export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StarterEngine {
    /// Unity (2022.3 LTS / Unity 6).
    Unity,
    /// Godot 4 with `spout-gd`.
    Godot4,
}

impl StarterEngine {
    /// Display name shown in the guide and export dialog.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Unity => "Unity",
            Self::Godot4 => "Godot 4",
        }
    }
}

/// One file included in an exported starter project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StarterFile {
    /// Relative forward-slash path inside the exported zip/folder.
    pub relative_path: String,
    /// File contents (checked non-empty during validation).
    pub contents: String,
}

/// Manifest describing a complete exported starter project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StarterManifest {
    /// Manifest format version (always [`STARTER_MANIFEST_VERSION`]).
    pub version: u32,
    /// Target engine.
    pub engine: StarterEngine,
    /// Expected Spout sender name.
    pub spout_sender: String,
    /// OSC destination host.
    pub osc_host: String,
    /// OSC destination port (must be non-zero).
    pub osc_port: u16,
    /// Honest note stating which engine versions were actually tested by a person.
    pub verified_versions_note: String,
    /// Files written into the starter folder.
    pub files: Vec<StarterFile>,
}

/// Builds a minimal default [`StarterManifest`] metadata skeleton for `engine`.
///
/// Marks `verified_versions_note` honestly as not yet verified in the engine editor.
#[must_use]
pub fn default_starter_manifest(engine: StarterEngine, stage_json: &str) -> StarterManifest {
    let files = match engine {
        StarterEngine::Unity => vec![
            StarterFile {
                relative_path: "Packages/manifest.json".to_string(),
                contents: format!(
                    "{{\n  \"scopedRegistries\": [{{\"name\": \"Keijiro\", \"url\": \"{KLAKSPOUT_REGISTRY_URL}\", \"scopes\": [\"jp.keijiro\"]}}],\n  \"dependencies\": {{\"{KLAKSPOUT_PACKAGE}\": \"2.0.2\"}}\n}}"
                ),
            },
            StarterFile {
                relative_path: "Assets/lumap/stage.json".to_string(),
                contents: stage_json.to_string(),
            },
            StarterFile {
                relative_path: "Assets/lumap/LumapSpout.cs".to_string(),
                contents: "// Generated LumapSpout starter script.".to_string(),
            },
            StarterFile {
                relative_path: "Assets/lumap/LumapInput.cs".to_string(),
                contents: "// Generated LumapInput starter script.".to_string(),
            },
            StarterFile {
                relative_path: "Assets/Scenes/Main.unity".to_string(),
                contents: "%YAML 1.1\n# Generated starter scene placeholder.".to_string(),
            },
        ],
        StarterEngine::Godot4 => vec![
            StarterFile {
                relative_path: "project.godot".to_string(),
                contents: "[application]\nconfig/name=\"lumap-starter\"".to_string(),
            },
            StarterFile {
                relative_path: "lumap/stage.json".to_string(),
                contents: stage_json.to_string(),
            },
            StarterFile {
                relative_path: "lumap/LumapSpout.gd".to_string(),
                contents: "# Generated LumapSpout starter script.".to_string(),
            },
            StarterFile {
                relative_path: "lumap/LumapInput.gd".to_string(),
                contents: "# Generated LumapInput starter script.".to_string(),
            },
            StarterFile {
                relative_path: "main.tscn".to_string(),
                contents: "[gd_scene format=3]".to_string(),
            },
        ],
    };
    StarterManifest {
        version: STARTER_MANIFEST_VERSION,
        engine,
        spout_sender: DEFAULT_SPOUT_SENDER.to_string(),
        osc_host: DEFAULT_OSC_HOST.to_string(),
        osc_port: DEFAULT_OSC_PORT,
        verified_versions_note: "Not yet tested inside the engine editor on a physical rig."
            .to_string(),
        files,
    }
}

/// Validates safety, required files, registry entries, and network fields of `manifest`.
pub fn validate_starter_manifest(manifest: &StarterManifest) -> Result<(), Vec<String>> {
    let mut issues = Vec::new();
    if manifest.version > STARTER_MANIFEST_VERSION {
        issues.push("Starter manifest was made by a newer lumap.".to_string());
    }
    if manifest.spout_sender.trim().is_empty() {
        issues.push("Spout sender name cannot be empty.".to_string());
    }
    if manifest.osc_host.trim().is_empty() || manifest.osc_port == 0 {
        issues.push("OSC host and non-zero port are required.".to_string());
    }
    for file in &manifest.files {
        if !is_safe_relative_path(&file.relative_path) {
            issues.push(format!("Unsafe export path: '{}'.", file.relative_path));
        }
        if file.contents.trim().is_empty() {
            issues.push(format!(
                "Empty file in starter export: '{}'.",
                file.relative_path
            ));
        }
    }
    let has_file = |suffix: &str| {
        manifest
            .files
            .iter()
            .any(|f| f.relative_path.ends_with(suffix))
    };
    if !has_file("stage.json") {
        issues.push("Missing stage.json inside starter project.".to_string());
    }
    match manifest.engine {
        StarterEngine::Unity => {
            if !has_file("LumapSpout.cs") {
                issues.push("Missing LumapSpout.cs.".to_string());
            }
            if !has_file("LumapInput.cs") {
                issues.push("Missing LumapInput.cs.".to_string());
            }
            let reg_ok = manifest
                .files
                .iter()
                .find(|f| f.relative_path == "Packages/manifest.json")
                .is_some_and(|f| {
                    f.contents.contains(KLAKSPOUT_REGISTRY_URL)
                        && f.contents.contains(KLAKSPOUT_PACKAGE)
                });
            if !reg_ok {
                issues.push(
                    "Unity Packages/manifest.json must include the KlakSpout registry and package."
                        .to_string(),
                );
            }
        }
        StarterEngine::Godot4 => {
            if !has_file("project.godot") {
                issues.push("Missing project.godot.".to_string());
            }
            if !has_file("LumapSpout.gd") {
                issues.push("Missing LumapSpout.gd.".to_string());
            }
            if !has_file("LumapInput.gd") {
                issues.push("Missing LumapInput.gd.".to_string());
            }
        }
    }
    if issues.is_empty() {
        Ok(())
    } else {
        Err(issues)
    }
}

/// Live signal summary feeding the "Check my game" checklist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameCheckInput<'a> {
    /// Expected Spout sender name.
    pub expected_sender: &'a str,
    /// True when the Spout sender is currently connected.
    pub sender_connected: bool,
    /// True when non-black pixels are arriving on the video feed.
    pub receiving_lit_pixels: bool,
    /// True when at least one OSC input message arrived recently.
    pub receiving_input: bool,
    /// Destination host displayed in missing-input recovery text.
    pub osc_host: &'a str,
    /// Destination port displayed in missing-input recovery text.
    pub osc_port: u16,
}

/// Status of one row in "Check my game".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameCheckRow {
    /// Plain check label.
    pub label: &'static str,
    /// True when the check passed.
    pub ok: bool,
    /// Plain message naming what to do when `!ok`.
    pub detail: String,
}

/// Evaluates the three essential connection checks shown on the Game card.
#[must_use]
pub fn check_my_game(input: &GameCheckInput<'_>) -> Vec<GameCheckRow> {
    let sender = if input.expected_sender.trim().is_empty() {
        DEFAULT_SPOUT_SENDER
    } else {
        input.expected_sender.trim()
    };
    vec![
        GameCheckRow {
            label: "Spout video sender",
            ok: input.sender_connected,
            detail: if input.sender_connected {
                format!("Connected to '{sender}'.")
            } else {
                format!("Waiting for Spout sender '{sender}'. Check that both names match.")
            },
        },
        GameCheckRow {
            label: "Picture on the wall",
            ok: input.sender_connected && input.receiving_lit_pixels,
            detail: if input.sender_connected && input.receiving_lit_pixels {
                "Receiving lit frames.".to_string()
            } else {
                "Picture is black. Check the game camera output texture and vertical flip."
                    .to_string()
            },
        },
        GameCheckRow {
            label: "Input from lumap",
            ok: input.receiving_input,
            detail: if input.receiving_input {
                format!("Sending to {}:{}.", input.osc_host, input.osc_port)
            } else {
                format!(
                    "No input messages seen for {}:{}. Check the port number and firewall.",
                    input.osc_host, input.osc_port
                )
            },
        },
    ]
}

/// One numbered step in the ten-minute starter guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuideStep {
    /// Step number from 1.
    pub number: u8,
    /// Single action to perform.
    pub action: &'static str,
    /// What to try if that step fails.
    pub if_it_fails: &'static str,
}

/// Returns the numbered ten-minute guide steps for `engine`.
#[must_use]
pub const fn starter_guide_steps(engine: StarterEngine) -> [GuideStep; 4] {
    match engine {
        StarterEngine::Unity => [
            GuideStep {
                number: 1,
                action: GUIDE_OPENING_STEP,
                if_it_fails: "Make sure at least one surface is mapped on the wall first.",
            },
            GuideStep {
                number: 2,
                action: "Open the exported Unity folder in Unity Hub.",
                if_it_fails:
                    "If KlakSpout is missing, check Packages/manifest.json has the registry entry.",
            },
            GuideStep {
                number: 3,
                action: "Open Assets/Scenes/Main.unity and press Play.",
                if_it_fails: "If lumap shows 'Waiting for Spout sender', check both names match.",
            },
            GuideStep {
                number: 4,
                action: "Open Check my game in lumap and confirm video and input are green.",
                if_it_fails: "If upside down, flip the vertical option on LumapSpout.",
            },
        ],
        StarterEngine::Godot4 => [
            GuideStep {
                number: 1,
                action: GUIDE_OPENING_STEP,
                if_it_fails: "Make sure at least one surface is mapped on the wall first.",
            },
            GuideStep {
                number: 2,
                action: "Import project.godot inside Godot 4.",
                if_it_fails: "Confirm the spout-gd plugin is enabled in Project Settings.",
            },
            GuideStep {
                number: 3,
                action: "Open main.tscn and press Run.",
                if_it_fails: "If lumap shows 'Waiting for Spout sender', check both names match.",
            },
            GuideStep {
                number: 4,
                action: "Open Check my game in lumap and confirm video and input are green.",
                if_it_fails:
                    "If the wall is black, confirm your main viewport feeds the Spout sender.",
            },
        ],
    }
}

fn is_safe_relative_path(path: &str) -> bool {
    if path.is_empty()
        || path.starts_with('/')
        || path.starts_with('\\')
        || path.contains('\\')
        || path.contains(':')
        || path.chars().any(char::is_control)
    {
        return false;
    }
    path.split('/')
        .all(|seg| !seg.is_empty() && seg != "." && seg != "..")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unity_and_godot_starters_pass_manifest_validation() {
        let unity = default_starter_manifest(StarterEngine::Unity, r#"{"surfaces":[]}"#);
        let godot = default_starter_manifest(StarterEngine::Godot4, r#"{"surfaces":[]}"#);
        assert!(validate_starter_manifest(&unity).is_ok());
        assert!(validate_starter_manifest(&godot).is_ok());
    }

    #[test]
    fn rejects_path_traversal_absolute_paths_and_empty_files() {
        let mut bad = default_starter_manifest(StarterEngine::Godot4, r#"{}"#);
        bad.files.push(StarterFile {
            relative_path: "../evil.gd".into(),
            contents: "x".into(),
        });
        bad.files.push(StarterFile {
            relative_path: "/abs/file.txt".into(),
            contents: "   ".into(),
        });
        let errs = validate_starter_manifest(&bad)
            .err()
            .unwrap_or_else(|| panic!("expected validation errors"));
        assert!(errs.iter().any(|e| e.contains("../evil.gd")));
        assert!(errs.iter().any(|e| e.contains("/abs/file.txt")));
        assert!(errs.iter().any(|e| e.contains("Empty file")));
    }

    #[test]
    fn rejects_unity_manifest_missing_klakspout_registry_and_bad_port() {
        let mut bad = default_starter_manifest(StarterEngine::Unity, r#"{}"#);
        bad.osc_port = 0;
        if let Some(pkg) = bad
            .files
            .iter_mut()
            .find(|f| f.relative_path == "Packages/manifest.json")
        {
            pkg.contents = "{}".into();
        }
        let errs = validate_starter_manifest(&bad)
            .err()
            .unwrap_or_else(|| panic!("expected unity errors"));
        assert!(errs.iter().any(|e| e.contains("KlakSpout")));
        assert!(errs.iter().any(|e| e.contains("non-zero port")));
    }

    #[test]
    fn check_my_game_reports_waiting_sender_and_missing_input() {
        let rows = check_my_game(&GameCheckInput {
            expected_sender: "lumap-game",
            sender_connected: false,
            receiving_lit_pixels: false,
            receiving_input: false,
            osc_host: DEFAULT_OSC_HOST,
            osc_port: DEFAULT_OSC_PORT,
        });
        assert_eq!(rows.len(), 3);
        assert!(
            !rows[0].ok
                && rows[0]
                    .detail
                    .contains("Waiting for Spout sender 'lumap-game'")
        );
        assert!(!rows[1].ok && rows[1].detail.contains("black"));
        assert!(!rows[2].ok && rows[2].detail.contains("9001"));
    }

    #[test]
    fn guide_steps_start_at_export_button_and_carry_recovery_hints() {
        for engine in [StarterEngine::Unity, StarterEngine::Godot4] {
            let steps = starter_guide_steps(engine);
            assert_eq!(steps[0].action, GUIDE_OPENING_STEP);
            for s in steps {
                assert!(!s.action.is_empty());
                assert!(!s.if_it_fails.is_empty());
            }
        }
    }

    #[test]
    fn reuses_canonical_defaults_and_marks_engine_testing_honest() {
        let m = default_starter_manifest(StarterEngine::Unity, r#"{}"#);
        assert_eq!(m.spout_sender, DEFAULT_SPOUT_SENDER);
        assert_eq!(m.osc_host, DEFAULT_OSC_HOST);
        assert_eq!(m.osc_port, DEFAULT_OSC_PORT);
        assert!(m.verified_versions_note.contains("Not yet tested"));
    }
}
