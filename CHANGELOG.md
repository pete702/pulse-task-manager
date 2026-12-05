# Changelog
All notable PULSE changes are in this file. Entries up to 0.6.23 are in CHANGELOG_ARCHIVE.md.
## [0.6.38]
- **audit**: closes the Fleets/UI debt: honest empty states, `ECO MIX`, `SYS PROT` with overflow, frozen End scope, GPU truth scope, Escape closes the modal, Inspect clears filter/search, `DELTA/s`, real Fleet/Outlier action scope, tray-hidden telemetry cadence, visible unattributed I/O and the GPU search filter.
- **ui**: Fleets and Memory now follow the NAHLIAD look - `[00]`/`[01]` headers, active dots, bordered status chips, row separators, airy rows and uppercase metric labels.
- **docs**: README/ARCHITECTURE describe Fleets instead of the removed PID table; `--version` prints `PULSE v0.6.38`.
## [0.6.37]
- **fleets**: the Processes tab is the fleet screen; arrows, Enter, `T`/`F`/`Q`/`Delete`, `/`, `Esc` and `Ctrl+Z` drive it without the mouse.
- **fleets**: fully protected system fleets show `SYSTEM PROTECTED` and disable all four actions before the click.
- **ui**: GPU, Storage, Memory and Processor consumers share one inspect rule - a click selects, Inspect or double click opens the exact `(pid, start_time)` in Fleets with a `<- Back` control.
- **cpu**: the legacy PID table pipeline is deleted; `CpuTableState` keeps the action runner for the remaining tabs.
## [0.6.36]
- **fleets**: the Processes tab opens a fleet screen with app rows, members, outlier chips, sorting, filters and search; a temporary `Table` switch keeps the old table until parity.
- **fleets**: Trim, Freeze/Thaw, Quiet/Unquiet and End run through the owned action service with per-member results, details and undo.
- **fleets**: every CPU/RAM/Disk/GPU value opens a truth popover with source, age, scope and coverage; missing counters render `--`.
- **memory**: the RAM bar splits into in-use, OS cache and free.
- **system**: the read-only Services and Startup views are gone; System shows GPU/VRAM only.
## [0.6.35]
- **storage**: volumes report active time, average latency, bus and model from real IOCTLs; a driver that keeps no time counters shows `--` instead of a fake 100%.
- **storage**: spanned volumes (`L:` across disks 1 and 3) are one card grouped by their exact disk set, with a per-disk split note.
- **storage**: volume handles open without the trailing backslash, so per-volume `DISK_PERFORMANCE` counters actually work instead of leaving all I/O unattributed.
- **memory**: Trim inactive uses under 5% of one core and under 0.5 MB/s disk I/O, so busy apps on many-core CPUs are no longer treated as idle.
- **ui**: the header readout never truncates, and unknown CPU/RAM render `--` instead of `0%`.
## [0.6.34]
- **storage**: per-disk I/O no longer inherits the executable's drive; unattributed process I/O is explicit, and folder mounts resolve by volume GUID instead of `C:`.
- **status bar**: 34/38/40 px heights with 24 px content, vertical centering and a priority fit that never clips.
- **gpu**: PDH `MORE_DATA` retries with a larger buffer instead of dropping the counter for a tick.
- **truth**: the health tooltip shows snapshot age, and the safe memory button is labelled `Trim inactive`.
## [0.6.33]
- **scan**: process cadence follows 1 s active, 3 s background, 5 s tray; a scan over 250 ms backs off to 2 s for 10 s; accepted actions trigger an immediate rescan.
- **safety**: suspend/resume accept NT_SUCCESS statuses, the owned action runner is joined before exit, Probe Off cannot open a socket, and tray-hidden stops periodic repaints.
- **memory**: Trim inactive sends one action request (>=128 MB, inactive, cap 64, confirm over 16); admin Deep clean enables privileges, trims working sets, optionally flushes the file cache, then purges standby, and reports In use / Available / OS Cache before and after.
- **docs**: release version, connection-grade labels and probe persistence now match the UI.
## [0.6.32]
- **actions**: one owned action runner replaces the global worker; the bounded queue rejects visibly, a panicking job cannot kill the worker, and shutdown joins it.
- **actions**: every process action returns per-member ok/skipped/failed with reclaimed bytes; Trim, End, Freeze/Thaw and Quiet/Unquiet now use structured requests.
- **actions**: session undo resumes frozen processes and restores mixed EcoQoS state in one report, skipping members whose previous state is unknown; Ctrl+Z triggers it.
## [0.6.31]
- **identity/safety**: exact FILETIME only; an unknown creation time fails closed for Freeze/Thaw, and affinity no longer accepts a +/-2s start-time guess.
- **identity/safety**: Trim and Terminate require a readable live image path even when the snapshot path is empty; a failed path query performs zero mutations.
- **fleets**: new headless model groups processes by normalized executable path and user (different paths or users never merge), joins memory, GPU, leak and suspend state, and reports coverage per metric.
- **fleets**: one outlier per fleet in priority order leak -> growth -> RAM -> CPU -> disk; top two candidates are kept for `!2`, and a balanced fleet gets no invented culprit.
- **internals**: one-lock `leak_rates()` batched leak snapshot, PID 0/4 filtered, 200 synthetic rows build in 0.31 ms, and the model runs in `--self-test`.
## [0.6.30]
- **gpu counters**: adapter Dedicated/Shared carry explicit validity; an unreadable counter renders `--` instead of `0%` and never enters session history.
- **gpu consumers**: a sum missing one adapter component is marked `*`; spill risk is decided per LUID, so an iGPU record no longer taints a dGPU row for the same PID.
- **gpu engine**: LUID-less engine rows resolve through the PID's unique adapter; chart history is tagged by scope, so global-max and active-adapter samples never mix.
- **internals**: one generic LUID parser, per-field adapter usage, and tests for validity, partial sums, per-LUID spill and scope separation.
## [0.6.29]
- **persist**: tabs and column widths are keyed by stable slugs; legacy numeric and CSV config still reads.
- **ui**: removed the dead i18n layer and `--lang`; the OS locale badge moved to platform with a safe buffer.
- **theme/tree**: shared 70/85 load thresholds and dashed-line color, allocation-free CPU/GPU name sorting, and a cycle-safe tree fallback that keeps descendants attached.
- **memory**: spike attribution distinguishes growth, flat, resident and unknown; a context process is never called a culprit, and an 85%+ spike survives an empty process list.
- **memory**: unreadable Commit renders `--` (empty CSV / `null` JSON) instead of `commit 0.00`, and the first chart sample is kept.
- **memory**: leak and delta state follow the exact FILETIME or an image change; EcoQoS pending is applied to the probe cache instead of rolling back.
- **storage**: a real zero counter is never replaced by exe-drive process I/O, so per-disk and total rates stop double-counting; a failed mount does not hide a sibling volume.
- **network**: VPN/TAP tunnels stay visible as separate cards but are excluded from aggregate throughput; packet loss is graded even while traffic flows.
- **gpu/charts**: deterministic row ties, one active adapter for card/chart/header, frozen PDH renders `--`, one active-time base for all plots, and Gbps labels above one gigabit.
## [0.6.28]
- **audit**: one units source (binary KB/MB/GB, decimal Mbps/Gbps), Pause in sync with its button, and a relaunch restores the real maximized state without overwriting the normal size.
- **processes**: palette candidates freeze on open with `(pid, start_time)` identity, Pick Window keeps its start time, a busy worker keeps Confirm Kill armed, and suspend/terminate report partial failures.
- **processes**: forced scans collect fresh CPU, EcoQoS overrides expire at the next scan, and tree links trust only a parent that started no later than the child.
- **reliability**: migrated widths scale instead of resetting, a wide NAME column survives a 4K relaunch, and failed resume entries stay on disk.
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
