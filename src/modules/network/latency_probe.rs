pub(crate) use super::latency_probe_net::*;
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc, Mutex, OnceLock,
    },
    time::Instant,
};
#[derive(Debug, Default)]
pub(crate) struct ProbeState {
    pub(crate) ping_ms: Option<f32>,
    pub(crate) jitter_ms: Option<f32>,
    pub(crate) prev_rtt: Option<f32>,
    pub(crate) recent: VecDeque<bool>,
    pub(crate) last_probe: Option<Instant>,
    pub(crate) consecutive_failures: u32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DnsFlushState {
    Idle,
    Running,
    Success,
    Failed,
}
pub(crate) enum Cmd {
    Probe(u64),
    Flush,
    Shutdown,
}
static STATE: OnceLock<Mutex<ProbeState>> = OnceLock::new();
static PROBE_ENABLED: AtomicBool = AtomicBool::new(true);
static FAST_PROBE_MODE: AtomicBool = AtomicBool::new(false);
/// Monotonic probe generation: stale queued commands from an old worker are dropped.
static PROBE_GENERATION: OnceLock<AtomicU64> = OnceLock::new();
#[allow(clippy::type_complexity)]
pub(crate) static TX: OnceLock<
    Mutex<Option<(mpsc::SyncSender<Cmd>, Option<std::thread::JoinHandle<()>>)>>,
> = OnceLock::new();
static DNS_STATE: OnceLock<Mutex<(DnsFlushState, Option<Instant>)>> = OnceLock::new();
/// Set when a flush could not be queued because the bounded channel was busy.
static DNS_FLUSH_PENDING: AtomicBool = AtomicBool::new(false);

fn generation_slot() -> &'static AtomicU64 {
    PROBE_GENERATION.get_or_init(|| AtomicU64::new(1))
}

/// Current probe generation; bumped whenever a worker is retired or replaced.
pub(crate) fn probe_generation() -> u64 {
    generation_slot().load(Ordering::Acquire)
}

/// Pure: a command is only honoured by the worker generation that issued it.
pub(crate) fn generation_is_current(command_gen: u64, current: u64) -> bool {
    command_gen != 0 && command_gen == current
}

/// Retires one generation so its queued probes are ignored; keeps the counter monotonic.
pub(crate) fn retire_generation(gen: u64) {
    let slot = generation_slot();
    let _ = slot.compare_exchange(gen, gen.wrapping_add(1), Ordering::AcqRel, Ordering::Acquire);
}

pub fn set_fast_probe_mode(fast: bool) {
    let prev = FAST_PROBE_MODE.swap(fast, Ordering::Relaxed);
    if fast && !prev {
        if let Ok(mut g) = state().try_lock() {
            g.last_probe = None;
        }
    }
}
pub(crate) fn state() -> &'static Mutex<ProbeState> {
    STATE.get_or_init(|| Mutex::new(ProbeState::default()))
}
pub(crate) fn dns_slot() -> &'static Mutex<(DnsFlushState, Option<Instant>)> {
    DNS_STATE.get_or_init(|| Mutex::new((DnsFlushState::Idle, None)))
}
pub fn probe_enabled() -> bool {
    PROBE_ENABLED.load(Ordering::Relaxed)
}
pub fn set_probe_enabled(value: bool) {
    PROBE_ENABLED.store(value, Ordering::Relaxed);
    if !value {
        let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
        guard.ping_ms = None;
        guard.jitter_ms = None;
        guard.prev_rtt = None;
        guard.consecutive_failures = 0;
        guard.recent.clear();
    }
}
pub fn probe_state() -> (Option<f32>, Option<f32>, f32, bool) {
    if !probe_enabled() {
        return (None, None, 0.0, false);
    }
    let guard = state().lock().unwrap_or_else(|e| e.into_inner());
    let loss = if guard.recent.is_empty() {
        0.0
    } else {
        let fails = guard.recent.iter().filter(|ok| !**ok).count() as f32;
        fails / guard.recent.len() as f32 * 100.0
    };
    (guard.ping_ms, guard.jitter_ms, loss, true)
}
pub fn probe_sample_count() -> usize {
    state().lock().unwrap_or_else(|e| e.into_inner()).recent.len()
}
pub fn probe_failures() -> u32 {
    state().lock().unwrap_or_else(|e| e.into_inner()).consecutive_failures
}
pub fn dns_flush_state() -> DnsFlushState {
    dns_state_at(Instant::now())
}

/// Pure TTL rule: Success/Failed decay back to Idle after 10 s; Running never decays.
pub(crate) fn dns_state_after(
    state: DnsFlushState,
    finished_at: Option<Instant>,
    now: Instant,
) -> DnsFlushState {
    if state == DnsFlushState::Running {
        return state;
    }
    match finished_at {
        Some(at) if now.duration_since(at).as_secs() >= 10 => DnsFlushState::Idle,
        _ => state,
    }
}

fn dns_state_at(now: Instant) -> DnsFlushState {
    let mut guard = dns_slot().lock().unwrap_or_else(|e| e.into_inner());
    let next = dns_state_after(guard.0, guard.1, now);
    if next != guard.0 {
        guard.0 = next;
        guard.1 = None;
    }
    guard.0
}

