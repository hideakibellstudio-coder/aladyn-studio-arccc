//! Spatial pigment transport for a pressure-sensitive smudge brush.
//!
//! The carried image is a per-pixel patch in brush-local coordinates. It follows the dab,
//! preserves thin marks, and uses premultiplied color so transparent edges do not create halos.

use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext};
use crate::brush::preset::{BrushPreset, EngineType};
use crate::brush::tip_shape::{TipShapeEngine, TipShapeId};
use crate::canvas::TILE_SIZE;
use crate::utils::{clamp, ColorRGBA, DabInstance, Rect};

const REFERENCE_SPACING: f64 = 0.08;
const PATCH_GROWTH_STEP: i32 = 8;

#[derive(Debug, Clone, Copy)]
struct PremultipliedColor {
    r: f32,
    g: f32,
    b: f32,
    a: f32,
}

impl PremultipliedColor {
    const UNINITIALIZED: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: -1.0,
    };

    fn from_straight(color: ColorRGBA) -> Self {
        let alpha = color.a as f32 / 255.0;
        Self {
            r: color.r as f32 / 255.0 * alpha,
            g: color.g as f32 / 255.0 * alpha,
            b: color.b as f32 / 255.0 * alpha,
            a: alpha,
        }
    }

    fn towards(self, other: Self, amount: f32) -> Self {
        Self {
            r: self.r + (other.r - self.r) * amount,
            g: self.g + (other.g - self.g) * amount,
            b: self.b + (other.b - self.b) * amount,
            a: self.a + (other.a - self.a) * amount,
        }
    }

    fn to_straight(self, keep_alpha: Option<u8>) -> ColorRGBA {
        let alpha = self.a.clamp(0.0, 1.0);
        let to_byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        let output_alpha = keep_alpha.unwrap_or_else(|| to_byte(alpha));
        // Canonicalize fully transparent RGBA pixels after alpha quantization. A non-zero
        // floating alpha can round to u8 zero while its unpremultiplied RGB remains visible.
        let (red, green, blue) = if alpha > 0.0001 && output_alpha > 0 {
            (self.r / alpha, self.g / alpha, self.b / alpha)
        } else {
            (0.0, 0.0, 0.0)
        };
        ColorRGBA {
            r: to_byte(red),
            g: to_byte(green),
            b: to_byte(blue),
            a: output_alpha,
        }
    }

    fn is_initialized(self) -> bool {
        self.a >= 0.0
    }
}

// Maps the dab fractional phase onto integer patch cells; all four weights are computed once per dab.
#[derive(Clone, Copy)]
struct PatchBilinearTransform {
    offset_x: i32,
    offset_y: i32,
    weights: [f32; 4],
    weight_sum: f32,
}

impl PatchBilinearTransform {
    fn from_phase(phase_x: f64, phase_y: f64) -> Self {
        let offset_x = if phase_x > 0.0 { -1 } else { 0 };
        let offset_y = if phase_y > 0.0 { -1 } else { 0 };
        let tx = if phase_x > 0.0 {
            (1.0 - phase_x) as f32
        } else {
            (-phase_x) as f32
        };
        let ty = if phase_y > 0.0 {
            (1.0 - phase_y) as f32
        } else {
            (-phase_y) as f32
        };

        let weights = [
            (1.0 - tx) * (1.0 - ty),
            tx * (1.0 - ty),
            (1.0 - tx) * ty,
            tx * ty,
        ];
        let mut weight_sum = 0.0f32;
        for weight in weights {
            weight_sum += weight;
        }

        Self {
            offset_x,
            offset_y,
            weights,
            weight_sum,
        }
    }
}

struct SmearPatch {
    cells: Vec<PremultipliedColor>,
    pending_updates: Vec<(usize, PremultipliedColor)>,
    radius_x: i32,
    radius_y: i32,
    stride: usize,
}

impl Default for SmearPatch {
    fn default() -> Self {
        Self {
            cells: Vec::new(),
            pending_updates: Vec::new(),
            radius_x: -1,
            radius_y: -1,
            stride: 0,
        }
    }
}

