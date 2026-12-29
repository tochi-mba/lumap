//! Per-pair camera slide-correction summary persisted in `scan.toml`.

use serde::{Deserialize, Serialize};

/// Per-pair camera slide-correction summary stored inside `scan.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SteadyInfo {
    /// Verdict: `"steady"`, `"corrected"`, or `"unsafe"`.
    pub status: String,
    /// Stripe pairs checked.
    pub pairs_checked: usize,
    /// Stripe pairs corrected with a validated slide field.
    pub pairs_corrected: usize,
    /// Stripe pairs split into separate pattern and inverse fields (> 0.2 px apart).
    #[serde(default)]
    pub pairs_split: usize,
    /// Decode rounds run (`1` when Round 2 was not needed, `2` when re-decoded).
    #[serde(default)]
    pub rounds: usize,
    /// Total Evidence A stripe-edge observations gathered in Round 2.
    #[serde(default)]
    pub evidence_a_edges: usize,
    /// Largest node shift magnitude across corrected pairs (camera pixels).
    pub max_shift_px: f64,
    /// Mean held-out RMS error before correction (camera pixels).
    pub rms_before_px: f64,
    /// Mean held-out RMS error after correction (camera pixels).
    pub rms_after_px: f64,
    /// Accepted field size (max node shift, camera px) for each checked pair in projection order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pair_shifts_px: Vec<f64>,
    /// Plain detail line when not corrected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl From<&lumap_vision::graycode::SteadySummary> for SteadyInfo {
    fn from(s: &lumap_vision::graycode::SteadySummary) -> Self {
        use lumap_vision::graycode::SteadyStatus as S;
        let status = match s.status {
            S::Steady => "steady",
            S::Corrected => "corrected",
            S::Unsafe => "unsafe",
        };
        Self {
            status: status.into(),
            pairs_checked: s.pairs_checked,
            pairs_corrected: s.pairs_corrected,
            pairs_split: s.pairs_split,
            rounds: s.rounds,
            evidence_a_edges: s.evidence_a_edges,
            max_shift_px: s.max_shift_px,
            rms_before_px: s.rms_before_px,
            rms_after_px: s.rms_after_px,
            pair_shifts_px: s.pair_shifts_px.clone(),
            detail: s.detail.map(Into::into),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_vision::graycode::{SteadyStatus, SteadySummary};

    #[test]
    fn steady_info_round_trips_and_defaults_legacy_toml() {
        let summary = SteadySummary {
            status: SteadyStatus::Corrected,
            pairs_checked: 3,
            pairs_corrected: 2,
            pairs_split: 1,
            rounds: 2,
            evidence_a_edges: 240,
            max_shift_px: 0.45,
            rms_before_px: 0.38,
            rms_after_px: 0.08,
            pair_shifts_px: vec![0.45, 0.0, 0.22],
            detail: None,
        };
        let info = SteadyInfo::from(&summary);
        let text = toml::to_string(&info).unwrap_or_else(|e| panic!("{e}"));
        let back: SteadyInfo = toml::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(back, info);

        let legacy = r#"
status = "steady"
pairs_checked = 6
pairs_corrected = 0
max_shift_px = 0.0
rms_before_px = 0.01
rms_after_px = 0.01
detail = "The camera's picture was steady: nothing to correct"
"#;
        let old: SteadyInfo = toml::from_str(legacy).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(old.pairs_split, 0);
        assert_eq!(old.rounds, 0);
        assert_eq!(old.evidence_a_edges, 0);
        assert!(old.pair_shifts_px.is_empty());
    }
}
