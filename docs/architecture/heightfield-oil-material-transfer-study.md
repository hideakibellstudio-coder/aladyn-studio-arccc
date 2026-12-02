# Oil material transfer study — real renderer evidence

**Status:** isolated research benchmark completed. Physical-volume conversion and production integration are not approved.

## Objective

Test whether the current oil input/rendering path can provide a defensible delta_volume_um3 for the persistent SurfaceStore, without treating an optical relief signal as physical thickness.

The benchmark exercises the actual path:

PointerSample → BrushEngine::build_dabs_for_sample → DabInstance → OilSweptStrokeRenderer → StrokeInkLedger

It does not synthesize a relief field, modify the production renderer, or write into SurfaceStore.

## Method

- Canvas: 768 × 256 pixels; tile size: 128 × 128.
- Straight swept path: (128, 128) to (640, 128), length 512 px.
- Preset: flat-oil-impasto, obtained from BrushPresetEngine.
- Each normal case uses 129 pointer samples. Cadence cases use the sample counts corresponding to 30, 60, 120 and 240 Hz over the same 1024 ms path.
- The real BrushEngine::build_dabs_for_sample maps pressure, optional velocity, and tilt into DabInstance. The real swept renderer writes the per-stroke StrokeInkLedger.
- Texture strength and wet mix are set to zero in this study to isolate the relief channel. Brush geometry and oil material behavior otherwise use the real preset.
- The metric relief_integral_px2 is Σ ledger.coverage[i] on a one-pixel² grid. It is a dimensionless relief integral over pixel area, **not volume**.
- A deterministic FNV-1a fingerprint covers every coverage value in fixed tile order.

The release executable completed successfully. The example has nine isolated regression tests.

## Results

### 1. Pressure changes the swept footprint, not a material-volume reservoir

The canonical Flat Oil preset has:
- size_px = 36
- min_size_ratio = 0.30
- pressure_size = true
- pressure_opacity = false
- no PencilParams tilt contract
- no velocity size curve and no velocity-to-flow modulation

BrushEngine::calculate_size_factor maps raw pressure linearly for this preset: 0.30 + 0.70 × pressure. The dab receives the resulting radius; raw pressure is not retained in DabInstance.

| Pressure | Effective radius | Dab opacity | Active relief pixels | Relief integral |
|---:|---:|---:|---:|---:|
| 0.10 | 6.660 px | 0.8075 | 5,198 | 2,065.250 px² |
| 0.25 | 8.550 px | 0.8075 | 6,489 | 2,635.024 px² |
| 0.50 | 11.700 px | 0.8075 | 9,050 | 3,620.480 px² |
| 0.75 | 14.850 px | 0.8075 | 11,316 | 4,623.452 px² |
| 1.00 | 18.000 px | 0.8075 | 14,392 | 5,632.713 px² |

The integrated relief increases with the effective footprint. The peak remains near 0.71 for these cases but is not mathematically invariant: raster sampling and effective geometry change its measured value. No constant peak rule is assumed.

### 2. impasto_depth is a relief gain, not thickness in micrometers

| impasto_depth | Peak relief | Relief integral |
|---:|---:|---:|
| 0.00 | 0.000000 | 0.000 px² |
| 0.25 | 0.271910 | 2,166.418 px² |
| 0.65 | 0.706965 | 5,632.713 px² |
| 1.00 | 1.087638 | 8,665.717 px² |

The output can exceed 1.0. Consequently, the ledger's coverage field is not a probability or a normalized [0, 1] occupancy value. It is a nonnegative dimensionless relief signal. It has no calibrated mapping to µm.

### 3. paint_depletion is a distance fade, not a finite reservoir

| paint_depletion | Active relief pixels | Relief integral |
|---:|---:|---:|
| 0.00 | 14,392 | 6,007.753 px² |
| 0.15 | 14,392 | 5,632.713 px² |
| 0.50 | 14,211 | 3,362.284 px² |
| 1.00 | 7,615 | 1,729.069 px² |

The renderer calls paint_load_factor(distance_px, preset.size_px, depletion). At depletion strength 1, the scalar fades to zero after eight preset brush diameters. With a 36 px preset that distance is 288 px.

This factor does not represent an initial load in µm³, does not track consumed material, and does not debit a brush reservoir. It is a deterministic gain based on traveled distance.

### 4. Viscosity and grooves reshape the relief

**Viscosity**

| Viscosity | Peak relief | Relief integral |
|---:|---:|---:|
| 0.00 | 0.568947 | 4,742.393 px² |
| 0.50 | 0.659623 | 5,335.832 px² |
| 1.00 | 0.756067 | 5,929.709 px² |

In this renderer, viscosity increases both relief_retention and groove_retention. This is the behavior of the current artistic model, not evidence that a physical fluid transfers more volume at higher viscosity.

**Bristle grooves**

