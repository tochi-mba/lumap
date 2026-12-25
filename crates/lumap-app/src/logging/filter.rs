//! Which lines are written: a level per module, from `LUMAP_LOG`.

use log::LevelFilter;

/// What a run logs when nothing says otherwise.
pub const DEFAULT_FILTER: &str = "info,lumap=debug,lumap_app=debug,lumap_core=debug,\
    lumap_sources=debug,lumap_vision=debug,lumap_render=debug,lumap_control=debug,\
    wgpu=warn,wgpu_core=warn,wgpu_hal=warn,naga=warn";

/// Levels per module, `env_logger` style: `info,lumap=debug,wgpu=warn`. The longest matching
/// module prefix wins; a bare level is the default.
#[derive(Debug, Clone, PartialEq)]
pub struct Filter {
    default: LevelFilter,
    rules: Vec<(String, LevelFilter)>,
}

impl Filter {
    /// Reads a filter; parts that make no sense are skipped.
    pub fn parse(spec: &str) -> Self {
        let mut default = LevelFilter::Info;
        let mut rules = Vec::new();
        for part in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            match part.split_once('=') {
                Some((module, level)) => {
                    if let Ok(level) = level.trim().parse() {
                        rules.push((module.trim().to_string(), level));
                    }
                }
                None => {
                    if let Ok(level) = part.parse() {
                        default = level;
                    } else {
                        // A bare module name means everything from it.
                        rules.push((part.to_string(), LevelFilter::Trace));
                    }
                }
            }
        }
        // Longest first, so the most specific rule is found first.
        rules.sort_by_key(|(m, _)| std::cmp::Reverse(m.len()));
        Self { default, rules }
    }

    /// The level allowed for a log target.
    pub fn level_for(&self, target: &str) -> LevelFilter {
        self.rules
            .iter()
            .find(|(m, _)| {
                target == m
                    || target
                        .strip_prefix(m.as_str())
                        .is_some_and(|rest| rest.starts_with("::"))
            })
            .map_or(self.default, |(_, l)| *l)
    }

    /// The most verbose level any target may log at.
    pub fn max(&self) -> LevelFilter {
        self.rules
            .iter()
            .map(|(_, l)| *l)
            .fold(self.default, std::cmp::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_pick_the_most_specific_module() {
        let f = Filter::parse("warn, lumap=debug, lumap::editor::scan=trace, wgpu=error, junk=x");
        assert_eq!(f.level_for("other"), LevelFilter::Warn);
        assert_eq!(f.level_for("lumap"), LevelFilter::Debug);
        assert_eq!(f.level_for("lumap::editor"), LevelFilter::Debug);
        assert_eq!(
            f.level_for("lumap::editor::scan::session"),
            LevelFilter::Trace
        );
        assert_eq!(
            f.level_for("lumap_vision"),
            LevelFilter::Warn,
            "a prefix, not a module"
        );
        assert_eq!(f.level_for("wgpu"), LevelFilter::Error);
        assert_eq!(f.max(), LevelFilter::Trace);
        let bare = Filter::parse("lumap");
        assert_eq!(bare.level_for("lumap::x"), LevelFilter::Trace);
        assert_eq!(bare.level_for("x"), LevelFilter::Info);
        let default = Filter::parse(DEFAULT_FILTER);
        assert_eq!(default.level_for("lumap::editor::scan"), LevelFilter::Debug);
        assert_eq!(default.level_for("wgpu_core::device"), LevelFilter::Warn);
        assert_eq!(default.level_for("eframe"), LevelFilter::Info);
    }
}
