# Changelog
All notable PULSE changes are in this file. Entries up to 0.5.x are in CHANGELOG_ARCHIVE.md.
## [0.6.19] - 2026-11-30
- **ci/release**: live SHA pins for `dtolnay/rust-toolchain` (with `toolchain: stable`) and `softprops/action-gh-release`, so the workflows resolve again.
- **platform/ui**: `ERROR_NO_MORE_ITEMS` no longer marks Autostart partial, second launch restores a minimized window, Mini-HUD keeps the maximized state, `X` closes when the tray icon is missing, no ghost tray icon after Exit, and a repeat EcoQoS enable keeps the saved class.
- **memory**: spike events survive when nothing grows, and history cutoff anchors no longer bridge pauses.
## [0.6.18] - 2026-11-29
- **docs/security**: SHA-pinned workflow actions, `contents: read` CI default, env-based release scripting, accurate SECURITY.md probe/scope text, full MIT/Apache/OFL notices, i18n keys wired into production and an ASCII `.rs` guard.
## [0.6.17] - 2026-11-29
- **services/locks**: `ERROR_NO_MORE_ITEMS` ends SCM enumeration cleanly, file-lock reports carry `error`/`truncated`, and lookups run off the UI thread.
- **blackbox/selftest**: monotonic 60 s expiry, packet-loss samples and exports, fresh disk spikes only, atomic paired receipt writes, and CPU+memory self-test gates.
## [0.6.16] - 2026-11-29
- **cpu**: disk baselines survive sub-0.2 s skips, quoted command lines, honest live-clock fallback, NaN chart gaps, sample-snapped scanner, exe-aware clone groups, deep-tree and sibling sorting, plus a recoverable menu worker.
## [0.6.15] - 2026-11-29
- **memory**: leak slope reaches 1 MB/min, spike culprit needs real growth, Commit validity gaps in history, scanner snaps to samples, and dead virtual-bytes fields are gone.
## [0.6.14] - 2026-11-29
- **gpu/network**: paged usage needs a readable `Total Committed` counter, a DNS flush survives a busy probe queue, and session byte totals stay monotonic when NICs unplug.
## [0.6.13] - 2026-11-29
- **network**: adapter hotplug refresh, bounded probe queue with generation tokens, NaN latency gaps, DNS flush TTL and probe-off masking.
- **storage**: low-space absolute threshold gating, spike aging and scan-id keyed consumer cache; segmented LTTB stays within budget.
## [0.6.12] - 2026-11-29
- **gpu**: deadlock-free consumer table, atomic DXGI thread, 1024-point 15m chart, stale-PDH gaps, LUID-scoped VRAM and honest `--` counters.
## [0.6.11] - 2026-11-29
- **tray/hotkey/instance**: TaskbarCreated icon recovery, safe tray spawn, request-counter hotkey, bounded instance reacquire and cross-tab selection.
## [0.6.10] - 2026-11-29
- **ecoqos/purge**: mask-only disable, unix pending keys, RAII purge guard, all-group CPU, honest self-RAM.
## [0.6.9] - 2026-11-28
- **platform/identity**: one verified handle for trim/terminate, exact FILETIME, fail-closed suspend passport.
## [0.6.8] - 2026-11-28
- **core/lifecycle**: staged-cancel persistence, race-free async writes, worker panic backoff, minimized wake, capacity-only overflow, non-fail-open single instance.
- **gpu**: table deadlock, LUID merge, 15m CAP, honest gaps, DXGI refresh.
## [0.6.7] - 2026-11-25
- **ui/honesty**: 60s sparklines, fixed scales, gap-safe GPU tail, no fake Processes line; bounded charts and Ctrl+K SelectProcess fix.
## [0.6.6] - 2026-11-25
- **gpu-telemetry**: real 1 Hz PDH cadence, adapter-wide engine load, independent VRAM recording and interactive chart HUD.
## [0.6.5] - 2026-11-24
- **ui/space**: tighter shell margins, inline Trim Memory, honest RAM composition, clean CPU cards and GPU legend.
## [0.6.4] - 2026-11-24
- **ui/gpu**: GPU telemetry in the 1 Hz worker, unified chart HUD, compact System bar and clickable GPU table.
## [0.6.3] - 2026-11-24
- **ui/memory**: fixed empty chart, single mono-readout header, clean Inter typography.
## [0.6.2] - 2026-11-24
- **ui-2.0**: distinct interaction colors, Inter labels, stable header/status layout, clean chassis pills.
## [0.6.1] - 2026-11-23
- **ui-2.0**: 1 Hz sidebar sparklines, compact header/status, restyled GPU/Memory/CPU cockpits.
## [0.6.0] - 2026-11-23
- **ui-2.0**: embedded fonts, Obsidian Cyan cockpit, collapsible sidebar/sparklines, Mini-HUD/Ctrl+K.
