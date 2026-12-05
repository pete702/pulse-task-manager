//! Pure formatting for the Fleets screen. No egui: every helper is testable.
use super::model::{fleet_all_protected, FleetMember, FleetRow};

const PAD: f32 = 8.0;
const CHEVRON_W: f32 = 16.0;
const COL_CPU_W: f32 = 62.0;
const COL_RAM_W: f32 = 76.0;
const COL_DISK_W: f32 = 116.0;
const COL_GPU_W: f32 = 58.0;
const COL_STATUS_W: f32 = 150.0;
const COL_OUT_W: f32 = 36.0;
const NAME_MIN_W: f32 = 90.0;
/// egui floats the scrollbar over the content; keeping the last column clear of
/// it is what makes the outlier chip visible at the minimum window width.
const SCROLLBAR_ALLOW: f32 = 14.0;

/// Resolved column geometry for one frame. Fixed metric widths never shrink,
/// so numbers are never clipped; only the name cell truncates with `~`.
pub(crate) struct FleetCols {
    pub width: f32,
    pub chev_x: f32,
    pub chev_w: f32,
    pub name_x: f32,
    pub name_w: f32,
    pub cpu_x: f32,
    pub cpu_w: f32,
    pub ram_x: f32,
    pub ram_w: f32,
    pub disk_x: f32,
    pub disk_w: f32,
    pub gpu_x: f32,
    pub gpu_w: f32,
    pub status_x: f32,
    pub status_w: f32,
    pub out_x: f32,
    pub out_w: f32,
    pub show_disk: bool,
    pub show_gpu: bool,
    pub show_status: bool,
}

impl FleetCols {
    pub(crate) fn new(width: f32) -> Self {
        let width = (width - SCROLLBAR_ALLOW).max(200.0);
        let fixed = |status: bool, gpu: bool, disk: bool| {
            PAD + COL_OUT_W
                + COL_CPU_W
                + COL_RAM_W
                + if disk { COL_DISK_W } else { 0.0 }
                + if gpu { COL_GPU_W } else { 0.0 }
                + if status { COL_STATUS_W } else { 0.0 }
        };
        let mut show_status = true;
        let mut show_gpu = true;
        let mut show_disk = true;
        if fixed(true, true, true) + NAME_MIN_W > width {
            show_status = false;
        }
        if fixed(false, true, true) + NAME_MIN_W > width {
            show_gpu = false;
        }
        if fixed(false, false, true) + NAME_MIN_W > width {
            show_disk = false;
        }
        let name_x = PAD + CHEVRON_W;
        let name_w = (width - name_x - fixed(show_status, show_gpu, show_disk)).max(0.0);
        let mut x = name_x + name_w;
        let cpu_x = x;
        x += COL_CPU_W;
        let ram_x = x;
        x += COL_RAM_W;
        let disk_x = x;
        if show_disk {
            x += COL_DISK_W;
        }
        let gpu_x = x;
        if show_gpu {
            x += COL_GPU_W;
        }
        let status_x = x;
        if show_status {
            x += COL_STATUS_W;
        }
        Self {
            width,
            chev_x: PAD,
            chev_w: CHEVRON_W,
            name_x,
            name_w,
            cpu_x,
            cpu_w: COL_CPU_W,
            ram_x,
            ram_w: COL_RAM_W,
            disk_x,
            disk_w: COL_DISK_W,
            gpu_x,
            gpu_w: COL_GPU_W,
            status_x,
            status_w: COL_STATUS_W,
            out_x: x,
            out_w: COL_OUT_W,
            show_disk,
            show_gpu,
            show_status,
        }
    }
}

/// A member name is only worth a cell when it differs from its fleet name.
pub fn member_name_text(f: &FleetRow, m: &FleetMember) -> Option<String> {
    let name = m.name.as_ref();
    let stripped = if name.len() > 4
        && name.is_char_boundary(name.len() - 4)
        && name[name.len() - 4..].eq_ignore_ascii_case(".exe")
    {
        &name[..name.len() - 4]
    } else {
        name
    };
    if stripped.eq_ignore_ascii_case(&f.display_name) {
        None
    } else {
        Some(name.to_owned())
    }
}

/// A value is honest only when every member contributed. Zero coverage is
/// `--`, partial coverage keeps the real value and adds ` *`.
pub fn coverage_text(measured: u16, total: u16, value: impl FnOnce() -> String) -> String {
    if measured == 0 {
        return "--".to_owned();
    }
    let value = value();
    if measured < total {
        format!("{value} *")
    } else {
        value
    }
}

