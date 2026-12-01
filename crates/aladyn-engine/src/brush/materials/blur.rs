//! Separable Gaussian blur over an immutable per-dab snapshot of the active layer.
//!
//! Scratch planes are retained for the lifetime of one brush-material session. Each dab snapshots
//! its own current source region before writing, so a later dab sees the result of earlier dabs,
//! while pixels inside one dab never depend on scan order.

#[cfg(feature = "material-profiling")]
use crate::brush::materials::MaterialProfilingSnapshot;
use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext};
use crate::brush::preset::{BrushPreset, EngineType};
use crate::brush::tip_shape::{TipShapeEngine, TipShapeId};
use crate::canvas::TILE_SIZE;
use crate::utils::{clamp, ColorRGBA, DabInstance, Rect};
#[cfg(feature = "material-profiling")]
use std::time::Instant;

const MAX_RETAINED_PIXELS: usize = 1_048_576;
const REFERENCE_SPACING: f64 = 0.08;

#[derive(Clone, Copy, Default)]
struct BlurSample {
    // Premultiplied RGB, straight alpha sum, and normalized alpha weight.
    channels: [f32; 5],
}

impl BlurSample {
    fn from_pixel(pixel: crate::utils::ColorRGBA) -> Self {
        let alpha = pixel.a as f32 / 255.0;
        Self {
            channels: [
                pixel.r as f32 / 255.0 * alpha,
                pixel.g as f32 / 255.0 * alpha,
                pixel.b as f32 / 255.0 * alpha,
                alpha,
                alpha,
            ],
        }
    }

    fn accumulate(&mut self, other: Self, weight: f32) {
        for channel in 0..5 {
            self.channels[channel] += other.channels[channel] * weight;
        }
    }
}

#[derive(Clone, Copy)]
struct PixelBounds {
    min_x: i32,
    max_x: i32,
    min_y: i32,
    max_y: i32,
}

impl PixelBounds {
    fn width(self) -> usize {
        (self.max_x - self.min_x + 1).max(0) as usize
    }

    fn height(self) -> usize {
        (self.max_y - self.min_y + 1).max(0) as usize
    }

    fn is_empty(self) -> bool {
        self.max_x < self.min_x || self.max_y < self.min_y
    }

    fn expand(self, amount: i32, canvas_width: i32, canvas_height: i32) -> Self {
        Self {
            min_x: (self.min_x - amount).max(0),
            max_x: (self.max_x + amount).min(canvas_width - 1),
            min_y: (self.min_y - amount).max(0),
            max_y: (self.max_y + amount).min(canvas_height - 1),
        }
    }
}

pub struct BlurMaterial {
    source: Vec<BlurSample>,
    horizontal: Vec<BlurSample>,
    blurred: Vec<BlurSample>,
    weights: Vec<f32>,
    last_position: Option<(f64, f64)>,
    #[cfg(feature = "material-profiling")]
    profile: MaterialProfilingSnapshot,
}

impl Default for BlurMaterial {
    fn default() -> Self {
        Self::new()
    }
}

impl BlurMaterial {
    pub fn new() -> Self {
        Self {
            source: Vec::new(),
            horizontal: Vec::new(),
            blurred: Vec::new(),
            weights: Vec::new(),
            last_position: None,
            #[cfg(feature = "material-profiling")]
            profile: MaterialProfilingSnapshot::default(),
        }
    }

    fn kernel_radius(brush_radius: f64, radius_scale: f64) -> i32 {
        (brush_radius * 0.20 * clamp(radius_scale, 1.0, 5.0))
            .round()
            .clamp(2.0, 20.0) as i32
    }

    fn gaussian_sigma(kernel_radius: i32) -> f64 {
        (kernel_radius as f64 * 0.55).max(0.8)
    }

    fn ensure_capacity(
        &mut self,
        source_pixels: usize,
        horizontal_pixels: usize,
        roi_pixels: usize,
    ) {
        if self.source.len() < source_pixels {
            self.source.resize(source_pixels, BlurSample::default());
        }
        if self.horizontal.len() < horizontal_pixels {
            self.horizontal
                .resize(horizontal_pixels, BlurSample::default());
        }
        if self.blurred.len() < roi_pixels {
            self.blurred.resize(roi_pixels, BlurSample::default());
        }
    }

