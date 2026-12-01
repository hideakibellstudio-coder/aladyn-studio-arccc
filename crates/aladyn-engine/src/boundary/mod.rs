//! ARCcC Pillar 1 - Engine Boundary (Public API Facade & Stateless Orchestrators)
//! Manifesto Section 3:
//! - Single Facade that translates and delegates to stateless orchestrators.
//! - One EngineDocumentContext per document.
//! - Active stroke in progress is rasterized to a scratch grid and composited WYSIWYG with the active layer,
//!   allowing atomic Esc cancellation (zero History/Redo pollution) or atomic commit on pointerUp.

use crate::brush::materials::{BrushMaterialSession, MaterialRenderContext, OilSweptStrokeRenderer};
use crate::brush::{BrushEngine, BrushPreset, BrushPresetEngine, EngineType, StrokeInkLedger};
use crate::canvas::{SparseTileGrid, TileCoord, TILE_SIZE};
use crate::color::ColorEngine;
use crate::history::HistoryEngine;
use crate::infra::{EngineTelemetryCollector, EngineTelemetrySnapshot};
use crate::io::IoEngine;
use crate::layer::{LayerMetadata, LayerStackEngine, LayerStackSnapshot, RasterLayerNode};
use crate::selection::SelectionMask;
use crate::stroke::{PressureCalibration, PressureCalibrationSpec, StabilizerState, StrokeEngine};
use crate::texture::{get_builtin_textures, TextureDescriptor};
use crate::utils::{
    fnv1a_hash_bytes, union_rect, ColorHSV, ColorRGBA, ColorSpaceMode, DabInstance, ICCProfileId,
    PixelFormat, Point2D, PointerSample, Rect, SymmetryMode,
};
use std::f64::consts::PI;

#[inline]
fn rasterize_active_stroke_dabs(
    session: &mut ActiveStrokeSession,
    dabs: &[DabInstance],
    stroke_distance_px: f64,
    canvas_width: f64,
    canvas_height: f64,
    alpha_lock: bool,
    selection: &SelectionMask,
    paper_color: Option<ColorRGBA>,
) -> Option<Rect> {
    let use_swept_oil =
        session.preset.engine_type == EngineType::OilImpasto && !session.preset.is_eraser;
    let mut damage: Option<Rect> = None;

    for (lane, dab) in dabs.iter().enumerate() {
        let current_damage = if use_swept_oil && !dab.erase {
            while session.swept_oil_renderers.len() <= lane {
                session
                    .swept_oil_renderers
                    .push(OilSweptStrokeRenderer::new());
            }
            let renderer = &mut session.swept_oil_renderers[lane];
            let mut context = MaterialRenderContext {
                grid: &mut session.scratch_grid,
                canvas_width,
                canvas_height,
                alpha_lock,
                selection: Some(selection),
                ledger: Some(&mut session.ledger),
                scratch_grid: None,
                base_grid: Some(&session.base_layer_grid),
                paper_color,
                stroke_distance_px,
            };
            if renderer.is_active() {
                renderer.extend(dab, stroke_distance_px, &session.preset, &mut context)
            } else {
                renderer.begin(dab, stroke_distance_px, &session.preset, &mut context)
            }
        } else {
            while session.material_sessions.len() <= lane {
                session
                    .material_sessions
                    .push(BrushMaterialSession::new(session.preset.engine_type));
            }
            let material = &mut session.material_sessions[lane];
            BrushEngine::rasterize_dab_with_material_session_at_stroke_distance(
                &mut session.scratch_grid,
                dab,
                &session.preset,
                canvas_width,
                canvas_height,
                alpha_lock,
                Some(selection),
                Some(&mut session.ledger),
                None,
                Some(&session.base_layer_grid),
                paper_color,
                stroke_distance_px,
                material,
            )
        };

        damage = union_rect(damage, current_damage);
        session.dabs_count += 1;
    }

    damage
}

fn finish_active_material_strokes(
    session: &mut ActiveStrokeSession,
    canvas_width: f64,
    canvas_height: f64,
    alpha_lock: bool,
    selection: &SelectionMask,
    paper_color: Option<ColorRGBA>,
) {
    for material in &mut session.material_sessions {
        let mut context = MaterialRenderContext {
            grid: &mut session.scratch_grid,
            canvas_width,
            canvas_height,
            alpha_lock,
            selection: Some(selection),
            ledger: Some(&mut session.ledger),
            scratch_grid: None,
            base_grid: Some(&session.base_layer_grid),
            paper_color,
            stroke_distance_px: session.stroke_distance_px,
        };
        material.end_stroke(&session.preset, &mut context);
    }
}

fn finish_active_swept_oil_stroke(
    session: &mut ActiveStrokeSession,
    canvas_width: f64,
    canvas_height: f64,
    alpha_lock: bool,
    selection: &SelectionMask,
    paper_color: Option<ColorRGBA>,
) -> Option<Rect> {
    if session.preset.engine_type != EngineType::OilImpasto {
        return None;
    }

    let mut damage: Option<Rect> = None;
    for renderer in &mut session.swept_oil_renderers {
        if !renderer.is_active() {
            continue;
        }
        let mut context = MaterialRenderContext {
            grid: &mut session.scratch_grid,
            canvas_width,
            canvas_height,
            alpha_lock,
            selection: Some(selection),
            ledger: Some(&mut session.ledger),
            scratch_grid: None,
            base_grid: Some(&session.base_layer_grid),
            paper_color,
            stroke_distance_px: session.stroke_distance_px,
        };
        let current_damage = renderer.finish_last(&session.preset, &mut context);
        damage = union_rect(damage, current_damage);
    }
    damage
}
pub struct ActiveStrokeSession {
    pub target_layer_uid: u32,
    pub preset: BrushPreset,
    pub color: ColorRGBA,
    pub scratch_grid: SparseTileGrid,
    pub stabilizer: StabilizerState,
    pub pre_stroke_snapshot: LayerStackSnapshot,
    pub ledger: StrokeInkLedger,
    /// One continuous oil renderer per symmetry-generated dab lane.
    pub swept_oil_renderers: Vec<OilSweptStrokeRenderer>,
    /// One persistent material engine per symmetry lane for the active stroke.
    pub material_sessions: Vec<BrushMaterialSession>,
    pub base_layer_grid: SparseTileGrid,
    pub last_emitted_sample: Option<PointerSample>,
    /// Cumulative stabilized pointer travel in document pixels for this stroke.
    pub stroke_distance_px: f64,
    /// Last accepted segment speed, reused by stabilizer catch-up and liftoff flush.
    pub last_velocity_px_ms: Option<f64>,
    pub dabs_count: usize,
    pub accumulated_processing_ms: f64,
    pub accumulated_damage: Option<Rect>,
    pub unrecomposited_damage: Option<Rect>,
}

#[inline]
pub fn is_direct_clone_scratch_session(preset: &BrushPreset, alpha_lock: bool) -> bool {
    if preset.is_eraser
        || preset.engine_type == EngineType::Eraser
        || alpha_lock
        || preset.wet_mix > 0.01
    {
        return true;
    }
    matches!(
        preset.engine_type,
        EngineType::Standard
            | EngineType::Marker
            | EngineType::Watercolor
            | EngineType::OilImpasto
            | EngineType::Smudge
            | EngineType::Blur
    )
}

pub struct CreateDocumentSpec {
    pub name: Option<String>,
    pub width: usize,
    pub height: usize,
    pub dpi: Option<f64>,
    pub paper_color: Option<ColorRGBA>,
    pub paper_visible: Option<bool>,
    pub paper_texture_id: Option<String>,
    pub paper_texture_strength: Option<f64>,
    pub color_space: Option<ColorSpaceMode>,
    pub icc_profile: Option<ICCProfileId>,
    pub seed_starter_artwork: Option<bool>,
}

pub struct ExportRenderOptions {
    pub include_paper: Option<bool>,
    pub only_active_layer: Option<bool>,
    pub scale: Option<f64>,
}

pub struct EngineDocumentContext {
    pub document_name: String,
    pub width: usize,
    pub height: usize,
    pub dpi: f64,
    pub has_open_document: bool,
    pub pixel_format: PixelFormat,
    pub color_space: ColorSpaceMode,
    pub icc_profile: ICCProfileId,
    pub symmetry_mode: SymmetryMode,

    pub layer_stack: LayerStackEngine,
    pub preset_engine: BrushPresetEngine,
    pub selection: SelectionMask,
    pub history: HistoryEngine,

    pub active_preset_id: String,
    pub active_color: ColorRGBA,
    pub secondary_color: ColorRGBA,
    pub active_hsv: ColorHSV,
    pub pressure_calibration: PressureCalibration,

    pub active_stroke: Option<ActiveStrokeSession>,
    pub composited_buffer: Vec<u8>,
    pub last_damage_rect: Option<Rect>,
    pub pending_blit_rect: Option<Rect>,
}

impl EngineDocumentContext {
    pub fn new(width: usize, height: usize) -> Self {
        let active_color = ColorRGBA::new(30, 41, 59, 255);
        let secondary_color = ColorRGBA::new(226, 109, 92, 255);
        let active_hsv = ColorEngine::rgb_to_hsv(active_color);

        Self {
            document_name: "Ilustração Estúdio".to_string(),
            width,
            height,
            dpi: 300.0,
            has_open_document: true,
            pixel_format: PixelFormat::RGBA8,
            color_space: ColorSpaceMode::LinearLight,
            icc_profile: ICCProfileId::SrgbIec61966,
            symmetry_mode: SymmetryMode::None,

            layer_stack: LayerStackEngine::new(),
            preset_engine: BrushPresetEngine::new(),
            selection: SelectionMask::new(),
            history: HistoryEngine::new(50),

            active_preset_id: "g-pen-ink".to_string(),
            active_color,
            secondary_color,
            active_hsv,
            pressure_calibration: PressureCalibration::default(),

            active_stroke: None,
            composited_buffer: vec![0u8; width * height * 4],
            last_damage_rect: None,
            pending_blit_rect: None,
        }
    }
}

pub struct AladynPaintingEngineFacade {
    ctx: EngineDocumentContext,
    global_pressure_calibration: PressureCalibration,
}

impl Default for AladynPaintingEngineFacade {
    fn default() -> Self {
        Self::new(1024, 768, true, true)
    }
}

impl AladynPaintingEngineFacade {
    pub fn new(
        width: usize,
        height: usize,
        seed_starter_artwork: bool,
        start_with_open_document: bool,
    ) -> Self {
        let mut facade = Self {
            ctx: EngineDocumentContext::new(width, height),
            global_pressure_calibration: PressureCalibration::default(),
        };
        facade.ctx.pressure_calibration = facade.global_pressure_calibration;

        if start_with_open_document {
            facade.ctx.has_open_document = true;
            if seed_starter_artwork {
                facade.seed_starter_studio_illustration();
            }
            facade.recomposite_full_document();
        } else {
            facade.close_document();
        }

        facade
    }

    pub fn context(&self) -> &EngineDocumentContext {
        &self.ctx
    }

    pub fn context_mut(&mut self) -> &mut EngineDocumentContext {
        &mut self.ctx
    }

