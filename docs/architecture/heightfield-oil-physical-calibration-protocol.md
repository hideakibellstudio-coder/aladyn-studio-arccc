# Physical calibration protocol for persistent oil paint

**Status:** calibration procedure and offline data contract prepared. No physical measurements have been captured. No transfer or rheology coefficients are approved.

## Purpose

This protocol defines how to obtain measurements that can replace scenario assumptions in the Heightfield oil studies. It separates three datasets that must not be collapsed into a single visual judgement:

1. **Brush/contact geometry:** what footprint a particular wet brush produces under a measured normal load and motion.
2. **Material exchange:** how much material leaves the brush, reaches the substrate, or is picked back up.
3. **Post-contact film evolution:** how the deposited height profile changes after the brush lifts.

The protocol is designed for a repeatable physical brush-and-paint experiment. It is not a requirement that the user already own laboratory equipment. Until measurements exist, the values in the digital studies remain exploratory.

## Evidence basis and limits

### Brush footprint and compliance

Karimov et al. (2024) describe a calibration procedure using a wet brush against matte/translucent acrylic, photographing the footprint from below, recording calibration strokes, and observing the brush from the side on video. They use the footprint to estimate the executable contact shape and curved calibration strokes to estimate contact-patch lag. Their experiment is based on a round brush, so its fitted equations and coefficients must not be transferred directly to Aladyn's flat-oil brush. The transferable lesson is the measurement strategy, not the numerical model.

- Article: https://doi.org/10.3390/robotics13060094
- Relevant sections: Materials and Methods; Results; Discussion: Recommended Calibration Algorithm.

### Paint transfer and material conservation

The IMPaSTo model (Baxter, Wendt and Lin, 2004) explicitly treats brush and canvas paint as separate spatial fields. Its transfer rules use local differences, require brush contact, reduce transfer at low tangential velocity, and conserve paint. It also separates physical paint evolution from optical appearance. This provides a computational reference for which observations a calibration should capture; its normalized parameter values are not physical constants and are not Aladyn defaults.

- Project and publication: https://gamma.cs.unc.edu/IMPASTO/
- Publication: Proceedings of NPAR 2004.

### Rheology and film measurement

de Viguerie et al. (2009) explain that paints may be shear-thinning, may exhibit yield stress, and may recover viscosity over time after shear stops. Their table gives illustrative shear-rate bands of 10^-3 to 10^-2 s^-1 for rest/settling, 10^-2 to 10^-1 s^-1 for leveling/sagging, and above 10^2 s^-1 for brushing. These are broad application ranges from that literature, not measured local shear rates for Aladyn or universal constants for every oil formulation. The authors measured rheological response over 0.04 to 2000 s^-1 and observed material-to-material variability even for nominally similar preparations. Therefore a single viscosity value or a single post-stroke photograph is not enough to identify the material response.

- Article: https://doi.org/10.1016/j.crhy.2009.08.006

The current edition, ISO 2808:2019, describes a gravimetric approach for mean wet-film thickness using coating mass, material density and coated area. ISO records the 2019 edition as reviewed and confirmed in 2026. The method is generally applicable only when the coating has a low proportion of highly volatile material, because evaporation changes the measured mass. The standard also emphasizes that measurement timing matters.

- Standard reference: ISO 2808:2019, Paints and varnishes - Determination of film thickness (current edition; reviewed and confirmed in 2026).
- Official ISO status: https://www.iso.org/cms/live/live/en/sites/isoorg/contents/data/standard/07/15/71583.html?browse=tc
- Public technical extract of the 2019 gravimetric method: https://www.iteh.fr/catalog/standards/iso/c7cf7cf8-dc3c-44ae-859c-d23c57debccd/iso-2808-2019

## Required session controls

Every session must identify the exact paint batch/formulation, medium and solvent additions, brush, substrate, wetting procedure, environmental conditions and measuring instruments.

Keep these controls fixed within a comparison block:

