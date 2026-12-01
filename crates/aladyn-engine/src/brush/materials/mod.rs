//! ARCcC Pillar 1 - Core Level 8: Physical Material Engines

pub mod blur;
pub mod eraser;
pub mod inker;
pub mod ledger;
pub mod marker;
pub mod oil;
pub mod pencil;
pub mod smudge;
pub mod standard;
pub mod swept_oil;
pub mod watercolor;

pub use blur::*;
pub use eraser::*;
pub use inker::*;
pub use ledger::*;
pub use marker::*;
pub use oil::*;
pub use pencil::*;
pub use smudge::*;
pub use standard::*;
pub use swept_oil::*;
pub use watercolor::*;

use crate::brush::preset::{BrushPreset, EngineType};
use crate::canvas::SparseTileGrid;
use crate::selection::SelectionMask;
use crate::utils::{ColorRGBA, DabInstance, Rect};

pub struct MaterialRenderContext<'a> {
    pub grid: &'a mut SparseTileGrid,
    pub canvas_width: f64,
    pub canvas_height: f64,
    pub alpha_lock: bool,
    pub selection: Option<&'a SelectionMask>,
    pub ledger: Option<&'a mut StrokeInkLedger>,
    pub scratch_grid: Option<&'a mut SparseTileGrid>,
    pub base_grid: Option<&'a SparseTileGrid>,
    pub paper_color: Option<ColorRGBA>,
    /// Cumulative stabilized pointer travel from the beginning of the current stroke.
    pub stroke_distance_px: f64,
}

#[cfg(feature = "material-profiling")]
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct MaterialProfilingSnapshot {
    pub blur_setup_ns: u128,
    pub blur_source_snapshot_ns: u128,
    pub blur_horizontal_convolution_ns: u128,
    pub blur_vertical_convolution_ns: u128,
    pub blur_mix_write_ns: u128,

    pub blur_dab_count: usize,
    pub blur_capacity_growth_events: usize,
    pub blur_peak_scratch_bytes: usize,
    pub blur_retained_scratch_bytes: usize,
    pub blur_peak_source_pixels: usize,
    pub blur_peak_horizontal_pixels: usize,
    pub blur_peak_output_pixels: usize,
    pub blur_peak_kernel_width: usize,
}

pub trait IBrushMaterialEngine: Send {
    fn engine_type(&self) -> EngineType;
    #[cfg(feature = "material-profiling")]
    fn profiling_snapshot(&self) -> Option<MaterialProfilingSnapshot> {
        None
    }
    fn on_begin_stroke(&mut self, _preset: &BrushPreset, _ctx: &mut MaterialRenderContext) {}
    fn render_dab(
        &mut self,
        dab: &DabInstance,
        preset: &BrushPreset,
        ctx: &mut MaterialRenderContext,
    ) -> Option<Rect>;
    fn on_end_stroke(&mut self, _preset: &BrushPreset, _ctx: &mut MaterialRenderContext) {}
    fn reach_scale(&self, _preset: &BrushPreset) -> f64 {
        1.0
    }
}

/// One material instance with an explicit lifecycle, owned by a single active stroke lane.
pub struct BrushMaterialSession {
    engine: Box<dyn IBrushMaterialEngine>,
    started: bool,
}

impl BrushMaterialSession {
    pub fn new(engine_type: EngineType) -> Self {
        Self {
            engine: MaterialFactory::create(engine_type),
            started: false,
        }
    }

    pub fn render_dab(
        &mut self,
        dab: &DabInstance,
        preset: &BrushPreset,
        context: &mut MaterialRenderContext,
    ) -> Option<Rect> {
        if !self.started {
            self.engine.on_begin_stroke(preset, context);
            self.started = true;
        }
        self.engine.render_dab(dab, preset, context)
    }

    pub fn end_stroke(&mut self, preset: &BrushPreset, context: &mut MaterialRenderContext) {
        if self.started {
            self.engine.on_end_stroke(preset, context);
            self.started = false;
        }
    }

