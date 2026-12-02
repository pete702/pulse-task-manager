//! Tests split from blackbox_export.rs for the 280-line guard.
use super::*;
use crate::core::blackbox::BLACKBOX_CAPACITY;

fn sample(i: usize) -> BlackboxSample {
    BlackboxSample {
        seq: i as u64,
        captured: std::time::Instant::now(),
        timestamp: format!("12:00:{:02}", i),
        cpu_pct: 10.0,
        peak_core_pct: 96.0,
        ram_pct: 40.0,
        commit_pct: 50.0,
        disk_mb_s: 5.0,
        ping_ms: 12.0,
        jitter_ms: 3.0,
        packet_loss_pct: 0.0,
        culprit_name: "game.exe".to_string(),
        verdict: Some(format!("12:00:{:02} | 1-Core 96%: game.exe", i)),
    }
}

#[test]
fn csv_has_header_and_escapes_commas() {
    let mut s = sample(1);
    s.culprit_name = "a,b\"c".to_string();
    let csv = format_blackbox_csv(&[s]);
    assert!(csv.starts_with(CSV_HEADER));
    assert!(csv.contains("\"a,b\"\"c\""));
    assert_eq!(csv.lines().count(), 2);
}

#[test]
fn csv_is_ascii_just_like_json() {
    let mut s = sample(3);
    s.culprit_name = "caf\u{e9}.exe,\u{2603}".to_string();
    let csv = format_blackbox_csv(&[s]);
    assert!(csv.is_ascii(), "CSV must be Pure ASCII");
    assert!(csv.contains("caf?.exe,?"));
}

#[test]
fn csv_field_neutralizes_formula_prefixes() {
    for prefix in ['=', '+', '-', '@', '\t', '\r', '\n'] {
        let out = csv_field(&format!("{prefix}cmd|'/c calc'!A0"));
        assert!(out.contains(&format!("'{prefix}")), "prefix {prefix:?} must be neutralized");
    }
    assert!(csv_field("normal.exe").starts_with("normal.exe"));
    let with_comma = csv_field("=a,b");
    assert!(with_comma.starts_with("\"'"), "quoted formula stays prefixed");
}

#[test]
fn json_str_escapes_all_c0_controls() {
    let out = json_str("\u{01}\u{1F}\n\t\r");
    assert!(out.contains("\\u0001"));
    assert!(out.contains("\\u001F"));
    assert!(out.contains("\\u000A"));
    assert!(out.contains("\\u0009"));
    assert!(out.contains("\\u000D"));
    assert!(out.is_ascii());
}

#[test]
fn json_is_ascii_with_all_keys_and_null_verdict() {
    let mut s = sample(2);
    s.verdict = None;
    let json = format_blackbox_json(&[s]);
    assert!(json.is_ascii());
    assert!(json.contains("\"window_secs\": 0"));
    assert!(json.contains("\"verdict\": null"));
    assert!(json.contains("\"cpu_pct\": 10.00"));
    assert!(json.contains("\"packet_loss_pct\": 0.00"));
    assert!(json.contains("\"culprit_name\": \"game.exe\""));
    assert_eq!(BLACKBOX_CAPACITY, 60);
}

#[test]
fn exports_carry_packet_loss_and_the_real_window() {
    let base = std::time::Instant::now();
    let mut a = sample(1);
    a.captured = base;
    a.packet_loss_pct = 12.5;
    let mut b = sample(2);
    b.captured = base + std::time::Duration::from_secs(42);
    let json = format_blackbox_json(&[a.clone(), b]);
    assert!(json.contains("\"window_secs\": 42"), "actual span, not a hardcoded 60");
    assert!(json.contains("\"packet_loss_pct\": 12.50"));
    let csv = format_blackbox_csv(&[a]);
    assert!(csv.starts_with(CSV_HEADER));
    assert!(csv.contains(",12.50,"), "packet loss column is present in CSV");
}

#[test]
fn unknown_numbers_are_empty_in_csv_and_null_in_json() {
    let mut s = sample(4);
    s.commit_pct = f32::NAN;
    let csv = format_blackbox_csv(std::slice::from_ref(&s));
    let row = csv.lines().nth(1).expect("one data row");
    let fields: Vec<&str> = row.split(',').collect();
    assert_eq!(fields[4], "", "unknown commit is an empty CSV cell, not 0.00");
    let json = format_blackbox_json(&[s]);
    assert!(json.contains("\"commit_pct\": null"), "JSON uses null for unknown");
}

#[test]
fn atomic_write_replaces_and_removes_temps() {
    let dir = std::env::temp_dir().join(format!("pulse_bb_export_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("receipt.csv");
    atomic_write_file(&path, "one\n").unwrap();
    atomic_write_file(&path, "two\n").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "two\n");
    assert!(!dir.join("receipt.csv.tmp").exists(), "temp file must be gone");
    let _ = std::fs::remove_dir_all(&dir);
}
