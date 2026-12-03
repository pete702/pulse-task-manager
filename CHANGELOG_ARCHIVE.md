# Changelog Archive (0.1.x - 0.6.23)

Archived entries from 0.1.x-0.6.23. Recent entries live in CHANGELOG.md.

## [0.6.23]
- **charts**: Processor and Memory now use the shared chart layer: matching frame, 1m/5m/15m header, 1.5px curves, clickable legend, one scanner and honest `NaN` gaps; the old duplicated HUD code is gone.
## [0.6.22]
- **charts**: one shared visual layer for the real-time plots, starting with System & GPU: matching substrate, 1px frame, 1.5px curves with 4% fill, unified 1m/5m/15m header, clickable legend and one hover scanner; GPU keeps its hybrid VRAM adapter, 15m history and STALE badge.
## [0.6.21]
- **ui**: exact Obsidian Cyan design tokens, an 11-role type scale, vector icons, shared 1px-state buttons, a softer 4% sparkline fill, and one shared 1 Hz spark cache for the sidebar and KPI strips.
## [0.6.20]
- **gpu**: hybrid laptops report the discrete VRAM, stale PDH shows `STALE`/`--` instead of frozen numbers, fallback counters no longer fake `Paged (est)`, AI tags scan the whole command line, and the consumer table indexes telemetry once per frame.
- **storage/network**: the sidebar sparkline and the tab chart keep separate caches, so both stop rebuilding every frame; long pauses no longer draw a flat stale line across the cutoff.
- **cpu**: the row menu snapshots its clone group and suspended state, clone selection follows the executable path, dragging a column keeps the last valid pointer position, and core tooltips are built only on hover.
- **network**: probe shutdown uses an atomic flag, so a full command queue can no longer leave the worker running.
## [0.5.42] - 2026-11-23
- **pdh/storage**: LUID-less engine %, real probe traffic, disk rate once, CSV/UI/instance fixes.
## [0.5.41] - 2026-11-23
- **core**: drain async save on exit; per-worker controls, probe TTL, rate prune, blackbox restart fix.
## [0.5.40] - 2026-11-23
- **platform/pdh-gpu**: per-process telemetry keyed by (PID, LUID) so iGPU and dGPU usage never overwrite each other; per-PID counter fallback replaces silent zero.
- **ui/System GPU**: Spill Risk badge uses only the adapter's own Non-Local bytes; unavailable counters render as --.
## [0.5.39] - 2026-11-23
- **platform/win32**: ERROR_MORE_DATA is a BOOL failure in SCM/Run-key reads; clean empty lists refresh cache, incomplete keys are never cached silently; Restart Manager keys use 33 WCHARs.
- **platform/tray/hybrid**: tray modify falls back to add and restores a stranded hidden window; truncated CPU records fail closed.
- **app_tray/mini-hud/qos**: viewport hide fallback, primary-hotkey-only registration, preserved Mini-HUD geometry and clean EcoQoS disable.
## [0.5.38] - 2026-11-22
- **platform/pdh-gpu**: headless adapter totals of zero no longer fail the live smoke test; adapter-dominates-process invariant moved to a deterministic fixture test.
- **app_tray**: local Ctrl+Shift+F9 fallback yields to the registered global hotkey, eliminating rare double-toggle across tray and UI threads.
## [0.5.37] - 2026-11-22
- **platform/linux-ci**: cfg-gated Win32-only helpers and removed the unread history_len field so clippy -D warnings is clean on ubuntu-latest.
- **platform/pdh-gpu**: headless live sampling test only asserts adapter totals when hardware adapters are actually reported.
## [0.5.36] - 2026-11-22
- **platform/linux-ci**: cfg-gate Windows-only helpers and imports so clippy -D warnings passes on ubuntu-latest.
## [0.5.35] - 2026-11-22
- **platform/hotkey**: third Ctrl+Shift+F10 fallback, exact HK status label, tray host window HWND 0 with WM_NULL wake and maximized-to-Mini-HUD restore.
- **ui/mini-hud**: unmaximize before resizing, 124px strip height that fits verdict and metrics, maximized-state restore on exit.
## [0.5.34] - 2026-11-22
- **ui/System GPU**: bounded one-row filter strip, 265 px cockpit row and headless visibility assertions for card, chart and consumers table.
## [0.5.33] - 2026-11-22
- **ui/System GPU**: top-down cockpit columns so adapter card, chart and consumers table draw on frame 1; single filter strip; full-width striped tables.
- **platform/services**: treat ERROR_SUCCESS as success in EnumServicesStatusExW, byte-accurate buffer sizing, resume reset and wide-name bounds; live SCM test requires >= 10 services without partial data.
## [0.5.32] - 2026-11-22
- **core/memory/ui**: verdict expiry, leak slope, palette search.
## [0.5.31] - 2026-11-22
- **platform/gpu**: slot-14 proof, AMD APU, per-LUID spill, PDH backoff.
## [0.5.30] - 2026-11-22
- **platform/windows**: safe resume retention, clean mutex reacquire, tray warning.
## [0.5.29] - 2026-11-22
- **platform/windows**: aligned buffers, bounded reads, MORE_DATA retries, fail-closed identity.
## [0.5.28] - 2026-11-22
- **ui/System GPU**: symmetric 2-column cockpit with live VRAM/GPU history chart, sortable consumers table, fixed adapter pill and VRAM sidebar badge.
## [0.5.27] - 2026-11-21
- **platform/pdh**: system-wide adapter VRAM from `GPU Adapter Memory` counters matched by LUID, plus per-PID GPU %, paged estimate, iGPU spill suppression, HF `org/repo` tags, 5s-60s backoff and a VRAM/GPU history ring; DXGI `QueryVideoMemoryInfo` is budget-only.
## [0.5.26] - 2026-11-21
- **platform/dxgi**: verified COM slots (EnumAdapters1 12, GetDesc1 10, QueryVideoMemoryInfo 14, never 16) with guarded adapter3 QueryInterface and safe fallback to descriptor VRAM totals.
- **platform/pdh**: 8-byte aligned Vec<u64> item buffer, PDH_FMT_DOUBLE|NOCAP100, strict MORE_DATA/count/CStatus bounds and null-name checks, clean baseline on open.
- **ui/System**: honest `--` for zero-limit memory bars and live crash-free DXGI/PDH Windows smoke tests.
## [0.5.25] - 2026-11-21
- **ui/command-palette**: centered Ctrl+K palette with fuzzy command/process search, arrow navigation, Enter/click execution and auto-focused input.
- **chrome/app-render**: `[ Ctrl+K ]` header button, global shortcut wiring, and palette-aware Escape handling.
## [0.5.24] - 2026-11-21
- **platform/services-startup**: read-only SCM enumeration via advapi32 (RAII handles, 5 s cache) and HKCU/HKLM Run-key autostart values.
- **ui/System**: 3-mode switcher `[ GPU & VRAM ] [ Services (SCM) ] [ Startup (Run) ]` with filters, refresh, PID jump and click-to-copy commands.
## [0.5.23] - 2026-11-21
- **platform/hybrid-cores**: cached `GetLogicalProcessorInformationEx` EfficiencyClass scan; P/E mask split only on genuine hybrid CPUs (<=64 logical cores).
- **cpu menu**: verified `[ P-Cores ]`, `[ E-Cores ]`, `[ All Cores ]` affinity actions on the persistent MenuJob worker with 3-point identity binding.
## [0.5.22] - 2026-11-21
- **platform/pdh**: lazy persistent `PdhAddEnglishCounterW` query for per-process GPU Local/Non-Local usage, throttled to 2 s and closed via `PdhCloseQuery` on drop.
- **ui/System GPU**: live DXGI adapter cards and per-process VRAM table with `[VRAM Spill]`, `[ AI: <model> ]`, honest `--` and dwm.exe tooltip.
## [0.5.21] - 2026-11-21
- **platform/dxgi**: pure user-mode GPU enumeration via dxgi.dll with RAII COM release, LUID, VRAM budgets and integrated/discrete classification.
- **platform**: no D3DKMT calls, so sleeping laptop dGPUs stay at 0.0 W; software adapters used only when no hardware GPU exists.
## [0.5.20] - 2026-11-21
- **memory/leak-detector**: bounded 30s sampling of the top 128 processes detects slow 5-minute monotonic leaks at >= 1 MB/min without burst false positives.
- **ui**: `[LEAK +N MB/m]` badge in the process table memory column and in the memory chart header.
## [0.5.19] - 2026-11-21
- **core/blackbox**: 60-second RAM ring buffer scores disk, commit, single-core and jitter signals into timestamped freeze verdicts.
- **ui/export**: verdict shown in status bar and Mini-HUD; Lag-Receipt button writes manual ASCII JSON/CSV to the config directory.
## [0.5.18] - 2026-11-21
- **privacy/admin**: status bar ADMIN/USER badge, portable indicator and Restart as Admin with mutex handoff and UAC cancel fallback.
- **portable mode**: `--portable` or side-by-side `pulse.cfg` keeps config and panic logs in the executable directory.

## [0.4.97] - 2026-04-12

- **Batch Actions (B09-B-01/B09-B-02)**: structured terminate/trim skip counts and clear summaries; no silent skips or early aborts.
- **Handle Safety (B09-B-05/B09-B-06)**: query-first handle verification with live path-aware gate; error 87 mapped to access denied.
- **Explorer/Compat (B09-B-07/B09-B-08/B09-B-10/B09-B-13)**: strict path sanitizer and existence checks, honest non-Windows stubs, renamed trim_processes_working_sets, expanded deterministic tests.

