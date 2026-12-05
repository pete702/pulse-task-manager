use crate::core::action::model::ActionReport;
pub(crate) use crate::core::action::ActionMsg;
use crate::core::action::ActionService;
use crate::modules::cpu::model::ProcessId;
use crate::modules::cpu::table_tree::CpuViewMode;
use std::time::Instant;

pub use super::quick_filter::ProcessQuickFilter;

/// Shared UI state for the process-facing tabs: cross-tab selection, persisted
/// view preferences, and the owned action runner used by Fleets and Memory.
#[derive(Debug)]
pub struct CpuTableState {
    pub comfort_density: bool,
    pub search_query: String,
    pub quick_filter: ProcessQuickFilter,
    pub group_clones: bool,
    pub view_mode: CpuViewMode,
    pub selected_pid: Option<u32>,
    pub selected_start_time: Option<u64>,
    pub selected_name: Option<String>,
    pub selected_exe_path: Option<String>,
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
    pub(crate) force_reject_actions: bool,
    #[cfg(test)]
    pub(crate) force_unavailable_actions: bool,
    #[cfg(test)]
    pub(crate) post_action_scan_requests: u64,
}

impl Default for CpuTableState {
    fn default() -> Self {
        Self {
            comfort_density: false,
            search_query: String::new(),
            quick_filter: ProcessQuickFilter::All,
            group_clones: true,
            view_mode: CpuViewMode::Clones,
            selected_pid: None,
            selected_start_time: None,
            selected_name: None,
            selected_exe_path: None,
            last_action_msg: None,
            last_action_report: None,
            memory_trim_msg: None,
            memory_trim_scope: None,
            memory_deep_clean_msg: None,
            memory_deep_clean_pending: None,
            actions: None,
            pending_actions: 0,
            #[cfg(test)]
            force_reject_actions: false,
            #[cfg(test)]
            force_unavailable_actions: false,
            #[cfg(test)]
            post_action_scan_requests: 0,
        }
    }
}

impl CpuTableState {
    pub fn set_group_clones(&mut self, value: bool) {
        if self.group_clones != value {
            self.group_clones = value;
            self.view_mode = if value { CpuViewMode::Clones } else { CpuViewMode::Flat };
        }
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
}

#[cfg(test)]
#[path = "table_state_tests.rs"]
mod table_state_tests;

#[path = "table_state_deltas.rs"]
mod table_state_deltas;
