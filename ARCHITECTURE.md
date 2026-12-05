# PULSE Architecture & Engineering Rules

PULSE (`pulse_manager`) is a native Windows 10/11 hardware telemetry HUD and process manager
written in Rust (`Edition 2021`, `rust-version = "1.88"`) using `eframe` / `egui` (`0.27.2`).
Current release: **0.6.38**.

## 1. Core Architectural Principles

1. **Decoupled Two-Thread Telemetry Model**:
   - **UI Thread** (`src/app.rs`, `src/ui/`): renders egui widgets, handles input, never calls blocking Win32/sysinfo. Holds `Arc<SystemSnapshot>` for zero-copy per-frame access.
   - **Worker Thread** (`src/core/worker.rs`, `worker_loop.rs`): RAM at 1 Hz (`snapshot_id`), process scans every 3 s fast / 5 s background (`process_scan_id`).
2. **Live UI Structure**: Processes, Memory, Processor, Storage, Network, System & GPU.
3. **Startup Trim & Minimize Hibernation** (`app_trim.rs`): one safe self-trim ~5 s after startup; tray-hidden runs at 0 FPS with event-driven repaints only, while a taskbar-minimized window keeps a rare ~5 s repaint.
4. **Non-Blocking Actions & Cached Elevation**: Open Location and the Restart Manager file-lock finder run on background threads; `is_app_elevated()` is cached via `OnceLock`.

## 2. Hard Modularity & Hygiene Guards

- **Source File Limit** (`MAX_RS_LINES = 450`): every `.rs` file under `src/` and `tests/` is checked by `tests/docs_guard.rs`.
- **Strict ASCII Sources**: `tests/docs_guard.rs` asserts true `is_ascii()` on every `.rs` file and byte-level ASCII on `README.md`, `ARCHITECTURE.md`, `CHANGELOG.md`.
- **Submodule Test Architecture**: unit tests in sibling `*_tests.rs` with `#[cfg(test)] #[path = ...] mod tests;`.
- **Language & Documentation Guards**: zero Cyrillic, zero NUL bytes; README/ARCHITECTURE at most 120 lines / 8192 bytes, CHANGELOG at most 300 lines / 24 KB.
- **Persisted State** (`persist.rs`): atomic write to a temp file, `sync_all`, then rename; blackbox receipts use the same paired-atomic pattern.

## 3. Module Boundaries (`src/`)

- `src/core/`: worker, `SystemSnapshot` channel, state persistence, CLI self-test, 60 s blackbox ring, guards.
- `src/modules/cpu/`: Processor cockpit, per-core grid, top CPU consumers, EcoQoS, safety gate.
- `src/modules/fleet/`: pure fleet model, outlier rules, Fleets view, action bar, truth popovers.
- `src/modules/memory/`: RAM/Swap collector, kernel metrics, spike blackbox, leak hunter.
- `src/modules/storage/`: physical disk I/O, volume handles, freeze spike blackbox.
- `src/modules/network/`: adapter throughput, optional TCP RTT probe, connection grade.
- `src/ui/`: root panel layout, theme, top bar, sidebar, status bar, charts, consumer table.
- `src/platform/`: Win32 adapters (process, disk, GPU, hotkey, OS locale badge, tray).
- `src/app_cmd.rs`: `AppCommand` enum for clean UI-to-state dispatch.

## 4. Shared Helpers

- `ring_history`: series caching, monotonic window bounds and startup single-point guard.
- `chart_kit`: `find_nearest_point`, `find_nearest_index`, `interpolated_y`, `baseline_y`, `chart_frame`.
- `table_kit`: usage bar, sort header, copy row, row highlight.

## 5. Win32 FFI & Safety Invariants

- `#![deny(unsafe_code)]` at crate root. Localized `#[allow(unsafe_code)]` for Win32 only.
- **PID Safety Gate**: always blocks PID 0, 4 and self; 6 kernel pseudo-processes; 27 Windows OS binaries (only under `%SystemRoot%`); 14 security/Defender/anti-cheat binaries (only in trusted roots).
- **3-Point Identity Verification**: basename + creation time + full path, fail-closed.
- **Win11 x64 CFG Normalization**: `virtual_memory() >= 1 TiB` normalized to working set.

## 6. Five Direct Dependencies (pinned exactly)

`eframe`, `egui`, `egui_plot`, `sysinfo`, `windows-sys`. No new crates. `Cargo.lock` committed.
`rust-version = "1.88"`. MIT licensed; third-party texts in `THIRD_PARTY_NOTICES.md`.

## 7. Verification Chain

`cargo fmt --all -- --check`, `cargo check --bin pulse_manager`, Windows and Linux
`cargo clippy --all-targets -- -D warnings`, `cargo test --bin pulse_manager`,
`cargo test --test docs_guard`, `cargo build --release --locked`.