## [0.4.96] - 2026-04-12

- **Safety Lists (B09-B-04/B09-B-12)**: canonical normalized protected entries, removed dead .sys names, added ctfmon/smartscreen/mpcmdrun categories.
- **Path-Aware Gate (B09-B-03)**: verify_pid_safety_gate_ex with fail-closed no-path and trusted-root checks for OS/Defender/anti-cheat names.
- **Handle Identity (B09-B-11)**: live full-path 3-point verification with path-aware gate and full-path comparison semantics.
- **Selection/Menu (B09-B-09)**: per-member path-aware selection gating; unprotected members remain actionable in mixed groups.

## [0.4.95] - 2026-04-12

- **Memory Targets (B08-B-01)**: per-member (pid, creation_time) OS actions with fail-closed invalid identity and protected-member guards.
- **Memory Table (B08-B-03)**: double-click selects row/group and opens verified location without toggle-off.
- **Terminate UX (B08-B-04)**: shared 3s confirm_kill TTL (arm/confirm/cancel), immutable verified targets, no kill on arming.
- **Open Location (B08-B-05)**: TOCTOU-safe live handle/path verification per candidate, fail-closed on missing/zero/mismatch.

## [0.4.94] - 2026-04-12

- **Util/Grouping**: canonical `contains_ci` in util and shared case-insensitive group key for memory grouping/search/selection consistency.
- **Memory Table**: grouped rows carry true member (pid, creation_time) targets with non-chimera leader identity; removed dead clone_text.
- **Memory Selection/Cache**: fail-closed creation_time checks, captured selection identity, and full cache-key-first rebuild semantics.

## [0.4.93] - 2026-11-12

- **CPU Table State**: explicit min-dt floor/max-dt handling in RAM delta calc and FIFO-safe eco rollback restores at 512-entry cap with sync test.
- **UI/Charts**: decoupled shared chart scale from memory ChartWindow (window_secs API) and updated CPU/Memory chart HUD callers and tests.

## [0.4.92] - 2026-11-12

- **App/Input**: hotkeys run before snapshot poll, fast process cadence for CPU/Processes/Memory, tab-scoped Escape with conditional dirty marking.
- **App/Trim-Ingest**: bounded 30s retry backoff on failed self-trim, paused snapshot retention with freeze-at-T and immediate apply on resume.
- **UI/Pause Labels**: clarified table Freeze List vs global Pause Telemetry labels and hover explanations.

## [0.4.91] - 2026-11-12

- **Persist/Tests**: removed rustfmt skip attributes in persist.rs, expanded distinct persist tests (version/coercion/bounds/tmp collision).
- **Core/Selftest**: fixed LatestSlot overflow/trim invariants (cpu.process_count sync) and hardened selftest (25ms repaint, update ticks, OS-gated checks, protected PID/name guards).

## [0.4.90] - 2026-11-12

- **Persist/Safety**: safe panic hook (no re-entrant flush), fail-closed atomic config writes without symlink fallback.
- **Persist/Schema**: version=1 state format, parse coercion diagnostics, and hardened CPU column-width bounds.

## [0.4.89] - 2026-11-12

- **Util/CPU**: wired `remove_capped_fifo` for production removals and removed dead-code allowance.
- **CPU State**: dropped unread Instant tuple payloads from EcoQoS/priority override maps and updated readers/tests.

## [0.4.88] - 2026-11-12

- **Util**: merged core/util into src/util.rs, generalized clone-generic capped FIFO insert/remove, and refactored intern_name.
- **History**: storage/network per-device histories now use FIFO eviction with order rings to keep oldest-entry eviction deterministic.

## [0.4.87] - 2026-11-12

- **Chart Scale**: moved shared X-axis tick/label helpers to ui::chart_scale and updated chart HUDs to import them directly.
- **Chart Axes**: memory/cpu chart_axis modules now keep only window helpers with zero cross-module chart_* imports and consolidated chart tests.

## [0.4.86] - 2026-11-12

- **Charts**: removed storage/network CPU axis imports and CPU chart-axis pass-through wrappers in favor of shared ui::chart_scale helpers.
- **CPU Axis**: unified CPU chart to the shared 1-arg anchored helper and kept only window state helpers in cpu/chart_axis.

## [0.4.85] - 2026-11-12

- **Chart Scale**: unified `lock_time_chart_bounds` to seconds with `window_secs_to_span_min`, moved shared axis/series helpers into `ui::chart_scale`, and added `chart_scale_tests`.
- **Chart Axes**: Memory uses `window_seconds` and shared helpers without CPU axis import; CPU axis now delegates grid/series helpers to shared module.

## [0.4.84] - 2026-11-12

- **Charts**: CPU and Memory charts now lock time bounds via the shared helper each frame so 1m/5m/15m window switches reset to the selected span.
- **Memory Chart**: reused cached X-axis grid marks and consume anchored minute-series Vec to avoid per-render grid rebuild and extra multi-point copy.

## [0.4.83] - 2026-03-31

- Added shared O(1) util::insert_capped_fifo helper and wired it across util.rs, exe_cache.rs, qos_action.rs, and table_state.rs to eliminate linear min_by_key and arbitrary keys().next() evictions.
- Synchronized cpu/mod.rs 1920-sample capacity documentation and relaxed initial snapshot ID assertions in core/worker_tests.rs.

## [0.4.82] - 2026-03-31

- Extracted shared ui::chart_scale module (clean_4_axis_max, format_y_tick, lock_time_chart_bounds) for unified time-series chart scaling.
- Enforced explicit PlotBounds locking on every frame in Storage and Network charts so switching 1m / 5m / 15m windows never retains stale cached plot bounds.

## [0.4.81] - 2026-03-31

- Added sub-tick elapsed time guards (>= 0.35s) in Storage and Network collectors to prevent artificial rate spikes during forced scans across 1m/5m/15m chart windows.
- Hardened background config writer mutex/retry semantics in core/persist.rs and wired minimized-only working-set trim in app_trim.rs.
- Wired strict sanitize_probe_target validation in network/latency_probe.rs, restored traffic magnitude scaling tests, and deduplicated record_eco_override.

## [0.4.80] - 2026-03-31

- Aligned Network latency chart minimum floor to Clean-4 (4.0 ms) and synchronized unit tests.
- Compacted memory/top_cards.rs for 280-line headroom and hardened network/ping_modal.rs target validation.
- Completed scheduled 10-build clean rebuild verification.

## [0.4.79] - 2026-03-31

- Offloaded state.cfg persistence writes to a non-blocking background writer and kept PULSE working set resident in RAM so UI interaction never stalls when Disk C: write queues saturate.
- Fixed Storage and Network chart Y-axis scaling to use window-scoped max(read, write) / max(rx, tx) with fine-grained Clean-4 steps (300 MB/s scales to 360 MB/s instead of 600 MB/s).
- Unified 1m / 5m / 15m real-time window retention across CPU, Memory, Storage, and Network histories under 2 Hz worker cadence.

## [0.4.78] - 2026-03-31

- **CPU Affinity**: added 64-core shift-safe `full_core_mask` / `core_bit` helpers and zero-mask Apply guard in the CPU Affinity modal.
- **CPU Safety**: added `is_protected_pid` guard preventing termination of PID 0, PID 4, or the active PULSE process in context menus and batch kill modals.
- **CPU Table**: blocked background CPU table keyboard navigation while Kill or Affinity modals are open and hardened group/row float sanitization.

## [0.4.77] - 2026-04-17

- **CPU Table**: single-entry bounded eviction for `eco_overrides` at the 512-entry cap in `table_state_deltas.rs` and `table_menu_actions.rs` (preventing mass reset of active EcoQoS overrides).
- **Version bump to 0.4.77**.

## [0.4.76] - 2026-04-17

- **Charts**: clean-4 Y-axis scaling on Network and Storage charts (fixing `1 Mbps, 1, 0, 0` and fractional ticks), with dark HUD axis pills.
- **Storage UI**: `MB/s` unit on Storage `TOP I/O`.
- **Version bump to 0.4.76**.

## [0.4.75] - 2026-04-17

- **Ingest**: unified 4-module snapshot ingestion in `app_ingest.rs` and minimized snapshot draining without UI rendering.
- **Charts**: `push_gap_anchored` time-gap clamping across CPU, Storage, and Network chart histories.
- **Version bump to 0.4.75**.

## [0.4.74] - 2026-04-17

- **Trim/UI**: `core::win32::self_trim_working_set` result-aware 10s retry backoff and `OnceLock` app icon caching.
- **CPU/Menu**: tri-state `EcoQoS` menu status (active/off/unprobed).
- **Version bump to 0.4.74**.

## [0.4.73] - 2026-04-17

- **Trim/UI**: unified self-trim policy with 10s minimize cooldown and immediate repaint on snapshot ingest.
- **CPU/Panic/CLI**: `CpuSnapshot.process_scan_id` decoupling, re-entrancy-guarded PID-scoped `create_new` panic hook, and unknown CLI flag warning.
- **Version bump to 0.4.73**.

## [0.4.72] - 2026-04-17

- **Hotkeys/Resume**: pre-ingest hotkey handling, instant process scan on F10 and UI telemetry resume.
- **UX/Scope**: tab-scoped Escape, fast process cadence predicate excluding Memory overview, and CPU table freeze tooltip.
- **Ingest**: snapshot_id deduplication for ingest.
- **Version bump to 0.4.72**.

## [0.4.71] - 2026-04-17

