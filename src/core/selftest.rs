//! Self-test module for PULSE: headless validation, GUI self-test app, and CI/GUI dispatch.

use std::env;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::core::selftest_app::SelfTestApp;
use crate::core::spawn_telemetry_worker;
use crate::i18n::{current_lang, set_lang, Lang};
use crate::modules::memory::history::MemoryHistory;
use crate::platform::actions::{open_process_file_location, terminate_process_group};
#[cfg(target_os = "windows")]
use crate::platform::handle::SafeHandle;
use crate::platform::handle::{is_app_elevated, is_protected_process, verify_pid_safety_gate};
use crate::platform::target::ProcessTarget;
use crate::platform::trim::{
    trim_process_group, trim_processes_working_sets, ReclaimReport, TrimSkipReason,
};

/// Runs a completely headless self-test without eframe/OpenGL.
fn fail_selftest(e: String) -> ! {
    eprintln!("[SelfTest] FAILED: {}", e);
    std::process::exit(1);
}

/// Core gate shared by headless and GUI self-tests: CPU *and* memory telemetry
/// must both be present, and every rate must be finite.
pub fn core_telemetry_ok(snap: &crate::core::SystemSnapshot) -> Result<(), String> {
    if snap.cpu.is_none() {
        return Err("Selftest snapshot missing CPU telemetry".to_string());
    }
    if snap.memory.is_none() {
        return Err("Selftest snapshot missing memory telemetry".to_string());
    }
    let rates = [
        snap.storage.read_mb_s,
        snap.storage.write_mb_s,
        snap.network.rx_mbps,
        snap.network.tx_mbps,
        snap.cpu.as_ref().map(|c| c.total_pct).unwrap_or(0.0),
        snap.memory.as_ref().map(|m| m.ram_usage_percent()).unwrap_or(0.0),
    ];
    if rates.iter().any(|v| !v.is_finite()) {
        return Err("Selftest telemetry rates are not finite".to_string());
    }
    Ok(())
}

