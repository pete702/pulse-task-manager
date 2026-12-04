//! Pure priority fitting for the bottom status bar.

/// A status bar item in its natural render order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StatusItem {
    Ready,
    Role,
    Portable,
    AdminAction,
    AdminRestartFailed,
    TrayIconFailed,
    Verdict,
    LagReceipt,
    Status,
    ConfigWriteFailed,
    Drops,
    Diag,
    Mode,
    CpuAlert,
    Jitter,
}

pub(super) const ITEM_GAP: f32 = 4.0;

impl StatusItem {
    /// Optional items drop in this order; protected items return None.
    fn drop_rank(self) -> Option<u8> {
        match self {
            StatusItem::Drops => Some(0),
            StatusItem::Jitter => Some(1),
            StatusItem::Mode => Some(2),
            StatusItem::Verdict => Some(3),
            StatusItem::Status => Some(4),
            StatusItem::Diag => Some(5),
            StatusItem::Portable => Some(6),
            StatusItem::AdminAction => Some(7),
            StatusItem::Ready
            | StatusItem::Role
            | StatusItem::AdminRestartFailed
            | StatusItem::TrayIconFailed
            | StatusItem::LagReceipt
            | StatusItem::ConfigWriteFailed
            | StatusItem::CpuAlert => None,
        }
    }

    /// Conservative estimate of the pill width, including padding.
    #[cfg(test)]
    fn width(self) -> f32 {
        match self {
            StatusItem::Ready => 64.0,
            StatusItem::Role => 52.0,
            StatusItem::Portable => 72.0,
            StatusItem::AdminAction => 140.0,
            StatusItem::AdminRestartFailed => 160.0,
            StatusItem::TrayIconFailed => 140.0,
            StatusItem::Verdict => 440.0,
            StatusItem::LagReceipt => 110.0,
            StatusItem::Status => 540.0,
            StatusItem::ConfigWriteFailed => 170.0,
            StatusItem::Drops => 220.0,
            StatusItem::Diag => 360.0,
            StatusItem::Mode => 210.0,
            StatusItem::CpuAlert => 96.0,
            StatusItem::Jitter => 160.0,
        }
    }
}

fn row_width(items: &[(StatusItem, f32)]) -> f32 {
    let content: f32 = items.iter().map(|(_, width)| *width).sum();
    content + ITEM_GAP * items.len().saturating_sub(1) as f32
}

/// Pure horizontal fit: drops optional items until the row fits `bar_w`.
pub(super) fn fit_items(bar_w: f32, items: &[(StatusItem, f32)]) -> Vec<StatusItem> {
    let bar_w = if bar_w.is_finite() { bar_w.max(0.0) } else { 0.0 };
    let mut kept = items.to_vec();
    while row_width(&kept) > bar_w {
        let next = kept
            .iter()
            .filter_map(|(item, _)| item.drop_rank().map(|rank| (rank, *item)))
            .min_by_key(|(rank, _)| *rank);
        match next {
            Some((_, item)) => kept.retain(|(kept_item, _)| *kept_item != item),
            None => break,
        }
    }
    kept.into_iter().map(|(item, _)| item).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_items() -> Vec<(StatusItem, f32)> {
        [
            StatusItem::Ready,
            StatusItem::Role,
            StatusItem::Portable,
            StatusItem::AdminAction,
            StatusItem::AdminRestartFailed,
            StatusItem::TrayIconFailed,
            StatusItem::Verdict,
            StatusItem::LagReceipt,
            StatusItem::Status,
            StatusItem::ConfigWriteFailed,
            StatusItem::Drops,
            StatusItem::Diag,
            StatusItem::Mode,
            StatusItem::CpuAlert,
            StatusItem::Jitter,
        ]
        .into_iter()
        .map(|item| (item, item.width()))
        .collect()
    }

    fn kept_width(kept: &[StatusItem], original: &[(StatusItem, f32)]) -> f32 {
        let widths: Vec<(StatusItem, f32)> = kept
            .iter()
            .map(|item| (*item, original.iter().find(|(kind, _)| kind == item).unwrap().1))
            .collect();
        row_width(&widths)
    }

    #[test]
    fn fit_items_never_exceeds_the_bar() {
        let items = all_items();
        for bar_w in [860.0, 1000.0, 1150.0, 1480.0] {
            let kept = fit_items(bar_w, &items);
            let width = kept_width(&kept, &items);
            assert!(width <= bar_w, "bar {bar_w} needs {width}");
        }
    }

    #[test]
    fn fit_items_drops_low_priority_items_first() {
        let items = [
            (StatusItem::Drops, StatusItem::Drops.width()),
            (StatusItem::Jitter, StatusItem::Jitter.width()),
        ];
        let kept = fit_items(row_width(&items) - 1.0, &items);
        assert_eq!(kept, vec![StatusItem::Jitter]);
    }

    #[test]
    fn fit_items_drops_in_declared_priority_order() {
        let items = [
            (StatusItem::Drops, 10.0),
            (StatusItem::Jitter, 10.0),
            (StatusItem::Mode, 10.0),
            (StatusItem::Verdict, 10.0),
            (StatusItem::Status, 10.0),
        ];
        let cases = [
            (
                52.0,
                vec![StatusItem::Jitter, StatusItem::Mode, StatusItem::Verdict, StatusItem::Status],
            ),
            (38.0, vec![StatusItem::Mode, StatusItem::Verdict, StatusItem::Status]),
            (24.0, vec![StatusItem::Verdict, StatusItem::Status]),
            (23.0, vec![StatusItem::Status]),
        ];
        for (bar_w, expected) in cases {
            assert_eq!(fit_items(bar_w, &items), expected, "bar {bar_w}");
        }
    }

    #[test]
    fn fit_items_keeps_critical_items_even_when_tight() {
        let items: Vec<(StatusItem, f32)> = [
            StatusItem::Ready,
            StatusItem::Role,
            StatusItem::LagReceipt,
            StatusItem::CpuAlert,
            StatusItem::AdminRestartFailed,
            StatusItem::TrayIconFailed,
            StatusItem::ConfigWriteFailed,
        ]
        .into_iter()
        .map(|item| (item, item.width()))
        .collect();
        assert_eq!(fit_items(100.0, &items).len(), items.len());
    }
}