    pub fn create_document(&mut self, spec: CreateDocumentSpec) {
        let w = spec.width.clamp(64, 4096);
        let h = spec.height.clamp(64, 4096);
        self.ctx = EngineDocumentContext::new(w, h);
        self.ctx.pressure_calibration = self.global_pressure_calibration;
        self.ctx.has_open_document = true;
        self.ctx.document_name = spec.name.unwrap_or_else(|| "Sem Título".to_string());
        self.ctx.dpi = spec.dpi.unwrap_or(300.0).clamp(72.0, 1200.0);

        if let Some(pc) = spec.paper_color {
            self.ctx.layer_stack.set_paper_color(pc);
        }
        if let Some(pv) = spec.paper_visible {
            self.ctx.layer_stack.set_paper_visible(pv);
        }
        if let Some(ptid) = spec.paper_texture_id {
            self.ctx.layer_stack.set_paper_texture_id(ptid);
        }
        if let Some(pts) = spec.paper_texture_strength {
            self.ctx.layer_stack.set_paper_texture_strength(pts);
        }
        if let Some(cs) = spec.color_space {
            self.ctx.color_space = cs;
        }
        if let Some(icc) = spec.icc_profile {
            self.ctx.icc_profile = icc;
        }

        if spec.seed_starter_artwork.unwrap_or(false) {
            self.seed_starter_studio_illustration();
        }
        self.recomposite_full_document();
    }

    pub fn close_document(&mut self) {
        self.ctx.active_stroke = None;
        for layer in self.ctx.layer_stack.layers_mut() {
            layer.grid.clear();
        }
        self.ctx.history.clear();
        self.ctx.selection.clear();
        self.ctx.composited_buffer.fill(0);
        self.ctx.last_damage_rect = None;
        self.ctx.pending_blit_rect = None;
        self.ctx.has_open_document = false;
        EngineTelemetryCollector::update_tile_memory(0, 0);
    }

    pub fn seed_starter_studio_illustration(&mut self) {
        if self.ctx.layer_stack.layers().len() < 2 {
            self.ctx
                .layer_stack
                .add_layer(Some("Layer 2".to_string()), None);
        }

        let cx = (self.ctx.width as f64) * 0.5;
        let cy = (self.ctx.height as f64) * 0.5;

        let airbrush = self.ctx.preset_engine.get_preset("soft-airbrush");
        let watercolor = self.ctx.preset_engine.get_preset("watercolor-wash");
        let g_pen = self.ctx.preset_engine.get_preset("g-pen-ink");

        let warm_coral = ColorRGBA::new(234, 112, 91, 255);
        let teal_accent = ColorRGBA::new(56, 148, 163, 255);
        let gold_highlight = ColorRGBA::new(244, 192, 95, 255);

        // Paint on Base Colors layer (layers[0])
        {
            let color_layer = &mut self.ctx.layer_stack.layers_mut()[0];
            for i in 0..24 {
                let angle = (i as f64 / 24.0) * PI * 2.0;
                let rx = cx + angle.cos() * 95.0;
                let ry = cy - 20.0 + angle.sin() * 95.0;
                let dab = crate::utils::DabInstance {
                    x: rx,
                    y: ry,
                    radius: 46.0,
                    opacity: 0.25,
                    hardness: watercolor.hardness,
                    angle_rad: angle,
                    roundness: 0.9,
                    color: warm_coral,
                    erase: false,
                    texture_id: "cold-press".to_string(),
                    texture_strength: 0.5,
                    wet_mix: 0.0,
                    tip_shape_id: None,
                };
                BrushEngine::rasterize_dab(
                    &mut color_layer.grid,
                    &dab,
                    &watercolor,
                    self.ctx.width as f64,
                    self.ctx.height as f64,
                    false,
                    None,
                    None,
                    None,
                    None,
                    None,
                );
            }

            for i in 0..18 {
                let t = i as f64 / 17.0;
                let rx = cx - 140.0 + t * 280.0;
                let ry = cy + 65.0 + (t * PI * 2.0).sin() * 28.0;
                let dab = crate::utils::DabInstance {
                    x: rx,
                    y: ry,
                    radius: 38.0,
                    opacity: 0.32,
                    hardness: airbrush.hardness,
                    angle_rad: 0.0,
                    roundness: 1.0,
                    color: teal_accent,
                    erase: false,
                    texture_id: "canvas-weave".to_string(),
                    texture_strength: 0.45,
                    wet_mix: 0.0,
                    tip_shape_id: None,
                };
                BrushEngine::rasterize_dab(
                    &mut color_layer.grid,
                    &dab,
                    &airbrush,
                    self.ctx.width as f64,
                    self.ctx.height as f64,
                    false,
                    None,
                    None,
                    None,
                    None,
                    None,
                );
            }

            let gold_dab = crate::utils::DabInstance {
                x: cx,
                y: cy - 25.0,
                radius: 52.0,
                opacity: 0.45,
                hardness: 0.3,
                angle_rad: 0.0,
                roundness: 1.0,
                color: gold_highlight,
                erase: false,
                texture_id: "cold-press".to_string(),
                texture_strength: 0.35,
                wet_mix: 0.0,
                tip_shape_id: None,
            };
            BrushEngine::rasterize_dab(
                &mut color_layer.grid,
                &gold_dab,
                &watercolor,
                self.ctx.width as f64,
                self.ctx.height as f64,
                false,
                None,
                None,
                None,
                None,
                None,
            );
        }

        // Paint crisp botanical ink lineart on Lineart & Ink layer (layers[1])
        {
            let ink_layer = &mut self.ctx.layer_stack.layers_mut()[1];
            let ink_color = ColorRGBA::new(28, 35, 49, 255);
            let steps = 90;
            for i in 0..=steps {
                let t = i as f64 / steps as f64;
                let theta = t * PI * 2.0;
                let r = 105.0 + (theta * 3.0).sin() * 14.0;
                let px = cx + theta.cos() * r;
                let py = cy - 20.0 + theta.sin() * r;
                let pressure = 0.4 + 0.55 * (t * PI).sin();
                let dab = crate::utils::DabInstance {
                    x: px,
                    y: py,
                    radius: (g_pen.size_px * pressure * 0.45).max(1.5),
                    opacity: 0.95,
                    hardness: g_pen.hardness,
                    angle_rad: theta,
                    roundness: 1.0,
                    color: ink_color,
                    erase: false,
                    texture_id: "none".to_string(),
                    texture_strength: 0.0,
                    wet_mix: 0.0,
                    tip_shape_id: None,
                };
                BrushEngine::rasterize_dab(
                    &mut ink_layer.grid,
                    &dab,
                    &g_pen,
                    self.ctx.width as f64,
                    self.ctx.height as f64,
                    false,
                    None,
                    None,
                    None,
                    None,
                    None,
                );
            }
        }
    }

    pub fn begin_stroke(&mut self, sample: PointerSample) {
        if !self.ctx.has_open_document {
            return;
        }
        let active_layer = self.ctx.layer_stack.get_active_layer();
        if !active_layer.visible || active_layer.locked || active_layer.is_group() {
            return;
        }

        let processing_started_ms = EngineTelemetryCollector::now_ms();
        let pre_stroke_snapshot = self.ctx.layer_stack.clone_stack_cow();
        let preset = self
            .ctx
            .preset_engine
            .get_preset(&self.ctx.active_preset_id);
        let mut stabilizer = StrokeEngine::create_state();

        let cal_sample = PointerSample {
            x: sample.x,
            y: sample.y,
            pressure: self.ctx.pressure_calibration.apply(sample.pressure),
            tilt_x: sample.tilt_x,
            tilt_y: sample.tilt_y,
            timestamp_ms: sample.timestamp_ms,
        };

        let effective_stabilizer = if preset.stabilizer_enabled {
            preset.stabilizer
        } else {
            0.0
        };
        let smoothed =
            StrokeEngine::stabilize_sample(&mut stabilizer, cal_sample, effective_stabilizer);
        stabilizer.knot_history = vec![smoothed];

        let use_direct_clone = is_direct_clone_scratch_session(&preset, active_layer.alpha_lock);
        let base_layer_grid = active_layer.grid.clone_cow();
        let scratch_grid = if use_direct_clone {
            active_layer.grid.clone_cow()
        } else {
            SparseTileGrid::new(self.ctx.pixel_format)
        };
        let ledger = StrokeInkLedger::new();

        let mut session = ActiveStrokeSession {
            target_layer_uid: active_layer.uid,
            preset: preset.clone(),
            color: self.ctx.active_color,
            scratch_grid,
            stabilizer,
            pre_stroke_snapshot,
            ledger,
            swept_oil_renderers: Vec::new(),
            material_sessions: Vec::new(),
            base_layer_grid,
            last_emitted_sample: Some(smoothed),
            stroke_distance_px: 0.0,
            last_velocity_px_ms: None,
            dabs_count: 0,
            accumulated_processing_ms: 0.0,
            accumulated_damage: None,
            unrecomposited_damage: None,
        };

        let effective_paper_color = if self.ctx.layer_stack.paper_visible() {
            Some(self.ctx.layer_stack.paper_color())
        } else {
            None
        };

        let dabs = BrushEngine::build_dabs_for_sample(
            &smoothed,
            0.0,
            &preset,
            session.color,
            self.ctx.width as f64,
            self.ctx.height as f64,
            self.ctx.symmetry_mode,
            None,
        );

        let canvas_w = self.ctx.width as f64;
        let canvas_h = self.ctx.height as f64;
        let alpha_lock = active_layer.alpha_lock;
        let sel = &self.ctx.selection;

        let step_damage = rasterize_active_stroke_dabs(
            &mut session,
            &dabs,
            0.0,
            canvas_w,
            canvas_h,
            alpha_lock,
            sel,
            effective_paper_color,
        );

        session.accumulated_damage = union_rect(session.accumulated_damage, step_damage);
        session.accumulated_processing_ms +=
            EngineTelemetryCollector::elapsed_ms_since(processing_started_ms);
        self.ctx.active_stroke = Some(session);

        if let Some(dmg) = step_damage {
            self.recomposite_region(Some(dmg), false);
        }
    }

