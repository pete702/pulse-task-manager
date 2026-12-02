//! Manual Pure ASCII CSV/JSON export for lag receipts (no serde dependency).
use std::path::PathBuf;

use super::blackbox::BlackboxSample;

const CSV_HEADER: &str = "timestamp,cpu_pct,peak_core_pct,ram_pct,commit_pct,disk_mb_s,ping_ms,jitter_ms,packet_loss_pct,culprit_name,verdict\n";

/// CSV has no null literal: an unknown value is an empty cell.
fn num_csv(v: f32) -> String {
    if v.is_finite() {
        format!("{:.2}", v)
    } else {
        String::new()
    }
}

/// JSON unknown is `null`, never a fake zero.
fn num_json(v: f32) -> String {
    if v.is_finite() {
        format!("{:.2}", v)
    } else {
        "null".to_string()
    }
}

fn csv_field(v: &str) -> String {
    let clean: String = v.chars().map(|c| if c.is_ascii() { c } else { '?' }).collect();
    let safe = if clean.starts_with(['=', '+', '-', '@', '\t', '\r', '\n']) {
        format!("'{clean}")
    } else {
        clean
    };
    if safe.contains(',') || safe.contains('"') || safe.contains('\n') || safe.contains('\r') {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

fn json_str(v: &str) -> String {
    let mut out = String::with_capacity(v.len() + 2);
    out.push('"');
    for c in v.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04X}", c as u32)),
            c if c.is_ascii() => out.push(c),
            _ => out.push('?'),
        }
    }
    out.push('"');
    out
}

fn json_optional(v: &Option<String>) -> String {
    match v {
        Some(s) => json_str(s),
        None => "null".to_string(),
    }
}

/// Formats the blackbox window as a CSV document with a header row.
pub fn format_blackbox_csv(samples: &[BlackboxSample]) -> String {
    let mut out = String::from(CSV_HEADER);
    for s in samples {
        let verdict = s.verdict.as_deref().unwrap_or("");
        let row = [
            csv_field(&s.timestamp),
            num_csv(s.cpu_pct),
            num_csv(s.peak_core_pct),
            num_csv(s.ram_pct),
            num_csv(s.commit_pct),
            num_csv(s.disk_mb_s),
            num_csv(s.ping_ms),
            num_csv(s.jitter_ms),
            num_csv(s.packet_loss_pct),
            csv_field(&s.culprit_name),
            csv_field(verdict),
        ];
        out.push_str(&row.join(","));
        out.push('\n');
    }
    out
}

fn json_sample(s: &BlackboxSample) -> String {
    let mut out = String::from("    {\n");
    out.push_str(&format!("      \"timestamp\": {},\n", json_str(&s.timestamp)));
    out.push_str(&format!("      \"cpu_pct\": {},\n", num_json(s.cpu_pct)));
    out.push_str(&format!("      \"peak_core_pct\": {},\n", num_json(s.peak_core_pct)));
    out.push_str(&format!("      \"ram_pct\": {},\n", num_json(s.ram_pct)));
    out.push_str(&format!("      \"commit_pct\": {},\n", num_json(s.commit_pct)));
    out.push_str(&format!("      \"disk_mb_s\": {},\n", num_json(s.disk_mb_s)));
    out.push_str(&format!("      \"ping_ms\": {},\n", num_json(s.ping_ms)));
    out.push_str(&format!("      \"jitter_ms\": {},\n", num_json(s.jitter_ms)));
    out.push_str(&format!("      \"packet_loss_pct\": {},\n", num_json(s.packet_loss_pct)));
    out.push_str(&format!("      \"culprit_name\": {},\n", json_str(&s.culprit_name)));
    out.push_str(&format!("      \"verdict\": {}\n", json_optional(&s.verdict)));
    out.push_str("    }");
    out
}

/// Actual span covered by the exported samples, in whole seconds.
fn window_secs(samples: &[BlackboxSample]) -> u64 {
    let (Some(first), Some(last)) = (samples.first(), samples.last()) else { return 0 };
    last.captured.saturating_duration_since(first.captured).as_secs()
}

/// Formats the blackbox window as a minified-but-readable JSON document.
pub fn format_blackbox_json(samples: &[BlackboxSample]) -> String {
    let mut out = format!(
        "{{\n  \"version\": 1,\n  \"window_secs\": {},\n  \"samples\": [\n",
        window_secs(samples)
    );
    for (idx, s) in samples.iter().enumerate() {
        out.push_str(&json_sample(s));
        if idx + 1 < samples.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("  ]\n}\n");
    out
}

fn receipt_dir() -> Result<PathBuf, String> {
    if let Some(path) = super::persist::state_path() {
        if let Some(parent) = path.parent() {
            return Ok(parent.to_path_buf());
        }
    }
    if super::persist::is_portable_mode() {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        return Ok(exe.parent().map(PathBuf::from).unwrap_or(exe));
    }
    std::env::var_os("LOCALAPPDATA")
        .map(|p| PathBuf::from(p).join("PULSE"))
        .ok_or_else(|| "no config directory available".to_string())
}

fn is_symlink(path: &std::path::Path) -> bool {
    std::fs::symlink_metadata(path).map(|m| m.file_type().is_symlink()).unwrap_or(false)
}

/// Symlink-checked temp write + rename, mirroring the config persist safety rules.
fn atomic_write_file(path: &std::path::Path, payload: &str) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind as K, Write};
    let mut tmp_name = path.file_name().unwrap_or_default().to_os_string();
    tmp_name.push(".tmp");
    let tmp = path.with_file_name(tmp_name);
    if is_symlink(path) || is_symlink(&tmp) {
        return Err(Error::new(K::PermissionDenied, "symlink"));
    }
    match std::fs::symlink_metadata(&tmp) {
        Ok(m) if !m.is_file() => return Err(Error::new(K::AlreadyExists, "tmp collision")),
        Ok(_) => std::fs::remove_file(&tmp)?,
        Err(e) if e.kind() == K::NotFound => {}
        Err(e) => return Err(e),
    }
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    if let Err(e) = f.write_all(payload.as_bytes()).and_then(|_| f.sync_all()) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    drop(f);
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Exports the last minute as both JSON and CSV; returns the JSON path.
/// The pair is written atomically: if JSON fails, the previous CSV is restored.
pub fn export_lag_receipt() -> Result<PathBuf, String> {
    let samples = super::blackbox::snapshot_samples();
    let dir = receipt_dir()?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    if is_symlink(&dir) {
        return Err("receipt directory is a symlink".to_string());
    }
    let csv_path = dir.join("pulse_lag_receipt.csv");
    let json_path = dir.join("pulse_lag_receipt.json");
    let previous_csv = std::fs::read(&csv_path).ok();
    atomic_write_file(&csv_path, &format_blackbox_csv(&samples)).map_err(|e| e.to_string())?;
    if let Err(e) = atomic_write_file(&json_path, &format_blackbox_json(&samples)) {
        // Paired rollback keeps CSV and JSON describing the same window.
        match previous_csv {
            Some(prev) => {
                let _ = atomic_write_file(&csv_path, &String::from_utf8_lossy(&prev));
            }
            None => {
                let _ = std::fs::remove_file(&csv_path);
            }
        }
        return Err(e.to_string());
    }
    Ok(json_path)
}

#[cfg(test)]
#[path = "blackbox_export_tests.rs"]
mod tests;