    pub fn is_started(&self) -> bool {
        self.started
    }

    pub fn engine_type(&self) -> EngineType {
        self.engine.engine_type()
    }

    #[cfg(feature = "material-profiling")]
    pub fn profiling_snapshot(&self) -> Option<MaterialProfilingSnapshot> {
        self.engine.profiling_snapshot()
    }
}

pub struct MaterialFactory;
pub type BrushMaterialFactory = MaterialFactory;

impl MaterialFactory {
    pub fn create(engine_type: EngineType) -> Box<dyn IBrushMaterialEngine> {
        match engine_type {
            EngineType::Inker => Box::new(InkerMaterial::new()),
            EngineType::Standard => Box::new(StandardMaterial::new()),
            EngineType::Pencil => Box::new(PencilMaterial::new()),
            EngineType::Marker => Box::new(MarkerMaterial::new()),
            EngineType::Watercolor => Box::new(WatercolorMaterial::new()),
            EngineType::OilImpasto => Box::new(OilImpastoMaterial::new()),
            EngineType::Smudge => Box::new(SmudgeMaterial::new()),
            EngineType::Blur => Box::new(BlurMaterial::new()),
            EngineType::Eraser => Box::new(EraserMaterial::new()),
        }
    }
}

#[cfg(test)]
mod session_tests {
    use super::BrushMaterialSession;
    use crate::brush::preset::{BrushPreset, EngineType, SmudgeParams};
    use crate::brush::BrushEngine;
    use crate::canvas::{SparseTileGrid, TILE_SIZE};
    use crate::utils::{ColorRGBA, DabInstance, PixelFormat};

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

    fn dab(x: f64) -> DabInstance {
        DabInstance {
            x,
            y: 64.0,
            radius: 18.0,
            opacity: 1.0,
            hardness: 0.7,
            angle_rad: 0.0,
            roundness: 1.0,
            color: ColorRGBA::new(0, 0, 0, 255),
            erase: false,
            texture_id: "none".to_string(),
            texture_strength: 0.0,
            wet_mix: 0.0,
            tip_shape_id: None,
        }
    }

    #[test]
    fn brush_engine_rasterizes_multiple_dabs_through_one_persistent_smudge_session() {
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        for y in 0..128 {
            for x in 0..128 {
                set_pixel(&mut grid, x, y, ColorRGBA::new(255, 255, 255, 255));
            }
        }
        for y in 48..81 {
            for x in 63..66 {
                set_pixel(&mut grid, x, y, ColorRGBA::new(0, 0, 0, 255));
            }
        }

        let mut preset = BrushPreset::default();
        preset.engine_type = EngineType::Smudge;
        preset.smudge_params = Some(SmudgeParams {
            mix_ratio: 0.9,
            color_pickup: 0.0,
            smudge_stretch: 1.0,
        });
        let mut session = BrushMaterialSession::new(EngineType::Smudge);
        assert!(!session.is_started());

        let first = dab(64.0);
        let _ = BrushEngine::rasterize_dab_with_material_session_at_stroke_distance(
            &mut grid,
            &first,
            &preset,
            128.0,
            128.0,
            false,
            None,
            None,
            None,
            None,
            None,
            0.0,
            &mut session,
        );
        assert!(session.is_started());

        let second = dab(72.0);
        let damage = BrushEngine::rasterize_dab_with_material_session_at_stroke_distance(
            &mut grid,
            &second,
            &preset,
            128.0,
            128.0,
            false,
            None,
            None,
            None,
            None,
            None,
            8.0,
            &mut session,
        );
        assert!(
            damage.is_some(),
            "the second dab must deposit carried pigment"
        );
        assert!(
            grid.read_pixel(72.0, 64.0).r < 180,
            "the first dab's pigment must travel into the second dab"
        );

        let mut context = super::MaterialRenderContext {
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
        session.end_stroke(&preset, &mut context);
        assert!(!session.is_started());
    }
}
