//! What only some looks are given, beside what every generator has.

/// What only some looks are given ([`super::SourceKind::Generator`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LookTuning {
    /// Bumped each time the look's big moment is asked for ([`super::GeneratorKind::moment`]).
    /// It happens once, now: it is never saved, and Undo does not bring it back.
    pub moment_token: u32,
}
