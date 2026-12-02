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

ISO 8655-6:2022 is a standard for gravimetric testing of piston-operated volumetric apparatus, not a paint-film standard. Its evaporation section nevertheless provides a relevant metrology principle: determine evaporation experimentally, correct the readings, and include correction uncertainty in the measurement uncertainty. We adopt that principle only; ISO 8655-6 does not govern this paint experiment.

- Reference: ISO 8655-6:2022, clause 7.3: https://www.iteh.eu/catalog/standards/sist/004284ae-57b0-41ea-9322-eaa36637c3b5/sist-en-iso-8655-6-2022

### Repeatability and uncertainty of the mean

NIST TN 1297 describes a Type-A evaluation from independent observations under the same measurement conditions and gives the standard deviation of the mean as the corresponding standard uncertainty component. This supports reporting `s / sqrt(n)` alongside, not instead of, sample standard deviation. It does not justify treating that component as a complete uncertainty budget.

- NIST TN 1297, §3 and Appendix A: https://www.nist.gov/pml/nist-technical-note-1297/nist-tn-1297-3-type-evaluation-standard-uncertainty
- NIST/SEMATECH Engineering Statistics Handbook, Measurement Process Characterization: https://www.itl.nist.gov/div898/handbook/mpc/section1/mpc114.htm

NIST's measurement-process guidance distinguishes short-term repeatability from day-to-day variability. Accordingly, a set of trials captured in one session must not be presented as evidence of between-day reproducibility.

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
5. Prepare a surface evaporation witness with the same formulation, substrate, coated area (within 1%), wet-film application method and nominal wet loading. Weigh it before and after the same elapsed interval. Record both masses, area, elapsed time and how the witness was matched.
6. Run a separate no-contact loaded-brush witness. Use the same brush type and wetting/loading procedure, keep it in the same orientation and environment, and reproduce the trial trajectory and speed in air without contacting a surface where the apparatus permits. Weigh it before and after the same elapsed interval. Record both masses and the control method. This estimates loss from the loaded brush itself while it is not transferring material; movement in air is used to approximate the exposure/airflow of the real stroke.
7. Repeat with a freshly reloaded brush and a new or identically prepared coupon. Repeat both witness controls so their variability can be estimated.

A low-volatile formulation is preferable for the first mass-balance trials. Both witness durations must match the actual stroke-and-weigh interval within 1%; the surface witness area must match the trial's coated area within 1%. The analyzer rejects mismatched timing or surface area rather than scaling a witness result through an assumed time/area law. If witness losses vary substantially between repetitions, widen the recorded uncertainty bound or mark the trial inconclusive rather than over-correcting.

The surface witness has an additional temporal-history limitation. In a deposition trial, the actual wet film is laid down progressively during the stroke, while a pre-coated static witness can be exposed for the entire interval. That static witness can overestimate the evaporation affecting the newly deposited material. Prefer a witness application that reproduces the trial's deposition timing/profile. If only a pre-coated full-interval witness is possible, treat its loss as an upper-bound control and include the temporal-history mismatch in `uncertainty_bound_mg`; do not present the corrected transfer as an exact value or use the trial for model fitting until that uncertainty is bounded. For pickup, the actual surface film is already present at the start, so a pre-coated witness of matching film age is more directly comparable. Mixed exchange still needs local before/after profiles; a single uniform witness cannot reproduce its spatial history.

### Gravimetric pickup trial

Prepare a standardized wet film on a separate coupon. Record its initial mass, exposed area, density and age/time since application. Weigh the loaded brush, perform a single pickup stroke, then weigh both the brush and the coupon using the same timing, a matched no-contact loaded-brush witness and a matched unbrushed surface witness.

Keep pickup trials separate from blank-surface deposition trials initially. This makes direction and mass closure identifiable before attempting a mixed contact experiment.

### Mixed exchange trial

Only after the one-way tests are repeatable, prepare a surface with at least two measured regions: a clean/low-film region and a preloaded-film region. Run a single continuous contact over both. Record spatial height measurements before and after the stroke for each region, plus total brush and coupon masses.

A total brush/coupon mass change only reveals net exchange. It cannot distinguish simultaneous local deposition and pickup. That distinction requires regional height/profile measurements or physically isolated regions weighed independently.

