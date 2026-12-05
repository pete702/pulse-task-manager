//! GPU consumer row model, filtering and sorting (split from system_gpu_table.rs).
use crate::modules::cpu::model::{ProcessId, RawProcessCpuRow};
use crate::platform::dxgi_gpu::DxgiGpuAdapter;
use crate::platform::pdh_gpu::{detect_ai_model_tag, GpuTelemetrySnapshot};

const MIB: f64 = 1_048_576.0;
const ACTIVE_LOCAL: u64 = 1024 * 1024;
const ACTIVE_SHARED: u64 = 16 * 1024 * 1024;
const ACTIVE_GPU: f32 = 0.5;

pub(crate) type GpuSortCol = u8;
pub(crate) const COL_PID: u8 = 0;
pub(crate) const COL_NAME: u8 = 1;
pub(crate) const COL_GPU: u8 = 2;
pub(crate) const COL_LOCAL: u8 = 3;
pub(crate) const COL_SHARED: u8 = 4;
pub(crate) const COL_PAGED: u8 = 5;

#[derive(Clone, Default)]
pub(crate) struct GpuRow {
    pub pid: u32,
    /// Exact process identity, present whenever this row came from a real scan.
    pub id: Option<ProcessId>,
    pub name: String,
    pub name_lower: String,
    pub gpu: Option<f32>,
    pub local: Option<u64>,
    pub shared: Option<u64>,
    pub paged: Option<u64>,
    /// At least one contributing LUID had an unreadable counter: the sum is partial.
    pub local_partial: bool,
    pub shared_partial: bool,
    pub paged_partial: bool,
    /// Spill is decided per LUID, never on a cross-adapter sum.
    pub spill: bool,
    pub flag: String,
}

/// `--` for unavailable counters; a genuinely measured zero renders `0.0 MB`.
pub(crate) fn mib(bytes: Option<u64>) -> String {
    bytes.map_or_else(|| "--".to_owned(), |b| format!("{:.1} MB", b as f64 / MIB))
}

/// Same as [`mib`], but marks a sum that is missing some adapter components.
pub(crate) fn mib_partial(bytes: Option<u64>, partial: bool) -> String {
    let text = mib(bytes);
    if bytes.is_some() && partial {
        format!("{text}*")
    } else {
        text
    }
}

pub(crate) fn is_active(r: &GpuRow) -> bool {
    r.local.is_some_and(|b| b >= ACTIVE_LOCAL)
        || r.shared.is_some_and(|b| b >= ACTIVE_SHARED)
        || r.gpu.is_some_and(|g| g >= ACTIVE_GPU)
}

/// One click only selects. A double click or the row's Inspect button asks the
/// app to reveal the process in Fleets; a double click wins over selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowClick {
    Select,
    Inspect,
}

pub(crate) fn row_click(clicked: bool, double: bool, inspect: bool) -> Option<RowClick> {
    if inspect || double {
        Some(RowClick::Inspect)
    } else if clicked {
        Some(RowClick::Select)
    } else {
        None
    }
}

fn discrete_for_luid(luid: Option<u64>, adapters: &[DxgiGpuAdapter]) -> bool {
    luid.is_some_and(|l| adapters.iter().any(|a| a.luid == l && !a.integrated))
}

