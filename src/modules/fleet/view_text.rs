//! Text fitting for narrow Fleets cells.
use eframe::egui;

/// Truncates with `~` only when the full label does not fit the measured width.
pub(super) fn truncate(ui: &egui::Ui, text: &str, font: egui::FontId, max_w: f32) -> String {
    let fits = |value: &str| {
        ui.painter().layout_no_wrap(value.to_owned(), font.clone(), egui::Color32::WHITE).size().x
            <= max_w
    };
    if fits(text) {
        return text.to_owned();
    }
    let mut out: String = text.chars().collect();
    while !out.is_empty() {
        out.pop();
        let candidate = format!("{out}~");
        if fits(&candidate) {
            return candidate;
        }
    }
    "~".to_owned()
}
