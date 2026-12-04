//! Latency probe worker loop: channel commands plus an atomic shutdown escape.
use super::*;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

const POLL: Duration = Duration::from_millis(50);

pub(super) fn spawn(rx: mpsc::Receiver<Cmd>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || run(rx))
}

/// Outcome of one queued probe command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ProbeCommand {
    Skipped,
    Recorded,
}

/// A queued probe is skipped when the probe is off or its generation is stale.
pub(super) fn probe_should_skip(gen: u64, current: u64, enabled: bool) -> bool {
    !enabled || !generation_is_current(gen, current)
}

/// Runs a queued probe only while enabled; the socket call lives in `measure`.
pub(super) fn run_probe_command(gen: u64, measure: impl FnOnce() -> Option<f32>) -> ProbeCommand {
    // Release the in-flight marker even when a queued probe is skipped.
    let _guard = InFlightGuard;
    if probe_should_skip(gen, probe_generation(), probe_enabled()) {
        return ProbeCommand::Skipped;
    }
    // Re-check right before the socket: the user may have disabled the probe
    // after this command was queued.
    if probe_should_skip(gen, probe_generation(), probe_enabled()) {
        return ProbeCommand::Skipped;
    }
    let rtt = measure();
    if generation_is_current(gen, probe_generation()) && probe_enabled() {
        record_sample(rtt);
        ProbeCommand::Recorded
    } else {
        // Disabled during the measurement: drop the late sample.
        ProbeCommand::Skipped
    }
}

fn run(rx: mpsc::Receiver<Cmd>) {
    loop {
        match rx.recv_timeout(POLL) {
            Ok(Cmd::Shutdown) => break,
            Ok(Cmd::Probe(gen)) => {
                let _ = run_probe_command(gen, tcp_rtt_ms);
            }
            Ok(Cmd::Flush) => run_flush(),
            Err(RecvTimeoutError::Timeout) => {
                // A full queue may have swallowed Cmd::Shutdown; the flag still wins.
                if probe_shutdown_requested() {
                    break;
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if probe_shutdown_requested() {
            break;
        }
        // A flush that found a busy queue runs right after the current probe.
        if take_pending_flush() {
            run_flush();
        }
    }
}

fn run_flush() {
    crate::modules::network::latency_probe_handle::run_flush();
}
