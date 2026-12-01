//! Dimensional Heightfield study: physical thickness scale, DPI geometry, and storage precision.
//! Isolated research harness. It does not modify production renderer, layers, history, or IO.

use std::hint::black_box;
use std::time::Instant;

const UM_PER_INCH: f64 = 25_400.0;
const DPI_VALUES: [f64; 5] = [72.0, 150.0, 300.0, 600.0, 1200.0];
const THICKNESS_VALUES_UM: [f32; 8] = [50.0, 59.0, 100.0, 250.0, 500.0, 1_000.0, 3_000.0, 5_000.0];
const DEPOSIT_VALUES_UM: [f32; 8] = [0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 25.0, 50.0];
const REPEATS: usize = 100;
const TILE_PIXELS: usize = 128 * 128;

fn round_shift_right(value: u32, shift: u32) -> u32 {
    if shift == 0 {
        return value;
    }
    let base = value >> shift;
    let mask = (1u32 << shift) - 1;
    let remainder = value & mask;
    let halfway = 1u32 << (shift - 1);
    base + u32::from(remainder > halfway || (remainder == halfway && (base & 1) != 0))
}

/// IEEE-754 binary16 conversion, round-to-nearest, ties-to-even.
/// Height probes are nonnegative and remain in the normal binary16 range.
fn f32_to_f16_bits(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32;
    let mantissa = bits & 0x7f_ffff;

    if exponent == 0xff {
        return sign | if mantissa == 0 { 0x7c00 } else { 0x7e00 };
    }
    if exponent == 0 {
        return sign;
    }

    let unbiased = exponent - 127;
    if unbiased > 15 {
        return sign | 0x7c00;
    }

    if unbiased >= -14 {
        let mut half_exponent = unbiased + 15;
        let mut half_mantissa = round_shift_right(mantissa, 13);
        if half_mantissa == 0x400 {
            half_mantissa = 0;
            half_exponent += 1;
        }
        if half_exponent >= 31 {
            return sign | 0x7c00;
        }
        sign | ((half_exponent as u16) << 10) | half_mantissa as u16
    } else if unbiased < -24 {
        sign
    } else {
        let significand = mantissa | 0x80_0000;
        let shift = (-unbiased - 1) as u32;
        let rounded = round_shift_right(significand, shift);
        if rounded >= 0x400 {
            sign | 0x0400
        } else {
            sign | rounded as u16
        }
    }
}

fn f16_bits_to_f32(value: u16) -> f32 {
    let sign = ((value as u32) & 0x8000) << 16;
    let exponent = ((value >> 10) & 0x1f) as i32;
    let mantissa = (value & 0x03ff) as u32;

    let bits = if exponent == 0 {
        if mantissa == 0 {
            sign
        } else {
            let mut normalized = mantissa;
            let mut unbiased = -14;
            while (normalized & 0x400) == 0 {
                normalized <<= 1;
                unbiased -= 1;
            }
            normalized &= 0x3ff;
            sign | (((unbiased + 127) as u32) << 23) | (normalized << 13)
        }
    } else if exponent == 0x1f {
        sign | 0x7f80_0000 | (mantissa << 13)
    } else {
        sign | (((exponent - 15 + 127) as u32) << 23) | (mantissa << 13)
    };
    f32::from_bits(bits)
}

fn quantize_f16(value: f32) -> f32 {
    f16_bits_to_f32(f32_to_f16_bits(value))
}

fn f16_ulp_at(value: f32) -> f32 {
    let bits = f32_to_f16_bits(value);
    f16_bits_to_f32(bits + 1) - f16_bits_to_f32(bits)
}

fn f32_ulp_at(value: f32) -> f32 {
    f32::from_bits(value.to_bits() + 1) - value
}

#[derive(Clone, Copy)]
struct AccumulationResult {
    stored_um: f32,
    reference_um: f32,
    error_um: f32,
    lost_updates: usize,
}

fn accumulate(base_um: f32, deposit_um: f32, repeats: usize, use_f16: bool) -> AccumulationResult {
    let mut stored = if use_f16 {
        quantize_f16(base_um)
    } else {
        base_um
    };
    let mut lost_updates = 0usize;

    for _ in 0..repeats {
        let next = if use_f16 {
            quantize_f16(stored + deposit_um)
        } else {
            stored + deposit_um
        };
        if next == stored {
            lost_updates += 1;
        }
        stored = next;
    }

    let reference = base_um + deposit_um * repeats as f32;
    AccumulationResult {
        stored_um: stored,
        reference_um: reference,
        error_um: stored - reference,
        lost_updates,
    }
}

fn physical_pixel_pitch_um(dpi: f64) -> f64 {
    UM_PER_INCH / dpi
}

fn slope_for_ridge(height_um: f64, width_px: f64, dpi: f64) -> (f64, f64) {
    let width_um = width_px * physical_pixel_pitch_um(dpi);
    let slope = height_um / width_um;
    (slope, slope.atan().to_degrees())
}

