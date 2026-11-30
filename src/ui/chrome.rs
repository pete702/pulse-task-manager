//! UI chrome: sidebar toggle and compact tab bar.
use crate::app_cmd::AppCommand;
use crate::app_tabs::ActiveTab;
use crate::theme::colors;
use eframe::egui;

pub use crate::ui::status_bar::render_status_bar;
pub use crate::ui::top_bar::render_top_panel;

/// Far-left 28 px `<<` / `>>` toggle pill drawn before the Pause control.
pub fn render_sidebar_toggle(ui: &mut egui::Ui, sidebar_hidden: &mut bool) -> bool {
    let label = if *sidebar_hidden { ">>" } else { "<<" };
    let button = egui::Button::new(
        egui::RichText::new(label)
            .font(egui::FontId::proportional(12.0))
            .color(colors::ACCENT_CYAN),
    )
    .rounding(egui::Rounding::same(colors::PILL_RADIUS))
    .min_size(egui::vec2(28.0_f32, 18.0_f32));
    let response = ui
        .add(button)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Toggle sidebar (Ctrl+B)");
    if response.clicked() {
        *sidebar_hidden = !*sidebar_hidden;
        return true;
    }
    false
}

/// Compact 28 px pill bar shown when the left sidebar is hidden.
pub fn render_compact_tabs(
    ui: &mut egui::Ui,
    active_tab: &mut ActiveTab,
    cmds: &mut Vec<AppCommand>,
) {
    let old = *active_tab;
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        for tab in ActiveTab::all_ordered() {
            let label = tab.short_label();
            let is_active = *active_tab == tab;
            let text_col = if is_active { colors::ACCENT_CYAN } else { colors::TEXT_SECONDARY };
            let galley = ui.painter().layout_no_wrap(
                label.to_owned(),
                egui::FontId::proportional(11.5),
                text_col,
            );
            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(galley.size().x + 18.0, 20.0),
                egui::Sense::click(),
            );
            let fill = if is_active {
                colors::ACTIVE
            } else if response.hovered() {
                colors::HOVER
            } else {
                colors::BG_CARD
            };
            let stroke = if is_active { colors::ACCENT_CYAN } else { colors::BORDER };
            let rounding = egui::Rounding::same(colors::PILL_RADIUS);
            let painter = ui.painter();
            painter.rect_filled(rect, rounding, fill);
            painter.rect_stroke(rect, rounding, egui::Stroke::new(1.0_f32, stroke));
            painter.galley(
                egui::pos2(rect.left() + 9.0, rect.center().y - galley.size().y * 0.5),
                galley,
                text_col,
            );
            let response =
                response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tab.label());
            if response.clicked() {
                *active_tab = tab;
            }
            ui.add_space(4.0);
        }
    });
    if *active_tab != old {
        cmds.push(AppCommand::SetTab(*active_tab));
    }
}

#[cfg(test)]
#[path = "chrome_tests.rs"]
mod chrome_tests;
