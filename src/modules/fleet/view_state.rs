//! Pure Fleets view state: selection, filtering, sorting and search.
//! No egui and no snapshots: everything here is testable in isolation.
use std::collections::HashSet;

use crate::core::action::model::ActionTarget;
use crate::modules::cpu::model::ProcessId;

use super::model::{FleetKey, FleetRow};
use super::view_actions::FleetScope;
use super::view_truth::{TruthMetric, TruthOwner};

/// Column a fleet row can be sorted by. GPU is intentionally absent until the
/// coverage story is as solid as the other metrics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FleetSortCol {
    App,
    Cpu,
    Ram,
    Disk,
}

/// Which fleets the header pills show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FleetFilter {
    All,
    Active,
    Outliers,
}

/// One selected row: a whole fleet or a single member.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FleetSelection {
    Fleet(FleetKey),
    Member(ProcessId),
}

/// Everything the read-only Fleets screen remembers between frames.
#[derive(Clone, Debug)]
pub struct FleetsViewState {
    pub expanded: HashSet<FleetKey>,
    pub selected: Option<FleetSelection>,
    pub sort: FleetSortCol,
    pub sort_asc: bool,
    pub filter: FleetFilter,
    pub search: String,
    pub compact: bool,
    /// Scope used by the action bar for the current selection.
    pub scope: FleetScope,
    /// Whether the bounded per-process outcome list is expanded.
    pub details_open: bool,
    /// Targets waiting in the End confirmation modal.
    pub pending_end: Option<Vec<ActionTarget>>,
    /// Temporary switch back to the old PID table while parity is incomplete.
    pub show_table: bool,
    /// Metric cell whose truth popover is open, if any.
    pub truth: Option<(TruthOwner, TruthMetric)>,
}

impl Default for FleetsViewState {
    fn default() -> Self {
        Self {
            expanded: HashSet::new(),
            selected: None,
            sort: FleetSortCol::Cpu,
            sort_asc: false,
            filter: FleetFilter::All,
            search: String::new(),
            compact: true,
            scope: FleetScope::Fleet,
            details_open: false,
            pending_end: None,
            show_table: false,
            truth: None,
        }
    }
}

/// A fleet is active when any of its live metrics is visibly above idle.
pub fn fleet_is_active(f: &FleetRow) -> bool {
    f.cpu_pct >= 1.0
        || f.disk_read_mb_s + f.disk_write_mb_s >= 0.05
        || f.gpu_pct.is_some_and(|gpu| gpu >= 0.5)
}

/// A fleet has an outlier when the builder attached at least one culprit.
pub fn fleet_has_outlier(f: &FleetRow) -> bool {
    !f.outliers.is_empty()
}

/// How a search query matched one fleet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchMatch {
    None,
    Fleet,
    Member,
}

/// Case-insensitive search. The fleet name wins over member names so an
/// expanded fleet does not hide a fleet-level match.
pub fn search_match(f: &FleetRow, query: &str) -> SearchMatch {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return SearchMatch::None;
    }
    if f.display_name.to_lowercase().contains(&query) {
        return SearchMatch::Fleet;
    }
    if f.members.iter().any(|m| m.name.to_lowercase().contains(&query)) {
        return SearchMatch::Member;
    }
    SearchMatch::None
}

/// Combines the header filter with the search query. An empty query matches all.
pub fn matches_filter(f: &FleetRow, filter: FleetFilter, query: &str) -> bool {
    if !query.trim().is_empty() && search_match(f, query) == SearchMatch::None {
        return false;
    }
    match filter {
        FleetFilter::All => true,
        FleetFilter::Active => fleet_is_active(f),
        FleetFilter::Outliers => fleet_has_outlier(f),
    }
}

fn first_pid(f: &FleetRow) -> u32 {
    f.members.first().map_or(0, |m| m.pid)
}

fn order_with_asc(asc: bool, ordering: std::cmp::Ordering) -> std::cmp::Ordering {
    if asc {
        ordering
    } else {
        ordering.reverse()
    }
}

/// GPU is optional, and `None` means "no sample", never zero. It always sorts
/// after a real measurement, in both directions.
fn gpu_order(a: Option<f32>, b: Option<f32>, asc: bool) -> std::cmp::Ordering {
    match (a, b) {
        (None, None) => std::cmp::Ordering::Equal,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (Some(_), None) => std::cmp::Ordering::Less,
        (Some(a), Some(b)) => order_with_asc(asc, a.total_cmp(&b)),
    }
}

fn metric_order(a: &FleetRow, b: &FleetRow, col: FleetSortCol, asc: bool) -> std::cmp::Ordering {
    match col {
        FleetSortCol::App => order_with_asc(asc, a.key.name_lower.cmp(&b.key.name_lower)),
        FleetSortCol::Cpu => order_with_asc(asc, a.cpu_pct.total_cmp(&b.cpu_pct)),
        FleetSortCol::Ram => order_with_asc(asc, a.ram_bytes.cmp(&b.ram_bytes)),
        FleetSortCol::Disk => order_with_asc(
            asc,
            (a.disk_read_mb_s + a.disk_write_mb_s)
                .total_cmp(&(b.disk_read_mb_s + b.disk_write_mb_s)),
        ),
    }
}

/// Sorts in place. Ties always fall back to the lower-case name, then the first
/// member PID, so equal metrics never reshuffle between frames.
pub fn sort_fleets(fleets: &mut [FleetRow], col: FleetSortCol, asc: bool) {
    fleets.sort_by(|a, b| {
        metric_order(a, b, col, asc)
            .then_with(|| a.key.name_lower.cmp(&b.key.name_lower))
            .then_with(|| first_pid(a).cmp(&first_pid(b)))
            .then_with(|| gpu_order(a.gpu_pct, b.gpu_pct, asc))
    });
}
