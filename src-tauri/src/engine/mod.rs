//! ARCcC 5-Pillar Native Rust Desktop Painting Core
//! Complete port of the mathematical drawing, rasterization, layer, and stroke pipeline.

pub mod brush_engine;
pub mod color_engine;
pub mod document_engine;
pub mod history_engine;
pub mod layer_engine;
pub mod math_engine;
pub mod selection_engine;
pub mod sparse_grid;
pub mod stroke_engine;
pub mod tablet_win32;
pub mod texture_engine;
pub mod types;

pub use brush_engine::{BrushEngine, BrushPreset, DabInstance};
pub use color_engine::ColorEngine;
pub use document_engine::DocumentEngine;
pub use history_engine::{HistoryEngine, HistoryEntry, HistorySnapshot};
pub use layer_engine::{LayerMetadata, LayerStackEngine, RasterLayerNode};
pub use math_engine::{ViewportTransform, catmull_rom_point, document_to_screen_point, screen_to_document_point};
pub use selection_engine::SelectionMask;
pub use sparse_grid::{SparseTileGrid, TileBuffer, TILE_BYTES, TILE_SIZE};
pub use stroke_engine::{StabilizerState, StrokeEngine};
pub use tablet_win32::{NativeTabletInfo, TabletHardwareManager};
pub use texture_engine::TextureEngine;
pub use types::{
    BlendMode, ColorRGBA, ColorSpaceMode, Point2D, PointerSample, Rect, SymmetryMode,
};
