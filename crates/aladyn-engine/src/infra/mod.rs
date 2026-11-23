//! ARCcC Pillar 1 - Engine Infrastructure
//! Copy-on-Write (COW) shared pixel buffers and runtime telemetry counters.
//! Law 6: Measure before claiming. Law 12: Memory proportional to what was painted.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::OnceLock;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::wasm_bindgen;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = performance, js_name = now)]
    fn performance_now_ms() -> f64;
}

#[cfg(target_arch = "wasm32")]
fn monotonic_now_ms() -> f64 {
    performance_now_ms()
}

#[cfg(not(target_arch = "wasm32"))]
fn monotonic_now_ms() -> f64 {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    ORIGIN.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug)]
pub struct CowBuffer {
    data: Arc<Vec<u8>>,
}

impl CowBuffer {
    pub fn new(len: usize) -> Self {
        Self {
            data: Arc::new(vec![0u8; len]),
        }
    }

    pub fn from_slice(slice: &[u8]) -> Self {
        Self {
            data: Arc::new(slice.to_vec()),
        }
    }

    pub fn clone_cow(&self) -> Self {
        Self {
            data: Arc::clone(&self.data),
        }
    }

    #[inline(always)]
    pub fn view(&self) -> &[u8] {
        &self.data
    }

    #[inline(always)]
    pub fn ensure_unique(&mut self) -> &mut [u8] {
        if Arc::strong_count(&self.data) > 1 {
            EngineTelemetryCollector::record_cow_detachment();
        }
        Arc::make_mut(&mut self.data).as_mut_slice()
    }

    #[inline(always)]
    pub fn ref_count(&self) -> usize {
        Arc::strong_count(&self.data)
    }

    #[inline(always)]
    pub fn len(&self) -> usize {
        self.data.len()
    }

    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineTelemetrySnapshot {
    pub total_strokes: u64,
    pub total_dabs: u64,
    pub last_stroke_ms: f64,
    pub avg_ms_per_dab: f64,
    pub last_compositing_ms: f64,
    pub cow_detachments: u64,
    pub active_tiles_count: usize,
    #[serde(rename = "allocatedMemoryKiB")]
    pub allocated_memory_kib: f64,
    pub canvas_pixel_hash: String,
}

pub struct EngineTelemetryCollector;

static TOTAL_STROKES: AtomicU64 = AtomicU64::new(0);
static TOTAL_DABS: AtomicU64 = AtomicU64::new(0);
static LAST_STROKE_NANOS: AtomicU64 = AtomicU64::new(0);
static AVG_NANOS_PER_DAB: AtomicU64 = AtomicU64::new(0);
static LAST_COMPOSITING_NANOS: AtomicU64 = AtomicU64::new(0);
static COW_DETACHMENTS: AtomicU64 = AtomicU64::new(0);
static ACTIVE_TILES_COUNT: AtomicUsize = AtomicUsize::new(0);
static ALLOCATED_BYTES: AtomicUsize = AtomicUsize::new(0);

impl EngineTelemetryCollector {
    /// Monotonic millisecond clock shared by Rust host builds and the browser/WASM runtime.
    /// WASM delegates to performance.now(); native builds use std::time::Instant.
    #[inline]
    pub fn now_ms() -> f64 {
        monotonic_now_ms()
    }

    #[inline]
    pub fn elapsed_ms_since(started_at_ms: f64) -> f64 {
        (Self::now_ms() - started_at_ms).max(0.0)
    }

    pub fn record_stroke(dabs_count: u64, duration_ms: f64) {
        TOTAL_STROKES.fetch_add(1, Ordering::Relaxed);
        TOTAL_DABS.fetch_add(dabs_count, Ordering::Relaxed);
        let stroke_nanos = (duration_ms.max(0.0) * 1_000_000.0).round() as u64;
        LAST_STROKE_NANOS.store(stroke_nanos, Ordering::Relaxed);
        let avg_nanos = if dabs_count > 0 {
            stroke_nanos / dabs_count
        } else {
            0
        };
        AVG_NANOS_PER_DAB.store(avg_nanos, Ordering::Relaxed);
    }

