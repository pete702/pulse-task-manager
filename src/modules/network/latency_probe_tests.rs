//! Latency probe tests.

use super::*;
static TEST_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
#[test]
fn probe_defaults_and_dns_guard() {
    let _lock = TEST_LOCK.get_or_init(|| Mutex::new(())).lock().unwrap_or_else(|e| e.into_inner());
    set_probe_enabled(true);
    assert!(probe_enabled());
    let _ = probe_state();
    {
        let mut g = dns_slot().lock().unwrap_or_else(|e| e.into_inner());
        g.0 = DnsFlushState::Success;
        g.1 = Some(std::time::Instant::now());
    }
    assert_eq!(dns_flush_state(), DnsFlushState::Success);
    {
        let g = dns_slot().lock().unwrap_or_else(|e| e.into_inner());
        assert!(
            g.0 == DnsFlushState::Success && g.1.is_some_and(|t| t.elapsed().as_millis() < 3000)
        );
    }
    {
        let mut g = dns_slot().lock().unwrap_or_else(|e| e.into_inner());
        g.0 = DnsFlushState::Idle;
        g.1 = None;
    }
    assert_eq!(dns_flush_state(), DnsFlushState::Idle);
    {
        let g = dns_slot().lock().unwrap_or_else(|e| e.into_inner());
        assert!(
            !(g.0 == DnsFlushState::Success && g.1.is_some_and(|t| t.elapsed().as_millis() < 3000))
        );
    }
}
#[test]
fn timeout_clears_ping_and_jitter() {
    let _lock = TEST_LOCK.get_or_init(|| Mutex::new(())).lock().unwrap_or_else(|e| e.into_inner());
    set_probe_enabled(true);
    record_sample(Some(20.0));
    assert_eq!(probe_state().0, Some(20.0));
    assert!(probe_state().1.is_none_or(|j| (0.0..=1000.0).contains(&j)));
    record_sample(None);
    assert_eq!(probe_state().0, None);
    let _ = probe_state();
}
#[test]
fn disable_clears_history_without_fake_loss() {
    let _lock = TEST_LOCK.get_or_init(|| Mutex::new(())).lock().unwrap_or_else(|e| e.into_inner());
    set_probe_enabled(true);
    record_sample(None);
    record_sample(None);
    set_probe_enabled(false);
    assert_eq!(probe_sample_count(), 0);
    assert_eq!(probe_failures(), 0);
    assert_eq!(probe_state().0, None);
    set_probe_enabled(true);
}

#[test]
fn queued_probe_after_disable_opens_no_socket_and_records_nothing() {
    let _lock = TEST_LOCK.get_or_init(|| Mutex::new(())).lock().unwrap_or_else(|e| e.into_inner());
    set_probe_enabled(false);
    let sockets = std::cell::Cell::new(0);
    let outcome = worker::run_probe_command(probe_generation(), || {
        sockets.set(sockets.get() + 1);
        Some(9.9)
    });
    assert_eq!(outcome, worker::ProbeCommand::Skipped);
    assert_eq!(sockets.get(), 0, "no socket work after Probe Off");
    assert_eq!(probe_sample_count(), 0, "a skipped probe records no sample");
    assert_eq!(probe_state().0, None);
    set_probe_enabled(true);
}

#[test]
fn enabled_probe_measures_and_records() {
    let _lock = TEST_LOCK.get_or_init(|| Mutex::new(())).lock().unwrap_or_else(|e| e.into_inner());
    set_probe_enabled(true);
    let sockets = std::cell::Cell::new(0);
    let outcome = worker::run_probe_command(probe_generation(), || {
        sockets.set(sockets.get() + 1);
        Some(12.5)
    });
    assert_eq!(outcome, worker::ProbeCommand::Recorded);
    assert_eq!(sockets.get(), 1);
    assert_eq!(probe_state().0, Some(12.5));
    assert!(probe_sample_count() >= 1);
}

#[test]
fn disabled_probe_never_starts_tcp_connect() {
    let _lock = TEST_LOCK.get_or_init(|| Mutex::new(())).lock().unwrap_or_else(|e| e.into_inner());
    set_probe_enabled(false);
    assert_eq!(tcp_rtt_ms(), None, "no TCP connect while the probe is off");
    assert_eq!(probe_sample_count(), 0);
    set_probe_enabled(true);
}

#[test]
fn sanitize_probe_target_strict() {
    assert_eq!(sanitize_probe_target(" 1.1.1.1:53 "), Some("1.1.1.1:53"));
    assert_eq!(sanitize_probe_target("dns.google"), Some("dns.google"));
    assert_eq!(sanitize_probe_target(""), None);
    assert_eq!(sanitize_probe_target("bad host"), None);
    assert_eq!(sanitize_probe_target("a;b"), None);
    assert_eq!(sanitize_probe_target("x\"y"), None);
    assert_eq!(sanitize_probe_target("a\nb"), None);
    assert_eq!(sanitize_probe_target(&"a".repeat(254)), None);
}

#[test]
fn busy_queue_keeps_dns_flush_pending_not_idle() {
    let _lock = TEST_LOCK.get_or_init(|| Mutex::new(())).lock().unwrap_or_else(|e| e.into_inner());
    let (tx, rx) = mpsc::sync_channel::<Cmd>(1);
    tx.try_send(Cmd::Probe(1)).expect("prime the only slot");
    DNS_FLUSH_PENDING.store(false, Ordering::Release);
    {
        let mut g = dns_slot().lock().unwrap_or_else(|e| e.into_inner());
        g.0 = DnsFlushState::Running;
        g.1 = None;
    }
    assert!(enqueue_flush(&tx), "a full queue keeps the flush alive");
    assert_eq!(dns_flush_state(), DnsFlushState::Running, "never silently back to Idle");
    assert!(take_pending_flush(), "the worker runs the flush after the queued probe");
    assert!(!take_pending_flush(), "the pending flag is consumed once");
    assert!(matches!(rx.recv(), Ok(Cmd::Probe(1))), "the queued probe is untouched");
    let mut g = dns_slot().lock().unwrap_or_else(|e| e.into_inner());
    g.0 = DnsFlushState::Idle;
    g.1 = None;
}

#[test]
fn probe_helpers_basic() {
    let _lock = TEST_LOCK.get_or_init(|| Mutex::new(())).lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(probe_timeout_ms(), 2000);
    assert!(!resolve_probe_targets().is_empty());
    assert!(!is_probe_watchdog_expired());
}

#[test]
fn shutdown_flag_survives_a_full_command_queue() {
    let _lock = TEST_LOCK.get_or_init(|| Mutex::new(())).lock().unwrap_or_else(|e| e.into_inner());
    reset_probe_shutdown();
    let (tx, _rx) = mpsc::sync_channel::<Cmd>(1);
    tx.try_send(Cmd::Probe(1)).expect("prime the only slot");
    assert!(tx.try_send(Cmd::Shutdown).is_err(), "the bounded queue is full");
    request_probe_shutdown();
    assert!(probe_shutdown_requested(), "the atomic flag still retires the worker");
    reset_probe_shutdown();
    assert!(!probe_shutdown_requested());
}