    #[cfg(feature = "material-profiling")]
    fn scratch_capacities(&self) -> (usize, usize, usize, usize) {
        (
            self.source.capacity(),
            self.horizontal.capacity(),
            self.blurred.capacity(),
            self.weights.capacity(),
        )
    }

    #[cfg(feature = "material-profiling")]
    fn scratch_bytes(&self) -> usize {
        (self.source.capacity() + self.horizontal.capacity() + self.blurred.capacity())
            * std::mem::size_of::<BlurSample>()
            + self.weights.capacity() * std::mem::size_of::<f32>()
    }

    fn build_weights(&mut self, kernel_radius: i32, sigma: f64) -> f32 {
        self.weights.resize((kernel_radius * 2 + 1) as usize, 0.0);
        let denominator = 2.0 * sigma * sigma;
        let mut sum = 0.0f32;
        for offset in -kernel_radius..=kernel_radius {
            let weight = (-(offset * offset) as f64 / denominator).exp() as f32;
            self.weights[(offset + kernel_radius) as usize] = weight;
            sum += weight;
        }
        sum * sum
    }

    fn snapshot_source(&mut self, bounds: PixelBounds, context: &MaterialRenderContext) {
        let width = bounds.width();
        let tile_size = TILE_SIZE as i32;
        let first_tile_x = bounds.min_x / tile_size;
        let last_tile_x = bounds.max_x / tile_size;
        let first_tile_y = bounds.min_y / tile_size;
        let last_tile_y = bounds.max_y / tile_size;

        // Resolve each sparse tile once and copy its contiguous row spans. Missing
        // tiles are transparent black, matching SparseTileGrid::read_pixel.
        for tile_y in first_tile_y..=last_tile_y {
            let tile_top = (tile_y * tile_size).max(bounds.min_y);
            let tile_bottom = ((tile_y + 1) * tile_size - 1).min(bounds.max_y);
            for tile_x in first_tile_x..=last_tile_x {
                let tile_left = (tile_x * tile_size).max(bounds.min_x);
                let tile_right = ((tile_x + 1) * tile_size - 1).min(bounds.max_x);
                let tile_data = context
                    .grid
                    .get_tile(tile_x, tile_y)
                    .map(|tile| tile.view());

                for y in tile_top..=tile_bottom {
                    let destination_row =
                        (y - bounds.min_y) as usize * width + (tile_left - bounds.min_x) as usize;
                    let row_width = (tile_right - tile_left + 1) as usize;

                    if let Some(data) = tile_data {
                        let local_y = (y - tile_y * tile_size) as usize;
                        let local_x = (tile_left - tile_x * tile_size) as usize;
                        let mut source_index = (local_y * TILE_SIZE + local_x) * 4;
                        for offset in 0..row_width {
                            let pixel = ColorRGBA::new(
                                data[source_index],
                                data[source_index + 1],
                                data[source_index + 2],
                                data[source_index + 3],
                            );
                            self.source[destination_row + offset] = BlurSample::from_pixel(pixel);
                            source_index += 4;
                        }
                    } else {
                        self.source[destination_row..destination_row + row_width]
                            .fill(BlurSample::default());
                    }
                }
            }
        }
    }

    fn convolve_horizontal(
        &mut self,
        source_bounds: PixelBounds,
        output_bounds: PixelBounds,
        kernel_radius: i32,
    ) {
        let source_width = source_bounds.width() as i32;
        let source_height = source_bounds.height() as i32;
        let output_width = output_bounds.width() as i32;

        // Only output columns are consumed by the vertical pass. The complete
        // horizontal halo remains in source and is read for every output column.
        for y in 0..source_height {
            for x in 0..output_width {
                let center_x = output_bounds.min_x + x - source_bounds.min_x;
                let mut output = BlurSample::default();
                for offset in -kernel_radius..=kernel_radius {
                    let source_x = (center_x + offset).clamp(0, source_width - 1);
                    let source_index = (y * source_width + source_x) as usize;
                    let weight = self.weights[(offset + kernel_radius) as usize];
                    output.accumulate(self.source[source_index], weight);
                }
                self.horizontal[(y * output_width + x) as usize] = output;
            }
        }
    }

