//! GPU chart data preparation: Option gaps and scanner samples.

/// One row: age in seconds, VRAM percent, GPU engine percent.
pub type GpuRow = (f64, Option<f32>, Option<f32>);

/// Splits one Option series into ordered segments; missing samples stay gaps.
pub fn segments(rows: &[GpuRow], span_min: f64, engine: bool) -> Vec<Vec<[f64; 2]>> {
    let max_age = span_min * 60.0;
    let mut out: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut prev = false;
    for &(age, vram, gpu) in rows {
        if age > max_age {
            continue;
        }
        let x = -(age / 60.0).min(span_min);
        if let Some(v) = if engine { gpu } else { vram } {
            if !prev {
                out.push(Vec::new());
            }
            out.last_mut().unwrap().push([x, v.clamp(0.0, 100.0) as f64]);
            prev = true;
        } else {
            prev = false;
        }
    }
    out
}

/// Full ordered samples for the scanner; `None` rows remain as honest gaps.
pub fn series_points(rows: &[GpuRow], span_min: f64, engine: bool) -> Vec<(f64, Option<f32>)> {
    let max_age = span_min * 60.0;
    rows.iter()
        .filter(|(age, _, _)| *age <= max_age)
        .map(|(age, vram, gpu)| {
            let x = -(age / 60.0).min(span_min);
            let value = if engine { *gpu } else { *vram };
            (x, value)
        })
        .collect()
}

/// Header labels: stale PDH numbers are never presented as live values.
pub fn header_texts(
    stale: bool,
    vram: Option<f32>,
    engine: Option<f32>,
    has_vram: bool,
) -> (String, String) {
    if stale {
        return ("VRAM --".to_owned(), "GPU Engine --".to_owned());
    }
    let v = match vram {
        Some(v) if has_vram => format!("VRAM {v:.1}%"),
        _ => "VRAM --".to_owned(),
    };
    let g = engine.map_or_else(|| "GPU Engine --".to_owned(), |g| format!("GPU Engine {g:.1}%"));
    (v, g)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vram_is_kept_when_gpu_counters_are_missing() {
        let rows = [(0.0, Some(42.0), None)];
        assert!(segments(&rows, 1.0, true).is_empty());
        let vram = segments(&rows, 1.0, false);
        assert_eq!(vram.len(), 1);
        assert_eq!(vram[0], vec![[0.0, 42.0]]);
    }

    #[test]
    fn single_point_segments_keep_one_sample() {
        let rows = [(5.0, None, Some(75.0)), (4.0, None, None), (0.0, None, Some(60.0))];
        let segs = segments(&rows, 5.0, true);
        assert_eq!(segs.len(), 2);
        assert!(segs.iter().all(|s| s.len() == 1));
    }

    #[test]
    fn scanner_points_keep_none_rows() {
        let rows = [(2.0, None, None), (1.0, Some(10.0), Some(20.0))];
        let points = series_points(&rows, 1.0, true);
        assert_eq!(points, vec![(-0.03333333333333333, None), (-0.016666666666666666, Some(20.0))]);
    }
}