### Unit conversions used by the analyzer

With mass difference in milligrams, density in grams per cubic centimeter and area in square millimeters:

- volume_mm3 = mass_difference_mg / density_g_cm3
- mean_wet_film_delta_um = 1000 * surface_transfer_mass_mg / (density_g_cm3 * coated_area_mm2)

For each transfer trial, record two independent evaporation controls in the `evaporation_controls` object: `brush_witness` and `surface_witness`. Each stores initial/final masses, elapsed time, a method description and an absolute uncertainty bound. The surface witness also stores its coated area. These are measured controls, not default constants. A control loss is its initial mass minus its final mass.

Define the corrected transfer masses:

- observed_brush_loss = initial_brush_mass - final_brush_mass;
- brush_evaporation_loss = brush_witness_initial_mass - brush_witness_final_mass;
- brush_transfer_mass = observed_brush_loss - brush_evaporation_loss;
- observed_surface_gain = final_surface_mass - initial_surface_mass;
- surface_evaporation_loss = surface_witness_initial_mass - surface_witness_final_mass;
- surface_transfer_mass = observed_surface_gain + surface_evaporation_loss;
- mass_closure_residual = brush_transfer_mass - surface_transfer_mass.

The signs remain meaningful for pickup: a brush gain makes `observed_brush_loss` negative, and a surface loss makes `observed_surface_gain` negative. Corrected mass and volume values are witness-adjusted estimates whose uncertainty bounds must include control mismatch, not exact observations. The independent controls estimate loss from each side while no transfer is taking place. The brush-witness mass is the complete loaded brush/control assembly; the surface-witness mass is the pre-coated witness specimen including its substrate. They are only valid corrections when their material, wetting/loading, surface, area, exposure and timing are genuinely comparable to the trial; control-to-trial mismatch and run-to-run spread belong in the recorded uncertainty bounds.

The analyzer requires both witnesses. It requires each witness duration to match the trial duration within 1%, and the surface witness area to match the trial's coated area within 1%. It does not rescale a control across mismatched durations or areas. The witness `method` fields must state the actual matching procedure. The `uncertainty_bound_mg` values must cover witness repeatability and mismatch to the real trial, but must exclude balance quantization because that is already counted separately. A value of zero asserts that no additional control uncertainty remains beyond the balance-resolution term; do not enter zero just because the uncertainty is unknown.

The mass-closure screening envelope is `4 * scale_resolution_mg + brush_control_uncertainty_bound_mg + surface_control_uncertainty_bound_mg`. Eight balance readings contribute up to four resolution steps under a worst-case quantization bound; the two additional absolute control-uncertainty bounds are then added linearly. This is deliberately a conservative screening envelope, not a statistical confidence interval. It does not yet propagate density uncertainty, coated-area uncertainty, force uncertainty or height-sensor uncertainty. A residual inside the envelope is not proof of mass conservation or physical model validity.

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

### Full areal scan artifact and temporal comparison contract

Scalar mean_height_um and max_height_um values are signed coordinates relative to the explicitly identified profile reference plane; they are not constrained to be nonnegative. max_height_um remains the maximum sampled value and therefore must be greater than or equal to mean_height_um. surface_rms_um remains nonnegative. These scalar values are not substitutes for the spatial field. When the instrument produces areal topography, preserve its original native scan in scan_path and create a separate normalized height grid referenced by areal_scan.grid_path. Record lowercase SHA-256 digests for both artifacts as source_sha256 and areal_scan.grid_sha256. The analyzer verifies both digests before using a scan and rejects changed files. Never overwrite the native source export. The session JSON carries coordinate and unit metadata; the grid file carries only the sampled height matrix.

The first normalized exchange format is aladyn-height-grid-csv-v1:

- UTF-8 text with the exact first line ALADYN_HEIGHT_GRID_CSV_V1.
- Exactly height_samples following rows and width_samples comma-separated columns per row.
- Values are finite signed heights in micrometers relative to the declared reference_plane_id; NA denotes a missing sample. Decimal separator is a period.
- Columns increase in +X. Rows increase in +Y, with X varying fastest (row-major).
- origin_x_mm and origin_y_mm locate the first sample; spacing_x_mm and spacing_y_mm are sample pitch. All scans in one time series share dimensions, origin, pitch, coordinate frame, reference plane and profile_window_id.
- Both normalized grid and original native file paths are relative to the session JSON directory. The analyzer rejects parent traversal and paths resolving outside the session folder. SHA-256 checksums bind the session metadata to the exact native and normalized file contents. The first implementation caps one grid at 4,194,304 samples (2048 x 2048) and one normalized grid file at 128 MiB, whichever limit is reached first. Both limits are checked before unbounded allocation or reading; the analyzer retains only baseline, previous and current decoded grids.

Version 1 supports only a fixture-locked setup. It does not estimate transforms, run ICP, re-register on changing paint, resample different grids, interpolate NA holes, or apply leveling/filtering. The same fixture, orientation and height datum must be preserved for every time point. registration_uncertainty_xy_um is exposed per scan but is not propagated into volume uncertainty.

For each scan pair, the analyzer integrates the later-minus-earlier height field over cells whose four corner samples are valid in both scans. The declared within-cell model is bilinear interpolation of those four measured corner heights; this is a numerical surface assumption, not a claim that the physical film between samples is known exactly. No cell is formed across an NA sample.

The cell integrals use methods appropriate to each metric: the signed mean is the exact area mean of the bilinear interpolant; mean-square height (and therefore RMS) is integrated by tensor-product 2x2 Gauss-Legendre quadrature, exact for the square of a bilinear function; and absolute height, positive deposition and negative pickup are integrated by splitting at zero crossings and evaluating the resulting clipped bilinear integrals in closed form. These absolute/gross metrics are not calculated by clipping or taking absolute values at the four corners and then averaging them. This distinction matters for cells where the interpolated surface changes sign between samples. Maximum node deposition/pickup remain sampled-node extrema, not a continuous-surface extremum estimate.

The report includes valid-area coverage, signed/absolute/RMS height change, maximum node deposition and pickup, net volume change, gross positive volume and gross negative volume. Incomplete cells are excluded; no hidden interpolation or hole filling occurs. Each later scan is compared with both the preceding scan and the first scan, keeping local change separate from cumulative change.

The raw-grid RMS difference is not ISO Sq. ISO 25178-2 defines areal surface texture parameters on a scale-limited surface, and ISO 16610-61 describes Gaussian areal filtering to separate spatial wavelength components. Until a filtering/nesting-index procedure and instrument bandwidth are selected, this analyzer reports raw map differences only; it does not claim standardized texture parameters or roughness compliance.

- ISO 25178-2:2021, official standard record: https://www.iso.org/standard/74591.html
- ISO 16610-61:2015, official standard record: https://www.iso.org/standard/60813.html

Run the spatial analyzer:

    cargo run --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_oil_profile_evolution_analyzer -- path/to/session.json

Scalar-only legacy profile series remain valid and are not spatially analyzed by this example.

### Offline X3P importer V1

The first native-format adapter is an offline Rust example, not part of the engine's normal/runtime dependency graph:

    cargo run --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_x3p_importer -- --session-dir <existing-session-folder> --input <relative-scan.x3p> --grid <relative-output-grid.csv> --metadata <relative-output-scan.json> --profile-window-id <fixed-window-id> --delay-after-pen-up-ms <milliseconds> --coordinate-frame-id <instrument-fixture-frame> --reference-plane-id <measured-plane-id> --reference-plane-z-um <absolute-reference-Z-in-um> --registration-uncertainty-xy-um <measured-bound>

All input/output paths are relative to an existing session directory, and each output parent directory must already exist. The importer refuses path traversal, symlinks/reparse points on the input path or output parent paths, existing output files and files that resolve outside the session folder. It never extracts the ZIP to disk and never modifies the native X3P. The original archive remains the immutable scan_path artifact; the importer creates one normalized grid and one JSON object intended to be copied as a single item in trials[].profile_measurements.

V1 is intentionally a constrained interchange adapter, not a general X3P implementation:

