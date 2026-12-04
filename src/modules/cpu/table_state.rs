use crate::core::action::model::ActionReport;
pub(crate) use crate::core::action::ActionMsg;
use crate::core::action::ActionService;
use crate::modules::cpu::model::{ProcessCpuItem, ProcessId, RawProcessCpuRow};
use crate::modules::cpu::table_sort::{filter_group_and_sort, sort_slice};
use crate::modules::cpu::table_tree::CpuViewMode;
use std::collections::{HashMap, VecDeque};
use std::{sync::Arc, time::Instant};
/// Optimistic EcoQoS state bound to the scan generation it was recorded in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EcoOverride {
    pub eco: bool,
    pub generation: u64,
}
pub use super::quick_filter::ProcessQuickFilter;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CpuSortCol {
    #[default]
    CpuPct,
    Name,
    Pid,
    RamBytes,
    CloneCount,
    Delta,
    DiskIo,
    Eco,
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct CpuTableCacheKey(u64, String, CpuSortCol, bool, u8, u8, u64);
#[derive(Debug)]
pub struct CpuTableState {
    pub comfort_density: bool,
    pub search_query: String,
    pub focus_search_next_frame: bool,
    pub quick_filter: ProcessQuickFilter,
    pub group_clones: bool,
    pub view_mode: CpuViewMode,
    pub sort_col: CpuSortCol,
    pub sort_asc: bool,
    pub selected_pid: Option<u32>,
    pub selected_start_time: Option<u64>,
    pub selected_name: Option<String>,
    pub selected_exe_path: Option<String>,
    pub paused: bool,
    pub last_action_msg: Option<(String, Instant)>,
    /// Most recent structured report, kept for the Fleet action result strip.
    pub last_action_report: Option<ActionReport>,
    /// Memory-tab trim status, kept separate from the process-table action line.
    pub(crate) memory_trim_msg: Option<String>,
    /// Scope of the in-flight Memory-tab trim, used to match its report.
    pub(crate) memory_trim_scope: Option<ProcessId>,
    /// Memory-tab deep-clean status; the legacy job carries a private prefix.
    pub(crate) memory_deep_clean_msg: Option<String>,
    /// Open deep-clean confirmation, including its checkbox state.
    pub(crate) memory_deep_clean_pending: Option<crate::app_memory_deep_clean::DeepCleanConfirm>,
    /// Owned runner; created lazily on the first action.
    actions: Option<ActionService>,
    /// Number of submitted jobs whose result has not been polled yet.
    pending_actions: usize,
    #[cfg(test)]
    pub(crate) test_action_rx: Option<std::sync::mpsc::Receiver<ActionMsg>>,
    #[cfg(test)]
    pub(crate) force_reject_actions: bool,
    #[cfg(test)]
    pub(crate) force_unavailable_actions: bool,
    #[cfg(test)]
    pub(crate) post_action_scan_requests: u64,
    pub eco_overrides: HashMap<(u32, u64), EcoOverride>,
    pub(crate) eco_override_order: VecDeque<(u32, u64)>,
    pub confirm_kill: Option<(u32, Vec<crate::modules::cpu::table_menu::GroupTarget>, Instant)>,
    pub baseline_scan_gen: u64,
    dirty: bool,
    eco_rev: u64,
    cached_rows: Option<Arc<[ProcessCpuItem]>>,
    cache_key: Option<CpuTableCacheKey>,
    cached_scan_generation: u64,
    ram_baseline: HashMap<(u32, u64), (u64, Instant, i64)>,
}
impl Default for CpuTableState {
    fn default() -> Self {
        Self {
            comfort_density: false,
            search_query: String::new(),
            focus_search_next_frame: false,
            quick_filter: ProcessQuickFilter::All,
            group_clones: true,
            view_mode: CpuViewMode::Clones,
            sort_col: CpuSortCol::CpuPct,
            sort_asc: false,
            selected_pid: None,
            selected_start_time: None,
            selected_name: None,
            selected_exe_path: None,
            paused: false,
            last_action_msg: None,
            last_action_report: None,
            memory_trim_msg: None,
            memory_trim_scope: None,
            memory_deep_clean_msg: None,
            memory_deep_clean_pending: None,
            actions: None,
            pending_actions: 0,
            #[cfg(test)]
            test_action_rx: None,
            #[cfg(test)]
            force_reject_actions: false,
            #[cfg(test)]
            force_unavailable_actions: false,
            #[cfg(test)]
            post_action_scan_requests: 0,
            eco_overrides: HashMap::new(),
            eco_override_order: VecDeque::new(),
            confirm_kill: None,
            dirty: false,
            eco_rev: 0,
            cached_rows: None,
            cache_key: None,
            cached_scan_generation: 0,
            baseline_scan_gen: 0,
            ram_baseline: HashMap::new(),
        }
    }
}
impl CpuTableState {
    pub fn rebuild_if_needed(
        &mut self,
        scan_generation: u64,
        raw_rows: &[RawProcessCpuRow],
    ) -> bool {
        if self.paused {
            return false;
        }
        let first_build = self.cached_rows.is_none();
        if raw_rows.is_empty() && !first_build && scan_generation == 0 {
            return false;
        }
        let query_lower = self.search_query.trim().to_ascii_lowercase();
        let new_key = CpuTableCacheKey(
            scan_generation,
            query_lower.clone(),
            self.sort_col,
            self.sort_asc,
            self.view_mode as u8,
            self.quick_filter.to_u8(),
            self.eco_rev,
        );
        if !first_build && !self.dirty && self.cache_key.as_ref() == Some(&new_key) {
            return false;
        }
        if !first_build && self.cache_key.as_ref() == Some(&new_key) {
            self.dirty = false;
            return false;
        }
        let scan_changed = first_build
            || self.baseline_scan_gen != scan_generation
            || self.ram_baseline.is_empty();
        let ram_deltas =
            self.compute_ram_deltas(raw_rows, Instant::now(), scan_changed, scan_generation);
        let mut sorted: Vec<ProcessCpuItem> = filter_group_and_sort(
            raw_rows,
            &ram_deltas,
            &query_lower,
            self.quick_filter,
            self.group_clones,
            self.sort_col,
            self.sort_asc,
            scan_generation,
            &self.eco_overrides,
        );
        crate::modules::cpu::table_tree::apply_tree_order(&mut sorted, raw_rows, self.view_mode);
        let rows: Arc<[ProcessCpuItem]> = sorted.into();
        self.preserve_selection(&rows);
        self.cached_rows = Some(Arc::clone(&rows));
        self.cache_key = Some(new_key);
        self.cached_scan_generation = scan_generation;
        self.dirty = raw_rows.is_empty() && first_build;
        true
    }
    fn preserve_selection(&mut self, rows: &[ProcessCpuItem]) {
        let exe = |r: &ProcessCpuItem| (!r.exe_path.is_empty()).then(|| r.exe_path.to_string());
        if let Some(pid) = self.selected_pid {
            if let Some(found) = rows.iter().find(|r| r.pid == pid) {
                if self.selected_start_time.is_some_and(|st| st != found.start_time) {
                    self.selected_pid = None;
                    self.selected_start_time = None;
                    self.selected_name = None;
                    self.selected_exe_path = None;
                    self.confirm_kill = None;
                    return;
                }
                let id = found.id();
                self.selected_pid = Some(id.pid);
                self.selected_start_time = Some(id.start_time);
                self.selected_name = Some(found.name.to_string());
                self.selected_exe_path = exe(found);
                return;
            }
        }
        if self.group_clones {
            let found = self.selected_name.as_ref().and_then(|n| {
                rows.iter().find(|r| {
                    r.name.eq_ignore_ascii_case(n)
                        && self.selected_exe_path.as_deref().is_none_or(|e| {
                            !r.exe_path.is_empty() && e.eq_ignore_ascii_case(&r.exe_path)
                        })
                })
            });
            if let Some(found) = found {
                let id = found.id();
                self.selected_pid = Some(id.pid);
                self.selected_start_time = Some(id.start_time);
                self.selected_name = Some(found.name.to_string());
                self.selected_exe_path = exe(found);
                return;
            }
        }
        self.selected_pid = None;
        self.selected_start_time = None;
        self.selected_name = None;
        self.selected_exe_path = None;
    }
    pub fn cached_rows(&self) -> Option<Arc<[ProcessCpuItem]>> {
        self.cached_rows.clone()
    }
    pub fn set_sort(&mut self, col: CpuSortCol) {
        if self.sort_col == col {
            self.sort_asc = !self.sort_asc;
        } else {
            self.sort_col = col;
            self.sort_asc = matches!(col, CpuSortCol::Name | CpuSortCol::Pid);
        }
        self.apply_sort_in_place();
    }
    pub fn ensure_sort(&mut self, col: CpuSortCol, asc: bool) {
        self.sort_col = col;
        self.sort_asc = asc;
        self.apply_sort_in_place();
    }
    pub fn apply_sort_in_place(&mut self) {
        if self.view_mode == CpuViewMode::Tree {
            // Tree siblings are re-ordered from the freshly sorted list on the next rebuild.
            self.dirty = true;
            return;
        }
        if let Some(rows) = &mut self.cached_rows {
            sort_slice(Arc::make_mut(rows), self.sort_col, self.sort_asc);
        }
        if let Some(key) = &mut self.cache_key {
            key.2 = self.sort_col;
            key.3 = self.sort_asc;
        }
    }
    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
        if !self.paused {
            self.ram_baseline.clear();
            self.dirty = true;
        }
    }
    pub fn set_group_clones(&mut self, value: bool) {
        if self.group_clones != value {
            self.group_clones = value;
            self.view_mode = if value { CpuViewMode::Clones } else { CpuViewMode::Flat };
            self.dirty = true;
        }
    }
    pub fn clear_search(&mut self) {
        if !self.search_query.is_empty() {
            self.search_query.clear();
            self.dirty = true;
        }
    }
    pub fn set_quick_filter(&mut self, f: ProcessQuickFilter) {
        if self.quick_filter != f {
            self.quick_filter = f;
            self.dirty = true;
        }
    }
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }
    #[cfg(test)]
    pub(crate) fn with_test_actions(service: ActionService) -> Self {
        Self { actions: Some(service), ..Default::default() }
    }
    #[cfg(test)]
    pub(crate) fn with_rejecting_actions() -> Self {
        Self { force_reject_actions: true, ..Default::default() }
    }
    /// Stops the owned action runner so an in-flight Suspend finishes and registers
    /// its target before exit-time cleanup resumes frozen processes. Safe to repeat;
    /// a later submission is rejected by the drained service.
    pub(crate) fn shutdown_actions(&mut self) {
        if let Some(svc) = self.actions.as_mut() {
            svc.shutdown_and_join();
        }
    }
    pub(crate) fn record_eco_override(&mut self, pid: u32, start_time: u64, eco: bool) {
        crate::util::insert_capped_fifo(
            &mut self.eco_overrides,
            &mut self.eco_override_order,
            512,
            (pid, start_time),
            EcoOverride { eco, generation: self.cached_scan_generation },
        );
        self.eco_rev = self.eco_rev.wrapping_add(1);
    }

    /// Effective optimistic EcoQoS for the current scan generation. The override
    /// masks the snapshot only for the generation it was recorded in.
    pub(crate) fn eco_override(&self, pid: u32, start_time: u64) -> Option<bool> {
        self.eco_overrides
            .get(&(pid, start_time))
            .filter(|o| self.cached_scan_generation <= o.generation)
            .map(|o| o.eco)
    }

    pub(crate) fn apply_eco_rollbacks(&mut self, rollbacks: &[((u32, u64), Option<bool>)]) {
        if rollbacks.is_empty() {
            return;
        }
        for &(key, prev) in rollbacks {
            if let Some(old) = prev {
                crate::util::insert_capped_fifo(
                    &mut self.eco_overrides,
                    &mut self.eco_override_order,
                    512,
                    key,
                    EcoOverride { eco: old, generation: self.cached_scan_generation },
                );
            } else {
                crate::util::remove_capped_fifo(
                    &mut self.eco_overrides,
                    &mut self.eco_override_order,
                    &key,
                );
            }
        }
        self.eco_rev = self.eco_rev.wrapping_add(1);
        self.dirty = true;
    }
}
#[cfg(test)]
#[path = "table_state_action_tests.rs"]
mod table_state_action_tests;
#[path = "table_state_deltas.rs"]
mod table_state_deltas;
#[cfg(test)]
#[path = "table_state_selection_tests.rs"]
mod table_state_selection_tests;
#[cfg(test)]
#[path = "table_state_tests.rs"]
mod table_state_tests;
