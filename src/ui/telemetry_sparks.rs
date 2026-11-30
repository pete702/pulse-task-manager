//! One shared 60-sample sparkline cache, rebuilt at most once per snapshot id.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};

use crate::modules::cpu::history::CpuHistory;
use crate::modules::memory::history::MemoryHistory;
use crate::modules::network::history::NetworkHistory;
use crate::modules::storage::history::StorageHistory;

/// Sparkline window length used by the sidebar and KPI cards.
pub const SPARK_SAMPLES: usize = 60;

/// Every series exposed by the shared cache.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SparkKind {
    MemoryRam,
    MemorySwap,
    MemoryCommit,
    CpuTotal,
    CpuHottest,
    StorageRw,
    NetworkRw,
    GpuEngine,
    GpuVram,
}

impl SparkKind {
    const COUNT: usize = 9;

    fn index(self) -> usize {
        match self {
            SparkKind::MemoryRam => 0,
            SparkKind::MemorySwap => 1,
            SparkKind::MemoryCommit => 2,
            SparkKind::CpuTotal => 3,
            SparkKind::CpuHottest => 4,
            SparkKind::StorageRw => 5,
            SparkKind::NetworkRw => 6,
            SparkKind::GpuEngine => 7,
            SparkKind::GpuVram => 8,
        }
    }
}

#[derive(Default)]
struct TelemetrySparks {
    snapshot_id: Option<u64>,
    series: [Option<Arc<[Option<f32>]>>; SparkKind::COUNT],
}

impl TelemetrySparks {
    fn refresh(
        &mut self,
        snapshot_id: u64,
        cpu: &CpuHistory,
        mem: &MemoryHistory,
        storage: &mut StorageHistory,
        network: &mut NetworkHistory,
    ) {
        if self.snapshot_id == Some(snapshot_id) {
            return;
        }
        let mut slots: [Option<Arc<[Option<f32>]>>; SparkKind::COUNT] = Default::default();
        slots[SparkKind::MemoryRam.index()] = Some(tail_queue(&mem.ram_points));
        slots[SparkKind::MemorySwap.index()] = Some(tail_queue(&mem.swap_points));
        slots[SparkKind::MemoryCommit.index()] = Some(tail_queue(&mem.commit_points));
        slots[SparkKind::CpuTotal.index()] = Some(tail_queue(&cpu.total_points));
        slots[SparkKind::CpuHottest.index()] = Some(tail_queue(&cpu.hottest_points));
        let (read, write) = storage.series_points_scoped(None, SPARK_SAMPLES);
        slots[SparkKind::StorageRw.index()] = Some(combined_tail(&read, &write));
        let (rx, tx) = network.traffic_series_scoped(None, SPARK_SAMPLES);
        slots[SparkKind::NetworkRw.index()] = Some(combined_tail(&rx, &tx));
        slots[SparkKind::GpuEngine.index()] = Some(Arc::from(
            crate::ui::system_gpu_tab::system_gpu_chart::recent_gpu_series(SPARK_SAMPLES),
        ));
        slots[SparkKind::GpuVram.index()] = Some(Arc::from(
            crate::ui::system_gpu_tab::system_gpu_chart::recent_vram_series(SPARK_SAMPLES),
        ));
        self.snapshot_id = Some(snapshot_id);
        self.series = slots;
    }

    fn get(&self, kind: SparkKind) -> Arc<[Option<f32>]> {
        self.series[kind.index()].clone().unwrap_or_else(empty)
    }
}

static CACHE: OnceLock<Mutex<TelemetrySparks>> = OnceLock::new();

fn cache() -> &'static Mutex<TelemetrySparks> {
    CACHE.get_or_init(|| Mutex::new(TelemetrySparks::default()))
}

fn empty() -> Arc<[Option<f32>]> {
    static EMPTY: OnceLock<Arc<[Option<f32>]>> = OnceLock::new();
    Arc::clone(EMPTY.get_or_init(|| Arc::from([])))
}

