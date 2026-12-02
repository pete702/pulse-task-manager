# Changelog
All notable PULSE changes are in this file. Entries up to 0.5.x are in CHANGELOG_ARCHIVE.md.
## [0.6.28]
- **audit**: one units source of truth (binary KB/MB/GB for memory/disk, decimal Mbps/Gbps for network), Pause stays in sync with its header button, and a relaunch restores the real maximized state without overwriting the normal window size.
- **processes**: the palette freezes its candidate list on open and keeps `(pid, start_time)` identity through Enter and Pick Window, a busy worker no longer consumes Confirm Kill, and suspend/terminate summaries report partial failures instead of hiding them.
- **processes**: forced scans collect a fresh CPU sample, EcoQoS overrides expire after the next applied scan, and tree links trust a parent only when it started no later than the child.
- **reliability**: migrated seven-column widths scale into the limit instead of resetting, a wide NAME column survives a 4K relaunch, and failed suspend resumes keep the recovery registry on disk.
## [0.6.27]
- **processor**: both top cards share one precision bar with the 85% threshold marker, and the number, bar and diagnostic now use the same 60/85 load colors.
- **processor**: per-core tiles get a visible gauge track with muted idle values, the chart/grid switcher uses the same primary/secondary pills as the chart windows, and the CPU plot no longer shows the native `x`/`y` readout.
## [0.6.26]
- **processes**: nine adaptive columns (PID, name, status, clones, CPU, RAM, 10s delta, disk I/O, EcoQoS); `STATUS` shows compact `HOG`/`LEAK`/`SUSP` chips, `ECO` shows only active throttling, and optional columns fold away on narrow windows instead of clipping.
- **processes**: clean pill labels without bracket decoration, a compact hover tooltip instead of a full command-line sheet, and saved column widths migrate from the old seven-column layout.
## [0.6.25]
- **shell**: 40px top bar with icon actions on narrow windows and full labels on wide ones, a right inset so the health pill never touches the edge, and a width-aware tray toggle.
- **sidebar**: 68px cards with icon, badge, sparkline and a context line; English tab names (`Processor`), no `[01]` prefixes, and a scrollable column on short windows.
- **status bar**: 28px row whose pills drop out by width, plus a five-second toast for `Lag-Receipt` export feedback.
- **tabs**: `Ctrl+B` compact bar with six styled pills and the active tab highlighted, keeping the current page.
- **responsive**: 1600/1280/860 layouts, page scrolling under 560px of content height, and scrollbar handles drawn with the surface color instead of white.
- **processes**: the toolbar wraps into three rows below 1500px, so `Compact`, row counts and `Freeze List` no longer overlap; the sidebar badge cache widened to `u32` for multi-gigabit rates.
## [0.6.24]
- **charts**: Storage and Network now use the same chart frame, 1m/5m/15m header, legend, axes and hover scanner as the rest; traffic/latency/split and disk scope stay intact, and all five plots share the 1.5px stroke, 4% fill and honest-gap rules.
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
## [0.6.19]
- **platform/ui**: `ERROR_NO_MORE_ITEMS` no longer marks Autostart partial, second launch restores a minimized window, Mini-HUD keeps the maximized state, `X` closes when the tray icon is missing, no ghost tray icon after Exit, and a repeat EcoQoS enable keeps the saved class.
- **memory**: spike events survive when nothing grows, and history cutoff anchors no longer bridge pauses.
## [0.6.18]
- **docs/security**: SHA-pinned workflow actions, `contents: read` CI default, env-based release scripting, accurate SECURITY.md probe/scope text, full MIT/Apache/OFL notices, i18n keys wired into production and an ASCII `.rs` guard.
## [0.6.17]
- **services/locks**: `ERROR_NO_MORE_ITEMS` ends SCM enumeration cleanly, file-lock reports carry `error`/`truncated`, and lookups run off the UI thread.
- **blackbox/selftest**: monotonic 60 s expiry, packet-loss samples and exports, fresh disk spikes only, atomic paired receipt writes, and CPU+memory self-test gates.
## [0.6.16]
- **cpu**: disk baselines survive sub-0.2 s skips, quoted command lines, honest live-clock fallback, NaN chart gaps, sample-snapped scanner, exe-aware clone groups, deep-tree and sibling sorting, plus a recoverable menu worker.
## [0.6.15]
- **memory**: leak slope reaches 1 MB/min, spike culprit needs real growth, Commit validity gaps in history, scanner snaps to samples, and dead virtual-bytes fields are gone.
## [0.6.14]
- **gpu/network**: paged usage needs a readable `Total Committed` counter, a DNS flush survives a busy probe queue, and session byte totals stay monotonic when NICs unplug.
## [0.6.13]
- **network**: adapter hotplug refresh, bounded probe queue with generation tokens, NaN latency gaps, DNS flush TTL and probe-off masking.
- **storage**: low-space absolute threshold gating, spike aging and scan-id keyed consumer cache; segmented LTTB stays within budget.
## [0.6.12]
- **gpu**: deadlock-free consumer table, atomic DXGI thread, 1024-point 15m chart, stale-PDH gaps, LUID-scoped VRAM and honest `--` counters.
## [0.6.11]
- **tray/hotkey/instance**: TaskbarCreated icon recovery, safe tray spawn, request-counter hotkey, bounded instance reacquire and cross-tab selection.
## [0.6.10]
- **ecoqos/purge**: mask-only disable, unix pending keys, RAII purge guard, all-group CPU, honest self-RAM.
## [0.6.9]
- **platform/identity**: one verified handle for trim/terminate, exact FILETIME, fail-closed suspend passport.
## [0.6.8]
- **core/lifecycle**: staged-cancel persistence, race-free async writes, worker panic backoff, minimized wake, capacity-only overflow, non-fail-open single instance.
- **gpu**: table deadlock, LUID merge, 15m CAP, honest gaps, DXGI refresh.
## [0.6.7]
- **ui/honesty**: 60s sparklines, fixed scales, gap-safe GPU tail, no fake Processes line; bounded charts and Ctrl+K SelectProcess fix.
## [0.6.6]
- **gpu-telemetry**: real 1 Hz PDH cadence, adapter-wide engine load, independent VRAM recording and interactive chart HUD.
## [0.6.5]
- **ui/space**: tighter shell margins, inline Trim Memory, honest RAM composition, clean CPU cards and GPU legend.
## [0.6.4]
- **ui/gpu**: GPU telemetry in the 1 Hz worker, unified chart HUD, compact System bar and clickable GPU table.
## [0.6.3]
- **ui/memory**: fixed empty chart, single mono-readout header, clean Inter typography.
## [0.6.2]
- **ui-2.0**: distinct interaction colors, Inter labels, stable header/status layout, clean chassis pills.
## [0.6.1]
- **ui-2.0**: 1 Hz sidebar sparklines, compact header/status, restyled GPU/Memory/CPU cockpits.
## [0.6.0]
- **ui-2.0**: embedded fonts, Obsidian Cyan cockpit, collapsible sidebar/sparklines, Mini-HUD/Ctrl+K.
