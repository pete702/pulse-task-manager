//! Network collector: adapter rates from sysinfo counters.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use sysinfo::Networks;

use crate::modules::network::latency_probe::{maybe_trigger_probe, probe_enabled, probe_snapshot};
use crate::modules::network::latency_probe_handle::set_probe_traffic_mbps;
use crate::modules::network::model::{NetworkAdapterInfo, NetworkSnapshot};

const GIB_BYTES: f64 = 1_073_741_824.0;

/// Adapter list re-enumeration period (ticks) so Wi-Fi/USB/dock hotplug is visible.
const ADAPTER_LIST_REFRESH_TICKS: u64 = 5;

/// True when the sysinfo adapter list must be re-read (hotplug refresh cadence).
fn should_refresh_adapter_list(tick: u64) -> bool {
    tick != 0 && tick.is_multiple_of(ADAPTER_LIST_REFRESH_TICKS)
}

/// Combined live throughput handed to the probe grade classifier.
fn probe_traffic_mbps(rx_mbps: f32, tx_mbps: f32) -> f32 {
    rx_mbps.max(0.0) + tx_mbps.max(0.0)
}

/// True for virtual/loopback pseudo-interfaces that must not be shown.
fn is_virtual(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("loopback")
        || lower.contains("vethernet")
        || lower.contains("wsl")
        || lower.contains("teredo")
        || lower.contains("isatap")
        || lower.contains("npcap")
        || lower.contains("wfp")
        || lower.contains("lightweight filter")
        || lower.contains("qos packet")
        || lower.contains("virtualbox")
        || lower.contains("vmware")
        || lower.contains("default switch")
}

/// True for VPN/TAP/tunnel interfaces. They are real adapters and stay visible,
/// but their traffic duplicates the physical NIC and must not enter the totals.
fn is_vpn(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("vpn")
        || lower.contains("tap-")
        || lower.starts_with("tap ")
        || lower.starts_with("tun")
        || lower.contains("tunnel")
        || lower.contains("openvpn")
        || lower.contains("wireguard")
        || lower.contains("tailscale")
        || lower.contains("zerotier")
        || lower.contains("softether")
        || lower.contains("wintun")
        || lower.contains("l2tp")
        || lower.contains("sstp")
        || lower.contains("pptp")
        || lower.starts_with("ppp")
}

/// Sums live counters of physical adapters only (VPN traffic is excluded).
fn physical_rate_totals(adapters: &[NetworkAdapterInfo]) -> (f32, f32) {
    adapters
        .iter()
        .filter(|a| !a.is_vpn)
        .fold((0.0f32, 0.0f32), |(rx, tx), a| (rx + a.rx_mbps, tx + a.tx_mbps))
}

/// Session bytes of physical adapters plus bytes retired from unplugged ones.
fn physical_session_totals(adapters: &[NetworkAdapterInfo], retired: (u64, u64)) -> (u64, u64) {
    let (mut rx, mut tx) = retired;
    for a in adapters.iter().filter(|a| !a.is_vpn) {
        rx = rx.saturating_add(a.total_rx_bytes);
        tx = tx.saturating_add(a.total_tx_bytes);
    }
    (rx, tx)
}

/// Probe-derived fields are only meaningful while the probe is enabled.
fn mask_probe(
    enabled: bool,
    ping: Option<f32>,
    jitter: Option<f32>,
    loss: f32,
) -> (Option<f32>, Option<f32>, f32) {
    if enabled {
        (ping, jitter, loss)
    } else {
        (None, None, 0.0)
    }
}

/// Bytes-per-interval to megabits/sec, finite-clamped.
fn compute_mbps(delta_bytes: u64, elapsed_secs: f32) -> f32 {
    let rate = delta_bytes as f32 * 8.0 / (elapsed_secs.max(0.2) * 1_000_000.0);
    if rate.is_finite() {
        rate.clamp(0.0, 10_000_000.0)
    } else {
        0.0
    }
}