/// One-decimal percentage. Non-finite samples are missing, not zero.
pub fn pct_text(v: f32) -> String {
    if !v.is_finite() {
        return "--".to_owned();
    }
    format!("{v:.1}%")
}

/// Binary GiB with one decimal, rendered with the familiar GB label.
pub fn gib_text(bytes: u64) -> String {
    let gib = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    format!("{gib:.1} GB")
}

/// Read plus write MB/s in the existing table's compact style.
pub fn rate_text(read: f32, write: f32) -> String {
    if !read.is_finite() || !write.is_finite() {
        return "--".to_owned();
    }
    format!("{read:.1}+{write:.1} MB/s")
}

/// Fleet outlier marker. The builder caps this at two entries, and a fully
/// protected fleet has no actionable outlier.
pub fn outlier_chip(f: &FleetRow) -> Option<String> {
    if fleet_all_protected(f) || f.outliers.is_empty() {
        None
    } else {
        Some(format!("!{}", f.outliers.len()))
    }
}

/// Member disk cell: the same read+write rate format as a fleet.
pub fn member_disk_text(m: &FleetMember) -> String {
    rate_text(m.disk_read_mb_s, m.disk_write_mb_s)
}

/// One status badge category; the caller maps it to a theme colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipKind {
    Protected,
    Hog,
    Leak,
    Suspended,
    Eco,
}

const CHIP_PAD: f32 = 8.0;
const CHIP_CHAR_W: f32 = 5.5;
const CHIP_GAP: f32 = 3.0;

/// Badge width for the monospace 9 pt status chips, including padding.
pub(crate) fn chip_width(text: &str) -> f32 {
    text.chars().count() as f32 * CHIP_CHAR_W + CHIP_PAD
}

/// EcoQoS wording. Partial EcoQoS is named as mixed instead of pretending the
/// whole fleet is eco, and the count is the number of eco members, not `f.count`.
pub fn eco_status_text(f: &FleetRow) -> Option<String> {
    if f.eco_mixed {
        return Some("ECO MIX".to_owned());
    }
    if !f.eco {
        return None;
    }
    let count = f.members.iter().filter(|m| m.eco == Some(true)).count();
    Some(format!("ECO {count}"))
}

/// Status badges in display priority. `SYS PROT` is the compact form of
/// `SYSTEM PROTECTED` so protection does not push out the other signals.
pub fn status_candidates(f: &FleetRow) -> Vec<(String, ChipKind)> {
    let mut out = Vec::new();
    if fleet_all_protected(f) {
        out.push(("SYS PROT".to_owned(), ChipKind::Protected));
    }
    if f.hog_count > 0 {
        out.push((format!("HOG {}", f.hog_count), ChipKind::Hog));
    }
    if f.leak_count > 0 {
        out.push((format!("LEAK {}", f.leak_count), ChipKind::Leak));
    }
    if f.suspended_count > 0 {
        out.push((format!("SUSP {}", f.suspended_count), ChipKind::Suspended));
    }
    if let Some(label) = eco_status_text(f) {
        out.push((label, ChipKind::Eco));
    }
    out
}

/// Trailing status labels that did not fit, in priority order. The caller shows
/// them in the `+N` tooltip so no badge disappears without a trace.
pub fn hidden_status_labels(f: &FleetRow, shown: usize) -> Vec<String> {
    status_candidates(f).into_iter().skip(shown).map(|(label, _)| label).collect()
}

/// Fits the priority list into `width`. Everything after the first badge that
/// does not fit is counted as overflow, so the caller can render `+N` instead of
/// silently dropping signals. Room for the overflow badge is reserved by giving
/// back trailing badges when needed.
pub fn status_chips(f: &FleetRow, width: f32) -> (Vec<(String, ChipKind)>, usize) {
    let all = status_candidates(f);
    let mut shown: Vec<(String, ChipKind)> = Vec::new();
    let mut used = 0.0_f32;
    for (label, kind) in &all {
        let w = chip_width(label);
        if used + w > width {
            break;
        }
        used += w + CHIP_GAP;
        shown.push((label.clone(), *kind));
    }
    let mut hidden = all.len() - shown.len();
    while hidden > 0 && !shown.is_empty() {
        let token = format!("+{hidden}");
        if used + chip_width(&token) <= width {
            break;
        }
        shown.pop();
        hidden += 1;
        used = shown.iter().map(|(label, _)| chip_width(label) + CHIP_GAP).sum();
    }
    (shown, hidden)
}
