//! CPU table tree view: view modes, hierarchy ordering and indentation helpers.
use std::collections::{HashMap, HashSet};

use crate::modules::cpu::model::{ProcessCpuItem, RawProcessCpuRow};
use crate::modules::cpu::table_state::CpuTableState;

/// CPU process table view mode. `Clones` is the persisted default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CpuViewMode {
    Flat,
    #[default]
    Clones,
    Tree,
}

const MAX_DEPTH: usize = 6;

/// Orders `(pid, parent_pid, start_time)` rows hierarchically. A parent link is
/// trusted only when the parent started no later than the child: a reused PID
/// must never adopt an unrelated process. Orphans become roots, cycles are
/// broken, indentation is capped at six levels, and deeper branches stay attached.
#[cfg(test)]
pub fn build_tree_order(rows: &[(u32, Option<u32>, u64)]) -> Vec<(u32, usize)> {
    tree_order_sorted(rows, |_, _| std::cmp::Ordering::Equal)
}

/// Like [`build_tree_order`], but siblings are ordered by `cmp` (table sort order).
pub(crate) fn tree_order_sorted<F>(rows: &[(u32, Option<u32>, u64)], cmp: F) -> Vec<(u32, usize)>
where
    F: Fn(u32, u32) -> std::cmp::Ordering,
{
    let present: HashMap<u32, u64> = rows.iter().map(|&(pid, _, started)| (pid, started)).collect();
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    let mut roots: Vec<u32> = Vec::new();
    for &(pid, parent, started) in rows {
        let valid_parent = parent.is_some_and(|p| {
            p != pid && present.get(&p).is_some_and(|parent_started| *parent_started <= started)
        });
        match parent {
            Some(p) if valid_parent => {
                children.entry(p).or_default().push(pid);
            }
            _ => roots.push(pid),
        }
    }
    for kids in children.values_mut() {
        kids.sort_by(|a, b| cmp(*a, *b));
    }
    roots.sort_by(|a, b| cmp(*a, *b));
    let mut out = Vec::with_capacity(rows.len());
    let mut visited: HashSet<u32> = HashSet::new();
    let mut stack: Vec<(u32, usize)> = roots.into_iter().rev().map(|p| (p, 0usize)).collect();
    while let Some((pid, depth)) = stack.pop() {
        if !visited.insert(pid) {
            continue;
        }
        out.push((pid, depth));
        if let Some(kids) = children.get(&pid) {
            for &kid in kids.iter().rev() {
                if !visited.contains(&kid) {
                    stack.push((kid, (depth + 1).min(MAX_DEPTH)));
                }
            }
        }
    }
    // Genuine cycle leftovers: break the cycle at this node and keep its subtree
    // attached instead of flattening every descendant to a root.
    for &(pid, _, _) in rows {
        if visited.contains(&pid) {
            continue;
        }
        let mut stack = vec![(pid, 0usize)];
        while let Some((node, depth)) = stack.pop() {
            if !visited.insert(node) {
                continue;
            }
            out.push((node, depth));
            if let Some(kids) = children.get(&node) {
                for &kid in kids.iter().rev() {
                    if !visited.contains(&kid) {
                        stack.push((kid, (depth + 1).min(MAX_DEPTH)));
                    }
                }
            }
        }
    }
    out
}

/// Indent prefix for a tree row; root rows are not indented.
pub fn tree_indent(depth: usize) -> String {
    if depth == 0 {
        String::new()
    } else {
        format!("{}|- ", "  ".repeat(depth.min(MAX_DEPTH)))
    }
}

/// Reorders display items into tree order and stamps their display depth.
pub(crate) fn apply_tree_order(
    items: &mut [ProcessCpuItem],
    raw: &[RawProcessCpuRow],
    mode: CpuViewMode,
) {
    if mode != CpuViewMode::Tree {
        return;
    }
    let present: HashSet<u32> = items.iter().map(|i| i.pid).collect();
    // Items arrive already sorted by the table comparator: their index is the sibling order.
    let rank: HashMap<u32, usize> = items.iter().enumerate().map(|(i, it)| (it.pid, i)).collect();
    let pairs: Vec<(u32, Option<u32>, u64)> = raw
        .iter()
        .filter(|r| present.contains(&r.pid))
        .map(|r| (r.pid, r.parent_pid, r.start_time))
        .collect();
    let cmp = |a: u32, b: u32| {
        rank.get(&a)
            .copied()
            .unwrap_or(usize::MAX)
            .cmp(&rank.get(&b).copied().unwrap_or(usize::MAX))
    };
    let order = tree_order_sorted(&pairs, cmp);
    let order_rank: HashMap<u32, usize> =
        order.iter().enumerate().map(|(i, &(pid, _))| (pid, i)).collect();
    let depth: HashMap<u32, usize> = order.into_iter().collect();
    items.sort_by_key(|i| order_rank.get(&i.pid).copied().unwrap_or(usize::MAX));
    for item in items.iter_mut() {
        item.tree_depth = depth.get(&item.pid).copied().unwrap_or(0).min(MAX_DEPTH);
    }
}