    pub fn move_stroke(&mut self, sample: PointerSample, defer_recomposite: bool) {
        let session = match self.ctx.active_stroke.as_mut() {
            Some(s) => s,
            None => return,
        };

        let active_layer = match self
            .ctx
            .layer_stack
            .get_layer_by_uid(session.target_layer_uid)
        {
            Some(l) => l,
            None => return,
        };
        let processing_started_ms = EngineTelemetryCollector::now_ms();
        let alpha_lock = active_layer.alpha_lock;

        let cal_sample = PointerSample {
            x: sample.x,
            y: sample.y,
            pressure: self.ctx.pressure_calibration.apply(sample.pressure),
            tilt_x: sample.tilt_x,
            tilt_y: sample.tilt_y,
            timestamp_ms: sample.timestamp_ms,
        };

        let effective_stabilizer = if session.preset.stabilizer_enabled {
            session.preset.stabilizer
        } else {
            0.0
        };
        let smoothed = StrokeEngine::stabilize_sample(
            &mut session.stabilizer,
            cal_sample,
            effective_stabilizer,
        );

        let last_sample = session.last_emitted_sample;
        let segment_length = last_sample
            .map(|previous| (smoothed.x - previous.x).hypot(smoothed.y - previous.y))
            .unwrap_or(0.0);
        let segment_duration_ms = last_sample
            .map(|previous| (smoothed.timestamp_ms - previous.timestamp_ms).max(1.0))
            .unwrap_or(16.0);
        let velocity_px_ms = segment_length / segment_duration_ms;
        session.last_velocity_px_ms = Some(velocity_px_ms);

        let size_factor = BrushEngine::calculate_size_factor(
            smoothed.pressure,
            Some(velocity_px_ms),
            &session.preset,
        );
        let current_radius = (session.preset.size_px * size_factor) * 0.5;

        let spacing_ratio = session.preset.spacing_ratio.max(0.04);
        let effective_diameter = (current_radius * 2.0).max(0.5);
        let step_px = if session.preset.engine_type == EngineType::OilImpasto {
            OilSweptStrokeRenderer::recommended_pose_spacing_px(effective_diameter, spacing_ratio)
        } else if session.preset.engine_type == EngineType::Inker {
            (effective_diameter * spacing_ratio).max(0.25)
        } else {
            let large_thresh = 48.0;
            let base_step = (effective_diameter * spacing_ratio).max(0.35);
            if current_radius <= large_thresh {
                base_step
            } else {
                let max_r = 250.0;
                let max_spacing = 0.35f64;
                let t = ((current_radius - large_thresh) / (max_r - large_thresh)).min(1.0);
                let smooth_t = t * t * (3.0 - 2.0 * t);
                let target_ratio = 0.18f64;
                let base_ratio = base_step / effective_diameter;
                let eff_ratio =
                    max_spacing.min(base_ratio + (target_ratio - base_ratio) * smooth_t);
                base_step.max(eff_ratio * effective_diameter)
            }
        };

        let (samples, angles) = StrokeEngine::emit_spaced_samples(
            &mut session.stabilizer,
            session.last_emitted_sample,
            smoothed,
            step_px,
            true,
        );

        if samples.is_empty() {
            return;
        }

        let max_dabs = if current_radius >= 250.0 {
            32
        } else if current_radius >= 100.0 {
            64
        } else {
            128
        };
        let sample_distances = StrokeEngine::cumulative_spaced_path_distances(
            session.stroke_distance_px,
            step_px,
            samples.len(),
        );
        let (eff_samples, eff_angles, eff_distances) = if samples.len() > max_dabs {
            let mut s_vec = Vec::with_capacity(max_dabs);
            let mut a_vec = Vec::with_capacity(max_dabs);
            let mut d_vec = Vec::with_capacity(max_dabs);
            for k in 0..max_dabs {
                // Include both endpoints so the next batch starts at the actual emitted tip.
                let fraction = k as f64 / (max_dabs - 1).max(1) as f64;
                let idx = (fraction * (samples.len() - 1) as f64).round() as usize;
                s_vec.push(samples[idx]);
                a_vec.push(angles[idx]);
                d_vec.push(sample_distances[idx]);
            }
            (s_vec, a_vec, d_vec)
        } else {
            (samples, angles, sample_distances)
        };

        let effective_paper_color = if self.ctx.layer_stack.paper_visible() {
            Some(self.ctx.layer_stack.paper_color())
        } else {
            None
        };

        let mut step_damage: Option<Rect> = None;
        let canvas_w = self.ctx.width as f64;
        let canvas_h = self.ctx.height as f64;
        let symmetry = self.ctx.symmetry_mode;
        let sel = &self.ctx.selection;

        for i in 0..eff_samples.len() {
            let dabs = BrushEngine::build_dabs_for_sample(
                &eff_samples[i],
                eff_angles[i],
                &session.preset,
                session.color,
                canvas_w,
                canvas_h,
                symmetry,
                Some(velocity_px_ms),
            );
            let sample_damage = rasterize_active_stroke_dabs(
                session,
                &dabs,
                eff_distances[i],
                canvas_w,
                canvas_h,
                alpha_lock,
                sel,
                effective_paper_color,
            );
            step_damage = union_rect(step_damage, sample_damage);
            session.stroke_distance_px = eff_distances[i];
            session.last_emitted_sample = Some(eff_samples[i]);
        }

        if step_damage.is_some() {
            session.accumulated_damage = union_rect(session.accumulated_damage, step_damage);
        }
        session.accumulated_processing_ms +=
            EngineTelemetryCollector::elapsed_ms_since(processing_started_ms);

        if !defer_recomposite {
            let dirty = union_rect(session.unrecomposited_damage, step_damage);
            session.unrecomposited_damage = None;
            if let Some(r) = dirty {
                self.recomposite_region(Some(r), false);
            }
        } else if step_damage.is_some() {
            session.unrecomposited_damage = union_rect(session.unrecomposited_damage, step_damage);
        }
    }

    pub fn flush_pending_recomposite(&mut self) {
        if let Some(session) = self.ctx.active_stroke.as_mut() {
            if let Some(dirty) = session.unrecomposited_damage.take() {
                self.recomposite_region(Some(dirty), false);
            }
        }
    }

    pub fn tick_stroke_catchup(&mut self, current_time_ms: f64) -> bool {
        let session = match self.ctx.active_stroke.as_mut() {
            Some(s) => s,
            None => return false,
        };
        let effective_stabilizer = if session.preset.stabilizer_enabled {
            session.preset.stabilizer
        } else {
            0.0
        };
        if effective_stabilizer <= 0.01 {
            return false;
        }

        let active_layer = match self
            .ctx
            .layer_stack
            .get_layer_by_uid(session.target_layer_uid)
        {
            Some(l) => l,
            None => return false,
        };
        let alpha_lock = active_layer.alpha_lock;

        if session.stabilizer.raw_history.is_empty() {
            return false;
        }
        let last_raw = *session.stabilizer.raw_history.last().unwrap();
        let smoothed = match session.stabilizer.smoothed_sample {
            Some(s) => s,
            None => return false,
        };

        if (last_raw.x - smoothed.x).hypot(last_raw.y - smoothed.y) < 0.4 {
            return false;
        }

        let processing_started_ms = EngineTelemetryCollector::now_ms();
        let next_smoothed = StrokeEngine::catchup_sample(
            &mut session.stabilizer,
            &last_raw,
            current_time_ms,
            effective_stabilizer,
        );

        let spacing_ratio = session.preset.spacing_ratio.max(0.04);
        let catchup_size_factor = BrushEngine::calculate_size_factor(
            next_smoothed.pressure,
            session.last_velocity_px_ms,
            &session.preset,
        );
        let catchup_diameter = (session.preset.size_px * catchup_size_factor).max(0.5);
        let step_px = if session.preset.engine_type == EngineType::OilImpasto {
            OilSweptStrokeRenderer::recommended_pose_spacing_px(catchup_diameter, spacing_ratio)
        } else if session.preset.engine_type == EngineType::Inker {
            (catchup_diameter * spacing_ratio).max(0.75)
        } else {
            (catchup_diameter * spacing_ratio).max(0.40)
        };

        let (samples, angles) = StrokeEngine::emit_spaced_samples(
            &mut session.stabilizer,
            session.last_emitted_sample,
            next_smoothed,
            step_px,
            true,
        );

        if samples.is_empty() {
            return false;
        }

        let effective_paper_color = if self.ctx.layer_stack.paper_visible() {
            Some(self.ctx.layer_stack.paper_color())
        } else {
            None
        };

        let canvas_w = self.ctx.width as f64;
        let canvas_h = self.ctx.height as f64;
        let mut step_damage: Option<Rect> = None;
        let sel = &self.ctx.selection;

        let sample_distances = StrokeEngine::cumulative_spaced_path_distances(
            session.stroke_distance_px,
            step_px,
            samples.len(),
        );
        for i in 0..samples.len() {
            let dabs = BrushEngine::build_dabs_for_sample(
                &samples[i],
                angles[i],
                &session.preset,
                session.color,
                canvas_w,
                canvas_h,
                self.ctx.symmetry_mode,
                session.last_velocity_px_ms,
            );
            let sample_damage = rasterize_active_stroke_dabs(
                session,
                &dabs,
                sample_distances[i],
                canvas_w,
                canvas_h,
                alpha_lock,
                sel,
                effective_paper_color,
            );
            step_damage = union_rect(step_damage, sample_damage);
            session.stroke_distance_px = sample_distances[i];
            session.last_emitted_sample = Some(samples[i]);
        }

        session.accumulated_damage = union_rect(session.accumulated_damage, step_damage);
        session.accumulated_processing_ms +=
            EngineTelemetryCollector::elapsed_ms_since(processing_started_ms);

        if let Some(dmg) = step_damage {
            self.recomposite_region(Some(dmg), false);
            true
        } else {
            false
        }
    }

    pub fn get_active_stroke_tip_pos(&self) -> Option<Point2D> {
        let session = self.ctx.active_stroke.as_ref()?;
        let smoothed = session.stabilizer.smoothed_sample?;
        let eff = if session.preset.stabilizer_enabled {
            session.preset.stabilizer
        } else {
            0.0
        };
        if eff <= 0.01 {
            return None;
        }
        Some(Point2D::new(smoothed.x, smoothed.y))
    }

    /// Canonical preset mutation shared by native host and the WebAssembly adapter.
    /// The shallow object merge intentionally matches the existing WASM public contract.
    pub fn set_active_preset_id(&mut self, id: String) {
        self.ctx.active_preset_id = id;
    }

    pub fn update_active_preset_json(&mut self, patch_json: &str) -> bool {
        let preset = self
            .ctx
            .preset_engine
            .get_preset(&self.ctx.active_preset_id);
        let patch = match serde_json::from_str::<serde_json::Value>(patch_json) {
            Ok(value) => value,
            Err(_) => return false,
        };
        let mut current = match serde_json::to_value(&preset) {
            Ok(value) => value,
            Err(_) => return false,
        };
        let (Some(current_object), Some(patch_object)) =
            (current.as_object_mut(), patch.as_object())
        else {
            return false;
        };
        for (key, value) in patch_object {
            current_object.insert(key.clone(), value.clone());
        }
        let updated = match serde_json::from_value::<BrushPreset>(current) {
            Ok(value) => value,
            Err(_) => return false,
        };
        if updated.validate_material_parameters().is_err() {
            return false;
        }
        self.ctx.preset_engine.set_preset(updated);
        true
    }

    pub fn set_active_color(&mut self, color: ColorRGBA) {
        self.ctx.active_color = color;
        self.ctx.active_hsv = ColorEngine::rgb_to_hsv(color);
    }

    pub fn set_secondary_color(&mut self, color: ColorRGBA) {
        self.ctx.secondary_color = color;
    }

    pub fn set_symmetry_mode(&mut self, mode: &str) {
        self.ctx.symmetry_mode = SymmetryMode::from_str(mode);
    }

    pub fn set_color_space(&mut self, mode: &str) {
        self.ctx.color_space = ColorSpaceMode::from_str(mode);
        self.recomposite_full_document();
    }

    pub fn set_icc_profile(&mut self, profile: &str) {
        self.ctx.icc_profile = ICCProfileId::from_str(profile);
    }

    pub fn set_paper_color(&mut self, color: ColorRGBA) {
        self.ctx.layer_stack.set_paper_color(color);
        self.recomposite_full_document();
    }

    pub fn set_paper_visible(&mut self, visible: bool) {
        self.ctx.layer_stack.set_paper_visible(visible);
        self.recomposite_full_document();
    }

    /// Layer operations preserve the current production WASM semantics:
    /// the layer stack mutates and recomposites without synthesizing history entries.
    /// Undo policy for structural layer changes remains a separately evidenced decision.
    pub fn set_active_layer_uid(&mut self, uid: u32) {
        self.ctx.layer_stack.set_active_layer_uid(uid);
    }

    pub fn add_layer(&mut self, name: Option<String>, parent_uid: Option<u32>) -> u32 {
        let actual_parent = parent_uid.filter(|uid| *uid > 0);
        let uid = self.ctx.layer_stack.add_layer(name, actual_parent).uid;
        self.recomposite_full_document();
        uid
    }

    pub fn add_group(&mut self, name: Option<String>, parent_uid: Option<u32>) -> u32 {
        let actual_parent = parent_uid.filter(|uid| *uid > 0);
        let uid = self.ctx.layer_stack.add_group(name, actual_parent).uid;
        self.recomposite_full_document();
        uid
    }

