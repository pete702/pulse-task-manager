# PULSE -- Windows System, Storage, Network & Process Telemetry HUD

[![CI](https://github.com/pete702/pulse-task-manager/actions/workflows/ci.yml/badge.svg)](https://github.com/pete702/pulse-task-manager/actions)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![Platform: Windows 10/11 x64](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0078D4.svg)](https://github.com/pete702/pulse-task-manager/releases)

A native Windows 10/11 task manager in Rust + egui that stays responsive even when the built-in
Task Manager lags. Single portable executable, about **6.1 MB** with two embedded fonts; a
`< 5 MB` trimmed build is a planned optimization.

[Download Latest Portable .exe (Windows 10/11 x64)](https://github.com/pete702/pulse-task-manager/releases/latest)

Releases are published automatically: a push to `main` that passes CI is tagged `v<version>` and
uploaded as `PULSE_v<version>_windows_x64.exe` with its checksum.

<!-- ![PULSE Preview](docs/preview.png) -->

## Why PULSE?

- **User-mode only.** Standard Win32 APIs, no kernel drivers, no injection, no hooks. Safe to run alongside anti-cheat software.
- **Local-first.** No telemetry, analytics or phoning home. The only optional network use is the toggleable TCP latency probe (documented in [SECURITY.md](SECURITY.md)).
- **Fleets, not a PID list.** Every process belongs to an application fleet with an outlier member, four actions (Trim, Freeze/Thaw, Quiet/Unquiet, End), per-member results and session undo.
- **RAM Composition.** See In Use, OS Cache, and Free RAM plus Commit Charge and Kernel Pools (paged / non-paged).
- **Physical Disk & Top-8 I/O.** Per-disk read/write rates and the top consumers, with fresh-spike detection.
- **Network Ping/Jitter Grade.** Live throughput plus a `TOURNAMENT READY` / `STABLE` / `BUFFERBLOAT / JITTER` / `PACKET LOSS` / `OFFLINE` / `PROBE OFF` connection grade.
- **3-Point Identity Safety Gate.** Basename, creation time, and full path verified before any trim or kill. Frozen target lists on confirmation.
- **Honest health pills.** `Nominal` / `Elevated` / `Low Space` come from live RAM, commit and volume thresholds -- never hardcoded greens.
- **Minimize Hibernation & Startup Trim.** Tray-hidden draws nothing (0 FPS) and reacts only to real events; a taskbar-minimized window keeps a rare repaint. Trims its own working set once at startup and on minimize.

## Comparison

| Feature | PULSE | Windows 11 Task Manager | System Informer |
| :--- | :--- | :--- | :--- |
| Portable single exe (~6.1 MB) | Yes | No | No |
| Fleet rows with outlier and per-member actions | Yes | No | Partial |
| RAM composition + kernel pools | Yes | Partial | Yes |
| Network ping/jitter grade | Yes | No | No |
| Local-only, zero telemetry | Yes | No | Yes |

## Tabs

- `Processes` -- Fleets: application rows, members, outlier, sort/filter/search, truth popovers, Trim/Freeze/Quiet/End with per-member results and undo
- `Memory (RAM)` -- composition bar, commit charge, kernel pools, top memory consumers, history chart
- `Processor (CPU)` -- per-core grid, bottleneck alert, top CPU consumers
- `Storage` -- physical disks, I/O rates, freeze spike blackbox
- `Network` -- adapter throughput, ping/jitter radar, connection grade, optional TCP probe toggle
- `System & GPU` -- adapter VRAM telemetry, per-process GPU engine/VRAM table, stale-data badges

## Hotkeys

- `Ctrl+1..6` -- switch tabs
- `Ctrl+F` -- focus the Fleets search
- `F5` -- force process scan
- `F10` -- pause/resume telemetry
- `Esc` -- clear search or selection
- `Space` -- pause collection (on table)

## Build from Source

Requires Rust 1.88+ on Windows 10/11 (x64 MSVC toolchain):

```powershell
git clone https://github.com/pete702/pulse-task-manager.git
cd pulse-task-manager
cargo build --release --locked
```

Five direct dependencies, all pinned exactly: `eframe`, `egui`, `egui_plot`, `sysinfo`,
`windows-sys`. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## CLI Flags

```powershell
pulse_manager.exe --version   # Prints: PULSE v0.6.37 (pulse_manager)
pulse_manager.exe --help      # Prints usage
pulse_manager.exe --self-test # Headless CI self-test
```

## Documentation & License

For developers: [Architecture & Engineering Rules](ARCHITECTURE.md).
Security policy and data-flow guarantees: [SECURITY.md](SECURITY.md).
Contributing: [CONTRIBUTING.md](CONTRIBUTING.md).

Licensed under the [MIT License](LICENSE). Copyright (c) 2026 Petro (pete702).
