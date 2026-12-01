use aladyn_engine::{
    AladynPaintingEngineFacade, BrushPreset, ColorEngine, ColorHSV, ColorRGBA, ColorSpaceMode,
    CreateDocumentSpec, EngineTelemetrySnapshot, ExportRenderOptions, ICCProfileId, LayerMetadata, PointerSample,
    PressureCalibrationSpec, Rect, SymmetryMode, TextureDescriptor, TileCoord,
};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

// Protocol v2 adds canonical Layer/Group, document, selection, preset and color operations to the v1 frame envelope.
pub const NATIVE_SESSION_PROTOCOL_VERSION: u16 = 2;
pub const NATIVE_SESSION_FRAME_HEADER_BYTES: usize = 64;
pub const NATIVE_SESSION_MAX_OPERATIONS: usize = 64;
pub const NATIVE_SESSION_MAX_POINTER_SAMPLES: usize = 512;
pub const NATIVE_SESSION_READ_HEADER_BYTES: usize = 64;
const MAX_IMPORT_JSON_BYTES: usize = 64 * 1024 * 1024;
const MAX_RASTER_IMPORT_BYTES: usize = 64 * 1024 * 1024;
const MAX_RASTER_DOCUMENT_NAME_BYTES: usize = 1024;
const MAX_THUMBNAIL_DIMENSION: usize = 512;
const MAX_THUMBNAIL_BYTES: usize = 1024 * 1024;
const MAX_EXPORT_BUFFER_BYTES: usize = 256 * 1024 * 1024;

const FLAG_HAS_SNAPSHOT: u16 = 1 << 0;
const FLAG_HAS_PIXEL_PAYLOAD: u16 = 1 << 1;
const FLAG_FULL_CANVAS: u16 = 1 << 2;
const FLAG_DOCUMENT_OPEN: u16 = 1 << 3;
const FLAG_STROKE_ACTIVE: u16 = 1 << 4;

static SESSION_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativePointerSample {
    pub x: f64,
    pub y: f64,
    pub pressure: f64,
    pub tilt_x: f64,
    pub tilt_y: f64,
    pub timestamp_ms: f64,
}

impl NativePointerSample {
    fn validate(&self) -> Result<(), String> {
        if !self.x.is_finite()
            || !self.y.is_finite()
            || !self.pressure.is_finite()
            || !(0.0..=1.0).contains(&self.pressure)
            || !self.tilt_x.is_finite()
            || !(-90.0..=90.0).contains(&self.tilt_x)
            || !self.tilt_y.is_finite()
            || !(-90.0..=90.0).contains(&self.tilt_y)
            || !self.timestamp_ms.is_finite()
            || self.timestamp_ms < 0.0
        {
            return Err(protocol_error(
                "INVALID_POINTER_SAMPLE",
                "Pointer sample fields must be finite; pressure must be in [0,1] and tilt in [-90,90].",
            ));
        }
        Ok(())
    }