    pub fn set_layer_parent(&mut self, uid: u32, parent_uid: Option<u32>) -> bool {
        let actual_parent = parent_uid.filter(|parent| *parent > 0);
        let changed = self.ctx.layer_stack.set_layer_parent(uid, actual_parent);
        if changed {
            self.recomposite_full_document();
        }
        changed
    }

    pub fn set_layer_collapsed(&mut self, uid: u32, collapsed: bool) -> bool {
        self.ctx.layer_stack.set_layer_collapsed(uid, collapsed)
    }

    pub fn set_group_pass_through(&mut self, uid: u32, pass_through: bool) -> bool {
        let changed = self
            .ctx
            .layer_stack
            .set_group_pass_through(uid, pass_through);
        if changed {
            self.recomposite_full_document();
        }
        changed
    }

    pub fn flatten_group(&mut self, group_uid: u32) -> bool {
        let (width, height, color_space) = (self.ctx.width, self.ctx.height, self.ctx.color_space);
        let (changed, damage) =
            self.ctx
                .layer_stack
                .flatten_group(group_uid, width, height, color_space);
        if changed {
            self.recomposite_region(damage, true);
        }
        changed
    }

    pub fn is_group(&self, uid: u32) -> bool {
        self.ctx
            .layer_stack
            .get_layer_by_uid(uid)
            .map(|layer| layer.is_group())
            .unwrap_or(false)
    }

    pub fn duplicate_layer(&mut self, uid: u32) -> Option<u32> {
        let duplicated = self.ctx.layer_stack.duplicate_layer(uid);
        if duplicated.is_some() {
            self.recomposite_full_document();
        }
        duplicated
    }

    pub fn delete_layer(&mut self, uid: u32) -> bool {
        let changed = self.ctx.layer_stack.delete_layer(uid);
        if changed {
            self.recomposite_full_document();
        }
        changed
    }

    pub fn reorder_layer(&mut self, uid: u32, direction_up: bool) -> bool {
        let changed = self.ctx.layer_stack.reorder_layer(uid, direction_up);
        if changed {
            self.recomposite_full_document();
        }
        changed
    }

    pub fn merge_layer_down(&mut self, uid: u32) -> bool {
        let (width, height, color_space) = (self.ctx.width, self.ctx.height, self.ctx.color_space);
        let (changed, damage) =
            self.ctx
                .layer_stack
                .merge_layer_down(uid, width, height, color_space);
        if changed {
            self.recomposite_region(damage, true);
        }
        changed
    }

    pub fn set_layer_opacity(&mut self, uid: u32, opacity: f64) {
        if let Some(layer) = self.ctx.layer_stack.get_layer_by_uid_mut(uid) {
            layer.opacity = opacity.clamp(0.0, 1.0);
            self.recomposite_full_document();
        }
    }

    pub fn set_layer_blend_mode(&mut self, uid: u32, mode: &str) {
        if let Some(layer) = self.ctx.layer_stack.get_layer_by_uid_mut(uid) {
            layer.blend_mode = crate::utils::BlendMode::from_str(mode);
            self.recomposite_full_document();
        }
    }

    pub fn set_layer_visible(&mut self, uid: u32, visible: bool) {
        if let Some(layer) = self.ctx.layer_stack.get_layer_by_uid_mut(uid) {
            layer.visible = visible;
            self.recomposite_full_document();
        }
    }

    pub fn set_layer_locked(&mut self, uid: u32, locked: bool) {
        if let Some(layer) = self.ctx.layer_stack.get_layer_by_uid_mut(uid) {
            layer.locked = locked;
        }
    }

    pub fn set_layer_alpha_lock(&mut self, uid: u32, alpha_lock: bool) {
        if let Some(layer) = self.ctx.layer_stack.get_layer_by_uid_mut(uid) {
            layer.alpha_lock = alpha_lock;
        }
    }

    pub fn set_layer_clipping_mask(&mut self, uid: u32, clipping_mask: bool) {
        if let Some(layer) = self.ctx.layer_stack.get_layer_by_uid_mut(uid) {
            layer.clipping_mask = clipping_mask;
            self.recomposite_full_document();
        }
    }

    pub fn set_layer_name(&mut self, uid: u32, name: String) {
        if let Some(layer) = self.ctx.layer_stack.get_layer_by_uid_mut(uid) {
            layer.name = name;
        }
    }

    pub fn update_layer_properties(
        &mut self,
        uid: u32,
        name: Option<String>,
        visible: Option<bool>,
        locked: Option<bool>,
        alpha_lock: Option<bool>,
        clipping_mask: Option<bool>,
        opacity: Option<f64>,
        blend_mode: Option<String>,
        parent_uid: Option<u32>,
        collapsed: Option<bool>,
    ) {
        let mut needs_recomposite = false;
        if let Some(layer) = self.ctx.layer_stack.get_layer_by_uid_mut(uid) {
            if let Some(value) = name {
                layer.name = value;
            }
            if let Some(value) = visible {
                layer.visible = value;
                needs_recomposite = true;
            }
            if let Some(value) = locked {
                layer.locked = value;
            }
            if let Some(value) = alpha_lock {
                layer.alpha_lock = value;
            }
            if let Some(value) = clipping_mask {
                layer.clipping_mask = value;
                needs_recomposite = true;
            }
            if let Some(value) = opacity {
                layer.opacity = value.clamp(0.0, 1.0);
                needs_recomposite = true;
            }
            if let Some(value) = blend_mode {
                layer.blend_mode = crate::utils::BlendMode::from_str(&value);
                needs_recomposite = true;
            }
            if let Some(value) = collapsed {
                layer.collapsed = value;
            }
        }
        if let Some(parent_uid) = parent_uid {
            let parent = if parent_uid == 0 {
                None
            } else {
                Some(parent_uid)
            };
            if self.ctx.layer_stack.set_layer_parent(uid, parent) {
                needs_recomposite = true;
            }
        }
        if needs_recomposite {
            self.recomposite_full_document();
        }
    }

