//! Network collector tests: hotplug cadence, probe masking and rate math.

use super::*;

#[test]
fn probe_traffic_combines_rx_and_tx() {
    assert!((probe_traffic_mbps(6.0, 3.0) - 9.0).abs() < 0.001);
    assert_eq!(probe_traffic_mbps(-1.0, 2.0), 2.0);
}

#[test]
fn virtual_interface_filter() {
    assert!(is_virtual("Loopback Pseudo-Interface 1"));
    assert!(is_virtual("vEthernet (Default Switch)"));
    assert!(is_virtual("WSL (Hyper-V firewall)"));
    assert!(is_virtual("Teredo Tunneling Pseudo-Interface"));
    assert!(is_virtual("ISATAP interface"));
    assert!(is_virtual("Npcap Loopback Adapter"));
    assert!(is_virtual("WFP Lightweight Filter"));
    assert!(is_virtual("VirtualBox Host-Only Ethernet Adapter"));
    assert!(is_virtual("VMware Network Adapter VMnet1"));
    assert!(!is_virtual("Ethernet"));
    assert!(!is_virtual("Wi-Fi"));
    assert!(!is_virtual("Intel(R) Ethernet"));
}

#[test]
fn mbps_math_and_clamp() {
    // 1 MB in 1 s = 8 Mbps
    assert!((compute_mbps(1_000_000, 1.0) - 8.0).abs() < 0.01);
    assert_eq!(compute_mbps(0, 1.0), 0.0);
    assert_eq!(compute_mbps(u64::MAX, f32::INFINITY), 0.0);
    assert!(compute_mbps(1_000_000, 0.0) >= 0.0);
}

#[test]
fn first_collect_priming() {
    let mut c = NetworkCollector::new();
    let snap = c.collect();
    assert_eq!(snap.rx_mbps, 0.0);
    assert_eq!(snap.tx_mbps, 0.0);
    assert!(snap.total_rx_gib >= 0.0);
    let _ = crate::modules::network::latency_probe::probe_enabled();
}

#[test]
fn three_ticks_nonzero_baseline_session_and_rate() {
    let gib: u64 = 1_073_741_824;
    let base = 10 * gib;
    let mut prev = base;
    // Tick 1: +1_000_000 bytes in 1s -> 8 Mbps, session = 1_000_000.
    let (m1, s1) = rate_and_session(prev, base, base + 1_000_000, 1.0);
    assert!((m1 - 8.0).abs() < 0.05);
    assert_eq!(s1, 1_000_000);
    prev = base + 1_000_000;
    // Tick 2: +2_000_000 bytes in 1s -> 16 Mbps, session = 3_000_000 (not lifetime).
    let (m2, s2) = rate_and_session(prev, base, prev + 2_000_000, 1.0);
    assert!((m2 - 16.0).abs() < 0.05);
    assert_eq!(s2, 3_000_000);
    prev = base + 3_000_000;
    // Tick 3: idle -> 0 Mbps, session stays 3_000_000.
    let (m3, s3) = rate_and_session(prev, base, prev, 1.0);
    assert_eq!(m3, 0.0);
    assert_eq!(s3, 3_000_000);
}
#[test]
fn vpn_tunnel_interfaces_are_recognized() {
    assert!(is_vpn("TAP-Windows Adapter V9"));
    assert!(is_vpn("OpenVPN Wintun"));
    assert!(is_vpn("WireGuard Tunnel"));
    assert!(is_vpn("Tailscale"));
    assert!(is_vpn("ZeroTier One [abc]"));
    assert!(is_vpn("PPP adapter"));
    assert!(!is_vpn("Ethernet"));
    assert!(!is_vpn("Wi-Fi"));
    assert!(!is_vpn("Intel(R) Ethernet Connection I219-V"));
}

#[test]
fn vpn_adapter_traffic_is_excluded_from_aggregate_totals() {
    let eth = NetworkAdapterInfo {
        name: Arc::from("Ethernet"),
        is_vpn: false,
        rx_mbps: 10.0,
        tx_mbps: 5.0,
        total_rx_bytes: 100,
        total_tx_bytes: 50,
    };
    let vpn = NetworkAdapterInfo {
        name: Arc::from("WireGuard Tunnel"),
        is_vpn: true,
        rx_mbps: 10.0,
        tx_mbps: 5.0,
        total_rx_bytes: 100,
        total_tx_bytes: 50,
    };
    let adapters = [eth, vpn];
    assert_eq!(
        physical_rate_totals(&adapters),
        (10.0, 5.0),
        "the tunnel must not double the physical wire"
    );
    assert_eq!(
        physical_session_totals(&adapters, (1, 2)),
        (101, 52),
        "retired bytes are kept, VPN session bytes are not"
    );
}

