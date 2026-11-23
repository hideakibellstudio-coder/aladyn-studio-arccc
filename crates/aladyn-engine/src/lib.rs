//! Aladyn Digital Painting Engine - ARCcC Pillar 1 Native Core
//! Single Source of Truth (SSOT) for painting mathematics, brush simulation,
//! tile caching and layer compositing.

pub mod boundary;
pub mod brush;
pub mod canvas;
pub mod color;
pub mod history;
pub mod infra;
pub mod io;
pub mod layer;
pub mod math;
pub mod selection;
pub mod stroke;
pub mod texture;
pub mod utils;

pub use boundary::*;
pub use brush::*;
pub use canvas::*;
pub use color::*;
pub use history::*;
pub use infra::*;
pub use io::*;
pub use layer::*;
pub use math::*;
pub use selection::*;
pub use stroke::*;
pub use texture::*;
pub use utils::*;

use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn wasm_deterministic_noise_2d(ix: i32, iy: i32, seed: i32) -> f64 {
    deterministic_noise_2d(ix, iy, seed)
}

#[wasm_bindgen]
pub fn wasm_fnv1a_hash_bytes(buffer: &[u8]) -> String {
    fnv1a_hash_bytes(buffer)
}

#[wasm_bindgen]
pub fn wasm_srgb8_to_linear(byte_val: u8) -> f32 {
    ColorEngine::srgb8_to_linear(byte_val)
}

#[wasm_bindgen]
pub fn wasm_linear_to_srgb8(linear_val: f32) -> u8 {
    ColorEngine::linear_to_srgb8(linear_val)
}

#[wasm_bindgen]
pub struct WasmAladynEngineFacade {
    inner: AladynPaintingEngineFacade,
}

#[wasm_bindgen]
impl WasmAladynEngineFacade {
    #[wasm_bindgen(constructor)]
    pub fn new(
        width: usize,
        height: usize,
        seed_starter_artwork: bool,
        start_with_open_document: bool,
    ) -> WasmAladynEngineFacade {
        WasmAladynEngineFacade {
            inner: AladynPaintingEngineFacade::new(
                width,
                height,
                seed_starter_artwork,
                start_with_open_document,
            ),
        }
    }

    pub fn begin_stroke(
        &mut self,
        x: f64,
        y: f64,
        pressure: f64,
        tilt_x: f64,
        tilt_y: f64,
        timestamp_ms: f64,
    ) {
        self.inner.begin_stroke(PointerSample {
            x,
            y,
            pressure,
            tilt_x,
            tilt_y,
            timestamp_ms,
        });
    }

    pub fn move_stroke(
        &mut self,
        x: f64,
        y: f64,
        pressure: f64,
        tilt_x: f64,
        tilt_y: f64,
        timestamp_ms: f64,
        defer_recomposite: bool,
    ) {
        self.inner.move_stroke(
            PointerSample {
                x,
                y,
                pressure,
                tilt_x,
                tilt_y,
                timestamp_ms,
            },
            defer_recomposite,
        );
    }

    pub fn flush_pending_recomposite(&mut self) {
        self.inner.flush_pending_recomposite();
    }

    pub fn tick_stroke_catchup(&mut self, current_time_ms: f64) -> bool {
        self.inner.tick_stroke_catchup(current_time_ms)
    }

    pub fn get_active_stroke_tip_pos(&self) -> Option<Vec<f64>> {
        self.inner
            .get_active_stroke_tip_pos()
            .map(|p| vec![p.x, p.y])
    }

    pub fn end_stroke(&mut self) {
        self.inner.end_stroke();
    }

    pub fn cancel_stroke(&mut self) {
        self.inner.cancel_stroke();
    }

    pub fn execute_flood_fill(&mut self, x: i32, y: i32, tolerance: u8) {
        self.inner.execute_flood_fill(x, y, tolerance);
    }

    pub fn sample_eyedropper_color(&mut self, x: f64, y: f64) -> Vec<u8> {
        let c = self.inner.sample_eyedropper_color(x, y);
        vec![c.r, c.g, c.b, c.a]
    }

    pub fn recomposite_full_document(&mut self) {
        self.inner.recomposite_full_document();
    }

    pub fn recomposite_region(
        &mut self,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        compute_hash: bool,
    ) {
        self.inner
            .recomposite_region(Some(Rect::new(x, y, width, height)), compute_hash);
    }

    pub fn set_paper_texture(&mut self, texture_id: String, strength: f64) {
        self.inner.set_paper_texture(texture_id, strength);
    }