    pub fn update_layer_properties_json(
        &mut self,
        uid: u32,
        patch_json: &str,
    ) -> Result<(), String> {
        let patch: serde_json::Value = serde_json::from_str(patch_json)
            .map_err(|error| format!("invalid layer patch JSON: {error}"))?;
        let object = patch
            .as_object()
            .ok_or_else(|| "layer patch must be a JSON object".to_string())?;
        let parent_uid = object
            .get("parentUid")
            .and_then(serde_json::Value::as_u64)
            .map(|value| u32::try_from(value).map_err(|_| "parentUid exceeds u32".to_string()))
            .transpose()?;

        self.update_layer_properties(
            uid,
            object
                .get("name")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string),
            object.get("visible").and_then(serde_json::Value::as_bool),
            object.get("locked").and_then(serde_json::Value::as_bool),
            object.get("alphaLock").and_then(serde_json::Value::as_bool),
            object
                .get("clippingMask")
                .and_then(serde_json::Value::as_bool),
            object.get("opacity").and_then(serde_json::Value::as_f64),
            object
                .get("blendMode")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string),
            parent_uid,
            object.get("collapsed").and_then(serde_json::Value::as_bool),
        );
        Ok(())
    }

    pub fn set_selection_rect(&mut self, rect: Option<Rect>) {
        let width = self.ctx.width as f64;
        let height = self.ctx.height as f64;
        self.ctx.selection.set_rect_selection(rect, width, height);
    }

    pub fn clear_selection(&mut self) {
        self.ctx.selection.clear();
    }

    pub fn invert_selection(&mut self) {
        self.ctx.selection.invert();
    }

    pub fn expand_selection(&mut self, pixels: f64) {
        let width = self.ctx.width as f64;
        let height = self.ctx.height as f64;
        self.ctx.selection.expand(pixels, width, height);
    }

    pub fn get_layer_thumbnail_pixels(
        &self,
        uid: u32,
        thumb_width: usize,
        thumb_height: usize,
    ) -> Vec<u8> {
        let mut output = vec![0u8; thumb_width * thumb_height * 4];
        if thumb_width == 0 || thumb_height == 0 {
            return output;
        }
        let layer = match self.ctx.layer_stack.get_layer_by_uid(uid) {
            Some(layer) => layer,
            None => return output,
        };
        let scale_x = self.ctx.width as f64 / thumb_width as f64;
        let scale_y = self.ctx.height as f64 / thumb_height as f64;
        for y in 0..thumb_height {
            let source_y = (y as f64 * scale_y).floor();
            for x in 0..thumb_width {
                let source_x = (x as f64 * scale_x).floor();
                let pixel = layer.grid.read_pixel(source_x, source_y);
                let offset = (y * thumb_width + x) * 4;
                output[offset] = pixel.r;
                output[offset + 1] = pixel.g;
                output[offset + 2] = pixel.b;
                output[offset + 3] = pixel.a;
            }
        }
        output
    }

    pub fn end_stroke(&mut self) {
        let mut session = match self.ctx.active_stroke.take() {
            Some(s) => s,
            None => return,
        };
        let processing_started_ms = EngineTelemetryCollector::now_ms();

        let mut liftoff_damage = session.unrecomposited_damage.take();

        if session.dabs_count > 0 {
            let effective_paper_color = if self.ctx.layer_stack.paper_visible() {
                Some(self.ctx.layer_stack.paper_color())
            } else {
                None
            };
            let active_layer = self
                .ctx
                .layer_stack
                .get_layer_by_uid_mut(session.target_layer_uid);
            if let Some(layer) = active_layer {
                let alpha_lock = layer.alpha_lock;
                let canvas_w = self.ctx.width as f64;
                let canvas_h = self.ctx.height as f64;
                let symmetry = self.ctx.symmetry_mode;
                let sel = &self.ctx.selection;

                // Flush remaining lookahead segment with adaptive spacing
                let spacing_ratio = session.preset.spacing_ratio.max(0.04);
                let p_last_pressure = session
                    .last_emitted_sample
                    .map(|sample| sample.pressure)
                    .unwrap_or(1.0);
                let last_size_factor = BrushEngine::calculate_size_factor(
                    p_last_pressure,
                    session.last_velocity_px_ms,
                    &session.preset,
                );
                let last_eff_size = (session.preset.size_px * last_size_factor).max(0.5);
                let step_px = if session.preset.engine_type == EngineType::OilImpasto {
                    OilSweptStrokeRenderer::recommended_pose_spacing_px(
                        last_eff_size,
                        spacing_ratio,
                    )
                } else if session.preset.engine_type == EngineType::Inker {
                    (last_eff_size * spacing_ratio).max(0.25)
                } else {
                    (last_eff_size * spacing_ratio).max(0.35)
                };

                let (flush_samples, flush_angles) =
                    StrokeEngine::flush_lookahead_remaining(&mut session.stabilizer, step_px);
                let flush_distances = StrokeEngine::cumulative_spaced_path_distances(
                    session.stroke_distance_px,
                    step_px,
                    flush_samples.len(),
                );
                if !flush_samples.is_empty() {
                    let mut flush_damage: Option<Rect> = None;
                    for i in 0..flush_samples.len() {
                        let dabs = BrushEngine::build_dabs_for_sample(
                            &flush_samples[i],
                            flush_angles[i],
                            &session.preset,
                            session.color,
                            canvas_w,
                            canvas_h,
                            symmetry,
                            session.last_velocity_px_ms,
                        );
                        let sample_damage = rasterize_active_stroke_dabs(
                            &mut session,
                            &dabs,
                            flush_distances[i],
                            canvas_w,
                            canvas_h,
                            alpha_lock,
                            sel,
                            effective_paper_color,
                        );
                        flush_damage = union_rect(flush_damage, sample_damage);
                        session.stroke_distance_px = flush_distances[i];
                        session.last_emitted_sample = Some(flush_samples[i]);
                    }
                    session.accumulated_damage =
                        union_rect(session.accumulated_damage, flush_damage);
                    liftoff_damage = union_rect(liftoff_damage, flush_damage);
                }

                // Subpixel needle micro-taper
                if let Some(p_last) = session.last_emitted_sample {
                    if p_last.pressure > 0.02 {
                        let knots = &session.stabilizer.knot_history;
                        let exit_angle = if knots.len() >= 2 {
                            let k_prev = knots[knots.len() - 2];
                            (p_last.y - k_prev.y).atan2(p_last.x - k_prev.x)
                        } else {
                            0.0
                        };

                        let current_radius = session.preset.size_px * 0.5;
                        let micro_dist = (current_radius * 0.45).clamp(8.0, 45.0);
                        let num_steps = ((micro_dist / 3.0).ceil() as usize).clamp(6, 16);
                        let micro_step_px = micro_dist / (num_steps as f64);
                        let mut cur_x = p_last.x;
                        let mut cur_y = p_last.y;
                        let start_p = p_last.pressure;
                        let mut micro_damage: Option<Rect> = None;

                        for i in 1..=num_steps {
                            let t = (i as f64) / (num_steps as f64);
                            cur_x += micro_step_px * exit_angle.cos();
                            cur_y += micro_step_px * exit_angle.sin();
                            session.stroke_distance_px += micro_step_px;
                            let decay = (1.0 - t).powi(2);
                            let dec_p = (start_p * decay).max(0.005);

                            let micro_sample = PointerSample {
                                x: cur_x,
                                y: cur_y,
                                pressure: dec_p,
                                tilt_x: p_last.tilt_x,
                                tilt_y: p_last.tilt_y,
                                timestamp_ms: p_last.timestamp_ms + (i as f64) * 2.0,
                            };

                            let dabs = BrushEngine::build_dabs_for_sample(
                                &micro_sample,
                                exit_angle,
                                &session.preset,
                                session.color,
                                canvas_w,
                                canvas_h,
                                symmetry,
                                session.last_velocity_px_ms,
                            );

                            let mut tapered_dabs = dabs;
                            for dab in &mut tapered_dabs {
                                dab.radius = (dab.radius * decay).max(0.25);
                                dab.opacity *= 1.0 - t;
                            }
                            let taper_distance = session.stroke_distance_px;
                            let taper_damage = rasterize_active_stroke_dabs(
                                &mut session,
                                &tapered_dabs,
                                taper_distance,
                                canvas_w,
                                canvas_h,
                                alpha_lock,
                                sel,
                                effective_paper_color,
                            );
                            micro_damage = union_rect(micro_damage, taper_damage);
                        }
                        session.accumulated_damage =
                            union_rect(session.accumulated_damage, micro_damage);
                        liftoff_damage = union_rect(liftoff_damage, micro_damage);
                    }
                }

                let swept_finish_damage = finish_active_swept_oil_stroke(
                    &mut session,
                    canvas_w,
                    canvas_h,
                    alpha_lock,
                    sel,
                    effective_paper_color,
                );
                liftoff_damage = union_rect(liftoff_damage, swept_finish_damage);
                session.accumulated_damage =
                    union_rect(session.accumulated_damage, swept_finish_damage);
                finish_active_material_strokes(
                    &mut session,
                    canvas_w,
                    canvas_h,
                    alpha_lock,
                    sel,
                    effective_paper_color,
                );

                // Push snapshot to HistoryEngine
                self.ctx.history.push_snapshot(
                    format!("Stroke ({})", session.preset.default_name),
                    session.pre_stroke_snapshot,
                );

                session.ledger.clear();

                let use_direct_clone =
                    is_direct_clone_scratch_session(&session.preset, layer.alpha_lock);
                if use_direct_clone {
                    session.scratch_grid.prune_empty_tiles();
                    layer.grid = session.scratch_grid;
                } else {
                    for (_key, s_tile) in session.scratch_grid.entries() {
                        let existing = layer.grid.get_tile(s_tile.tx(), s_tile.ty());
                        if existing.is_none() {
                            layer
                                .grid
                                .set_tile_direct(s_tile.tx(), s_tile.ty(), s_tile.view());
                            continue;
                        }
                        let d_tile_bytes = layer
                            .grid
                            .get_or_create_mutable_tile(s_tile.tx(), s_tile.ty());
                        let s_bytes = s_tile.view();
                        for i in (0..s_bytes.len()).step_by(4) {
                            let s_a = s_bytes[i + 3];
                            if s_a == 0 {
                                continue;
                            }
                            if s_a == 255 {
                                d_tile_bytes[i] = s_bytes[i];
                                d_tile_bytes[i + 1] = s_bytes[i + 1];
                                d_tile_bytes[i + 2] = s_bytes[i + 2];
                                d_tile_bytes[i + 3] = 255;
                                continue;
                            }
                            let s_af = (s_a as f32) / 255.0;
                            let d_af = (d_tile_bytes[i + 3] as f32) / 255.0;
                            let out_a = s_af + d_af * (1.0 - s_af);
                            if out_a > 0.0001 {
                                let inv_out_a = 1.0 / out_a;
                                d_tile_bytes[i] = (((s_bytes[i] as f32) * s_af
                                    + (d_tile_bytes[i] as f32) * d_af * (1.0 - s_af))
                                    * inv_out_a)
                                    .round()
                                    as u8;
                                d_tile_bytes[i + 1] = (((s_bytes[i + 1] as f32) * s_af
                                    + (d_tile_bytes[i + 1] as f32) * d_af * (1.0 - s_af))
                                    * inv_out_a)
                                    .round()
                                    as u8;
                                d_tile_bytes[i + 2] = (((s_bytes[i + 2] as f32) * s_af
                                    + (d_tile_bytes[i + 2] as f32) * d_af * (1.0 - s_af))
                                    * inv_out_a)
                                    .round()
                                    as u8;
                                d_tile_bytes[i + 3] = (out_a * 255.0).round() as u8;
                            }
                        }
                    }
                }
            }
        }

        self.ctx.last_damage_rect = session.accumulated_damage;
        session.accumulated_processing_ms +=
            EngineTelemetryCollector::elapsed_ms_since(processing_started_ms);
        EngineTelemetryCollector::record_stroke(
            session.dabs_count as u64,
            session.accumulated_processing_ms,
        );

        if let Some(dmg) = liftoff_damage {
            self.recomposite_region(Some(dmg), true);
        }
    }

    pub fn cancel_stroke(&mut self) {
        if let Some(mut session) = self.ctx.active_stroke.take() {
            let dmg = session.accumulated_damage;
            let alpha_lock = self
                .ctx
                .layer_stack
                .get_layer_by_uid(session.target_layer_uid)
                .map(|layer| layer.alpha_lock)
                .unwrap_or(false);
            let paper_color = if self.ctx.layer_stack.paper_visible() {
                Some(self.ctx.layer_stack.paper_color())
            } else {
                None
            };
            finish_active_material_strokes(
                &mut session,
                self.ctx.width as f64,
                self.ctx.height as f64,
                alpha_lock,
                &self.ctx.selection,
                paper_color,
            );
            self.ctx
                .layer_stack
                .restore_stack_cow(session.pre_stroke_snapshot);
            self.recomposite_region(dmg, true);
        }
    }

    pub fn execute_flood_fill(&mut self, x: i32, y: i32, tolerance: u8) {
        if !self.ctx.has_open_document {
            return;
        }
        self.ctx.history.push_snapshot(
            "Flood Fill".to_string(),
            self.ctx.layer_stack.clone_stack_cow(),
        );

        let color = self.ctx.active_color;
        let w = self.ctx.width;
        let h = self.ctx.height;
        let active_layer = self.ctx.layer_stack.get_active_layer_mut();
        if !active_layer.visible || active_layer.locked {
            return;
        }

        let dmg = BrushEngine::flood_fill(
            &mut active_layer.grid,
            x as f64,
            y as f64,
            color,
            tolerance,
            w as f64,
            h as f64,
            active_layer.alpha_lock,
            Some(&self.ctx.selection),
        );
        self.ctx.last_damage_rect = dmg;
        self.recomposite_region(dmg, true);
    }

    pub fn sample_eyedropper_color(&mut self, x: f64, y: f64) -> ColorRGBA {
        if !self.ctx.has_open_document {
            return ColorRGBA::new(255, 255, 255, 255);
        }
        let ix = (x.floor() as usize).clamp(0, self.ctx.width - 1);
        let iy = (y.floor() as usize).clamp(0, self.ctx.height - 1);
        let off = (iy * self.ctx.width + ix) * 4;
        let color = ColorRGBA::new(
            self.ctx.composited_buffer[off],
            self.ctx.composited_buffer[off + 1],
            self.ctx.composited_buffer[off + 2],
            255,
        );
        self.ctx.active_color = color;
        self.ctx.active_hsv = ColorEngine::rgb_to_hsv(color);
        color
    }

    pub fn recomposite_region(&mut self, dirty_rect: Option<Rect>, compute_hash: bool) {
        let snapped_dirty_rect = dirty_rect.map(|rect| {
            let x0 = ((rect.x / 128.0).floor() * 128.0).max(0.0);
            let y0 = ((rect.y / 128.0).floor() * 128.0).max(0.0);
            let x1 = (((rect.x + rect.width) / 128.0).ceil() * 128.0).min(self.ctx.width as f64);
            let y1 = (((rect.y + rect.height) / 128.0).ceil() * 128.0).min(self.ctx.height as f64);
            Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
        });

        self.ctx.last_damage_rect = snapped_dirty_rect;
        self.ctx.pending_blit_rect = union_rect(
            self.ctx.pending_blit_rect,
            snapped_dirty_rect.or_else(|| {
                Some(Rect::new(
                    0.0,
                    0.0,
                    self.ctx.width as f64,
                    self.ctx.height as f64,
                ))
            }),
        );

        let session = self.ctx.active_stroke.as_ref();
        let target_layer =
            session.and_then(|s| self.ctx.layer_stack.get_layer_by_uid(s.target_layer_uid));
        let use_direct_clone = session
            .map(|s| {
                is_direct_clone_scratch_session(
                    &s.preset,
                    target_layer.map(|l| l.alpha_lock).unwrap_or(false),
                )
            })
            .unwrap_or(false);

        let layers_storage: Vec<RasterLayerNode>;
        let layers_slice: &[RasterLayerNode] = if let Some(s) = session {
            if use_direct_clone {
                layers_storage = self
                    .ctx
                    .layer_stack
                    .layers()
                    .iter()
                    .map(|l| {
                        if l.uid == s.target_layer_uid {
                            let mut proxy = RasterLayerNode::new(
                                l.uid,
                                l.name.clone(),
                                l.grid.format(),
                                Some(s.scratch_grid.clone_cow()),
                            );
                            proxy.visible = l.visible;
                            proxy.locked = l.locked;
                            proxy.alpha_lock = l.alpha_lock;
                            proxy.clipping_mask = l.clipping_mask;
                            proxy.opacity = l.opacity;
                            proxy.blend_mode = l.blend_mode;
                            proxy
                        } else {
                            l.clone_cow()
                        }
                    })
                    .collect();
                &layers_storage
            } else {
                self.ctx.layer_stack.layers()
            }
        } else {
            self.ctx.layer_stack.layers()
        };

        let compositing_started_ms = EngineTelemetryCollector::now_ms();
        LayerStackEngine::composite_layers_to_buffer(
            layers_slice,
            session.and_then(|s| {
                if !use_direct_clone {
                    Some(&s.scratch_grid)
                } else {
                    None
                }
            }),
            session.map(|s| s.target_layer_uid).unwrap_or(0),
            self.ctx.layer_stack.paper_color(),
            self.ctx.layer_stack.paper_visible(),
            self.ctx.width,
            self.ctx.height,
            self.ctx.color_space,
            &mut self.ctx.composited_buffer,
            snapped_dirty_rect,
            self.ctx.layer_stack.paper_texture_id(),
            self.ctx.layer_stack.paper_texture_strength(),
        );
        let compositing_duration_ms =
            EngineTelemetryCollector::elapsed_ms_since(compositing_started_ms);

        let mut total_tiles = 0;
        let mut total_bytes = 0;
        for l in self.ctx.layer_stack.layers() {
            total_tiles += l.grid.active_tile_count();
            total_bytes += l.grid.allocated_bytes();
        }
        EngineTelemetryCollector::update_tile_memory(total_tiles, total_bytes);

        if compute_hash {
            EngineTelemetryCollector::record_compositing(compositing_duration_ms);
        }
    }

    pub fn recomposite_full_document(&mut self) {
        if !self.ctx.has_open_document {
            return;
        }
        self.recomposite_region(None, true);
    }

    pub fn set_paper_texture(&mut self, texture_id: String, strength: f64) {
        self.ctx.layer_stack.set_paper_texture_id(texture_id);
        self.ctx.layer_stack.set_paper_texture_strength(strength);
        self.recomposite_full_document();
    }

    pub fn undo(&mut self) -> bool {
        if !self.ctx.has_open_document {
            return false;
        }
        let entry = self
            .ctx
            .history
            .undo(self.ctx.layer_stack.clone_stack_cow());
        if let Some(e) = entry {
            self.ctx.layer_stack.restore_stack_cow(e.snapshot);
            self.recomposite_full_document();
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if !self.ctx.has_open_document {
            return false;
        }
        let entry = self
            .ctx
            .history
            .redo(self.ctx.layer_stack.clone_stack_cow());
        if let Some(e) = entry {
            self.ctx.layer_stack.restore_stack_cow(e.snapshot);
            self.recomposite_full_document();
            true
        } else {
            false
        }
    }

    pub fn clear_active_layer(&mut self) {
        if !self.ctx.has_open_document {
            return;
        }
        self.ctx.history.push_snapshot(
            "Clear Layer".to_string(),
            self.ctx.layer_stack.clone_stack_cow(),
        );
        let active = self.ctx.layer_stack.get_active_layer_mut();
        if !active.visible || active.locked {
            return;
        }
        if !self.ctx.selection.has_selection() {
            active.grid.clear();
            self.recomposite_full_document();
        } else {
            let tile_coords: Vec<(i32, i32)> =
                active.grid.entries().map(|(_, t)| (t.tx, t.ty)).collect();
            for (tx, ty) in tile_coords {
                let origin_x = tx * TILE_SIZE as i32;
                let origin_y = ty * TILE_SIZE as i32;
                let bytes = active.grid.get_or_create_mutable_tile(tx, ty);
                for ly in 0..TILE_SIZE {
                    let py = origin_y + ly as i32;
                    for lx in 0..TILE_SIZE {
                        let px = origin_x + lx as i32;
                        if self.ctx.selection.is_selected(px as f64, py as f64) {
                            let off = (ly * TILE_SIZE + lx) * 4;
                            bytes[off] = 0;
                            bytes[off + 1] = 0;
                            bytes[off + 2] = 0;
                            bytes[off + 3] = 0;
                        }
                    }
                }
            }
            active.grid.prune_empty_tiles();
            self.recomposite_full_document();
        }
    }

    pub fn fill_active_layer_or_selection(&mut self) {
        if !self.ctx.has_open_document {
            return;
        }
        self.ctx.history.push_snapshot(
            "Fill Layer".to_string(),
            self.ctx.layer_stack.clone_stack_cow(),
        );
        let c = self.ctx.active_color;
        let sel = &self.ctx.selection;

        let r = sel
            .active_rect()
            .filter(|_| !sel.is_inverted())
            .unwrap_or(Rect::new(
                0.0,
                0.0,
                self.ctx.width as f64,
                self.ctx.height as f64,
            ));

        let x0 = (r.x.floor() as i32).max(0);
        let y0 = (r.y.floor() as i32).max(0);
        let x1 = ((r.x + r.width - 1.0).ceil() as i32).min(self.ctx.width as i32 - 1);
        let y1 = ((r.y + r.height - 1.0).ceil() as i32).min(self.ctx.height as i32 - 1);

        let active = self.ctx.layer_stack.get_active_layer_mut();
        if !active.visible || active.locked {
            return;
        }

        for py in y0..=y1 {
            for px in x0..=x1 {
                if !sel.is_selected(px as f64, py as f64) {
                    continue;
                }
                if active.alpha_lock {
                    let existing = active.grid.read_pixel(px as f64, py as f64);
                    if existing.a == 0 {
                        continue;
                    }
                    active.grid.write_pixel(
                        px as f64,
                        py as f64,
                        ColorRGBA::new(c.r, c.g, c.b, existing.a),
                    );
                } else {
                    active.grid.write_pixel(px as f64, py as f64, c);
                }
            }
        }
        self.recomposite_region(
            Some(Rect::new(
                x0 as f64,
                y0 as f64,
                (x1 - x0 + 1) as f64,
                (y1 - y0 + 1) as f64,
            )),
            true,
        );
    }

    pub fn invert_active_layer_colors(&mut self) {
        if !self.ctx.has_open_document {
            return;
        }
        self.ctx.history.push_snapshot(
            "Invert Colors".to_string(),
            self.ctx.layer_stack.clone_stack_cow(),
        );
        let sel = &self.ctx.selection;
        let active = self.ctx.layer_stack.get_active_layer_mut();
        if !active.visible || active.locked {
            return;
        }

        let tile_coords: Vec<(i32, i32)> =
            active.grid.entries().map(|(_, t)| (t.tx, t.ty)).collect();
        for (tx, ty) in tile_coords {
            let origin_x = tx * TILE_SIZE as i32;
            let origin_y = ty * TILE_SIZE as i32;
            let bytes = active.grid.get_or_create_mutable_tile(tx, ty);
            for ly in 0..TILE_SIZE {
                let py = origin_y + ly as i32;
                for lx in 0..TILE_SIZE {
                    let px = origin_x + lx as i32;
                    if !sel.is_selected(px as f64, py as f64) {
                        continue;
                    }
                    let off = (ly * TILE_SIZE + lx) * 4;
                    if bytes[off + 3] > 0 {
                        bytes[off] = 255 - bytes[off];
                        bytes[off + 1] = 255 - bytes[off + 1];
                        bytes[off + 2] = 255 - bytes[off + 2];
                    }
                }
            }
        }
        self.recomposite_full_document();
    }

    pub fn flip_document_pixels(&mut self, horizontal: bool) {
        if !self.ctx.has_open_document {
            return;
        }
        self.ctx.history.push_snapshot(
            if horizontal {
                "Flip Canvas Horizontal".to_string()
            } else {
                "Flip Canvas Vertical".to_string()
            },
            self.ctx.layer_stack.clone_stack_cow(),
        );
        let w = self.ctx.width;
        let h = self.ctx.height;

        for layer in self.ctx.layer_stack.layers_mut() {
            if layer.grid.active_tile_count() == 0 {
                continue;
            }
            let mut next_grid = SparseTileGrid::new(layer.grid.format());
            for (_key, tile) in layer.grid.entries() {
                let origin_x = tile.tx * TILE_SIZE as i32;
                let origin_y = tile.ty * TILE_SIZE as i32;
                let bytes = tile.view();
                for ly in 0..TILE_SIZE {
                    let py = origin_y + ly as i32;
                    if py >= h as i32 {
                        continue;
                    }
                    for lx in 0..TILE_SIZE {
                        let px = origin_x + lx as i32;
                        if px >= w as i32 {
                            continue;
                        }
                        let off = (ly * TILE_SIZE + lx) * 4;
                        let a = bytes[off + 3];
                        if a == 0 {
                            continue;
                        }
                        let tx = if horizontal { w as i32 - 1 - px } else { px };
                        let ty = if !horizontal { h as i32 - 1 - py } else { py };
                        next_grid.write_pixel(
                            tx as f64,
                            ty as f64,
                            ColorRGBA::new(bytes[off], bytes[off + 1], bytes[off + 2], a),
                        );
                    }
                }
            }
            layer.grid = next_grid;
        }
        self.recomposite_full_document();
    }

    pub fn rotate_document_180(&mut self) {
        if !self.ctx.has_open_document {
            return;
        }
        self.ctx.history.push_snapshot(
            "Rotate Canvas 180°".to_string(),
            self.ctx.layer_stack.clone_stack_cow(),
        );
        let w = self.ctx.width;
        let h = self.ctx.height;

        for layer in self.ctx.layer_stack.layers_mut() {
            if layer.grid.active_tile_count() == 0 {
                continue;
            }
            let mut next_grid = SparseTileGrid::new(layer.grid.format());
            for (_key, tile) in layer.grid.entries() {
                let origin_x = tile.tx * TILE_SIZE as i32;
                let origin_y = tile.ty * TILE_SIZE as i32;
                let bytes = tile.view();
                for ly in 0..TILE_SIZE {
                    let py = origin_y + ly as i32;
                    if py >= h as i32 {
                        continue;
                    }
                    for lx in 0..TILE_SIZE {
                        let px = origin_x + lx as i32;
                        if px >= w as i32 {
                            continue;
                        }
                        let off = (ly * TILE_SIZE + lx) * 4;
                        let a = bytes[off + 3];
                        if a == 0 {
                            continue;
                        }
                        next_grid.write_pixel(
                            (w as i32 - 1 - px) as f64,
                            (h as i32 - 1 - py) as f64,
                            ColorRGBA::new(bytes[off], bytes[off + 1], bytes[off + 2], a),
                        );
                    }
                }
            }
            layer.grid = next_grid;
        }
        self.recomposite_full_document();
    }

    pub fn resize_canvas_dimensions(&mut self, new_width: usize, new_height: usize) {
        if !self.ctx.has_open_document {
            return;
        }
        let w = new_width.clamp(128, 4096);
        let h = new_height.clamp(128, 4096);
        if w == self.ctx.width && h == self.ctx.height {
            return;
        }

        self.ctx.width = w;
        self.ctx.height = h;
        self.ctx.composited_buffer = vec![0u8; w * h * 4];
        self.ctx.selection.clear();

        for layer in self.ctx.layer_stack.layers_mut() {
            let tile_coords: Vec<(i32, i32)> =
                layer.grid.entries().map(|(_, t)| (t.tx, t.ty)).collect();
            for (tx, ty) in tile_coords {
                let origin_x = tx * TILE_SIZE as i32;
                let origin_y = ty * TILE_SIZE as i32;
                if origin_x >= w as i32 || origin_y >= h as i32 {
                    let bytes = layer.grid.get_or_create_mutable_tile(tx, ty);
                    bytes.fill(0);
                    continue;
                }
                if origin_x + TILE_SIZE as i32 > w as i32 || origin_y + TILE_SIZE as i32 > h as i32
                {
                    let bytes = layer.grid.get_or_create_mutable_tile(tx, ty);
                    for ly in 0..TILE_SIZE {
                        for lx in 0..TILE_SIZE {
                            if origin_x + lx as i32 >= w as i32 || origin_y + ly as i32 >= h as i32
                            {
                                let off = (ly * TILE_SIZE + lx) * 4;
                                bytes[off] = 0;
                                bytes[off + 1] = 0;
                                bytes[off + 2] = 0;
                                bytes[off + 3] = 0;
                            }
                        }
                    }
                }
            }
            layer.grid.prune_empty_tiles();
        }
        self.ctx.history.clear();
        self.recomposite_full_document();
    }

    pub fn flatten_visible_layers(&mut self) {
        if !self.ctx.has_open_document || self.ctx.layer_stack.layers().len() <= 1 {
            return;
        }
        self.ctx.history.push_snapshot(
            "Flatten Image".to_string(),
            self.ctx.layer_stack.clone_stack_cow(),
        );

        let w = self.ctx.width;
        let h = self.ctx.height;
        let mut flat_buf = vec![0u8; w * h * 4];

        LayerStackEngine::composite_layers_to_buffer(
            self.ctx.layer_stack.layers(),
            None,
            0,
            self.ctx.layer_stack.paper_color(),
            false,
            w,
            h,
            self.ctx.color_space,
            &mut flat_buf,
            None,
            self.ctx.layer_stack.paper_texture_id(),
            self.ctx.layer_stack.paper_texture_strength(),
        );

        let mut flat_layer = RasterLayerNode::new(
            1,
            "Flattened Illustration".to_string(),
            self.ctx.pixel_format,
            None,
        );
        for py in 0..h {
            for px in 0..w {
                let off = (py * w + px) * 4;
                let a = flat_buf[off + 3];
                if a > 0 {
                    flat_layer.grid.write_pixel(
                        px as f64,
                        py as f64,
                        ColorRGBA::new(flat_buf[off], flat_buf[off + 1], flat_buf[off + 2], a),
                    );
                }
            }
        }

        self.ctx.layer_stack.restore_stack_cow(LayerStackSnapshot {
            layers: vec![flat_layer],
            active_uid: 1,
            paper_color: self.ctx.layer_stack.paper_color(),
            paper_texture_id: self.ctx.layer_stack.paper_texture_id().to_string(),
            paper_texture_strength: self.ctx.layer_stack.paper_texture_strength(),
        });
        self.recomposite_full_document();
    }

    pub fn get_layers_metadata(&self) -> Vec<LayerMetadata> {
        if !self.ctx.has_open_document {
            return Vec::new();
        }
        self.ctx
            .layer_stack
            .layers()
            .iter()
            .map(|l| l.to_metadata())
            .collect()
    }

    pub fn get_all_active_tiles(&self) -> Vec<TileCoord> {
        if !self.ctx.has_open_document {
            return Vec::new();
        }
        let mut result = Vec::new();
        for l in self.ctx.layer_stack.layers() {
            if !l.visible {
                continue;
            }
            result.extend(l.grid.list_tile_coords());
        }
        result
    }

    pub fn get_last_damage_rect(&self) -> Option<Rect> {
        self.ctx.last_damage_rect
    }

    pub fn consume_pending_damage_rect(&mut self) -> Option<Rect> {
        self.ctx.pending_blit_rect.take()
    }

    /// Copies a tightly packed RGBA8 rectangle from the current composited document.
    ///
    /// Coordinates use the same floor/ceil clipping rules as the viewport dirty uploader.
    /// The returned rectangle is integer-aligned and exactly describes the returned bytes.
    pub fn copy_composited_region(&self, rect: Rect) -> Option<(Rect, Vec<u8>)> {
        if !rect.x.is_finite()
            || !rect.y.is_finite()
            || !rect.width.is_finite()
            || !rect.height.is_finite()
            || rect.width <= 0.0
            || rect.height <= 0.0
        {
            return None;
        }

        let canvas_width = self.ctx.width as i64;
        let canvas_height = self.ctx.height as i64;
        let x0 = (rect.x.floor() as i64).clamp(0, canvas_width) as usize;
        let y0 = (rect.y.floor() as i64).clamp(0, canvas_height) as usize;
        let x1 = ((rect.x + rect.width).ceil() as i64).clamp(0, canvas_width) as usize;
        let y1 = ((rect.y + rect.height).ceil() as i64).clamp(0, canvas_height) as usize;

        if x1 <= x0 || y1 <= y0 {
            return None;
        }

        let row_bytes = (x1 - x0) * 4;
        let mut pixels = Vec::with_capacity(row_bytes * (y1 - y0));
        for y in y0..y1 {
            let start = (y * self.ctx.width + x0) * 4;
            let end = start + row_bytes;
            pixels.extend_from_slice(&self.ctx.composited_buffer[start..end]);
        }

        Some((
            Rect::new(x0 as f64, y0 as f64, (x1 - x0) as f64, (y1 - y0) as f64),
            pixels,
        ))
    }

    /// Copies the complete composited RGBA8 buffer for bootstrap or explicit resynchronization.
    pub fn copy_composited_buffer(&self) -> Vec<u8> {
        self.ctx.composited_buffer.clone()
    }

    pub fn get_telemetry_snapshot(&self) -> EngineTelemetrySnapshot {
        let hash = fnv1a_hash_bytes(&self.ctx.composited_buffer);
        EngineTelemetryCollector::snapshot(&hash)
    }

    pub fn export_lumen_package(&self) -> Result<String, String> {
        IoEngine::serialize_document(
            Some(self.ctx.document_name.clone()),
            Some(self.ctx.dpi),
            self.ctx.width,
            self.ctx.height,
            self.ctx.pixel_format,
            self.ctx.color_space,
            self.ctx.icc_profile,
            self.ctx.layer_stack.paper_color(),
            self.ctx.layer_stack.paper_visible(),
            Some(self.ctx.layer_stack.paper_texture_id().to_string()),
            Some(self.ctx.layer_stack.paper_texture_strength()),
            self.ctx.layer_stack.active_layer_uid(),
            self.ctx.layer_stack.layers(),
        )
    }

    pub fn import_lumen_package(&mut self, json_string: &str) -> Result<(), String> {
        let loaded = IoEngine::deserialize_document(json_string)?;
        self.ctx.has_open_document = true;
        self.ctx.document_name = loaded.document_name;
        self.ctx.dpi = loaded.dpi;
        self.ctx.width = loaded.width;
        self.ctx.height = loaded.height;
        self.ctx.color_space = loaded.color_space;
        self.ctx.icc_profile = loaded.icc_profile;
        self.ctx.composited_buffer = vec![0u8; loaded.width * loaded.height * 4];

        self.ctx.layer_stack.restore_stack_cow(LayerStackSnapshot {
            layers: loaded.layers,
            active_uid: loaded.active_layer_uid,
            paper_color: loaded.paper_color,
            paper_texture_id: loaded.paper_texture_id,
            paper_texture_strength: loaded.paper_texture_strength,
        });
        self.ctx.layer_stack.set_paper_visible(loaded.paper_visible);
        self.ctx.selection.clear();
        self.ctx.history.clear();
        self.recomposite_full_document();
        Ok(())
    }

    pub fn import_raster_image_rgba(
        &mut self,
        width: usize,
        height: usize,
        rgba_bytes: &[u8],
        document_name: Option<String>,
    ) {
        let w = width.clamp(16, 4096);
        let h = height.clamp(16, 4096);
        self.ctx = EngineDocumentContext::new(w, h);
        self.ctx.pressure_calibration = self.global_pressure_calibration;
        self.ctx.has_open_document = true;
        self.ctx.document_name = document_name.unwrap_or_else(|| "Imagem Importada".to_string());
        self.ctx.dpi = 300.0;

        let base_layer = &mut self.ctx.layer_stack.layers_mut()[0];
        base_layer.name = "Imagem Importada".to_string();

        let max_px = (w * h).min(rgba_bytes.len() / 4);
        for i in 0..max_px {
            let off = i * 4;
            let a = rgba_bytes[off + 3];
            if a == 0 {
                continue;
            }
            let px = i % w;
            let py = i / w;
            base_layer.grid.write_pixel(
                px as f64,
                py as f64,
                ColorRGBA::new(rgba_bytes[off], rgba_bytes[off + 1], rgba_bytes[off + 2], a),
            );
        }

        self.ctx.history.clear();
        self.recomposite_full_document();
    }

    pub fn render_export_buffer(
        &self,
        options: Option<ExportRenderOptions>,
    ) -> (usize, usize, Vec<u8>) {
        let include_paper = options
            .as_ref()
            .and_then(|o| o.include_paper)
            .unwrap_or_else(|| self.ctx.layer_stack.paper_visible());
        let only_active = options
            .as_ref()
            .and_then(|o| o.only_active_layer)
            .unwrap_or(false);
        let scale = options
            .as_ref()
            .and_then(|o| o.scale)
            .unwrap_or(1.0)
            .clamp(0.25, 4.0);

        let src_w = self.ctx.width;
        let src_h = self.ctx.height;
        let mut raw_buf = vec![0u8; src_w * src_h * 4];

        let active_slice: [RasterLayerNode; 1];
        let layers_to_render: &[RasterLayerNode] = if only_active {
            active_slice = [self.ctx.layer_stack.get_active_layer().clone_cow()];
            &active_slice
        } else {
            self.ctx.layer_stack.layers()
        };

        LayerStackEngine::composite_layers_to_buffer(
            layers_to_render,
            None,
            0,
            self.ctx.layer_stack.paper_color(),
            include_paper,
            src_w,
            src_h,
            self.ctx.color_space,
            &mut raw_buf,
            None,
            self.ctx.layer_stack.paper_texture_id(),
            self.ctx.layer_stack.paper_texture_strength(),
        );

        if (scale - 1.0).abs() < 0.001 {
            return (src_w, src_h, raw_buf);
        }

        let dst_w = ((src_w as f64 * scale).round() as usize).max(1);
        let dst_h = ((src_h as f64 * scale).round() as usize).max(1);
        let mut scaled_buf = vec![0u8; dst_w * dst_h * 4];

        for dy in 0..dst_h {
            let sy = (((dy as f64) / scale).floor() as usize).min(src_h - 1);
            for dx in 0..dst_w {
                let sx = (((dx as f64) / scale).floor() as usize).min(src_w - 1);
                let s_off = (sy * src_w + sx) * 4;
                let d_off = (dy * dst_w + dx) * 4;
                scaled_buf[d_off] = raw_buf[s_off];
                scaled_buf[d_off + 1] = raw_buf[s_off + 1];
                scaled_buf[d_off + 2] = raw_buf[s_off + 2];
                scaled_buf[d_off + 3] = raw_buf[s_off + 3];
            }
        }

        (dst_w, dst_h, scaled_buf)
    }

    pub fn get_pressure_calibration(&self) -> PressureCalibrationSpec {
        self.global_pressure_calibration.to_spec()
    }

    pub fn set_pressure_calibration(&mut self, floor: f64, ceiling: f64, gamma: f64) {
        self.global_pressure_calibration = PressureCalibration::new(floor, ceiling, gamma);
        self.ctx.pressure_calibration = self.global_pressure_calibration;
    }

    #[inline(always)]
    pub fn composited_buffer_ptr(&self) -> *const u8 {
        self.ctx.composited_buffer.as_ptr()
    }

    #[inline(always)]
    pub fn composited_buffer_len(&self) -> usize {
        self.ctx.composited_buffer.len()
    }

    pub fn get_builtin_textures() -> Vec<TextureDescriptor> {
        get_builtin_textures()
    }
}