- **Worker Loop**: edge-triggered pause unpark swap, early-wakeup guard, and timestamp monotonicity only on scheduled due ticks.
- **Process Tables**: scanned-gated `process_scan_id`/`last_scan_tick` and full CPU/Memory process cache restoration when not scanned.
- **Version bump to 0.4.71**.

## [0.4.70] - 2026-04-17

- **Worker Safety/Cadence**: `SpawnedWorker` optional handle, pause scan-request handling with instant resume unpark, monotonic snapshot timestamps, and elapsed-ticks scan cadence with active minimized tick interval.
- **Worker Invariants**: unified `raw_processes`/`process_count` assignment and due-gated storage/network collection reuse.
- **Version bump to 0.4.70**.

## [0.4.69] - 2026-04-17

- **CPU History**: O(1) revision-tagged series caches, removed dead `cached_revision`, and bounded ring-buffer peak decay on eviction.
- **CPU/Worker**: synced `cpu/mod.rs` 960-sample doc and added UI wakeup on `publish_payload` `Full`.
- **Version bump to 0.4.69**.

## [0.4.68] - 2026-03-31

- **CPU UI**: removed duplicate Overview sub-view button and clarified `LOGICAL CORES / PROCS` label.
- **Charts**: added dark backdrop pills behind axis labels and unified scanner time format in CPU/Memory HUDs.
- **Memory**: fixed composition bar segment math so In Use + Cached + Free never exceeds total RAM.
- **Version bump to 0.4.68**.

## [0.4.67] - 2026-03-31

- **Charts**: added vertical scanner, curve dots, and tactical tooltip to CPU chart.
- **Charts**: unified Memory, Storage, and Network charts to single vertical scanner, arrow cursor, and no horizontal crosshair.
- **Version bump to 0.4.67**.

## [0.4.66] - 2026-03-31

- **CPU Sub-view**: two-way toggle with `toggle_sub_view` and back-to-overview control from Processes.
- **Window Width**: unified 860.0 literals on canonical `MIN_WINDOW_WIDTH` and shared top-cards offset.
- **Version bump to 0.4.66**.

## [0.4.65] - 2026-03-31

- **CPU Hotkeys/UI**: Escape now surrenders CPU search focus unconditionally on the CPU tab.
- **CPU Hardening/Tests**: extracted grid/bottleneck helpers and added regression tests for grid sizing, labels, badges, and quick filters.
- **Version bump to 0.4.65**.

## [0.4.64] - 2026-03-31

- **CPU Chart**: cached Y-grid marks, preallocated time conversion/anchoring, and tactical scanner hover/cursor cleanup.
- **CPU UI/State**: single Escape path for CPU search, CPU sub-view toggle, and shared min window width constant.
- **Version bump to 0.4.64**.

## [0.4.63] - 2026-03-31

- **CPU Chart**: fixed legend rect lag/double frame/comment, separated legend state/button IDs, deduped/cached X grid marks, and added chart axis tests.
- **Tests**: asserted exact priority class restoration in live EcoQoS roundtrip.
- **Version bump to 0.4.63**.

## [0.4.62] - 2026-03-31

- **CPU UI**: fixed bottleneck sentinel/idle states, tactical ticks at 0%, narrow layout thresholds, and core grid overflow/hover allocs.
- **CPU State/Hotkeys**: added `show_core_grid` accessors, wired `CpuSubView` dispatch, and made process hotkeys focus-aware.
- **Version bump to 0.4.62**.

## [0.4.61] - 2026-03-31

- **Collector EcoQoS**: bounded probe attempts per scan (max 24) to cap Win32 probes when results are unavailable.
- **CPU Freq**: thread-local frequency buffer in `win32_cpu` to avoid holding a Mutex across the Win32 call.
- **Version bump to 0.4.61**.

## [0.4.60] - 2026-03-31

- **Build/Deps**: cleaned local build artifacts; trimmed unused default features for `egui_extras` and `windows-sys` in `Cargo.toml`.
- **Tests**: added live Windows kernel EcoQoS enable/restore roundtrip test.
- **Version bump to 0.4.60**.

## [0.4.59] - 2026-03-31

- **qos_action**: probe returns `Some(false)` for PID 0/4 without budget; tests moved to `collector_tests.rs` to decompress module.
- **CPU Table**: `ProcessQuickFilter` moved to `quick_filter.rs` with explicit numeric mapping; simplified delta scale; capped `eco_overrides` on rollback insert.
- **Version bump to 0.4.59**.

## [0.4.58] - 2026-03-31

- **EcoQoS Safety**: oldest-first eviction for pending/orig maps, no silent disable-miss priority, atomic priority/throttling order with rollback, stricter Eco detection and probe budget.
- **Collector/Tests**: deterministic round-robin Eco probe test, `disk_rates_from_prev` helper, removed test-only disk helpers, no `seen_pids` clone per scan.
- **CPU Freq**: MAX_CORES 256 with reusable frequency buffer in `win32_cpu`.
- **Version bump to 0.4.58**.

## [0.4.57] - 2026-03-31

- **Eco Rollback**: optimistic overrides restored on failure, `apply_eco_rollbacks` via action channel.
- **Delta and Hover**: 10s scale clamped to [1/30, 10] with 1.0s floor, hover uses `resolve_exe_cached`.
- **Version bump to 0.4.57**.

## [0.4.56] - 2026-03-31

- **Group Identity**: `GroupTarget` with start/creation/exe, imposter path guard, group trim/eco/kill/open with reuse checks.
- **Menu Split**: actions moved to `table_menu_actions.rs` to keep files <= 265 lines, tests compacted.
- **Version bump to 0.4.56**.

## [0.4.55] - 2026-03-31

- **Sort and Search**: navigation uses `ensure_sort`, Unicode `contains_ci` with ASCII fast path, header still toggles.
- **Hover Cache**: TTL fallback, no sticky insert when saturated, Drop-guarded in-flight, baseline eviction and 0.05s dt floor.
- **Version bump to 0.4.55.**

## [0.4.54] - 2026-03-31

- **Grouped Hog Fix**: single `from_raw` path, clamped group CPU, per-member hog flag, zero-alloc `pid_contains`.
- **Creation Cache Bound**: max 64 Win32 probes per scan, no permanent `None`, `collect_process_cpu` call simplified.
- **Version bump to 0.4.54**.

## [0.4.53] - 2026-03-31

- **Round-Robin Eco**: new `collector_eco` cache (budget 12, TTL 300s, cursor, prune), `last_scan` field, `disk_rate` helper, exe paths live.
- **Model Harden**: NaN-safe `new`, `from_raw` without double format, removed duplicate builder.
- **Version bump to 0.4.53**.

## [0.4.52] - 2026-03-31

- **EcoQoS Harden**: single-key eviction, `probe->Option<bool>`, no tautological path, ORIG priority remove, prio==0 guard.
- **Open Location Gates**: system/gate/critical/identity checks, `decode_utf16_cstr` NUL strip, dead telemetry removed.
- **Version bump to 0.4.52**.

## [0.4.51] - 2026-03-31

- **Non-Blocking Hover**: exe cache never queries on UI thread (bg thread, 4 in-flight, fallback insert).
- **Persisted Widths**: `PERSISTED_WIDTHS` slot + `cpu_col_widths` in state.cfg, saved on drag/autofit.
- **Version bump to 0.4.51**.

## [0.4.50] - 2026-03-31

- **Purge Scope**: heavy raw rows >=10MiB sorted/truncated 64, enable only when unpaused/idle/non-empty, via `spawn_menu_action`.
- **Menu Guard**: context Terminate arms 3s confirm via `arm_context_menu_kill`, group Trim via `resolve_group_targets`, 8s msg expiry.
- **Version bump to 0.4.50**.

## [0.4.49] - 2026-03-31

- **Column Engine**: drag 1 left gives freed to immediate neighbor, `[f32;7]` temp storage, zero-alloc `Cow` truncate.
- **Virtualized Rows**: `show_rows` virtualization, dynamic `max_ram` heat bars, striping/hover, `selected_start_time` on click.
- **Quick Filter**: active-pill no-op guard, removed dead `passes`, version bump to 0.4.49.

## [0.4.48] - 2026-03-31

- **CPU Table Guards**: normalized search key, generation-gated cache, `scan_changed` delta with 15s cap, PID reuse clear with `selected_start_time`, `baseline_scan_gen`.
- **Eco Overrides**: `eco_overrides` read for display and quick filter, 512 cap, case-insensitive name sort, disconnected action channel recovery.
- **Version bump to 0.4.48**.

## [0.4.47] - 2026-03-31

- **Linux CI Clean**: `cfg`-gated Windows imports in `qos_action.rs` and `physical_disk.rs`; `HANDLE` unified to `isize` in `safe_handle.rs`; Win32 calls wrapped with non-Windows stubs in `actions.rs`.
- **Version bump to 0.4.47**.

## [0.4.46] - 2026-03-31

- **Single-Source Layout**: `table_body.rs` computes `col_w/col_x` once per frame; headers, cells, and dividers at `col_x[i+1]` share exact X positions; `TableBuilder` removed; cells inset 6px, RAM bar capped in `widths[4]`.
- **Proportional Fit**: `fit_column_widths` scales slack above min widths to keep `sum == avail`; `MIN_COL_W` tightened; divider 1 left distributes to right columns (no giant CLONES).
- **Version bump to 0.4.46**.

## [0.4.45] - 2026-03-31

