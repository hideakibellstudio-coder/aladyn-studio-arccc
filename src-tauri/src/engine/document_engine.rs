//! ARCcC Pillar 1 - Core Native Document Engine
//! Unifies all ARCcC engine pillars into a complete, high-performance painting core.
//! Exposes thread-safe native operations for strokes, layers, undo/redo, and blitting.

use crate::engine::brush_engine::{BrushEngine, BrushPreset};
use crate::engine::color_engine::ColorEngine;
use crate::engine::history_engine::{HistoryEngine, HistorySnapshot};
use crate::engine::layer_engine::LayerStackEngine;
use crate::engine::selection_engine::SelectionMask;
use crate::engine::sparse_grid::SparseTileGrid;
use crate::engine::stroke_engine::{StabilizerState, StrokeEngine};
use crate::engine::types::{
    ColorRGBA, ColorSpaceMode, PointerSample, Rect, SymmetryMode,
};

pub struct DocumentEngine {
    pub canvas_width: i32,
    pub canvas_height: i32,
    pub color_engine: ColorEngine,
    pub layer_stack: LayerStackEngine,
    pub scratch_grid: Option<SparseTileGrid>,
    pub scratch_target_layer_uid: u32,
    pub stabilizer: StabilizerState,
    pub history: HistoryEngine,
    pub active_brush: BrushPreset,
    pub active_color: ColorRGBA,
    pub selection: SelectionMask,
    pub color_space: ColorSpaceMode,
    pub symmetry: SymmetryMode,
    pub stabilizer_strength: f32,
    pub is_stroking: bool,
    pub last_sample: Option<PointerSample>,
}