#[cfg(test)]
mod composited_region_tests {
    use super::*;

    fn engine_with_sequential_pixels() -> AladynPaintingEngineFacade {
        let mut engine = AladynPaintingEngineFacade::new(4, 3, false, true);
        engine.context_mut().composited_buffer = (0u8..48u8).collect();
        engine
    }

    #[test]
    fn copy_composited_region_returns_tightly_packed_rows_and_integer_bounds() {
        let engine = engine_with_sequential_pixels();
        let (rect, pixels) = engine
            .copy_composited_region(Rect::new(1.2, 1.2, 1.2, 1.2))
            .expect("intersecting rectangle must produce a pixel payload");

        assert_eq!(rect, Rect::new(1.0, 1.0, 2.0, 2.0));
        assert_eq!(pixels.len(), 16);
        assert_eq!(
            pixels,
            vec![20, 21, 22, 23, 24, 25, 26, 27, 36, 37, 38, 39, 40, 41, 42, 43,],
        );
    }

    #[test]
    fn copy_composited_region_clips_to_document_edges() {
        let engine = engine_with_sequential_pixels();
        let (rect, pixels) = engine
            .copy_composited_region(Rect::new(-1.0, -1.0, 2.0, 2.0))
            .expect("partially intersecting rectangle must be clipped");

        assert_eq!(rect, Rect::new(0.0, 0.0, 1.0, 1.0));
        assert_eq!(pixels, vec![0, 1, 2, 3]);
    }

