//! Read-only Services (SCM) and Startup (Run) views for the System tab.
use std::sync::{Mutex, OnceLock};

use eframe::egui;

use crate::app_cmd::AppCommand;
use crate::modules::cpu::table_state::CpuTableState;
use crate::platform::services_startup::{
    format_service_state, is_pending_state, matches_service_filter, matches_startup_filter,
    query_startup_entries, query_windows_services, services_partial, startup_partial,
};
use crate::theme::{card_frame, colors};
use crate::ui::primitives::{pill_badge, pill_button, pill_button_colored};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum SystemViewMode {
    #[default]
    GpuVram,
    Services,
    Startup,
}

struct ViewUi {
    mode: SystemViewMode,
    service_filter: String,
    startup_filter: String,
    refresh_services: bool,
    refresh_startup: bool,
}

static UI: OnceLock<Mutex<ViewUi>> = OnceLock::new();

fn ui_state() -> &'static Mutex<ViewUi> {
    UI.get_or_init(|| {
        Mutex::new(ViewUi {
            mode: SystemViewMode::GpuVram,
            service_filter: String::new(),
            startup_filter: String::new(),
            refresh_services: false,
            refresh_startup: false,
        })
    })
}

/// Final grid cell stretches so both read-only tables fill the panel width.
fn fill_rest(ui: &mut egui::Ui) {
    let w = ui.available_width().max(1.0);
    ui.allocate_exact_size(egui::vec2(w, 1.0), egui::Sense::hover());
}

fn head(ui: &mut egui::Ui, title: &str, shown: usize, total: usize) {
    ui.label(
        egui::RichText::new(title)
            .font(egui::FontId::proportional(12.0))
            .color(colors::TEXT_PRIMARY),
    );
    ui.label(
        egui::RichText::new(format!("{shown} / {total}"))
            .font(egui::FontId::monospace(10.0))
            .color(colors::ACCENT_CYAN),
    );
}

fn filter_box(ui: &mut egui::Ui, text: &mut String) {
    ui.add(egui::TextEdit::singleline(text).hint_text("Filter").desired_width(120.0));
}

/// One unified, space-saving bar: mode pills left, per-mode controls right.
pub fn render_compact_bar(ui: &mut egui::Ui) -> SystemViewMode {
    let mut guard = ui_state().lock().unwrap_or_else(|err| err.into_inner());
    let (mut mode, mut sf, mut uf) =
        (guard.mode, guard.service_filter.clone(), guard.startup_filter.clone());
    let (mut refresh_s, mut refresh_u) = (false, false);
    egui::Frame::none()
        .fill(colors::BG_CARD)
        .rounding(egui::Rounding::same(colors::PILL_RADIUS))
        .inner_margin(egui::Margin::symmetric(8.0, 4.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for (label, m) in [
                    ("GPU & VRAM", SystemViewMode::GpuVram),
                    ("Services (SCM)", SystemViewMode::Services),
                    ("Startup (Run)", SystemViewMode::Startup),
                ] {
                    let col = if mode == m { colors::ACCENT_CYAN } else { colors::TEXT_SECONDARY };
                    if pill_button_colored(ui, label, col).clicked() {
                        mode = m;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match mode {
                    SystemViewMode::GpuVram => {
                        crate::ui::system_gpu_tab::system_gpu_table::render_gpu_filter(ui);
                    }
                    SystemViewMode::Services => {
                        if pill_button(ui, "Refresh").clicked() {
                            refresh_s = true;
                        }
                        filter_box(ui, &mut sf);
                    }
                    SystemViewMode::Startup => {
                        if pill_button(ui, "Refresh").clicked() {
                            refresh_u = true;
                        }
                        filter_box(ui, &mut uf);
                    }
                });
            });
        });
    guard.mode = mode;
    guard.service_filter = sf;
    guard.startup_filter = uf;
    guard.refresh_services |= refresh_s;
    guard.refresh_startup |= refresh_u;
    mode
}

fn state_color(state: u32) -> egui::Color32 {
    if is_pending_state(state) {
        colors::ACCENT_AMBER
    } else {
        match state {
            4 => colors::ACCENT_CYAN,
            1 => colors::TEXT_SECONDARY,
            _ => colors::TEXT_PRIMARY,
        }
    }
}

