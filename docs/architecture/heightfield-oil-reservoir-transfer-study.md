# Heightfield oil reservoir and material-transfer study

**Status:** isolated research benchmark passed. No production transfer policy approved.

## Objective

Prove a dimensioned accounting model for oil-paint demand and finite brush load, using the actual brush geometry produced by Aladyn. The study compares area-limited transfer, time-rate-limited transfer, a finite reservoir without replenishment, and a finite reservoir with bounded replenishment.

The goal is to expose each candidate's behavior and conservation properties before production integration. This study does not select a physical model.

## Scope and method

The benchmark exercises the real input and brush-geometry path:

PointerSample → BrushEngine::build_dabs_for_sample → DabInstance

The reference case is also rendered by the real OilSweptStrokeRenderer, with its result measured through StrokeInkLedger.

### Controlled geometry

- Brush preset: flat-oil-impasto.
- Physical brush diameter: 3 mm.
- Physical path length: 18 mm, straight and horizontal.
- Reference DPI: 300.
- Reference pressure: 0.75.
- Reference speed: 1.0 mm/s.
- Reference cadence: 129 poses.
- Canvas: 2048 × 512 pixels; tile size: 128 × 128.
- Texture, wet pickup, bristle micro-grooves and specular response are zeroed for the reference geometry measurement. The real swept renderer remains in use.
- Pressure-to-size behavior is retained. Raw pressure is also kept separately in the benchmark's transfer pose because DabInstance does not carry raw pressure.
- The preset has no velocity size curve or velocity-to-flow modulation. Timestamp-derived speed is passed through the real dab-building API, but does not change this preset's dab geometry.

### Physical contact-area estimate

For each real DabInstance, the benchmark converts the renderer's projected ellipse radii into physical micrometers using document pixel pitch:

    pixel_pitch_um = 25400 / dpi

The cross- and along-path radii use the same ellipse projection as OilSweptStrokeRenderer. For a constant ellipse swept along a straight path of length L, the capsule area is:

    A = 2 * r_cross * L + pi * r_cross * r_along

For varying pressure/radius, the study integrates segment area using the trapezoidal mean of adjacent radii and distributes the end-cap contribution over the path:

    delta_A = (2 * mean(r_cross) + pi * mean(r_cross) * mean(r_along) / L) * delta_s

The constant-radius form is checked against the analytic capsule area. Variable-pressure geometry is checked for convergence between 30 Hz and 240 Hz.

This is a geometric estimate from the real dab ellipse, not a raster-pixel count. Non-elliptical tip masks, bristle microstructure, texture, clipping, selections and substrate contact deformation are outside this area integral.

### Candidate material demand

A target film thickness is an explicit scenario input:

    delta_V_demand = delta_A * film_thickness_um * pressure_gain

Units are consistent: µm² × µm = µm³.

The main scenario uses 80 µm. This is a controlled research value, not a calibrated default and not a conversion from impasto_depth or the renderer's relief ledger.

Three pressure laws are compared:

- Exponent 0: pressure changes contact geometry only.
- Exponent 1: pressure additionally scales amount per unit contact area.
- Exponent 2: stronger pressure weighting.

No pressure exponent is selected.

### Candidate transfer and reservoir accounting

The kinetic transfer ceiling is a separate rate with physical units:

    delta_V_rate = max_transfer_rate_um3_per_ms * delta_time_ms

The transfer request for a segment is limited by demand and the time-rate ceiling. For a finite reservoir, it is then limited by available stock.

Replenishment is applied before each segment's transfer:

    accepted_refill = min(refill_rate * delta_time, capacity - current_load)

Any replenishment beyond the available capacity is rejected rather than accumulated outside the reservoir.

The finite-reservoir invariant is:

    initial_load + accepted_refill = deposited_volume + remaining_load

The study measures both peak stock during a stroke and final stock, so a capacity violation cannot be hidden by a later deposit.

## Explicit scenario inputs

The reference path has an estimated swept area of 37.436856 mm². At the 80 µm scenario film thickness, its geometry-based demand is 2.994948 mm³.

The scenario coefficients are deliberately expressed as ratios of reference demand and duration:

| Parameter | Scenario value |
|---|---:|
| Target film thickness | 80 µm |
| Reference duration | 18 s |
| Kinetic transfer ceiling | 50% of reference demand per reference duration |
| Finite no-refill initial load and capacity | 25% of reference demand |
| Replenished reservoir initial load | 10% of reference demand |
| Replenished reservoir capacity | 35% of reference demand |
| Replenishment rate | 25% of reference demand per reference duration |

These coefficients are not proposed product settings. They make model differences observable under a controlled workload.

## Results

