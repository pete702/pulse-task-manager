# Security Policy

## Supported Versions

| Version | Supported          |
| ------- | ------------------ |
| 0.6.x   | Current release    |

Only the latest `0.6.x` release receives security updates.

## Local-First Telemetry Guarantee

PULSE is a **local-first** Windows telemetry HUD. There is no telemetry, no analytics, no
crash reporting, no update check, and no personal data collection of any kind in the MIT core
or in any future offline-licensed Pro extensions.

The single optional network feature is the **TCP latency probe** used by the Network tab:

- **Toggleable**: the probe can be switched off in the Network tab (`probe_enabled`). While it
  is off, ping/jitter/loss KPIs render `--` and no socket is opened.
- **Fixed targets**: a small allow-list of public DNS endpoints -- `1.1.1.1` and `8.8.8.8` on
  port `53`/`443`. No other host is ever contacted and no fallback endpoint is invented.
- **Minimal payload**: the probe opens a TCP connection and measures the round-trip time. It
  sends no HTTP request body, no headers, no cookies, no hostnames, and no identifiers. The
  TCP handshake itself necessarily exposes the machine's IP address to that resolver, exactly
  like any DNS or HTTPS lookup.
- **No data returned home**: probe results are not stored in the background and are never
  transmitted. Ping and jitter values reach disk only when the user manually exports a
  `Lag-Receipt` (CSV/JSON) to the local config directory. A blocked probe silently shows `--`
  instead of retrying elsewhere.

Everything else stays on the local machine:

- Win32 API calls target the local machine only (process, memory, disk, power, registry, tray/
  hotkey, read-only SCM enumeration, read-only Restart Manager lock queries).
- State config writes only to `%LOCALAPPDATA%\PULSE\state.cfg` (or `pulse.cfg` beside the
  executable in portable mode) through an atomic temp-file + rename.
- The binary is a single portable `.exe` with no background service, no installer, and no
  scheduled tasks.

## PID Safety Gate Boundaries

Before any mutating action (working-set trim, suspend/resume, EcoQoS change, affinity change,
process termination), PULSE enforces a PID safety gate:

- Identity, criticality and handle checks: `src/platform/handle.rs`
- Name/path protection scope: `src/platform/protected.rs`
- Working-set trim: `src/platform/trim.rs`
- Kill / open-location actions: `src/platform/actions.rs`

Protection scope:

- **Always blocked**: PID 0 (System Idle Process), PID 4 (System), and the current PULSE
  process ID.
- **Kernel pseudo-processes (6)**: `System`, `Registry`, `Memory Compression` / `MemCompression`,
  `Secure System`, `Idle`, matched by normalized name.
- **Windows OS binaries (27)**: `smss`, `csrss`, `wininit`, `services`, `lsass`, `lsaiso`,
  `svchost`, `dwm`, `winlogon`, `fontdrvhost`, `sihost`, `taskhostw`, `explorer`, `ctfmon`,
  `smartscreen`, `runtimebroker`, `searchprotocolhost`, `searchfilterhost`, `spoolsv`,
  `audiodg`, `wmiprvse`, `searchindexer`, `startmenuexperiencehost`, `searchhost`,
  `shellexperiencehost`, `textinputhost`, `conhost`. These are blocked only when the resolved
  executable lives under `%SystemRoot%`, so an identically named user binary elsewhere is not
  protected by name alone.
- **Security / Defender / anti-cheat binaries (14)**: `msmpeng`, `nissrv`,
  `securityhealthservice`, `securityhealthsystray`, `mpcmdrun`, `vgc`, `vgtray`,
  `easyanticheat`, `easyanticheat_eos`, `beservice`, `zksvc`, `faceitclient`, `eseaclient`,
  `ricochet`. These are blocked only inside trusted roots: `%SystemRoot%`, `%ProgramFiles%`,
  `%ProgramFiles(x86)%`, and `%ProgramData%\Microsoft\Windows Defender`.

**3-Point Identity Verification**: Before `EmptyWorkingSet` or `TerminateProcess`, PULSE
verifies `(basename, creation_time, full_path)` against the frozen `ProcessTarget` captured at
scan time. Creation time is queried once per `(pid, sysinfo_start_time)` and cached; the full
path comes from `QueryFullProcessImageNameW`; the basename is derived from that path. All
checks fail closed -- any query failure, empty path, or mismatch blocks the mutation.
`is_handle_critical` treats any `IsProcessCritical` failure as critical, and
`OpenProcessToken` + `GetTokenInformation` provide the elevation check.

**Immutable Frozen Target Lists**: During the two-step `[ End Task ]` confirmation the first
click freezes the exact `Vec<ProcessTarget>` into `PendingKillConfirm`. The second click sends
that frozen list to the worker, so a process spawned with the same name after arming is
excluded. The same frozen list is used for clone-group trim, EcoQoS, suspend/resume and
affinity actions.

Name matching is case-insensitive with a stripped `.exe` suffix; path matching is
case-insensitive and separator-normalized.

## Vulnerability Reporting

Report security vulnerabilities via **GitHub Security Advisories** (private disclosure):

1. Go to the repository Security tab -> "Report a vulnerability".
2. Provide a clear description, reproduction steps, and impact assessment.
3. Do not open public issues for security findings.

We aim to acknowledge within 72 hours and provide a mitigation timeline.