/// Pure per-adapter tick math: rate from lifetime delta, session from baseline.
/// `prev_lifetime` must be the raw sysinfo counter, never session bytes.
fn rate_and_session(prev_lifetime: u64, baseline: u64, now: u64, elapsed: f32) -> (f32, u64) {
    let mbps = compute_mbps(now.saturating_sub(prev_lifetime), elapsed);
    let session = now.saturating_sub(baseline);
    (mbps, session)
}

/// Session bytes of adapters that vanished since the last tick (unplugged USB/dock NICs).
fn retired_session_bytes(
    prev: &HashMap<Arc<str>, (u64, u64)>,
    baseline: &HashMap<Arc<str>, (u64, u64)>,
    live: &HashMap<Arc<str>, (u64, u64)>,
) -> (u64, u64) {
    let mut rx = 0u64;
    let mut tx = 0u64;
    for (name, base) in baseline {
        if live.contains_key(name) || is_vpn(name) {
            continue;
        }
        if let Some((rx_prev, tx_prev)) = prev.get(name) {
            rx = rx.saturating_add(rx_prev.saturating_sub(base.0));
            tx = tx.saturating_add(tx_prev.saturating_sub(base.1));
        }
    }
    (rx, tx)
}

type CachedRates = (Arc<[NetworkAdapterInfo]>, f32, f32, u64, u64);

/// Stateful network collector over sysinfo `Networks`.
pub struct NetworkCollector {
    networks: Networks,
    last_refresh: Option<Instant>,
    prev: HashMap<Arc<str>, (u64, u64)>,
    adapter_baseline: HashMap<Arc<str>, (u64, u64)>,
    scratch: HashMap<Arc<str>, (u64, u64)>,
    last_rates: Option<CachedRates>,
    /// Session bytes of adapters that disappeared (or reset), so totals stay monotonic.
    retired_rx_bytes: u64,
    retired_tx_bytes: u64,
    tick: u64,
}

impl NetworkCollector {
    /// Creates a collector; first `collect` primes the counter baseline.
    pub fn new() -> Self {
        let mut networks = Networks::new();
        networks.refresh_list();
        Self {
            networks,
            last_refresh: None,
            prev: HashMap::new(),
            adapter_baseline: HashMap::new(),
            scratch: HashMap::new(),
            last_rates: None,
            retired_rx_bytes: 0,
            retired_tx_bytes: 0,
            tick: 0,
        }
    }

    /// Collects one network snapshot (call once per worker tick).
    pub fn collect(&mut self) -> NetworkSnapshot {
        maybe_trigger_probe();
        let now = Instant::now();
        self.tick = self.tick.wrapping_add(1);
        let first = self.last_refresh.is_none();
        // Hotplug: cheap re-enumeration every few ticks so new/removed NICs appear cleanly.
        if first || should_refresh_adapter_list(self.tick) {
            self.networks.refresh_list();
        }
        let elapsed = self.last_refresh.map_or(0.0, |t| now.duration_since(t).as_secs_f32());
        let reuse = !first && elapsed < 0.35 && self.last_rates.is_some();
        let (adapters, rx_mbps, tx_mbps, session_rx, session_tx) = if reuse {
            self.last_rates.clone().unwrap_or_else(|| (Arc::from(Vec::new()), 0.0, 0.0, 0, 0))
        } else {
            self.networks.refresh();
            let (adapters, rx_total, tx_total) =
                self.read_adapters(if first { 0.0 } else { elapsed });
            self.last_refresh = Some(now);
            let (rx_mbps, tx_mbps) = physical_rate_totals(&adapters);
            let arc: Arc<[NetworkAdapterInfo]> = Arc::from(adapters);
            self.last_rates = Some((Arc::clone(&arc), rx_mbps, tx_mbps, rx_total, tx_total));
            (arc, rx_mbps, tx_mbps, rx_total, tx_total)
        };
        set_probe_traffic_mbps(probe_traffic_mbps(rx_mbps, tx_mbps));
        let (ping_ms, jitter_ms, packet_loss_pct, grade, _) = probe_snapshot();
        let enabled = probe_enabled();
        let (ping_ms, jitter_ms, packet_loss_pct) =
            mask_probe(enabled, ping_ms, jitter_ms, packet_loss_pct);
        NetworkSnapshot {
            adapters,
            rx_mbps,
            tx_mbps,
            total_rx_gib: (session_rx as f64 / GIB_BYTES) as f32,
            total_tx_gib: (session_tx as f64 / GIB_BYTES) as f32,
            ping_ms,
            jitter_ms,
            packet_loss_pct,
            grade,
            probe_enabled: enabled,
        }
    }

