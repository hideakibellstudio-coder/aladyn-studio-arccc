//! Isolated Heightfield representation benchmark.
//! This example does not modify or call the production paint path.
//! It measures allocator-requested bytes, scalar CPU traversal, COW retention,
//! and binary16 quantization using deterministic synthetic tiles.

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
use std::hint::black_box;
use std::mem::size_of;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

const TILE_SIZE: usize = 128;
const TILE_PIXELS: usize = TILE_SIZE * TILE_SIZE;
const TILE_RGBA_BYTES: usize = TILE_PIXELS * 4;
const HISTORY_VERSIONS: usize = 50;
const BENCH_SAMPLES: usize = 7;

struct Meter;
static LIVE_BYTES: AtomicIsize = AtomicIsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            LIVE_BYTES.fetch_add(layout.size() as isize, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE_BYTES.fetch_sub(layout.size() as isize, Ordering::Relaxed);
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, old: Layout, new_size: usize) -> *mut u8 {
        let next = System.realloc(ptr, old, new_size);
        if !next.is_null() {
            LIVE_BYTES.fetch_add(new_size as isize - old.size() as isize, Ordering::Relaxed);
        }
        next
    }
}

#[global_allocator]
static ALLOCATOR: Meter = Meter;

fn live_bytes() -> isize {
    LIVE_BYTES.load(Ordering::Relaxed)
}

trait HeightSample: Copy + Default + Send + Sync + 'static {
    const LABEL: &'static str;
    fn encode(value: f32) -> Self;
    fn decode(self) -> f32;
}

impl HeightSample for f32 {
    const LABEL: &'static str = "f32";

    #[inline]
    fn encode(value: f32) -> Self {
        value
    }

    #[inline]
    fn decode(self) -> f32 {
        self
    }
}

impl HeightSample for u16 {
    const LABEL: &'static str = "f16-bits";

    #[inline]
    fn encode(value: f32) -> Self {
        f32_to_f16(value)
    }

