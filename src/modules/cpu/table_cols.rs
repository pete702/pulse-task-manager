//! Interactive resizable column engine for the CPU process table.
//! Nine columns, five of them always on; the rest appear as width allows.
use crate::modules::cpu::model::ProcessCpuItem;
use eframe::egui;
use std::sync::{Mutex, OnceLock};

pub const COL_COUNT: usize = 9;
pub const COL_PID: usize = 0;
pub const COL_NAME: usize = 1;
pub const COL_STATUS: usize = 2;
pub const COL_CLONES: usize = 3;
pub const COL_CPU: usize = 4;
pub const COL_RAM: usize = 5;
pub const COL_DELTA: usize = 6;
pub const COL_DISK: usize = 7;
pub const COL_ECO: usize = 8;

/// Stable persistence slugs. Column order may change; these names may not.
pub const COL_SLUGS: [&str; COL_COUNT] =
    ["pid", "name", "status", "clones", "cpu", "ram", "delta", "disk", "eco"];

/// Resolves a persisted column slug; unknown names are ignored by the codec.
pub fn col_from_slug(slug: &str) -> Option<usize> {
    let slug = slug.trim();
    COL_SLUGS.iter().position(|&s| s == slug)
}

pub type ColWidths = [f32; COL_COUNT];

static PERSISTED_WIDTHS: OnceLock<Mutex<Option<ColWidths>>> = OnceLock::new();

pub fn get_persisted_col_widths() -> Option<ColWidths> {
    PERSISTED_WIDTHS.get().and_then(|m| *m.lock().unwrap_or_else(|e| e.into_inner()))
}

pub fn set_persisted_col_widths(w: Option<ColWidths>) {
    *PERSISTED_WIDTHS.get_or_init(|| Mutex::new(None)).lock().unwrap_or_else(|e| e.into_inner()) =
        w;
}

pub const MIN_COL_W: ColWidths = [52.0, 130.0, 92.0, 56.0, 60.0, 128.0, 84.0, 74.0, 50.0];

/// Columns hidden below their threshold keep the table readable at 860px.
pub fn visible_cols(avail_w: f32) -> [bool; COL_COUNT] {
    [
        true,              // PID
        true,              // PROCESS NAME
        avail_w >= 920.0,  // STATUS
        true,              // CLONES
        true,              // CPU %
        true,              // MEMORY (RAM)
        avail_w >= 700.0,  // 10s DELTA
        avail_w >= 800.0,  // DISK I/O
        avail_w >= 1040.0, // ECO
    ]
}

fn visible_min_sum(vis: &[bool; COL_COUNT]) -> f32 {
    MIN_COL_W.iter().enumerate().filter(|(i, _)| vis[*i]).map(|(_, m)| *m).sum()
}

pub fn default_widths(avail_w: f32) -> ColWidths {
    let vis = visible_cols(avail_w);
    let mut w = MIN_COL_W;
    let others = MIN_COL_W
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != COL_NAME && vis[*i])
        .map(|(_, m)| *m)
        .sum::<f32>();
    w[COL_NAME] = (avail_w - others).max(MIN_COL_W[COL_NAME]);
    fit_column_widths(&mut w, avail_w);
    w
}

pub fn fit_column_widths(widths: &mut ColWidths, avail_w: f32) {
    let vis = visible_cols(avail_w);
    for i in 0..COL_COUNT {
        if !vis[i] {
            widths[i] = 0.0;
            continue;
        }
        if !widths[i].is_finite() || widths[i] < MIN_COL_W[i] {
            widths[i] = MIN_COL_W[i];
        }
    }
    let target = avail_w.max(visible_min_sum(&vis));
    let sum: f32 = widths.iter().sum();
    if sum < target {
        widths[COL_NAME] += target - sum;
    } else if sum > target {
        let mut excess = sum - target;
        let take = (widths[COL_NAME] - MIN_COL_W[COL_NAME]).max(0.0).min(excess);
        widths[COL_NAME] -= take;
        excess -= take;
        if excess > 0.0 {
            let slack: f32 = widths
                .iter()
                .enumerate()
                .filter(|(i, _)| vis[*i] && *i != COL_NAME)
                .map(|(i, w)| (w - MIN_COL_W[i]).max(0.0))
                .sum();
            if slack > 0.0 {
                for i in 0..COL_COUNT {
                    if vis[i] && i != COL_NAME {
                        let room = (widths[i] - MIN_COL_W[i]).max(0.0);
                        widths[i] -= excess * room / slack;
                    }
                }
            }
        }
    }
    let delta = target - widths.iter().sum::<f32>();
    widths[COL_NAME] = (widths[COL_NAME] + delta).max(MIN_COL_W[COL_NAME]);
}