pub(crate) fn build_rows(
    ps: &[RawProcessCpuRow],
    snap: &GpuTelemetrySnapshot,
    ad: &[DxgiGpuAdapter],
) -> Vec<GpuRow> {
    // One process lookup per PID; GPU telemetry is grouped by PID so each row is
    // touched once and AI tags are only resolved for real GPU consumers.
    let by_pid: std::collections::HashMap<u32, &RawProcessCpuRow> =
        ps.iter().map(|p| (p.pid, p)).collect();
    let mut map: std::collections::HashMap<u32, GpuRow> = std::collections::HashMap::new();
    for (&(pid, luid), t) in snap.processes.iter() {
        let Some(p) = by_pid.get(&pid) else { continue };
        let e = map.entry(pid).or_insert_with(|| {
            let flag = detect_ai_model_tag(&p.name, p.command_line.as_deref().unwrap_or(""))
                .unwrap_or_default();
            GpuRow {
                pid: p.pid,
                id: Some(p.id()),
                name: p.name.to_string(),
                name_lower: p.name.to_ascii_lowercase(),
                flag,
                ..GpuRow::default()
            }
        });
        if t.local_valid {
            e.local = Some(e.local.unwrap_or(0).saturating_add(t.local_bytes));
        } else {
            e.local_partial = true;
        }
        if t.non_local_valid {
            e.shared = Some(e.shared.unwrap_or(0).saturating_add(t.non_local_bytes));
            // Per-LUID decision: an iGPU record must not make a dGPU spill.
            if crate::platform::dxgi_gpu::adapter_shared_is_spill(
                !discrete_for_luid(Some(luid), ad),
                t.non_local_bytes,
            ) {
                e.spill = true;
            }
        } else {
            e.shared_partial = true;
        }
        if t.paged_valid {
            e.paged = Some(e.paged.unwrap_or(0).saturating_add(t.paged_est_bytes));
        } else {
            e.paged_partial = true;
        }
        e.gpu = match (e.gpu, t.gpu_pct) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
    }
    map.into_values().collect()
}

pub(crate) fn spill_risk(r: &GpuRow) -> bool {
    r.spill
}

pub(crate) fn flags_for(r: &GpuRow) -> String {
    let mut out = String::new();
    if spill_risk(r) {
        out.push_str("Non-Local >128M / Spill Risk");
    }
    if !r.flag.is_empty() {
        if !out.is_empty() {
            out.push_str(" | ");
        }
        out.push_str(r.flag.trim_start_matches("[ ").trim_end_matches(" ]"));
    }
    out
}

pub(crate) fn sort_rows(rows: &mut [GpuRow], col: GpuSortCol, asc: bool) {
    rows.sort_by(|a, b| {
        let primary = match col {
            COL_PID => a.pid.cmp(&b.pid),
            COL_NAME => a.name_lower.cmp(&b.name_lower),
            COL_GPU => a.gpu.unwrap_or(-1.0).total_cmp(&b.gpu.unwrap_or(-1.0)),
            COL_LOCAL => a.local.cmp(&b.local),
            COL_SHARED => a.shared.cmp(&b.shared),
            COL_PAGED => a.paged.cmp(&b.paged),
            _ => a.pid.cmp(&b.pid),
        };
        let primary = if asc { primary } else { primary.reverse() };
        // A total order keeps equal rows from swapping between frames, so a click
        // can never land on a different PID after a repaint.
        primary.then_with(|| a.name_lower.cmp(&b.name_lower)).then_with(|| a.pid.cmp(&b.pid))
    });
}

