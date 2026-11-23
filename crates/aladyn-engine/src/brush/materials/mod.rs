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
}

pub trait IBrushMaterialEngine {
    fn engine_type(&self) -> EngineType;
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