pub fn compute_col_x(left: f32, widths: &ColWidths) -> ColWidths {
    let mut x = [0.0_f32; COL_COUNT];
    x[0] = left;
    for i in 1..COL_COUNT {
        x[i] = x[i - 1] + widths[i - 1];
    }
    x
}

fn next_visible(widths: &ColWidths, mut k: usize) -> Option<usize> {
    while k < COL_COUNT {
        if widths[k] > 0.0 {
            return Some(k);
        }
        k += 1;
    }
    None
}

pub fn apply_drag(widths: &mut ColWidths, i: usize, dx: f32) {
    if i + 1 >= COL_COUNT || !dx.is_finite() || dx == 0.0 {
        return;
    }
    let Some(j) = next_visible(widths, i + 1) else { return };
    if dx > 0.0 {
        let mut need = dx;
        let mut k = j;
        while k < COL_COUNT && need > 0.0 {
            if widths[k] > 0.0 {
                let t = (widths[k] - MIN_COL_W[k]).max(0.0).min(need);
                widths[k] -= t;
                need -= t;
            }
            k += 1;
        }
        widths[i] += dx - need;
    } else {
        let mut need = -dx;
        let mut freed = 0.0;
        let mut k = i as isize;
        while k >= 0 && need > 0.0 {
            let idx = k as usize;
            if widths[idx] > 0.0 {
                let t = (widths[idx] - MIN_COL_W[idx]).max(0.0).min(need);
                widths[idx] -= t;
                freed += t;
                need -= t;
            }
            k -= 1;
        }
        widths[j] += freed;
    }
    let vis = [
        widths[0] > 0.0,
        widths[1] > 0.0,
        widths[2] > 0.0,
        widths[3] > 0.0,
        widths[4] > 0.0,
        widths[5] > 0.0,
        widths[6] > 0.0,
        widths[7] > 0.0,
        widths[8] > 0.0,
    ];
    for i in 0..COL_COUNT {
        if vis[i] && (!widths[i].is_finite() || widths[i] < MIN_COL_W[i]) {
            widths[i] = MIN_COL_W[i];
        }
    }
}

pub fn autofit_widths(widths: &mut ColWidths, i: usize, rows: &[ProcessCpuItem]) {
    if i >= COL_COUNT {
        return;
    }
    if i == COL_NAME {
        let total: f32 = widths.iter().sum();
        let longest = rows.iter().map(|r| r.name.chars().count()).max().unwrap_or(0) as f32;
        let want0 = (longest * 7.1 + 14.0).max(MIN_COL_W[COL_NAME]);
        let others_min = MIN_COL_W
            .iter()
            .enumerate()
            .filter(|(k, _)| *k != COL_NAME && widths[*k] > 0.0)
            .map(|(_, v)| *v)
            .sum::<f32>();
        let want = want0.min((total - others_min).max(MIN_COL_W[COL_NAME]));
        let delta = want - widths[COL_NAME];
        widths[COL_NAME] = want;
        if delta > 0.0 {
            let mut need = delta;
            for k in (0..COL_COUNT).rev() {
                if k == COL_NAME || widths[k] <= 0.0 {
                    continue;
                }
                if need <= 0.0 {
                    break;
                }
                let t = (widths[k] - MIN_COL_W[k]).max(0.0).min(need);
                widths[k] -= t;
                need -= t;
            }
        } else if delta < 0.0 {
            let slack: Vec<usize> =
                (0..COL_COUNT).filter(|k| *k != COL_NAME && widths[*k] > 0.0).collect();
            if !slack.is_empty() {
                let share = -delta / slack.len() as f32;
                for k in slack {
                    widths[k] += share;
                }
            }
        }
    } else if widths[i] > 0.0 {
        let freed = (widths[i] - MIN_COL_W[i]).max(0.0);
        if freed > 0.0 {
            widths[i] = MIN_COL_W[i];
            widths[COL_NAME] += freed;
        }
    }
    fit_column_widths(widths, widths.iter().sum::<f32>());
}

