use aladyn_engine::stroke::{StabilizerState, StrokeEngine};
use aladyn_engine::utils::PointerSample;

fn sample(x: f64, y: f64, timestamp_ms: f64) -> PointerSample {
    PointerSample {
        x,
        y,
        pressure: 1.0,
        tilt_x: 0.0,
        tilt_y: 0.0,
        timestamp_ms,
    }
}

fn accumulate_emitted(
    previous: &mut Option<PointerSample>,
    total: &mut f64,
    emitted: &[PointerSample],
    step_px: f64,
) {
    let distances =
        StrokeEngine::cumulative_spaced_path_distances(*total, step_px, emitted.len());
    if let (Some(last), Some(distance)) = (emitted.last(), distances.last()) {
        *total = *distance;
        *previous = Some(*last);
    }
}

fn simulate(rate_hz: usize, stabilizer_strength: f64, curve: fn(f64) -> (f64, f64)) -> f64 {
    let mut state = StabilizerState::new();
    let step_px = 2.0;

    // Match NativeBoundary::begin_stroke: the initial dab is rendered at distance zero
    // and the first stabilized point seeds the lookahead knot history.
    let (start_x, start_y) = curve(0.0);
    let start = StrokeEngine::stabilize_sample(
        &mut state,
        sample(start_x, start_y, 0.0),
        stabilizer_strength,
    );
    state.knot_history = vec![start];

    let mut previous = Some(start);
    let mut total = 0.0;

    for i in 1..=rate_hz {
        let t = i as f64 / rate_hz as f64;
        let (x, y) = curve(t);
        let raw = sample(x, y, t * 1000.0);
        let stabilized =
            StrokeEngine::stabilize_sample(&mut state, raw, stabilizer_strength);
        let (emitted, _) =
            StrokeEngine::emit_spaced_samples(&mut state, previous, stabilized, step_px, true);
        accumulate_emitted(&mut previous, &mut total, &emitted, step_px);
    }

    let (flush, _) = StrokeEngine::flush_lookahead_remaining(&mut state, step_px);
    accumulate_emitted(&mut previous, &mut total, &flush, step_px);
    total
}

#[test]
fn stabilized_stroke_length_stays_within_one_dab_spacing_across_event_rates() {
    let curved = |t: f64| {
        (
            120.0 * t,
            28.0 * (std::f64::consts::PI * t).sin(),
        )
    };

    for strength in [0.0, 0.35, 0.7] {
        let lengths: Vec<f64> = [30, 60, 120]
            .into_iter()
            .map(|rate| simulate(rate, strength, curved))
            .collect();
        let min = lengths.iter().copied().fold(f64::INFINITY, f64::min);
        let max = lengths.iter().copied().fold(0.0, f64::max);

        assert!(
            max - min <= 2.01,
            "input event rate changed stabilized path length by more than one dab spacing: {lengths:?}"
        );
    }
}

#[test]
fn emitted_dab_distances_follow_arc_spacing_not_chord_reconstruction() {
    let p0 = sample(-50.0, 0.0, 0.0);
    let p1 = sample(0.0, 100.0, 1.0);
    let p2 = sample(100.0, 100.0, 2.0);
    let p3 = sample(150.0, 0.0, 3.0);
    let step_px = 10.0;

    let (samples, _) = StrokeEngine::emit_segment_samples(
        p0,
        p1,
        p2,
        p3,
        step_px,
        &mut StabilizerState::new(),
    );
    let mut previous = p1;
    let chord_distance: f64 = samples
        .iter()
        .map(|current| {
            let distance = (current.x - previous.x).hypot(current.y - previous.y);
            previous = *current;
            distance
        })
        .sum();
    assert!(!samples.is_empty());
    let distances =
        StrokeEngine::cumulative_spaced_path_distances(0.0, step_px, samples.len());
    let emitted_arc_distance = *distances.last().unwrap();
    assert!(
        (chord_distance - emitted_arc_distance).abs() > 0.1,
        "chord reconstruction should not be used as the emitter's arc-length progress"
    );
    assert_eq!(emitted_arc_distance, step_px * samples.len() as f64);
}

#[test]
fn spaced_distance_helper_clamps_invalid_inputs_and_continues_session_total() {
    assert_eq!(
        StrokeEngine::cumulative_spaced_path_distances(12.0, 4.0, 3),
        vec![16.0, 20.0, 24.0]
    );
    assert_eq!(
        StrokeEngine::cumulative_spaced_path_distances(f64::NAN, f64::NAN, 2),
        vec![0.35, 0.7]
    );
}