| Groove strength | Peak relief | Relief integral |
|---:|---:|---:|
| 0.00 | 0.616705 | 5,633.303 px² |
| 0.55 | 0.706965 | 5,632.713 px² |
| 1.00 | 0.786197 | 5,656.020 px² |

Groove strength changes local peaks and distribution considerably, while the integral changes comparatively little. This supports treating the bristle pattern as a shape signal rather than treating every local relief increase as additional paint volume.

### 5. Brush diameter changes the occupied footprint

| Preset diameter | Effective radius | Relief integral |
|---:|---:|---:|
| 18 px | 9 px | 2,331.385 px² |
| 36 px | 18 px | 5,632.713 px² |
| 72 px | 36 px | 12,184.424 px² |

The stroke length is fixed. The wider brush distributes its relief across a wider swept footprint.

### 6. Tilt currently has no effect on the oil preset

| Input | Peak relief | Relief integral | Coverage hash |
|---|---:|---:|---|
| Upright (0, 0) | 0.706965 | 5,632.713 px² | 794e9cc1ffd833af |
| Tilted (72, -48) | 0.706965 | 5,632.713 px² | 794e9cc1ffd833af |

The hashes are bitwise identical. BrushEngine::build_dabs_for_sample only applies its current tilt radius/angle/roundness transformation when preset.pencil_params.tilt_shading_enabled is true. The Flat Oil preset has no PencilParams, so those input signals are currently ignored for oil.

This is a real capability gap for a future physical oil brush, not a reason to reuse pencil-specific parameter semantics.

### 7. Opacity is not a height input

A diagnostic run toggled pressure_opacity while keeping pressure, geometry, material parameters, and path identical.

- With pressure-opacity disabled: dab opacity remained 0.8075.
- With pressure-opacity enabled: dab opacity varied from 0.4684 to 0.7833.
- Both runs produced the exact same relief integral (4,122.619 px²) and coverage hash (50c45d6459fe91f1).

The swept relief expression does not multiply DabInstance.opacity into its height. Opacity controls the optical color write, not persistent material quantity.

### 8. Speed and input cadence are not material variables in the current preset

For identical spatial samples and geometry, timestamp speeds of 0.05, 0.50, and 2.00 px/ms produced the same coverage hash and metrics.

For the same straight trajectory at 30, 60, 120, and 240 Hz, all runs produced the same hash:

794e9cc1ffd833af

This confirms deterministic subdivision invariance for this tested straight path. It does not establish the same result for every curved trajectory or every future velocity-dependent preset. The current Flat Oil preset has no velocity size curve and no velocity-to-flow modulation, so elapsed time does not affect its relief output.

### 9. Independent strokes do not create a persistent height history

Two independent renders of the same path, each with a new renderer and a new StrokeInkLedger, produced identical relief hashes and integrals.

Within one stroke, the renderer fuses overlap using:

fused_height = max(previous_height, height)

That is an idempotent per-stroke relief union. It deliberately prevents repeated overlapping dabs from building unbounded optical height. The next stroke starts with a new ledger. This is not a persistent material accumulation model.

## Architectural findings

1. **Do not convert StrokeInkLedger.coverage directly to µm.** The field is dimensionless, can exceed 1.0, and is built for visual relief and shading.
2. **Do not convert relief_integral_px2 directly to µm³.** It has no physical volume unit and no empirically calibrated thickness scale.
3. **Do not interpret paint_depletion as reservoir volume.** It is a distance fade with no load capacity or mass balance.
4. **Do not treat opacity as material amount.** The experiment proves opacity can change with the relief field remaining bitwise identical.
5. **Do not claim tilt or speed-dependent oil physics exists.** The current Flat Oil path does not forward tilt into oil geometry and has no active velocity response.
6. **Keep relief shape and material quantity as separate concepts.** The current field can potentially provide a spatial weight or shape profile, but an independently defined physical transfer quantity must supply the total volume_um3.
7. **Keep all findings isolated.** No production renderer, RasterLayerNode, history, compositor, serializer, .lumen format, or SurfaceStore code was changed.

## Next architecture proof

Before production integration, design and test an explicit material transfer contract with separate inputs:

- **Shape profile:** a nonnegative spatial distribution derived from the real oil brush geometry and relief model.
- **Material quantity:** a separately calibrated volume supply in µm³, with a clearly defined source and update rule.
- **Input dynamics:** pressure and tilt must remain available to the material model where they have an explicit contract; effective dab radius alone cannot represent every sensor-dependent physical effect.
- **Motion:** speed and distance must be separate quantities if the material model needs both time-dependent flow and path-distance depletion.
- **Conservation:** deposited volume must equal the integrated increase in the persistent surface, while any pickup, redistribution, or removal must be accounted for explicitly.

The next step is not to assign an arbitrary µm per relief unit. It is to define the source of paint volume (tool reservoir / load), determine which controls affect the amount versus the spatial profile, and benchmark the mass balance against that contract.