    /// Reads filtered adapters and updates the counter baseline.
    /// `prev` always holds raw lifetime counters; `total_*_bytes` hold session.
    fn read_adapters(&mut self, elapsed: f32) -> (Vec<NetworkAdapterInfo>, u64, u64) {
        let mut adapters: Vec<NetworkAdapterInfo> = Vec::new();
        // Reuse scratch capacity: clear instead of allocating a fresh map.
        self.scratch.clear();
        for (name, data) in self.networks.list().iter() {
            if is_virtual(name.as_str()) {
                continue;
            }
            let vpn = is_vpn(name.as_str());
            let rx_now = data.total_received();
            let tx_now = data.total_transmitted();
            let previous = self.prev.get(name.as_str()).copied().unwrap_or((rx_now, tx_now));
            let rolled_back = rx_now < previous.0 || tx_now < previous.1;
            let prev = if rolled_back { (rx_now, tx_now) } else { previous };
            let base = if rolled_back {
                let old = self.adapter_baseline.insert(Arc::from(name.as_str()), (rx_now, tx_now));
                if let Some(old) = old {
                    // A driver counter reset must not shrink the session total either.
                    self.retired_rx_bytes =
                        self.retired_rx_bytes.saturating_add(previous.0.saturating_sub(old.0));
                    self.retired_tx_bytes =
                        self.retired_tx_bytes.saturating_add(previous.1.saturating_sub(old.1));
                }
                (rx_now, tx_now)
            } else {
                *self.adapter_baseline.entry(Arc::from(name.as_str())).or_insert((rx_now, tx_now))
            };
            let elapsed = if rolled_back { 0.0 } else { elapsed };
            let (rx_mbps, rx_session) = rate_and_session(prev.0, base.0, rx_now, elapsed);
            let (tx_mbps, tx_session) = rate_and_session(prev.1, base.1, tx_now, elapsed);
            adapters.push(NetworkAdapterInfo {
                name: Arc::from(name.as_str()),
                is_vpn: vpn,
                rx_mbps: if elapsed > 0.0 { rx_mbps } else { 0.0 },
                tx_mbps: if elapsed > 0.0 { tx_mbps } else { 0.0 },
                total_rx_bytes: rx_session,
                total_tx_bytes: tx_session,
            });
            self.scratch.insert(Arc::from(name.as_str()), (rx_now, tx_now));
        }
        adapters.sort_by(|a, b| a.name.cmp(&b.name));
        let (retired_rx, retired_tx) =
            retired_session_bytes(&self.prev, &self.adapter_baseline, &self.scratch);
        self.retired_rx_bytes = self.retired_rx_bytes.saturating_add(retired_rx);
        self.retired_tx_bytes = self.retired_tx_bytes.saturating_add(retired_tx);
        let (rx_total, tx_total) =
            physical_session_totals(&adapters, (self.retired_rx_bytes, self.retired_tx_bytes));
        self.adapter_baseline.retain(|k, _| self.scratch.contains_key(k));
        std::mem::swap(&mut self.prev, &mut self.scratch);
        (adapters, rx_total, tx_total)
    }
}

impl Default for NetworkCollector {
    fn default() -> Self {
        Self::new()
    }
}
#[cfg(test)]
#[path = "collector_tests.rs"]
mod tests;