pub fn render_services_view(
    ui: &mut egui::Ui,
    cpu_state: &mut CpuTableState,
    cmds: &mut Vec<AppCommand>,
) {
    let refresh = {
        let mut g = ui_state().lock().unwrap_or_else(|err| err.into_inner());
        std::mem::take(&mut g.refresh_services)
    };
    let entries = query_windows_services(refresh);
    let filter = ui_state().lock().unwrap_or_else(|err| err.into_inner()).service_filter.clone();
    let visible: Vec<_> = entries
        .iter()
        .filter(|e| {
            matches_service_filter(
                &filter,
                &e.name,
                &e.display_name,
                format_service_state(e.state),
                e.pid,
            )
        })
        .collect();
    card_frame().show(ui, |ui| {
        head(ui, "05 / WINDOWS SERVICES // SCM (READ ONLY)", visible.len(), entries.len());
        if services_partial() {
            pill_badge(ui, "PARTIAL DATA", colors::ACCENT_AMBER);
        }
        egui::ScrollArea::vertical().max_height(430.0).auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("system_services_grid").striped(true).show(ui, |ui| {
                for column in ["SERVICE NAME", "DISPLAY NAME", "STATE", "PID"] {
                    ui.label(egui::RichText::new(column).font(egui::FontId::proportional(10.5)));
                }
                fill_rest(ui);
                ui.end_row();
                for entry in visible {
                    ui.label(egui::RichText::new(&entry.name).font(egui::FontId::monospace(10.0)));
                    ui.label(
                        egui::RichText::new(&entry.display_name)
                            .font(egui::FontId::monospace(10.0)),
                    );
                    let label = format_service_state(entry.state);
                    ui.label(
                        egui::RichText::new(label)
                            .font(egui::FontId::monospace(10.0))
                            .color(state_color(entry.state)),
                    );
                    if entry.pid > 0 {
                        if pill_button_colored(
                            ui,
                            &format!("PID {}", entry.pid),
                            colors::ACCENT_CYAN,
                        )
                        .clicked()
                        {
                            crate::modules::cpu::table_tools::select_pid(
                                cpu_state,
                                entry.pid,
                                format!("Service PID {}", entry.pid),
                            );
                            ui.output_mut(|o| o.copied_text = entry.pid.to_string());
                            cmds.push(AppCommand::SetTab(crate::app_tabs::ActiveTab::Processes));
                            cmds.push(AppCommand::RequestProcessScan);
                        }
                    } else {
                        ui.label("--");
                    }
                    fill_rest(ui);
                    ui.end_row();
                }
            });
        });
    });
}

fn short_command(command: &str, limit: usize) -> String {
    if command.chars().count() <= limit {
        command.to_string()
    } else {
        let prefix: String = command.chars().take(limit).collect();
        format!("{prefix}...")
    }
}

pub fn render_startup_view(ui: &mut egui::Ui) {
    let refresh = {
        let mut g = ui_state().lock().unwrap_or_else(|err| err.into_inner());
        std::mem::take(&mut g.refresh_startup)
    };
    let entries = query_startup_entries(refresh);
    let filter = ui_state().lock().unwrap_or_else(|err| err.into_inner()).startup_filter.clone();
    let visible: Vec<_> = entries
        .iter()
        .filter(|e| matches_startup_filter(&filter, e.scope, &e.name, &e.command))
        .collect();
    card_frame().show(ui, |ui| {
        head(ui, "05 / AUTOSTART // RUN KEYS (READ ONLY)", visible.len(), entries.len());
        if startup_partial() {
            pill_badge(ui, "PARTIAL DATA", colors::ACCENT_AMBER);
        }
        egui::ScrollArea::vertical().max_height(430.0).auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("system_startup_grid").striped(true).show(ui, |ui| {
                for column in ["SCOPE", "NAME", "COMMAND / PATH"] {
                    ui.label(egui::RichText::new(column).font(egui::FontId::proportional(10.5)));
                }
                fill_rest(ui);
                ui.end_row();
                for entry in visible {
                    ui.label(egui::RichText::new(entry.scope).font(egui::FontId::monospace(10.0)));
                    ui.label(egui::RichText::new(&entry.name).font(egui::FontId::monospace(10.0)));
                    let response = ui
                        .label(
                            egui::RichText::new(short_command(&entry.command, 90))
                                .font(egui::FontId::monospace(10.0)),
                        )
                        .on_hover_text(&entry.command);
                    if response.clicked() {
                        ui.output_mut(|o| o.copied_text = entry.command.clone());
                    }
                    fill_rest(ui);
                    ui.end_row();
                }
            });
        });
    });
}