- One paint batch and one recorded formulation.
- One identified brush with a defined wetting/immersion procedure.
- One substrate type and surface preparation.
- A fixed temperature and recorded relative humidity.
- The same weighing container/holder and tare procedure.
- A fixed delay between stopping the stroke and weighing each item.
- A documented cleaning/reloading procedure between independent repetitions.

Do not pool observations from different brush shapes, paint batches, solvent ratios, substrates or conditioning times as if they were repetitions of the same condition.

Use a scale whose resolution is small relative to the transferred mass. As an initial screening rule, aim for the expected mass change to be at least 10 times the scale resolution. This is a practical signal-to-resolution target for this experiment, not an ISO requirement. If a brush transfers only a few milligrams and the available scale resolves 1 mg, the result is not sufficiently resolved for fitting a transfer law.

Record the resolution and calibration status of the balance. If a density measurement is uncertain, record its uncertainty rather than rounding it away.

## Track A â€” wet brush contact footprint

### Equipment

- A matte/translucent plate or glass/acrylic surface that allows the contact patch to be photographed from below.
- A fixed camera with macro capability and rigid support.
- A scale reference in the same plane as the footprint.
- A means of applying repeatable normal force and recording it in newtons. A calibrated force sensor is preferred; a guided holder and known masses can be used for an initial controlled fixture, provided friction and the total moving mass are accounted for.
- A side camera or a second view if contact-patch lag is to be measured.

A flat brush should be measured in its actual orientation. Do not reduce a flat footprint to a circle or import a round-brush compliance curve.

### Procedure

1. Photograph the dry or conditioned brush tip as a reference, then apply the recorded wetting procedure.
2. Record immersion depth, dwell time, drain time and any excess-paint removal. These are controlled inputs because the amount of paint retained by the bristles affects the footprint.
3. Place the wet brush against the translucent surface at a measured normal load. Capture the contact patch from below without moving the camera.
4. Repeat at at least three measured normal-load levels spanning the intended working range. Record brush orientation for each observation.
5. Repeat each condition at least five times for an initial repeatability screen. Reload and recondition the brush using the same procedure before each independent repetition.
6. Include straight strokes and a direction-change/turning stroke. Record the brush handle path and the visible contact-patch path separately.
7. Capture side-view video when the relation between brush tip, ferrule/handle and contact-patch center is required.

### Measurements

For each footprint, record:

- normal load in newtons;
- brush orientation;
- measured footprint area, width and length in millimeters;
- footprint centroid relative to the brush handle/root;
- brush wetting/immersion state;
- camera scale in micrometers per pixel and image/video reference;
- repetition index and elapsed time since loading.

Do not call normal_force / footprint_area the local pressure distribution. It is only a mean contact-pressure estimate. It cannot recover the bristle-level pressure field.

### Acceptance checks

- Pixel scale is calibrated in the footprint plane.
- Camera and substrate remain fixed during each comparison block.
- Repeated footprints show a measured spread; report mean, standard deviation and outliers instead of selecting one attractive example.
- Footprint area/shape changes monotonically only if the actual measurements show that behavior. Do not force a polynomial or a monotonic fit by assumption.
- A turning-stroke contact path is measured independently from the handle path.

The cited 2024 paper itself reports scatter and compares fitting errors between measurement methods. Calibration uncertainty is therefore part of the result, not an optional note.

## Track B â€” deposited and picked-up material

### Density measurement

Measure the density of the exact paint-plus-medium formulation used in the stroke trials. Use a known volume and a calibrated mass measurement, repeating the determination. Record the method and uncertainty. If solvent or another volatile component is added, record its amount and the elapsed time between mixing, density measurement and use.

Do not substitute a generic density for oil paint. Pigment, binder, filler and medium composition differ.

### Gravimetric deposition trial

For a blank, pre-weighed substrate coupon:

1. Measure its exposed coated area in square millimeters.
2. Weigh the conditioned, loaded brush immediately before the stroke using the same holder/container tare.
3. Execute one stroke with recorded normal force, speed, path length, orientation and wetting state.
4. Weigh the brush and coupon after a fixed, recorded delay.
5. In parallel, prepare an unbrushed witness film with the same formulation and exposed area, and measure its mass loss over the same elapsed interval. This provides an evaporation control; it is only a correction estimate if the witness film is genuinely comparable.
6. Repeat with a freshly reloaded brush and a new or identically prepared coupon.