impl DocumentEngine {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            canvas_width: width,
            canvas_height: height,
            color_engine: ColorEngine::new(),
            layer_stack: LayerStackEngine::new(),
            scratch_grid: None,
            scratch_target_layer_uid: 1,
            stabilizer: StrokeEngine::create_state(),
            history: HistoryEngine::new(50),
            active_brush: BrushPreset::default(),
            active_color: ColorRGBA::BLACK,
            selection: SelectionMask::new(),
            color_space: ColorSpaceMode::LinearLight,
            symmetry: SymmetryMode::None,
            stabilizer_strength: 0.15,
            is_stroking: false,
            last_sample: None,
        }
    }

    pub fn begin_stroke(&mut self, raw: PointerSample) -> Option<Rect> {
        let (layers_clone, active_uid, paper) = self.layer_stack.clone_snapshot();
        self.history.push_snapshot(
            format!("Stroke: {}", self.active_brush.name),
            HistorySnapshot {
                layers: layers_clone,
                active_uid,
                paper_color: paper,
            },
        );

        self.scratch_grid = Some(SparseTileGrid::new());
        self.scratch_target_layer_uid = self.layer_stack.active_layer_uid();
        self.stabilizer = StrokeEngine::create_state();
        self.is_stroking = true;

        let smoothed = StrokeEngine::stabilize_sample(&mut self.stabilizer, raw, self.stabilizer_strength);
        self.last_sample = Some(smoothed);

        let dabs = BrushEngine::build_dabs_for_sample(
            &smoothed,
            0.0,
            &self.active_brush,
            self.active_color,
            self.canvas_width,
            self.canvas_height,
            self.symmetry,
        );

        let active_layer = self.layer_stack.get_active_layer();
        let alpha_lock = active_layer.alpha_lock;
        let mut combined_damage: Option<Rect> = None;

        if let Some(ref mut scratch) = self.scratch_grid {
            for dab in &dabs {
                if let Some(dmg) = BrushEngine::rasterize_dab(
                    scratch,
                    &self.color_engine,
                    dab,
                    self.canvas_width,
                    self.canvas_height,
                    alpha_lock,
                    Some(&self.selection),
                ) {
                    combined_damage = match combined_damage {
                        Some(prev) => Some(prev.union(&dmg)),
                        None => Some(dmg),
                    };
                }
            }
        }

        combined_damage
    }

    pub fn continue_stroke(&mut self, raw: PointerSample) -> Option<Rect> {
        if !self.is_stroking {
            return self.begin_stroke(raw);
        }

        let smoothed = StrokeEngine::stabilize_sample(&mut self.stabilizer, raw, self.stabilizer_strength);
        let prev = self.last_sample;
        self.last_sample = Some(smoothed);

        let step_distance = (self.active_brush.size_px * self.active_brush.spacing).max(0.75);
        let (samples, angles) = StrokeEngine::emit_spaced_samples(
            &mut self.stabilizer,
            prev,
            smoothed,
            step_distance,
        );

        let active_layer = self.layer_stack.get_active_layer();
        let alpha_lock = active_layer.alpha_lock;
        let mut combined_damage: Option<Rect> = None;

        if let Some(ref mut scratch) = self.scratch_grid {
            for (s, &angle) in samples.iter().zip(angles.iter()) {
                let dabs = BrushEngine::build_dabs_for_sample(
                    s,
                    angle,
                    &self.active_brush,
                    self.active_color,
                    self.canvas_width,
                    self.canvas_height,
                    self.symmetry,
                );
                for dab in &dabs {
                    if let Some(dmg) = BrushEngine::rasterize_dab(
                        scratch,
                        &self.color_engine,
                        dab,
                        self.canvas_width,
                        self.canvas_height,
                        alpha_lock,
                        Some(&self.selection),
                    ) {
                        combined_damage = match combined_damage {
                            Some(prev) => Some(prev.union(&dmg)),
                            None => Some(dmg),
                        };
                    }
                }
            }
        }

        combined_damage
    }

    pub fn end_stroke(&mut self) -> Option<Rect> {
        if !self.is_stroking {
            return None;
        }
        self.is_stroking = false;
        self.last_sample = None;

        let Some(mut scratch) = self.scratch_grid.take() else {
            return None;
        };

        let target_uid = self.scratch_target_layer_uid;
        let Some(active_layer) = self.layer_stack.get_layer_mut(target_uid) else {
            return None;
        };

        // Commit scratch tiles directly into target layer grid
        let mut damage: Option<Rect> = None;
        for (&(tx, ty), s_tile) in scratch.entries() {
            let s_bytes = s_tile.view();
            let target_tile = active_layer.grid.get_or_create_mutable_tile(tx, ty);

            for i in (0..s_bytes.len()).step_by(4) {
                let s_a = s_bytes[i + 3];
                if s_a == 0 {
                    continue;
                }
                let d_a = target_tile[i + 3];
                if d_a == 0 || s_a == 255 {
                    target_tile[i] = s_bytes[i];
                    target_tile[i + 1] = s_bytes[i + 1];
                    target_tile[i + 2] = s_bytes[i + 2];
                    target_tile[i + 3] = s_a;
                } else {
                    let s_af = (s_a as f32) / 255.0;
                    let d_af = (d_a as f32) / 255.0;
                    let comb_a = s_af + d_af * (1.0 - s_af);
                    if comb_a > 0.0001 {
                        let inv_comb_a = 1.0 / comb_a;
                        let out_r = ((s_bytes[i] as f32) * s_af + (target_tile[i] as f32) * d_af * (1.0 - s_af)) * inv_comb_a;
                        let out_g = ((s_bytes[i + 1] as f32) * s_af + (target_tile[i + 1] as f32) * d_af * (1.0 - s_af)) * inv_comb_a;
                        let out_b = ((s_bytes[i + 2] as f32) * s_af + (target_tile[i + 2] as f32) * d_af * (1.0 - s_af)) * inv_comb_a;
                        target_tile[i] = out_r.clamp(0.0, 255.0).round() as u8;
                        target_tile[i + 1] = out_g.clamp(0.0, 255.0).round() as u8;
                        target_tile[i + 2] = out_b.clamp(0.0, 255.0).round() as u8;
                        target_tile[i + 3] = (comb_a * 255.0).clamp(0.0, 255.0).round() as u8;
                    }
                }
            }

            let tile_rect = Rect::new(tx * 128, ty * 128, 128, 128);
            damage = match damage {
                Some(prev) => Some(prev.union(&tile_rect)),
                None => Some(tile_rect),
            };
        }

        active_layer.grid.prune_empty_tiles();
        damage
    }

    pub fn composite_to_buffer(&self, out_buf: &mut [u8], dirty_rect: Option<Rect>) {
        self.layer_stack.composite_layers_to_buffer(
            self.scratch_grid.as_ref(),
            self.scratch_target_layer_uid,
            self.canvas_width,
            self.canvas_height,
            self.color_space,
            out_buf,
            dirty_rect,
            &self.color_engine,
        );
    }

    pub fn undo(&mut self) -> bool {
        let (current_layers, active_uid, paper) = self.layer_stack.clone_snapshot();
        if let Some(entry) = self.history.undo(HistorySnapshot {
            layers: current_layers,
            active_uid,
            paper_color: paper,
        }) {
            self.layer_stack.restore_snapshot(
                entry.snapshot.layers,
                entry.snapshot.active_uid,
                entry.snapshot.paper_color,
            );
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        let (current_layers, active_uid, paper) = self.layer_stack.clone_snapshot();
        if let Some(entry) = self.history.redo(HistorySnapshot {
            layers: current_layers,
            active_uid,
            paper_color: paper,
        }) {
            self.layer_stack.restore_snapshot(
                entry.snapshot.layers,
                entry.snapshot.active_uid,
                entry.snapshot.paper_color,
            );
            true
        } else {
            false
        }
    }

    pub fn get_allocated_kib(&self) -> f32 {
        let mut total = 0;
        for l in self.layer_stack.layers() {
            total += l.grid.allocated_bytes();
        }
        if let Some(ref scratch) = self.scratch_grid {
            total += scratch.allocated_bytes();
        }
        (total as f32) / 1024.0
    }
}
