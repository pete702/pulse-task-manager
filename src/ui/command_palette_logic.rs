//! Pure helpers and item model for the command palette.
use crate::app_tabs::ActiveTab;
use crate::modules::cpu::model::{ProcessId, RawProcessCpuRow};

const MAX_PROCESS_ROWS: usize = 12;

/// Case-insensitive token match: every whitespace token must appear in the label.
pub fn matches_palette_query(query: &str, label: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    let lower = label.to_lowercase();
    q.split_whitespace().all(|token| lower.contains(token))
}

#[derive(Clone, Copy)]
pub enum PaletteAction {
    Tab(ActiveTab),
    ToggleMiniHud,
    TrimRam,
    ExportReceipt,
    PickWindow,
    HideToTray,
    Exit,
    SelectProcess(ProcessId),
}

pub struct PaletteItem {
    pub label: String,
    pub action: PaletteAction,
}

const COMMANDS: &[(&str, PaletteAction)] = &[
    ("Tab: Processes", PaletteAction::Tab(ActiveTab::Processes)),
    ("Tab: Processor", PaletteAction::Tab(ActiveTab::Cpu)),
    ("Tab: Memory", PaletteAction::Tab(ActiveTab::Memory)),
    ("Tab: Storage", PaletteAction::Tab(ActiveTab::Storage)),
    ("Tab: Network", PaletteAction::Tab(ActiveTab::Network)),
    ("Tab: System & GPU", PaletteAction::Tab(ActiveTab::System)),
    ("Action: Toggle Mini-HUD", PaletteAction::ToggleMiniHud),
    ("Action: Trim RAM Working Sets", PaletteAction::TrimRam),
    ("Action: Export Lag-Receipt (CSV/JSON)", PaletteAction::ExportReceipt),
    ("Action: Pick Window Target", PaletteAction::PickWindow),
    ("Action: Hide to System Tray", PaletteAction::HideToTray),
    ("Action: Exit PULSE", PaletteAction::Exit),
];

/// Captures the palette candidates once per open. Rebuilding this every frame
/// would let the CPU-sorted process order shift under the highlighted row.
pub fn build_catalog(processes: &[RawProcessCpuRow]) -> Vec<PaletteItem> {
    let mut items: Vec<PaletteItem> = COMMANDS
        .iter()
        .map(|(label, action)| PaletteItem { label: (*label).to_owned(), action: *action })
        .collect();
    let mut top: Vec<&RawProcessCpuRow> =
        processes.iter().filter(|p| p.pid > 4 && p.pid != std::process::id()).collect();
    // Stable tie-break: equal CPU must not reorder rows between scans.
    top.sort_by(|a, b| b.cpu_usage.total_cmp(&a.cpu_usage).then_with(|| a.pid.cmp(&b.pid)));
    for process in top {
        items.push(PaletteItem {
            label: format!("Process: {} (PID {})", process.name, process.pid),
            action: PaletteAction::SelectProcess(process.id()),
        });
    }
    items
}

/// Catalog indices that match the query. Commands keep their order and process
/// rows are capped so the modal stays compact.
pub fn visible_indices(catalog: &[PaletteItem], query: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut process_rows = 0usize;
    for (idx, item) in catalog.iter().enumerate() {
        if !matches_palette_query(query, &item.label) {
            continue;
        }
        if idx < COMMANDS.len() {
            out.push(idx);
        } else if process_rows < MAX_PROCESS_ROWS {
            out.push(idx);
            process_rows += 1;
        }
    }
    out
}

/// Keeps the selected catalog entry while it is visible; otherwise selects the first.
pub fn ensure_selected(visible: &[usize], selected: Option<usize>) -> Option<usize> {
    match selected {
        Some(sel) if visible.contains(&sel) => Some(sel),
        _ => visible.first().copied(),
    }
}