impl CpuTableState {
    /// Switches between Flat, Clones and Tree display modes.
    pub fn set_view_mode(&mut self, mode: CpuViewMode) {
        if self.view_mode == mode {
            return;
        }
        self.view_mode = mode;
        self.group_clones = mode == CpuViewMode::Clones;
        self.mark_dirty();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parent_child_hierarchy_is_ordered_and_indented() {
        let rows = [(10, None, 100), (30, Some(20), 300), (20, Some(10), 200), (11, None, 110)];
        let order = build_tree_order(&rows);
        assert_eq!(order, vec![(10, 0), (20, 1), (30, 2), (11, 0)]);
        assert_eq!(tree_indent(0), "");
        assert_eq!(tree_indent(1), "  |- ");
        assert_eq!(tree_indent(3), "      |- ");
    }

    #[test]
    fn orphan_parents_are_promoted_to_roots() {
        let rows = [(5, Some(999), 100), (6, Some(5), 200), (7, Some(999), 120)];
        let order = build_tree_order(&rows);
        assert_eq!(order, vec![(5, 0), (6, 1), (7, 0)]);
    }

    #[test]
    fn indentation_depth_is_capped_at_six() {
        let rows: Vec<(u32, Option<u32>, u64)> =
            (0u32..10).map(|i| (i, i.checked_sub(1), 100 + i as u64 * 10)).collect();
        let order = build_tree_order(&rows);
        assert_eq!(order.len(), 10);
        assert!(order.iter().all(|&(_, d)| d <= 6));
        assert_eq!(order.iter().filter(|&&(_, d)| d == 0).count(), 1, "one real root only");
        assert_eq!(order[6].1, 6);
        assert_eq!(order[9].0, 9, "deepest node stays under its parent");
    }

    #[test]
    fn siblings_follow_the_supplied_sort_order() {
        let rows = [
            (1, None, 100),
            (2, Some(1), 200),
            (3, Some(1), 210),
            (4, Some(1), 220),
            (5, Some(2), 300),
            (6, Some(2), 310),
            (9, None, 150),
        ];
        let asc = tree_order_sorted(&rows, |a, b| a.cmp(&b));
        assert_eq!(asc, vec![(1, 0), (2, 1), (5, 2), (6, 2), (3, 1), (4, 1), (9, 0)]);
        let desc = tree_order_sorted(&rows, |a, b| b.cmp(&a));
        let roots: Vec<u32> = desc.iter().filter(|&&(_, d)| d == 0).map(|&(p, _)| p).collect();
        assert_eq!(roots, vec![9, 1], "roots follow the descending sort");
        let kids_of_one: Vec<u32> =
            desc.iter().filter(|&&(_, d)| d == 1).map(|&(p, _)| p).collect();
        assert_eq!(kids_of_one, vec![4, 3, 2]);
    }

    #[test]
    fn cyclic_parent_links_do_not_loop_forever() {
        let rows = [(1, Some(2), 100), (2, Some(3), 100), (3, Some(1), 100), (4, None, 100)];
        let order = build_tree_order(&rows);
        assert_eq!(order.len(), 4);
        let depth = |pid: u32| order.iter().find(|(p, _)| *p == pid).map(|(_, d)| *d);
        assert_eq!(depth(4), Some(0), "a real root stays a root");
        assert_eq!(depth(1), Some(0), "the cycle is broken at the first leftover");
        assert_eq!(depth(3), Some(1), "descendants stay attached");
        assert_eq!(depth(2), Some(2), "the tail keeps its depth");
    }

    #[test]
    fn a_reused_parent_pid_does_not_adopt_a_later_process() {
        // PID 5 now belongs to a process started after PID 10, so the old PPID is stale.
        let rows = [(10, Some(5), 100), (5, None, 200)];
        let order = build_tree_order(&rows);
        assert_eq!(order.len(), 2);
        assert!(order.iter().all(|&(_, depth)| depth == 0), "both stay roots: {order:?}");
    }
}
