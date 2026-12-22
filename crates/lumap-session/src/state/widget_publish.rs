//! The wall widgets' values the phone remote is told: what a Message board says, a Status
//! tiles widget's badges and a Habit grid's last check-in. The page shows the board, and the
//! widget routes (`POST /api/widget/tile` and `/api/widget/habit`) find the first widget of a
//! kind by them when no source is named.

use lumap_core::params::ParamValue;
use lumap_core::project::{WidgetConfig, WidgetKind, MAX_TILES};

/// The `(address, value)` pairs published for the widget source `id`.
#[must_use]
pub fn widget_params(id: &str, w: &WidgetConfig) -> Vec<(String, ParamValue)> {
    match w.kind {
        WidgetKind::MessageBoard => vec![(
            format!("/source/{id}/text"),
            ParamValue::Text(w.text.clone()),
        )],
        WidgetKind::StatusTiles => (0..MAX_TILES)
            .map(|i| {
                (
                    format!("/source/{id}/tile/{i}"),
                    ParamValue::Text(w.tile(i).unwrap_or("").to_string()),
                )
            })
            .collect(),
        WidgetKind::HabitGrid => vec![(
            format!("/source/{id}/checkin"),
            ParamValue::Text(w.checkins.last().cloned().unwrap_or_default()),
        )],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boards_tiles_and_habits_are_published_and_nothing_else() {
        let board = widget_params("note", &WidgetConfig::preset(WidgetKind::MessageBoard));
        assert_eq!(board.len(), 1);
        assert_eq!(board[0].0, "/source/note/text");
        let mut home = WidgetConfig::preset(WidgetKind::StatusTiles);
        home.text = "Front door: Locked".into();
        let tiles = widget_params("home", &home);
        assert_eq!(tiles.len(), MAX_TILES);
        assert_eq!(tiles[0].0, "/source/home/tile/0");
        assert_eq!(tiles[0].1, ParamValue::Text("Front door: Locked".into()));
        let mut habit = WidgetConfig::preset(WidgetKind::HabitGrid);
        habit.checkins = vec!["2026-12-13".into(), "2026-12-14".into()];
        let h = widget_params("move", &habit);
        assert_eq!(
            h,
            vec![(
                "/source/move/checkin".to_string(),
                ParamValue::Text("2026-12-14".into())
            )]
        );
        assert!(widget_params("q", &WidgetConfig::preset(WidgetKind::QuoteOfDay)).is_empty());
    }
}