- Requires root-level main.xml and md5checksum.hex, and verifies the XML MD5 plus the binary point-data MD5 declared in XML. It computes SHA-256 for the complete native archive and for the normalized grid. Predefined XML entities and numeric character references are decoded; DTD declarations and custom named entities are rejected.
- Accepts only FeatureType=SUR, SizeZ=1, incremental X/Y axes, absolute Z, dimensions from 2 to 2048 samples per edge, and at most 4,194,304 points. Supported binary Z types are int16 (I), int32 (L), float32 (F) and float64 (D), in the X3P little-endian byte order.
- Supports two distinct absolute-Z encodings. For the base ISO 25178-72:2017 representation identified by ISO 5436:2000 (including the historical ISO5436 - 2000 spelling found in reference files), absolute Z samples are already dimensional coordinates in metres; the importer does not multiply them by CZ/Increment. A nonzero legacy Z offset is rejected pending separate coordinate-origin verification. For Amendment 1:2020, identified by ISO25178-72:2017/DAM1, stored absolute Z values are dimensionless and the conversion is Z_global_m = Z_raw * CZ/Increment + CZ/Offset. Unknown Revision strings are rejected. An empty/missing Z Offset is treated as zero only for the legacy ISO 5436:2000 representation, matching the sample-land fixture; the DAM1 representation requires an explicit CZ/Offset, including when its value is zero.
- X/Y incremental coordinates are converted using their metre increments and offsets. The importer preserves the stored row order and X-fastest sample order. It records any source Origin label but does not infer a reflection/rotation from it. A single declared coordinate_frame_id must describe that exact fixture orientation for every scan in a comparison series.
- Any Rotation element or ValidPointsLink is rejected. V1 does not apply coordinate rotations, mirrored axes, packed validity maps, resampling, interpolation or leveling. A binary floating-point NaN is treated as a missing point and emitted as NA; positive/negative infinity is rejected. Vendor auxiliary entries such as PNG overlays are preserved in the original archive and recorded in source_metadata, but are not treated as validity masks.
- The operator must supply the measured absolute Z coordinate of the reference plane (reference_plane_z_um) and its identity (reference_plane_id). The height exported to Aladyn is Z_global - Z_reference. The importer does not assume that zero is the physical substrate surface. coordinate_frame_id, profile-window identity, time after pen-up and XY registration uncertainty are also required inputs; uncertainty must come from the measurement setup, not a convenient placeholder.
- mean_height_um in the JSON sidecar is the arithmetic mean of valid sampled nodes, and max_height_um is the maximum valid sampled node. They are sample statistics, not area-weighted continuous-surface integrals. The temporal analyzer separately computes its bilinear cell integrals from the normalized grid.
- A sidecar carries revision-specific Z encoding, source axis metadata, reference-plane value, valid/missing sample counts, both embedded MD5 values and auxiliary-entry names. source_metadata is optional in the session schema so older sessions remain valid.

The base standard defines the coordinate unit as metres, its binary sample types and their byte representation; Amendment 1 specifies dimensionless absolute coordinates scaled by Increment and translated by Offset. The little-endian parser, supported data types and restricted conversion path are therefore explicit rather than inferred from an image or the vendor's PNG overlay.

V1 does not claim that arbitrary X3P data are importable. In particular, PRF, PCL, multilayer SUR, rotated surfaces, packed validity masks and unknown revision variants are rejected with diagnostics. No profiler hardware has been selected and no physical Aladyn calibration data have yet been captured. The next physical step remains selecting an instrument based on wet-oil/gloss suitability, calibrated vertical and lateral ranges, traceability, repeatability and a real native export—not assuming X3P alone establishes measurement quality.

### Independent X3P software-fixture smoke test

The V1 parser was exercised against the three legacy SUR examples distributed with the independent x3ptools 0.0.4 reference package (CRAN). All three passed the embedded main.xml and point-data MD5 checks and were converted to the normalized grid:

| Reference fixture | Grid | Finite / missing points | XY pitch |
|---|---:|---:|---:|
| sample-land.x3p | 918 x 256 | 209,716 / 25,292 | 0.00258 mm |
| testing.x3p | 30 x 20 | 600 / 0 | 27.499999603 mm |
| pyramid.x3p | 5 x 5 | 25 / 0 | 1,000 mm |

