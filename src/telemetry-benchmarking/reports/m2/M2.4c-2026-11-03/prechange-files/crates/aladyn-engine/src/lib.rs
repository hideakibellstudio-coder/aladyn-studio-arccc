//! Aladyn Digital Painting Engine - ARCcC Pillar 1 Native Core
//! Single Source of Truth (SSOT) for painting mathematics, brush simulation,
//! tile caching and layer compositing.

pub mod utils;
pub mod infra;
pub mod math;
pub mod color;
pub mod texture;
pub mod canvas;
pub mod selection;
pub mod stroke;
pub mod brush;
pub mod layer;
pub mod history;
pub mod io;
pub mod boundary;

pub use utils::*;
pub use infra::*;
pub use math::*;
pub use color::*;
pub use texture::*;
pub use canvas::*;
pub use selection::*;
pub use stroke::*;
pub use brush::*;
pub use layer::*;
pub use history::*;
pub use io::*;
pub use boundary::*;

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
        self.inner.get_active_stroke_tip_pos().map(|p| vec![p.x, p.y])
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
        self.inner.recomposite_region(
            Some(Rect::new(x, y, width, height)),
            compute_hash,
        );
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
        serde_json::to_string(&self.inner.get_layers_metadata()).unwrap_or_else(|_| "[]".to_string())
    }

    pub fn get_all_active_tiles_json(&self) -> String {
        serde_json::to_string(&self.inner.get_all_active_tiles()).unwrap_or_else(|_| "[]".to_string())
    }

    pub fn get_last_damage_rect_json(&self) -> String {
        serde_json::to_string(&self.inner.get_last_damage_rect()).unwrap_or_else(|_| "null".to_string())
    }

    pub fn consume_pending_damage_rect_json(&mut self) -> String {
        serde_json::to_string(&self.inner.consume_pending_damage_rect()).unwrap_or_else(|_| "null".to_string())
    }

    pub fn get_telemetry_snapshot_json(&self) -> String {
        serde_json::to_string(&self.inner.get_telemetry_snapshot()).unwrap_or_else(|_| "{}".to_string())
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
        self.inner.import_raster_image_rgba(width, height, rgba_bytes, document_name);
    }

    pub fn set_active_preset_id(&mut self, id: String) {
        self.inner.context_mut().active_preset_id = id;
    }

    pub fn get_active_preset_id(&self) -> String {
        self.inner.context().active_preset_id.clone()
    }

    pub fn set_active_color(&mut self, r: u8, g: u8, b: u8, a: u8) {
        let c = ColorRGBA::new(r, g, b, a);
        self.inner.context_mut().active_color = c;
        self.inner.context_mut().active_hsv = ColorEngine::rgb_to_hsv(c);
    }

    pub fn get_active_color(&self) -> Vec<u8> {
        let c = self.inner.context().active_color;
        vec![c.r, c.g, c.b, c.a]
    }

    pub fn set_secondary_color(&mut self, r: u8, g: u8, b: u8, a: u8) {
        self.inner.context_mut().secondary_color = ColorRGBA::new(r, g, b, a);
    }

    pub fn get_secondary_color(&self) -> Vec<u8> {
        let c = self.inner.context().secondary_color;
        vec![c.r, c.g, c.b, c.a]
    }

    pub fn set_symmetry_mode(&mut self, mode_str: &str) {
        self.inner.context_mut().symmetry_mode = SymmetryMode::from_str(mode_str);
    }

    pub fn get_symmetry_mode(&self) -> String {
        self.inner.context().symmetry_mode.as_str().to_string()
    }

    pub fn set_active_layer_uid(&mut self, uid: u32) {
        self.inner.context_mut().layer_stack.set_active_layer_uid(uid);
    }

    pub fn get_active_layer_uid(&self) -> u32 {
        self.inner.context().layer_stack.active_layer_uid()
    }

    pub fn add_layer(&mut self, name: Option<String>, parent_uid: Option<u32>) -> u32 {
        let actual_p = parent_uid.filter(|&p| p > 0);
        let layer = self.inner.context_mut().layer_stack.add_layer(name, actual_p);
        let uid = layer.uid;
        self.inner.recomposite_full_document();
        uid
    }

    pub fn add_group(&mut self, name: Option<String>, parent_uid: Option<u32>) -> u32 {
        let actual_p = parent_uid.filter(|&p| p > 0);
        let group_uid = self.inner.context_mut().layer_stack.add_group(name, actual_p).uid;
        self.inner.recomposite_full_document();
        group_uid
    }

    pub fn set_layer_parent(&mut self, uid: u32, parent_uid: Option<u32>) -> bool {
        let actual_p = parent_uid.filter(|&p| p > 0);
        let ok = self.inner.context_mut().layer_stack.set_layer_parent(uid, actual_p);
        if ok {
            self.inner.recomposite_full_document();
        }
        ok
    }

    pub fn set_layer_collapsed(&mut self, uid: u32, collapsed: bool) -> bool {
        self.inner.context_mut().layer_stack.set_layer_collapsed(uid, collapsed)
    }

    pub fn set_group_pass_through(&mut self, uid: u32, pass_through: bool) -> bool {
        let ok = self.inner.context_mut().layer_stack.set_group_pass_through(uid, pass_through);
        if ok {
            self.inner.recomposite_full_document();
        }
        ok
    }

    pub fn flatten_group(&mut self, group_uid: u32) -> bool {
        let w = self.inner.context().width;
        let h = self.inner.context().height;
        let cs = self.inner.context().color_space;
        let (ok, dirty) = self.inner.context_mut().layer_stack.flatten_group(group_uid, w, h, cs);
        if ok {
            self.inner.recomposite_region(dirty, true);
        }
        ok
    }

    pub fn is_group(&self, uid: u32) -> bool {
        self.inner.context().layer_stack.get_layer_by_uid(uid).map(|l| l.is_group()).unwrap_or(false)
    }

    pub fn duplicate_layer(&mut self, uid: u32) -> Option<u32> {
        let res = self.inner.context_mut().layer_stack.duplicate_layer(uid);
        if res.is_some() {
            self.inner.recomposite_full_document();
        }
        res
    }

    pub fn delete_layer(&mut self, uid: u32) -> bool {
        let ok = self.inner.context_mut().layer_stack.delete_layer(uid);
        if ok {
            self.inner.recomposite_full_document();
        }
        ok
    }

    pub fn reorder_layer(&mut self, uid: u32, direction_up: bool) -> bool {
        let ok = self.inner.context_mut().layer_stack.reorder_layer(uid, direction_up);
        if ok {
            self.inner.recomposite_full_document();
        }
        ok
    }

    pub fn merge_layer_down(&mut self, uid: u32) -> bool {
        let w = self.inner.context().width;
        let h = self.inner.context().height;
        let cs = self.inner.context().color_space;
        let (ok, dirty) = self.inner.context_mut().layer_stack.merge_layer_down(uid, w, h, cs);
        if ok {
            self.inner.recomposite_region(dirty, true);
        }
        ok
    }

    pub fn set_layer_opacity(&mut self, uid: u32, opacity: f64) {
        if let Some(l) = self.inner.context_mut().layer_stack.get_layer_by_uid_mut(uid) {
            l.opacity = opacity.clamp(0.0, 1.0);
            self.inner.recomposite_full_document();
        }
    }

    pub fn set_layer_blend_mode(&mut self, uid: u32, mode_str: &str) {
        if let Some(l) = self.inner.context_mut().layer_stack.get_layer_by_uid_mut(uid) {
            l.blend_mode = BlendMode::from_str(mode_str);
            self.inner.recomposite_full_document();
        }
    }

    pub fn set_layer_visible(&mut self, uid: u32, visible: bool) {
        if let Some(l) = self.inner.context_mut().layer_stack.get_layer_by_uid_mut(uid) {
            l.visible = visible;
            self.inner.recomposite_full_document();
        }
    }

    pub fn set_layer_locked(&mut self, uid: u32, locked: bool) {
        if let Some(l) = self.inner.context_mut().layer_stack.get_layer_by_uid_mut(uid) {
            l.locked = locked;
        }
    }

    pub fn set_layer_alpha_lock(&mut self, uid: u32, alpha_lock: bool) {
        if let Some(l) = self.inner.context_mut().layer_stack.get_layer_by_uid_mut(uid) {
            l.alpha_lock = alpha_lock;
        }
    }

    pub fn set_layer_clipping_mask(&mut self, uid: u32, clipping_mask: bool) {
        if let Some(l) = self.inner.context_mut().layer_stack.get_layer_by_uid_mut(uid) {
            l.clipping_mask = clipping_mask;
            self.inner.recomposite_full_document();
        }
    }

    pub fn set_layer_name(&mut self, uid: u32, name: String) {
        if let Some(l) = self.inner.context_mut().layer_stack.get_layer_by_uid_mut(uid) {
            l.name = name;
        }
    }

    pub fn set_selection_rect(&mut self, x: f64, y: f64, width: f64, height: f64) {
        let w = self.inner.context().width as f64;
        let h = self.inner.context().height as f64;
        self.inner.context_mut().selection.set_rect_selection(Some(Rect::new(x, y, width, height)), w, h);
    }

    pub fn clear_selection(&mut self) {
        self.inner.context_mut().selection.clear();
    }

    pub fn invert_selection(&mut self) {
        self.inner.context_mut().selection.invert();
    }

    pub fn has_selection(&self) -> bool {
        self.inner.context().selection.has_selection()
    }

    pub fn set_pressure_calibration(&mut self, floor: f64, ceiling: f64, gamma: f64) {
        self.inner.set_pressure_calibration(floor, ceiling, gamma);
    }

    pub fn get_pressure_calibration_json(&self) -> String {
        serde_json::to_string(&self.inner.get_pressure_calibration()).unwrap_or_else(|_| "{}".to_string())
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
        self.inner.context_mut().color_space = ColorSpaceMode::from_str(cs_str);
        self.inner.recomposite_full_document();
    }

    pub fn get_icc_profile(&self) -> String {
        self.inner.context().icc_profile.as_str().to_string()
    }

    pub fn set_icc_profile(&mut self, icc_str: &str) {
        self.inner.context_mut().icc_profile = ICCProfileId::from_str(icc_str);
    }

    pub fn get_presets_json(&self) -> String {
        serde_json::to_string(&self.inner.context().preset_engine.list_presets()).unwrap_or_else(|_| "[]".to_string())
    }

    pub fn get_textures_json(&self) -> String {
        serde_json::to_string(&AladynPaintingEngineFacade::get_builtin_textures()).unwrap_or_else(|_| "[]".to_string())
    }

    pub fn get_paper_color(&self) -> Vec<u8> {
        let c = self.inner.context().layer_stack.paper_color();
        vec![c.r, c.g, c.b, c.a]
    }

    pub fn set_paper_color(&mut self, r: u8, g: u8, b: u8, a: u8) {
        self.inner.context_mut().layer_stack.set_paper_color(ColorRGBA::new(r, g, b, a));
        self.inner.recomposite_full_document();
    }

    pub fn get_paper_visible(&self) -> bool {
        self.inner.context().layer_stack.paper_visible()
    }

    pub fn set_paper_visible(&mut self, visible: bool) {
        self.inner.context_mut().layer_stack.set_paper_visible(visible);
        self.inner.recomposite_full_document();
    }

    pub fn get_paper_texture_id(&self) -> String {
        self.inner.context().layer_stack.paper_texture_id().to_string()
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
        let id = self.inner.context().active_preset_id.clone();
        let preset = self.inner.context().preset_engine.get_preset(&id);
        if let Ok(patch_val) = serde_json::from_str::<serde_json::Value>(patch_json) {
            if let Ok(mut current_val) = serde_json::to_value(&preset) {
                if let (Some(cur_obj), Some(patch_obj)) = (current_val.as_object_mut(), patch_val.as_object()) {
                    for (k, v) in patch_obj {
                        cur_obj.insert(k.clone(), v.clone());
                    }
                    if let Ok(updated_preset) = serde_json::from_value::<BrushPreset>(current_val) {
                        self.inner.context_mut().preset_engine.set_preset(updated_preset);
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn get_selection_rect_json(&self) -> String {
        serde_json::to_string(&self.inner.context().selection.active_rect()).unwrap_or_else(|_| "null".to_string())
    }

    pub fn get_selection_inverted(&self) -> bool {
        self.inner.context().selection.is_inverted()
    }

    pub fn expand_selection(&mut self, px: f64) {
        let w = self.inner.context().width as f64;
        let h = self.inner.context().height as f64;
        self.inner.context_mut().selection.expand(px, w, h);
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
        if let Some(l) = self.inner.context_mut().layer_stack.get_layer_by_uid_mut(uid) {
            if let Some(n) = name { l.name = n; }
            if let Some(v) = visible { l.visible = v; needs_recomposite = true; }
            if let Some(lo) = locked { l.locked = lo; }
            if let Some(al) = alpha_lock { l.alpha_lock = al; }
            if let Some(cm) = clipping_mask { l.clipping_mask = cm; needs_recomposite = true; }
            if let Some(op) = opacity { l.opacity = op.clamp(0.0, 1.0); needs_recomposite = true; }
            if let Some(bm) = blend_mode { l.blend_mode = BlendMode::from_str(&bm); needs_recomposite = true; }
            if let Some(col) = collapsed { l.collapsed = col; }
        }
        if let Some(p_uid) = parent_uid {
            let actual_p = if p_uid == 0 { None } else { Some(p_uid) };
            if self.inner.context_mut().layer_stack.set_layer_parent(uid, actual_p) {
                needs_recomposite = true;
            }
        }
        if needs_recomposite {
            self.inner.recomposite_full_document();
        }
    }

    pub fn get_layer_thumbnail_pixels(&self, uid: u32, thumb_w: usize, thumb_h: usize) -> Vec<u8> {
        let mut out = vec![0u8; thumb_w * thumb_h * 4];
        let layer = match self.inner.context().layer_stack.get_layer_by_uid(uid) {
            Some(l) => l,
            None => return out,
        };

        let scale_x = (self.inner.context().width as f64) / (thumb_w as f64);
        let scale_y = (self.inner.context().height as f64) / (thumb_h as f64);

        for y in 0..thumb_h {
            let sy = ((y as f64) * scale_y).floor();
            for x in 0..thumb_w {
                let sx = ((x as f64) * scale_x).floor();
                let px = layer.grid.read_pixel(sx, sy);
                let off = (y * thumb_w + x) * 4;
                out[off] = px.r;
                out[off + 1] = px.g;
                out[off + 2] = px.b;
                out[off + 3] = px.a;
            }
        }
        out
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