pub(crate) fn ensure_worker() -> Option<mpsc::SyncSender<Cmd>> {
    let slot = TX.get_or_init(|| Mutex::new(None));
    let mut guard = slot.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((tx, _)) = guard.as_ref() {
        return Some(tx.clone());
    }
    // Bounded (1) queue: at most one pending probe/flush, never a growing backlog.
    let (tx, rx) = mpsc::sync_channel::<Cmd>(1);
    let tx2 = tx.clone();
    reset_probe_shutdown();
    let handle = std::thread::spawn(move || {
        while let Ok(cmd) = rx.recv() {
            match cmd {
                Cmd::Probe(gen) => {
                    if !generation_is_current(gen, probe_generation()) {
                        continue;
                    }
                    let _guard = InFlightGuard;
                    let rtt = super::latency_probe_net::tcp_rtt_ms();
                    if generation_is_current(gen, probe_generation()) && probe_enabled() {
                        record_sample(rtt);
                    }
                }
                Cmd::Flush => crate::modules::network::latency_probe_handle::run_flush(),
                Cmd::Shutdown => break,
            }
            // A flush that found a busy queue runs right after the current probe.
            if take_pending_flush() {
                crate::modules::network::latency_probe_handle::run_flush();
            }
        }
    });
    *guard = Some((tx2.clone(), Some(handle)));
    Some(tx2)
}
pub fn maybe_trigger_probe() {
    let _ = (
        crate::modules::network::latency_probe_handle::probe_snapshot(),
        probe_state(),
        probe_sample_count(),
        probe_failures(),
    );
    if is_probe_watchdog_expired() {
        PROBE_IN_FLIGHT.store(false, Ordering::Release);
        *in_flight_since().lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    if !probe_enabled() || PROBE_IN_FLIGHT.swap(true, Ordering::AcqRel) {
        return;
    }
    *in_flight_since().lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    let now = Instant::now();
    let interval = if FAST_PROBE_MODE.load(Ordering::Relaxed) { 1000 } else { 10_000 };
    let due = {
        let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
        let due =
            guard.last_probe.is_none_or(|t| now.duration_since(t).as_millis() >= interval as u128);
        if due {
            guard.last_probe = Some(now);
        }
        due
    };
    if !due {
        PROBE_IN_FLIGHT.store(false, Ordering::Release);
        return;
    }
    let Some(tx) = ensure_worker() else {
        PROBE_IN_FLIGHT.store(false, Ordering::Release);
        return;
    };
    let generation = probe_generation();
    match tx.try_send(Cmd::Probe(generation)) {
        Ok(()) => {}
        Err(mpsc::TrySendError::Full(_)) | Err(mpsc::TrySendError::Disconnected(_)) => {
            // The bounded queue is busy: release the flag so the next tick can retry.
            PROBE_IN_FLIGHT.store(false, Ordering::Release);
            *in_flight_since().lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
    }
}
fn record_sample(rtt: Option<f32>) {
    let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
    guard.recent.push_back(rtt.is_some());
    while guard.recent.len() > 20 {
        guard.recent.pop_front();
    }
    if let Some(value) = rtt {
        guard.consecutive_failures = 0;
        let jitter = if let Some(prev) = guard.prev_rtt {
            let cur = guard.jitter_ms.unwrap_or(0.0);
            0.5 * cur + 0.5 * (value - prev).abs()
        } else {
            0.0
        };
        guard.prev_rtt = Some(value);
        guard.ping_ms = Some(value);
        guard.jitter_ms = Some(jitter);
    } else {
        guard.consecutive_failures = guard.consecutive_failures.saturating_add(1);
        guard.ping_ms = None;
        guard.jitter_ms = None;
        guard.prev_rtt = None;
    }
}
pub use crate::modules::network::latency_probe_handle::{probe_snapshot, LatencyProbe};
/// Consumes the pending-flush flag; true only while a flush is still owed.
pub(crate) fn take_pending_flush() -> bool {
    DNS_FLUSH_PENDING.swap(false, Ordering::AcqRel) && dns_flush_state() == DnsFlushState::Running
}

/// Queues a flush. `Full` keeps it pending for the worker; `Disconnected` cannot be served.
fn enqueue_flush(tx: &mpsc::SyncSender<Cmd>) -> bool {
    match tx.try_send(Cmd::Flush) {
        Ok(()) => true,
        Err(mpsc::TrySendError::Full(_)) => {
            DNS_FLUSH_PENDING.store(true, Ordering::Release);
            true
        }
        Err(mpsc::TrySendError::Disconnected(_)) => false,
    }
}

pub fn trigger_dns_flush() {
    {
        let mut g = dns_slot().lock().unwrap_or_else(|e| e.into_inner());
        if g.0 == DnsFlushState::Running {
            return;
        }
        g.0 = DnsFlushState::Running;
    }
    if !ensure_worker().is_some_and(|tx| enqueue_flush(&tx)) {
        // No worker can serve the request: fail back to Idle instead of hanging in Running.
        DNS_FLUSH_PENDING.store(false, Ordering::Release);
        dns_slot().lock().unwrap_or_else(|e| e.into_inner()).0 = DnsFlushState::Idle;
    }
}
#[cfg(test)]
#[path = "latency_probe_tests.rs"]
mod tests;
