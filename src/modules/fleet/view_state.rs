//! Pure Fleets view state: selection, filtering, sorting and search.
//! No egui and no snapshots: everything here is testable in isolation.
use std::collections::HashSet;

use crate::app_tabs::ActiveTab;
use crate::core::action::model::{ActionScope, ActionTarget};
use crate::modules::cpu::model::ProcessId;

use super::model::{fleet_all_protected, FleetKey, FleetRow};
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

/// Frozen targets and their scope when the End confirmation opened. The modal
/// must not follow later scope changes made elsewhere on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct EndSnapshot {
    pub scope: FleetScope,
    pub action_scope: ActionScope,
    pub targets: Vec<ActionTarget>,
}

impl EndSnapshot {
    pub fn scope_label(&self) -> &'static str {
        self.scope.label()
    }
}

pub fn end_snapshot(
    scope: FleetScope,
    action_scope: ActionScope,
    targets: Vec<ActionTarget>,
) -> EndSnapshot {
    EndSnapshot { scope, action_scope, targets }
}

/// Message for the fleet list when nothing is drawn. `awaiting` is true while
/// the very first process scan has not produced rows yet; an empty filtered
/// list after a real scan means "no matches", not "no fleets".
pub fn fleet_empty_text(
    awaiting: bool,
    source_len: usize,
    visible_len: usize,
) -> Option<&'static str> {
    if visible_len > 0 {
        return None;
    }
    if awaiting {
        return Some("Awaiting telemetry");
    }
    if source_len > 0 {
        return Some("No matches");
    }
    Some("No fleets")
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
    /// Targets waiting in the End confirmation modal, frozen with their scope.
    pub pending_end: Option<EndSnapshot>,
    /// Requests keyboard focus for the search field on the next frame.
    pub focus_search_next_frame: bool,
    /// Member that the next render should scroll into view.
    pub scroll_to_member: Option<ProcessId>,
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
            compact: false,
            scope: FleetScope::Fleet,
            details_open: false,
            pending_end: None,
            focus_search_next_frame: false,
            scroll_to_member: None,
            truth: None,
        }
    }
}

impl FleetsViewState {
    /// Reveals one exact process: expands its owning fleet, selects the member
    /// and asks the next render to center its row. A vanished process is a
    /// silent no-op, never a stale scroll.
    pub fn focus_member(&mut self, fleets: &[FleetRow], id: ProcessId) -> bool {
        let Some(fleet) = fleets.iter().find(|f| f.members.iter().any(|m| m.id == id)) else {
            return false;
        };
        // A filter or search that hides the target would leave the expanded and
        // selected row invisible, so inspection always reveals it.
        self.filter = FleetFilter::All;
        self.search.clear();
        self.expanded.insert(fleet.key.clone());
        self.selected = Some(FleetSelection::Member(id));
        self.scroll_to_member = Some(id);
        true
    }
}

/// Consumes the stored Back target. Returning it from the only call site means
/// a single click cannot leave the control armed for a later frame.
pub fn take_back_target(back: &mut Option<ActiveTab>) -> Option<ActiveTab> {
    back.take()
}

/// A fleet is active when any of its live metrics is visibly above idle.
pub fn fleet_is_active(f: &FleetRow) -> bool {
    f.cpu_pct >= 1.0
        || f.disk_read_mb_s + f.disk_write_mb_s >= 0.05
        || f.gpu_pct.is_some_and(|gpu| gpu >= 0.5)
}

/// A fleet has an actionable outlier when the builder attached a culprit and
/// the fleet is not entirely system protected.
pub fn fleet_has_outlier(f: &FleetRow) -> bool {
    !fleet_all_protected(f) && !f.outliers.is_empty()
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

/// Fleet keys in the same order the list renders them: filter, search, sort.
pub fn ordered_keys(
    fleets: &[FleetRow],
    filter: FleetFilter,
    query: &str,
    sort: FleetSortCol,
    asc: bool,
) -> Vec<FleetKey> {
    let mut rows: Vec<FleetRow> =
        fleets.iter().filter(|f| matches_filter(f, filter, query)).cloned().collect();
    sort_fleets(&mut rows, sort, asc);
    rows.into_iter().map(|f| f.key).collect()
}

/// The fleet that owns the current selection. A member row maps to its parent
/// fleet, so keyboard navigation always moves between fleet rows.
pub fn selection_fleet_key(
    fleets: &[FleetRow],
    selected: &Option<FleetSelection>,
) -> Option<FleetKey> {
    match selected.as_ref()? {
        FleetSelection::Fleet(key) => Some(key.clone()),
        FleetSelection::Member(id) => {
            fleets.iter().find(|f| f.members.iter().any(|m| &m.id == id)).map(|f| f.key.clone())
        }
    }
}

/// Next/previous key from the current fleet selection. With no current
/// selection a forward step starts at the first row and a backward step at the
/// last. Both ends wrap around; an empty list yields `None`.
pub fn step_selection(
    keys: &[FleetKey],
    selected: &Option<FleetSelection>,
    delta: isize,
) -> Option<FleetKey> {
    if keys.is_empty() {
        return None;
    }
    let len = keys.len() as isize;
    let current = match selected {
        Some(FleetSelection::Fleet(key)) => keys.iter().position(|k| k == key).map(|i| i as isize),
        _ => None,
    };
    let index = match current {
        Some(index) => (index + delta).rem_euclid(len),
        None if delta < 0 => len - 1,
        None => 0,
    };
    keys.get(index as usize).cloned()
}
