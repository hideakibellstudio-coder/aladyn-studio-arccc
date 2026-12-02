# Heightfield oil bidirectional exchange study

**Status:** isolated research benchmark passed. No production transfer policy approved.

## Objective

Extend the previous finite-reservoir study from one scalar brush load to a spatial exchange model. Each local brush-reservoir cell is compared with the corresponding canvas-film cell. Material can move from brush to canvas or from canvas back to brush. Different contact regions may exchange in opposite directions during the same stroke segment.

The benchmark asks four questions:

1. Can spatial exchange represent deposition and pickup in the same contact without inventing or losing material?
2. Do brush capacity, source availability, elapsed time and motion constraints bound transfer?
3. Does the model remain reasonably stable across pointer-sample cadences?
4. What information is missing before such a model could be calibrated and become a production material contract?

This is a conceptual and numerical study, not a reproduction of a complete fluid simulator. It does not select physical defaults.

## Evidence and reference models

### IMPaSTo: local, bidirectional exchange and conservation

Baxter, Wendt and Lin's *IMPaSTo: A Realistic, Interactive Model for Paint* is a useful computational reference for the exchange problem. It models paint on both the brush and canvas as spatial fields and performs brush–canvas transfer locally. A contact region can deposit when its brush-side paint state exceeds the canvas-side state, or pick up when the canvas side contains more material. Separate regions can therefore exchange in opposite directions during the same contact. The paper also describes brush penetration/squishing and motion-dependent transfer, and treats volume and pigment transport conservatively.
Reference: [IMPaSTo paper (PDF)](https://citeseerx.ist.psu.edu/document?doi=bd07aed0ac0421b42a8c66a387562e1edce6ae73&repid=rep1&type=pdf).

Important distinction: the paper's transfer parameters are normalized to its own simulation model. They are not physical SI measurements and are not copied into Aladyn. Its value here is architectural: spatial state on both sides of the contact, directional local transfer, explicit motion/contact conditions, and conservation accounting.

### Oil paint rheology: brushing and resting are not the same regime

de Viguerie et al., *Historical evolution of oil painting media: A rheological study* (2009), report that oil-paint formulations can exhibit shear-thinning behavior, yield stress and thixotropic recovery. Viscosity measured while brushing is not necessarily the viscosity governing a resting or leveling film. The paper examines several formulations; its reported values are composition-dependent and must not be treated as universal properties of “oil paint.”
Reference: [DOI 10.1016/j.crhy.2009.08.006](https://doi.org/10.1016/j.crhy.2009.08.006).

Architectural implication: transfer during contact and material behavior after the brush leaves the surface are separate problems. A single constant “viscosity” slider cannot, by itself, describe shear-dependent transfer, yield under load, and post-stroke recovery. The present study covers contact exchange only; it does not implement thixotropic recovery or post-deposition flow.

### Brush contact needs calibration, not just a nominal diameter

Karimov et al., *Physically Motivated Model of a Painting Brush for Robotic Painting and Calligraphy* (2024), show why a nominal brush diameter is insufficient to define the contact patch. Bristle mechanics, applied pressure, orientation and deformation affect the footprint. Their calibration procedure uses observed wet-brush footprints and strokes under controlled contact conditions.
Reference: [DOI 10.3390/robotics13060094](https://doi.org/10.3390/robotics13060094).

This is not a direct digital-tablet brush model. It is evidence that the physical footprint should be measured as a function of contact conditions instead of inferred from the brush's unloaded shape alone.

## Method

### Real Aladyn input geometry

The benchmark obtains its poses from the existing path:

PointerSample → BrushEngine::build_dabs_for_sample → DabInstance

The preset is flat-oil-impasto. The reference case uses:

| Input | Scenario |
|---|---:|
| Physical brush diameter | 3 mm |
| Straight path length | 18 mm |
| Document resolution | 300 DPI |
| Constant pressure | 0.75 |
| Path speed | 1.0 mm/s |
| Duration | 18,000 ms |
| Poses | 1,081 (60 Hz) |
| Canvas | 512 × 256 px |

The projected ellipse is obtained from each actual DabInstance. The spatial brush reservoir is represented by local cells inside the maximum projected ellipse. For this first experiment, the path is straight and horizontal, with a constant brush orientation. The current DabInstance still does not carry the original raw pressure or tilt values as a complete material-contact contract; pressure is reflected in the generated dab geometry for this preset.

### Local state and units

The canvas field stores local film thickness in micrometers. Each canvas cell represents a physical volume:

V_canvas_cell = h_canvas_um × A_pixel_um2

The brush field stores a volume per local brush cell. Its equivalent local thickness is:

h_brush_cell_um = V_brush_cell_um3 / A_reservoir_cell_um2

The brush's effective reservoir area is a scenario ratio times the canvas pixel area. This ratio is a sensitivity parameter, not a measured property of a real brush.

For each local contact pair, the sign of the thickness difference determines the exchange direction:

- h_brush > h_canvas: brush deposits onto the canvas.
- h_canvas > h_brush: brush picks up material from the canvas, provided pickup is enabled.
- Near-equal heights: no exchange inside a small numerical deadband.

The candidate exchange fraction is:

fraction = 1 − exp(−k × Δt × speed_gate)

The requested local volume is:

ΔV_request = |h_brush − h_canvas| × A_pixel × weight × fraction

Here k is an exploratory exchange-rate coefficient, weight is a radial contact-profile weight, Δt is the segment duration and speed_gate is a smooth motion gate. The requested exchange is bounded by available source volume, remaining local brush capacity and (when configured) a total kinetic rate ceiling:

ΔV_accepted ≤ min(ΔV_request, V_source, V_destination_capacity, rate × Δt)

The implementation computes candidate transfers from the pre-segment state, then applies the accepted deltas. It tracks gross deposition and gross pickup separately; reporting only their net would hide bidirectional exchange.

### Scenario-only values

The following are experimental inputs chosen to expose behavior. None is calibrated or approved as an application default.

| Parameter | Scenario value |
|---|---:|
| Initial local brush load | 120 µm-equivalent |
| Local brush capacity | 180 µm-equivalent |
| Base canvas film for split case | 80 µm |
| Thick-canvas comparison | 160 µm |
| Exchange coefficient | 0.5 s⁻¹ |
| Motion-gate onset | 0.15 mm/s |
| Motion-gate full response | 0.50 mm/s |
| Near-equal deadband | 0.25 µm |
| Effective brush-reservoir area ratios | 2×, 4×, 8×, 16× |
| Optional kinetic ceiling case | 10,000 µm³/ms |

The split-contact scenario initializes one half of the canvas under the contact with no film and the other half with a 160 µm film. The brush starts at 80 µm-equivalent. This deliberately creates regions where the brush is locally richer and poorer than the canvas.

No coefficient is derived from impasto_depth, the transient optical relief ledger, or the current paint_depletion setting.

## Results

### Directional exchange

| Scenario | Deposited | Picked up | Net to canvas | Brush remaining |
|---|---:|---:|---:|---:|
| Blank canvas | 1.161 mm³ | 0 | +1.161 mm³ | 1.626 mm³ |
| Preloaded canvas (160 µm), brush at 20 µm-equivalent | 0 | 1.355 mm³ | −1.355 mm³ | 1.819 mm³ |
| Split canvas, brush at 80 µm-equivalent | 0.369 mm³ | 0.405 mm³ | −0.036 mm³ | 1.894 mm³ |

In the split case, both gross directions are nonzero within the same stroke. The simulation recorded 437,400 local contact updates and 5,889 active canvas pixels. This is the principal new result: a single scalar reservoir cannot express this local reversal of exchange direction.

### Volume accounting

The invariant is:

initial brush volume + initial canvas volume = final brush volume + final canvas volume

Measured absolute accounting errors:

| Scenario | Absolute mass-balance error |
|---|---:|
| Blank canvas | 0.000005722 µm³ |
| Preloaded canvas | 0.000009537 µm³ |
| Split contact | 0.000016212 µm³ |

The residuals are floating-point accumulation error relative to total volumes measured in billions of µm³. The tests enforce a relative tolerance against the initial total volume. Brush-local loads remain nonnegative and do not exceed their local capacity in the capacity test.

### Reservoir-area sensitivity

The model's output responds materially to the assumed brush-reservoir area:

| Effective area ratio | Deposited on blank canvas | Brush remaining |
|---:|---:|---:|
| 2× | 0.598 mm³ | 0.099 mm³ |
| 4× | 0.904 mm³ | 0.490 mm³ |
| 8× | 1.161 mm³ | 1.626 mm³ |
| 16× | 1.333 mm³ | 4.241 mm³ |

This sensitivity is a warning, not a calibration result. Without measuring the effective wet reservoir and its spatial distribution, choosing an area ratio by visual intuition would simply hide an arbitrary material-quantity assumption.

### Speed and motion gate

| Speed | Deposited on blank canvas |
|---:|---:|
| 0.25 mm/s | 1.016 mm³ |
| 1.00 mm/s | 1.161 mm³ |
| 4.00 mm/s | 0.437 mm³ |

The response is not assumed to be universally monotonic: the result depends on the chosen rate law, travel duration, contact samples and initial local state. It is only evidence that an explicit time/motion rule changes the amount transferred.

At zero motion, the gate-disabled comparison deposits 0.260 mm³, while the configured motion gate deposits zero. The latter avoids stationary “ooze” in this contact-only model. This gate is a heuristic and is not a substitute for a calibrated pressure/penetration and rheology model.

With a configured total transfer ceiling of 10,000 µm³/ms over 18,000 ms, deposition is limited to 0.180 mm³, consistent with the integrated rate bound.

### Input cadence

The study compares 30, 60, 120 and 240 Hz on the same physical straight path. The transfer result remains within the test's 8% relative acceptance band across those cadences. This is an initial stability check, not a general convergence proof: curved paths, rapidly changing pressure, changing tip orientation and nonuniform contact have not yet been established.

## Validation

Completed in the local workspace:

- Isolated study: **9/9 tests passed**.
- Standard engine crate: **134/134 tests passed** (99 library + 32 foundation + 3 stroke-path).
- material-profiling engine crate: **135/135 tests passed** (100 library + 32 foundation + 3 stroke-path).
- cargo fmt --check: passed.
- cargo check --example heightfield_oil_bidirectional_exchange_study: passed.
- Debug example execution: exit code 0.
- Release example execution: exit code 0; reported scenario values match the debug run.
- No new dependencies.

The existing manifest warning about the unused serde-wasm-bindgen dependency remains unrelated to this study.

## What this study does not prove

- The exchange coefficient, reservoir-area ratio, initial load, capacity, speed-gate thresholds and local film values are not calibrated against a physical brush or paint sample.
- The spatial brush is an abstract local reservoir, not a simulated bristle bundle. There is no elastic bristle deformation, penetration depth, pressure distribution, capillary transport or contact-patch lag.
- The current experiment uses a straight, horizontal, constant-orientation path. Rotating/curved contacts and collision-free brush-to-canvas cell mapping require their own verification.
- It tracks scalar material volume only. Pigment concentration, color mixing, binder/solvent ratios and pigment-mass conservation are not implemented.
- It does not simulate advection along the canvas, lateral redistribution, leveling, sagging, drying, oxidation or thixotropic recovery after pen-up.
- There is no persistence, tile storage, COW/history, serialization, compositor, selection/mask semantics or layer behavior in this benchmark.
- No visual claim is made about resemblance to physical oil painting. The benchmark verifies accounting and exposes parameter sensitivity.

## Architectural conclusions

1. **Keep brush material state and canvas material state separate.** A single per-stroke scalar load cannot represent local depletion and pickup in different contact regions.
2. **Model transfer as a spatial exchange operation with explicit deltas.** The operation should report material removed from the brush, added to the canvas, picked up from the canvas, and returned to the brush. A global mass ledger should reconcile both sides.
3. **Keep contact geometry distinct from material quantity.** The real DabInstance is useful for the current footprint, but it is not yet a complete physical-contact description. Optical relief remains a separate visual signal and is never converted to volume.
4. **Treat contact transfer and post-contact evolution as different stages.** Shear-dependent brushability, yield behavior and thixotropic recovery need separate calibrated models; they should not be collapsed into one coefficient.
5. **Do not integrate these scenario parameters into production.** The next evidence step is a controlled calibration experiment.

A future material-contact contract should carry, at minimum:

- timestamp and elapsed interval;
- stabilized path displacement and velocity vector;
- raw pressure, tilt and device/source metadata where available;
- brush tip geometry, orientation, measured contact footprint and penetration/contact deformation;
- brush-local material inventory/capacity and canvas-local surface state;
- calibrated transfer, pickup and rate constraints with explicit units;
- deterministic per-cell deltas and conservation diagnostics.

DabInstance alone is insufficient for this contract because it does not preserve all raw sensor values or the complete contact history. Sensor/contact information must be retained before it is reduced to a raster dab.

## Next evidence phase

Before selecting a physical law, build a repeatable calibration protocol:

1. Select and document a real brush, paint formulation, substrate and conditioning procedure. Record pigment/binder composition where known, brush dimensions and wet loading method.
2. Measure wet contact footprints at controlled normal loads and orientations. Use images with scale references and repeat each condition to estimate uncertainty.
3. Measure brush loading and transfer with mass or volume measurements before and after controlled strokes. Separate deposited paint from paint picked back up on retrace.
4. Repeat at controlled stroke speeds, dwell times, pressure ramps, directions and repeated passes. Record the actual time series rather than only start/end points.
5. Measure the resulting film-height profile and its evolution after pen-up. This provides a separate dataset for redistribution, leveling, yield and thixotropic recovery.
6. Fit candidate models against held-out measurements and report residuals, uncertainty and conservation error. Only then decide whether a simple exchange law is adequate or a richer rheological/contact model is required.

## Scope and repository impact

This commit adds only this research example and its report. It does not change production Rust sources, SurfaceStore, the oil renderer, layer storage, history/COW, document serialization, compositing or UI behavior. No production architecture decision or physical default is approved by the study.