pub fn truncate_name(name: &str, w: f32) -> std::borrow::Cow<'_, str> {
    if w < 14.0 {
        return std::borrow::Cow::Borrowed("...");
    }
    let m = (((w - 14.0) / 7.1).floor() as usize).max(12);
    if name.chars().count() <= m {
        return std::borrow::Cow::Borrowed(name);
    }
    let mut s: String = name.chars().take(m.saturating_sub(1)).collect();
    s.push('~');
    std::borrow::Cow::Owned(s)
}

pub fn col_widths(ui: &mut egui::Ui, avail_w: f32) -> ColWidths {
    let id = egui::Id::new("pulse_cpu_table_col_widths");
    let mut w = ui.ctx().data_mut(|d| {
        *d.get_temp_mut_or_insert_with(id, || {
            get_persisted_col_widths().unwrap_or_else(|| default_widths(avail_w))
        })
    });
    fit_column_widths(&mut w, avail_w);
    ui.ctx().data_mut(|d| {
        let prev: Option<ColWidths> = d.get_temp(id);
        if prev != Some(w) {
            d.insert_temp(id, w);
        }
    });
    w
}

/// Separator drag delta from the last valid pointer x; never a NaN snap-back.
pub fn drag_dx(current: Option<f32>, last: Option<f32>, start_x: f32) -> Option<f32> {
    current.filter(|px| px.is_finite()).or(last.filter(|px| px.is_finite())).map(|px| px - start_x)
}

pub fn draw_separators(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    widths: &mut ColWidths,
    rows: &[ProcessCpuItem],
) {
    let col_x = compute_col_x(rect.left(), widths);
    for i in 0..(COL_COUNT - 1) {
        if widths[i] <= 0.0 || widths[i + 1] <= 0.0 {
            continue;
        }
        let bx = col_x[i + 1];
        let resp = ui.interact(
            egui::Rect::from_min_max(
                egui::pos2(bx - 2.0, rect.top()),
                egui::pos2(bx + 2.0, rect.bottom()),
            ),
            egui::Id::new("pulse_cpu_col_div").with(i),
            egui::Sense::click_and_drag(),
        );
        let hot = resp.hovered() || resp.dragged();
        if hot {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        // Anchor each frame to the drag-start widths: cumulative pointer deltas must not compound.
        let drag_id = egui::Id::new("pulse_cpu_col_drag").with(i);
        let px_id = egui::Id::new("pulse_cpu_col_drag_px").with(i);
        let px = ui.ctx().pointer_interact_pos().map(|p| p.x).filter(|p| p.is_finite());
        if let Some(px) = px {
            ui.ctx().data_mut(|d| d.insert_temp(px_id, px));
        }
        if resp.drag_started() {
            if let Some(px) = px {
                ui.ctx().data_mut(|d| d.insert_temp(drag_id, (*widths, px)));
            }
        }
        let mut changed = false;
        if resp.dragged() {
            let base: Option<(ColWidths, f32)> = ui.ctx().data(|d| d.get_temp(drag_id));
            let last: Option<f32> = ui.ctx().data(|d| d.get_temp(px_id));
            if let Some((base, start_x)) = base {
                if let Some(dx) = drag_dx(px, last, start_x) {
                    let mut w = base;
                    apply_drag(&mut w, i, dx);
                    changed = w != *widths;
                    *widths = w;
                }
            }
        } else if resp.drag_stopped() {
            ui.ctx().data_mut(|d| d.remove_temp::<(ColWidths, f32)>(drag_id));
            ui.ctx().data_mut(|d| d.remove_temp::<f32>(px_id));
        }
        if resp.double_clicked() {
            autofit_widths(widths, i, rows);
            changed = true;
        }
        if changed {
            set_persisted_col_widths(Some(*widths));
            ui.ctx().request_repaint();
        }
        let (col, sw) = if hot {
            (crate::theme::colors::ACCENT_CYAN, 1.75_f32)
        } else {
            (crate::theme::colors::BORDER, 1.0_f32)
        };
        ui.painter().line_segment(
            [egui::pos2(bx, rect.top()), egui::pos2(bx, rect.bottom())],
            egui::Stroke::new(sw, col),
        );
    }
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("pulse_cpu_table_col_widths"), *widths));
}

#[cfg(test)]
#[path = "table_cols_tests.rs"]
mod tests;