    #[test]
    fn copy_composited_region_rejects_nonfinite_empty_and_outside_rectangles() {
        let engine = engine_with_sequential_pixels();

        assert!(engine
            .copy_composited_region(Rect::new(f64::NAN, 0.0, 1.0, 1.0))
            .is_none());
        assert!(engine
            .copy_composited_region(Rect::new(0.0, 0.0, 0.0, 1.0))
            .is_none());
        assert!(engine
            .copy_composited_region(Rect::new(8.0, 8.0, 1.0, 1.0))
            .is_none());
    }

    #[test]
    fn copy_composited_buffer_returns_an_owned_full_snapshot() {
        let engine = engine_with_sequential_pixels();
        let pixels = engine.copy_composited_buffer();

        assert_eq!(pixels.len(), 4 * 3 * 4);
        assert_eq!(pixels, (0u8..48u8).collect::<Vec<_>>());
    }
}

#[cfg(test)]
mod canonical_ui_facade_tests {
    use super::*;

    #[test]
    fn canonical_layer_operations_match_current_wasm_no_synthetic_undo_semantics() {
        let mut engine = AladynPaintingEngineFacade::new(256, 256, false, true);
        let initial_hash = engine.get_telemetry_snapshot().canvas_pixel_hash;
        let group_uid = engine.add_group(Some("Group".to_string()), None);
        let layer_uid = engine.add_layer(Some("Layer".to_string()), Some(group_uid));

        assert!(engine.is_group(group_uid));
        assert!(engine.set_layer_parent(layer_uid, Some(group_uid)));
        assert!(engine.set_layer_collapsed(group_uid, true));
        assert!(engine.set_group_pass_through(group_uid, false));
        assert!(engine.duplicate_layer(group_uid).is_some());
        assert!(engine.delete_layer(layer_uid));
        assert_eq!(engine.context().history.undo_count(), 0);
        assert_eq!(engine.context().history.redo_count(), 0);
        assert!(engine.get_telemetry_snapshot().canvas_pixel_hash.len() == 8);
        assert_ne!(engine.context().layer_stack.layers().len(), 1);
        assert_ne!(engine.get_telemetry_snapshot().canvas_pixel_hash.len(), 0);
        assert!(!initial_hash.is_empty());
    }