impl SmearPatch {
    fn fit(&mut self, radius_x: f64, radius_y: f64) {
        let round_capacity = |radius: f64| {
            let required = radius.ceil() as i32 + 2;
            ((required + PATCH_GROWTH_STEP - 1) / PATCH_GROWTH_STEP) * PATCH_GROWTH_STEP
        };
        let wanted_x = round_capacity(radius_x.max(0.0));
        let wanted_y = round_capacity(radius_y.max(0.0));

        if wanted_x <= self.radius_x && wanted_y <= self.radius_y {
            return;
        }

        let next_x = wanted_x.max(self.radius_x);
        let next_y = wanted_y.max(self.radius_y);
        let next_stride = (next_x * 2 + 1) as usize;
        let next_height = (next_y * 2 + 1) as usize;
        let mut next = vec![PremultipliedColor::UNINITIALIZED; next_stride * next_height];

        if self.radius_x >= 0 && self.radius_y >= 0 {
            let shared_x = next_x.min(self.radius_x);
            let shared_y = next_y.min(self.radius_y);
            for dy in -shared_y..=shared_y {
                for dx in -shared_x..=shared_x {
                    let old_index = self.index(dx, dy);
                    let new_index = (dy + next_y) as usize * next_stride + (dx + next_x) as usize;
                    next[new_index] = self.cells[old_index];
                }
            }
        }

        self.cells = next;
        self.pending_updates.clear();
        if self.pending_updates.capacity() < self.cells.len() {
            self.pending_updates.reserve(self.cells.len());
        }
        self.radius_x = next_x;
        self.radius_y = next_y;
        self.stride = next_stride;
    }

    #[inline]
    fn index(&self, dx: i32, dy: i32) -> usize {
        (dy + self.radius_y) as usize * self.stride + (dx + self.radius_x) as usize
    }

    #[inline]
    fn sample_bilinear(
        &self,
        cell_x: i32,
        cell_y: i32,
        transform: PatchBilinearTransform,
    ) -> Option<PremultipliedColor> {
        if self.radius_x < 0 || self.radius_y < 0 {
            return None;
        }

        let x0 = cell_x + transform.offset_x;
        let y0 = cell_y + transform.offset_y;
        let x1 = x0 + 1;
        let y1 = y0 + 1;
        let [w00, w10, w01, w11] = transform.weights;

        if x0 >= -self.radius_x
            && x1 <= self.radius_x
            && y0 >= -self.radius_y
            && y1 <= self.radius_y
        {
            let v00 = self.cells[self.index(x0, y0)];
            let v10 = self.cells[self.index(x1, y0)];
            let v01 = self.cells[self.index(x0, y1)];
            let v11 = self.cells[self.index(x1, y1)];
            let initialized = (w00 <= 0.0 || v00.is_initialized())
                && (w10 <= 0.0 || v10.is_initialized())
                && (w01 <= 0.0 || v01.is_initialized())
                && (w11 <= 0.0 || v11.is_initialized());

            if initialized {
                let mut channels = [0.0f32; 4];
                channels[0] += v00.r * w00;
                channels[1] += v00.g * w00;
                channels[2] += v00.b * w00;
                channels[3] += v00.a * w00;
                channels[0] += v10.r * w10;
                channels[1] += v10.g * w10;
                channels[2] += v10.b * w10;
                channels[3] += v10.a * w10;
                channels[0] += v01.r * w01;
                channels[1] += v01.g * w01;
                channels[2] += v01.b * w01;
                channels[3] += v01.a * w01;
                channels[0] += v11.r * w11;
                channels[1] += v11.g * w11;
                channels[2] += v11.b * w11;
                channels[3] += v11.a * w11;

                return Some(PremultipliedColor {
                    r: channels[0] / transform.weight_sum,
                    g: channels[1] / transform.weight_sum,
                    b: channels[2] / transform.weight_sum,
                    a: channels[3] / transform.weight_sum,
                });
            }
        }

        let samples = [(x0, y0, w00), (x1, y0, w10), (x0, y1, w01), (x1, y1, w11)];
        let mut channels = [0.0f32; 4];
        let mut weight_sum = 0.0f32;
        for (sample_x, sample_y, weight) in samples {
            if weight <= 0.0
                || sample_x < -self.radius_x
                || sample_x > self.radius_x
                || sample_y < -self.radius_y
                || sample_y > self.radius_y
            {
                continue;
            }

            let sample = self.cells[self.index(sample_x, sample_y)];
            if !sample.is_initialized() {
                continue;
            }

            channels[0] += sample.r * weight;
            channels[1] += sample.g * weight;
            channels[2] += sample.b * weight;
            channels[3] += sample.a * weight;
            weight_sum += weight;
        }

        if weight_sum <= f32::EPSILON {
            return None;
        }

        Some(PremultipliedColor {
            r: channels[0] / weight_sum,
            g: channels[1] / weight_sum,
            b: channels[2] / weight_sum,
            a: channels[3] / weight_sum,
        })
    }
    fn reset(&mut self) {
        self.cells.clear();
        self.pending_updates.clear();
        self.radius_x = -1;
        self.radius_y = -1;
        self.stride = 0;
    }
}