- **Toolbar 2-Tier**: `table.rs` uses 1 row >= 1180px with 300px reserved right region; below it uses badge/filter/pills row + group/density + Purge/Pause/counter row, no Pause/Purge overlap.
- **Draggable Columns**: new `table_cols.rs` 7-column engine with min widths, sum == avail, ResizeHorizontal dividers, drag cascade, double-click autofit; CLONES compact, PROCESS NAME takes remainder.
- **Dynamic Truncation**: name chars = `((w-16)/7.2)` min 12, RAM bar fits inside `widths[4]`, separators align header/body.
- **Version bump to 0.4.45**.

## [0.4.44] - 2026-03-31

- **KPI Staircase**: single `34px` strip paints headers at `top_y` and values at `val_y` via `painter().text`, deterministic `x0..x3` offsets, `proportional(10.0)` / `monospace(13.0)`.
- **Synthetic ID**: `scope_label_for` decodes `>= 0x8000_0000` to `Disk [L:]` (letter from low byte), never prints `2147483724`; test asserts no `214748` substring.
- **Header Title**: full `DISK THROUGHPUT` kept when `header_rect.width() >= 380.0`, short `THROUGHPUT` only below `380px`.
- **Bar-Matched Pct**: partition capacity in `TEXT_SECONDARY`, percentage in `bar_color` (Cyan/Amber/Red) matching the bar below.
- **Version bump to 0.4.44**.

## [0.4.43] - 2026-03-31

- **Header Overlap**: chart header split into `header_rect` left/right zones, right controls first (`15m 5m 1m` + `[ Disk 0 x ]` chip), left title clipped to `(width - controls - 8).max(120)`, short title below 460px.
- **Y Decimals**: ceiling `< 10.0` prints `{:.1}` ticks (`1.0 MB/s, 0.8, 0.5, 0.3`) instead of `1, 1, 0, 0`.
- **KPI Alignment**: short `BLACKBOX/READ MB/s/WRITE MB/s/TOP I/O` headers, `10/13` fonts on one baseline, widths `(w*0.18).clamp(68,95)`, short `Disk 0` scope max 14 chars.
- **Ultra-Compact Disks**: `Margin(8,4)`, `16px` header, `15px` partitions, `3px` bars, `H: NTFS` + `used/total (Free) %`, 2-column `chunks(2)` when `>= 440px`.
- **Version bump to 0.4.43**.

## [0.4.42] - 2026-03-31

- **Master Height**: `horizontal_top` with 280px full-height master, pinned ALL selector outside scroll, `.max_height(full)` scroll, `set_min_width` full-width cards, right pane `(full_w - 290px)`.
- **Activity Columns**: `draw_table_row` with `set_min/max_width` fixed columns (`88/88/92px` + remainder), header separator `BORDER_SUBTLE`, card fills remaining height.
- **KPI Single Line**: `TOP I/O` gets remainder width after 3x `110px` columns, value uses `Label::truncate(true)` so it never wraps.
- **Version bump to 0.4.42**.

## [0.4.41] - 2026-03-31

- **Master-Detail Cockpit**: `render_storage_tab` splits at `>= 680px` into 275px master (ALL selector + vertical physical cards) and detail (KPI/chart/activity); narrow windows fall back to vertical stack.
- **Master Clickability**: disk headers and each partition use `Sense::click()`, two-item headers never collide, partition right text colored by `health_label`.
- **Dedup Inspector**: removed `SELECTED PARTITION` duplicate box; activity is always 100% width with `All Drives` / `On X:` toggle kept.
- **Tooltip Fix**: storage series renamed to `Read` / `Write`, custom clamped 240px hover box shows `Write: 9.5 MB/s (3.2m ago)` inside `plot_rect`, default rulers disabled.
- **Version bump to 0.4.41**.

## [0.4.40] - 2026-03-31