    fn convolve_vertical(
        &mut self,
        source_bounds: PixelBounds,
        output_bounds: PixelBounds,
        kernel_radius: i32,
        output_width: usize,
    ) {
        let horizontal_width = output_width as i32;
        let source_height = source_bounds.height() as i32;
        let output_height = output_bounds.height();

        for output_y in 0..output_height {
            let global_y = output_bounds.min_y + output_y as i32;
            let source_y = global_y - source_bounds.min_y;
            for output_x in 0..output_width {
                let mut output = BlurSample::default();
                for offset in -kernel_radius..=kernel_radius {
                    let sample_y = (source_y + offset).clamp(0, source_height - 1);
                    let source_index = (sample_y * horizontal_width + output_x as i32) as usize;
                    let weight = self.weights[(offset + kernel_radius) as usize];
                    output.accumulate(self.horizontal[source_index], weight);
                }
                self.blurred[output_y * output_width + output_x] = output;
            }
        }
    }

    fn mix_pixel(
        original: ColorRGBA,
        blurred: BlurSample,
        total_weight: f32,
        amount: f64,
        alpha_locked: bool,
    ) -> ColorRGBA {
        let alpha_weight = blurred.channels[4];
        let target_rgb = if alpha_weight > 0.0001 {
            [
                blurred.channels[0] / alpha_weight * 255.0,
                blurred.channels[1] / alpha_weight * 255.0,
                blurred.channels[2] / alpha_weight * 255.0,
            ]
        } else {
            [original.r as f32, original.g as f32, original.b as f32]
        };

        let target_alpha = if total_weight > 0.0001 {
            (blurred.channels[3] / total_weight).clamp(0.0, 1.0)
        } else {
            original.a as f32 / 255.0
        };
        let blend = amount.clamp(0.0, 1.0) as f32;
        let mix_channel = |from: u8, to: f32| {
            (from as f32 + (to - from as f32) * blend)
                .round()
                .clamp(0.0, 255.0) as u8
        };

        let alpha = if alpha_locked {
            original.a
        } else {
            ((original.a as f32 / 255.0 + (target_alpha - original.a as f32 / 255.0) * blend)
                * 255.0)
                .round()
                .clamp(0.0, 255.0) as u8
        };

        // Canonicalize straight RGB when alpha quantizes to zero.
        let (red, green, blue) = if alpha == 0 {
            (0, 0, 0)
        } else {
            (
                mix_channel(original.r, target_rgb[0]),
                mix_channel(original.g, target_rgb[1]),
                mix_channel(original.b, target_rgb[2]),
            )
        };

        ColorRGBA {
            r: red,
            g: green,
            b: blue,
            a: alpha,
        }
    }

    fn release_if_large(&mut self) {
        let retained_pixels =
            self.source.capacity() + self.horizontal.capacity() + self.blurred.capacity();
        if retained_pixels > MAX_RETAINED_PIXELS {
            self.source = Vec::new();
            self.horizontal = Vec::new();
            self.blurred = Vec::new();
            self.weights = Vec::new();
        }
    }