pub struct SmudgeMaterial {
    carried_patch: SmearPatch,
    last_position: Option<(f64, f64)>,
}

impl Default for SmudgeMaterial {
    fn default() -> Self {
        Self::new()
    }
}

impl SmudgeMaterial {
    pub fn new() -> Self {
        Self {
            carried_patch: SmearPatch::default(),
            last_position: None,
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

impl IBrushMaterialEngine for SmudgeMaterial {
    fn engine_type(&self) -> EngineType {
        EngineType::Smudge
    }

    fn on_begin_stroke(&mut self, _preset: &BrushPreset, _context: &mut MaterialRenderContext) {
        self.carried_patch.reset();
        self.last_position = None;
    }

    fn on_end_stroke(&mut self, _preset: &BrushPreset, _context: &mut MaterialRenderContext) {
        self.carried_patch.reset();
        self.last_position = None;
    }

    fn render_dab(
        &mut self,
        dab: &DabInstance,
        preset: &BrushPreset,
        ctx: &mut MaterialRenderContext,
    ) -> Option<Rect> {
        let radius = dab.radius;
        if radius <= 0.1 || dab.opacity <= 0.0 {
            return None;
        }

        let parameters = preset.smudge_params.as_ref();
        let mix_ratio = clamp(parameters.map(|p| p.mix_ratio).unwrap_or(0.75), 0.0, 1.0);
        let color_pickup = clamp(parameters.map(|p| p.color_pickup).unwrap_or(0.55), 0.0, 1.0);
        let smudge_stretch = clamp(
            parameters.map(|p| p.smudge_stretch).unwrap_or(0.85),
            0.0,
            1.0,
        );
        if mix_ratio <= 0.0 {
            return None;
        }

        let roundness = clamp(dab.roundness, 0.1, 1.0);
        let cos_angle = (-dab.angle_rad).cos();
        let sin_angle = (-dab.angle_rad).sin();
        let radius_x =
            radius * (cos_angle * cos_angle + roundness * roundness * sin_angle * sin_angle).sqrt();
        let radius_y =
            radius * (sin_angle * sin_angle + roundness * roundness * cos_angle * cos_angle).sqrt();

        let min_x = clamp(
            (dab.x - radius_x - 1.0).floor() as i32,
            0,
            ctx.canvas_width as i32 - 1,
        );
        let max_x = clamp(
            (dab.x + radius_x + 1.0).ceil() as i32,
            0,
            ctx.canvas_width as i32 - 1,
        );
        let min_y = clamp(
            (dab.y - radius_y - 1.0).floor() as i32,
            0,
            ctx.canvas_height as i32 - 1,
        );
        let max_y = clamp(
            (dab.y + radius_y + 1.0).ceil() as i32,
            0,
            ctx.canvas_height as i32 - 1,
        );
        if max_x < min_x || max_y < min_y {
            return None;
        }

        let anchor_x = dab.x.round() as i32;
        let anchor_y = dab.y.round() as i32;
        let patch_radius_x = radius_x.ceil() as i32 + 2;
        let patch_radius_y = radius_y.ceil() as i32 + 2;
        self.carried_patch
            .fit(patch_radius_x as f64, patch_radius_y as f64);

        let first_contact = self.last_position.is_none();
        let moved = self
            .last_position
            .map(|(last_x, last_y)| (dab.x - last_x).hypot(dab.y - last_y))
            .unwrap_or(REFERENCE_SPACING * 2.0 * radius);
        self.last_position = Some((dab.x, dab.y));

        let diameter = (2.0 * radius).max(0.5);
        let reference_steps = clamp(moved / (REFERENCE_SPACING * diameter), 0.0, 2.5);
        let carry_diameters = (0.38 + 2.2 * smudge_stretch) * (1.12 - 0.65 * color_pickup);
        let refill = if moved > 0.0 {
            1.0 - (-moved / (carry_diameters * diameter).max(1e-6)).exp()
        } else {
            0.0
        };

        self.carried_patch.pending_updates.clear();
        // Keep patch samples immutable during the raster pass; deferred refills avoid neighbor feedback.
        let phase_x = dab.x - anchor_x as f64;
        let phase_y = dab.y - anchor_y as f64;
        let patch_transform = PatchBilinearTransform::from_phase(phase_x, phase_y);
        let tip_shape = dab.tip_shape_id.as_deref().and_then(TipShapeId::from_str);
        let mut changed_bounds: Option<(i32, i32, i32, i32)> = None;

        for py in min_y..=max_y {
            let dy = py as f64 + 0.5 - dab.y;
            let dy_sin = dy * sin_angle;
            let dy_cos = dy * cos_angle;
            for px in min_x..=max_x {
                if let Some(selection) = ctx.selection {
                    if !selection.is_selected(px as f64 + 0.5, py as f64 + 0.5) {
                        continue;
                    }
                }

                let dx = px as f64 + 0.5 - dab.x;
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
                let raw_deposit = (dab.opacity * mix_ratio * shape * tip_factor).clamp(0.0, 1.0);
                let deposit = if reference_steps <= 0.0 || raw_deposit <= 0.0 {
                    0.0
                } else if raw_deposit >= 1.0 {
                    1.0
                } else {
                    1.0 - (1.0 - raw_deposit).powf(reference_steps)
                };

                if ctx.alpha_lock && ctx.grid.read_pixel(px as f64, py as f64).a == 0 {
                    continue;
                }

                let under_pixel = ctx.grid.read_pixel(px as f64, py as f64);
                let under = PremultipliedColor::from_straight(under_pixel);
                let patch_dx = px - anchor_x;
                let patch_dy = py - anchor_y;
                let mut carried = if first_contact {
                    under
                } else {
                    self.carried_patch
                        .sample_bilinear(patch_dx, patch_dy, patch_transform)
                        .unwrap_or(under)
                };
                if carried.a <= 0.001 && under.a > 0.001 {
                    carried = under;
                }

                let mixed = under.towards(carried, deposit as f32);
                let output = mixed.to_straight(ctx.alpha_lock.then_some(under_pixel.a));

                if output != under_pixel {
                    let tile_x = px / TILE_SIZE as i32;
                    let tile_y = py / TILE_SIZE as i32;
                    let local_x = (px - tile_x * TILE_SIZE as i32) as usize;
                    let local_y = (py - tile_y * TILE_SIZE as i32) as usize;
                    let tile = ctx.grid.get_or_create_mutable_tile(tile_x, tile_y);
                    let index = (local_y * TILE_SIZE + local_x) * 4;
                    tile[index] = output.r;
                    tile[index + 1] = output.g;
                    tile[index + 2] = output.b;
                    tile[index + 3] = output.a;
                    changed_bounds = Some(match changed_bounds {
                        Some((x0, y0, x1, y1)) => (x0.min(px), y0.min(py), x1.max(px), y1.max(py)),
                        None => (px, py, px, py),
                    });
                }

                let patch_index = self.carried_patch.index(patch_dx, patch_dy);
                let updated = carried.towards(under, (refill * shape) as f32);
                self.carried_patch
                    .pending_updates
                    .push((patch_index, updated));
            }
        }

        for update_index in 0..self.carried_patch.pending_updates.len() {
            let (cell_index, value) = self.carried_patch.pending_updates[update_index];
            self.carried_patch.cells[cell_index] = value;
        }
        self.carried_patch.pending_updates.clear();

        let (damage_x, damage_y, damage_right, damage_bottom) = changed_bounds?;
        let damage = Rect::new(
            damage_x as f64,
            damage_y as f64,
            (damage_right - damage_x + 1) as f64,
            (damage_bottom - damage_y + 1) as f64,
        );
        ctx.grid.mark_damage(damage);
        Some(damage)
    }
}

#[cfg(test)]
mod tests {
    use super::{PatchBilinearTransform, PremultipliedColor, SmearPatch, SmudgeMaterial};
    use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext};
    use crate::brush::preset::{BrushPreset, EngineType, SmudgeParams};
    use crate::canvas::{SparseTileGrid, TILE_SIZE};
    use crate::utils::{ColorRGBA, DabInstance, PixelFormat};

    fn preset() -> BrushPreset {
        let mut preset = BrushPreset::default();
        preset.engine_type = EngineType::Smudge;
        preset.smudge_params = Some(SmudgeParams {
            mix_ratio: 0.9,
            color_pickup: 0.0,
            smudge_stretch: 1.0,
        });
        preset
    }

    fn dab(x: f64, y: f64) -> DabInstance {
        DabInstance {
            x,
            y,
            radius: 18.0,
            opacity: 1.0,
            hardness: 0.7,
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

    fn set_pixel(grid: &mut SparseTileGrid, x: i32, y: i32, color: ColorRGBA) {
        let tile_x = x / TILE_SIZE as i32;
        let tile_y = y / TILE_SIZE as i32;
        let local_x = (x - tile_x * TILE_SIZE as i32) as usize;
        let local_y = (y - tile_y * TILE_SIZE as i32) as usize;
        let tile = grid.get_or_create_mutable_tile(tile_x, tile_y);
        let index = (local_y * TILE_SIZE + local_x) * 4;
        tile[index] = color.r;
        tile[index + 1] = color.g;
        tile[index + 2] = color.b;
        tile[index + 3] = color.a;
    }

    fn render(
        material: &mut SmudgeMaterial,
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

    #[test]
    fn first_contact_is_a_no_op_and_a_tap_does_not_create_or_change_pixels() {
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        set_pixel(
            &mut grid,
            64,
            64,
            ColorRGBA {
                r: 20,
                g: 80,
                b: 210,
                a: 255,
            },
        );
        let before = grid.read_pixel(64.0, 64.0);
        let preset = preset();
        let mut material = SmudgeMaterial::new();
        let first = dab(64.0, 64.0);
        render(&mut material, &mut grid, &preset, &first);
        assert_eq!(grid.read_pixel(64.0, 64.0), before);
        assert_eq!(grid.active_tile_count(), 1);
    }

    #[test]
    fn spatial_patch_drags_a_thin_mark_instead_of_replacing_it_with_a_color_average() {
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
        for y in 48..81 {
            for x in 63..66 {
                set_pixel(
                    &mut grid,
                    x,
                    y,
                    ColorRGBA {
                        r: 0,
                        g: 0,
                        b: 0,
                        a: 255,
                    },
                );
            }
        }

        let preset = preset();
        let mut material = SmudgeMaterial::new();
        for x in [64.0, 72.0, 80.0, 88.0, 96.0, 104.0] {
            let current = dab(x, 64.0);
            render(&mut material, &mut grid, &preset, &current);
        }

        let dragged = grid.read_pixel(104.0, 64.0);
        assert!(
            dragged.r < 180,
            "the black mark should be transported into the next dab (got {})",
            dragged.r
        );
    }

    #[test]
    fn flat_color_is_a_fixed_point_under_repeated_smudge_passes() {
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        for y in 16..112 {
            for x in 8..120 {
                set_pixel(
                    &mut grid,
                    x,
                    y,
                    ColorRGBA {
                        r: 200,
                        g: 100,
                        b: 50,
                        a: 255,
                    },
                );
            }
        }
        let before = grid.read_pixel(60.0, 64.0);
        let preset = preset();
        let mut material = SmudgeMaterial::new();

        for step in 0..8 {
            let current = dab(24.0 + step as f64 * 8.0, 64.0);
            render(&mut material, &mut grid, &preset, &current);
        }

        for y in 24..104 {
            for x in 16..112 {
                assert_eq!(
                    grid.read_pixel(x as f64, y as f64),
                    before,
                    "flat-color region drifted at ({x},{y})"
                );
            }
        }
    }

    fn transported_darkness_centroid(second_x: f64) -> f64 {
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        for y in 0..128 {
            for x in 0..128 {
                set_pixel(&mut grid, x, y, ColorRGBA::new(255, 255, 255, 255));
            }
        }
        for y in 48..81 {
            set_pixel(&mut grid, 65, y, ColorRGBA::new(0, 0, 0, 255));
        }

        let preset = preset();
        let mut material = SmudgeMaterial::new();
        render(&mut material, &mut grid, &preset, &dab(80.1, 64.0));

        // Isolate the carried patch from its original canvas mark so the output
        // centroid measures only where the reservoir is deposited on the next dab.
        for y in 48..81 {
            set_pixel(&mut grid, 65, y, ColorRGBA::new(255, 255, 255, 255));
        }
        render(&mut material, &mut grid, &preset, &dab(second_x, 64.0));

        let mut total_mass = 0.0;
        let mut weighted_x = 0.0;
        for y in 40..88 {
            for x in 50..82 {
                let darkness = 255.0 - grid.read_pixel(x as f64, y as f64).r as f64;
                total_mass += darkness;
                weighted_x += (x as f64 + 0.5) * darkness;
            }
        }
        assert!(total_mass > 0.0, "the carried pigment must be deposited");
        weighted_x / total_mass
    }

    #[test]
    fn bilinear_patch_sampling_preserves_color_across_transparent_alpha() {
        let mut patch = SmearPatch::default();
        patch.fit(2.0, 2.0);
        let opaque_index = patch.index(-1, 0);
        let transparent_index = patch.index(0, 0);
        patch.cells[opaque_index] =
            PremultipliedColor::from_straight(ColorRGBA::new(255, 0, 0, 255));
        patch.cells[transparent_index] =
            PremultipliedColor::from_straight(ColorRGBA::new(0, 0, 0, 0));

        let transform = PatchBilinearTransform::from_phase(-0.5, 0.0);
        let interpolated = patch
            .sample_bilinear(-1, 0, transform)
            .expect("the two initialized horizontal samples are sufficient");
        let output = interpolated.to_straight(None);

        assert_eq!(output.r, 255);
        assert_eq!(output.g, 0);
        assert_eq!(output.b, 0);
        assert_eq!(output.a, 128);
    }
    #[test]
    fn fractional_dab_motion_translates_carried_patch_without_integer_step() {
        let before_boundary = transported_darkness_centroid(80.49);
        let after_boundary = transported_darkness_centroid(80.51);
        let centroid_delta = after_boundary - before_boundary;
        assert!(
            centroid_delta > 0.0 && centroid_delta < 0.1,
            "a 0.02px center movement should translate carried pigment continuously, not by a whole pixel (delta={centroid_delta:.4})"
        );
    }
    #[test]
    fn quantized_zero_alpha_clears_unpremultiplied_rgb() {
        let alpha = 0.001_f32;
        let carried = super::PremultipliedColor {
            r: alpha * 0.85,
            g: alpha * 0.35,
            b: alpha * 0.10,
            a: alpha,
        };

        assert_eq!(
            carried.to_straight(None),
            ColorRGBA::new(0, 0, 0, 0),
            "sub-byte alpha must not leave RGB in a fully transparent pixel"
        );
        assert_eq!(
            carried.to_straight(Some(0)),
            ColorRGBA::new(0, 0, 0, 0),
            "an explicitly preserved zero alpha must also clear RGB"
        );
    }
}