    pub fn undo(&mut self) -> bool {
        self.inner.undo()
    }

    pub fn redo(&mut self) -> bool {
        self.inner.redo()
    }

    pub fn clear_active_layer(&mut self) {
        self.inner.clear_active_layer();
    }

    pub fn fill_active_layer_or_selection(&mut self) {
        self.inner.fill_active_layer_or_selection();
    }

    pub fn invert_active_layer_colors(&mut self) {
        self.inner.invert_active_layer_colors();
    }

    pub fn flip_document_pixels(&mut self, horizontal: bool) {
        self.inner.flip_document_pixels(horizontal);
    }

    pub fn rotate_document_180(&mut self) {
        self.inner.rotate_document_180();
    }

    pub fn resize_canvas_dimensions(&mut self, new_width: usize, new_height: usize) {
        self.inner.resize_canvas_dimensions(new_width, new_height);
    }

    pub fn flatten_visible_layers(&mut self) {
        self.inner.flatten_visible_layers();
    }

    pub fn composited_buffer_ptr(&self) -> *const u8 {
        self.inner.composited_buffer_ptr()
    }

    pub fn composited_buffer_len(&self) -> usize {
        self.inner.composited_buffer_len()
    }

    pub fn get_layers_metadata_json(&self) -> String {
        serde_json::to_string(&self.inner.get_layers_metadata())
            .unwrap_or_else(|_| "[]".to_string())
    }

    pub fn get_all_active_tiles_json(&self) -> String {
        serde_json::to_string(&self.inner.get_all_active_tiles())
            .unwrap_or_else(|_| "[]".to_string())
    }

    pub fn get_last_damage_rect_json(&self) -> String {
        serde_json::to_string(&self.inner.get_last_damage_rect())
            .unwrap_or_else(|_| "null".to_string())
    }

    pub fn consume_pending_damage_rect_json(&mut self) -> String {
        serde_json::to_string(&self.inner.consume_pending_damage_rect())
            .unwrap_or_else(|_| "null".to_string())
    }

    pub fn get_telemetry_snapshot_json(&self) -> String {
        serde_json::to_string(&self.inner.get_telemetry_snapshot())
            .unwrap_or_else(|_| "{}".to_string())
    }

    pub fn export_lumen_package(&self) -> Result<String, String> {
        self.inner.export_lumen_package()
    }

    pub fn import_lumen_package(&mut self, json_string: &str) -> Result<(), String> {
        self.inner.import_lumen_package(json_string)
    }

    pub fn import_raster_image_rgba(
        &mut self,
        width: usize,
        height: usize,
        rgba_bytes: &[u8],
        document_name: Option<String>,
    ) {
        self.inner
            .import_raster_image_rgba(width, height, rgba_bytes, document_name);
    }

    pub fn set_active_preset_id(&mut self, id: String) {
        self.inner.set_active_preset_id(id);
    }

    pub fn get_active_preset_id(&self) -> String {
        self.inner.context().active_preset_id.clone()
    }

    pub fn set_active_color(&mut self, r: u8, g: u8, b: u8, a: u8) {
        self.inner.set_active_color(ColorRGBA::new(r, g, b, a));
    }

    pub fn get_active_color(&self) -> Vec<u8> {
        let c = self.inner.context().active_color;
        vec![c.r, c.g, c.b, c.a]
    }

    pub fn set_secondary_color(&mut self, r: u8, g: u8, b: u8, a: u8) {
        self.inner.set_secondary_color(ColorRGBA::new(r, g, b, a));
    }

    pub fn get_secondary_color(&self) -> Vec<u8> {
        let c = self.inner.context().secondary_color;
        vec![c.r, c.g, c.b, c.a]
    }

    pub fn set_symmetry_mode(&mut self, mode_str: &str) {
        self.inner.set_symmetry_mode(mode_str);
    }

    pub fn get_symmetry_mode(&self) -> String {
        self.inner.context().symmetry_mode.as_str().to_string()
    }

    pub fn set_active_layer_uid(&mut self, uid: u32) {
        self.inner.set_active_layer_uid(uid);
    }

    pub fn get_active_layer_uid(&self) -> u32 {
        self.inner.context().layer_stack.active_layer_uid()
    }

    pub fn add_layer(&mut self, name: Option<String>, parent_uid: Option<u32>) -> u32 {
        self.inner.add_layer(name, parent_uid)
    }