#[test]
fn mid_session_hot_plug_single_baseline() {
    // Existing adapter accumulates session via its own baseline.
    let (rx_mbps, rx_session) = rate_and_session(1_000, 0, 2_000, 1.0);
    assert_eq!(rx_session, 2_000);
    assert!(rx_mbps > 0.0);
    // Hot-plugged adapter appears with baseline == now: zero rate/session.
    let (new_mbps, new_session) = rate_and_session(50_000_000, 50_000_000, 50_000_000, 1.0);
    assert_eq!(new_mbps, 0.0);
    assert_eq!(new_session, 0);
    // Total session is the sum, unaffected by the new adapter baseline.
    assert_eq!(rx_session + new_session, 2_000);
}

#[test]
fn steady_throughput_plateau() {
    let base = 5_000_000_000_u64;
    let step = 11_250_000_u64; // 90 Mbps at 1s.
    let mut prev = base;
    for i in 1..=4 {
        let now = prev + step;
        let (mbps, session) = rate_and_session(prev, base, now, 1.0);
        assert!((mbps - 90.0).abs() < 0.5, "tick {i} mbps {mbps}");
        assert_eq!(session, step * i as u64);
        prev = now;
    }
}

#[test]
fn adapter_list_refreshes_every_five_ticks() {
    assert!(should_refresh_adapter_list(5));
    assert!(should_refresh_adapter_list(10));
    assert!(!should_refresh_adapter_list(0));
    assert!(!should_refresh_adapter_list(1));
    assert!(!should_refresh_adapter_list(4));
}

/// Live session bytes from the current tick, mirroring `read_adapters` before retirement.
fn live_session(
    prev: &HashMap<Arc<str>, (u64, u64)>,
    baseline: &HashMap<Arc<str>, (u64, u64)>,
    live: &HashMap<Arc<str>, (u64, u64)>,
) -> (u64, u64) {
    let mut out = (0u64, 0u64);
    for name in live.keys() {
        if let (Some(p), Some(b)) = (prev.get(name), baseline.get(name)) {
            out.0 = out.0.saturating_add(p.0.saturating_sub(b.0));
            out.1 = out.1.saturating_add(p.1.saturating_sub(b.1));
        }
    }
    out
}

#[test]
fn adapter_unplug_keeps_session_bytes_monotonic() {
    let eth: Arc<str> = Arc::from("Ethernet");
    let usb: Arc<str> = Arc::from("USB Dock");
    let mut prev: HashMap<Arc<str>, (u64, u64)> = HashMap::new();
    let mut baseline: HashMap<Arc<str>, (u64, u64)> = HashMap::new();
    let mut live: HashMap<Arc<str>, (u64, u64)> = HashMap::new();
    prev.insert(eth.clone(), (1_000, 500));
    baseline.insert(eth.clone(), (200, 100));
    live.insert(eth.clone(), (1_000, 500));
    prev.insert(usb.clone(), (900, 300));
    baseline.insert(usb.clone(), (100, 50));
    live.insert(usb.clone(), (900, 300));
    let before = live_session(&prev, &baseline, &live);
    assert_eq!(before, (1_600, 650));
    live.remove(&usb);
    let retired = retired_session_bytes(&prev, &baseline, &live);
    assert_eq!(retired, (800, 250), "the unplugged dock keeps its session bytes");
    let (rx, tx) = live_session(&prev, &baseline, &live);
    assert_eq!((rx + retired.0, tx + retired.1), before, "session totals never shrink");
    live.clear();
    assert_eq!(
        retired_session_bytes(&prev, &baseline, &live),
        before,
        "every vanished adapter keeps its session bytes"
    );
}

#[test]
fn disabled_probe_masks_latency_fields() {
    assert_eq!(mask_probe(false, Some(20.0), Some(2.0), 5.0), (None, None, 0.0));
    assert_eq!(mask_probe(true, Some(20.0), Some(2.0), 5.0), (Some(20.0), Some(2.0), 5.0));
    assert_eq!(mask_probe(false, None, None, 0.0), (None, None, 0.0));
}
