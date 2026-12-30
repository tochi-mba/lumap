//! Shared serde default and `skip_serializing_if` predicate helpers.

/// Default value helper returning `true`.
#[must_use]
pub const fn default_true() -> bool {
    true
}

/// Serde `skip_serializing_if` predicate matching `true`.
#[allow(clippy::trivially_copy_pass_by_ref)]
#[must_use]
pub fn is_true(v: &bool) -> bool {
    *v
}

/// Serde `skip_serializing_if` predicate matching `false`.
#[allow(clippy::trivially_copy_pass_by_ref)]
#[must_use]
pub fn is_false(v: &bool) -> bool {
    !*v
}

/// Serde `skip_serializing_if` predicate matching `0_u32`.
#[allow(clippy::trivially_copy_pass_by_ref)]
#[must_use]
pub fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

/// Serde `skip_serializing_if` predicate matching `0_usize`.
#[allow(clippy::trivially_copy_pass_by_ref)]
#[must_use]
pub fn is_zero_usize(v: &usize) -> bool {
    *v == 0
}

/// Serde `skip_serializing_if` predicate matching `1.0_f64`.
#[allow(clippy::trivially_copy_pass_by_ref)]
#[must_use]
pub fn is_one_f64(v: &f64) -> bool {
    (*v - 1.0).abs() < 1e-12
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serde_predicates_match_expected_values() {
        assert!(default_true());
        assert!(is_true(&true));
        assert!(!is_true(&false));
        assert!(is_false(&false));
        assert!(!is_false(&true));
        assert!(is_zero_u32(&0));
        assert!(!is_zero_u32(&1));
        assert!(is_zero_usize(&0));
        assert!(!is_zero_usize(&2));
        assert!(is_one_f64(&1.0));
        assert!(!is_one_f64(&0.5));
        assert!(!is_one_f64(&f64::NAN));
    }
}