pub fn run_headless_self_test() -> Result<(), String> {
    println!("[SelfTest] Starting headless self-test...");
    let (worker, rx) = spawn_telemetry_worker();
    let latest = worker.latest.clone();
    let mut samples = Vec::new();
    let start = std::time::Instant::now();
    while start.elapsed() < Duration::from_secs(6) && samples.len() < 2 {
        if let Ok(snap) = rx.try_recv() {
            samples.push(snap);
        }
        thread::sleep(Duration::from_millis(50));
    }
    if samples.len() < 2 {
        return Err(format!("Expected 2 snapshots, received {}", samples.len()));
    }
    let snap = &samples[0];
    println!(
        "[SelfTest] Received snapshot: uptime={}s, pulse_ram={}",
        snap.uptime_secs,
        snap.pulse_ram_text()
    );
    #[cfg(target_os = "windows")]
    {
        if snap.uptime_secs == 0 {
            return Err("uptime_secs is 0".to_string());
        }
        match snap.pulse_ram_mb {
            Some(mb) if mb.is_finite() && mb > 0.0 => {}
            Some(_) => {
                return Err("pulse_ram_mb <= 0.0 (K32GetProcessMemoryInfo failed or returned zero)"
                    .to_string())
            }
            None => {
                return Err("pulse_ram_mb unavailable (K32GetProcessMemoryInfo failed)".to_string())
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if snap.pulse_ram_mb.is_some_and(|v| !v.is_finite()) {
            return Err("pulse_ram_mb not finite".to_string());
        }
    }
    core_telemetry_ok(snap)?;
    if !((snap.os_scheduler_jitter_ms as f64).is_finite()
        && (snap.os_scheduler_jitter_ms as f64) >= 0.0)
    {
        return Err("Selftest jitter is not finite".to_string());
    }
    if let Some(ref mem) = snap.memory {
        println!(
            "[SelfTest] MemorySnapshot: ram_total={} bytes, ram_used={} bytes, swap_total={} bytes",
            mem.ram_total_bytes, mem.ram_used_bytes, mem.swap_total_bytes
        );
        #[cfg(target_os = "windows")]
        {
            if mem.ram_total_bytes == 0 {
                return Err("ram_total_bytes is 0".to_string());
            }
            if mem.ram_usage_percent() <= 0.0 {
                return Err(format!(
                    "ram_usage_percent is {:.2} (expected > 0)",
                    mem.ram_usage_percent()
                ));
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            if !mem.ram_usage_percent().is_finite() {
                return Err("ram_usage_percent not finite".to_string());
            }
        }
        println!("[SelfTest] FULL scan: scan_ms={:.3}, processes={}, snapshot_id={}, process_scan_id={}, overflows={}",
            mem.scan_duration_ms, mem.processes.len(), mem.snapshot_id, mem.process_scan_id, mem.channel_overflows);
        if let Some(ref fast) = samples[1].memory {
            let shared = std::sync::Arc::ptr_eq(&mem.processes, &fast.processes);
            println!("[SelfTest] FAST RAM tick: scan_ms={:.3}, processes={}, snapshot_id={}, process_scan_id={}, arc_shared={}",
                fast.scan_duration_ms, fast.processes.len(), fast.snapshot_id, fast.process_scan_id, shared);
        }
        let mut history = MemoryHistory::new();
        history.push(mem);
        if history.len() != 1 {
            return Err(format!("MemoryHistory len is {} (expected 1)", history.len()));
        }
        #[cfg(target_os = "windows")]
        if history.peak_ram_percent <= 0.0 {
            return Err(format!(
                "peak_ram_percent is {:.2} (expected > 0)",
                history.peak_ram_percent
            ));
        }
        #[cfg(not(target_os = "windows"))]
        if !history.peak_ram_percent.is_finite() {
            return Err("peak_ram_percent not finite".to_string());
        }
        println!(
            "[SelfTest] MemoryHistory: len={}, peak_ram={:.2}%",
            history.len(),
            history.peak_ram_percent
        );
    }
    println!(
        "[SelfTest] self_ram={}, channel_overflows={}",
        snap.pulse_ram_text(),
        latest.overflow_count()
    );
    set_lang(Lang::En);
    if current_lang() != Lang::En {
        return Err("i18n set_lang En failed".to_string());
    }
    println!("[SelfTest] i18n set_lang: En OK");
    let _ = is_app_elevated();
    for (pid, name) in
        [(0u32, "System"), (4u32, "System"), (std::process::id(), "pulse_manager.exe")]
    {
        if !is_protected_process(pid, name) || verify_pid_safety_gate(pid, name).is_ok() {
            return Err(format!("PID {pid} must be rejected by safety/protected guards"));
        }
    }
    for name in ["csrss.exe", "lsass.exe"] {
        if !is_protected_process(12345, name) || verify_pid_safety_gate(12345, name).is_ok() {
            return Err(format!("{name} must be rejected by safety/protected guards"));
        }
    }
    #[cfg(target_os = "windows")]
    if SafeHandle::open(0, 0).is_some() || SafeHandle::open_process(4).is_some() {
        return Err("Protected kernel PIDs must not yield usable process handles".to_string());
    }
    let _targets: &[ProcessTarget] = &[];
    let _report: ReclaimReport = trim_process_group(_targets);
    let _ = trim_processes_working_sets(_targets);
    let _ = terminate_process_group(_targets);
    assert!(
        open_process_file_location(std::path::Path::new("")).is_err(),
        "empty executable path must be rejected before spawning Explorer"
    );
    let _ = TrimSkipReason::Protected;
    println!("[SelfTest] Memory Actions Engine & Safety Gate: API surface OK");
    println!("[SelfTest] {}", crate::i18n::Key::SelfTestPassedHeadless.t());
    Ok(())
}

/// Runs the self-test: headless in CI (without OpenGL), with 5-frame GUI locally.
pub fn run_self_test(options: eframe::NativeOptions) -> eframe::Result<()> {
    let is_ci = env::var("CI").is_ok() || env::var("GITHUB_ACTIONS").is_ok();
    if is_ci {
        println!("[SelfTest] CI environment detected -- running headless self-test without OpenGL");
        let _ = run_headless_self_test().map_err(fail_selftest);
        return Ok(());
    }
    let passed = Arc::new(AtomicBool::new(false));
    let passed_clone = Arc::clone(&passed);
    let app_creator = Box::new(move |cc: &eframe::CreationContext<'_>| {
        crate::theme::setup_fonts(&cc.egui_ctx);
        crate::theme::apply_obsidian_theme(&cc.egui_ctx);
        let (worker, rx) = spawn_telemetry_worker();
        Box::new(SelfTestApp::new(worker, rx, Arc::clone(&passed_clone))) as Box<dyn eframe::App>
    });
    match eframe::run_native("PULSE Self-Test", options, app_creator) {
        Ok(()) => {
            if !passed.load(Ordering::SeqCst) {
                fail_selftest("GUI self-test did not pass validation".to_string());
            }
            Ok(())
        }
        Err(e) => {
            eprintln!("[SelfTest] eframe failed: {}. Falling back to headless mode.", e);
            println!("[SelfTest] Fallback to headless self-test");
            let _ = run_headless_self_test().map_err(fail_selftest);
            Ok(())
        }
    }
}

#[cfg(test)]
#[path = "selftest_tests.rs"]
mod selftest_tests;