sample-land.x3p also contains bindata/mask.png; its alpha channel is opaque and the image is an auxiliary overlay, not the validity mask. The importer preserved that entry in source_metadata.auxiliary_entries and correctly derived missing points from NaN values in data.bin. The generated sample-land grid and sidecar were then loaded by heightfield_oil_profile_evolution_analyzer; both source/grid hashes verified, the 918 x 256 grid was accepted, and a same-map temporal comparison returned zero change over 86.514% valid area.

These are software test fixtures, not physical profilometer captures. The operator supplied a temporary zero reference plane and fixture identifiers solely to exercise the conversion contract. Their pitch, absolute height statistics and surface shapes must not be interpreted as calibrated oil-film measurements or as evidence that a real instrument is suitable for wet/glossy oil paint. The X3P reference package and its examples are available at https://cran.r-project.org/package=x3ptools.

- ISO 25178-72:2017 official record: https://www.iso.org/standard/62310.html
- ISO 25178-72:2017/Amd.1:2020 is listed as Amendment 1 on the ISO standard record above.

### Initial analyzer benchmark

The release executable was measured on a Windows 11 Home Single Language build 26200 workstation with an Intel Core i5-11400 (11th Gen, 2.60 GHz), 19.8 GiB installed RAM, rustc 1.100.0 and Cargo 1.100.0. The example uses the crate's release profile (opt-level=3, LTO enabled, one codegen unit).

Each grid size below used two scans, two warm-up executions and five measured executions. The table reports the median of the five internal analyzer elapsed times; it includes session parsing, native/grid SHA-256 verification, grid file I/O and parsing, pairwise comparison, volume integration and report output, but excludes OS process startup. The CSV grids and native-source placeholders were generated synthetically and are not physical measurements.

| Grid per scan | Normalized grid bytes (2 scans) | Release median |
|---:|---:|---:|
| 256 × 256 | 1,048,628 | 6.124 ms |
| 512 × 512 | 4,194,356 | 20.059 ms |
| 1024 × 1024 | 16,777,268 | 74.869 ms |
| 2048 × 2048 | 67,108,916 | 284.963 ms |

These are warm-cache medians after two warm-up executions, not cold-cache guarantees. On the final 2048 × 2048 run, the two warm-ups measured 280.887 ms and 285.114 ms before the five measured executions.

This is an initial implementation benchmark on one workstation, not a cross-device guarantee. It does not measure the instrument's native-file export/conversion cost, height-sensor acquisition, or peak process memory. Rebenchmark with representative instrument scans and target hardware before using these figures as product performance claims.

The table above is the pre-bilinear-integral baseline. Its four-corner trapezoidal metrics are superseded by the bilinear integration method described above, so the figures are retained only as historical context and are not a same-workload comparison with the post-correction runs below.

### Post-correction bilinear integration benchmark

The corrected release executable was measured on the same workstation and release profile. Each case contains two synthetic scans at the stated resolution, two warm-up executions and five measured executions. The internal analyzer timer includes session parsing, SHA-256 verification, grid file I/O and parsing, pairwise comparison, cell integration and report output; it excludes OS process startup. Grid and source files are synthetic, not profiler captures.

Two data distributions were measured:
- **Uniform positive change:** baseline is zero and the later scan is +1 um at every node. All valid cells use the same-sign fast path.
- **Checkerboard sign-change stress:** the later scan alternates +1 and -1 um at adjacent nodes. Nearly every cell is a bilinear saddle and requires clipped positive/negative integration. This is a deliberately adversarial workload, not a representative model of a physical oil film.

| Grid per scan | Uniform two-grid bytes | Uniform median | Checkerboard two-grid bytes | Checkerboard median |
|---:|---:|---:|---:|---:|
| 256 x 256 | 262,196 | 4.998 ms | 294,964 | 14.173 ms |
| 512 x 512 | 1,048,628 | 15.268 ms | 1,179,700 | 51.026 ms |
| 1024 x 1024 | 4,194,356 | 54.749 ms | 4,718,644 | 197.500 ms |
| 2048 x 2048 | 16,777,268 | 207.814 ms | 18,874,420 | 793.697 ms |

