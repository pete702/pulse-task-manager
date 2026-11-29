//! Self-test GUI application for PULSE.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Instant;

use crate::core::SystemSnapshot;
use crate::i18n::Key;

/// Self-test application for `--self-test` GUI mode.
pub struct SelfTestApp {
    update_ticks: u32,
    snapshot_received: bool,
    snapshot_rx: mpsc::Receiver<Arc<SystemSnapshot>>,
    latest_snapshot: Option<Arc<SystemSnapshot>>,
    started_at: Instant,
    passed: Arc<AtomicBool>,
    /// Keep the worker alive to produce snapshots.
    _worker: crate::core::TelemetryWorker,
}

impl SelfTestApp {
    pub fn new(
        worker: crate::core::TelemetryWorker,
        rx: mpsc::Receiver<Arc<SystemSnapshot>>,
        passed: Arc<AtomicBool>,
    ) -> Self {
        Self {
            update_ticks: 0,
            snapshot_received: false,
            snapshot_rx: rx,
            latest_snapshot: None,
            started_at: Instant::now(),
            passed,
            _worker: worker,
        }
    }
}

impl eframe::App for SelfTestApp {
    fn update(&mut self, ctx: &eframe::egui::Context, _frame: &mut eframe::Frame) {
        // Read snapshots
        let mut got_snapshot = false;
        while let Ok(snapshot) = self.snapshot_rx.try_recv() {
            self.latest_snapshot = Some(snapshot);
            got_snapshot = true;
        }
        if got_snapshot {
            self.snapshot_received = true;
        }

        // Local GUI mode: wait for first snapshot, then count 5 UI update ticks, then check and close.
        if self.snapshot_received {
            self.update_ticks += 1;
            if self.update_ticks >= 5 {
                if let Some(ref snapshot) = self.latest_snapshot {
                    #[cfg(target_os = "windows")]
                    let live_ok = snapshot.pulse_ram_mb.is_some_and(|v| v > 0.0);
                    #[cfg(not(target_os = "windows"))]
                    let live_ok = snapshot.pulse_ram_mb.is_none_or(|v| v.is_finite());
                    // GUI mode enforces the same CPU+memory+finite-rate gate as headless.
                    let core_ok = crate::core::selftest::core_telemetry_ok(snapshot).is_ok();
                    if core_ok && live_ok {
                        self.passed.store(true, Ordering::SeqCst);
                        println!("{}", Key::SelfTestPassedLive.t());
                    } else {
                        eprintln!("{}", Key::SelfTestFailed.t());
                    }
                } else {
                    eprintln!("{}", Key::SelfTestFailed.t());
                }
                ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(25));
            }
        } else if self.started_at.elapsed() > std::time::Duration::from_secs(10) {
            eprintln!("{}", Key::SelfTestFailed.t());
            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(25));
        }
    }
}