    pub fn record_compositing(duration_ms: f64) {
        let compositing_nanos = (duration_ms.max(0.0) * 1_000_000.0).round() as u64;
        LAST_COMPOSITING_NANOS.store(compositing_nanos, Ordering::Relaxed);
    }

    pub fn record_cow_detachment() {
        COW_DETACHMENTS.fetch_add(1, Ordering::Relaxed);
    }

    pub fn update_tile_memory(active_tiles: usize, bytes_allocated: usize) {
        ACTIVE_TILES_COUNT.store(active_tiles, Ordering::Relaxed);
        ALLOCATED_BYTES.store(bytes_allocated, Ordering::Relaxed);
    }

    pub fn snapshot(pixel_hash: &str) -> EngineTelemetrySnapshot {
        let total_strokes = TOTAL_STROKES.load(Ordering::Relaxed);
        let total_dabs = TOTAL_DABS.load(Ordering::Relaxed);
        let last_stroke_ms = (LAST_STROKE_NANOS.load(Ordering::Relaxed) as f64) / 1_000_000.0;
        let avg_ms_per_dab = (AVG_NANOS_PER_DAB.load(Ordering::Relaxed) as f64) / 1_000_000.0;
        let last_compositing_ms =
            (LAST_COMPOSITING_NANOS.load(Ordering::Relaxed) as f64) / 1_000_000.0;
        let cow_detachments = COW_DETACHMENTS.load(Ordering::Relaxed);
        let active_tiles_count = ACTIVE_TILES_COUNT.load(Ordering::Relaxed);
        let allocated_memory_kib = (ALLOCATED_BYTES.load(Ordering::Relaxed) as f64) / 1024.0;

        EngineTelemetrySnapshot {
            total_strokes,
            total_dabs,
            last_stroke_ms,
            avg_ms_per_dab,
            last_compositing_ms,
            cow_detachments,
            active_tiles_count,
            allocated_memory_kib,
            canvas_pixel_hash: pixel_hash.to_string(),
        }
    }

    pub fn reset() {
        TOTAL_STROKES.store(0, Ordering::Relaxed);
        TOTAL_DABS.store(0, Ordering::Relaxed);
        LAST_STROKE_NANOS.store(0, Ordering::Relaxed);
        AVG_NANOS_PER_DAB.store(0, Ordering::Relaxed);
        LAST_COMPOSITING_NANOS.store(0, Ordering::Relaxed);
        COW_DETACHMENTS.store(0, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telemetry_snapshot_serializes_the_bridge_contract_in_camel_case() {
        let snapshot = EngineTelemetrySnapshot {
            total_strokes: 11,
            total_dabs: 120,
            last_stroke_ms: 2.125,
            avg_ms_per_dab: 0.017708,
            last_compositing_ms: 0.3125,
            cow_detachments: 3,
            active_tiles_count: 7,
            allocated_memory_kib: 448.0,
            canvas_pixel_hash: "04875c77".to_string(),
        };

        let value = serde_json::to_value(snapshot).expect("telemetry snapshot must serialize");
        let object = value.as_object().expect("telemetry JSON must be an object");
        let expected_keys = [
            "totalStrokes",
            "totalDabs",
            "lastStrokeMs",
            "avgMsPerDab",
            "lastCompositingMs",
            "cowDetachments",
            "activeTilesCount",
            "allocatedMemoryKiB",
            "canvasPixelHash",
        ];

        assert_eq!(object.len(), expected_keys.len());
        for key in expected_keys {
            assert!(
                object.contains_key(key),
                "missing public telemetry field: {key}"
            );
        }
        assert!(!object.contains_key("last_stroke_ms"));
        assert!(!object.contains_key("canvas_pixel_hash"));
        assert_eq!(
            object.get("canvasPixelHash").and_then(|v| v.as_str()),
            Some("04875c77")
        );
    }

    #[test]
    fn monotonic_clock_never_moves_backwards() {
        let first = EngineTelemetryCollector::now_ms();
        let second = EngineTelemetryCollector::now_ms();
        assert!(second >= first);
    }
}