The 40 deterministic corner fixtures for the closed-form clipping integrator were also compared with an independent composite-Simpson integration of the vertical cross-section over x (4,096 intervals per fixture); both positive and negative integrals met an absolute difference tolerance of 2e-7 um per unit cell. The checkerboard case demonstrates the measured cost of frequent sign changes for the current closed-form clipping path. It remains below 0.76 s at 2048 x 2048 on this workstation, but this is not a cross-device guarantee. No peak process memory or sensor acquisition time was measured. A physical instrument's scan pitch, missing-point distribution and noise may produce a different workload; rebenchmark with native captures when available.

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

### Independent repetitions and within-session analysis

Assign the same `replicate_group_id` to trials that are intended to represent the same controlled condition. Keep the trial type consistent, provide the same nonempty condition label for every member, and use a unique repetition index. Do not group different loads, speeds, brush wetting protocols, paint batches, substrates or film ages merely because they share a broad label. The group identifier is an explicit experimental declaration; it is not proof that conditions were equivalent.

The analyzer reports, where measured, the sample count, mean, sample standard deviation, standard uncertainty of the mean (`s / sqrt(n)`), and observed range for scalar footprint and mass-transfer outcomes. It also reports the within-group ranges of recorded normal force, contact angle, speed, path length, duration and coated area. Those input ranges are diagnostic: the analyzer does not silently rescale observations or decide that a spread is acceptable. Inspect the ranges before interpreting a group as one condition.

The protocol's five independent repetitions are an initial screening target, not a universal sample-size guarantee or proof of a stable measurement process. For independent observations of the same measurand under comparable conditions, the standard deviation of the mean is a Type-A uncertainty component; it is not the complete uncertainty budget. Witness mismatch, balance resolution, density, area, force and height measurement contributions remain separate until explicitly propagated. The analyzer does not produce a confidence interval or approve a physical law.

Groups assembled within one session describe within-session variation only. They do not establish day-to-day reproducibility. Reproducibility requires observations across sessions/days with the same controlled reference procedure; repeated measurements in one short sequence can miss longer-term drift. The current analyzer does not pool groups across sessions.

Recovery profile time series are not pooled into one scalar repeatability result. Their full scans must first be aligned by actual delay after pen-up and identical spatial-window definitions; the analyzer currently leaves those trajectories at trial level.

Run the analyzer:

    cargo run --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_oil_calibration_analyzer -- path/to/session.json

The analyzer reports raw brush/surface mass changes, independent brush/surface evaporation witness losses, each control uncertainty bound, the balance quantization bound, corrected transfer mass and volume on both sides, mean film-thickness change, a conservative mass-closure screening envelope, regional gross deposition/pickup where measured, and first-to-last profile-height retention where at least two scans exist. When trials declare `replicate_group_id`, it also reports within-session descriptive statistics and measured input ranges for scalar footprint/mass-transfer outcomes. Recovery profile series remain unpooled until their scan delays can be aligned. It does not fit transfer coefficients, estimate a constitutive rheology law, or approve physical parameters.

The analyzer's arithmetic and replicate-statistics fixtures are explicitly synthetic. They test code paths only and are not physical observations.

## Data quality gates before fitting

A trial set is eligible for candidate-model fitting only when:

1. Material, brush, substrate, environment, instrument resolution and measurement method are fully identified.
2. Each condition has independent repetitions and the repeatability/uncertainty is reported.
3. Transferred mass is sufficiently above the instrument resolution.
4. Both brush-side and surface-side evaporation witnesses are measured for transfer trials; their elapsed times, matching conditions and uncertainty bounds are documented.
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
- Offline mass/replicate analyzer: implemented and unit-tested with synthetic arithmetic and replicate-analysis fixtures. It requires two evaporation witnesses for mass-transfer trials and summarizes only explicitly declared replicate groups.
- Offline areal profile-evolution analyzer: implemented and unit-tested with synthetic full-grid and SHA-256 tamper-detection fixtures; fixture-locked comparisons only, with no registration, interpolation, leveling or filtering.
- Physical dataset: **not yet captured**.
- Calibrated transfer law: **not selected**.
- Production integration: **not authorized by this evidence stage**.
