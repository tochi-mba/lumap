//! Every scroll area's bar takes its own room beside the content (`theme::scroll_style`), so a
//! control at a scrolling panel's right edge takes a pointer click: egui's floating bar sensed
//! clicks over the rightmost 10 px above whatever was laid there.

#![allow(clippy::unwrap_used)]

use super::*;

/// A pointer click (press and release, after a hover) at `pos`.
fn click_at(h: &mut Harness<'static, u32>, pos: egui::Pos2) {
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.hover_at(pos);
    h.run_steps(2);
    h.event(button(true));
    h.run_steps(1);
    h.event(button(false));
    h.run_steps(2);
}

#[test]
fn a_button_at_a_scrolling_panels_right_edge_takes_a_pointer_click() {
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(320.0, 200.0))
        .build_ui_state(
            |ui, clicks: &mut u32| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                            if ui.button("Edge").clicked() {
                                *clicks += 1;
                            }
                        });
                        for i in 0..40 {
                            ui.label(format!("Row {i}"));
                        }
                    });
            },
            0_u32,
        );
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    assert!(
        !h.ctx.global_style().spacing.scroll.floating,
        "the theme's bar is solid"
    );
    let edge = h.get_by_label("Edge").rect();
    // Its very last pixels, where a floating bar would have sat over it.
    click_at(&mut h, egui::pos2(edge.right() - 1.5, edge.center().y));
    assert_eq!(*h.state(), 1);
    // The bar is beside it, not over it: the area's rightmost pixels hold no part of it.
    let row = h.get_by_label("Row 0").rect();
    assert!(
        edge.right() + crate::theme::scroll_style().allocated_width() - 0.5 <= 320.0,
        "{edge:?} {row:?}"
    );
}