/// Rebuilds the shared cache only when the telemetry snapshot id advances.
pub fn refresh(
    snapshot_id: u64,
    cpu: &CpuHistory,
    mem: &MemoryHistory,
    storage: &mut StorageHistory,
    network: &mut NetworkHistory,
) {
    cache().lock().unwrap_or_else(|e| e.into_inner()).refresh(
        snapshot_id,
        cpu,
        mem,
        storage,
        network,
    );
}

/// Returns the cached series for one metric. Empty until the first refresh.
pub fn get(kind: SparkKind) -> Arc<[Option<f32>]> {
    cache().lock().unwrap_or_else(|e| e.into_inner()).get(kind)
}

fn tail_queue(points: &VecDeque<f32>) -> Arc<[Option<f32>]> {
    let mut out: Vec<Option<f32>> =
        points.iter().rev().take(SPARK_SAMPLES).map(|&v| Some(v)).collect();
    out.reverse();
    Arc::from(out)
}

fn combined_tail(a: &[[f64; 2]], b: &[[f64; 2]]) -> Arc<[Option<f32>]> {
    let pairs = a.iter().rev().take(SPARK_SAMPLES).zip(b.iter().rev().take(SPARK_SAMPLES));
    let out: Vec<Option<f32>> = pairs.rev().map(|(x, y)| Some((x[1] + y[1]) as f32)).collect();
    Arc::from(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn histories() -> (CpuHistory, MemoryHistory, StorageHistory, NetworkHistory) {
        let mut cpu = CpuHistory::new();
        cpu.total_points.push_back(10.0);
        cpu.hottest_points.push_back(20.0);
        let mut mem = MemoryHistory::new();
        mem.ram_points.push_back(50.0);
        let mut storage = StorageHistory::new();
        storage.push(0.0, 1.0, 2.0);
        let mut network = NetworkHistory::new();
        network.push(0.0, 3.0, 4.0, None, None);
        (cpu, mem, storage, network)
    }

    #[test]
    fn tail_queue_is_bounded_and_ordered() {
        let mut d = VecDeque::new();
        for i in 0..80 {
            d.push_back(i as f32);
        }
        let tail = tail_queue(&d);
        assert_eq!(tail.len(), SPARK_SAMPLES);
        assert_eq!(tail[0], Some(20.0));
        assert_eq!(tail[SPARK_SAMPLES - 1], Some(79.0));
        assert!(tail.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn combined_tail_sums_rates() {
        let xy: Vec<[f64; 2]> = (0..80).map(|i| [0.0, i as f64]).collect();
        let summed = combined_tail(&xy, &xy);
        assert_eq!(summed.len(), SPARK_SAMPLES);
        assert_eq!(summed[0], Some(40.0));
        assert_eq!(summed[SPARK_SAMPLES - 1], Some(158.0));
    }

    #[test]
    fn same_snapshot_reuses_the_arc_slices() {
        let mut sparks = TelemetrySparks::default();
        let (cpu, mut mem, mut storage, mut network) = histories();
        sparks.refresh(7, &cpu, &mem, &mut storage, &mut network);
        let first = sparks.get(SparkKind::MemoryRam);
        assert_eq!(first.as_ref(), &[Some(50.0)]);
        mem.ram_points.push_back(51.0);
        sparks.refresh(7, &cpu, &mem, &mut storage, &mut network);
        let same = sparks.get(SparkKind::MemoryRam);
        assert!(Arc::ptr_eq(&first, &same), "same snapshot must not rebuild");
        sparks.refresh(8, &cpu, &mem, &mut storage, &mut network);
        let next = sparks.get(SparkKind::MemoryRam);
        assert!(!Arc::ptr_eq(&first, &next), "a new snapshot rebuilds");
        assert_eq!(next.as_ref(), &[Some(50.0), Some(51.0)]);
    }
}