- **Extents Fallback**: `IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS` maps volumes when `STORAGE_DEVICE_NUMBER` fails; per-mount `DISK_PERFORMANCE` keyed `0x8000_0000 | letter` covers unmapped `L:\`.
- **Physical Disk Cards**: 2-column grid with compact 68px cards, header `DISK N (partitions/GiB)` + `R/W` + worst badge, partitions horizontal via `ui.columns`.
- **Activity Width**: full-width `TOP PROCESS DISK ACTIVITY` when `selected is None`, else 58/42 split with `Clear Selection / Show All` inspector.
- **Version bump to 0.4.40**.

## [0.4.39] - 2026-03-31

- **Compact Volume Rows**: replaced tall 2-column disk boxes with sleek single-row strips, `Margin::symmetric(10.0, 6.0)`, spacing 4.0, slim 5px bars, one-line `R/W` + `Used/Total` + badge.
- **Badge Wording**: critical `LOW FREE (% USED)`, `>=80%` `HIGH USE`, else `OK (% USED)`; `None` title `VOLUME L:` without verbatim `L:\` duplicate.
- **Process Table**: idle groups filtered, top-8 retained, `scan_key` hardened, KPI truncate 32, process column 48% with truncate 38, dedup truncate.
- **Version bump to 0.4.39**.

## [0.4.38] - 2026-03-31

- **Handle Cache**: evicted handles closed before clear, race-safe insert closes displaced handle, non-Windows stubs for Win32 IOCTL mapping.
- **Unmapped Volume**: per-letter process I/O stamps `physical_disk == None` volumes like `L:\` live, no Disk 0 inflation, `prev_per_disk` pruned, unmapped totals included.
- **History Scope**: timestamp finite guards, single-key eviction, synthetic `0x8000_0000` key scopes unmapped chart series, per-letter aggregate test added.
- **Version bump to 0.4.38**.

## [0.4.37] - 2026-03-31

- **Interactive Legend**: Storage Read/Write toggles with at-least-one guard, ceiling rescales to enabled series only.
- **Live Header**: throughput readout `R: X MB/s | W: Y MB/s`, time labels backed so fill never obscures text.
- **NaN Guards**: history and chart sanitize non-finite throughput to zero, toggle peak test added.
- **Version bump to 0.4.37**.

## [0.4.36] - 2026-03-31

- **Chrome Harden**: self-RAM sanitized, CPU pcts clamped, health pill hidden below 720px, scanline guarded/clamped.
- **Status & Walls**: diag sanitized, width measured before horizontal, Three Walls NaN/Inf rejected, i18n pcts clamped.
- **Unified Count**: sidebar and status bar both use cpu.process_count.max(processes.len()).
- **Version bump to 0.4.36**.

## [0.4.35] - 2026-03-31

- **NaN Geometry Guard**: `primitives.rs` early-returns on non-finite/tiny rects, sanitizes ratios, verifies inner size before clamp, `cyber_accent` sanitizes input.
- **Sidebar Unload**: badge painting moved to `sidebar_badges.rs::draw_tab_badge`, width clamped, keyboard input hoisted, badges hidden below 140px.
- **Badge Sanitization**: cached formatters and hysteresis clamp non-finite inputs to zero, NaN/Inf never latches state.
- **Version bump to 0.4.35**.

## [0.4.34] - 2026-03-31

- **Storage Attribution**: CPU scan uses `with_exe(UpdateKind::OnlyIfNotSet)` for one-time exe queries, disk guards test-only, brand fallback deduped.
- **Table Split**: bottom action bar moved to `table_menu.rs`, both table files under 235 lines.
- **Non-Windows Stubs**: `SafeHandle` and EcoQoS Win32 calls gated with fail-closed stubs for clean Linux linking.
- **License**: Proprietary notice permits personal non-commercial binary use, strict source/binary restrictions otherwise, `publish = false`.
- **Version bump to 0.4.34**.

## [0.4.33] - 2026-03-31

- **GUI Self-Test Exit**: `SelfTestApp` stores `passed: Arc<AtomicBool>` on valid snapshot, headless checks storage/network/jitter finiteness, GUI failure exits 1.
- **Worker Cleanup**: `WorkerExitGuard` resets scan request, removed redundant interval branches and pre-tick wait, `worker_loop` 240 lines.
- **Persist & Ingest**: `serialize` clamps tab/chart/filter fields, test constant private, `poll_snapshots` uses `worker.drain_overflow_snapshots` in both branches.
- **Version bump to 0.4.33**.

## [0.4.32] - 2026-03-31

- Switched repository and binary license to strict Proprietary (`All Rights Reserved`, explicit written permission required) with `publish = false` in `Cargo.toml`.
- Gated `F5` refresh hotkey behind `!wants_keyboard_input()` in `src/app_tabs.rs` and compacted `src/core/persist.rs`.
- **Version bump to 0.4.32**.

## [0.4.31] - 2026-03-31

- **Deduplicate Poll**: `update` polls once before minimized check, duplicate `collect_snapshots` removed, `poll_snapshots` returns early on empty batch and sorts only when len > 1.
- **F10 Hotkey**: `F10` toggles `telemetry_paused` with pause sync when not typing.
- **Panic Flush**: `STAGED_STATE` cache with stage/clear/flush, debounce stages state, panic hook flushes and gates backtrace on `PULSE_DEBUG_BACKTRACE`.
- **Version bump to 0.4.31**.

## [0.4.30] - 2026-03-31

- **Zero-Copy Queue**: `LatestSlot::store` strips `memory.processes` and `cpu.raw_processes` from the previous snapshot via `Arc::make_mut` when shared count is 1, keeping scalars for 960 ticks.
- **Worker Exit Guard**: RAII `WorkerExitGuard` runs `clear_thread_slot` plus `WORKER_ALIVE` store on drop, `worker_loop` stays 260 lines, single process refresh verified.
- **SelfTest & Persist**: headless selftest asserts CPU telemetry present, `save_state` returns early on symlink tmp file.
- **Version bump to 0.4.30**.

## [0.4.29] - 2026-03-31

- **Safe Font Fallback**: `setup_fonts` starts from `FontDefinitions::default`, inserts Segoe UI and Consolas only when read cleanly and <= 16 MB, removed broken `default` pushes.
- **Hotkeys & Focus**: F5 triggers scan, `Ctrl+F` gated by `!wants_input`, Esc surrenders focus when search is empty, hotkey doc updated.
- **Startup & Repaint**: trim delayed to frame 60 with snapshot ready, redundant repaint removed, focus-aware 2000/5000 ms heartbeat, `collect_persisted` sanitizes non-finite win size.
- **CLI & NaN Guards**: console attach only for `--version`/`-V`/`--help`/`-h`/`--self-test`, panic log symlink check and 65536 cap, `sanitize_f32`/`sanitize_f64` helpers, `load_color` returns secondary on NaN.
- **Version bump to 0.4.29**.

## [0.4.28] - 2026-03-31

- **FIFO Ring Buffer**: `LatestSlot` holds `VecDeque` capped at 960 samples, `store` pushes back, `take` pops newest, `drain_all` returns chronological order and resets overflows.
- **Chronological Ingest**: `poll_snapshots` batches `snapshot_rx` plus `drain_overflow_snapshots`, sorts by `sample_elapsed_secs`, ingests every sample; called before the minimized early exit.
- **1 Hz Minimized Telemetry**: `WORKER_INTERVAL_MINIMIZED` set to 1000 ms, process scans stay paused while minimized, CPU refresh runs every tick, no repaint while minimized.
- **Version bump to 0.4.28**.

## [0.4.27] - 2026-03-31

- **CPU Async Menu**: Trim/EcoQoS/Open/Terminate spawn via `spawn_menu_action`, `poll_menu_action` sets message with timestamp, applies `eco_overrides` and `mark_pending_eco`, requests scan.
- **Unified Safety & EcoQoS**: `is_system_process` delegates to `verify_pid_safety_gate`, `SetProcessInformation` result checked via `info_ok`, End Task adds access-denied suffix when zero terminated.
- **Collector Budget**: `PENDING_ECO`/`ECO_WATCH`/`mark_pending_eco`/`set_eco_watch`/`probe_eco_qos_budgeted` moved to `qos_action.rs`, collector 239 and qos 238 lines.
- **Version bump to 0.4.27**.

## [0.4.26] - 2026-03-31

- **UI-Thread Syscalls Removed**: `ProcessTarget::from_raw` and `resolve_selection` do zero Win32 calls; `first_exe_path`/`first_pid` resolve lazily on the background thread via `query_process_exe_path`.
- **Context Menu Non-Blocking**: Open/Trim/Terminate route through `action_bar.spawn`, double-click spawns resolution, no per-frame `query_process_exe_path`.
- **Actions & Win32 Cleanup**: `open_process_file_location` merges test guards and returns `Failed to launch Explorer` errors; `query_process_exe_path` uses `SafeHandle` + `query_process_image_path`.
- **Version bump to 0.4.26**.

## [0.4.25] - 2026-03-31

- **Docs Modernization**: README and ARCHITECTURE rewritten for `[01]-[05]` (CPU, Memory, Storage, Network, System & GPU), strict ASCII-only, CPU/EcoQoS, Storage Freeze Hunter, and Ping/Jitter Radar marked Implemented [OK].
- **Deep Audit P3 Cleanups**: `worker.rx` uses `expect`, direct `worker_io` imports, `with_worker_and_state` avoids double `load_state`, true debounce via `dirty_state_snapshot`, `pulse_ram_mb` error clarifies `K32GetProcessMemoryInfo`.
- **ASCII Guard**: `docs_guard` verifies README, ARCHITECTURE, and CHANGELOG are strict ASCII (`is_ascii`).
- **Version bump to 0.4.25**.

## [0.4.24] - 2026-03-31

- **Viewport Guard**: `last_viewport_size` only updates when rect exists -- no more `ZERO` shrink to 860x560; `set_minimized` encapsulation on worker.
- **Release Console**: `AttachConsole(u32::MAX)` on Windows for CLI flags, `args_os` lossy parsing, panic backtrace, `--self-test` help clarified.
- **Worker Tightening**: 950 ms floor via interval minus 50, `minimized_now` re-read before publish, explicit `collector_primed` latch, Builder spawn error resets `WORKER_ALIVE`, loop trimmed to 255 lines.
- **SelfTest Hardening**: shared `fail_selftest` helper, `started_at` 10 s timeout, theme re-applied only once, `serialize` NaN/Inf test.
- **Version bump to 0.4.24**.

## [0.4.23] - 2026-03-31

- **Ping Ladder**: `nice_ceiling` upgraded to 9-step ladder `[1.0,1.5,2.0,2.5,3.0,4.0,5.0,7.5,10.0]` with 5% tolerance; latency floor 10.0 to 5.0 -- 12 ms snaps to 15.0, 23 ms to 25.0, 95..105 Mbps stays at 100.0.
- **Name Interning**: `util::intern_name` shares one `Arc<str>` per process name across CPU and Memory collectors, capped at 512 entries.
- **Disk Handle Cache**: physical disk handles cached in `OnceLock` map (max 32), evicted and closed on `DeviceIoControl` failure -- no more per-tick `CreateFileW`/`CloseHandle`.
- **Test Polish**: uptime tests merged to table-driven, `test_colors_constants` removed, PID 0/4 handle tests merged, `is_app_elevated` determinism asserted; CI gets concurrency cancel and msrv reduced to `cargo check`.
- **Version bump to 0.4.23**.

## [0.4.22] - 2026-03-31

- **Chart Ceiling Fit**: removed `peak * 1.15` pre-scale and added 5% boundary tolerance in `nice_ceiling` -- 90..105 Mbps locks to 100.0, 900..1050 Mbps locks to 1000.0, no more ceiling jump to 200/2000.
- **Startup Unpark Race**: `request_process_scan()` now returns `bool` and clears `WORKER_THREAD` on exit; `TelemetryWorker` falls back to `thread_handle` unpark when the worker thread has not registered yet.
- **Core Cleanup**: `serialize()` guards non-finite window size, rename failure removes tmp, unused `headless` field dropped from `SelfTestApp`, duplicate `visit_dirs` merged into one helper.
- **Version bump to 0.4.22**.

## [0.4.21] - 2026-03-31

- **Ctrl+F Deadlock Fix**: `handle_global_hotkeys` snapshots keys outside `ctx.input` closure -- no `ctx.*`/`ui.*` calls while the input lock is held, eliminating the freeze on `Ctrl+F` and arrow navigation.
- **UI Shell 860px Fix**: top bar fixed at 36px height, compact `[ CPU: x% | RAM: x% ]` telemetry below 960px, status bar hides `Windows Kernel Monitor` and `OS Jitter` on narrow widths, zero-copy `Arc<str>` labels.
- **Sidebar Stabilization**: Storage/Network accents use 0.15/0.05 hysteresis instead of a single 0.1 threshold -- no more color flicker near idle; unused `_ping_ms`/`_volumes` args dropped.
- **Worker Startup Latch**: `WORKER_ALIVE` is set before `spawn()` so early `request_process_scan` calls are never dropped; dead `draw_mini_sparkline` and Three Walls helpers removed.
- **Line Ceiling**: `cpu/history.rs` 280 to 250, `cpu/qos_action.rs` 280 to 207.
- **Version bump to 0.4.21**.

## [0.4.20] - 2026-03-31

- **Config Hardening**: `state.cfg` capped at 64 KB, `win_w`/`win_h` reject `NaN`/`inf` via finite check, no unbounded read on UI thread.
- **Hotkey Stability**: no early blank frame on hotkey, `wants_keyboard_input` gates tab shortcuts while typing, `Ctrl+F` and search `Esc` still work.
- **Worker Cadence**: single `unpark`, startup scan only at `tick == 0` when not minimized, minimum 50 ms yield, `worker_loop.rs` trimmed to 258 lines.
- **Core Cleanup**: `LatestSlot::store` poison-tolerant, test-only helpers gated with `cfg(test)`, dead `SCAN_TICKS_STORAGE` removed.
- **Version bump to 0.4.20**.

## [0.4.18] - 2026-03-31

- **Clean Chart Startup**: CPU and Memory no longer insert a fake full-width flat line when history is younger than the window; left-edge continuity only when `start_idx > 0` with prior sample.
- **Storage and Network Stabilization**: monotonic `push` guards, LTTB 300 to 920, removed single-sample stretch hack, stable `storage_io_plot` and `network_io_plot` IDs with forced `set_plot_bounds`.
- **Version bump to 0.4.18**.

## [0.4.19] - 2026-03-31

- **Pause-Safe History Sync**: Storage and Network ingest use worker `sample_elapsed_secs` with a `> last` gate only, so 995 ms ticks are never dropped; Storage pushes hardware rates even with no fresh process scan.
- **Disk I/O Dedup**: `per_disk_rates` queries each physical disk once via visited set, `aggregate_io` tie-breaks by name then pid, inspector reserves 118 px so top-5 never jumps.
- **1 Hz Probe**: fast ping interval 2000 to 1000 ms, jitter resets on timeout, delta tracker resets baseline after `dt > 15.0` s.
- **Version bump to 0.4.19**.

## [0.4.17] - 2026-03-31

- **Strict 1 Hz Worker Cadence**: `set_worker_paused` unparks only on `true` to `false` transition; loop enforces 950 ms minimum between ticks so 960 samples span 16 minutes.
- **Memory Full-Window Chart**: capacity 960, LTTB 920, monotonic `push` guard, always anchors `[-span, 0]`, stable `memory_load_plot` ID and forced `set_plot_bounds`.
- **Memory Table Stability**: deterministic name/pid tie-break in all sorts and clones, `TrimGuard` plus `spawn` bool so `TRIM_RUNNING` never sticks, fixed 280x18 status slot, strict `creation_matches` PID-reuse check.
- **Version bump to 0.4.17**.

## [0.4.16] - 2026-03-31

- **Full-Window CPU Chart**: history holds 960 samples, `build_windowed_series` always anchors to `[-span, 0]` even with 10s history, no stub clipping.
- **Forced Plot Bounds**: `set_plot_bounds([-span, 0], [0, 100])` every frame; zoom/drag/scroll stay disabled.
- **Single Clock**: `CpuHistory::push` drops duplicate timestamps; worker freezes `timestamp_s` on `< 450 ms` reuse so ingest never pushes stale samples.
- **Version bump to 0.4.16**.

## [0.4.15] - 2026-03-31

- **Pause-Safe Clock & CPU Guard**: `paused_accum` excludes pause time from `timestamp_s`; CPU refresh gated to `>= 450 ms` to drop short unpark spikes.
- **Chart Stability**: CPU LTTB trigger `900` to `920` (avoids 901 -> 900 shimmer); stable `cpu_load_plot` ID.
- **Table Determinism**: CPU quantized to 0.1% tenths, ties by `to_ascii_lowercase` name then pid in all modes + clones; no `rows[0]` auto-select, `preserve_selection` clears to `None`.
- **Table Layout**: constant `cpu_proc_table` ID, stable `4096.0 * 1024.0 * 1024.0` RAM reference, reserved `280x18` status slot.
- **Version bump to 0.4.15**.

## [0.4.14] - 2026-03-31

- **Worker Pause & Adaptive Probe**: `WorkerConfig.paused` skips all `collect_*` and waits 1000 ms; probe sleeps 250 ms steps (8x fast, 40x slow) via `FAST_PROBE_MODE`.
- **Peak WS & Win32 Input**: lazy query budget 8 to 64 per tick, `None` stays uncached for retry; `counters.cb` initialized before `K32GetProcessMemoryInfo`.
- **Heap Path Buffers**: `[0u16; 32767]` and `[0u16; 1024]` replaced with `vec![0u16; 4096]` on worker threads.
- **Purge RAII & Top-64**: `PurgeGuard` drops `PURGE_RUNNING` with `SeqCst`; only top 64 with `ram_bytes >= 10 MiB` sent to thread, `Purging RAM...` shown.
- **Bounded Maps & Disk Lookup**: `per_adapter`/`per_disk` capped at 32 keys; `group_physical_disks` finds groups via `iter_mut().find`.
- **Atomic Save**: serialized to `state.cfg.tmp` then `rename`, fallback to `write`.
- **Version bump to 0.4.14**.

## [0.4.11] - 2026-03-31

- **Y-Axis Units**: all 4 ticks share `Gbps`/`GB/s` vs `Mbps`/`MB/s` via `is_giga`.
- **Chart Cleanup**: `CEILINGS` removed, Storage uses `lttb_segments`, live `nice_ceiling` tested.
- **Version bump to 0.4.11**.

## [0.4.10] - 2026-03-31

- **Disk Sum**: sums every volume per disk (`dt > 0.0`, `cur >= prev`); CPU uses totals plus `drive_letter` from `exe()`.
- **Chart Gutter**: 1-2-5 ceiling (`nice_ceiling`, no cap) with `GB/s`/`Gbps`, raw <=300, 52px gutter.
- **Show All**: keeps `None`, 4-column KPIs, no brackets, cards stacked, full width.
- **Version bump to 0.4.10**.

## [0.4.12] - 2026-03-31

- **Speedtest & Disk I/O Fixes**: network collector uses `total_received`/`total_transmitted` for true plateau; storage sums every `\\.\X:` per physical disk with `dt>0.0` guard; CPU cumulative I/O totals with `drive_letter` from `exe()`.
- **Universal 1-2-5 Auto-Scaler**: `nice_ceiling` (raw peak x1.15, 1/2/2.5/5 decades, no cap) with `GB/s`/`Gbps` units; raw points <=300, LTTB preserves peak; 52px gutter, labels at `left-6`.
- **Show All & UI Declutter**: Network H4 keeps `None` (no `first()` fallback); 4-col KPIs (no brackets); storage cards stacked header, `DISK` omitted for `Unknown`; inspector full-width activity.
- **Test Pruning**: removed 5 legacy tests, added `nice_ceiling` live test, `docs_guard` stable at 4.
- **Version bump to 0.4.12**.

## [0.4.9] - 2026-03-31

- **Network Speedtest Plateau Fix**: `collector` now uses `total_received()` / `total_transmitted()` so steady 90 Mbps downloads show a true plateau and accurate `session_rx_gib` / `session_tx_gib`; steady throughput test added.
- **Chart HUD Cleanup**: Y-axis scale labels moved to the left (`rect.left() + 6.0` with dark pill background), compact top-left split legends (`RX / TX` / `Ping / Jitter`), active mode button uses dim Cyan fill with Cyan stroke, window buttons iterate `[900, 300, 60]` to read `1m  5m  15m`.
- **Sidebar Badges + Startup Trim**: `[03] Storage` always shows `{:.1} MB/s`; `[04] Network` always shows `{:.1} Mbps` (`{:.2} Gbps` at >= 1000.0); one-time `run_trim()` on `startup_frames == 10`.
- **Version bump to 0.4.9**.

## [0.4.8] - 2026-03-08

- **CI Delta Tracker Fix**: deterministic `track_with_resolver` with invalid PIDs (`u32::MAX`) so `twelve_new_pids_defer_then_resolve` no longer depends on live OS processes; worker timeout `5s -> 15s`.
- **Per-Disk I/O Fallback**: `aggregate_io_by_disk` attributes process I/O per physical disk, filling missing `0.0` hardware cases so Disk cards and scoped charts stay live.
- **Show All Disks Sync**: `sel_initial` re-read before cards fixes write-back, `Escape` clears Storage/Network scope, `clear_selected` test added.
- **Instant EcoQoS**: free `set_eco_cached` primes worker cache via pending map plus `request_process_scan` on success.
- **Version bump to 0.4.8**.

## [0.4.7] - 2026-03-08

- **Physical Disk Grouping**: `[03] Storage` renders Physical Disk Cards (`DISK N - SSD`) with live per-disk `R: / W: MB/s` (highlighted when active) and partitioned usage bars; clicking a disk or partition scopes chart, KPIs, and process filter to that disk.
- **Per-Disk I/O**: `collector` computes per-disk deltas via `prev_per_disk` so every volume carries its disk live `read_mb_s` / `write_mb_s`; `history` keeps scoped per-disk series with `Scope: Disk N (C:\, D:\) [ Show All Disks ]` reset.
- **CI Clippy Fix**: `#![allow(clippy::uninlined_format_args)]` in `main.rs` and `docs_guard.rs` so newer toolchains pass with `-D warnings` on `windows-latest`.
- **Version bump to 0.4.7**.