### 1. The production renderer was exercised, but its relief was not converted to volume

Reference render at 300 DPI:

| Metric | Result |
|---|---:|
| Poses / segments | 129 / 128 |
| Physical cross radius | 959.561 µm |
| Physical along radius | 959.561 µm |
| Estimated swept contact area | 37.437 mm² |
| Geometry-based demand at 80 µm | 2.995 mm³ |
| Actual renderer active pixels | 5,064 |
| Actual renderer active tiles | 6 |
| Actual renderer peak relief | 0.616294 |
| Actual renderer relief integral | 2,085.487 px² |
| Actual renderer coverage hash | 7cd5fdfde424f0a1 |

The renderer's measured relief remains a dimensionless signal. It is not used as the physical volume source. The 2.995 mm³ value comes from physical contact geometry multiplied by the explicit 80 µm scenario thickness.

### 2. Pressure changes real contact geometry and area demand

The canonical oil preset has pressure-size enabled and pressure-opacity disabled. The pressure-to-size mapping increases the real dab radius with pressure.

| Pressure | Cross radius | Swept area | Demand at 80 µm |
|---:|---:|---:|---:|
| 0.10 | 430.349 µm | 16.074 mm² | 1.286 mm³ |
| 0.25 | 552.475 µm | 20.848 mm² | 1.668 mm³ |
| 0.50 | 756.018 µm | 29.012 mm² | 2.321 mm³ |
| 0.75 | 959.561 µm | 37.437 mm² | 2.995 mm³ |
| 1.00 | 1,163.105 µm | 46.122 mm² | 3.690 mm³ |

This is the geometry-only pressure effect already present in Aladyn. Dab opacity remains unchanged for this oil preset and is not used as material quantity.

### 3. Additional pressure-to-transfer weighting remains uncalibrated

A separate pressure ramp from 0.25 to 1.0 was evaluated:

| Additional pressure exponent | Transfer | Ratio to geometry-only |
|---:|---:|---:|
| 0 | 2.663 mm³ | 1.000000 |
| 1 | 1.791 mm³ | 0.672448 |
| 2 | 1.323 mm³ | 0.496917 |

These curves demonstrate that the exponent materially changes transfer. They do not provide evidence for selecting one. Geometry-only is the least assumptive candidate because it uses the pressure effect already exposed by the brush, but it is not yet a physical calibration.

### 4. Speed distinguishes area-limited and time-rate-limited models

The same spatial stroke was evaluated at 0.25, 1.0 and 4.0 mm/s:

| Speed | Duration | Area-limited unlimited | Kinetic unlimited | Finite, no refill | Finite, replenished + kinetic |
|---:|---:|---:|---:|---:|---:|
| 0.25 mm/s | 72 s | 2.995 mm³ | 2.995 mm³ | 0.749 mm³ | 2.995 mm³ |
| 1.0 mm/s | 18 s | 2.995 mm³ | 1.497 mm³ | 0.749 mm³ | 1.048 mm³ |
| 4.0 mm/s | 4.5 s | 2.995 mm³ | 0.374 mm³ | 0.749 mm³ | 0.374 mm³ |

For the replenished model, the additional accounting is:

| Speed | Accepted refill | Remaining stock | Peak stock |
|---:|---:|---:|---:|
| 0.25 mm/s | 2.995 mm³ | 0.299 mm³ | 0.323 mm³ |
| 1.0 mm/s | 0.749 mm³ | 0.000 mm³ | 0.305 mm³ |
| 4.0 mm/s | 0.187 mm³ | 0.112 mm³ | 0.301 mm³ |

Interpretation:

- The area-limited model is independent of elapsed time for the same path.
- A kinetic ceiling makes the same path transfer less material when traversed faster. At reference speed, the ceiling allows 50% of demand.
- A finite reservoir without refill deposits exactly its initial 25% load at all three speeds because it has no time-rate ceiling.
- The replenished model can supply the full demand during the slow stroke, but the same refill rate and transfer ceiling limit faster strokes.

This is behavior of the candidate equations, not a measured law of real oil paint. The rate and replenishment coefficients need physical or reference-software calibration before adoption.

### 5. Replenishment overflow is rejected and capacity holds

An explicit overfeed case uses capacity at 15% of reference demand, initial stock at 10%, replenishment offered at 100% per reference duration and a transfer ceiling of 5% per reference duration.

Release result:

| Metric | Result |
|---|---:|
| Deposited | 0.149747 mm³ |
| Accepted refill | 0.298325 mm³ |
| Rejected refill | 2.696624 mm³ |
| Remaining stock | 0.448072 mm³ |
| Peak stock | 0.449242 mm³ |
| Capacity | 0.449242 mm³ |

