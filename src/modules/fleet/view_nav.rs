//! Fleets navigation chrome: the Back pill that returns to the origin tab.
use eframe::egui;

use crate::app_cmd::AppCommand;
use crate::app_tabs::ActiveTab;
use crate::ui::pill::{self, ButtonKind};

use super::view_state::take_back_target;

/// Draws `<- Back` only while an origin tab is stored. A click returns the tab
/// exactly once and clears the target.
pub(super) fn back_button(
    ui: &mut egui::Ui,
    back: &mut Option<ActiveTab>,
    cmds: &mut Vec<AppCommand>,
) {
    if back.is_none() {
        return;
    }
    if pill::state_button(ui, "<- Back", ButtonKind::Secondary, true).clicked() {
        if let Some(tab) = take_back_target(back) {
            cmds.push(AppCommand::SetTab(tab));
        }
    }
    ui.add_space(8.0);
}