A low-volatile formulation is preferable for the first mass-balance trials. If the witness correction is a large fraction of the apparent transfer, the trial should be marked inconclusive rather than over-corrected.

### Gravimetric pickup trial

Prepare a standardized wet film on a separate coupon. Record its initial mass, exposed area, density and age/time since application. Weigh the loaded brush, perform a single pickup stroke, then weigh both the brush and the coupon using the same timing and witness-film control.

Keep pickup trials separate from blank-surface deposition trials initially. This makes direction and mass closure identifiable before attempting a mixed contact experiment.

### Mixed exchange trial

Only after the one-way tests are repeatable, prepare a surface with at least two measured regions: a clean/low-film region and a preloaded-film region. Run a single continuous contact over both. Record spatial height measurements before and after the stroke for each region, plus total brush and coupon masses.

A total brush/coupon mass change only reveals net exchange. It cannot distinguish simultaneous local deposition and pickup. That distinction requires regional height/profile measurements or physically isolated regions weighed independently.

### Unit conversions used by the analyzer

With mass difference in milligrams, density in grams per cubic centimeter and area in square millimeters:

- volume_mm3 = mass_difference_mg / density_g_cm3
- mean_wet_film_delta_um = 1000 Ã— corrected_surface_mass_gain_mg / (density_g_cm3 Ã— coated_area_mm2)

For each trial, define:

- brush_mass_loss = initial_brush_mass âˆ’ final_brush_mass (positive means material left the brush);
- observed_surface_gain = final_surface_mass âˆ’ initial_surface_mass;
- corrected_surface_gain = observed_surface_gain + witness_mass_loss;
- mass_closure_residual = brush_mass_loss âˆ’ corrected_surface_gain.

If no witness correction is available, omit it and report that volatile loss is uncorrected. A residual inside the analyzer's instrument-resolution floor is only a screening check; it is not proof of mass conservation beyond the measurement uncertainties in density, area, timing, handling and evaporation.

The offline analyzer uses a conservative floor of two balance resolutions for four direct mass readings, or three resolutions when a separate witness mass difference is supplied. This is a simple worst-case quantization screen, not a statistical confidence interval and not a replacement for a full uncertainty budget.

## Track C â€” post-contact film profile

Measure material profile after the brush lifts, independently from the amount transferred during contact.

Preferred instrument: a calibrated 3D optical profilometer or another height-measurement method with documented vertical and lateral resolution. A side-view macro photograph can document gross behavior but is not a reliable height measurement unless its geometry and scale have been calibrated.

For the same stroke and the same spatial window, acquire profiles at a predefined sequence such as:

- as soon as the instrument can reliably scan after pen-up;
- 1 s;
- 10 s;
- 60 s;
- 10 min;
- 60 min.

These are proposed sampling times for an initial short-term leveling study, not universal physical time constants. If the material changes slowly, extend the observation window. Record actual timestamps rather than labeling scans with intended time only.

For each scan, preserve the raw profile and calculate mean height, maximum height, covered area and a roughness metric using the same region and thresholding rule. Keep the same profile_window_id on every scan in one time series; the analyzer rejects mixed window IDs. Do not compare mean height from changing/nonmatching regions as if it were conserved volume. When possible, integrate the full height profile over a fixed region to estimate volume redistribution.

A later drying/curing study is a separate experiment; it must not be inferred from the first hour of a wet-film profile.

## Initial staged experiment matrix

Avoid a huge factorial experiment before confirming that the apparatus is repeatable. Use staged screening:

