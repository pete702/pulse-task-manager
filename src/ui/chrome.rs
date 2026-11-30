//! UI chrome: sidebar toggle and compact tab bar.
use crate::app_cmd::AppCommand;
use crate::app_tabs::ActiveTab;
use crate::theme::colors;
use crate::ui::primitives::pill_button_colored;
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
            let color =
                if *active_tab == tab { colors::ACCENT_CYAN } else { colors::TEXT_SECONDARY };
            if pill_button_colored(ui, label, color).on_hover_text(label).clicked() {
                *active_tab = tab;
            }
        }
    });
    if *active_tab != old {
        cmds.push(AppCommand::SetTab(*active_tab));
    }
}

#[cfg(test)]
#[path = "chrome_tests.rs"]
mod chrome_tests;
