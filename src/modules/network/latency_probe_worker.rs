//! Latency probe worker loop: channel commands plus an atomic shutdown escape.
use super::*;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

const POLL: Duration = Duration::from_millis(50);

pub(super) fn spawn(rx: mpsc::Receiver<Cmd>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || run(rx))
}

fn run(rx: mpsc::Receiver<Cmd>) {
    loop {
        match rx.recv_timeout(POLL) {
            Ok(Cmd::Shutdown) => break,
            Ok(Cmd::Probe(gen)) => {
                if !generation_is_current(gen, probe_generation()) {
                    continue;
                }
                let _guard = InFlightGuard;
                let rtt = tcp_rtt_ms();
                if generation_is_current(gen, probe_generation()) && probe_enabled() {
                    record_sample(rtt);
                }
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
