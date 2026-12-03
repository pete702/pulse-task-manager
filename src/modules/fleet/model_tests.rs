//! Fleet model identity and constant tests.
use std::sync::Arc;

use super::model::{FleetCoverage, FleetKey, OutlierKind};

fn key(path: &str, name: &str, user: Option<&str>) -> FleetKey {
    FleetKey {
        exe_path: Some(Arc::from(path)),
        name_lower: Arc::from(name),
        user: user.map(Arc::from),
    }
}

#[test]
fn fleet_key_identity_includes_path_name_and_user() {
    let base = key(r"c:\games\game.exe", "game", Some("player"));
    assert_eq!(base, key(r"c:\games\game.exe", "game", Some("player")));
    assert_ne!(base, key(r"c:\games\other.exe", "game", Some("player")));
    assert_ne!(base, key(r"c:\games\game.exe", "other", Some("player")));
    assert_ne!(base, key(r"c:\games\game.exe", "game", None));
}

#[test]
fn coverage_default_is_all_unknown() {
    let c = FleetCoverage::default();
    assert_eq!(
        (c.cpu_measured, c.ram_measured, c.disk_measured, c.gpu_measured, c.total),
        (0, 0, 0, 0, 0)
    );
}

#[test]
fn outlier_kinds_are_distinct() {
    let all = [
        OutlierKind::Leak,
        OutlierKind::Growth,
        OutlierKind::Ram,
        OutlierKind::Cpu,
        OutlierKind::Disk,
    ];
    for (i, a) in all.iter().enumerate() {
        for b in all.iter().skip(i + 1) {
            assert_ne!(a, b);
        }
    }
}