## [0.4.6] - 2026-03-08

- **Disk IOCTL Fix**: `dedupe_disk_mounts` keeps one mount per `physical_disk` so `DISK_PERFORMANCE` (per-disk counters) is not double-counted and duplicate volume handles are not opened every tick.
- **Cache Budget**: `fill_eco_qos` sets PID 0/4 to `Some(false)` without consuming the 12-query Win32 budget; `exe_cache` keeps half of 2048 entries instead of clearing to avoid syscall spikes.
- **Test Suite**: `actions_tests` consolidated to 2 table-driven tests; `latency_probe_tests` no longer spawns `ipconfig`; 5 worker sleep tests merged into 1 single-cycle test.
- **Version bump to 0.4.6**.

## [0.4.5] - 2026-03-08

- **Storage Physical Mapping**: `physical_disk.rs` maps volumes to `Disk 0` via `IOCTL_STORAGE_GET_DEVICE_NUMBER`, hardware 1s rates via `IOCTL_DISK_PERFORMANCE`, per-drive `[C:]` attribution with `[ All Drives ]` filter, and 950ms time-throttle live chart.
- **Network 25G + Split**: ceilings to 25 Gbps with Gbps bars, adaptive tier bars, and true `ChartMode::Split` side-by-side traffic plus ping/jitter.
- **EcoQoS + Perf**: real `is_process_eco_qos` detector with 12-query budget, zero-alloc `contains_ci`/`pid_contains`, PID-safe `(pid, start_time)` keys, `Ctrl+1..6` tabs, sidebar keyboard nav, health pill with storage/network.
- **Version bump to 0.4.5**.

## [0.4.4] - 2026-03-08

- **Audit Fixes P1-P3**: `[ Show All ]` read-back before cards, `OnceLock<String>` version, stateful `seen_pids` guard incl. tick-2 test, `Deferred` retry budget with 12-PID test, RAII probe guard plus clean disable, true `NAN` latency gaps, startup trim removed, ABA storage key with read/write bits.
- **Table Performance**: `Ctrl+F` `request_focus`, quick pills `[ All | Active CPU/Disk | RAM > 200 MB | EcoQoS ]`, `query_lower` once plus filter before formatting, hover `exe_path` cache, heat bars only (no per-cell tactical ticks).
- **Persistence**: new keys `storage_window_secs`, `network_window_secs`, `network_chart_mode`, `network_probe_enabled`, `process_quick_filter` with 500ms debounce and instant on-exit flush.
- **Version bump to 0.4.4**.