    pub fn add_group(&mut self, name: Option<String>, parent_uid: Option<u32>) -> u32 {
        self.inner.add_group(name, parent_uid)
    }

    pub fn set_layer_parent(&mut self, uid: u32, parent_uid: Option<u32>) -> bool {
        self.inner.set_layer_parent(uid, parent_uid)
    }

    pub fn set_layer_collapsed(&mut self, uid: u32, collapsed: bool) -> bool {
        self.inner.set_layer_collapsed(uid, collapsed)
    }

    pub fn set_group_pass_through(&mut self, uid: u32, pass_through: bool) -> bool {
        self.inner.set_group_pass_through(uid, pass_through)
    }

    pub fn flatten_group(&mut self, group_uid: u32) -> bool {
        self.inner.flatten_group(group_uid)
    }

    pub fn is_group(&self, uid: u32) -> bool {
        self.inner.is_group(uid)
    }

    pub fn duplicate_layer(&mut self, uid: u32) -> Option<u32> {
        self.inner.duplicate_layer(uid)
    }

    pub fn delete_layer(&mut self, uid: u32) -> bool {
        self.inner.delete_layer(uid)
    }

    pub fn reorder_layer(&mut self, uid: u32, direction_up: bool) -> bool {
        self.inner.reorder_layer(uid, direction_up)
    }

    pub fn merge_layer_down(&mut self, uid: u32) -> bool {
        self.inner.merge_layer_down(uid)
    }

    pub fn set_layer_opacity(&mut self, uid: u32, opacity: f64) {
        self.inner.set_layer_opacity(uid, opacity);
    }

    pub fn set_layer_blend_mode(&mut self, uid: u32, mode_str: &str) {
        self.inner.set_layer_blend_mode(uid, mode_str);
    }

    pub fn set_layer_visible(&mut self, uid: u32, visible: bool) {
        self.inner.set_layer_visible(uid, visible);
    }

    pub fn set_layer_locked(&mut self, uid: u32, locked: bool) {
        self.inner.set_layer_locked(uid, locked);
    }

    pub fn set_layer_alpha_lock(&mut self, uid: u32, alpha_lock: bool) {
        self.inner.set_layer_alpha_lock(uid, alpha_lock);
    }

    pub fn set_layer_clipping_mask(&mut self, uid: u32, clipping_mask: bool) {
        self.inner.set_layer_clipping_mask(uid, clipping_mask);
    }

    pub fn set_layer_name(&mut self, uid: u32, name: String) {
        self.inner.set_layer_name(uid, name);
    }

    pub fn set_selection_rect(&mut self, x: f64, y: f64, width: f64, height: f64) {
        self.inner
            .set_selection_rect(Some(Rect::new(x, y, width, height)));
    }

    pub fn clear_selection(&mut self) {
        self.inner.clear_selection();
    }

    pub fn invert_selection(&mut self) {
        self.inner.invert_selection();
    }

    pub fn has_selection(&self) -> bool {
        self.inner.context().selection.has_selection()
    }

    pub fn set_pressure_calibration(&mut self, floor: f64, ceiling: f64, gamma: f64) {
        self.inner.set_pressure_calibration(floor, ceiling, gamma);
    }

    pub fn get_pressure_calibration_json(&self) -> String {
        serde_json::to_string(&self.inner.get_pressure_calibration())
            .unwrap_or_else(|_| "{}".to_string())
    }

    pub fn get_width(&self) -> usize {
        self.inner.context().width
    }

    pub fn get_height(&self) -> usize {
        self.inner.context().height
    }

    pub fn get_dpi(&self) -> f64 {
        self.inner.context().dpi
    }

    pub fn has_open_document(&self) -> bool {
        self.inner.context().has_open_document
    }

    pub fn get_document_name(&self) -> String {
        self.inner.context().document_name.clone()
    }

    pub fn set_document_name(&mut self, name: String) {
        self.inner.context_mut().document_name = name;
    }

    pub fn get_color_space(&self) -> String {
        self.inner.context().color_space.as_str().to_string()
    }

    pub fn set_color_space(&mut self, cs_str: &str) {
        self.inner.set_color_space(cs_str);
    }

    pub fn get_icc_profile(&self) -> String {
        self.inner.context().icc_profile.as_str().to_string()
    }

    pub fn set_icc_profile(&mut self, icc_str: &str) {
        self.inner.set_icc_profile(icc_str);
    }