pub(crate) fn filter_rows(mut rows: Vec<GpuRow>, active_only: bool, search: &str) -> Vec<GpuRow> {
    let q = search.trim().to_ascii_lowercase();
    let pid_q = q.parse::<u32>().ok();
    let hit = |r: &GpuRow| r.name_lower.contains(&q) || pid_q == Some(r.pid);
    rows.retain(|r| (!active_only || is_active(r)) && (q.is_empty() || hit(r)));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::pdh_gpu::is_vram_spill;
    use crate::platform::pdh_gpu_counters::ProcessGpuTelemetry;

    fn row(pid: u32, gpu: f32, local: u64) -> GpuRow {
        GpuRow {
            pid,
            name: format!("p{pid}.exe"),
            gpu: Some(gpu),
            local: Some(local),
            ..Default::default()
        }
    }

    #[test]
    fn plain_click_selects_but_double_or_inspect_navigates() {
        assert_eq!(row_click(true, false, false), Some(RowClick::Select));
        assert_eq!(row_click(true, true, false), Some(RowClick::Inspect));
        assert_eq!(row_click(false, false, true), Some(RowClick::Inspect));
        assert_eq!(row_click(false, false, false), None);
    }

    #[test]
    fn equal_rows_keep_a_stable_order_in_both_directions() {
        let row = |pid: u32, name: &str| GpuRow {
            pid,
            name: name.into(),
            name_lower: name.into(),
            gpu: Some(1.0),
            ..Default::default()
        };
        let mut rows = vec![row(30, "c.exe"), row(10, "a.exe"), row(20, "b.exe")];
        sort_rows(&mut rows, COL_GPU, false);
        let order = |r: &[GpuRow]| r.iter().map(|x| x.pid).collect::<Vec<_>>();
        assert_eq!(order(&rows), vec![10, 20, 30], "equal GPU values tie-break by name");
        sort_rows(&mut rows, COL_GPU, false);
        assert_eq!(order(&rows), vec![10, 20, 30], "a repeated sort never reshuffles");
        sort_rows(&mut rows, COL_GPU, true);
        assert_eq!(order(&rows), vec![10, 20, 30], "ties stay name-ascending when reversed");
    }

    #[test]
    fn gpu_table_rules() {
        let rows = vec![row(1, 0.0, 0), row(2, 3.0, 4 * MIB as u64)];
        assert_eq!(filter_rows(rows.clone(), true, "").len(), 1);
        assert_eq!(filter_rows(rows.clone(), false, "").len(), 2);
        let mut v = filter_rows(rows, false, "");
        sort_rows(&mut v, COL_GPU, false);
        assert_eq!(v[0].pid, 2);
        sort_rows(&mut v, COL_LOCAL, true);
        assert_eq!(v[0].pid, 1);
        let base = GpuRow {
            pid: 9,
            name: "p9.exe".into(),
            gpu: Some(1.0),
            local: Some(4 * MIB as u64),
            shared: Some(200 * MIB as u64),
            spill: true,
            ..Default::default()
        };
        assert!(flags_for(&base).contains("Spill Risk"));
        assert!(!flags_for(&GpuRow { spill: false, ..base.clone() }).contains("Spill"));
        assert_eq!(flags_for(&GpuRow { gpu: None, spill: false, ..base }), "");
        assert!(is_vram_spill(150 * MIB as u64) && !is_vram_spill(MIB as u64));
    }

    #[test]
    fn missing_counters_render_dashes_but_zero_is_real() {
        assert_eq!(mib(None), "--");
        assert_eq!(mib(Some(0)), "0.0 MB");
        assert_eq!(mib(Some(3 * MIB as u64)), "3.0 MB");
        let proc = RawProcessCpuRow { pid: 5, name: "p5.exe".into(), ..Default::default() };
        let mut snap = GpuTelemetrySnapshot::default();
        assert!(!snap.stale, "aggregated snapshots are fresh until PDH fails");
        snap.processes.insert((5, 0), ProcessGpuTelemetry { pid: 5, ..Default::default() });
        let row = &build_rows(std::slice::from_ref(&proc), &snap, &[])[0];
        assert_eq!((row.local, row.shared, row.paged, row.gpu), (None, None, None, None));
        let t = snap.processes.get_mut(&(5, 0)).unwrap();
        t.gpu_pct = Some(0.0);
        t.local_valid = true;
        t.local_bytes = 0;
        t.paged_valid = true;
        let row = &build_rows(std::slice::from_ref(&proc), &snap, &[])[0];
        assert_eq!((row.local, row.paged, row.gpu), (Some(0), Some(0), Some(0.0)));
        assert_eq!(row.shared, None, "an unreadable counter stays a gap");
    }

    #[test]
    fn duplicate_fallback_rows_are_summed_per_pid() {
        use crate::platform::pdh_gpu_counters::ProcessGpuTelemetry;
        let proc = RawProcessCpuRow { pid: 7, name: "p7.exe".into(), ..Default::default() };
        let mut snap = GpuTelemetrySnapshot::default();
        snap.processes.insert(
            (7, 1),
            ProcessGpuTelemetry {
                pid: 7,
                local_valid: true,
                local_bytes: 10,
                ..Default::default()
            },
        );
        snap.processes.insert(
            (7, 2),
            ProcessGpuTelemetry { pid: 7, local_valid: true, local_bytes: 5, ..Default::default() },
        );
        let rows = build_rows(&[proc], &snap, &[]);
        assert_eq!(rows.len(), 1, "one row per process");
        assert_eq!(rows[0].local, Some(15));
    }

    #[test]
    fn partial_counter_sums_are_marked_and_never_invented() {
        assert_eq!(mib_partial(None, true), "--", "no data beats a partial label");
        assert_eq!(mib_partial(Some(3 * MIB as u64), false), "3.0 MB");
        assert_eq!(mib_partial(Some(3 * MIB as u64), true), "3.0 MB*");
        let proc = RawProcessCpuRow { pid: 5, name: "p5.exe".into(), ..Default::default() };
        let mut snap = GpuTelemetrySnapshot::default();
        snap.processes.insert(
            (5, 1),
            ProcessGpuTelemetry {
                pid: 5,
                local_valid: true,
                local_bytes: 3 * MIB as u64,
                ..Default::default()
            },
        );
        snap.processes.insert(
            (5, 2),
            ProcessGpuTelemetry {
                pid: 5,
                local_valid: false,
                local_bytes: 9 * MIB as u64,
                ..Default::default()
            },
        );
        let rows = build_rows(&[proc], &snap, &[]);
        assert_eq!(rows[0].local, Some(3 * MIB as u64), "only readable components are summed");
        assert!(rows[0].local_partial, "the missing component is disclosed");
        assert_eq!(mib_partial(rows[0].local, rows[0].local_partial), "3.0 MB*");
    }

    #[test]
    fn igpu_shared_is_not_spill_just_because_the_pid_uses_a_dgpu() {
        use crate::platform::dxgi_gpu::DxgiGpuAdapter;
        let mk = |luid: u64, integrated: bool| DxgiGpuAdapter {
            name: format!("GPU {luid}"),
            luid,
            vendor_id: if integrated { 0x8086 } else { 0x10DE },
            device_id: 1,
            adapter_kind: "",
            integrated,
            dedicated_limit_bytes: if integrated { 0 } else { 8 << 30 },
            shared_limit_bytes: 1 << 30,
            dedicated_budget_bytes: 0,
        };
        let proc = RawProcessCpuRow { pid: 42, name: "p42.exe".into(), ..Default::default() };
        let mut snap = GpuTelemetrySnapshot::default();
        snap.processes.insert(
            (42, 1),
            ProcessGpuTelemetry {
                pid: 42,
                non_local_valid: true,
                non_local_bytes: 200 * MIB as u64,
                ..Default::default()
            },
        );
        snap.processes.insert(
            (42, 2),
            ProcessGpuTelemetry {
                pid: 42,
                local_valid: true,
                local_bytes: 50 * MIB as u64,
                ..Default::default()
            },
        );
        let rows = build_rows(std::slice::from_ref(&proc), &snap, &[mk(1, true), mk(2, false)]);
        assert_eq!(rows[0].shared, Some(200 * MIB as u64));
        assert!(!rows[0].spill, "iGPU shared memory is not a dGPU spill");
        assert!(!flags_for(&rows[0]).contains("Spill"));

        let mut dgpu_only = GpuTelemetrySnapshot::default();
        dgpu_only.processes.insert(
            (42, 2),
            ProcessGpuTelemetry {
                pid: 42,
                non_local_valid: true,
                non_local_bytes: 200 * MIB as u64,
                ..Default::default()
            },
        );
        let rows = build_rows(&[proc], &dgpu_only, &[mk(1, true), mk(2, false)]);
        assert!(rows[0].spill, "a discrete adapter above the threshold is a real spill");
    }

    #[test]
    fn ai_tag_only_for_gpu_consumers_and_missing_process_is_ignored() {
        let proc = RawProcessCpuRow {
            pid: 8,
            name: "python.exe".into(),
            command_line: Some("python infer.py --model qwen.gguf".into()),
            ..Default::default()
        };
        let mut snap = GpuTelemetrySnapshot::default();
        snap.processes.insert(
            (8, 0),
            ProcessGpuTelemetry { pid: 8, local_valid: true, local_bytes: 4, ..Default::default() },
        );
        snap.processes.insert(
            (9, 0),
            ProcessGpuTelemetry { pid: 9, local_valid: true, local_bytes: 9, ..Default::default() },
        );
        let rows = build_rows(&[proc], &snap, &[]);
        assert_eq!(rows.len(), 1, "telemetry without a process row is dropped");
        assert_eq!(rows[0].flag, "[ AI: qwen.gguf ]");
    }
}