    fn into_engine_sample(self) -> PointerSample {
        PointerSample {
            x: self.x,
            y: self.y,
            pressure: self.pressure,
            tilt_x: self.tilt_x,
            tilt_y: self.tilt_y,
            timestamp_ms: self.timestamp_ms,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeCreateDocumentSpec {
    pub name: Option<String>,
    pub width: usize,
    pub height: usize,
    pub dpi: Option<f64>,
    pub paper_color: Option<ColorRGBA>,
    pub paper_visible: Option<bool>,
    pub paper_texture_id: Option<String>,
    pub paper_texture_strength: Option<f64>,
    pub color_space: Option<String>,
    pub icc_profile: Option<String>,
    pub seed_starter_artwork: Option<bool>,
}

impl NativeCreateDocumentSpec {
    fn validate(&self) -> Result<(), String> {
        if !(64..=4096).contains(&self.width) || !(64..=4096).contains(&self.height) {
            return Err(protocol_error(
                "INVALID_DOCUMENT_DIMENSIONS",
                "Document width and height must be in [64,4096].",
            ));
        }
        if let Some(dpi) = self.dpi {
            if !dpi.is_finite() || !(72.0..=1200.0).contains(&dpi) {
                return Err(protocol_error(
                    "INVALID_DOCUMENT_DPI",
                    "Document DPI must be finite and in [72,1200].",
                ));
            }
        }
        if let Some(strength) = self.paper_texture_strength {
            if !strength.is_finite() || !(0.0..=1.0).contains(&strength) {
                return Err(protocol_error(
                    "INVALID_PAPER_TEXTURE_STRENGTH",
                    "Paper texture strength must be finite and in [0,1].",
                ));
            }
        }
        Ok(())
    }

    fn into_engine_spec(self) -> CreateDocumentSpec {
        CreateDocumentSpec {
            name: self.name,
            width: self.width,
            height: self.height,
            dpi: self.dpi,
            paper_color: self.paper_color,
            paper_visible: self.paper_visible,
            paper_texture_id: self.paper_texture_id,
            paper_texture_strength: self.paper_texture_strength,
            color_space: self.color_space.as_deref().map(ColorSpaceMode::from_str),
            icc_profile: self.icc_profile.as_deref().map(ICCProfileId::from_str),
            seed_starter_artwork: self.seed_starter_artwork,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NativeLayerPropertiesPatch {
    pub name: Option<String>,
    pub visible: Option<bool>,
    pub locked: Option<bool>,
    pub alpha_lock: Option<bool>,
    pub clipping_mask: Option<bool>,
    pub opacity: Option<f64>,
    pub blend_mode: Option<String>,
    pub parent_uid: Option<u32>,
    pub collapsed: Option<bool>,
}

impl NativeLayerPropertiesPatch {
    fn validate(&self) -> Result<(), String> {
        if let Some(opacity) = self.opacity {
            if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
                return Err(protocol_error(
                    "INVALID_LAYER_PATCH",
                    "Layer opacity must be finite and in [0,1].",
                ));
            }
        }
        if let Some(mode) = self.blend_mode.as_deref() {
            if ![
                "NORMAL",
                "MULTIPLY",
                "SCREEN",
                "OVERLAY",
                "DARKEN",
                "LIGHTEN",
                "COLOR_DODGE",
                "COLOR_BURN",
                "SOFT_LIGHT",
                "HARD_LIGHT",
                "DIFFERENCE",
                "EXCLUSION",
                "LUMINOSITY",
                "ERASE",
                "PASS_THROUGH",
            ]
            .contains(&mode)
            {
                return Err(protocol_error(
                    "INVALID_LAYER_PATCH",
                    "Layer blendMode is not supported.",
                ));
            }
        }
        if self.parent_uid == Some(0) {
            return Err(protocol_error(
                "INVALID_LAYER_PATCH",
                "Layer parentUid must be positive or null.",
            ));
        }
        if self.name.is_none()
            && self.visible.is_none()
            && self.locked.is_none()
            && self.alpha_lock.is_none()
            && self.clipping_mask.is_none()
            && self.opacity.is_none()
            && self.blend_mode.is_none()
            && self.parent_uid.is_none()
            && self.collapsed.is_none()
        {
            return Err(protocol_error(
                "INVALID_LAYER_PATCH",
                "Layer patch must contain at least one property.",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NativeSessionOperation {
    PointerDown {
        sample: NativePointerSample,
    },
    PointerMoveBatch {
        samples: Vec<NativePointerSample>,
    },
    PointerUp,
    PointerCancel,
    Undo,
    Redo,
    CreateDocument {
        spec: NativeCreateDocumentSpec,
    },
    CloseDocument,
    ImportLumen {
        json: String,
    },
    SelectPreset {
        #[serde(rename = "presetId")]
        preset_id: String,
    },
    SetActiveColor {
        color: ColorRGBA,
    },
    SetSecondaryColor {
        color: ColorRGBA,
    },
    SetPaperColor {
        color: ColorRGBA,
    },
    SetPaperVisible {
        visible: bool,
    },
    SetPaperTexture {
        #[serde(rename = "textureId")]
        texture_id: String,
        strength: f64,
    },
    SetSymmetryMode {
        mode: String,
    },
    SetActiveLayer {
        uid: u32,
    },
    AddLayer {
        name: Option<String>,
        #[serde(rename = "parentUid")]
        parent_uid: Option<u32>,
    },
    AddGroup {
        name: Option<String>,
        #[serde(rename = "parentUid")]
        parent_uid: Option<u32>,
    },
    DuplicateLayer {
        uid: u32,
    },
    DeleteLayer {
        uid: u32,
    },
    ReorderLayer {
        uid: u32,
        direction: String,
    },
    MergeLayerDown {
        uid: u32,
    },
    FlattenGroup {
        #[serde(rename = "groupUid")]
        group_uid: u32,
    },
    SetLayerParent {
        uid: u32,
        #[serde(rename = "parentUid")]
        parent_uid: Option<u32>,
    },
    SetLayerCollapsed {
        uid: u32,
        collapsed: bool,
    },
    SetGroupPassThrough {
        uid: u32,
        #[serde(rename = "passThrough")]
        pass_through: bool,
    },
    UpdateLayerProperties {
        uid: u32,
        patch: NativeLayerPropertiesPatch,
    },
    ClearActiveLayer,
    FillActiveLayerOrSelection,
    InvertActiveLayerColors,
    FloodFill {
        x: i32,
        y: i32,
        tolerance: u8,
    },
    InvertSelection,
    ExpandSelection {
        pixels: f64,
    },
    SetSelectionRect {
        rect: Option<Rect>,
    },
    FlattenVisibleLayers,
    FlipDocumentPixels {
        horizontal: bool,
    },
    RotateDocument180,
    ResizeCanvasDimensions {
        #[serde(rename = "newWidth")]
        new_width: usize,
        #[serde(rename = "newHeight")]
        new_height: usize,
    },
    SetColorSpace {
        mode: String,
    },
    SetIccProfile {
        profile: String,
    },
    SetPressureCalibration {
        floor: f64,
        ceiling: f64,
        gamma: f64,
    },
    SwapPrimarySecondaryColors,
    TickStrokeCatchup {
        #[serde(rename = "currentTimeMs")]
        current_time_ms: f64,
    },
    UpdateActivePreset {
        patch: serde_json::Value,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeSessionRequest {
    pub protocol_version: u16,
    pub session_id: String,
    pub sequence: u64,
    pub expected_state_revision: u64,
    pub expected_document_generation: u64,
    pub operations: Vec<NativeSessionOperation>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeSessionReadGuard {
    pub protocol_version: u16,
    pub session_id: String,
    pub expected_state_revision: u64,
    pub expected_render_revision: u64,
    pub expected_document_generation: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeSessionThumbnailReadRequest {
    #[serde(flatten)]
    pub guard: NativeSessionReadGuard,
    pub layer_uid: u32,
    pub width: usize,
    pub height: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeSessionExportBufferRequest {
    #[serde(flatten)]
    pub guard: NativeSessionReadGuard,
    pub include_paper: Option<bool>,
    pub only_active_layer: Option<bool>,
    pub scale: Option<f64>,
}

fn serialize_native_layer_metadata<S>(
    layers: &[LayerMetadata],
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    let values = layers
        .iter()
        .map(|layer| {
            let mut value = serde_json::to_value(layer).map_err(serde::ser::Error::custom)?;
            let object = value.as_object_mut().ok_or_else(|| {
                serde::ser::Error::custom("LayerMetadata must serialize as a JSON object")
            })?;
            object.insert(
                "blendMode".to_string(),
                serde_json::Value::String(layer.blend_mode.as_str().to_string()),
            );
            Ok(value)
        })
        .collect::<Result<Vec<_>, S::Error>>()?;
    values.serialize(serializer)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeEngineSnapshot {
    pub contract_version: String,
    pub protocol_version: u16,
    pub session_id: String,
    pub state_revision: u64,
    pub render_revision: u64,
    pub document_generation: u64,
    pub has_open_document: bool,
    pub document_name: String,
    pub dpi: f64,
    pub canvas_width: usize,
    pub canvas_height: usize,
    pub active_preset_id: String,
    pub active_preset: BrushPreset,
    pub presets: Vec<BrushPreset>,
    pub textures: Vec<TextureDescriptor>,
    pub active_color: ColorRGBA,
    pub secondary_color: ColorRGBA,
    pub active_hsv: ColorHSV,
    pub gamut_warning: bool,
    pub color_space: String,
    pub icc_profile: String,
    pub symmetry_mode: String,
    #[serde(serialize_with = "serialize_native_layer_metadata")]
    pub layers: Vec<LayerMetadata>,
    pub active_stroke_tip_pos: Option<aladyn_engine::Point2D>,
    pub active_layer_uid: u32,
    pub paper_color: ColorRGBA,
    pub paper_visible: bool,
    pub paper_texture_id: String,
    pub paper_texture_strength: f64,
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_count: usize,
    pub redo_count: usize,
    pub selection_rect: Option<Rect>,
    pub selection_inverted: bool,
    pub active_tiles: Vec<TileCoord>,
    pub pressure_calibration: PressureCalibrationSpec,
    pub telemetry: EngineTelemetrySnapshot,
}

#[derive(Debug, Clone, Copy)]
struct SessionRect {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

pub struct NativeEngineSession {
    pub engine: AladynPaintingEngineFacade,
    session_id: String,
    last_ack_sequence: u64,
    state_revision: u64,
    render_revision: u64,
    document_generation: u64,
}

impl NativeEngineSession {
    pub fn new() -> Self {
        Self {
            engine: AladynPaintingEngineFacade::new(1024, 768, false, false),
            session_id: create_session_id(),
            last_ack_sequence: 0,
            state_revision: 0,
            render_revision: 0,
            document_generation: 0,
        }
    }

    pub fn bootstrap_frame(&self) -> Result<Vec<u8>, String> {
        let width = self.engine.context().width;
        let height = self.engine.context().height;
        let pixels = self.engine.copy_composited_buffer();
        let rect = SessionRect {
            x: 0,
            y: 0,
            width: width as u32,
            height: height as u32,
        };
        self.encode_frame(Some(rect), Some(pixels), true)
    }

    pub fn execute_frame(&mut self, request: NativeSessionRequest) -> Result<Vec<u8>, String> {
        self.validate_request(&request)?;

        let mut force_full_upload = false;
        let mut document_generation_delta = 0u64;
        let mut deferred_recomposite = false;

        for operation in request.operations {
            match operation {
                NativeSessionOperation::PointerDown { sample } => {
                    self.engine.begin_stroke(sample.into_engine_sample());
                }
                NativeSessionOperation::PointerMoveBatch { samples } => {
                    for sample in samples {
                        self.engine.move_stroke(sample.into_engine_sample(), true);
                    }
                    deferred_recomposite = true;
                }
                NativeSessionOperation::PointerUp => {
                    self.engine.end_stroke();
                    deferred_recomposite = false;
                }
                NativeSessionOperation::PointerCancel => {
                    self.engine.cancel_stroke();
                    deferred_recomposite = false;
                }
                NativeSessionOperation::Undo => {
                    self.engine.undo();
                    force_full_upload = true;
                }
                NativeSessionOperation::Redo => {
                    self.engine.redo();
                    force_full_upload = true;
                }
                NativeSessionOperation::CreateDocument { spec } => {
                    self.engine.create_document(spec.into_engine_spec());
                    force_full_upload = true;
                    document_generation_delta += 1;
                }
                NativeSessionOperation::CloseDocument => {
                    self.engine.close_document();
                    force_full_upload = true;
                    document_generation_delta += 1;
                }
                NativeSessionOperation::ImportLumen { json } => {
                    self.engine.import_lumen_package(&json)?;
                    force_full_upload = true;
                    document_generation_delta += 1;
                }
                NativeSessionOperation::SelectPreset { preset_id } => {
                    self.engine.context_mut().active_preset_id = preset_id;
                }
                NativeSessionOperation::SetActiveColor { color } => {
                    let ctx = self.engine.context_mut();
                    // Match EngineBridgeClient.setColorRgba: retain the previous
                    // hue for achromatic colors, and retain hue+saturation at black.
                    let previous_hsv = ctx.active_hsv;
                    let mut next_hsv = ColorEngine::rgb_to_hsv(color);
                    if next_hsv.s == 0.0 {
                        next_hsv.h = previous_hsv.h;
                    }
                    if next_hsv.v == 0.0 {
                        next_hsv.h = previous_hsv.h;
                        next_hsv.s = previous_hsv.s;
                    }
                    ctx.active_color = color;
                    ctx.active_hsv = next_hsv;
                }
                NativeSessionOperation::SetSecondaryColor { color } => {
                    self.engine.context_mut().secondary_color = color;
                }
                NativeSessionOperation::SetPaperColor { color } => {
                    self.engine.context_mut().layer_stack.set_paper_color(color);
                    self.engine.recomposite_full_document();
                    force_full_upload = true;
                }
                NativeSessionOperation::SetPaperVisible { visible } => {
                    self.engine
                        .context_mut()
                        .layer_stack
                        .set_paper_visible(visible);
                    self.engine.recomposite_full_document();
                    force_full_upload = true;
                }
                NativeSessionOperation::SetPaperTexture {
                    texture_id,
                    strength,
                } => {
                    self.engine.set_paper_texture(texture_id, strength);
                    force_full_upload = true;
                }
                NativeSessionOperation::SetSymmetryMode { mode } => {
                    self.engine.context_mut().symmetry_mode = SymmetryMode::from_str(&mode);
                }
                NativeSessionOperation::SetActiveLayer { uid } => {
                    self.engine.set_active_layer_uid(uid);
                }
                NativeSessionOperation::AddLayer { name, parent_uid } => {
                    self.engine.add_layer(name, parent_uid);
                    force_full_upload = true;
                }
                NativeSessionOperation::AddGroup { name, parent_uid } => {
                    self.engine.add_group(name, parent_uid);
                    force_full_upload = true;
                }
                NativeSessionOperation::DuplicateLayer { uid } => {
                    if self.engine.duplicate_layer(uid).is_some() {
                        force_full_upload = true;
                    }
                }
                NativeSessionOperation::DeleteLayer { uid } => {
                    if self.engine.delete_layer(uid) {
                        force_full_upload = true;
                    }
                }
                NativeSessionOperation::ReorderLayer { uid, direction } => {
                    if self.engine.reorder_layer(uid, direction == "up") {
                        force_full_upload = true;
                    }
                }
                NativeSessionOperation::MergeLayerDown { uid } => {
                    self.engine.merge_layer_down(uid);
                }
                NativeSessionOperation::FlattenGroup { group_uid } => {
                    self.engine.flatten_group(group_uid);
                }
                NativeSessionOperation::SetLayerParent { uid, parent_uid } => {
                    if self.engine.set_layer_parent(uid, parent_uid) {
                        force_full_upload = true;
                    }
                }
                NativeSessionOperation::SetLayerCollapsed { uid, collapsed } => {
                    self.engine.set_layer_collapsed(uid, collapsed);
                }
                NativeSessionOperation::SetGroupPassThrough { uid, pass_through } => {
                    if self.engine.set_group_pass_through(uid, pass_through) {
                        force_full_upload = true;
                    }
                }
                NativeSessionOperation::UpdateLayerProperties { uid, patch } => {
                    self.engine.update_layer_properties(
                        uid,
                        patch.name,
                        patch.visible,
                        patch.locked,
                        patch.alpha_lock,
                        patch.clipping_mask,
                        patch.opacity,
                        patch.blend_mode,
                        patch.parent_uid,
                        patch.collapsed,
                    );
                }
                NativeSessionOperation::ClearActiveLayer => {
                    self.engine.clear_active_layer();
                }
                NativeSessionOperation::FillActiveLayerOrSelection => {
                    self.engine.fill_active_layer_or_selection();
                }
                NativeSessionOperation::InvertActiveLayerColors => {
                    self.engine.invert_active_layer_colors();
                }
                NativeSessionOperation::FloodFill { x, y, tolerance } => {
                    self.engine.execute_flood_fill(x, y, tolerance);
                }
                NativeSessionOperation::InvertSelection => {
                    self.engine.invert_selection();
                }
                NativeSessionOperation::ExpandSelection { pixels } => {
                    self.engine.expand_selection(pixels);
                }
                NativeSessionOperation::SetSelectionRect { rect } => {
                    self.engine.set_selection_rect(rect);
                }
                NativeSessionOperation::FlattenVisibleLayers => {
                    self.engine.flatten_visible_layers();
                    force_full_upload = true;
                }
                NativeSessionOperation::FlipDocumentPixels { horizontal } => {
                    self.engine.flip_document_pixels(horizontal);
                    force_full_upload = true;
                }
                NativeSessionOperation::RotateDocument180 => {
                    self.engine.rotate_document_180();
                    force_full_upload = true;
                }
                NativeSessionOperation::ResizeCanvasDimensions {
                    new_width,
                    new_height,
                } => {
                    self.engine.resize_canvas_dimensions(new_width, new_height);
                    force_full_upload = true;
                }
                NativeSessionOperation::SetColorSpace { mode } => {
                    self.engine.set_color_space(&mode);
                    force_full_upload = true;
                }
                NativeSessionOperation::SetIccProfile { profile } => {
                    self.engine.set_icc_profile(&profile);
                }
                NativeSessionOperation::SetPressureCalibration {
                    floor,
                    ceiling,
                    gamma,
                } => {
                    self.engine.set_pressure_calibration(floor, ceiling, gamma);
                }
                NativeSessionOperation::SwapPrimarySecondaryColors => {
                    let active = self.engine.context().active_color;
                    let secondary = self.engine.context().secondary_color;
                    self.engine.set_active_color(secondary);
                    self.engine.set_secondary_color(active);
                }
                NativeSessionOperation::TickStrokeCatchup { current_time_ms } => {
                    self.engine.tick_stroke_catchup(current_time_ms);
                }
                NativeSessionOperation::UpdateActivePreset { patch } => {
                    let patch_json = serde_json::to_string(&patch).map_err(|error| {
                        protocol_error("INVALID_PRESET_PATCH", &error.to_string())
                    })?;
                    if !self.engine.update_active_preset_json(&patch_json) {
                        return Err(protocol_error(
                            "INVALID_PRESET_PATCH",
                            "Preset patch does not deserialize into the active BrushPreset.",
                        ));
                    }
                }
            }
        }

        if deferred_recomposite && self.engine.context().active_stroke.is_some() {
            self.engine.flush_pending_recomposite();
        }

        self.last_ack_sequence = request.sequence;
        self.state_revision = self.state_revision.saturating_add(1);
        self.document_generation = self
            .document_generation
            .saturating_add(document_generation_delta);

        let pending_damage = self.engine.consume_pending_damage_rect();
        let dirty = if force_full_upload {
            Some(Rect::new(
                0.0,
                0.0,
                self.engine.context().width as f64,
                self.engine.context().height as f64,
            ))
        } else {
            pending_damage
        };

        let (rect, pixels) = match dirty {
            Some(damage) => {
                let (clipped, bytes) =
                    self.engine.copy_composited_region(damage).ok_or_else(|| {
                        protocol_error(
                            "DIRTY_REGION_COPY_FAILED",
                            "Damage rectangle did not intersect the document.",
                        )
                    })?;
                let bounds = SessionRect {
                    x: clipped.x as u32,
                    y: clipped.y as u32,
                    width: clipped.width as u32,
                    height: clipped.height as u32,
                };
                (Some(bounds), Some(bytes))
            }
            None => (None, None),
        };

        if pixels.is_some() {
            self.render_revision = self.render_revision.saturating_add(1);
        }

        self.encode_frame(rect, pixels, rect.is_some() && force_full_upload)
    }

    pub fn export_document(&self) -> Result<String, String> {
        if !self.engine.context().has_open_document {
            return Err(protocol_error(
                "NO_OPEN_DOCUMENT",
                "Cannot export without an open document.",
            ));
        }
        self.engine.export_lumen_package()
    }

    pub fn read_layer_thumbnail(
        &self,
        request: NativeSessionThumbnailReadRequest,
    ) -> Result<Vec<u8>, String> {
        self.validate_read_guard(&request.guard)?;
        if !self.engine.context().has_open_document {
            return Err(protocol_error("NO_OPEN_DOCUMENT", "Cannot read a thumbnail without an open document."));
        }
        validate_layer_uid(request.layer_uid, "layerUid")?;
        if request.width == 0 || request.height == 0 ||
            request.width > MAX_THUMBNAIL_DIMENSION ||
            request.height > MAX_THUMBNAIL_DIMENSION {
            return Err(protocol_error(
                "INVALID_THUMBNAIL_DIMENSIONS",
                "Thumbnail width and height must be in [1,512].",
            ));
        }
        let expected_bytes = request.width.checked_mul(request.height)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or_else(|| protocol_error("THUMBNAIL_SIZE_OVERFLOW", "Thumbnail byte length overflowed."))?;
        if expected_bytes > MAX_THUMBNAIL_BYTES {
            return Err(protocol_error("THUMBNAIL_TOO_LARGE", "Thumbnail payload exceeds 1 MiB."));
        }

        let pixels = self.engine.get_layer_thumbnail_pixels(
            request.layer_uid,
            request.width,
            request.height,
        );
        if pixels.len() != expected_bytes {
            return Err(protocol_error(
                "THUMBNAIL_LENGTH_MISMATCH",
                "Engine thumbnail result does not match the requested tight RGBA8 dimensions.",
            ));
        }
        self.encode_binary_read(1, request.layer_uid, request.width, request.height, pixels)
    }

    pub fn render_export_buffer(
        &self,
        request: NativeSessionExportBufferRequest,
    ) -> Result<Vec<u8>, String> {
        self.validate_read_guard(&request.guard)?;
        if !self.engine.context().has_open_document {
            return Err(protocol_error("NO_OPEN_DOCUMENT", "Cannot render an export buffer without an open document."));
        }

        let requested_scale = request.scale.unwrap_or(1.0);
        if !requested_scale.is_finite() {
            return Err(protocol_error("INVALID_EXPORT_SCALE", "Export scale must be finite."));
        }
        let scale = requested_scale.clamp(0.25, 4.0);
        let source_width = self.engine.context().width;
        let source_height = self.engine.context().height;
        let width = ((source_width as f64 * scale).round() as usize).max(1);
        let height = ((source_height as f64 * scale).round() as usize).max(1);
        let expected_bytes = width.checked_mul(height)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or_else(|| protocol_error("EXPORT_SIZE_OVERFLOW", "Export buffer byte length overflowed."))?;
        if expected_bytes > MAX_EXPORT_BUFFER_BYTES {
            return Err(protocol_error(
                "EXPORT_BUFFER_TOO_LARGE",
                "Rendered export buffer exceeds the 256 MiB native binary-read limit.",
            ));
        }

        let (rendered_width, rendered_height, pixels) = self.engine.render_export_buffer(
            Some(ExportRenderOptions {
                include_paper: request.include_paper,
                only_active_layer: request.only_active_layer,
                scale: request.scale,
            }),
        );
        if rendered_width != width || rendered_height != height || pixels.len() != expected_bytes {
            return Err(protocol_error(
                "EXPORT_LENGTH_MISMATCH",
                "Engine export result does not match the expected RGBA8 output dimensions.",
            ));
        }
        self.encode_binary_read(2, 0, width, height, pixels)
    }

    fn validate_read_guard(&self, guard: &NativeSessionReadGuard) -> Result<(), String> {
        if guard.protocol_version != NATIVE_SESSION_PROTOCOL_VERSION {
            return Err(protocol_error("READ_PROTOCOL_VERSION_MISMATCH", "Unsupported native binary read protocol version."));
        }
        if guard.session_id != self.session_id {
            return Err(protocol_error("READ_SESSION_ID_MISMATCH", "Binary read belongs to a different native Engine session."));
        }
        if guard.expected_state_revision != self.state_revision ||
            guard.expected_render_revision != self.render_revision ||
            guard.expected_document_generation != self.document_generation {
            return Err(protocol_error(
                "READ_REVISION_MISMATCH",
                "Binary read expected revisions do not match the current native Engine session.",
            ));
        }
        Ok(())
    }

    fn encode_binary_read(
        &self,
        kind: u16,
        layer_uid: u32,
        width: usize,
        height: usize,
        pixels: Vec<u8>,
    ) -> Result<Vec<u8>, String> {
        let session_bytes = self.session_id.as_bytes();
        let session_len = u32::try_from(session_bytes.len())
            .map_err(|_| protocol_error("READ_SESSION_ID_TOO_LARGE", "Session ID is too large for the read envelope."))?;
        let width = u32::try_from(width)
            .map_err(|_| protocol_error("READ_DIMENSION_TOO_LARGE", "Binary read width exceeds u32."))?;
        let height = u32::try_from(height)
            .map_err(|_| protocol_error("READ_DIMENSION_TOO_LARGE", "Binary read height exceeds u32."))?;
        let layer_uid = layer_uid;
        let payload_len = u32::try_from(pixels.len())
            .map_err(|_| protocol_error("READ_PAYLOAD_TOO_LARGE", "Binary read payload exceeds u32."))?;

        let mut response = Vec::with_capacity(
            NATIVE_SESSION_READ_HEADER_BYTES + session_bytes.len() + pixels.len(),
        );
        response.extend_from_slice(b"A4RD");
        response.extend_from_slice(&NATIVE_SESSION_PROTOCOL_VERSION.to_le_bytes());
        response.extend_from_slice(&kind.to_le_bytes());
        response.extend_from_slice(&self.state_revision.to_le_bytes());
        response.extend_from_slice(&self.render_revision.to_le_bytes());
        response.extend_from_slice(&self.document_generation.to_le_bytes());
        response.extend_from_slice(&width.to_le_bytes());
        response.extend_from_slice(&height.to_le_bytes());
        response.extend_from_slice(&layer_uid.to_le_bytes());
        response.extend_from_slice(&payload_len.to_le_bytes());
        response.extend_from_slice(&session_len.to_le_bytes());
        response.extend_from_slice(&[0u8; 12]);
        if response.len() != NATIVE_SESSION_READ_HEADER_BYTES {
            return Err(protocol_error("READ_HEADER_SIZE", "Encoded native binary read header is not 64 bytes."));
        }
        response.extend_from_slice(session_bytes);
        response.extend_from_slice(&pixels);
        Ok(response)
    }

    /// Import tightly packed RGBA8 bytes through Tauri's raw binary IPC body.
    /// Metadata is supplied out-of-band by validated command headers so the
    /// pixel payload is never expanded into a JSON number array.
    pub fn import_raster_rgba_frame(
        &mut self,
        protocol_version: u16,
        session_id: &str,
        sequence: u64,
        expected_state_revision: u64,
        expected_document_generation: u64,
        width: usize,
        height: usize,
        document_name: String,
        rgba_bytes: &[u8],
    ) -> Result<Vec<u8>, String> {
        if protocol_version != NATIVE_SESSION_PROTOCOL_VERSION {
            return Err(protocol_error(
                "PROTOCOL_VERSION_MISMATCH",
                "Unsupported native session protocol version.",
            ));
        }
        if session_id != self.session_id {
            return Err(protocol_error(
                "SESSION_ID_MISMATCH",
                "Raster import belongs to a different native Engine session.",
            ));
        }
        if sequence != self.last_ack_sequence.saturating_add(1) {
            return Err(protocol_error(
                "SEQUENCE_MISMATCH",
                "Raster import sequence must be exactly last acknowledged sequence + 1.",
            ));
        }
        if expected_state_revision != self.state_revision {
            return Err(protocol_error(
                "STALE_STATE_REVISION",
                "Raster import state revision is stale; resynchronize before importing.",
            ));
        }
        if expected_document_generation != self.document_generation {
            return Err(protocol_error(
                "STALE_DOCUMENT_GENERATION",
                "Raster import document generation is stale; resynchronize before importing.",
            ));
        }
        if self.engine.context().active_stroke.is_some() {
            return Err(protocol_error(
                "OPERATION_DURING_STROKE",
                "Raster import is not accepted while a stroke is active.",
            ));
        }
        if !(16..=4096).contains(&width) || !(16..=4096).contains(&height) {
            return Err(protocol_error(
                "INVALID_RASTER_DIMENSIONS",
                "Raster width and height must be in [16,4096].",
            ));
        }
        if document_name.trim().is_empty() || document_name.len() > MAX_RASTER_DOCUMENT_NAME_BYTES {
            return Err(protocol_error(
                "INVALID_RASTER_DOCUMENT_NAME",
                "Raster document name must be non-empty and at most 1024 UTF-8 bytes.",
            ));
        }
        let expected_bytes = width
            .checked_mul(height)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or_else(|| {
                protocol_error("INVALID_RASTER_SIZE", "Raster byte length overflowed.")
            })?;
        if expected_bytes > MAX_RASTER_IMPORT_BYTES || rgba_bytes.len() != expected_bytes {
            return Err(protocol_error(
                "INVALID_RASTER_BYTE_LENGTH",
                "Raster payload must contain exactly width * height * 4 RGBA8 bytes and fit within 64 MiB.",
            ));
        }

        self.engine
            .import_raster_image_rgba(width, height, rgba_bytes, Some(document_name));
        self.last_ack_sequence = sequence;
        self.state_revision = self.state_revision.saturating_add(1);
        self.document_generation = self.document_generation.saturating_add(1);
        self.render_revision = self.render_revision.saturating_add(1);

        let pixels = self.engine.copy_composited_buffer();
        if pixels.len() != expected_bytes {
            return Err(protocol_error(
                "RASTER_IMPORT_ENGINE_SIZE_MISMATCH",
                "Engine raster import did not produce the requested RGBA8 dimensions.",
            ));
        }
        let rect = SessionRect {
            x: 0,
            y: 0,
            width: width as u32,
            height: height as u32,
        };
        self.encode_frame(Some(rect), Some(pixels), true)
    }

    fn validate_request(&self, request: &NativeSessionRequest) -> Result<(), String> {
        if request.protocol_version != NATIVE_SESSION_PROTOCOL_VERSION {
            return Err(protocol_error(
                "PROTOCOL_VERSION_MISMATCH",
                "Unsupported native session protocol version.",
            ));
        }
        if request.session_id != self.session_id {
            return Err(protocol_error(
                "SESSION_ID_MISMATCH",
                "Request belongs to a different native engine session.",
            ));
        }
        if request.sequence != self.last_ack_sequence.saturating_add(1) {
            return Err(protocol_error(
                "SEQUENCE_MISMATCH",
                "Frame sequence must be exactly last acknowledged sequence + 1.",
            ));
        }
        if request.expected_state_revision != self.state_revision {
            return Err(protocol_error(
                "STALE_STATE_REVISION",
                "Client state revision is stale; request a fresh bootstrap frame.",
            ));
        }
        if request.expected_document_generation != self.document_generation {
            return Err(protocol_error(
                "STALE_DOCUMENT_GENERATION",
                "Document generation changed; request a fresh bootstrap frame.",
            ));
        }
        if request.operations.is_empty() || request.operations.len() > NATIVE_SESSION_MAX_OPERATIONS
        {
            return Err(protocol_error(
                "INVALID_OPERATION_COUNT",
                "Frame must contain between 1 and 64 operations.",
            ));
        }

        let mut active_stroke = self.engine.context().active_stroke.is_some();
        let mut has_open_document = self.engine.context().has_open_document;
        let mut active_preset_id = self.engine.context().active_preset_id.clone();
        let mut sample_count = 0usize;
        let mut imports = 0usize;
        let mut document_mutations = 0usize;

        for operation in &request.operations {
            let requires_open_document = matches!(
                operation,
                NativeSessionOperation::SetActiveLayer { .. }
                    | NativeSessionOperation::AddLayer { .. }
                    | NativeSessionOperation::AddGroup { .. }
                    | NativeSessionOperation::DuplicateLayer { .. }
                    | NativeSessionOperation::DeleteLayer { .. }
                    | NativeSessionOperation::ReorderLayer { .. }
                    | NativeSessionOperation::MergeLayerDown { .. }
                    | NativeSessionOperation::FlattenGroup { .. }
                    | NativeSessionOperation::SetLayerParent { .. }
                    | NativeSessionOperation::SetLayerCollapsed { .. }
                    | NativeSessionOperation::SetGroupPassThrough { .. }
                    | NativeSessionOperation::UpdateLayerProperties { .. }
                    | NativeSessionOperation::ClearActiveLayer
                    | NativeSessionOperation::FillActiveLayerOrSelection
                    | NativeSessionOperation::InvertActiveLayerColors
                    | NativeSessionOperation::FloodFill { .. }
                    | NativeSessionOperation::InvertSelection
                    | NativeSessionOperation::ExpandSelection { .. }
                    | NativeSessionOperation::SetSelectionRect { .. }
                    | NativeSessionOperation::FlattenVisibleLayers
                    | NativeSessionOperation::FlipDocumentPixels { .. }
                    | NativeSessionOperation::RotateDocument180
                    | NativeSessionOperation::ResizeCanvasDimensions { .. }
            );
            if requires_open_document && !has_open_document {
                return Err(protocol_error(
                    "NO_OPEN_DOCUMENT",
                    "Layer operations require an open document.",
                ));
            }

            match operation {
                NativeSessionOperation::PointerDown { sample } => {
                    sample.validate()?;
                    sample_count += 1;
                    if active_stroke {
                        return Err(protocol_error(
                            "STROKE_ALREADY_ACTIVE",
                            "pointer_down received while a stroke is already active.",
                        ));
                    }
                    if !has_open_document {
                        return Err(protocol_error(
                            "NO_OPEN_DOCUMENT",
                            "Cannot begin a stroke without an open document.",
                        ));
                    }
                    active_stroke = true;
                }
                NativeSessionOperation::PointerMoveBatch { samples } => {
                    if samples.is_empty() {
                        return Err(protocol_error(
                            "EMPTY_POINTER_BATCH",
                            "pointer_move_batch requires at least one sample.",
                        ));
                    }
                    if !active_stroke {
                        return Err(protocol_error(
                            "NO_ACTIVE_STROKE",
                            "pointer_move_batch received without an active stroke.",
                        ));
                    }
                    for sample in samples {
                        sample.validate()?;
                    }
                    sample_count = sample_count.saturating_add(samples.len());
                }
                NativeSessionOperation::PointerUp | NativeSessionOperation::PointerCancel => {
                    if !active_stroke {
                        return Err(protocol_error(
                            "NO_ACTIVE_STROKE",
                            "Stroke termination received without an active stroke.",
                        ));
                    }
                    active_stroke = false;
                }
                NativeSessionOperation::TickStrokeCatchup { .. } => {
                    if !active_stroke {
                        return Err(protocol_error(
                            "NO_ACTIVE_STROKE",
                            "tick_stroke_catchup requires an active stroke.",
                        ));
                    }
                }
                NativeSessionOperation::Undo
                | NativeSessionOperation::Redo
                | NativeSessionOperation::CreateDocument { .. }
                | NativeSessionOperation::CloseDocument
                | NativeSessionOperation::ImportLumen { .. }
                | NativeSessionOperation::SelectPreset { .. }
                | NativeSessionOperation::SetActiveColor { .. }
                | NativeSessionOperation::SetSecondaryColor { .. }
                | NativeSessionOperation::SetPaperColor { .. }
                | NativeSessionOperation::SetPaperVisible { .. }
                | NativeSessionOperation::SetPaperTexture { .. }
                | NativeSessionOperation::SetSymmetryMode { .. }
                | NativeSessionOperation::SetActiveLayer { .. }
                | NativeSessionOperation::AddLayer { .. }
                | NativeSessionOperation::AddGroup { .. }
                | NativeSessionOperation::DuplicateLayer { .. }
                | NativeSessionOperation::DeleteLayer { .. }
                | NativeSessionOperation::ReorderLayer { .. }
                | NativeSessionOperation::MergeLayerDown { .. }
                | NativeSessionOperation::FlattenGroup { .. }
                | NativeSessionOperation::SetLayerParent { .. }
                | NativeSessionOperation::SetLayerCollapsed { .. }
                | NativeSessionOperation::SetGroupPassThrough { .. }
                | NativeSessionOperation::UpdateLayerProperties { .. }
                | NativeSessionOperation::ClearActiveLayer
                | NativeSessionOperation::FillActiveLayerOrSelection
                | NativeSessionOperation::InvertActiveLayerColors
                | NativeSessionOperation::FloodFill { .. }
                | NativeSessionOperation::InvertSelection
                | NativeSessionOperation::ExpandSelection { .. }
                | NativeSessionOperation::SetSelectionRect { .. }
                | NativeSessionOperation::FlattenVisibleLayers
                | NativeSessionOperation::FlipDocumentPixels { .. }
                | NativeSessionOperation::RotateDocument180
                | NativeSessionOperation::ResizeCanvasDimensions { .. }
                | NativeSessionOperation::SetColorSpace { .. }
                | NativeSessionOperation::SetIccProfile { .. }
                | NativeSessionOperation::SetPressureCalibration { .. }
                | NativeSessionOperation::SwapPrimarySecondaryColors
                | NativeSessionOperation::UpdateActivePreset { .. } => {
                    if active_stroke {
                        return Err(protocol_error(
                            "OPERATION_DURING_STROKE",
                            "Document/state mutations are not accepted while a stroke is active.",
                        ));
                    }
                }
            }

            match operation {
                NativeSessionOperation::CreateDocument { spec } => {
                    spec.validate()?;
                    has_open_document = true;
                    document_mutations += 1;
                }
                NativeSessionOperation::CloseDocument => {
                    has_open_document = false;
                    document_mutations += 1;
                }
                NativeSessionOperation::ImportLumen { json } => {
                    has_open_document = true;
                    document_mutations += 1;
                    imports += 1;
                    if json.is_empty() || json.len() > MAX_IMPORT_JSON_BYTES {
                        return Err(protocol_error(
                            "INVALID_IMPORT_SIZE",
                            "Lumen JSON must be non-empty and at most 64 MiB.",
                        ));
                    }
                }
                NativeSessionOperation::SelectPreset { preset_id } => {
                    if !self
                        .engine
                        .context()
                        .preset_engine
                        .list_presets()
                        .iter()
                        .any(|preset| preset.id == *preset_id)
                    {
                        return Err(protocol_error(
                            "UNKNOWN_PRESET",
                            "Requested preset id is not registered in this Engine.",
                        ));
                    }
                    active_preset_id = preset_id.clone();
                }
                NativeSessionOperation::SetPaperTexture {
                    texture_id,
                    strength,
                } => {
                    if texture_id.trim().is_empty()
                        || !strength.is_finite()
                        || !(0.0..=1.0).contains(strength)
                    {
                        return Err(protocol_error(
                            "INVALID_PAPER_TEXTURE",
                            "Texture id must be non-empty and strength in [0,1].",
                        ));
                    }
                }
                NativeSessionOperation::SetSymmetryMode { mode } => {
                    if !["NONE", "VERTICAL", "HORIZONTAL", "QUAD", "RADIAL_6"]
                        .contains(&mode.as_str())
                    {
                        return Err(protocol_error(
                            "INVALID_SYMMETRY_MODE",
                            "Unsupported symmetry mode.",
                        ));
                    }
                }
                NativeSessionOperation::SetActiveLayer { uid }
                | NativeSessionOperation::DuplicateLayer { uid }
                | NativeSessionOperation::DeleteLayer { uid }
                | NativeSessionOperation::MergeLayerDown { uid }
                | NativeSessionOperation::SetLayerCollapsed { uid, .. }
                | NativeSessionOperation::SetGroupPassThrough { uid, .. } => {
                    validate_layer_uid(*uid, "uid")?;
                }
                NativeSessionOperation::AddLayer { parent_uid, .. }
                | NativeSessionOperation::AddGroup { parent_uid, .. } => {
                    validate_optional_parent_uid(*parent_uid, "parentUid")?;
                }
                NativeSessionOperation::ReorderLayer { uid, direction } => {
                    validate_layer_uid(*uid, "uid")?;
                    if direction != "up" && direction != "down" {
                        return Err(protocol_error(
                            "INVALID_LAYER_DIRECTION",
                            "Layer direction must be up or down.",
                        ));
                    }
                }
                NativeSessionOperation::FlattenGroup { group_uid } => {
                    validate_layer_uid(*group_uid, "groupUid")?;
                }
                NativeSessionOperation::SetLayerParent { uid, parent_uid } => {
                    validate_layer_uid(*uid, "uid")?;
                    validate_optional_parent_uid(*parent_uid, "parentUid")?;
                }
                NativeSessionOperation::UpdateLayerProperties { uid, patch } => {
                    validate_layer_uid(*uid, "uid")?;
                    patch.validate()?;
                }
                NativeSessionOperation::SetSelectionRect { rect } => {
                    validate_selection_rect(*rect)?;
                }
                NativeSessionOperation::ExpandSelection { pixels } => {
                    if !pixels.is_finite() || pixels.abs() > 4096.0 {
                        return Err(protocol_error(
                            "INVALID_SELECTION_EXPANSION",
                            "Selection expansion must be finite and in [-4096,4096].",
                        ));
                    }
                }
                NativeSessionOperation::ResizeCanvasDimensions {
                    new_width,
                    new_height,
                } => {
                    if !(128..=4096).contains(new_width) || !(128..=4096).contains(new_height) {
                        return Err(protocol_error(
                            "INVALID_RESIZE_DIMENSIONS",
                            "Canvas dimensions must be in [128,4096].",
                        ));
                    }
                }
                NativeSessionOperation::SetColorSpace { mode } => {
                    if !["SRGB_ENCODED", "LINEAR_LIGHT"].contains(&mode.as_str()) {
                        return Err(protocol_error(
                            "INVALID_COLOR_SPACE",
                            "Unsupported color space.",
                        ));
                    }
                }
                NativeSessionOperation::SetIccProfile { profile } => {
                    if !["sRGB IEC61966-2.1", "Display P3", "Adobe RGB (1998)"]
                        .contains(&profile.as_str())
                    {
                        return Err(protocol_error(
                            "INVALID_ICC_PROFILE",
                            "Unsupported ICC profile.",
                        ));
                    }
                }
                NativeSessionOperation::SetPressureCalibration {
                    floor,
                    ceiling,
                    gamma,
                } => {
                    if !floor.is_finite()
                        || !(0.0..=0.5).contains(floor)
                        || !ceiling.is_finite()
                        || !(0.1..=1.0).contains(ceiling)
                        || !gamma.is_finite()
                        || !(0.1..=5.0).contains(gamma)
                    {
                        return Err(protocol_error(
                            "INVALID_PRESSURE_CALIBRATION",
                            "Pressure calibration ranges are floor [0,0.5], ceiling [0.1,1], gamma [0.1,5].",
                        ));
                    }
                }
                NativeSessionOperation::TickStrokeCatchup { current_time_ms } => {
                    if !current_time_ms.is_finite() || *current_time_ms < 0.0 {
                        return Err(protocol_error(
                            "INVALID_CATCHUP_TIME",
                            "tick_stroke_catchup time must be finite and non-negative.",
                        ));
                    }
                }
                NativeSessionOperation::UpdateActivePreset { patch } => {
                    validate_preset_patch(patch)?;
                    let current_preset = self
                        .engine
                        .context()
                        .preset_engine
                        .get_preset(&active_preset_id);
                    let mut current = serde_json::to_value(current_preset).map_err(|error| {
                        protocol_error("INVALID_PRESET_PATCH", &error.to_string())
                    })?;
                    let current_object = current.as_object_mut().ok_or_else(|| {
                        protocol_error(
                            "INVALID_PRESET_PATCH",
                            "Active preset must serialize as an object.",
                        )
                    })?;
                    let patch_object = patch.as_object().expect("validated preset object");
                    for (key, value) in patch_object {
                        current_object.insert(key.clone(), value.clone());
                    }
                    let updated_preset = serde_json::from_value::<BrushPreset>(current).map_err(|error| {
                        protocol_error("INVALID_PRESET_PATCH", &error.to_string())
                    })?;
                    updated_preset.validate_material_parameters().map_err(|error| {
                        protocol_error("INVALID_PRESET_PATCH", error)
                    })?;
                }
                _ => {}
            }
        }

        if sample_count > NATIVE_SESSION_MAX_POINTER_SAMPLES {
            return Err(protocol_error(
                "POINTER_BATCH_TOO_LARGE",
                "A frame may contain at most 512 pointer samples.",
            ));
        }
        if imports > 0 && (imports != 1 || request.operations.len() != 1) {
            return Err(protocol_error(
                "IMPORT_MUST_BE_ISOLATED",
                "import_lumen must be the only operation in its frame.",
            ));
        }
        if document_mutations > 1 {
            return Err(protocol_error(
                "MULTIPLE_DOCUMENT_LIFECYCLE_OPERATIONS",
                "A frame may contain at most one create/close/import document operation.",
            ));
        }
        Ok(())
    }

    fn snapshot(&self) -> NativeEngineSnapshot {
        let ctx = self.engine.context();
        NativeEngineSnapshot {
            contract_version: "1.3.0".to_string(),
            protocol_version: NATIVE_SESSION_PROTOCOL_VERSION,
            session_id: self.session_id.clone(),
            state_revision: self.state_revision,
            render_revision: self.render_revision,
            document_generation: self.document_generation,
            has_open_document: ctx.has_open_document,
            document_name: ctx.document_name.clone(),
            dpi: ctx.dpi,
            canvas_width: ctx.width,
            canvas_height: ctx.height,
            active_preset_id: ctx.active_preset_id.clone(),
            active_preset: ctx.preset_engine.get_preset(&ctx.active_preset_id),
            presets: ctx.preset_engine.list_presets(),
            textures: AladynPaintingEngineFacade::get_builtin_textures(),
            active_color: ctx.active_color,
            secondary_color: ctx.secondary_color,
            active_hsv: ctx.active_hsv,
            gamut_warning: ColorEngine::check_gamut_warning(ctx.active_color, ctx.icc_profile),
            color_space: ctx.color_space.as_str().to_string(),
            icc_profile: ctx.icc_profile.as_str().to_string(),
            symmetry_mode: ctx.symmetry_mode.as_str().to_string(),
            layers: self.engine.get_layers_metadata(),
            active_stroke_tip_pos: self.engine.get_active_stroke_tip_pos(),
            active_layer_uid: ctx.layer_stack.active_layer_uid(),
            paper_color: ctx.layer_stack.paper_color(),
            paper_visible: ctx.layer_stack.paper_visible(),
            paper_texture_id: ctx.layer_stack.paper_texture_id().to_string(),
            paper_texture_strength: ctx.layer_stack.paper_texture_strength(),
            can_undo: ctx.history.can_undo(),
            can_redo: ctx.history.can_redo(),
            undo_count: ctx.history.undo_count(),
            redo_count: ctx.history.redo_count(),
            selection_rect: ctx.selection.active_rect(),
            selection_inverted: ctx.selection.is_inverted(),
            active_tiles: self.engine.get_all_active_tiles(),
            pressure_calibration: self.engine.get_pressure_calibration(),
            telemetry: self.engine.get_telemetry_snapshot(),
        }
    }

    fn encode_frame(
        &self,
        rect: Option<SessionRect>,
        pixels: Option<Vec<u8>>,
        full_canvas: bool,
    ) -> Result<Vec<u8>, String> {
        let snapshot = serde_json::to_vec(&self.snapshot())
            .map_err(|error| protocol_error("SNAPSHOT_SERIALIZATION_FAILED", &error.to_string()))?;
        let pixel_bytes = pixels.unwrap_or_default();
        let has_pixels = rect.is_some();
        let context = self.engine.context();

        let mut flags = FLAG_HAS_SNAPSHOT;
        if has_pixels {
            flags |= FLAG_HAS_PIXEL_PAYLOAD;
        }
        if full_canvas {
            flags |= FLAG_FULL_CANVAS;
        }
        if context.has_open_document {
            flags |= FLAG_DOCUMENT_OPEN;
        }
        if context.active_stroke.is_some() {
            flags |= FLAG_STROKE_ACTIVE;
        }

        let bounds = rect.unwrap_or(SessionRect {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        });
        let snapshot_len = u32::try_from(snapshot.len()).map_err(|_| {
            protocol_error(
                "SNAPSHOT_TOO_LARGE",
                "Snapshot exceeds the binary protocol length field.",
            )
        })?;
        let pixel_len = u32::try_from(pixel_bytes.len()).map_err(|_| {
            protocol_error(
                "PIXEL_PAYLOAD_TOO_LARGE",
                "Pixel payload exceeds the binary protocol length field.",
            )
        })?;

        let mut response = Vec::with_capacity(
            NATIVE_SESSION_FRAME_HEADER_BYTES + snapshot.len() + pixel_bytes.len(),
        );
        response.extend_from_slice(b"A4FR");
        response.extend_from_slice(&NATIVE_SESSION_PROTOCOL_VERSION.to_le_bytes());
        response.extend_from_slice(&flags.to_le_bytes());
        response.extend_from_slice(&self.last_ack_sequence.to_le_bytes());
        response.extend_from_slice(&self.state_revision.to_le_bytes());
        response.extend_from_slice(&self.render_revision.to_le_bytes());
        response.extend_from_slice(&bounds.x.to_le_bytes());
        response.extend_from_slice(&bounds.y.to_le_bytes());
        response.extend_from_slice(&bounds.width.to_le_bytes());
        response.extend_from_slice(&bounds.height.to_le_bytes());
        response.extend_from_slice(&(context.width as u32).to_le_bytes());
        response.extend_from_slice(&(context.height as u32).to_le_bytes());
        response.extend_from_slice(&snapshot_len.to_le_bytes());
        response.extend_from_slice(&pixel_len.to_le_bytes());

        if response.len() != NATIVE_SESSION_FRAME_HEADER_BYTES {
            return Err(protocol_error(
                "FRAME_HEADER_SIZE",
                "Encoded native frame header is not 64 bytes.",
            ));
        }
        response.extend_from_slice(&snapshot);
        response.extend_from_slice(&pixel_bytes);
        Ok(response)
    }

    #[cfg(test)]
    fn session_id(&self) -> &str {
        &self.session_id
    }

    #[cfg(test)]
    fn state_revision(&self) -> u64 {
        self.state_revision
    }

    #[cfg(test)]
    fn last_ack_sequence(&self) -> u64 {
        self.last_ack_sequence
    }
}

impl Default for NativeEngineSession {
    fn default() -> Self {
        Self::new()
    }
}

fn create_session_id() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let sequence = SESSION_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{}-{:032x}-{}", std::process::id(), now, sequence)
}

fn protocol_error(code: &str, message: &str) -> String {
    format!("NATIVE_SESSION|{}|{}", code, message)
}

fn validate_layer_uid(uid: u32, field: &str) -> Result<(), String> {
    if uid == 0 {
        return Err(protocol_error(
            "INVALID_LAYER_UID",
            &format!("{field} must be a positive u32."),
        ));
    }
    Ok(())
}

fn validate_optional_parent_uid(uid: Option<u32>, field: &str) -> Result<(), String> {
    if let Some(uid) = uid {
        validate_layer_uid(uid, field)?;
    }
    Ok(())
}

fn validate_selection_rect(rect: Option<Rect>) -> Result<(), String> {
    if let Some(rect) = rect {
        if !rect.x.is_finite()
            || !rect.y.is_finite()
            || !rect.width.is_finite()
            || !rect.height.is_finite()
            || rect.width < 0.0
            || rect.height < 0.0
        {
            return Err(protocol_error(
                "INVALID_SELECTION_RECT",
                "Selection rectangle coordinates must be finite and dimensions non-negative.",
            ));
        }
    }
    Ok(())
}

fn validate_preset_numeric_range(
    value: &serde_json::Value,
    field: &str,
    label: &str,
    minimum: f64,
    maximum: f64,
) -> Result<(), String> {
    if let Some(raw) = value.get(field) {
        let number = raw.as_f64().ok_or_else(|| {
            protocol_error(
                "INVALID_PRESET_PATCH",
                &format!("{label}.{field} must be a finite number in [{minimum},{maximum}]."),
            )
        })?;
        if !number.is_finite() || !(minimum..=maximum).contains(&number) {
            return Err(protocol_error(
                "INVALID_PRESET_PATCH",
                &format!("{label}.{field} must be a finite number in [{minimum},{maximum}]."),
            ));
        }
    }
    Ok(())
}

fn validate_preset_material_block(
    patch: &serde_json::Value,
    field: &str,
    allowed: &[&str],
    ranges: &[(&str, f64, f64)],
    boolean_fields: &[&str],
) -> Result<(), String> {
    let Some(value) = patch.get(field) else {
        return Ok(());
    };
    if value.is_null() {
        return Ok(());
    }
    let object = value.as_object().ok_or_else(|| {
        protocol_error(
            "INVALID_PRESET_PATCH",
            &format!("{field} must be an object or null."),
        )
    })?;
    if let Some(key) = object.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(protocol_error(
            "INVALID_PRESET_PATCH",
            &format!("{field} contains unsupported property {key}."),
        ));
    }
    for (name, minimum, maximum) in ranges {
        validate_preset_numeric_range(value, name, field, *minimum, *maximum)?;
    }
    for name in boolean_fields {
        if let Some(raw) = value.get(*name) {
            if !raw.is_boolean() {
                return Err(protocol_error(
                    "INVALID_PRESET_PATCH",
                    &format!("{field}.{name} must be boolean."),
                ));
            }
        }
    }
    Ok(())
}

fn validate_preset_patch(patch: &serde_json::Value) -> Result<(), String> {
    let object = patch.as_object().ok_or_else(|| {
        protocol_error(
            "INVALID_PRESET_PATCH",
            "Preset patch must be a JSON object.",
        )
    })?;
    if object.is_empty() {
        return Err(protocol_error(
            "INVALID_PRESET_PATCH",
            "Preset patch must contain at least one property.",
        ));
    }
    const ALLOWED: &[&str] = &[
        "id",
        "nameKey",
        "defaultName",
        "category",
        "engineType",
        "tipShapeId",
        "sizePx",
        "minSizeRatio",
        "minOpacityRatio",
        "opacity",
        "flow",
        "hardness",
        "spacingRatio",
        "stabilizer",
        "stabilizerEnabled",
        "roundness",
        "angleDeg",
        "followTrajectory",
        "pressureSize",
        "pressureOpacity",
        "textureId",
        "textureStrength",
        "wetMix",
        "isEraser",
        "pressureSizeCurve",
        "pressureFlowCurve",
        "velocitySizeCurve",
        "minVelocitySizeRatio",
        "velocityToFlow",
        "scatterCount",
        "scatterRadius",
        "endTaperMode",
        "endTaperLength",
        "pencilParams",
        "markerParams",
        "watercolorParams",
        "oilParams",
        "smudgeParams",
        "blurParams",
    ];
    if let Some(key) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
        return Err(protocol_error(
            "INVALID_PRESET_PATCH",
            &format!("Preset patch contains unsupported property {key}."),
        ));
    }

    validate_preset_numeric_range(patch, "minVelocitySizeRatio", "preset", 0.0, 1.0)?;
    validate_preset_numeric_range(patch, "textureStrength", "preset", 0.0, 1.0)?;
    validate_preset_material_block(
        patch,
        "pencilParams",
        &["graphiteHardness", "tiltShadingEnabled"],
        &[("graphiteHardness", 0.0, 1.0)],
        &["tiltShadingEnabled"],
    )?;
    validate_preset_material_block(
        patch,
        "markerParams",
        &["solventWetness", "edgeDarkening"],
        &[("solventWetness", 0.0, 1.0), ("edgeDarkening", 0.0, 1.0)],
        &[],
    )?;
    validate_preset_material_block(
        patch,
        "watercolorParams",
        &["waterLevel", "pigmentBleed", "fringeIntensity", "granulation"],
        &[
            ("waterLevel", 0.0, 1.0),
            ("pigmentBleed", 0.0, 1.0),
            ("fringeIntensity", 0.0, 1.0),
            ("granulation", 0.0, 1.0),
        ],
        &[],
    )?;
    validate_preset_material_block(
        patch,
        "oilParams",
        &[
            "impastoDepth",
            "bristleGrooves",
            "specularBrilliance",
            "viscosity",
            "paintDepletion",
        ],
        &[
            ("impastoDepth", 0.0, 1.0),
            ("bristleGrooves", 0.0, 1.0),
            ("specularBrilliance", 0.0, 1.0),
            ("viscosity", 0.0, 1.0),
            ("paintDepletion", 0.0, 1.0),
        ],
        &[],
    )?;
    validate_preset_material_block(
        patch,
        "smudgeParams",
        &["mixRatio", "colorPickup", "smudgeStretch"],
        &[
            ("mixRatio", 0.0, 1.0),
            ("colorPickup", 0.0, 1.0),
            ("smudgeStretch", 0.0, 1.0),
        ],
        &[],
    )?;
    validate_preset_material_block(
        patch,
        "blurParams",
        &["blurRadius", "blurStrength"],
        &[("blurRadius", 1.0, 5.0), ("blurStrength", 0.0, 1.0)],
        &[],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(
        session: &NativeEngineSession,
        sequence: u64,
        operations: Vec<NativeSessionOperation>,
    ) -> NativeSessionRequest {
        NativeSessionRequest {
            protocol_version: NATIVE_SESSION_PROTOCOL_VERSION,
            session_id: session.session_id().to_string(),
            sequence,
            expected_state_revision: session.state_revision(),
            expected_document_generation: 0,
            operations,
        }
    }

    fn wire_sample(x: f64, y: f64, timestamp_ms: f64) -> NativePointerSample {
        NativePointerSample {
            x,
            y,
            pressure: 0.7,
            tilt_x: 0.0,
            tilt_y: 0.0,
            timestamp_ms,
        }
    }

    fn read_u32(bytes: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("four bytes"))
    }

    fn read_u64(bytes: &[u8], offset: usize) -> u64 {
        u64::from_le_bytes(bytes[offset..offset + 8].try_into().expect("eight bytes"))
    }

    fn snapshot_value(frame: &[u8]) -> serde_json::Value {
        let snapshot_len = read_u32(frame, 56) as usize;
        serde_json::from_slice(
            &frame[NATIVE_SESSION_FRAME_HEADER_BYTES
                ..NATIVE_SESSION_FRAME_HEADER_BYTES + snapshot_len],
        )
        .expect("frame snapshot must be valid JSON")
    }

    fn current_request(
        session: &NativeEngineSession,
        sequence: u64,
        operations: Vec<NativeSessionOperation>,
    ) -> NativeSessionRequest {
        NativeSessionRequest {
            protocol_version: NATIVE_SESSION_PROTOCOL_VERSION,
            session_id: session.session_id().to_string(),
            sequence,
            expected_state_revision: session.state_revision(),
            expected_document_generation: session.document_generation,
            operations,
        }
    }

    #[test]
    fn layer_operations_deserialize_the_camel_case_ipc_contract() {
        let pass_through: NativeSessionOperation = serde_json::from_value(serde_json::json!({
            "kind": "set_group_pass_through",
            "uid": 7,
            "passThrough": true
        }))
        .expect("passThrough must deserialize from camelCase");
        assert!(matches!(
            pass_through,
            NativeSessionOperation::SetGroupPassThrough {
                uid: 7,
                pass_through: true
            }
        ));

        let parent: NativeSessionOperation = serde_json::from_value(serde_json::json!({
            "kind": "set_layer_parent",
            "uid": 9,
            "parentUid": null
        }))
        .expect("parentUid null must deserialize as root");
        assert!(matches!(
            parent,
            NativeSessionOperation::SetLayerParent {
                uid: 9,
                parent_uid: None
            }
        ));

        let patch: NativeSessionOperation = serde_json::from_value(serde_json::json!({
            "kind": "update_layer_properties",
            "uid": 9,
            "patch": {
                "alphaLock": true,
                "clippingMask": false,
                "blendMode": "MULTIPLY",
                "opacity": 0.5
            }
        }))
        .expect("layer property patch must deserialize from camelCase");
        match patch {
            NativeSessionOperation::UpdateLayerProperties { uid, patch } => {
                assert_eq!(uid, 9);
                assert_eq!(patch.alpha_lock, Some(true));
                assert_eq!(patch.clipping_mask, Some(false));
                assert_eq!(patch.blend_mode.as_deref(), Some("MULTIPLY"));
                assert_eq!(patch.opacity, Some(0.5));
            }
            _ => panic!("expected update_layer_properties operation"),
        }

        let unknown_patch_field =
            serde_json::from_value::<NativeSessionOperation>(serde_json::json!({
                "kind": "update_layer_properties",
                "uid": 9,
                "patch": { "opacity": 0.5, "unexpected": true }
            }));
        assert!(unknown_patch_field.is_err());

        let resize: NativeSessionOperation = serde_json::from_value(serde_json::json!({
            "kind": "resize_canvas_dimensions",
            "newWidth": 256,
            "newHeight": 192
        }))
        .expect("resize dimensions must deserialize from camelCase");
        assert!(matches!(
            resize,
            NativeSessionOperation::ResizeCanvasDimensions {
                new_width: 256,
                new_height: 192
            }
        ));

        let selection: NativeSessionOperation = serde_json::from_value(serde_json::json!({
            "kind": "set_selection_rect",
            "rect": null
        }))
        .expect("null selection rectangle must clear selection");
        assert!(matches!(
            selection,
            NativeSessionOperation::SetSelectionRect { rect: None }
        ));

        let catchup: NativeSessionOperation = serde_json::from_value(serde_json::json!({
            "kind": "tick_stroke_catchup",
            "currentTimeMs": 123.5
        }))
        .expect("catchup time must deserialize from camelCase");
        assert!(matches!(
            catchup,
            NativeSessionOperation::TickStrokeCatchup { current_time_ms }
                if current_time_ms == 123.5
        ));

        let preset: NativeSessionOperation = serde_json::from_value(serde_json::json!({
            "kind": "update_active_preset",
            "patch": { "sizePx": 28.0 }
        }))
        .expect("preset patch must deserialize as JSON object");
        assert!(matches!(
            preset,
            NativeSessionOperation::UpdateActivePreset { patch }
                if patch["sizePx"] == 28.0
        ));
    }

    #[test]
    fn velocity_size_minimum_patch_is_accepted_after_enabling_an_inverted_curve() {
        let mut session = NativeEngineSession::new();
        let enabled_curve = NativeSessionOperation::UpdateActivePreset {
            patch: serde_json::json!({
                "velocitySizeCurve": {
                    "p1": { "x": 0.33, "y": 0.33 },
                    "p2": { "x": 0.66, "y": 0.66 },
                    "enabled": true,
                    "inverted": true
                }
            }),
        };

        let curve_frame = session
            .execute_frame(current_request(&session, 1, vec![enabled_curve]))
            .expect("native protocol must accept an enabled inverted velocity curve");
        let curve_snapshot = snapshot_value(&curve_frame);
        assert_eq!(
            curve_snapshot["activePreset"]["velocitySizeCurve"]["enabled"],
            true,
        );
        assert_eq!(
            curve_snapshot["activePreset"]["velocitySizeCurve"]["inverted"],
            true,
        );

        let floor_frame = session
            .execute_frame(current_request(
                &session,
                2,
                vec![NativeSessionOperation::UpdateActivePreset {
                    patch: serde_json::json!({ "minVelocitySizeRatio": 0.3 }),
                }],
            ))
            .expect("native protocol must accept the velocity size floor");
        let floor_snapshot = snapshot_value(&floor_frame);
        assert_eq!(floor_snapshot["activePreset"]["minVelocitySizeRatio"], 0.3);
        assert_eq!(
            floor_snapshot["activePreset"]["velocitySizeCurve"]["inverted"],
            true,
            "updating the floor must preserve the accepted curve",
        );
    }

    #[test]
    fn native_preset_patch_validates_nested_material_contracts() {
        let valid = serde_json::json!({
            "textureStrength": 0.0,
            "pencilParams": { "graphiteHardness": 0.0, "tiltShadingEnabled": false },
            "markerParams": { "solventWetness": 1.0, "edgeDarkening": 0.0 },
            "watercolorParams": {
                "waterLevel": 1.0,
                "pigmentBleed": 0.0,
                "fringeIntensity": 0.0,
                "granulation": 1.0
            },
            "oilParams": {
                "impastoDepth": 0.0,
                "bristleGrooves": 1.0,
                "specularBrilliance": 0.0,
                "viscosity": 1.0,
                "paintDepletion": 0.0
            },
            "smudgeParams": { "mixRatio": 0.0, "colorPickup": 0.0, "smudgeStretch": 1.0 },
            "blurParams": { "blurRadius": 5.0, "blurStrength": 0.0 }
        });
        assert!(validate_preset_patch(&valid).is_ok());

        let invalid_patches = [
            serde_json::json!({ "watercolorParams": { "pigmentBleed": -0.01 } }),
            serde_json::json!({ "oilParams": { "viscosity": 1.01 } }),
            serde_json::json!({ "smudgeParams": { "mixRatio": "high" } }),
            serde_json::json!({ "blurParams": { "blurRadius": 5.01 } }),
            serde_json::json!({ "markerParams": { "solventWetness": 0.5, "mystery": true } }),
            serde_json::json!({ "pencilParams": { "tiltShadingEnabled": 1 } }),
        ];
        for patch in invalid_patches {
            assert!(
                validate_preset_patch(&patch).is_err(),
                "invalid material patch was accepted: {patch}",
            );
        }
    }

    #[test]
    fn bootstrap_emits_a_versioned_full_canvas_frame_and_snapshot() {
        let session = NativeEngineSession::new();
        let frame = session.bootstrap_frame().expect("bootstrap must encode");

        assert_eq!(&frame[0..4], b"A4FR");
        assert_eq!(
            u16::from_le_bytes([frame[4], frame[5]]),
            NATIVE_SESSION_PROTOCOL_VERSION
        );
        let flags = u16::from_le_bytes([frame[6], frame[7]]);
        assert_ne!(flags & FLAG_HAS_SNAPSHOT, 0);
        assert_ne!(flags & FLAG_HAS_PIXEL_PAYLOAD, 0);
        assert_ne!(flags & FLAG_FULL_CANVAS, 0);
        assert_eq!(read_u64(&frame, 8), 0);
        assert_eq!(read_u64(&frame, 16), 0);
        assert_eq!(read_u64(&frame, 24), 0);
        assert_eq!(read_u32(&frame, 32), 0);
        assert_eq!(read_u32(&frame, 36), 0);
        assert_eq!(read_u32(&frame, 40), 1024);
        assert_eq!(read_u32(&frame, 44), 768);
        assert_eq!(read_u32(&frame, 48), 1024);
        assert_eq!(read_u32(&frame, 52), 768);
        let snapshot_len = read_u32(&frame, 56) as usize;
        let pixel_len = read_u32(&frame, 60) as usize;
        assert_eq!(pixel_len, 1024 * 768 * 4);
        assert_eq!(
            frame.len(),
            NATIVE_SESSION_FRAME_HEADER_BYTES + snapshot_len + pixel_len
        );
        let snapshot: serde_json::Value = serde_json::from_slice(
            &frame[NATIVE_SESSION_FRAME_HEADER_BYTES
                ..NATIVE_SESSION_FRAME_HEADER_BYTES + snapshot_len],
        )
        .expect("snapshot must deserialize");
        assert_eq!(snapshot["protocolVersion"], NATIVE_SESSION_PROTOCOL_VERSION);
        assert_eq!(snapshot["sessionId"], session.session_id());
        assert_eq!(snapshot["hasOpenDocument"], false);
    }

    #[test]
    fn frame_applies_create_stroke_and_up_as_one_ordered_revision() {
        let mut session = NativeEngineSession::new();
        let operations = vec![
            NativeSessionOperation::CreateDocument {
                spec: NativeCreateDocumentSpec {
                    name: Some("Native session contract test".to_string()),
                    width: 128,
                    height: 128,
                    dpi: Some(300.0),
                    paper_color: None,
                    paper_visible: Some(true),
                    paper_texture_id: None,
                    paper_texture_strength: None,
                    color_space: None,
                    icc_profile: None,
                    seed_starter_artwork: Some(false),
                },
            },
            NativeSessionOperation::SelectPreset {
                preset_id: "g-pen-ink".to_string(),
            },
            NativeSessionOperation::SetActiveColor {
                color: ColorRGBA::new(217, 83, 79, 255),
            },
            NativeSessionOperation::PointerDown {
                sample: wire_sample(42.0, 44.0, 0.0),
            },
            NativeSessionOperation::PointerMoveBatch {
                samples: vec![wire_sample(44.0, 45.0, 8.0), wire_sample(46.0, 46.0, 16.0)],
            },
            NativeSessionOperation::PointerUp,
        ];
        let frame = session
            .execute_frame(request(&session, 1, operations))
            .expect("valid ordered frame must execute");

        assert_eq!(read_u64(&frame, 8), 1);
        assert_eq!(read_u64(&frame, 16), 1);
        assert_eq!(read_u64(&frame, 24), 1);
        let flags = u16::from_le_bytes([frame[6], frame[7]]);
        assert_ne!(flags & FLAG_HAS_PIXEL_PAYLOAD, 0);
        assert_ne!(flags & FLAG_FULL_CANVAS, 0);
        let snapshot_len = read_u32(&frame, 56) as usize;
        let pixel_len = read_u32(&frame, 60) as usize;
        let snapshot: serde_json::Value = serde_json::from_slice(
            &frame[NATIVE_SESSION_FRAME_HEADER_BYTES
                ..NATIVE_SESSION_FRAME_HEADER_BYTES + snapshot_len],
        )
        .expect("snapshot must deserialize");
        assert_eq!(snapshot["documentGeneration"], 1);
        assert_eq!(snapshot["hasOpenDocument"], true);
        assert_eq!(snapshot["canvasWidth"], 128);
        assert_eq!(snapshot["canvasHeight"], 128);
        assert_eq!(
            snapshot["telemetry"]["canvasPixelHash"]
                .as_str()
                .unwrap()
                .len(),
            8
        );
        assert_eq!(pixel_len, 128 * 128 * 4);
        assert_eq!(session.last_ack_sequence(), 1);
        assert_eq!(session.state_revision(), 1);
    }

    #[test]
    fn raster_import_raw_frames_are_revisioned_full_canvas_and_validate_exact_rgba_bytes() {
        let mut session = NativeEngineSession::new();
        let pixels = (0..16 * 16)
            .flat_map(|_| [20u8, 40u8, 60u8, 255u8])
            .collect::<Vec<_>>();
        let session_id = session.session_id().to_string();
        let frame = session
            .import_raster_rgba_frame(
                NATIVE_SESSION_PROTOCOL_VERSION,
                &session_id,
                1,
                0,
                0,
                16,
                16,
                "foto-óleo.png".to_string(),
                &pixels,
            )
            .expect("raw raster import must execute");

        let flags = u16::from_le_bytes([frame[6], frame[7]]);
        assert_ne!(flags & FLAG_FULL_CANVAS, 0);
        assert_ne!(flags & FLAG_DOCUMENT_OPEN, 0);
        assert_eq!(read_u64(&frame, 8), 1);
        assert_eq!(read_u64(&frame, 16), 1);
        assert_eq!(read_u64(&frame, 24), 1);
        assert_eq!(read_u32(&frame, 32), 0);
        assert_eq!(read_u32(&frame, 36), 0);
        assert_eq!(read_u32(&frame, 40), 16);
        assert_eq!(read_u32(&frame, 44), 16);
        assert_eq!(read_u32(&frame, 48), 16);
        assert_eq!(read_u32(&frame, 52), 16);
        assert_eq!(read_u32(&frame, 60) as usize, pixels.len());

        let snapshot = snapshot_value(&frame);
        assert_eq!(snapshot["protocolVersion"], NATIVE_SESSION_PROTOCOL_VERSION);
        assert_eq!(snapshot["sessionId"], session_id);
        assert_eq!(snapshot["documentName"], "foto-óleo.png");
        assert_eq!(snapshot["canvasWidth"], 16);
        assert_eq!(snapshot["canvasHeight"], 16);
        assert_eq!(snapshot["documentGeneration"], 1);
        assert_eq!(snapshot["stateRevision"], 1);
        assert_eq!(snapshot["renderRevision"], 1);
        assert_eq!(snapshot["canUndo"], false);
        assert_eq!(snapshot["undoCount"], 0);

        let snapshot_len = read_u32(&frame, 56) as usize;
        let pixel_start = NATIVE_SESSION_FRAME_HEADER_BYTES + snapshot_len;
        assert_eq!(&frame[pixel_start..], pixels.as_slice());

        let bad_length = session
            .import_raster_rgba_frame(
                NATIVE_SESSION_PROTOCOL_VERSION,
                &session_id,
                2,
                1,
                1,
                16,
                16,
                "invalid.png".to_string(),
                &[0u8; 12],
            )
            .expect_err("truncated pixel payload must be rejected");
        assert!(bad_length.contains("INVALID_RASTER_BYTE_LENGTH"));
        assert_eq!(session.last_ack_sequence(), 1);
        assert_eq!(session.state_revision(), 1);
        assert_eq!(session.document_generation, 1);

        let bad_version = session
            .import_raster_rgba_frame(
                1,
                &session_id,
                2,
                1,
                1,
                16,
                16,
                "legacy.png".to_string(),
                &pixels,
            )
            .expect_err("protocol v1 raster import must be rejected");
        assert!(bad_version.contains("PROTOCOL_VERSION_MISMATCH"));

        let stale_session = session
            .import_raster_rgba_frame(
                NATIVE_SESSION_PROTOCOL_VERSION,
                "another-session",
                2,
                1,
                1,
                16,
                16,
                "stale.png".to_string(),
                &pixels,
            )
            .expect_err("raster import must be bound to one session id");
        assert!(stale_session.contains("SESSION_ID_MISMATCH"));

        session
            .execute_frame(current_request(
                &session,
                2,
                vec![NativeSessionOperation::PointerDown {
                    sample: wire_sample(4.0, 4.0, 0.5),
                }],
            ))
            .expect("stroke must start");
        let during_stroke = session
            .import_raster_rgba_frame(
                NATIVE_SESSION_PROTOCOL_VERSION,
                &session_id,
                3,
                2,
                1,
                16,
                16,
                "during-stroke.png".to_string(),
                &pixels,
            )
            .expect_err("raster import must be rejected during active stroke");
        assert!(during_stroke.contains("OPERATION_DURING_STROKE"));
        assert_eq!(session.last_ack_sequence(), 2);
        assert_eq!(session.state_revision(), 2);
    }

    #[test]
    fn layer_group_operations_use_the_canonical_facade_without_synthetic_undo() {
        let mut session = NativeEngineSession::new();
        let create = NativeSessionOperation::CreateDocument {
            spec: NativeCreateDocumentSpec {
                name: Some("Layer protocol v2".to_string()),
                width: 128,
                height: 128,
                dpi: Some(300.0),
                paper_color: None,
                paper_visible: Some(false),
                paper_texture_id: None,
                paper_texture_strength: None,
                color_space: None,
                icc_profile: None,
                seed_starter_artwork: Some(false),
            },
        };
        session
            .execute_frame(request(&session, 1, vec![create]))
            .expect("document creation must execute");

        let group_frame = session
            .execute_frame(current_request(
                &session,
                2,
                vec![NativeSessionOperation::AddGroup {
                    name: Some("Folder".to_string()),
                    parent_uid: None,
                }],
            ))
            .expect("native group creation must execute");
        let group_snapshot = snapshot_value(&group_frame);
        let group_uid = group_snapshot["layers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|layer| layer["nodeType"] == "group")
            .and_then(|layer| layer["uid"].as_u64())
            .expect("group metadata must be present") as u32;
        assert_eq!(group_snapshot["undoCount"], 0);
        assert_eq!(group_snapshot["canUndo"], false);
        assert_eq!(read_u64(&group_frame, 8), 2);
        assert_ne!(
            u16::from_le_bytes([group_frame[6], group_frame[7]]) & FLAG_FULL_CANVAS,
            0
        );

        let layer_frame = session
            .execute_frame(current_request(
                &session,
                3,
                vec![NativeSessionOperation::AddLayer {
                    name: Some("Pencil".to_string()),
                    parent_uid: Some(group_uid),
                }],
            ))
            .expect("native layer creation must execute");
        let layer_snapshot = snapshot_value(&layer_frame);
        let child_uid = layer_snapshot["layers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|layer| layer["parentUid"].as_u64() == Some(group_uid as u64))
            .and_then(|layer| layer["uid"].as_u64())
            .expect("child layer metadata must be present") as u32;
        assert_eq!(layer_snapshot["undoCount"], 0);
        assert_eq!(layer_snapshot["documentGeneration"], 1);

        let update_frame = session
            .execute_frame(current_request(
                &session,
                4,
                vec![
                    NativeSessionOperation::SetActiveLayer { uid: child_uid },
                    NativeSessionOperation::SetLayerCollapsed {
                        uid: group_uid,
                        collapsed: true,
                    },
                    NativeSessionOperation::SetGroupPassThrough {
                        uid: group_uid,
                        pass_through: true,
                    },
                    NativeSessionOperation::UpdateLayerProperties {
                        uid: child_uid,
                        patch: NativeLayerPropertiesPatch {
                            name: Some("Ink".to_string()),
                            visible: Some(true),
                            locked: Some(true),
                            alpha_lock: Some(true),
                            clipping_mask: Some(false),
                            opacity: Some(0.75),
                            blend_mode: Some("MULTIPLY".to_string()),
                            parent_uid: None,
                            collapsed: Some(true),
                        },
                    },
                    NativeSessionOperation::SetLayerParent {
                        uid: child_uid,
                        parent_uid: None,
                    },
                    NativeSessionOperation::ReorderLayer {
                        uid: child_uid,
                        direction: "down".to_string(),
                    },
                ],
            ))
            .expect("layer state mutations must execute in order");
        let updated = snapshot_value(&update_frame);
        let child = updated["layers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|layer| layer["uid"].as_u64() == Some(child_uid as u64))
            .expect("updated child layer must be present");
        let group = updated["layers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|layer| layer["uid"].as_u64() == Some(group_uid as u64))
            .expect("updated group must be present");
        assert_eq!(updated["activeLayerUid"], child_uid);
        assert_eq!(child["name"], "Ink");
        assert_eq!(child["visible"], true);
        assert_eq!(child["locked"], true);
        assert_eq!(child["alphaLock"], true);
        assert_eq!(child["opacity"], 0.75);
        assert_eq!(child["blendMode"], "MULTIPLY");
        assert_eq!(child["parentUid"], serde_json::Value::Null);
        assert_eq!(child["collapsed"], true);
        assert_eq!(group["collapsed"], true);
        assert_eq!(group["passThrough"], true);
        assert_eq!(group["blendMode"], "PASS_THROUGH");
        assert_eq!(updated["undoCount"], 0);
        assert_eq!(updated["documentGeneration"], 1);

        let duplicate_frame = session
            .execute_frame(current_request(
                &session,
                5,
                vec![NativeSessionOperation::DuplicateLayer { uid: child_uid }],
            ))
            .expect("layer duplication must execute");
        let duplicated_snapshot = snapshot_value(&duplicate_frame);
        let duplicate_uid = duplicated_snapshot["layers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|layer| layer["name"] == "Ink Copy")
            .and_then(|layer| layer["uid"].as_u64())
            .expect("duplicated layer must be present") as u32;
        assert_eq!(duplicated_snapshot["undoCount"], 0);

        let merge_frame = session
            .execute_frame(current_request(
                &session,
                6,
                vec![NativeSessionOperation::MergeLayerDown { uid: duplicate_uid }],
            ))
            .expect("merge down must execute");
        let merged_snapshot = snapshot_value(&merge_frame);
        assert!(!merged_snapshot["layers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|layer| layer["uid"].as_u64() == Some(duplicate_uid as u64)));
        assert_eq!(merged_snapshot["undoCount"], 0);

        let flatten_frame = session
            .execute_frame(current_request(
                &session,
                7,
                vec![NativeSessionOperation::FlattenGroup { group_uid }],
            ))
            .expect("group flatten must execute");
        let flattened_snapshot = snapshot_value(&flatten_frame);
        let flattened_group = flattened_snapshot["layers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|layer| layer["uid"].as_u64() == Some(group_uid as u64))
            .expect("flattened group node must remain present");
        assert_eq!(flattened_group["nodeType"], "drawing");
        assert_eq!(flattened_snapshot["undoCount"], 0);

        let delete_frame = session
            .execute_frame(current_request(
                &session,
                8,
                vec![NativeSessionOperation::DeleteLayer { uid: group_uid }],
            ))
            .expect("layer deletion must execute");
        let deleted_snapshot = snapshot_value(&delete_frame);
        assert!(!deleted_snapshot["layers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|layer| layer["uid"].as_u64() == Some(group_uid as u64)));
        assert_eq!(deleted_snapshot["undoCount"], 0);
        assert_eq!(deleted_snapshot["documentGeneration"], 1);
        assert_eq!(session.last_ack_sequence(), 8);
        assert_eq!(session.state_revision(), 8);
    }

    #[test]
    fn native_snapshot_serializes_selected_oil_preset_with_ui_engine_id_and_parameters() {
        let mut session = NativeEngineSession::new();
        let create = NativeSessionOperation::CreateDocument {
            spec: NativeCreateDocumentSpec {
                name: Some("Native brush preset snapshot".to_string()),
                width: 128,
                height: 128,
                dpi: Some(300.0),
                paper_color: None,
                paper_visible: Some(false),
                paper_texture_id: None,
                paper_texture_strength: None,
                color_space: None,
                icc_profile: None,
                seed_starter_artwork: Some(false),
            },
        };
        session
            .execute_frame(request(&session, 1, vec![create]))
            .expect("document creation must execute");

        let selected = session
            .execute_frame(current_request(
                &session,
                2,
                vec![NativeSessionOperation::SelectPreset {
                    preset_id: "flat-oil-impasto".to_string(),
                }],
            ))
            .expect("built-in oil preset must be selectable");

        let snapshot = snapshot_value(&selected);
        assert_eq!(snapshot["activePresetId"], "flat-oil-impasto");
        assert_eq!(snapshot["activePreset"]["id"], "flat-oil-impasto");
        assert_eq!(snapshot["activePreset"]["engineType"], "oil_impasto");
        assert_eq!(snapshot["activePreset"]["category"], "paint");
        assert_eq!(
            snapshot["activePreset"]["oilParams"]["impastoDepth"],
            0.65
        );
        assert_eq!(
            snapshot["activePreset"]["oilParams"]["bristleGrooves"],
            0.55
        );
        assert_eq!(
            snapshot["activePreset"]["oilParams"]["specularBrilliance"],
            0.45
        );
        assert_eq!(
            snapshot["activePreset"]["oilParams"]["viscosity"],
            0.75
        );
        assert_eq!(
            snapshot["activePreset"]["oilParams"]["paintDepletion"],
            0.15
        );
        assert!(snapshot["activePreset"]["oilParams"].get("impasto_depth").is_none());
        let listed = snapshot["presets"]
            .as_array()
            .expect("preset catalog must be present")
            .iter()
            .find(|preset| preset["id"] == "flat-oil-impasto")
            .expect("oil preset must be in the native catalog");
        assert_eq!(listed["engineType"], "oil_impasto");
        assert!(listed["oilParams"].is_object());
    }

    #[test]
    fn native_oil_stroke_accumulates_stabilized_distance_through_tauri_pointer_batches() {
        let mut session = NativeEngineSession::new();
        let operations = vec![
            NativeSessionOperation::CreateDocument {
                spec: NativeCreateDocumentSpec {
                    name: Some("Native oil depletion path".to_string()),
                    width: 256,
                    height: 128,
                    dpi: Some(300.0),
                    paper_color: None,
                    paper_visible: Some(false),
                    paper_texture_id: None,
                    paper_texture_strength: None,
                    color_space: None,
                    icc_profile: None,
                    seed_starter_artwork: Some(false),
                },
            },
            NativeSessionOperation::SelectPreset {
                preset_id: "flat-oil-impasto".to_string(),
            },
            NativeSessionOperation::UpdateActivePreset {
                patch: serde_json::json!({
                    "sizePx": 20.0,
                    "pressureSize": false,
                    "stabilizerEnabled": false,
                    "oilParams": {
                        "impastoDepth": 0.65,
                        "bristleGrooves": 0.55,
                        "specularBrilliance": 0.45,
                        "viscosity": 0.75,
                        "paintDepletion": 1.0
                    }
                }),
            },
            NativeSessionOperation::PointerDown {
                sample: wire_sample(20.0, 64.0, 0.0),
            },
            NativeSessionOperation::PointerMoveBatch {
                samples: vec![
                    wire_sample(40.0, 64.0, 8.0),
                    wire_sample(80.0, 64.0, 16.0),
                    wire_sample(120.0, 64.0, 24.0),
                ],
            },
        ];

        session
            .execute_frame(request(&session, 1, operations))
            .expect("native oil pointer batch must execute");

        let first_distance = {
            let stroke = session
                .engine
                .context()
                .active_stroke
                .as_ref()
                .expect("pointer batch must leave its native stroke active");
            assert!(!stroke.preset.stabilizer_enabled);
            assert!(stroke.stroke_distance_px > 20.0);
            stroke.stroke_distance_px
        };

        let frame = session
            .execute_frame(current_request(
                &session,
                2,
                vec![NativeSessionOperation::PointerMoveBatch {
                    samples: vec![
                        wire_sample(160.0, 64.0, 32.0),
                        wire_sample(200.0, 64.0, 40.0),
                        wire_sample(240.0, 64.0, 48.0),
                    ],
                }],
            ))
            .expect("second native oil pointer batch must execute");

        let stroke = session
            .engine
            .context()
            .active_stroke
            .as_ref()
            .expect("second pointer batch must keep the native stroke active");
        assert!(stroke.stroke_distance_px > first_distance);
        assert!(stroke.stroke_distance_px.is_finite());
        assert_eq!(stroke.preset.oil_params.as_ref().unwrap().paint_depletion, 1.0);

        let snapshot = snapshot_value(&frame);
        assert_eq!(
            snapshot["activePreset"]["oilParams"]["paintDepletion"],
            1.0
        );
    }

    #[test]
    fn active_color_updates_preserve_legacy_hsv_memory_for_gray_and_black() {
        let mut session = NativeEngineSession::new();
        let create = NativeSessionOperation::CreateDocument {
            spec: NativeCreateDocumentSpec {
                name: Some("HSV memory parity".to_string()),
                width: 128,
                height: 128,
                dpi: Some(300.0),
                paper_color: None,
                paper_visible: Some(false),
                paper_texture_id: None,
                paper_texture_strength: None,
                color_space: None,
                icc_profile: None,
                seed_starter_artwork: Some(false),
            },
        };
        session.execute_frame(request(&session, 1, vec![create]))
            .expect("document creation must execute");

        let blue = session.execute_frame(current_request(
            &session,
            2,
            vec![NativeSessionOperation::SetActiveColor {
                color: ColorRGBA::new(0, 0, 255, 255),
            }],
        )).expect("chromatic color must execute");
        let blue_state = snapshot_value(&blue);
        assert_eq!(blue_state["activeHsv"]["h"], 240.0);
        assert_eq!(blue_state["activeHsv"]["s"], 100.0);
        assert_eq!(blue_state["activeHsv"]["v"], 100.0);

        let black = session.execute_frame(current_request(
            &session,
            3,
            vec![NativeSessionOperation::SetActiveColor {
                color: ColorRGBA::new(0, 0, 0, 255),
            }],
        )).expect("black color must execute");
        let black_state = snapshot_value(&black);
        assert_eq!(black_state["activeHsv"]["h"], 240.0);
        assert_eq!(black_state["activeHsv"]["s"], 100.0);
        assert_eq!(black_state["activeHsv"]["v"], 0.0);

        let gray = session.execute_frame(current_request(
            &session,
            4,
            vec![NativeSessionOperation::SetActiveColor {
                color: ColorRGBA::new(128, 128, 128, 255),
            }],
        )).expect("gray color must execute");
        let gray_state = snapshot_value(&gray);
        assert_eq!(gray_state["activeHsv"]["h"], 240.0);
        assert_eq!(gray_state["activeHsv"]["s"], 0.0);
        assert_eq!(gray_state["activeHsv"]["v"], 50.0);
    }

    #[test]
    fn document_selection_color_and_canvas_operations_use_the_canonical_facade() {
        let mut session = NativeEngineSession::new();
        let create = NativeSessionOperation::CreateDocument {
            spec: NativeCreateDocumentSpec {
                name: Some("Document protocol v2".to_string()),
                width: 128,
                height: 128,
                dpi: Some(300.0),
                paper_color: None,
                paper_visible: Some(false),
                paper_texture_id: None,
                paper_texture_strength: None,
                color_space: None,
                icc_profile: None,
                seed_starter_artwork: Some(false),
            },
        };
        session
            .execute_frame(request(&session, 1, vec![create]))
            .expect("document creation must execute");

        let state_frame = session
            .execute_frame(current_request(
                &session,
                2,
                vec![
                    NativeSessionOperation::SetActiveColor {
                        color: ColorRGBA::new(255, 32, 16, 255),
                    },
                    NativeSessionOperation::SetSecondaryColor {
                        color: ColorRGBA::new(16, 32, 255, 255),
                    },
                    NativeSessionOperation::SetColorSpace {
                        mode: "LINEAR_LIGHT".to_string(),
                    },
                    NativeSessionOperation::SetIccProfile {
                        profile: "Display P3".to_string(),
                    },
                    NativeSessionOperation::SetPressureCalibration {
                        floor: 0.1,
                        ceiling: 0.95,
                        gamma: 1.2,
                    },
                    NativeSessionOperation::UpdateActivePreset {
                        patch: serde_json::json!({ "sizePx": 28.0 }),
                    },
                    NativeSessionOperation::SetSelectionRect {
                        rect: Some(Rect::new(16.0, 16.0, 32.0, 32.0)),
                    },
                    NativeSessionOperation::ExpandSelection { pixels: 2.0 },
                    NativeSessionOperation::InvertSelection,
                ],
            ))
            .expect("document state and selection operations must execute");
        let state = snapshot_value(&state_frame);
        assert_eq!(state["colorSpace"], "LINEAR_LIGHT");
        assert_eq!(state["iccProfile"], "Display P3");
        assert_eq!(state["pressureCalibration"]["floor"], 0.1);
        assert_eq!(state["pressureCalibration"]["ceiling"], 0.95);
        assert_eq!(state["pressureCalibration"]["gamma"], 1.2);
        assert_eq!(state["activePreset"]["sizePx"], 28.0);
        assert_eq!(state["selectionRect"]["x"], 14.0);
        assert_eq!(state["selectionRect"]["y"], 14.0);
        assert_eq!(state["selectionRect"]["width"], 36.0);
        assert_eq!(state["selectionRect"]["height"], 36.0);
        assert_eq!(state["selectionInverted"], true);
        assert_eq!(state["undoCount"], 0);

        let fill_frame = session
            .execute_frame(current_request(
                &session,
                3,
                vec![
                    NativeSessionOperation::InvertSelection,
                    NativeSessionOperation::FillActiveLayerOrSelection,
                ],
            ))
            .expect("selection inversion and fill must execute");
        let filled = snapshot_value(&fill_frame);
        assert_eq!(filled["selectionInverted"], false);
        assert!(read_u32(&fill_frame, 60) > 0);
        assert_ne!(
            u16::from_le_bytes([fill_frame[6], fill_frame[7]]) & FLAG_HAS_PIXEL_PAYLOAD,
            0
        );
        assert!(filled["undoCount"].as_u64().unwrap() >= 1);

        let color_frame = session
            .execute_frame(current_request(
                &session,
                4,
                vec![
                    NativeSessionOperation::SwapPrimarySecondaryColors,
                    NativeSessionOperation::FloodFill {
                        x: 16,
                        y: 16,
                        tolerance: 32,
                    },
                ],
            ))
            .expect("color swap and flood fill must execute");
        let swapped = snapshot_value(&color_frame);
        assert_eq!(swapped["activeColor"]["r"], 16);
        assert_eq!(swapped["activeColor"]["b"], 255);
        assert_eq!(swapped["secondaryColor"]["r"], 255);
        assert_eq!(swapped["secondaryColor"]["b"], 16);
        assert!(read_u32(&color_frame, 60) > 0);
        assert_ne!(
            u16::from_le_bytes([color_frame[6], color_frame[7]]) & FLAG_HAS_PIXEL_PAYLOAD,
            0
        );

        let clear_frame = session
            .execute_frame(current_request(
                &session,
                5,
                vec![
                    NativeSessionOperation::InvertActiveLayerColors,
                    NativeSessionOperation::ClearActiveLayer,
                    NativeSessionOperation::SetSelectionRect { rect: None },
                ],
            ))
            .expect("invert, clear and selection clear must execute");
        let cleared = snapshot_value(&clear_frame);
        assert_eq!(cleared["selectionRect"], serde_json::Value::Null);
        assert!(cleared["undoCount"].as_u64().unwrap() >= 3);

        session
            .execute_frame(current_request(
                &session,
                6,
                vec![NativeSessionOperation::AddLayer {
                    name: Some("Second".to_string()),
                    parent_uid: None,
                }],
            ))
            .expect("second layer must be added before flattening");

        let transformed_frame = session
            .execute_frame(current_request(
                &session,
                7,
                vec![
                    NativeSessionOperation::FlattenVisibleLayers,
                    NativeSessionOperation::FlipDocumentPixels { horizontal: true },
                    NativeSessionOperation::RotateDocument180,
                    NativeSessionOperation::ResizeCanvasDimensions {
                        new_width: 256,
                        new_height: 192,
                    },
                ],
            ))
            .expect("flatten, flip, rotate and resize must execute");
        let transformed = snapshot_value(&transformed_frame);
        assert_eq!(transformed["canvasWidth"], 256);
        assert_eq!(transformed["canvasHeight"], 192);
        assert_eq!(transformed["layers"].as_array().unwrap().len(), 1);
        let transformed_flags = u16::from_le_bytes([transformed_frame[6], transformed_frame[7]]);
        assert_ne!(transformed_flags & FLAG_FULL_CANVAS, 0);
        assert_eq!(read_u32(&transformed_frame, 32), 0);
        assert_eq!(read_u32(&transformed_frame, 36), 0);
        assert_eq!(read_u32(&transformed_frame, 40), 256);
        assert_eq!(read_u32(&transformed_frame, 44), 192);
        assert_eq!(read_u32(&transformed_frame, 60) as usize, 256 * 192 * 4);
        assert_eq!(transformed["documentGeneration"], 1);

        let down = session
            .execute_frame(current_request(
                &session,
                8,
                vec![NativeSessionOperation::PointerDown {
                    sample: wire_sample(32.0, 32.0, 0.5),
                }],
            ))
            .expect("stroke must begin for catchup test");
        assert_ne!(
            u16::from_le_bytes([down[6], down[7]]) & FLAG_STROKE_ACTIVE,
            0
        );
        let down_snapshot = snapshot_value(&down);
        assert_eq!(down_snapshot["activeStrokeTipPos"]["x"], 32.0);
        assert_eq!(down_snapshot["activeStrokeTipPos"]["y"], 32.0);
        session
            .execute_frame(current_request(
                &session,
                9,
                vec![NativeSessionOperation::PointerMoveBatch {
                    samples: vec![wire_sample(40.0, 40.0, 0.7)],
                }],
            ))
            .expect("pointer move must execute before catchup");
        let catchup = session
            .execute_frame(current_request(
                &session,
                10,
                vec![NativeSessionOperation::TickStrokeCatchup {
                    current_time_ms: 200.0,
                }],
            ))
            .expect("tick_stroke_catchup must be accepted during an active stroke");
        assert_ne!(
            u16::from_le_bytes([catchup[6], catchup[7]]) & FLAG_STROKE_ACTIVE,
            0
        );
        let cancelled = session
            .execute_frame(current_request(
                &session,
                11,
                vec![NativeSessionOperation::PointerCancel],
            ))
            .expect("stroke cancellation must complete");
        assert_eq!(
            u16::from_le_bytes([cancelled[6], cancelled[7]]) & FLAG_STROKE_ACTIVE,
            0
        );
        assert_eq!(
            snapshot_value(&cancelled)["activeStrokeTipPos"],
            serde_json::Value::Null
        );
        assert_eq!(session.last_ack_sequence(), 11);
        assert_eq!(session.state_revision(), 11);
    }

    #[test]
    fn layer_operations_require_a_document_and_are_rejected_during_a_stroke() {
        let mut session = NativeEngineSession::new();
        let mut legacy_v1 = request(&session, 1, vec![NativeSessionOperation::Undo]);
        legacy_v1.protocol_version = 1;
        let error = session
            .execute_frame(legacy_v1)
            .expect_err("protocol v1 must not be accepted by the v2 host");
        assert!(error.contains("PROTOCOL_VERSION_MISMATCH"));
        assert_eq!(session.last_ack_sequence(), 0);

        let no_document = request(
            &session,
            1,
            vec![NativeSessionOperation::AddLayer {
                name: None,
                parent_uid: None,
            }],
        );
        let error = session
            .execute_frame(no_document)
            .expect_err("layer operations require a document");
        assert!(error.contains("NO_OPEN_DOCUMENT"));
        assert_eq!(session.last_ack_sequence(), 0);

        let create = NativeSessionOperation::CreateDocument {
            spec: NativeCreateDocumentSpec {
                name: None,
                width: 128,
                height: 128,
                dpi: None,
                paper_color: None,
                paper_visible: Some(false),
                paper_texture_id: None,
                paper_texture_strength: None,
                color_space: None,
                icc_profile: None,
                seed_starter_artwork: Some(false),
            },
        };
        session
            .execute_frame(request(&session, 1, vec![create]))
            .expect("document creation must execute");
        session
            .execute_frame(current_request(
                &session,
                2,
                vec![NativeSessionOperation::PointerDown {
                    sample: wire_sample(16.0, 16.0, 0.0),
                }],
            ))
            .expect("stroke must begin");

        let during_stroke = current_request(
            &session,
            3,
            vec![NativeSessionOperation::SetLayerCollapsed {
                uid: 1,
                collapsed: true,
            }],
        );
        let error = session
            .execute_frame(during_stroke)
            .expect_err("layer mutations during a stroke must be rejected");
        assert!(error.contains("OPERATION_DURING_STROKE"));
        assert_eq!(session.last_ack_sequence(), 2);
        assert_eq!(session.state_revision(), 2);
    }

    #[test]
    fn frame_preserves_a_dirty_region_after_document_is_initialized() {
        let mut session = NativeEngineSession::new();
        let create = NativeSessionOperation::CreateDocument {
            spec: NativeCreateDocumentSpec {
                name: None,
                width: 512,
                height: 512,
                dpi: None,
                paper_color: None,
                paper_visible: Some(false),
                paper_texture_id: None,
                paper_texture_strength: None,
                color_space: None,
                icc_profile: None,
                seed_starter_artwork: Some(false),
            },
        };
        session
            .execute_frame(request(&session, 1, vec![create]))
            .expect("create document frame must execute");

        let down = NativeSessionRequest {
            protocol_version: NATIVE_SESSION_PROTOCOL_VERSION,
            session_id: session.session_id().to_string(),
            sequence: 2,
            expected_state_revision: session.state_revision(),
            expected_document_generation: 1,
            operations: vec![NativeSessionOperation::PointerDown {
                sample: wire_sample(200.0, 200.0, 0.0),
            }],
        };
        session
            .execute_frame(down)
            .expect("pointer down frame must execute");

        let move_frame = NativeSessionRequest {
            protocol_version: NATIVE_SESSION_PROTOCOL_VERSION,
            session_id: session.session_id().to_string(),
            sequence: 3,
            expected_state_revision: session.state_revision(),
            expected_document_generation: 1,
            operations: vec![NativeSessionOperation::PointerMoveBatch {
                samples: (1..=24)
                    .map(|step| {
                        let position = 200.0 + step as f64 * 1.25;
                        wire_sample(position, position, step as f64 * 8.0)
                    })
                    .collect(),
            }],
        };
        let frame = session
            .execute_frame(move_frame)
            .expect("pointer move frame must execute");
        let flags = u16::from_le_bytes([frame[6], frame[7]]);
        let rect = [
            read_u32(&frame, 32),
            read_u32(&frame, 36),
            read_u32(&frame, 40),
            read_u32(&frame, 44),
        ];
        assert_ne!(flags & FLAG_HAS_PIXEL_PAYLOAD, 0);
        assert_eq!(flags & FLAG_FULL_CANVAS, 0);
        assert!(rect[2] > 0 && rect[3] > 0);
        let pixel_len = read_u32(&frame, 60) as usize;
        assert_eq!(pixel_len, rect[2] as usize * rect[3] as usize * 4);
        assert!(pixel_len < 512 * 512 * 4);

        let up = NativeSessionRequest {
            protocol_version: NATIVE_SESSION_PROTOCOL_VERSION,
            session_id: session.session_id().to_string(),
            sequence: 4,
            expected_state_revision: session.state_revision(),
            expected_document_generation: 1,
            operations: vec![NativeSessionOperation::PointerUp],
        };
        session
            .execute_frame(up)
            .expect("pointer up frame must execute");
    }

    #[test]
    fn stale_revision_wrong_session_and_sequence_replay_are_rejected_without_mutation() {
        let mut session = NativeEngineSession::new();
        let mut wrong_session = request(&session, 1, vec![NativeSessionOperation::Undo]);
        wrong_session.session_id = "another-session".to_string();
        let error = session
            .execute_frame(wrong_session)
            .expect_err("session mismatch expected");
        assert!(error.contains("SESSION_ID_MISMATCH"));
        assert_eq!(session.last_ack_sequence(), 0);

        let mut stale_revision = request(&session, 1, vec![NativeSessionOperation::Undo]);
        stale_revision.expected_state_revision = 8;
        let error = session
            .execute_frame(stale_revision)
            .expect_err("stale revision expected");
        assert!(error.contains("STALE_STATE_REVISION"));
        assert_eq!(session.last_ack_sequence(), 0);

        let valid = request(&session, 1, vec![NativeSessionOperation::Undo]);
        session
            .execute_frame(valid)
            .expect("first sequence must be accepted");
        let replay = NativeSessionRequest {
            protocol_version: NATIVE_SESSION_PROTOCOL_VERSION,
            session_id: session.session_id().to_string(),
            sequence: 1,
            expected_state_revision: session.state_revision(),
            expected_document_generation: 0,
            operations: vec![NativeSessionOperation::Undo],
        };
        let error = session
            .execute_frame(replay)
            .expect_err("sequence replay expected");
        assert!(error.contains("SEQUENCE_MISMATCH"));
        assert_eq!(session.last_ack_sequence(), 1);
        assert_eq!(session.state_revision(), 1);
    }

    #[test]
    fn pointer_cancel_restores_pixels_and_import_is_isolated() {
        let mut session = NativeEngineSession::new();
        let create = NativeSessionOperation::CreateDocument {
            spec: NativeCreateDocumentSpec {
                name: None,
                width: 128,
                height: 128,
                dpi: None,
                paper_color: None,
                paper_visible: Some(false),
                paper_texture_id: None,
                paper_texture_strength: None,
                color_space: None,
                icc_profile: None,
                seed_starter_artwork: Some(false),
            },
        };
        session
            .execute_frame(request(&session, 1, vec![create]))
            .expect("create document must execute");
        let baseline_hash = session.engine.get_telemetry_snapshot().canvas_pixel_hash;

        let cancellation = NativeSessionRequest {
            protocol_version: NATIVE_SESSION_PROTOCOL_VERSION,
            session_id: session.session_id().to_string(),
            sequence: 2,
            expected_state_revision: session.state_revision(),
            expected_document_generation: 1,
            operations: vec![
                NativeSessionOperation::PointerDown {
                    sample: wire_sample(40.0, 40.0, 0.0),
                },
                NativeSessionOperation::PointerMoveBatch {
                    samples: vec![wire_sample(70.0, 70.0, 8.0)],
                },
                NativeSessionOperation::PointerCancel,
            ],
        };
        session
            .execute_frame(cancellation)
            .expect("cancelled stroke frame must execute");
        assert_eq!(
            session.engine.get_telemetry_snapshot().canvas_pixel_hash,
            baseline_hash
        );

        let mixed = NativeSessionRequest {
            protocol_version: NATIVE_SESSION_PROTOCOL_VERSION,
            session_id: session.session_id().to_string(),
            sequence: 3,
            expected_state_revision: session.state_revision(),
            expected_document_generation: 1,
            operations: vec![
                NativeSessionOperation::ImportLumen {
                    json: "{}".to_string(),
                },
                NativeSessionOperation::Undo,
            ],
        };
        let error = session
            .execute_frame(mixed)
            .expect_err("import must be isolated");
        assert!(error.contains("IMPORT_MUST_BE_ISOLATED"));
        assert_eq!(session.last_ack_sequence(), 2);
        assert_eq!(
            session.engine.get_telemetry_snapshot().canvas_pixel_hash,
            baseline_hash
        );
    }
}

#[cfg(test)]
mod native_session_lifecycle_tests {
    use super::*;

    fn read_u32(bytes: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("four bytes"))
    }

    fn read_u64(bytes: &[u8], offset: usize) -> u64 {
        u64::from_le_bytes(bytes[offset..offset + 8].try_into().expect("eight bytes"))
    }

    fn request(
        session: &NativeEngineSession,
        sequence: u64,
        generation: u64,
        operations: Vec<NativeSessionOperation>,
    ) -> NativeSessionRequest {
        NativeSessionRequest {
            protocol_version: NATIVE_SESSION_PROTOCOL_VERSION,
            session_id: session.session_id().to_string(),
            sequence,
            expected_state_revision: session.state_revision(),
            expected_document_generation: generation,
            operations,
        }
    }

    fn sample(x: f64, y: f64, timestamp_ms: f64) -> NativePointerSample {
        NativePointerSample {
            x,
            y,
            pressure: 0.82,
            tilt_x: 9.0,
            tilt_y: -5.0,
            timestamp_ms,
        }
    }

    #[test]
    fn export_close_import_roundtrip_preserves_the_committed_rgba_hash() {
        let mut session = NativeEngineSession::new();
        let operations = vec![
            NativeSessionOperation::CreateDocument {
                spec: NativeCreateDocumentSpec {
                    name: Some("Native owner lifecycle roundtrip".to_string()),
                    width: 128,
                    height: 128,
                    dpi: Some(300.0),
                    paper_color: None,
                    paper_visible: Some(false),
                    paper_texture_id: None,
                    paper_texture_strength: None,
                    color_space: None,
                    icc_profile: None,
                    seed_starter_artwork: Some(false),
                },
            },
            NativeSessionOperation::SelectPreset {
                preset_id: "g-pen-ink".to_string(),
            },
            NativeSessionOperation::SetActiveColor {
                color: ColorRGBA::new(217, 83, 79, 255),
            },
            NativeSessionOperation::PointerDown {
                sample: sample(42.0, 42.0, 0.0),
            },
            NativeSessionOperation::PointerMoveBatch {
                samples: (1..=24)
                    .map(|step| {
                        let position = 42.0 + step as f64 * 1.5;
                        sample(position, position, step as f64 * 8.0)
                    })
                    .collect(),
            },
            NativeSessionOperation::PointerUp,
        ];
        session
            .execute_frame(request(&session, 1, 0, operations))
            .expect("document creation and committed stroke must execute");

        let committed_hash = session.engine.get_telemetry_snapshot().canvas_pixel_hash;
        let lumen_json = session
            .export_document()
            .expect("open document must export");
        assert!(lumen_json.contains("Native owner lifecycle roundtrip"));

        session
            .execute_frame(request(
                &session,
                2,
                1,
                vec![NativeSessionOperation::CloseDocument],
            ))
            .expect("document close must execute");
        assert!(!session.engine.context().has_open_document);
        let closed_hash = session.engine.get_telemetry_snapshot().canvas_pixel_hash;
        assert_ne!(closed_hash, committed_hash);

        session
            .execute_frame(request(
                &session,
                3,
                2,
                vec![NativeSessionOperation::ImportLumen { json: lumen_json }],
            ))
            .expect("exported document must import");

        assert!(session.engine.context().has_open_document);
        assert_eq!(session.document_generation, 3);
        assert_eq!(
            session.engine.get_telemetry_snapshot().canvas_pixel_hash,
            committed_hash
        );
        assert_eq!(session.last_ack_sequence(), 3);
        assert_eq!(session.state_revision(), 3);
    }

    #[test]
    fn binary_thumbnail_and_export_reads_preserve_exact_dimensions_and_session_revisions() {
        let mut session = NativeEngineSession::new();
        session.execute_frame(request(
            &session,
            1,
            0,
            vec![NativeSessionOperation::CreateDocument {
                spec: NativeCreateDocumentSpec {
                    name: Some("Binary read contract".to_string()),
                    width: 128,
                    height: 96,
                    dpi: Some(300.0),
                    paper_color: None,
                    paper_visible: Some(false),
                    paper_texture_id: None,
                    paper_texture_strength: None,
                    color_space: None,
                    icc_profile: None,
                    seed_starter_artwork: Some(false),
                },
            }],
        )).expect("test document must open");

        let wire_thumbnail: NativeSessionThumbnailReadRequest = serde_json::from_value(serde_json::json!({
            "protocolVersion": NATIVE_SESSION_PROTOCOL_VERSION,
            "sessionId": session.session_id(),
            "expectedStateRevision": session.state_revision,
            "expectedRenderRevision": session.render_revision,
            "expectedDocumentGeneration": session.document_generation,
            "layerUid": 7,
            "width": 38,
            "height": 28
        })).expect("Tauri thumbnail request must deserialize flattened camelCase guard fields");
        assert_eq!(wire_thumbnail.guard.session_id, session.session_id());
        assert_eq!(wire_thumbnail.layer_uid, 7);

        let wire_export: NativeSessionExportBufferRequest = serde_json::from_value(serde_json::json!({
            "protocolVersion": NATIVE_SESSION_PROTOCOL_VERSION,
            "sessionId": session.session_id(),
            "expectedStateRevision": session.state_revision,
            "expectedRenderRevision": session.render_revision,
            "expectedDocumentGeneration": session.document_generation,
            "includePaper": false,
            "onlyActiveLayer": true,
            "scale": 2.0
        })).expect("Tauri export request must deserialize flattened camelCase guard fields");
        assert_eq!(wire_export.guard.expected_render_revision, session.render_revision);
        assert_eq!(wire_export.include_paper, Some(false));
        assert_eq!(wire_export.only_active_layer, Some(true));
        assert_eq!(wire_export.scale, Some(2.0));

        let guard = NativeSessionReadGuard {
            protocol_version: NATIVE_SESSION_PROTOCOL_VERSION,
            session_id: session.session_id().to_string(),
            expected_state_revision: session.state_revision,
            expected_render_revision: session.render_revision,
            expected_document_generation: session.document_generation,
        };
        let layer_uid = session.engine.get_layers_metadata()[0].uid;

        let thumbnail = session.read_layer_thumbnail(NativeSessionThumbnailReadRequest {
            guard: guard.clone(),
            layer_uid,
            width: 38,
            height: 28,
        }).expect("native thumbnail must render");
        assert_eq!(&thumbnail[0..4], b"A4RD");
        assert_eq!(u16::from_le_bytes(thumbnail[4..6].try_into().unwrap()), NATIVE_SESSION_PROTOCOL_VERSION);
        assert_eq!(u16::from_le_bytes(thumbnail[6..8].try_into().unwrap()), 1);
        assert_eq!(read_u64(&thumbnail, 8), guard.expected_state_revision);
        assert_eq!(read_u64(&thumbnail, 16), guard.expected_render_revision);
        assert_eq!(read_u64(&thumbnail, 24), guard.expected_document_generation);
        assert_eq!(read_u32(&thumbnail, 32), 38);
        assert_eq!(read_u32(&thumbnail, 36), 28);
        assert_eq!(read_u32(&thumbnail, 40), layer_uid);
        assert_eq!(read_u32(&thumbnail, 44) as usize, 38 * 28 * 4);
        let session_id_len = read_u32(&thumbnail, 48) as usize;
        assert_eq!(&thumbnail[64..64 + session_id_len], session.session_id().as_bytes());
        assert_eq!(thumbnail.len(), 64 + session_id_len + 38 * 28 * 4);

        let export = session.render_export_buffer(NativeSessionExportBufferRequest {
            guard: guard.clone(),
            include_paper: Some(false),
            only_active_layer: Some(true),
            scale: Some(2.0),
        }).expect("native export buffer must render");
        assert_eq!(&export[0..4], b"A4RD");
        assert_eq!(u16::from_le_bytes(export[6..8].try_into().unwrap()), 2);
        assert_eq!(read_u64(&export, 8), guard.expected_state_revision);
        assert_eq!(read_u64(&export, 16), guard.expected_render_revision);
        assert_eq!(read_u64(&export, 24), guard.expected_document_generation);
        assert_eq!(read_u32(&export, 32), 256);
        assert_eq!(read_u32(&export, 36), 192);
        assert_eq!(read_u32(&export, 40), 0);
        assert_eq!(read_u32(&export, 44) as usize, 256 * 192 * 4);
        let export_session_len = read_u32(&export, 48) as usize;
        assert_eq!(&export[64..64 + export_session_len], session.session_id().as_bytes());
        assert_eq!(export.len(), 64 + export_session_len + 256 * 192 * 4);

        // Read-only IPC must not consume a sequence or revise the owner.
        assert_eq!(session.state_revision, guard.expected_state_revision);
        assert_eq!(session.render_revision, guard.expected_render_revision);
        assert_eq!(session.document_generation, guard.expected_document_generation);
    }

    #[test]
    fn binary_reads_reject_closed_documents_stale_revisions_and_oversized_thumbnails() {
        let mut session = NativeEngineSession::new();
        let closed_guard = NativeSessionReadGuard {
            protocol_version: NATIVE_SESSION_PROTOCOL_VERSION,
            session_id: session.session_id().to_string(),
            expected_state_revision: 0,
            expected_render_revision: 0,
            expected_document_generation: 0,
        };
        let closed_error = session.read_layer_thumbnail(NativeSessionThumbnailReadRequest {
            guard: closed_guard.clone(),
            layer_uid: 1,
            width: 38,
            height: 28,
        }).expect_err("closed session must not return thumbnails");
        assert!(closed_error.contains("NO_OPEN_DOCUMENT"));

        session.execute_frame(request(
            &session,
            1,
            0,
            vec![NativeSessionOperation::CreateDocument {
                spec: NativeCreateDocumentSpec {
                    name: Some("Binary read guard".to_string()),
                    width: 128,
                    height: 128,
                    dpi: None,
                    paper_color: None,
                    paper_visible: Some(false),
                    paper_texture_id: None,
                    paper_texture_strength: None,
                    color_space: None,
                    icc_profile: None,
                    seed_starter_artwork: Some(false),
                },
            }],
        )).expect("test document must open");

        let current_guard = NativeSessionReadGuard {
            protocol_version: NATIVE_SESSION_PROTOCOL_VERSION,
            session_id: session.session_id().to_string(),
            expected_state_revision: session.state_revision,
            expected_render_revision: session.render_revision,
            expected_document_generation: session.document_generation,
        };
        let stale_error = session.read_layer_thumbnail(NativeSessionThumbnailReadRequest {
            guard: NativeSessionReadGuard {
                expected_state_revision: 0,
                ..current_guard.clone()
            },
            layer_uid: 1,
            width: 38,
            height: 28,
        }).expect_err("stale revision must be rejected");
        assert!(stale_error.contains("READ_REVISION_MISMATCH"));

        let oversized_error = session.read_layer_thumbnail(NativeSessionThumbnailReadRequest {
            guard: current_guard,
            layer_uid: 1,
            width: 513,
            height: 28,
        }).expect_err("oversized thumbnail must be rejected before allocating");
        assert!(oversized_error.contains("INVALID_THUMBNAIL_DIMENSIONS"));
    }

    #[test]
    fn export_without_an_open_document_returns_a_protocol_error() {
        let session = NativeEngineSession::new();
        let error = session
            .export_document()
            .expect_err("closed session cannot export");
        assert!(error.contains("NO_OPEN_DOCUMENT"));
    }
}