    pub fn get_presets_json(&self) -> String {
        serde_json::to_string(&self.inner.context().preset_engine.list_presets())
            .unwrap_or_else(|_| "[]".to_string())
    }

    pub fn get_textures_json(&self) -> String {
        serde_json::to_string(&AladynPaintingEngineFacade::get_builtin_textures())
            .unwrap_or_else(|_| "[]".to_string())
    }

    pub fn get_paper_color(&self) -> Vec<u8> {
        let c = self.inner.context().layer_stack.paper_color();
        vec![c.r, c.g, c.b, c.a]
    }

    pub fn set_paper_color(&mut self, r: u8, g: u8, b: u8, a: u8) {
        self.inner.set_paper_color(ColorRGBA::new(r, g, b, a));
    }

    pub fn get_paper_visible(&self) -> bool {
        self.inner.context().layer_stack.paper_visible()
    }

    pub fn set_paper_visible(&mut self, visible: bool) {
        self.inner.set_paper_visible(visible);
    }

    pub fn get_paper_texture_id(&self) -> String {
        self.inner
            .context()
            .layer_stack
            .paper_texture_id()
            .to_string()
    }

    pub fn get_paper_texture_strength(&self) -> f64 {
        self.inner.context().layer_stack.paper_texture_strength()
    }

    pub fn can_undo(&self) -> bool {
        self.inner.context().history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.inner.context().history.can_redo()
    }

    pub fn get_undo_count(&self) -> usize {
        self.inner.context().history.undo_count()
    }

    pub fn get_redo_count(&self) -> usize {
        self.inner.context().history.redo_count()
    }

    pub fn get_active_preset_json(&self) -> String {
        let id = &self.inner.context().active_preset_id;
        let preset = self.inner.context().preset_engine.get_preset(id);
        serde_json::to_string(&preset).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn update_active_preset_json(&mut self, patch_json: &str) -> bool {
        self.inner.update_active_preset_json(patch_json)
    }

    pub fn get_selection_rect_json(&self) -> String {
        serde_json::to_string(&self.inner.context().selection.active_rect())
            .unwrap_or_else(|_| "null".to_string())
    }

    pub fn get_selection_inverted(&self) -> bool {
        self.inner.context().selection.is_inverted()
    }

    pub fn expand_selection(&mut self, px: f64) {
        self.inner.expand_selection(px);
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
        self.inner.update_layer_properties(
            uid,
            name,
            visible,
            locked,
            alpha_lock,
            clipping_mask,
            opacity,
            blend_mode,
            parent_uid,
            collapsed,
        );
    }

    pub fn get_layer_thumbnail_pixels(&self, uid: u32, thumb_w: usize, thumb_h: usize) -> Vec<u8> {
        self.inner.get_layer_thumbnail_pixels(uid, thumb_w, thumb_h)
    }

    pub fn create_document_json(&mut self, spec_json: &str) -> bool {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct SpecHelper {
            name: Option<String>,
            width: usize,
            height: usize,
            dpi: Option<f64>,
            paper_color: Option<ColorRGBA>,
            paper_visible: Option<bool>,
            paper_texture_id: Option<String>,
            paper_texture_strength: Option<f64>,
            color_space: Option<String>,
            icc_profile: Option<String>,
            seed_starter_artwork: Option<bool>,
        }
        if let Ok(helper) = serde_json::from_str::<SpecHelper>(spec_json) {
            let spec = CreateDocumentSpec {
                name: helper.name,
                width: helper.width,
                height: helper.height,
                dpi: helper.dpi,
                paper_color: helper.paper_color,
                paper_visible: helper.paper_visible,
                paper_texture_id: helper.paper_texture_id,
                paper_texture_strength: helper.paper_texture_strength,
                color_space: helper.color_space.as_deref().map(ColorSpaceMode::from_str),
                icc_profile: helper.icc_profile.as_deref().map(ICCProfileId::from_str),
                seed_starter_artwork: helper.seed_starter_artwork,
            };
            self.inner.create_document(spec);
            return true;
        }
        false
    }

    pub fn close_document(&mut self) {
        self.inner.close_document();
    }

    pub fn render_export_buffer(
        &self,
        include_paper: Option<bool>,
        only_active_layer: Option<bool>,
        scale: Option<f64>,
    ) -> Vec<u8> {
        let opts = ExportRenderOptions {
            include_paper,
            only_active_layer,
            scale,
        };
        let (_, _, buf) = self.inner.render_export_buffer(Some(opts));
        buf
    }
}