fn main() {
    println!("DIMENSIONAL HEIGHTFIELD PRECISION STUDY");
    println!(
        "Unit candidate: micrometers (um); reference storage: f32; comparison: IEEE binary16."
    );
    println!(
        "No production integration. DPI range matches EngineDocumentContext clamp [72, 1200]."
    );

    println!("\n=== DOCUMENT PIXEL GEOMETRY ===");
    println!("dpi,pixel_pitch_um,width_40px_mm,500um_ridge_slope,500um_ridge_angle_deg,pixels_for_3_3867mm");
    for dpi in DPI_VALUES {
        let pitch = physical_pixel_pitch_um(dpi);
        let width_40px_mm = 40.0 * pitch / 1_000.0;
        let (slope, angle) = slope_for_ridge(500.0, 40.0, dpi);
        let width_for_reference_mm = 40.0 * physical_pixel_pitch_um(300.0) / 1_000.0;
        let pixels_for_same_physical_width = width_for_reference_mm * 1_000.0 / pitch;
        println!(
            "{dpi:.0},{pitch:.6},{width_40px_mm:.6},{slope:.6},{angle:.4},{pixels_for_same_physical_width:.2}"
        );
    }

    println!("\n=== BINARY16 QUANTIZATION STEP ===");
    println!("base_um,f16_ulp_um,f32_ulp_um,one_um_increment_survives");
    for base in THICKNESS_VALUES_UM {
        let f16_step = f16_ulp_at(base);
        let f32_step = f32_ulp_at(base);
        let survives = quantize_f16(base + 1.0) > quantize_f16(base);
        println!("{base:.2},{f16_step:.6},{f32_step:.9},{survives}");
    }

    println!("\n=== REPEATED SMALL DEPOSITS (100 UPDATES) ===");
    println!(
        "base_um,deposit_um,reference_um,f32_result_um,f16_result_um,f16_error_um,f16_lost_updates"
    );
    for base in [500.0f32, 1_000.0, 3_000.0, 5_000.0] {
        for deposit in [0.5f32, 1.0, 2.0, 5.0, 10.0] {
            let f32_result = accumulate(base, deposit, REPEATS, false);
            let f16_result = accumulate(base, deposit, REPEATS, true);
            println!(
                "{base:.1},{deposit:.2},{:.4},{:.4},{:.4},{:.4},{}",
                f32_result.reference_um,
                f32_result.stored_um,
                f16_result.stored_um,
                f16_result.error_um,
                f16_result.lost_updates
            );
        }
    }

    println!("\n=== TILE MEMORY COST ===");
    println!(
        "tile={}x{} pixels; f16={} bytes ({:.1} KiB); f32={} bytes ({:.1} KiB); f16_saving=50%",
        128,
        128,
        TILE_PIXELS * 2,
        (TILE_PIXELS * 2) as f64 / 1024.0,
        TILE_PIXELS * 4,
        (TILE_PIXELS * 4) as f64 / 1024.0
    );

    println!("\n=== REPEATABILITY / TIMING ===");
    let samples = 100_000usize;
    let mut checksum = 0.0f64;
    let started = Instant::now();
    for index in 0..samples {
        let base = THICKNESS_VALUES_UM[index % THICKNESS_VALUES_UM.len()];
        let deposit = DEPOSIT_VALUES_UM[index % DEPOSIT_VALUES_UM.len()];
        let result = accumulate(black_box(base), black_box(deposit), 32, false);
        checksum += result.stored_um as f64;
    }
    let f32_elapsed = started.elapsed();

    let started = Instant::now();
    for index in 0..samples {
        let base = THICKNESS_VALUES_UM[index % THICKNESS_VALUES_UM.len()];
        let deposit = DEPOSIT_VALUES_UM[index % DEPOSIT_VALUES_UM.len()];
        let result = accumulate(black_box(base), black_box(deposit), 32, true);
        checksum += result.stored_um as f64;
    }
    let f16_elapsed = started.elapsed();

    println!(
        "cases={samples}; updates_per_case=32; f32_elapsed_ms={:.3}; f16_emulated_elapsed_ms={:.3}; checksum={checksum:.3}",
        f32_elapsed.as_secs_f64() * 1_000.0,
        f16_elapsed.as_secs_f64() * 1_000.0
    );
    println!(
        "Timing is a CPU emulation of binary16 conversion, not a GPU/native-half throughput claim."
    );
    println!("All measurements are isolated; no production code or dependencies changed.");
}

#[cfg(test)]
mod tests {
    use super::{f16_bits_to_f32, f32_to_f16_bits, quantize_f16};

    #[test]
    fn binary16_known_values_round_trip() {
        assert_eq!(f32_to_f16_bits(0.0), 0x0000);
        assert_eq!(f32_to_f16_bits(1.0), 0x3c00);
        assert_eq!(f32_to_f16_bits(0.5), 0x3800);
        assert_eq!(f32_to_f16_bits(2.0), 0x4000);
        assert_eq!(f32_to_f16_bits(65_504.0), 0x7bff);
        assert_eq!(f32_to_f16_bits(65_520.0), 0x7c00);
        assert_eq!(f16_bits_to_f32(0x3c00), 1.0);
        assert_eq!(f16_bits_to_f32(0x3800), 0.5);
        assert_eq!(f16_bits_to_f32(0x4000), 2.0);
    }

    #[test]
    fn binary16_rounds_finite_thickness_values_with_bounded_error() {
        for value in [
            50.0f32, 59.0, 100.0, 250.0, 500.0, 1_000.0, 3_000.0, 5_000.0,
        ] {
            let quantized = quantize_f16(value);
            assert!(quantized.is_finite());
            assert!((quantized - value).abs() <= super::f16_ulp_at(value) * 0.5 + 0.0001);
        }
    }

    #[test]
    fn binary16_rounds_to_nearest_even_at_halfway() {
        assert_eq!(quantize_f16(1.00048828125), 1.0);
        assert_eq!(quantize_f16(1.00146484375), 1.001953125);
    }
}
