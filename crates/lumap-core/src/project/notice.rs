//! The notifications banner's and glow's defaults.

pub(super) fn default_notice_amber() -> [f32; 4] {
    [1.0, 0.82, 0.55, 1.0]
}

pub(super) fn default_notice_peak() -> f32 {
    0.6
}

pub(super) fn default_notice_speed() -> f32 {
    2.5
}

pub(super) fn default_notice_passes() -> u32 {
    2
}

pub(super) fn default_notice_wide() -> f32 {
    4.0
}

/// A notification picture's brightness cap when none is given.
pub const NOTICE_IMAGE_PEAK: f32 = 0.6;

pub(super) fn default_notice_image_peak() -> f32 {
    NOTICE_IMAGE_PEAK
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
pub(super) fn is_notice_image_peak(v: &f32) -> bool {
    (*v - NOTICE_IMAGE_PEAK).abs() < f32::EPSILON
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
pub(super) fn is_true(v: &bool) -> bool {
    *v
}
