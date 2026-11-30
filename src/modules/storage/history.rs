//! Storage throughput history split from model for the 280-line guard.
//! Minutes-ago coordinates with LTTB downsampling to 920 points.
//! Per-disk series mirror NetworkHistory::per_adapter for chart scope.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use crate::core::downsampling::lttb_downsample;
use crate::core::ring_history::{contiguous_before, is_newer, window_bounds, HISTORY_CAPACITY};

type SeriesCache = (Option<u32>, u64, usize, Arc<Vec<[f64; 2]>>, Arc<Vec<[f64; 2]>>);
type SeriesPair = (Arc<Vec<[f64; 2]>>, Arc<Vec<[f64; 2]>>);
type DiskSample = (f64, f32, f32);
const GAP_SECS: f64 = 4.5;

fn san_f32(v: f32) -> f32 {
    if v.is_finite() {
        v.max(0.0)
    } else {
        0.0
    }
}

fn push_gap_anchored(pts: &mut Vec<[f64; 2]>, x: f64, y: f64) {
    if let Some(&[px, _]) = pts.last() {
        if x - px > 4.5 / 60.0 {
            pts.extend([[px + 0.01, 0.0], [x - 0.01, 0.0]]);
        }
    }
    pts.push([x, y]);
}

#[derive(Clone, Debug, Default)]
pub struct StorageHistory {
    samples: VecDeque<DiskSample>,
    per_disk: HashMap<u32, VecDeque<DiskSample>>,
    per_disk_order: VecDeque<u32>,
    revision: u64,
    cached: [Option<SeriesCache>; 2],
}

impl StorageHistory {
    #[cfg(test)]
    pub fn new() -> Self {
        Self::default()
    }
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.samples.len()
    }
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }
    pub fn push(&mut self, timestamp: f64, read_mb_s: f32, write_mb_s: f32) {
        if !timestamp.is_finite() || timestamp < 0.0 {
            return;
        }
        if !is_newer(self.samples.back().map(|s| s.0), timestamp) {
            return;
        }
        let read = san_f32(read_mb_s);
        let write = san_f32(write_mb_s);
        if self.samples.len() == HISTORY_CAPACITY {
            self.samples.pop_front();
        }
        self.samples.push_back((timestamp, read, write));
        self.revision = self.revision.wrapping_add(1);
        self.cached = [None, None];
    }
    pub fn push_disk(&mut self, disk: u32, timestamp: f64, read_mb_s: f32, write_mb_s: f32) {
        if !timestamp.is_finite() || timestamp < 0.0 {
            return;
        }
        if !self.per_disk.contains_key(&disk) {
            crate::util::insert_capped_fifo(
                &mut self.per_disk,
                &mut self.per_disk_order,
                32,
                disk,
                VecDeque::new(),
            );
        }
        let Some(entry) = self.per_disk.get_mut(&disk) else { return };
        if !is_newer(entry.back().map(|s| s.0), timestamp) {
            return;
        }
        let read = san_f32(read_mb_s);
        let write = san_f32(write_mb_s);
        if entry.len() == HISTORY_CAPACITY {
            entry.pop_front();
        }
        entry.push_back((timestamp, read, write));
        self.revision = self.revision.wrapping_add(1);
        self.cached = [None, None];
    }
    #[cfg(test)]
    #[allow(clippy::type_complexity)]
    pub fn series_points(
        &mut self,
        window_secs: usize,
    ) -> (Arc<Vec<[f64; 2]>>, Arc<Vec<[f64; 2]>>) {
        self.series_points_scoped(None, window_secs)
    }
    /// Two slots keep the sidebar sparkline (60 s) and the tab chart (300/900 s)
    /// from invalidating each other on every frame.
    fn cached_hit(&self, disk: Option<u32>, window_secs: usize) -> Option<SeriesPair> {
        self.cached.iter().flatten().find_map(|(d, rev, win, r, w)| {
            (*rev == self.revision && *win == window_secs && *d == disk)
                .then(|| (Arc::clone(r), Arc::clone(w)))
        })
    }
    fn cache_store(&mut self, entry: SeriesCache) {
        self.cached[1] = self.cached[0].take();
        self.cached[0] = Some(entry);
    }
    #[allow(clippy::type_complexity)]
    pub fn series_points_scoped(
        &mut self,
        disk: Option<u32>,
        window_secs: usize,
    ) -> (Arc<Vec<[f64; 2]>>, Arc<Vec<[f64; 2]>>) {
        if let Some(hit) = self.cached_hit(disk, window_secs) {
            return hit;
        }
        let (read, write) = self.build_series_scoped(disk, window_secs);
        let out = (Arc::new(read), Arc::new(write));
        self.cache_store((
            disk,
            self.revision,
            window_secs,
            Arc::clone(&out.0),
            Arc::clone(&out.1),
        ));
        out
    }
    #[cfg(test)]
    pub fn window_peak_scoped(&self, disk: Option<u32>, window_secs: usize) -> f64 {
        let samples = match disk {
            Some(d) => match self.per_disk.get(&d) {
                Some(s) => s,
                None => return 0.0,
            },
            None => &self.samples,
        };
        let Some(latest) = samples.back().map(|s| s.0) else { return 0.0 };
        let win = window_secs as f64;
        let timestamps: VecDeque<f64> = samples.iter().map(|s| s.0).collect();
        let (start, _) = window_bounds(samples.len(), latest, &timestamps, win);
        samples
            .iter()
            .skip(start)
            .fold(0.0_f64, |acc, s| acc.max(san_f32(s.1).max(san_f32(s.2)) as f64))
    }
    fn build_series_scoped(
        &self,
        disk: Option<u32>,
        window_secs: usize,
    ) -> (Vec<[f64; 2]>, Vec<[f64; 2]>) {
        let samples = match disk {
            Some(d) => match self.per_disk.get(&d) {
                Some(s) => s,
                None => return (Vec::new(), Vec::new()),
            },
            None => &self.samples,
        };
        if samples.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let latest = samples.back().map(|s| s.0).unwrap_or(0.0);
        let win = window_secs as f64;
        let window_min = win / 60.0;
        let timestamps: VecDeque<f64> = samples.iter().map(|s| s.0).collect();
        let (start_idx, _) = window_bounds(samples.len(), latest, &timestamps, win);
        let mut read = Vec::new();
        let mut write = Vec::new();
        for s in samples.iter().skip(start_idx) {
            let x = -(latest - s.0) / 60.0;
            push_gap_anchored(&mut read, x, san_f32(s.1) as f64);
            push_gap_anchored(&mut write, x, san_f32(s.2) as f64);
        }
        let bridged = start_idx > 0
            && !read.is_empty()
            && read[0][0] > -window_min
            && contiguous_before(&timestamps, start_idx, GAP_SECS);
        if bridged {
            let prev = samples[start_idx - 1];
            read.insert(0, [-window_min, san_f32(prev.1) as f64]);
            write.insert(0, [-window_min, san_f32(prev.2) as f64]);
        } else if read.len() == 1 {
            let ry = read[0][1];
            let wy = write[0][1];
            read.insert(0, [-0.001, ry]);
            write.insert(0, [-0.001, wy]);
        }
        (lttb_downsample(&read, 920), lttb_downsample(&write, 920))
    }
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