    #[test]
    fn canonical_preset_patch_uses_the_same_shallow_merge_as_wasm() {
        let mut engine = AladynPaintingEngineFacade::new(128, 128, false, true);
        engine.set_active_preset_id("g-pen-ink".to_string());
        let before = engine.context().preset_engine.get_preset("g-pen-ink");
        let updated = engine.update_active_preset_json(r#"{"sizePx":17.5,"spacingRatio":0.08}"#);
        assert!(updated);

        let after = engine.context().preset_engine.get_preset("g-pen-ink");
        assert_eq!(after.size_px, 17.5);
        assert_eq!(after.spacing_ratio, 0.08);
        assert_eq!(after.engine_type, before.engine_type);
        assert!(!engine.update_active_preset_json(r#"{"sizePx":"not-a-number"}"#));
        assert!(engine.update_active_preset_json(
            r#"{"minVelocitySizeRatio":0.35}"#,
        ));
        assert_eq!(
            engine.context().preset_engine.get_preset("g-pen-ink").min_velocity_size_ratio,
            0.35,
        );
        assert!(!engine.update_active_preset_json(
            r#"{"minVelocitySizeRatio":1.01}"#,
        ));
        assert!(!engine.update_active_preset_json(
            r#"{"minVelocitySizeRatio":-0.01}"#,
        ));
        assert!(!engine.update_active_preset_json(
            r#"{"minVelocitySizeRatio":"fast"}"#,
        ));
    }

    #[test]
    fn canonical_layer_patch_recomposites_visual_fields_and_preserves_optional_fields() {
        let mut engine = AladynPaintingEngineFacade::new(128, 128, false, true);
        let uid = engine.add_layer(Some("Editable".to_string()), None);
        let before = engine
            .context()
            .layer_stack
            .get_layer_by_uid(uid)
            .unwrap()
            .to_metadata();
        engine.update_layer_properties_json(uid, r#"{"opacity":0.5,"visible":false,"locked":true,"alphaLock":true,"clippingMask":true,"collapsed":true,"blendMode":"MULTIPLY","name":"Renamed"}"#)
            .expect("valid layer patch must apply");
        let after = engine
            .context()
            .layer_stack
            .get_layer_by_uid(uid)
            .unwrap()
            .to_metadata();

        assert_eq!(after.name, "Renamed");
        assert_eq!(after.opacity, 0.5);
        assert!(!after.visible);
        assert!(after.locked);
        assert!(after.alpha_lock);
        assert!(after.clipping_mask);
        assert!(after.collapsed);
        assert_eq!(after.blend_mode, crate::utils::BlendMode::Multiply);
        assert_eq!(before.uid, after.uid);
        assert_eq!(engine.context().history.undo_count(), 0);
        assert!(engine
            .update_layer_properties_json(uid, r#"{"parentUid":0}"#)
            .is_ok());
        assert_eq!(
            engine
                .context()
                .layer_stack
                .get_layer_by_uid(uid)
                .unwrap()
                .parent_uid,
            None
        );
        assert!(engine.update_layer_properties_json(uid, "[]").is_err());
    }

    #[test]
    fn canonical_selection_and_layer_thumbnail_apis_are_document_bounded() {
        let mut engine = AladynPaintingEngineFacade::new(128, 96, false, true);
        engine.set_selection_rect(Some(Rect::new(10.0, 12.0, 30.0, 20.0)));
        assert!(engine.context().selection.has_selection());
        engine.invert_selection();
        assert!(engine.context().selection.is_inverted());
        engine.expand_selection(4.0);
        let selected = engine.context().selection.active_rect().unwrap();
        assert!(selected.x <= 10.0);
        assert!(selected.y <= 12.0);
        engine.clear_selection();
        assert!(!engine.context().selection.has_selection());

        let uid = engine.context().layer_stack.active_layer_uid();
        let pixels = engine.get_layer_thumbnail_pixels(uid, 16, 12);
        assert_eq!(pixels.len(), 16 * 12 * 4);
        assert!(engine.get_layer_thumbnail_pixels(uid, 0, 12).is_empty());
    }
}

#[cfg(test)]
mod swept_oil_session_tests {
    use super::*;

    fn pointer(x: f64, y: f64, pressure: f64, timestamp_ms: f64) -> PointerSample {
        PointerSample {
            x,
            y,
            pressure,
            tilt_x: 0.0,
            tilt_y: 0.0,
            timestamp_ms,
        }
    }

    fn prepare_oil_engine() -> AladynPaintingEngineFacade {
        let mut engine = AladynPaintingEngineFacade::new(256, 160, false, true);
        engine.set_active_preset_id("flat-oil-impasto".to_string());
        assert!(
            engine.update_active_preset_json(
                r#"{"stabilizerEnabled":false,"pressureSize":false,"spacingRatio":0.08,"textureStrength":0.0,"wetMix":0.0}"#
            ),
            "oil test preset patch must apply"
        );
        engine
    }

    #[test]
    fn oil_active_stroke_uses_swept_renderer_and_commits_with_undo_redo() {
        let mut engine = prepare_oil_engine();
        let initial_hash = engine.get_telemetry_snapshot().canvas_pixel_hash;
        let initial_undo_count = engine.context().history.undo_count();

        engine.begin_stroke(pointer(24.0, 72.0, 1.0, 0.0));
        {
            let session = engine
                .context()
                .active_stroke
                .as_ref()
                .expect("pointer down creates an active stroke session");
            assert_eq!(session.preset.engine_type, EngineType::OilImpasto);
            assert!(
                !session.swept_oil_renderers.is_empty(),
                "oil pointer-down must select the native swept renderer"
            );
            assert!(
                session
                    .swept_oil_renderers
                    .iter()
                    .any(|renderer| renderer.is_active()),
                "the initial oil lane must own an active swept material session"
            );
        }

        engine.move_stroke(pointer(72.0, 74.0, 0.95, 48.0), false);
        engine.move_stroke(pointer(128.0, 82.0, 0.85, 104.0), false);
        engine.move_stroke(pointer(202.0, 78.0, 0.75, 178.0), false);
        engine.end_stroke();

        assert!(
            engine.context().active_stroke.is_none(),
            "pointer-up must release ActiveStrokeSession"
        );
        assert_eq!(
            engine.context().history.undo_count(),
            initial_undo_count + 1,
            "the whole continuous stroke must produce one atomic history entry"
        );
        let painted_hash = engine.get_telemetry_snapshot().canvas_pixel_hash;
        assert_ne!(
            painted_hash, initial_hash,
            "oil stroke must change the document"
        );
        let active_layer = engine.context().layer_stack.get_active_layer();
        assert!(
            active_layer.grid.read_pixel(100.0, 78.0).a > 0,
            "continuous oil pixels must be committed to the active Rust layer"
        );

        assert!(engine.undo(), "undo must revert the continuous oil stroke");
        assert_eq!(
            engine.get_telemetry_snapshot().canvas_pixel_hash,
            initial_hash,
            "undo must restore the pre-stroke document hash"
        );
        assert!(engine.redo(), "redo must restore the continuous oil stroke");
        assert_eq!(
            engine.get_telemetry_snapshot().canvas_pixel_hash,
            painted_hash,
            "redo must restore the committed oil result exactly"
        );
    }

    #[test]
    fn non_oil_active_stroke_keeps_the_existing_dab_renderer() {
        let mut engine = AladynPaintingEngineFacade::new(160, 120, false, true);
        engine.set_active_preset_id("g-pen-ink".to_string());
        let initial_hash = engine.get_telemetry_snapshot().canvas_pixel_hash;

        engine.begin_stroke(pointer(20.0, 56.0, 1.0, 0.0));
        {
            let session = engine.context().active_stroke.as_ref().unwrap();
            assert_eq!(session.preset.engine_type, EngineType::Inker);
            assert!(
                session.swept_oil_renderers.is_empty(),
                "non-oil material must not allocate the swept renderer"
            );
        }
        engine.move_stroke(pointer(85.0, 60.0, 1.0, 65.0), false);
        engine.end_stroke();

        assert!(
            engine.get_telemetry_snapshot().canvas_pixel_hash != initial_hash,
            "the legacy dab renderer must continue painting non-oil materials"
        );
        assert_eq!(engine.context().history.undo_count(), 1);
        assert!(engine.undo());
        assert_eq!(
            engine.get_telemetry_snapshot().canvas_pixel_hash,
            initial_hash
        );
        assert!(engine.redo());
    }
}