| Stage | Controlled factors | Initial levels |
|---|---|---|
| A1 â€” footprint | Normal load | 3 levels |
| A2 â€” footprint dynamics | Straight vs direction-change; orientation | 2 path types, at least 2 orientations |
| B1 â€” deposition | Speed at one fixed load and loading procedure | Slow, middle, fast |
| B2 â€” pickup | Speed at one fixed pre-film thickness and age | Slow, middle, fast |
| B3 â€” material load | Brush wetting/immersion procedure | 2 controlled levels |
| C1 â€” film evolution | Time after pen-up | 6 time points above |
| B4 â€” mixed exchange | Clean and preloaded regions under one contact | 1 controlled split-surface condition |

Use at least five independent repetitions per initial condition for a first repeatability screen. Randomize condition order within practical blocks so that paint age, brush conditioning or temperature drift do not always correlate with one condition. Five repetitions are a starting screen, not a universal sample-size guarantee; increase them if observed variance or uncertainty is too high.

Do not vary load, speed, paint formulation, wetting depth and brush type all at once. First establish repeatability, then change one controlled factor or use a deliberately designed factorial experiment.

## Calibration session data contract

The data format is versioned:

- Schema: heightfield-oil-calibration-session.schema.json
- Empty session template: heightfield-oil-calibration-session.template.json
- Offline analyzer: crates/aladyn-engine/examples/heightfield_oil_calibration_analyzer.rs

A session identifies material, brush, substrate, instrumentation, environment and trials. Each trial records its type, repeat index and any measured force, path, mass, footprint, regional profile and post-pen-up profile data.

The template contains placeholders only and **must not be treated as a measurement**. Replace them with observed data. A schema-valid file can still contain poor measurements; validity means only that its structure and units can be interpreted.

Run the analyzer:

    cargo run --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_oil_calibration_analyzer -- path/to/session.json

The analyzer reports brush-side and substrate-side signed volumes, mean film-thickness change, mass-closure residual, regional gross deposition/pickup where measured, and first-to-last profile-height retention where at least two scans exist. It does not fit transfer coefficients, estimate a constitutive rheology law, or approve physical parameters.

Its unit-test fixtures are explicitly synthetic and validate arithmetic only.

## Data quality gates before fitting

A trial set is eligible for candidate-model fitting only when:

1. Material, brush, substrate, environment, instrument resolution and measurement method are fully identified.
2. Each condition has independent repetitions and the repeatability/uncertainty is reported.
3. Transferred mass is sufficiently above the instrument resolution.
4. Witness correction is measured when relevant, and its limitations are documented.
5. Brush-side and substrate-side transfer agree within a complete uncertainty budget, not merely a convenient tolerance.
6. For mixed exchange, regional measurements show where the film increased and decreased; a net mass alone is insufficient.
7. The timestamped film profiles use a consistent measurement window and instrument calibration.
8. Training and held-out trials are separated before fitting. A model is not judged on the same trials used to estimate its coefficients.

If these conditions are not met, retain the session as exploratory evidence and do not promote fitted coefficients.

## Implications for Aladyn's architecture

The next production-facing material contract will need to distinguish:

- input sensor observations from derived dab geometry;
- brush-local material inventory from canvas-local film state;
- contact footprint/deformation from transfer amount;
- transfer and pickup during contact from post-contact film evolution;
- measured quantities with units and uncertainty from tunable visual controls.

The physical brush tests will not directly map a tablet's normalized pressure to newtons. If that mapping is desired, the device's raw pressure stream must be recorded alongside a controlled physical force measurement. A tablet pressure value of 0.75 is not a physical load of 0.75 N.

The current DabInstance does not carry a complete raw sensor history, contact force, contact deformation, or measured wet brush reservoir. Do not solve those missing inputs by multiplying impasto_depth or the transient renderer relief by an arbitrary thickness factor.

Only after the calibration data pass the quality gates should we compare transfer laws and decide whether to integrate an exchange operation into SurfaceStore.

## Current status

- Protocol: prepared.
- Versioned session schema: prepared.
- Empty JSON template: prepared.
- Offline analyzer: implemented and unit-tested with synthetic arithmetic fixtures.
- Physical dataset: **not yet captured**.
- Calibrated transfer law: **not selected**.
- Production integration: **not authorized by this evidence stage**.