## [0.4.0] - 2026-11-06

- **Network `[04]` HUD**: esports grade banner (Tournament Ready/Stable/Bufferbloat/Packet Loss/Offline), DOWNLOAD/UPLOAD/PING/JITTER/LOSS KPIs, clickable adapter cards, dual-mode traffic/latency chart, sidebar `Mbps`/`ms` badge.

- **Telemetry Backend**: `NetworkCollector` over sysinfo counters with virtual-interface filtering, non-blocking TCP probe (`1.1.1.1:53` / `8.8.8.8:53`, 800 ms) with EWMA jitter and windowed loss, `ipconfig /flushdns` action.

- **Version bump to 0.4.0**.

## [0.4.3] - 2026-03-08

- **P0 Worker Fixes**: resize-trim removed (minimize plus 60-minute timer only), first-sample disk guard zeroes lifetime even when young, fallback rows sync CPU and memory together, delta tracker caps creation queries at 8 per scan, `OnceLock<String>` locale with `Arc<str>` uptime and cached status lines.
- **Network Audit Fixes**: `None` ping gaps never fake `0.0`, per-adapter chart scope with `[ SCOPE | Show All ]`, single adapter baseline with reused scratch map, persistent probe thread with `:443` fallback, traffic-aware grade above `0.25 Mbps`, real DNS flush states, row-major cards, responsive KPIs, LTTB to 300 points.
- **Storage Audit Fixes**: spike KPI shows process, peak, age plus PID/timestamp/R-W tooltip, ABA-safe `Arc` consumer cache with last-scan age, unified `[ HEALTHY/HIGH/LOW N% ]` badge, `3+2` narrow KPIs, LTTB to 300 points.
- **Version bump to 0.4.3**.

## [0.4.2] - 2026-11-06

- **Network Audit Fixes**: `prev` now holds raw lifetime counters so `rx/tx Mbps` reflect true intervals; timeouts clear stale ping, 3 consecutive failures flip grade to OFFLINE/PACKET_LOSS fast; traffic history pushes even with probe OFF/probing.
- **100% Width Layouts**: Network KPIs render in 6 fixed columns, chart mode `[ TRAFFIC | PING & JITTER ]` buttons sit in the header, single adapter spans full width with activity bar; Storage KPIs use 5 fixed columns with truncated TOP I/O.
- **Storage Selection Works**: media badges + filesystem restored, 3-tier health (`LOW SPACE`/`HIGH`/`HEALTHY`), row-major volume pairs, bottom split with selected-volume details and cached deterministic process table.
- **Version bump to 0.4.2**.

## [0.4.1] - 2026-11-06