/// Moves within the visible rows but returns the selected catalog index, so the
/// highlight follows the same entry even when the visible set changes.
pub fn move_selected(visible: &[usize], selected: Option<usize>, delta: isize) -> Option<usize> {
    let Some(sel) = selected else { return visible.first().copied() };
    if visible.is_empty() {
        return None;
    }
    let pos = visible.iter().position(|&i| i == sel).unwrap_or(0);
    let next = (pos as isize + delta).rem_euclid(visible.len() as isize) as usize;
    Some(visible[next])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn process(pid: u32, cpu: f32) -> RawProcessCpuRow {
        RawProcessCpuRow { pid, cpu_usage: cpu, name: Arc::from("app"), ..Default::default() }
    }

    #[test]
    fn palette_query_is_case_insensitive_token_match() {
        assert!(matches_palette_query("", "anything"));
        assert!(matches_palette_query("MEM", "Tab: Memory"));
        assert!(matches_palette_query("tab memory", "Tab: Memory"));
        assert!(matches_palette_query("exit pulse", "Action: Exit PULSE"));
        assert!(!matches_palette_query("storage", "Tab: Memory"));
        assert!(!matches_palette_query("mem storage", "Tab: Memory"));
    }

    #[test]
    fn cyrillic_query_matches_case_insensitively() {
        let upper = "\u{041F}\u{0420}\u{041E}\u{0426}\u{0415}\u{0421}";
        let lower = "\u{043F}\u{0440}\u{043E}\u{0446}\u{0435}\u{0441}";
        assert!(matches_palette_query(lower, upper));
        assert!(matches_palette_query(upper, lower));
        assert!(matches_palette_query(upper, &format!("Process: {lower} (PID 42)")));
    }

    #[test]
    fn catalog_keeps_commands_first_and_every_process_once() {
        let processes: Vec<_> = (0..20).map(|i| process(100 + i, 0.0)).collect();
        let items = build_catalog(&processes);
        assert_eq!(items.len(), COMMANDS.len() + 20);
        assert!(items[COMMANDS.len()].label.starts_with("Process: app (PID "));
    }

    #[test]
    fn catalog_order_is_stable_on_cpu_ties() {
        let processes = vec![process(9, 1.0), process(5, 1.0), process(13, 1.0)];
        let ids: Vec<u32> = build_catalog(&processes)[COMMANDS.len()..]
            .iter()
            .map(|item| match item.action {
                PaletteAction::SelectProcess(id) => id.pid,
                _ => 0,
            })
            .collect();
        assert_eq!(ids, vec![5, 9, 13], "equal CPU falls back to PID order");
    }

    #[test]
    fn visible_rows_cap_processes_and_keep_the_query_match() {
        let mut processes: Vec<_> = (0..20).map(|i| process(100 + i, 90.0)).collect();
        processes[19].name = Arc::from("needle");
        processes[19].cpu_usage = 0.0;
        let items = build_catalog(&processes);
        let all = visible_indices(&items, "");
        assert_eq!(all.len(), COMMANDS.len() + MAX_PROCESS_ROWS);
        let needle = visible_indices(&items, "needle");
        assert_eq!(needle.len(), 1);
        assert!(items[needle[0]].label.contains("PID 119"));
    }

    #[test]
    fn selection_stays_on_the_same_catalog_entry() {
        let visible = [0usize, 5, 9];
        assert_eq!(ensure_selected(&visible, Some(5)), Some(5));
        assert_eq!(ensure_selected(&visible, Some(7)), Some(0), "hidden selection resets");
        assert_eq!(move_selected(&visible, Some(5), 1), Some(9));
        assert_eq!(move_selected(&visible, Some(5), -1), Some(0));
        assert_eq!(move_selected(&visible, Some(9), 1), Some(0), "wraps");
    }

    #[test]
    fn palette_process_rows_keep_the_start_time_identity() {
        let processes = vec![RawProcessCpuRow {
            pid: 4321,
            start_time: 987_654,
            name: Arc::from("app"),
            ..Default::default()
        }];
        let items = build_catalog(&processes);
        let action = items.last().expect("process row").action;
        assert!(matches!(
            action,
            PaletteAction::SelectProcess(ProcessId { pid: 4321, start_time: 987_654 })
        ));
    }
}