The peak stock reached, but did not exceed, the configured capacity. Unaccepted refill was reported as rejected rather than silently added to storage.

Mass-balance error was approximately 0.000001 µm³ for a multi-billion µm³ scenario, consistent with floating-point accumulation.

### 6. Input cadence convergence

For constant pressure, the 30, 60, 120 and 240 Hz cases used 541, 1,081, 2,161 and 4,321 poses over the same 18-second path.

At 30 Hz:
- Demand: 2,994,948,450.560 µm³.
- Deposited: 1,048,231,957.696 µm³.

The largest observed change through 240 Hz was approximately 0.000089 µm³ in demand and 0.000032 µm³ in deposited volume. Relative to the multi-billion µm³ total, this is negligible for this integration case.

For a variable pressure ramp from 0.25 to 1.0, the swept-area estimate was:

| Cadence | Swept area |
|---:|---:|
| 30 Hz | 33.289639665 mm² |
| 240 Hz | 33.289639994 mm² |

Relative area delta: 9.898938582946 × 10⁻⁹.

This supports cadence stability for the tested straight path and linear pressure ramp. It does not prove invariance for every curved path, abrupt sensor changes, velocity curves or future contact models.

### 7. Physical geometry is invariant across document DPI

The same 3 mm brush, 18 mm path, pressure 0.75 and 80 µm film scenario was evaluated at five resolutions.

| DPI | Pixel pitch | Dab radius in pixels | Swept area | Demand |
|---:|---:|---:|---:|---:|
| 72 | 352.777778 µm | 3.5079 | 37.436856 mm² | 2.994948 mm³ |
| 150 | 169.333333 µm | 7.3081 | 37.436856 mm² | 2.994948 mm³ |
| 300 | 84.666667 µm | 14.6161 | 37.436856 mm² | 2.994948 mm³ |
| 600 | 42.333333 µm | 29.2323 | 37.436856 mm² | 2.994948 mm³ |
| 1,200 | 21.166667 µm | 58.4646 | 37.436856 mm² | 2.994948 mm³ |

Pixel-space radii differ, while physical contact area and volume demand remain identical. This is a strong dimensional invariant for the tested geometry.

## Architectural findings

1. **Separate shape from quantity.** StrokeInkLedger.coverage remains a visual relief field. The transfer model receives geometric contact area and separately specified film-thickness demand.
2. **Treat pressure-to-size as geometry.** Do not automatically multiply geometry by dab opacity. The Flat Oil preset currently uses pressure-size, not pressure-opacity.
3. **Keep pressure-to-quantity explicit.** Extra pressure exponents change volume significantly and remain uncalibrated.
4. **Separate path distance from elapsed time.** The area-limited model uses physical area; a kinetic model additionally uses time and a transfer rate.
5. **Use explicit finite stock.** Transfer cannot exceed available volume.
6. **Make replenishment a separate source term.** Accepted refill increases stock; rejected overflow does not. Every finite stroke maintains a mass balance.
7. **Do not reinterpret paint_depletion.** The existing production parameter is a distance-based scalar fade, not a finite-volume brush reservoir.
8. **Do not claim tilt-aware oil contact exists.** The current oil dab path still does not forward tilt into its contact geometry.
9. **Do not derive film thickness from impasto_depth.** The 80 µm film value was an independent scenario parameter; no calibration between these quantities has been established.
10. **Do not integrate this study into production yet.** No renderer, SurfaceStore, layer, history, compositor, serializer or .lumen format was changed.

## Candidate contract for the next calibration stage

A future material contract should preserve the separation between:

- Contact geometry: physical swept contact area and spatial shape.
- Material demand: target film thickness or another calibrated transfer demand.
- Transfer kinetics: transfer rate / time response, if supported by evidence.
- Reservoir state: capacity, available volume and explicit replenishment.
- Transfer result: requested, deposited, picked-up, rejected and remaining volume.

Raw pressure, tilt, timestamp, velocity and path distance must remain available to the material model when its contract uses them. The current DabInstance alone is not a complete sensor record.

Before choosing the transfer law, the next research phase must calibrate film thickness, reservoir capacity and kinetic response against actual material/reference evidence. This study establishes dimensional accounting and candidate model behavior; it does not decide which physical model is correct.

## Validation

- New benchmark example: 14/14 tests passed.
- Standard crate: 99 + 32 + 3 = 134 tests passed.
- material-profiling: 100 + 32 + 3 = 135 tests passed.
- cargo fmt --check: passed.
- Example cargo check: passed.
- Release execution: exit code 0.
- No dependencies added.
- No production source changed.

The existing unused serde-wasm-bindgen manifest warning remains unrelated.