    fn falloff(distance: f64, radius: f64, hardness: f64) -> f64 {
        let hard_span = clamp(hardness, 0.0, 0.99) * radius;
        if distance <= hard_span {
            return 1.0;
        }
        let denominator = (radius - hard_span).max(0.001);
        let t = clamp((radius - distance) / denominator, 0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
}

impl IBrushMaterialEngine for BlurMaterial {
    fn engine_type(&self) -> EngineType {
        EngineType::Blur
    }

    fn on_begin_stroke(&mut self, _preset: &BrushPreset, _context: &mut MaterialRenderContext) {
        self.last_position = None;
    }

    fn on_end_stroke(&mut self, _preset: &BrushPreset, _context: &mut MaterialRenderContext) {
        self.last_position = None;
        self.release_if_large();
    }

    fn render_dab(
        &mut self,
        dab: &DabInstance,
        preset: &BrushPreset,
        context: &mut MaterialRenderContext,
    ) -> Option<Rect> {
        let radius = dab.radius;
        if radius <= 0.5 || dab.opacity <= 0.0 {
            return None;
        }

        let parameters = preset.blur_params.as_ref();
        let radius_scale = parameters.map(|p| p.blur_radius).unwrap_or(2.0);
        let strength = clamp(parameters.map(|p| p.blur_strength).unwrap_or(0.8), 0.0, 1.0);
        if strength <= 0.0 {
            return None;
        }

        let min_x = clamp(
            (dab.x - radius).floor() as i32,
            0,
            context.canvas_width as i32 - 1,
        );
        let max_x = clamp(
            (dab.x + radius).ceil() as i32,
            0,
            context.canvas_width as i32 - 1,
        );
        let min_y = clamp(
            (dab.y - radius).floor() as i32,
            0,
            context.canvas_height as i32 - 1,
        );
        let max_y = clamp(
            (dab.y + radius).ceil() as i32,
            0,
            context.canvas_height as i32 - 1,
        );
        let output_bounds = PixelBounds {
            min_x,
            max_x,
            min_y,
            max_y,
        };
        if output_bounds.is_empty() {
            return None;
        }

        let kernel_radius = Self::kernel_radius(radius, radius_scale);
        let sigma = Self::gaussian_sigma(kernel_radius);
        let source_bounds = output_bounds.expand(
            kernel_radius,
            context.canvas_width as i32,
            context.canvas_height as i32,
        );
        if source_bounds.is_empty() {
            return None;
        }

        let output_width = output_bounds.width();
        let output_height = output_bounds.height();
        let source_pixels = source_bounds.width() * source_bounds.height();
        let horizontal_pixels = output_width * source_bounds.height();
        let output_pixels = output_width * output_height;

        #[cfg(feature = "material-profiling")]
        let capacities_before = self.scratch_capacities();
        #[cfg(feature = "material-profiling")]
        let setup_started = Instant::now();
        self.ensure_capacity(source_pixels, horizontal_pixels, output_pixels);
        let total_weight = self.build_weights(kernel_radius, sigma);
        #[cfg(feature = "material-profiling")]
        {
            self.profile.blur_setup_ns += setup_started.elapsed().as_nanos();
            self.profile.blur_dab_count += 1;
            let capacities_after = self.scratch_capacities();
            self.profile.blur_capacity_growth_events +=
                usize::from(capacities_after.0 > capacities_before.0)
                    + usize::from(capacities_after.1 > capacities_before.1)
                    + usize::from(capacities_after.2 > capacities_before.2)
                    + usize::from(capacities_after.3 > capacities_before.3);
            self.profile.blur_peak_scratch_bytes = self
                .profile
                .blur_peak_scratch_bytes
                .max(self.scratch_bytes());
            self.profile.blur_peak_source_pixels =
                self.profile.blur_peak_source_pixels.max(source_pixels);
            self.profile.blur_peak_horizontal_pixels = self
                .profile
                .blur_peak_horizontal_pixels
                .max(horizontal_pixels);
            self.profile.blur_peak_output_pixels =
                self.profile.blur_peak_output_pixels.max(output_pixels);
            self.profile.blur_peak_kernel_width = self
                .profile
                .blur_peak_kernel_width
                .max((kernel_radius * 2 + 1) as usize);
        }

        #[cfg(feature = "material-profiling")]
        let snapshot_started = Instant::now();
        self.snapshot_source(source_bounds, context);
        #[cfg(feature = "material-profiling")]
        {
            self.profile.blur_source_snapshot_ns += snapshot_started.elapsed().as_nanos();
        }

        #[cfg(feature = "material-profiling")]
        let horizontal_started = Instant::now();
        self.convolve_horizontal(source_bounds, output_bounds, kernel_radius);
        #[cfg(feature = "material-profiling")]
        {
            self.profile.blur_horizontal_convolution_ns += horizontal_started.elapsed().as_nanos();
        }

        #[cfg(feature = "material-profiling")]
        let vertical_started = Instant::now();
        self.convolve_vertical(source_bounds, output_bounds, kernel_radius, output_width);
        #[cfg(feature = "material-profiling")]
        {
            self.profile.blur_vertical_convolution_ns += vertical_started.elapsed().as_nanos();
        }

        #[cfg(feature = "material-profiling")]
        let mix_started = Instant::now();

        let moved = self
            .last_position
            .map(|(last_x, last_y)| (dab.x - last_x).hypot(dab.y - last_y))
            .unwrap_or(REFERENCE_SPACING * 2.0 * radius);
        self.last_position = Some((dab.x, dab.y));
        let reference_steps = clamp(
            moved / (REFERENCE_SPACING * 2.0 * radius).max(0.5),
            0.0,
            2.5,
        );

        let roundness = clamp(dab.roundness, 0.1, 1.0);
        let cos_angle = (-dab.angle_rad).cos();
        let sin_angle = (-dab.angle_rad).sin();
        let tip_shape = dab.tip_shape_id.as_deref().and_then(TipShapeId::from_str);
        let mut changed_bounds: Option<(i32, i32, i32, i32)> = None;

        for y in output_bounds.min_y..=output_bounds.max_y {
            let dy = y as f64 + 0.5 - dab.y;
            let dy_sin = dy * sin_angle;
            let dy_cos = dy * cos_angle;
            for x in output_bounds.min_x..=output_bounds.max_x {
                if let Some(selection) = context.selection {
                    if !selection.is_selected(x as f64 + 0.5, y as f64 + 0.5) {
                        continue;
                    }
                }

                let dx = x as f64 + 0.5 - dab.x;
                let rx = (dx * cos_angle - dy_sin) / radius;
                let ry = (dx * sin_angle + dy_cos) / (radius * roundness);
                let distance_sq = rx * rx + ry * ry;
                if distance_sq >= 1.0 {
                    continue;
                }

                let distance = distance_sq.sqrt() * radius;
                let shape = Self::falloff(distance, radius, dab.hardness);
                if shape <= 0.0 {
                    continue;
                }
                let tip_factor = tip_shape.as_ref().map_or(1.0, |shape_id| {
                    if *shape_id == TipShapeId::Round {
                        1.0
                    } else {
                        TipShapeEngine::sample_tip(Some(shape_id), rx, ry, dab.hardness)
                    }
                });
                let raw_mix = (dab.opacity * strength * shape * tip_factor).clamp(0.0, 1.0);
                if raw_mix <= 0.0 || reference_steps <= 0.0 {
                    continue;
                }
                let mix = if raw_mix >= 1.0 {
                    1.0
                } else {
                    1.0 - (1.0 - raw_mix).powf(reference_steps)
                };

                let original = context.grid.read_pixel(x as f64, y as f64);
                let output_index = (y - output_bounds.min_y) as usize * output_width
                    + (x - output_bounds.min_x) as usize;
                let blurred = self.blurred[output_index];
                if original.a == 0 && blurred.channels[4] <= 0.0001 {
                    continue;
                }
                if context.alpha_lock && original.a == 0 {
                    continue;
                }

                let result =
                    Self::mix_pixel(original, blurred, total_weight, mix, context.alpha_lock);
                if result == original {
                    continue;
                }

                let tile_x = x / TILE_SIZE as i32;
                let tile_y = y / TILE_SIZE as i32;
                let local_x = (x - tile_x * TILE_SIZE as i32) as usize;
                let local_y = (y - tile_y * TILE_SIZE as i32) as usize;
                let tile = context.grid.get_or_create_mutable_tile(tile_x, tile_y);
                let index = (local_y * TILE_SIZE + local_x) * 4;
                tile[index] = result.r;
                tile[index + 1] = result.g;
                tile[index + 2] = result.b;
                tile[index + 3] = result.a;

                changed_bounds = Some(match changed_bounds {
                    Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
                    None => (x, y, x, y),
                });
            }
        }

        let (damage_x, damage_y, damage_right, damage_bottom) = match changed_bounds {
            Some(bounds) => bounds,
            None => {
                #[cfg(feature = "material-profiling")]
                {
                    self.profile.blur_mix_write_ns += mix_started.elapsed().as_nanos();
                }
                return None;
            }
        };
        let damage = Rect::new(
            damage_x as f64,
            damage_y as f64,
            (damage_right - damage_x + 1) as f64,
            (damage_bottom - damage_y + 1) as f64,
        );
        context.grid.mark_damage(damage);
        #[cfg(feature = "material-profiling")]
        {
            self.profile.blur_mix_write_ns += mix_started.elapsed().as_nanos();
        }
        Some(damage)
    }

    #[cfg(feature = "material-profiling")]
    fn profiling_snapshot(&self) -> Option<MaterialProfilingSnapshot> {
        let mut snapshot = self.profile.clone();
        snapshot.blur_retained_scratch_bytes = self.scratch_bytes();
        Some(snapshot)
    }
}

#[cfg(test)]
mod tests {
    use super::BlurMaterial;
    use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext};
    use crate::brush::preset::{BlurParams, BrushPreset, EngineType};
    use crate::canvas::{SparseTileGrid, TILE_SIZE};
    use crate::utils::{ColorRGBA, DabInstance, PixelFormat};

    fn preset(radius: f64, strength: f64) -> BrushPreset {
        let mut preset = BrushPreset::default();
        preset.engine_type = EngineType::Blur;
        preset.blur_params = Some(BlurParams {
            blur_radius: radius,
            blur_strength: strength,
        });
        preset
    }

    fn dab(x: f64, y: f64) -> DabInstance {
        DabInstance {
            x,
            y,
            radius: 20.0,
            opacity: 1.0,
            hardness: 0.95,
            angle_rad: 0.0,
            roundness: 1.0,
            color: ColorRGBA {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            erase: false,
            texture_id: "none".to_string(),
            texture_strength: 0.0,
            wet_mix: 0.0,
            tip_shape_id: None,
        }
    }

    fn set_pixel(grid: &mut SparseTileGrid, x: i32, y: i32, pixel: ColorRGBA) {
        let tile_x = x / TILE_SIZE as i32;
        let tile_y = y / TILE_SIZE as i32;
        let local_x = (x - tile_x * TILE_SIZE as i32) as usize;
        let local_y = (y - tile_y * TILE_SIZE as i32) as usize;
        let tile = grid.get_or_create_mutable_tile(tile_x, tile_y);
        let index = (local_y * TILE_SIZE + local_x) * 4;
        tile[index] = pixel.r;
        tile[index + 1] = pixel.g;
        tile[index + 2] = pixel.b;
        tile[index + 3] = pixel.a;
    }

    fn render(
        material: &mut BlurMaterial,
        grid: &mut SparseTileGrid,
        preset: &BrushPreset,
        dab: &DabInstance,
    ) {
        let mut context = MaterialRenderContext {
            grid,
            canvas_width: 128.0,
            canvas_height: 128.0,
            alpha_lock: false,
            selection: None,
            ledger: None,
            scratch_grid: None,
            base_grid: None,
            paper_color: None,
            stroke_distance_px: 0.0,
        };
        let _ = material.render_dab(dab, preset, &mut context);
    }

    fn white_page_with_impulse() -> SparseTileGrid {
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        for y in 0..128 {
            for x in 0..128 {
                set_pixel(
                    &mut grid,
                    x,
                    y,
                    ColorRGBA {
                        r: 255,
                        g: 255,
                        b: 255,
                        a: 255,
                    },
                );
            }
        }
        set_pixel(
            &mut grid,
            64,
            64,
            ColorRGBA {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
        );
        grid
    }

    fn white_page_with_vertical_edge() -> SparseTileGrid {
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        for y in 0..128 {
            for x in 0..128 {
                let value = if x < 64 { 0 } else { 255 };
                set_pixel(
                    &mut grid,
                    x,
                    y,
                    ColorRGBA {
                        r: value,
                        g: value,
                        b: value,
                        a: 255,
                    },
                );
            }
        }
        grid
    }

    #[test]
    fn blur_uses_a_symmetric_gaussian_kernel_around_an_impulse() {
        let mut grid = white_page_with_impulse();
        let mut material = BlurMaterial::new();
        let preset = preset(2.0, 1.0);
        let current = dab(64.0, 64.0);
        render(&mut material, &mut grid, &preset, &current);

        let center = grid.read_pixel(64.0, 64.0).r;
        let left = grid.read_pixel(60.0, 64.0).r;
        let right = grid.read_pixel(68.0, 64.0).r;
        assert!(center > 0 && center < 255);
        assert_eq!(left, right);
        assert!(left > 0);
    }

    #[test]
    fn larger_kernel_spreads_an_edge_further_than_a_smaller_kernel() {
        let mut narrow = white_page_with_vertical_edge();
        let mut broad = white_page_with_vertical_edge();
        let mut narrow_material = BlurMaterial::new();
        let mut broad_material = BlurMaterial::new();
        let narrow_preset = preset(1.0, 1.0);
        let broad_preset = preset(5.0, 1.0);
        let current = dab(64.0, 64.0);
        render(&mut narrow_material, &mut narrow, &narrow_preset, &current);
        render(&mut broad_material, &mut broad, &broad_preset, &current);

        let narrow_far = narrow.read_pixel(70.0, 64.0).r;
        let broad_far = broad.read_pixel(70.0, 64.0).r;
        assert!(broad_far < narrow_far);
    }

    #[test]
    fn zero_strength_is_a_no_op_and_alpha_lock_preserves_alpha() {
        let mut grid = white_page_with_impulse();
        let before = grid.read_pixel(64.0, 64.0);
        let mut material = BlurMaterial::new();
        let no_op = preset(2.0, 0.0);
        render(&mut material, &mut grid, &no_op, &dab(64.0, 64.0));
        assert_eq!(grid.read_pixel(64.0, 64.0), before);

        let mut alpha_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        for y in 0..128 {
            for x in 0..128 {
                set_pixel(
                    &mut alpha_grid,
                    x,
                    y,
                    ColorRGBA {
                        r: 255,
                        g: 255,
                        b: 255,
                        a: 255,
                    },
                );
            }
        }
        set_pixel(
            &mut alpha_grid,
            64,
            64,
            ColorRGBA {
                r: 0,
                g: 0,
                b: 0,
                a: 80,
            },
        );
        let mut alpha_material = BlurMaterial::new();
        let before_alpha = alpha_grid.read_pixel(64.0, 64.0).a;
        let mut context = MaterialRenderContext {
            grid: &mut alpha_grid,
            canvas_width: 128.0,
            canvas_height: 128.0,
            alpha_lock: true,
            selection: None,
            ledger: None,
            scratch_grid: None,
            base_grid: None,
            paper_color: None,
            stroke_distance_px: 0.0,
        };
        let alpha_preset = preset(2.0, 1.0);
        let current = dab(64.0, 64.0);
        let _ = alpha_material.render_dab(&current, &alpha_preset, &mut context);
        assert_eq!(context.grid.read_pixel(64.0, 64.0).a, before_alpha);
    }

    #[test]
    fn each_dab_snapshots_the_latest_canvas_state_instead_of_the_pre_stroke_grid() {
        let mut grid = white_page_with_impulse();
        let original_center = grid.read_pixel(64.0, 64.0).r;
        let mut material = BlurMaterial::new();
        let preset = preset(2.0, 0.65);
        let current = dab(64.0, 64.0);
        render(&mut material, &mut grid, &preset, &current);
        let after_first = grid.read_pixel(64.0, 64.0).r;
        let retained_capacity = (
            material.source.capacity(),
            material.horizontal.capacity(),
            material.blurred.capacity(),
        );
        render(&mut material, &mut grid, &preset, &dab(65.0, 64.0));
        let after_second = grid.read_pixel(64.0, 64.0).r;
        assert_eq!(
            retained_capacity,
            (
                material.source.capacity(),
                material.horizontal.capacity(),
                material.blurred.capacity(),
            ),
            "same-sized dabs must reuse the session's scratch planes"
        );
        assert!(after_first > original_center);
        assert!(
            after_second > after_first,
            "a later dab must blur the already-updated canvas snapshot"
        );
    }

    #[test]
    fn tilewise_snapshot_matches_pixel_reads_across_allocated_and_missing_tiles() {
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        for y in 4..16 {
            for x in 6..18 {
                set_pixel(
                    &mut grid,
                    x,
                    y,
                    ColorRGBA::new((x * 7) as u8, (y * 9) as u8, 180, 255),
                );
            }
        }
        for y in 132..146 {
            for x in 137..151 {
                set_pixel(
                    &mut grid,
                    x,
                    y,
                    ColorRGBA::new(25, (x * 3) as u8, (y * 5) as u8, 96),
                );
            }
        }

        let bounds = super::PixelBounds {
            min_x: 0,
            max_x: 255,
            min_y: 0,
            max_y: 255,
        };
        let mut material = BlurMaterial::new();
        material.source.resize(
            bounds.width() * bounds.height(),
            super::BlurSample::default(),
        );

        let context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: 256.0,
            canvas_height: 256.0,
            alpha_lock: false,
            selection: None,
            ledger: None,
            scratch_grid: None,
            base_grid: None,
            paper_color: None,
            stroke_distance_px: 0.0,
        };

        material.snapshot_source(bounds, &context);
        for y in bounds.min_y..=bounds.max_y {
            for x in bounds.min_x..=bounds.max_x {
                let expected =
                    super::BlurSample::from_pixel(context.grid.read_pixel(x as f64, y as f64));
                let source_index =
                    (y - bounds.min_y) as usize * bounds.width() + (x - bounds.min_x) as usize;
                let actual = material.source[source_index];
                assert_eq!(
                    actual.channels, expected.channels,
                    "tile snapshot differs from read_pixel at ({x},{y})"
                );
            }
        }
    }

    #[test]
    fn quantized_zero_alpha_clears_rgb_after_blur_mix() {
        let original = ColorRGBA::new(0, 0, 0, 0);
        let blurred = super::BlurSample {
            channels: [0.001, 0.0005, 0.0001, 0.001, 0.001],
        };

        let result = BlurMaterial::mix_pixel(original, blurred, 1.0, 0.01, false);
        assert_eq!(
            result,
            ColorRGBA::new(0, 0, 0, 0),
            "a contribution too small to survive alpha quantization must not leave RGB"
        );
    }

    #[cfg(feature = "material-profiling")]
    #[test]
    fn profiling_counts_stages_and_verifies_scratch_reuse() {
        let mut grid = white_page_with_impulse();
        let mut material = BlurMaterial::new();
        let preset = preset(2.0, 0.8);

        render(&mut material, &mut grid, &preset, &dab(64.0, 64.0));
        let first_growth_count = material.profile.blur_capacity_growth_events;
        assert!(
            first_growth_count > 0,
            "first dab must allocate the scratch planes"
        );

        render(&mut material, &mut grid, &preset, &dab(65.0, 64.0));
        assert_eq!(
            material.profile.blur_capacity_growth_events, first_growth_count,
            "same-sized dabs must reuse already allocated scratch capacity"
        );

        let mut context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: 128.0,
            canvas_height: 128.0,
            alpha_lock: false,
            selection: None,
            ledger: None,
            scratch_grid: None,
            base_grid: None,
            paper_color: None,
            stroke_distance_px: 8.0,
        };
        material.on_end_stroke(&preset, &mut context);
        let profile = material
            .profiling_snapshot()
            .expect("Blur profile snapshot");

        assert_eq!(profile.blur_dab_count, 2);
        assert!(profile.blur_setup_ns > 0);
        assert!(profile.blur_source_snapshot_ns > 0);
        assert!(profile.blur_horizontal_convolution_ns > 0);
        assert!(profile.blur_vertical_convolution_ns > 0);
        assert!(profile.blur_mix_write_ns > 0);

        assert!(profile.blur_peak_scratch_bytes > 0);
        assert!(
            profile.blur_peak_horizontal_pixels < profile.blur_peak_source_pixels,
            "the horizontal plane should omit the source snapshot's unused x halo"
        );
        assert_eq!(
            material.horizontal.len(),
            profile.blur_peak_horizontal_pixels,
            "the horizontal scratch plane should only retain output columns"
        );
        assert_eq!(
            profile.blur_retained_scratch_bytes, profile.blur_peak_scratch_bytes,
            "ordinary stroke sizes should retain reusable buffers after end_stroke"
        );
        assert_eq!(profile.blur_capacity_growth_events, first_growth_count);
    }
}