- **Chart-First Ergonomics**: Storage and Network place the HUD chart right below the KPI strip; volume and adapter cards render in 2-column grids; Storage consumers are grouped by process name.
- **UX Fixes**: sidebar split into `sidebar_badges.rs` with short `[03] Storage` / `[04] Network` titles, disks sorted `C:\` first, honest critical rule for mid-size drives, Npcap/WFP adapters filtered.
- **Network Correctness**: session traffic baseline since PULSE start, startup shows `PROBING...` instead of false OFFLINE, disabled probe shows `--`, `0.0 ms` fakes removed, `DNS Flushed OK` feedback for 3 seconds.
- **Version bump to 0.4.1**.

## [0.3.4] - 2026-11-06

- **Storage Audit Closure**: stepped Y-ceiling up to 10000 MB/s (no NVMe clipping), `HLine` tied to spike threshold, one history point per process scan, focus-free progress bars.
- **Sortable DISK I/O Column**: `[00] Processes` gains a `DISK I/O` header/cell (dim/Cyan/Amber) with summed clone-group I/O; table sorting extracted to `table_sort.rs`.
- **Version bump to 0.3.4**.

## [0.3.3] - 2026-11-06

- **Storage Chart Parity**: timestamped cached history in minutes-ago coordinates, anchored HUD chart with `HLine 80`, fixed Y grid, and corner brackets.
- **Audit Fixes**: background ingestion on every snapshot, spike expires after 120 ticks, fresh-scan spike gate, finite clamps, small USB sticks no longer flagged critical.
- **Version bump to 0.3.3**.

## [0.3.2] - 2026-11-06

- **Clickable Volumes & Inspector**: volume cards are click-selectable (`[ SELECTED ]` cyan border); inspector shows mount/label/media/filesystem/health, GiB breakdown, and top 6 disk consumers.
- **First-Tick Guard**: first-seen processes with lifetime I/O are zeroed to kill startup multi-GB/s spikes; sidebar Storage badge shows live `MB/s` or volume count.
- **Version bump to 0.3.2**.

## [0.3.1] - 2026-11-06

- **Live Storage HUD**: `[03] Storage` tab with spike banner, READ/WRITE KPIs, volume cards, and 1m/5m/15m throughput chart.
- **True Disk Rate**: per-process MB/s uses delta since last scan, not lifetime average; `StorageCollector` wired into worker.
- **Version bump to 0.3.1**.

## [0.3.0] - 2026-11-06

- **Storage Backend**: `[03] Storage` model with volume badges, critical-space flags, I/O spike events, and 900-sample history.
- **Single-Pass Disk I/O**: per-process read/write MB/s from `disk_usage()` in the existing scan; no second process scan.
- **Spike Capture**: aggregated I/O at or above 80 MB/s records the top process with HH:MM:SS stamp; version bump to 0.3.0.

## [0.2.10] - 2026-11-06

- **15m Chart Stability**: LTTB threshold 300 to 900 so 1m/5m/15m keep exact 1-second points; empty-history guards; 120ms warmup sleep replaces synthetic 0% startup ticks; X labels unified inside.
- **Fluid Core Grid**: Per-core grid stretches 100% width with up to 14 columns and fluid tile width.
- **True EcoQoS & Local Time**: Power Throttling EcoQoS via SetProcessInformation; unified PID gate with user-shell processes; local HH:MM:SS timestamps.
- **Audit Fixes**: Mutex poison-safe locks, no dropped LatestSlot frames, 5m default windows, on-exit flush, Ctrl+F/Esc route to Processes, stale i18n cleanup.
- **Version bump to 0.2.10**.

## [0.2.9] - 2026-11-06

- **True Win32 Locale**: Replaced hardcoded UK/EN shortcut with `GetUserDefaultLocaleName` into a stack buffer, uppercased ASCII cache; non-Windows fallback is EN-US.
- **System Telemetry Top Bar**: Top bar now shows `[ CPU: X% | RAM: X / XX GiB (XX%) ]` plus uptime and health pill; PULSE self-RAM/UI/locale moved to status bar and top-bar hover.
- **Smart Resizable Columns**: Processes numeric columns use compact `initial` widths with strict ranges and `resizable` dividers; `PROCESS NAME` remainder starts at 180px so long names stay readable.
- **App State Persistence**: `%LOCALAPPDATA%\PULSE\state.cfg` stores tab, grouping, density, sort, chart windows, grid view, and window size; change detection saves on toggle and resize.
- **Sci-Fi HUD Accents**: Corner brackets on cards, charts, and active sidebar; 5 percent tick segments plus 2px leading cap on main bars; dual-tone top scanline.
- **Version bump to 0.2.9**.

## [0.2.8] - 2026-11-06

- **Top Bar Always Self-RAM**: `[ PULSE: XX.X MB | UI: X.XX ms ]` now cached across ticks/tabs and shown on all tabs; short locale `[ LOCALE: UK-UA ]` with full details on hover; min window `860x560`.
- **Memory Responsive**: chart header hides duplicate RAM text below 960px, Y labels inset 24px, top cards stack below 880px with plain-English tooltips for Commit Charge / Kernel Pools.
- **CPU Responsive**: time labels moved to strip below plot (no line collision), bottleneck `Balanced` shortened, per-core grid uses dynamic `cols = width/84` clamp 4..10 + vertical scroll, idle cores dimmed.
- **Processes Hierarchy**: `PROCESS NAME` remainder `at_least 130` clip, CPU colors idle slate / white / cyan / amber thresholds, RAM heat bar alpha 62 + right cap, bars scaled to 4096 MiB cap, sidebar roadmap badges `v0.3/v0.4/v0.5`.
- **Version bump to 0.2.8**.

## [0.2.7] - 2026-11-06

- **Zero-Alloc UI**: Cached sidebar badges (RAM/CPU/count), cached version/locale, tooltip built only on hover, heat bars skipped under 0.5 pct or off-screen.
- **Health Pill**: Top bar combines Three Walls and compute bottleneck into one pill with detailed hover breakdown.
- **Density Toggle**: `[ Compact ]` / `[ Comfort ]` (22/28px rows) in Processes toolbar; sidebar badges 14px.
- **Open-Core Docs**: README Open-Core & Privacy note, ARCH monetization boundaries, SECURITY offline guarantee for core and future Pro, all synced to v0.2.7.
- **Version bump to 0.2.7**.

## [0.2.6] - 2026-11-06

- **Minimized 0 FPS**: `is_minimized` check moved above hotkeys; 30s safety repaint kept, worker 5s poll kept, restore triggers wakeup.
- **Full Linux Gating**: Removed fake `if_same_then_else` allow; gated `OnceLock` in i18n, kernel metrics import in memory collector, and Win32 CPU frequency/brand paths with non-Windows stubs.
- **Release Checksums**: `release.yml` now generates and publishes the `.exe.sha256` file alongside the binary.
- **Docs Sync**: Updated THIRD_PARTY_NOTICES, SECURITY, ARCHITECTURE, README; created CHANGELOG_ARCHIVE for 0.1.x and refreshed PULSE_AI_CONTEXT.
- **Version bump to 0.2.6**.

## [0.2.5] - 2026-11-06

- **Perf: Single Sysinfo Process Refresh**: `collect_cpu` uses `with_cpu_usage()`; `collect_process_memory` reuses the CPU pass when `sys.processes()` is already filled, removing the second 200+ process scan per tick.
- **Perf: Filter Before Formatting**: CPU table filters raw `RawProcessCpuRow` before `item_from_raw_cpu`, so excluded rows perform zero string allocations.
- **Perf & UI: Cached Elevation Flag**: Toolbar uses `cached_elevated()` (`OnceLock<bool>`), 0 Win32 token syscalls per frame.
- **Narrow-Window Fixes**: Row 2 actions render left-to-right with truncated status on the right; table scales fixed columns below 640px width to prevent clipping.
- **Honest Purge Status**: `[ Purge All RAM ]` reports trimmed row count; single trim reports success or block reason.
- **Version bump to 0.2.5**.

## [0.2.4] - 2026-11-05

- **Process Toolbar Complete**: `[00] Processes` Row 1 shows privilege badge `[ ADMIN ]` (cyan) or `[ USER ]` (dim) via `is_app_elevated()`; global `[ Purge All RAM ]` button trims working sets across all visible rows and refreshes scan.
- **Two-Step Kill Confirmation**: Row 2 `[ End Task ]` arms a 3-second confirmation window; shows `[ Cancel ]` + `[ Confirm Kill (3s) ]` (red); auto-expires on timeout or selection change; `confirm_kill` state in `CpuTableState`.
- **Open File Location**: New `[ Open Location ]` button (primary) in toolbar and context menu using `open_process_file_location(pid)`.
- **Context Menu Selection Reset**: `show_row_menu()` now clears `selected_pid`, `selected_name`, and `confirm_kill` on successful termination.
- **Clean Formatting**: Removed `rustfmt skip` from `table_state.rs::preserve_selection`; simplified `contains_ci` to single-expression sliding window; all `.rs` files format cleanly under 280 lines.
- **Version bump to 0.2.4**.

## [0.2.3] - 2026-11-05

- **Memory Cockpit Wrapping Fixed**: `top_cards.rs` - all captions ("AVAILABLE COMMIT", "KERNEL POOLS", etc.) and card titles now use `.wrap(false)`; narrowed "KERNEL POOLS" value to `"{:.2} GiB ({:.0}/{:.0}M)"`; legend square uses ASCII-safe `"\u{25A0}"`. No vertical letter columns on narrow windows.
- **Chart X-Axis Labels Restored**: `chart_view.rs` - `plot_height` now computed AFTER `render_header()` via `ui.available_height()`, so bottom time labels (5m..0s) fit 100% inside the card without clipping.
- **Memory Spike Blackbox Restored**: `chart_chrome.rs` - `render_header` accepts `latest_spike: Option<&str>`; right side shows `[ ! SPIKE: <msg> ]` (red) when armed, or `[ BLACKBOX: ARMED ]` (emerald) when idle.
- **Version bump to 0.2.3**.

## [0.2.2] - 2026-11-05

- **Processor Cockpit Overlap Fixed**: Replaced broken `ui.set_width()` horizontal layout in bottleneck card with `egui::Grid` (3 columns, 20px spacing); added "Logical thread bottleneck detector" subtitle so left/right cards have identical header height and vertical bar alignment.
- **Narrow-Window Wrapping Eliminated**: Both CPU cards now use `.wrap(false)` / `.truncate(true)` on headers, subtitles, and all Grid metric labels; text never wraps into vertical letter columns on narrow windows.
- **Startup 100% Chart Spike Fixed**: Worker clamps `total_pct`, `hottest_core_pct`, `hottest_core_idx` to zero for the first two ticks (`tick < 2`), removing the fake vertical wall on the CPU chart.
- **Instant Worker Unpark**: Removed unused local `CpuHistory` (UI owns history from `CpuSnapshot`); `thread::park_timeout()` already provides instant unpark wakeup.
- **Version bump to 0.2.2**.

## [0.1.26] - 2026-11-05

- **CPU Processes 0.0% Fixed**: Removed a second normalization by logical core count; clone groups again sum CPU and RAM.
- **Instant CPU Activity & Stable Count**: Startup ticks 0 and 1 force process scans, and `process_count` is retained between scans.
- **Clone Grouping & ASCII Polish**: Grouping is on by default; pause and sort indicators use ASCII glyphs.
- **CPU Actions & Layout**: Right-click QoS actions, full-width table, compact top cards, and a collision-free header badge.
- **Memory Resize Fixed**: Overview scrolls and the chart receives a stable computed height.

## [0.1.25] - 2026-11-05

- **2-Second CPU Tab Lag Fixed**: Cached brand/base MHz, immediate first scan, and O(1) `scan_generation` invalidation.
- **Pause, Search & Sorting**: Pause freezes rows; `Ctrl+F` focuses search, `Esc` clears it; every column header sorts.
- **Chart & Header Polish**: Removed duplicate time-window buttons, fixed chart clipping, and replaced the Unicode clear glyph.

## [0.1.24] - 2026-11-05

- **CPU Process List Flickering Fixed**: Retained the last scan between ticks.
- **Live Frequency & Warmup**: Win32 `CurrentMhz` with PDH fallback and two-pass CPU warmup.
- **Virtualized Process Table & Cockpit**: Table row virtualization, clone grouping, dual-series chart, and per-core grid.
- **Version bump to 0.1.24**.

## [0.1.23] - 2026-11-05

- **Processor Telemetry Core**: CPU snapshot with total/per-core loads, hottest thread, frequency, and brand.
- **900-Second History**: Dual-series ring buffer with LTTB windows and live sidebar CPU badge.
- **Single-Pass Process CPU**: Per-process CPU collected in the same sysinfo pass as memory.
- **Version bump to 0.1.23**.

## [0.1.22] - 2026-11-05

- **OpenGL & Chart Polish**: Reduced driver memory, unified grid, and positive time labels.

## [0.1.21] - 2026-11-05

- **Chart & Group Fixes**: Clamped window edges, summed clone RAM, and stable delta timestamps.
- **Clean Shutdown**: Worker joins in under 1 ms; telemetry constants moved to `constants.rs`.

## [0.1.20] - 2026-11-05

- **Telemetry & Worker Speedups**: Smooth precision bars, on-demand exe paths, LTTB windows, and instant `unpark()` wakeups.

## [0.2.0] - 2026-11-05

- **Master `[00] Processes` Tab**: New sidebar entry with live count; Memory and Processor are full-width cockpits with `[ View Processes -> ]`.
- **Instant Sorting**: `CpuTableState::set_sort()` reorders in memory and never blanks the table.
- **No 1-2s Blank Table**: Worker retains last CPU process list on every tick.
- **Unified Table**: Responsive `TableBuilder`, striped rows, heat bars, `[32x]` clones, header sorting.
- **Action Toolbar**: `[ End Task ]`, `[ EcoQoS ]`, `[ Trim RAM ]`, pause/resume, status message.
- **Rich Context Menu**: Trim, EcoQoS, Open Location, Terminate, Copy Name & PID.
- **Compute Alert**: `[ ^ COMPUTE BOTTLENECK ]` amber top chrome at 85% unless memory wall active.
- **UI Polish**: Semantic buttons, sort arrows, zero right gap, scrollbar-free Memory cockpit.

## [0.2.1] - 2026-11-05

- **Process Selection Persistence**: Added `selected_name` tracking to `CpuTableState`; selection now survives 3-second scan rebuilds even when clone-group representative PID shifts or rows are re-filtered/sorted.
- **Toolbar Layout Fix**: Split toolbar into two rows (filter controls + action buttons) to eliminate text overlap with `[ Trim RAM ]`; shortened counter to `"64 / 196 rows"`; reduced search field width.
- **10s DELTA Column Clipping Fixed**: Changed to exact-width columns (`PID=62`, `CLONES=66`, `CPU %=84`, `RAM=114`, `DELTA=98`) with `remainder()` only for `PROCESS NAME`; all 6 columns now fit 100% inside table width.
- **Version bump to 0.2.1**.

## [0.2.12] - 2026-11-06

- **Responsive Table**: width bucket `("proc_table", width)` rebuilds the grid on resize; columns scale proportionally with draggable dividers.
- **Delta Spike Blackbox**: culprit is the fastest-growing process, fallback to largest RAM; 4 unit tests cover threshold, empty, growth, and fallback.
- **Non-Blocking Trim/Purge**: `TRIM_RUNNING`/`PURGE_RUNNING` guards; Win32 path resolution runs in worker threads.
- **Safety & Dead Code**: targeted unsafe allows only on Win32 FFI; removed write-only minimize flag and empty snapshot list; version bump to 0.2.12.

## [0.2.11] - 2026-11-06

- **Fluid Processes Table**: `PROCESS NAME` is pure `Column::remainder()` (96px); numeric ranges scale with width, table always fills window.
- **Linux CI & MSRV 1.88**: Added `lint-linux` job; removed unused `url` pin (6 direct dependencies); MSRV 1.88.
- **Instant Unpark & Debounce**: `WORKER_THREAD` unpark on `request_process_scan()`; `state.cfg` writes deferred while pointer down; `total_cmp` sorts.
- **Identity & Perf**: On-demand 3-point path query; async Purge All RAM; true process count; zero-alloc PID search; 12 new CPU tests.
- **Version bump to 0.2.11**.