    #[inline]
    fn decode(self) -> f32 {
        f16_to_f32(self)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Pixel<T> {
    rgba: [u8; 4],
    height: T,
}

struct Soa<T> {
    colors: HashMap<u32, Vec<u8>>,
    heights: HashMap<u32, Vec<T>>,
}

struct Aos<T> {
    tiles: HashMap<u32, Vec<Pixel<T>>>,
}

fn source_height(tile: usize, pixel: usize) -> f32 {
    let mixed = (tile.wrapping_mul(7919) + pixel.wrapping_mul(37) + 17) % 1009;
    mixed as f32 / 1008.0
}

fn source_color(tile: usize, pixel: usize) -> [u8; 4] {
    [
        ((pixel * 13 + tile * 17) & 0xff) as u8,
        ((pixel * 7 + tile * 29) & 0xff) as u8,
        ((pixel * 3 + tile * 11) & 0xff) as u8,
        (96 + ((pixel + tile) % 160)) as u8,
    ]
}

fn build_soa<T: HeightSample>(tile_count: usize) -> Soa<T> {
    let mut colors = HashMap::with_capacity(tile_count);
    let mut heights = HashMap::with_capacity(tile_count);

    for tile in 0..tile_count {
        let mut rgba = Vec::with_capacity(TILE_RGBA_BYTES);
        let mut height = Vec::with_capacity(TILE_PIXELS);
        for pixel in 0..TILE_PIXELS {
            rgba.extend_from_slice(&source_color(tile, pixel));
            height.push(T::encode(source_height(tile, pixel)));
        }
        colors.insert(tile as u32, rgba);
        heights.insert(tile as u32, height);
    }

    Soa { colors, heights }
}

fn build_aos<T: HeightSample>(tile_count: usize) -> Aos<T> {
    let mut tiles = HashMap::with_capacity(tile_count);

    for tile in 0..tile_count {
        let mut pixels = Vec::with_capacity(TILE_PIXELS);
        for pixel in 0..TILE_PIXELS {
            pixels.push(Pixel {
                rgba: source_color(tile, pixel),
                height: T::encode(source_height(tile, pixel)),
            });
        }
        tiles.insert(tile as u32, pixels);
    }

    Aos { tiles }
}

fn report_alloc<T>(label: &str, build: impl FnOnce() -> T) {
    let before = live_bytes();
    let value = build();
    let delta = live_bytes() - before;
    println!("{label}: {delta} bytes ({:.2} KiB)", delta as f64 / 1024.0);
    black_box(&value);
    drop(value);
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

fn benchmark_ms(mut operation: impl FnMut() -> f64) -> f64 {
    let mut samples = Vec::with_capacity(BENCH_SAMPLES);
    for _ in 0..BENCH_SAMPLES {
        let start = Instant::now();
        black_box(operation());
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    median(samples)
}

#[inline]
fn height_at<T: HeightSample>(value: T) -> f32 {
    value.decode()
}

fn scan_soa<T: HeightSample>(data: &Soa<T>) -> f64 {
    let mut sum = 0.0f64;
    for (tile_id, heights) in &data.heights {
        let colors = &data.colors[tile_id];
        for y in 1..(TILE_SIZE - 1) {
            for x in 1..(TILE_SIZE - 1) {
                let index = y * TILE_SIZE + x;
                let center = height_at(heights[index]);
                let dx = height_at(heights[index + 1]) - height_at(heights[index - 1]);
                let dy =
                    height_at(heights[index + TILE_SIZE]) - height_at(heights[index - TILE_SIZE]);
                let alpha = colors[index * 4 + 3] as f32 * (1.0 / 255.0);
                sum += ((center + (dx + dy) * 0.125) * alpha) as f64;
            }
        }
    }
    black_box(sum)
}

fn scan_aos<T: HeightSample>(data: &Aos<T>) -> f64 {
    let mut sum = 0.0f64;
    for pixels in data.tiles.values() {
        for y in 1..(TILE_SIZE - 1) {
            for x in 1..(TILE_SIZE - 1) {
                let index = y * TILE_SIZE + x;
                let center = height_at(pixels[index].height);
                let dx = height_at(pixels[index + 1].height) - height_at(pixels[index - 1].height);
                let dy = height_at(pixels[index + TILE_SIZE].height)
                    - height_at(pixels[index - TILE_SIZE].height);
                let alpha = pixels[index].rgba[3] as f32 * (1.0 / 255.0);
                sum += ((center + (dx + dy) * 0.125) * alpha) as f64;
            }
        }
    }
    black_box(sum)
}

fn run_cpu_bench<T: HeightSample>(tile_count: usize) {
    let soa = build_soa::<T>(tile_count);
    let aos = build_aos::<T>(tile_count);
    let soa_ms = benchmark_ms(|| scan_soa(&soa));
    let aos_ms = benchmark_ms(|| scan_aos(&aos));
    println!(
        "CPU scan, {tile_count} tiles, {}: SoA median={soa_ms:.3} ms; AoS median={aos_ms:.3} ms; AoS/SoA={:.3}x",
        T::LABEL,
        aos_ms / soa_ms
    );
    black_box((scan_soa(&soa), scan_aos(&aos)));
}

fn report_memory_matrix() {
    println!("\n=== MEMORY: COMPLETE COLOR + HEIGHT TILE SET ===");
    for tile_count in [1usize, 4, 16, 64, 256] {
        println!("-- {tile_count} active tile(s) --");
        report_alloc("SoA f16 sidecar", || build_soa::<u16>(tile_count));
        report_alloc("AoS RGBA8+f16", || build_aos::<u16>(tile_count));
        report_alloc("SoA f32 sidecar", || build_soa::<f32>(tile_count));
        report_alloc("AoS RGBA8+f32", || build_aos::<f32>(tile_count));
    }
}

fn report_map_layout<T: HeightSample>(tile_count: usize) {
    let label = T::LABEL;
    report_alloc(
        &format!("{label} inline HashMap value [{tile_count} tiles]"),
        || {
            let mut map: HashMap<u32, [T; TILE_PIXELS]> = HashMap::with_capacity(tile_count);
            for tile in 0..tile_count {
                map.insert(tile as u32, [T::encode(0.25); TILE_PIXELS]);
            }
            map
        },
    );
    report_alloc(&format!("{label} boxed tile [{tile_count} tiles]"), || {
        let mut map: HashMap<u32, Box<[T; TILE_PIXELS]>> = HashMap::with_capacity(tile_count);
        for tile in 0..tile_count {
            map.insert(tile as u32, Box::new([T::encode(0.25); TILE_PIXELS]));
        }
        map
    });
    report_alloc(&format!("{label} Vec tile [{tile_count} tiles]"), || {
        let mut map: HashMap<u32, Vec<T>> = HashMap::with_capacity(tile_count);
        for tile in 0..tile_count {
            map.insert(tile as u32, vec![T::encode(0.25); TILE_PIXELS]);
        }
        map
    });
    report_alloc(
        &format!("{label} Arc<Vec> tile [{tile_count} tiles]"),
        || {
            let mut map: HashMap<u32, Arc<Vec<T>>> = HashMap::with_capacity(tile_count);
            for tile in 0..tile_count {
                map.insert(tile as u32, Arc::new(vec![T::encode(0.25); TILE_PIXELS]));
            }
            map
        },
    );
}

fn report_map_layout_matrix() {
    println!("\n=== MEMORY: INLINE VS INDIRECT TILE VALUES ===");
    for tile_count in [1usize, 4, 16, 64, 256] {
        println!("-- {tile_count} active tile(s) --");
        report_map_layout::<u16>(tile_count);
        report_map_layout::<f32>(tile_count);
    }
}

#[derive(Clone)]
struct SoaCow<T> {
    colors: HashMap<u32, Arc<Vec<u8>>>,
    heights: HashMap<u32, Arc<Vec<T>>>,
}

#[derive(Clone)]
struct AosCow<T> {
    tiles: HashMap<u32, Arc<Vec<Pixel<T>>>>,
}

fn build_soa_cow<T: HeightSample>(tile_count: usize) -> SoaCow<T> {
    let data = build_soa::<T>(tile_count);
    SoaCow {
        colors: data
            .colors
            .into_iter()
            .map(|(key, value)| (key, Arc::new(value)))
            .collect(),
        heights: data
            .heights
            .into_iter()
            .map(|(key, value)| (key, Arc::new(value)))
            .collect(),
    }
}

fn build_aos_cow<T: HeightSample>(tile_count: usize) -> AosCow<T> {
    let data = build_aos::<T>(tile_count);
    AosCow {
        tiles: data
            .tiles
            .into_iter()
            .map(|(key, value)| (key, Arc::new(value)))
            .collect(),
    }
}

fn cow_soa_once<T: HeightSample>(tile_count: usize) -> (isize, f64) {
    let mut current = build_soa_cow::<T>(tile_count);
    let before = live_bytes();
    let start = Instant::now();
    let mut history = Vec::with_capacity(HISTORY_VERSIONS);

    for version in 0..HISTORY_VERSIONS {
        history.push(current.clone());
        let tile = (version % tile_count) as u32;
        let pixel = (version * 313) % TILE_PIXELS;
        let plane = Arc::make_mut(current.heights.get_mut(&tile).unwrap());
        plane[pixel] = T::encode(0.25 + (version as f32 * 0.001));
    }

    let elapsed = start.elapsed().as_secs_f64() * 1000.0;
    let delta = live_bytes() - before;
    black_box((&history, &current, &current.colors));
    (delta, elapsed)
}

fn cow_soa_trial<T: HeightSample>(tile_count: usize) {
    let mut elapsed_samples = Vec::with_capacity(BENCH_SAMPLES);
    let mut delta = 0isize;
    for _ in 0..BENCH_SAMPLES {
        let sample = cow_soa_once::<T>(tile_count);
        delta = sample.0;
        elapsed_samples.push(sample.1);
    }
    let median_ms = median(elapsed_samples);
    println!(
        "COW SoA {}, {tile_count} tiles, {HISTORY_VERSIONS} versions: +{delta} bytes ({:.2} KiB); median clone+detach={median_ms:.3} ms over {BENCH_SAMPLES} runs",
        T::LABEL,
        delta as f64 / 1024.0
    );
}

fn cow_aos_once<T: HeightSample>(tile_count: usize) -> (isize, f64) {
    let mut current = build_aos_cow::<T>(tile_count);
    let before = live_bytes();
    let start = Instant::now();
    let mut history = Vec::with_capacity(HISTORY_VERSIONS);

    for version in 0..HISTORY_VERSIONS {
        history.push(current.clone());
        let tile = (version % tile_count) as u32;
        let pixel = (version * 313) % TILE_PIXELS;
        let pixels = Arc::make_mut(current.tiles.get_mut(&tile).unwrap());
        pixels[pixel].height = T::encode(0.25 + (version as f32 * 0.001));
    }

    let elapsed = start.elapsed().as_secs_f64() * 1000.0;
    let delta = live_bytes() - before;
    black_box((&history, &current));
    (delta, elapsed)
}

fn cow_aos_trial<T: HeightSample>(tile_count: usize) {
    let mut elapsed_samples = Vec::with_capacity(BENCH_SAMPLES);
    let mut delta = 0isize;
    for _ in 0..BENCH_SAMPLES {
        let sample = cow_aos_once::<T>(tile_count);
        delta = sample.0;
        elapsed_samples.push(sample.1);
    }
    let median_ms = median(elapsed_samples);
    println!(
        "COW AoS {}, {tile_count} tiles, {HISTORY_VERSIONS} versions: +{delta} bytes ({:.2} KiB); median clone+detach={median_ms:.3} ms over {BENCH_SAMPLES} runs",
        T::LABEL,
        delta as f64 / 1024.0
    );
}

fn report_cow_matrix() {
    println!("\n=== COW: 50 RETAINED SNAPSHOTS + ONE TILE WRITE PER VERSION ===");
    for tile_count in [1usize, 4, 16, 64, 256] {
        println!("-- {tile_count} active tile(s) --");
        cow_soa_trial::<u16>(tile_count);
        cow_aos_trial::<u16>(tile_count);
        cow_soa_trial::<f32>(tile_count);
        cow_aos_trial::<f32>(tile_count);
    }
}

fn round_shift_even(value: u32, shift: u32) -> u32 {
    let truncated = value >> shift;
    let mask = (1u32 << shift) - 1;
    let remainder = value & mask;
    let halfway = 1u32 << (shift - 1);
    if remainder > halfway || (remainder == halfway && (truncated & 1) != 0) {
        truncated + 1
    } else {
        truncated
    }
}

fn f32_to_f16(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32;
    let mantissa = bits & 0x7f_ffff;

    if exponent == 0xff {
        if mantissa == 0 {
            return sign | 0x7c00;
        }
        let payload = ((mantissa >> 13) as u16).max(1);
        return sign | 0x7c00 | payload;
    }

    let half_exponent = exponent - 127 + 15;
    if half_exponent >= 31 {
        return sign | 0x7c00;
    }

    if half_exponent <= 0 {
        if half_exponent < -10 {
            return sign;
        }
        let significand = mantissa | 0x80_0000;
        let rounded = round_shift_even(significand, (14 - half_exponent) as u32);
        return sign | rounded as u16;
    }

    let mut half_mantissa = mantissa >> 13;
    let remainder = mantissa & 0x1fff;
    if remainder > 0x1000 || (remainder == 0x1000 && (half_mantissa & 1) != 0) {
        half_mantissa += 1;
        if half_mantissa == 0x400 {
            let next_exponent = half_exponent + 1;
            if next_exponent >= 31 {
                return sign | 0x7c00;
            }
            return sign | ((next_exponent as u16) << 10);
        }
    }

    sign | ((half_exponent as u16) << 10) | half_mantissa as u16
}

fn f16_to_f32(value: u16) -> f32 {
    let sign = ((value as u32) & 0x8000) << 16;
    let exponent = (value >> 10) & 0x1f;
    let mantissa = (value & 0x03ff) as u32;

    let bits = match exponent {
        0 if mantissa == 0 => sign,
        0 => {
            let mut normalized = mantissa;
            let mut unbiased = -14i32;
            while (normalized & 0x0400) == 0 {
                normalized <<= 1;
                unbiased -= 1;
            }
            normalized &= 0x03ff;
            sign | (((unbiased + 127) as u32) << 23) | (normalized << 13)
        }
        0x1f => sign | 0x7f80_0000 | (mantissa << 13),
        _ => {
            let unbiased = exponent as i32 - 15;
            sign | (((unbiased + 127) as u32) << 23) | (mantissa << 13)
        }
    };

    f32::from_bits(bits)
}

fn validate_f16_codec() {
    assert_eq!(f32_to_f16(0.0), 0x0000);
    assert_eq!(f32_to_f16(-0.0), 0x8000);
    assert_eq!(f32_to_f16(1.0), 0x3c00);
    assert_eq!(f32_to_f16(0.5), 0x3800);
    assert_eq!(f32_to_f16(-2.0), 0xc000);
    assert_eq!(f32_to_f16(2.0f32.powi(-14)), 0x0400);
    assert_eq!(f32_to_f16(2.0f32.powi(-24)), 0x0001);
    assert_eq!(f32_to_f16(65504.0), 0x7bff);
    assert_eq!(f32_to_f16(65519.0), 0x7bff);
    assert_eq!(f32_to_f16(65520.0), 0x7c00);
    assert_eq!(f32_to_f16(f32::INFINITY), 0x7c00);
    assert_eq!(f32_to_f16(f32::NEG_INFINITY), 0xfc00);
    assert_eq!(f16_to_f32(0x3c00), 1.0);
    assert_eq!(f16_to_f32(0x0001), 2.0f32.powi(-24));
    assert_eq!(f16_to_f32(0x0400), 2.0f32.powi(-14));

    // Round-to-nearest, ties-to-even at normal and subnormal boundaries.
    assert_eq!(f32_to_f16(1.00048828125), 0x3c00);
    assert_eq!(f32_to_f16(1.00146484375), 0x3c02);
    let subnormal_midpoint = 2.0f32.powi(-25);
    assert_eq!(f32_to_f16(subnormal_midpoint), 0x0000);
    assert_eq!(
        f32_to_f16(f32::from_bits(subnormal_midpoint.to_bits() + 1)),
        0x0001
    );

    // Every finite binary16 value and both infinities must round-trip exactly.
    for bits in 0u32..=u16::MAX as u32 {
        let half = bits as u16;
        let exponent = (half >> 10) & 0x1f;
        let mantissa = half & 0x03ff;
        if exponent == 0x1f && mantissa != 0 {
            continue; // NaN payloads may be canonicalized.
        }
        let restored = f16_to_f32(half);
        assert_eq!(
            f32_to_f16(restored),
            half,
            "binary16 round-trip failed for {half:#06x}"
        );
    }
    println!("f16 codec boundary + exhaustive finite round-trip checks: PASS");
}

fn precision_probe(max_value: f32, sample_count: usize) {
    let mut state = 0x6d2b_79f5u32;
    let mut max_abs = 0.0f32;
    let mut sum_abs = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut max_relative = 0.0f32;

    for _ in 0..sample_count {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let unit = state as f64 / u32::MAX as f64;
        let original = (unit as f32) * max_value;
        let restored = f16_to_f32(f32_to_f16(original));
        let error = (restored - original).abs();
        max_abs = max_abs.max(error);
        sum_abs += error as f64;
        sum_sq += (error as f64) * (error as f64);
        if original.abs() > 1.0e-6 {
            max_relative = max_relative.max(error / original.abs());
        }
    }

    let mean_abs = sum_abs / sample_count as f64;
    let rms = (sum_sq / sample_count as f64).sqrt();
    println!(
        "f16 quantization [0,{max_value}], n={sample_count}: max_abs={max_abs:.9}, mean_abs={mean_abs:.9}, RMS={rms:.9}, max_relative={max_relative:.6}"
    );
}

fn repeated_accumulation_probe() {
    let deposits = 256usize;
    let increment = 0.001f32;
    let mut f32_value = 0.0f32;
    let mut f16_value = 0.0f32;
    for _ in 0..deposits {
        f32_value += increment;
        f16_value = f16_to_f32(f32_to_f16(f16_value + increment));
    }
    println!(
        "synthetic additive stress ({deposits} x {increment}): f32={f32_value:.9}, f16-rounded-each-step={f16_value:.9}, drift={:.9}",
        (f16_value - f32_value).abs()
    );

    let mut max_f32 = 0.0f32;
    let mut max_f16 = 0.0f32;
    for index in 0..deposits {
        let deposit = (index as f32 / deposits as f32).powf(1.7);
        max_f32 = max_f32.max(deposit);
        max_f16 = f16_to_f32(f32_to_f16(max_f16.max(deposit)));
    }
    println!(
        "synthetic max-fusion stress ({deposits} deposits): f32={max_f32:.9}, f16={max_f16:.9}, error={:.9}",
        (max_f16 - max_f32).abs()
    );
}

fn report_precision() {
    println!("\n=== NUMERIC PRECISION ===");
    validate_f16_codec();
    precision_probe(1.0, 1_000_000);
    precision_probe(1.4, 1_000_000);
    precision_probe(4.0, 1_000_000);
    precision_probe(16.0, 1_000_000);
    repeated_accumulation_probe();
}

fn run() {
    println!("Heightfield representation benchmark; release build recommended");
    println!(
        "tile={}x{}; RGBA8 payload={} bytes; f16 height={} bytes; f32 height={} bytes",
        TILE_SIZE,
        TILE_SIZE,
        TILE_RGBA_BYTES,
        TILE_PIXELS * size_of::<u16>(),
        TILE_PIXELS * size_of::<f32>()
    );
    println!(
        "Pixel<T> layout sizes: RGBA8+f16={} bytes/pixel; RGBA8+f32={} bytes/pixel",
        size_of::<Pixel<u16>>(),
        size_of::<Pixel<f32>>()
    );

    report_precision();
    report_memory_matrix();
    report_map_layout_matrix();
    report_cow_matrix();

    println!("\n=== CPU: FULL-TILE HEIGHT + ALPHA/NEIGHBOR SCAN ===");
    run_cpu_bench::<u16>(64);
    run_cpu_bench::<f32>(64);
    run_cpu_bench::<u16>(256);
    run_cpu_bench::<f32>(256);
}

fn main() {
    std::thread::Builder::new()
        .name("heightfield-representation-bench".into())
        .stack_size(32 * 1024 * 1024)
        .spawn(run)
        .expect("failed to start benchmark thread")
        .join()
        .expect("benchmark thread panicked");
}
