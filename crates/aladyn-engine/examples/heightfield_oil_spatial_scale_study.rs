//! Analytical spatial-scale audit for the current native oil renderer.
//!
//! Uses the real built-in oil preset and BrushEngine pressure mapping. The bristle
//! pitch is derived from the swept renderer's current analytic phase; it is not
//! a measurement of physical paint or a rendered-image FFT.

use aladyn_engine::brush::{BrushEngine, BrushPresetEngine};

const DPI_LEVELS: [f64; 5] = [72.0, 150.0, 300.0, 600.0, 1200.0];
const BRUSH_SIZES_PX: [f64; 3] = [12.0, 36.0, 72.0];
const PRESSURE_LEVELS: [f64; 2] = [0.30, 0.95];
const MAX_DPI: f64 = 1200.0;

fn main() {
    let presets = BrushPresetEngine::new();
    let mut preset = presets.get_preset("flat-oil-impasto");

    println!("Aladyn oil spatial-scale audit (analytical, not physical calibration)");
    println!(
        "preset={} default_size_px={:.3} min_size_ratio={:.3} roundness={:.3} angle_deg={:.3}",
        preset.id, preset.size_px, preset.min_size_ratio, preset.roundness, preset.angle_deg
    );
    println!(
        "DPI range is enforced by document creation; sample pitch gate uses 0.5 document pixel."
    );

    println!("\nDOCUMENT GRID");
    println!("dpi,pixel_pitch_um,half_pixel_sample_pitch_um");
    for dpi in DPI_LEVELS {
        let pixel_pitch_um = 25_400.0 / dpi;
        println!("{dpi:.0},{pixel_pitch_um:.6},{:.6}", pixel_pitch_um * 0.5);
    }

    println!("\nOIL BRISTLE SCALE");
    println!(
        "brush_size_px,pressure,size_factor,radius_px,bundle_count,cross_radius_px,bristle_period_px,bristle_period_um_at_1200dpi,nyquist_pitch_um_at_1200dpi,samples_per_period_at_document_pixel,samples_per_period_at_half_pixel"
    );

    for brush_size_px in BRUSH_SIZES_PX {
        preset.size_px = brush_size_px;

        for pressure in PRESSURE_LEVELS {
            let size_factor = BrushEngine::calculate_size_factor(pressure, None, &preset);
            let radius_px = (brush_size_px * size_factor * 0.5).max(0.5);
            let bundle_count = ((radius_px / 3.0).round() as i32).clamp(3, 14);

            // The benchmark path is straight, with the preset's 45-degree
            // brush-axis offset relative to the path.
            let angle = preset.angle_deg.to_radians();
            let offset_cosine = angle.cos();
            let offset_sine = angle.sin();
            let cross_radius_px = (radius_px
                * (offset_sine * offset_sine
                    + preset.roundness * preset.roundness * offset_cosine * offset_cosine)
                    .sqrt())
            .max(0.5);

            // The swept renderer's base phase is across_norm * bundle_count * PI.
            // Across the full normalized section (-1..1), this is bundle_count cycles.
            let bristle_period_px = 2.0 * cross_radius_px / bundle_count as f64;
            let pixel_pitch_um = 25_400.0 / MAX_DPI;
            let bristle_period_um = bristle_period_px * pixel_pitch_um;
            let nyquist_pitch_um = bristle_period_um * 0.5;
            let samples_per_period_at_document_pixel = bristle_period_px;
            let samples_per_period_at_half_pixel = bristle_period_px / 0.5;

            println!(
                "{brush_size_px:.3},{pressure:.3},{size_factor:.6},{radius_px:.6},{bundle_count},{cross_radius_px:.6},{bristle_period_px:.6},{bristle_period_um:.6},{nyquist_pitch_um:.6},{samples_per_period_at_document_pixel:.6},{samples_per_period_at_half_pixel:.6}"
            );
        }
    }

    let max_pixel_pitch_um = 25_400.0 / MAX_DPI;
    let max_sensor_pitch_um = max_pixel_pitch_um * 0.5;
    let max_profile_rate_hz = 10_000.0;
    let max_y_velocity_mm_s = max_sensor_pitch_um * max_profile_rate_hz / 1_000.0;
    let scan_time_ms_for_7mm = 7.0 / max_y_velocity_mm_s * 1_000.0;

    println!("\nLINE SENSOR KINEMATICS (theoretical upper bound only)");
    println!("max_dpi={MAX_DPI:.0}");
    println!("required_y_pitch_um={max_sensor_pitch_um:.6}");
    println!("profile_rate_hz={max_profile_rate_hz:.0}");
    println!("max_y_velocity_mm_s={max_y_velocity_mm_s:.6}");
    println!("time_to_scan_7mm_ms={scan_time_ms_for_7mm:.6}");

    assert!((max_pixel_pitch_um - 21.166_666_666_7).abs() < 1e-8);
    assert!((max_sensor_pitch_um - 10.583_333_333_3).abs() < 1e-8);
    assert!(BRUSH_SIZES_PX.iter().all(|size| *size > 0.0));
    println!("\nAssertions: PASS");
}
