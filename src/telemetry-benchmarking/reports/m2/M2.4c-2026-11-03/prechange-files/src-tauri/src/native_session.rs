use aladyn_engine::{
    AladynPaintingEngineFacade, BrushPreset, ColorEngine, ColorHSV, ColorRGBA,
    ColorSpaceMode, CreateDocumentSpec, EngineTelemetrySnapshot, ICCProfileId,
    LayerMetadata, PointerSample, PressureCalibrationSpec, Rect, SymmetryMode,
    TextureDescriptor, TileCoord,
};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const NATIVE_SESSION_PROTOCOL_VERSION: u16 = 1;
pub const NATIVE_SESSION_FRAME_HEADER_BYTES: usize = 64;
pub const NATIVE_SESSION_MAX_OPERATIONS: usize = 64;
pub const NATIVE_SESSION_MAX_POINTER_SAMPLES: usize = 512;
const MAX_IMPORT_JSON_BYTES: usize = 64 * 1024 * 1024;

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
    pub layers: Vec<LayerMetadata>,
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
                    ctx.active_color = color;
                    ctx.active_hsv = ColorEngine::rgb_to_hsv(color);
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
                    self.engine.context_mut().layer_stack.set_paper_visible(visible);
                    self.engine.recomposite_full_document();
                    force_full_upload = true;
                }
                NativeSessionOperation::SetPaperTexture { texture_id, strength } => {
                    self.engine.set_paper_texture(texture_id, strength);
                    force_full_upload = true;
                }
                NativeSessionOperation::SetSymmetryMode { mode } => {
                    self.engine.context_mut().symmetry_mode = SymmetryMode::from_str(&mode);
                }
            }
        }

        if deferred_recomposite && self.engine.context().active_stroke.is_some() {
            self.engine.flush_pending_recomposite();
        }

        self.last_ack_sequence = request.sequence;
        self.state_revision = self.state_revision.saturating_add(1);
        self.document_generation = self.document_generation.saturating_add(document_generation_delta);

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
                let (clipped, bytes) = self
                    .engine
                    .copy_composited_region(damage)
                    .ok_or_else(|| protocol_error("DIRTY_REGION_COPY_FAILED", "Damage rectangle did not intersect the document."))?;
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
            return Err(protocol_error("NO_OPEN_DOCUMENT", "Cannot export without an open document."));
        }
        self.engine.export_lumen_package()
    }

    fn validate_request(&self, request: &NativeSessionRequest) -> Result<(), String> {
        if request.protocol_version != NATIVE_SESSION_PROTOCOL_VERSION {
            return Err(protocol_error("PROTOCOL_VERSION_MISMATCH", "Unsupported native session protocol version."));
        }
        if request.session_id != self.session_id {
            return Err(protocol_error("SESSION_ID_MISMATCH", "Request belongs to a different native engine session."));
        }
        if request.sequence != self.last_ack_sequence.saturating_add(1) {
            return Err(protocol_error("SEQUENCE_MISMATCH", "Frame sequence must be exactly last acknowledged sequence + 1."));
        }
        if request.expected_state_revision != self.state_revision {
            return Err(protocol_error("STALE_STATE_REVISION", "Client state revision is stale; request a fresh bootstrap frame."));
        }
        if request.expected_document_generation != self.document_generation {
            return Err(protocol_error("STALE_DOCUMENT_GENERATION", "Document generation changed; request a fresh bootstrap frame."));
        }
        if request.operations.is_empty() || request.operations.len() > NATIVE_SESSION_MAX_OPERATIONS {
            return Err(protocol_error("INVALID_OPERATION_COUNT", "Frame must contain between 1 and 64 operations."));
        }

        let mut active_stroke = self.engine.context().active_stroke.is_some();
        let mut has_open_document = self.engine.context().has_open_document;
        let mut sample_count = 0usize;
        let mut imports = 0usize;
        let mut document_mutations = 0usize;

        for operation in &request.operations {
            match operation {
                NativeSessionOperation::PointerDown { sample } => {
                    sample.validate()?;
                    sample_count += 1;
                    if active_stroke {
                        return Err(protocol_error("STROKE_ALREADY_ACTIVE", "pointer_down received while a stroke is already active."));
                    }
                    if !has_open_document {
                        return Err(protocol_error("NO_OPEN_DOCUMENT", "Cannot begin a stroke without an open document."));
                    }
                    active_stroke = true;
                }
                NativeSessionOperation::PointerMoveBatch { samples } => {
                    if samples.is_empty() {
                        return Err(protocol_error("EMPTY_POINTER_BATCH", "pointer_move_batch requires at least one sample."));
                    }
                    if !active_stroke {
                        return Err(protocol_error("NO_ACTIVE_STROKE", "pointer_move_batch received without an active stroke."));
                    }
                    for sample in samples {
                        sample.validate()?;
                    }
                    sample_count = sample_count.saturating_add(samples.len());
                }
                NativeSessionOperation::PointerUp | NativeSessionOperation::PointerCancel => {
                    if !active_stroke {
                        return Err(protocol_error("NO_ACTIVE_STROKE", "Stroke termination received without an active stroke."));
                    }
                    active_stroke = false;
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
                | NativeSessionOperation::SetSymmetryMode { .. } => {
                    if active_stroke {
                        return Err(protocol_error("OPERATION_DURING_STROKE", "Document/state mutations are not accepted while a stroke is active."));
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
                        return Err(protocol_error("INVALID_IMPORT_SIZE", "Lumen JSON must be non-empty and at most 64 MiB."));
                    }
                }
                NativeSessionOperation::SelectPreset { preset_id } => {
                    if !self.engine.context().preset_engine.list_presets().iter().any(|preset| preset.id == *preset_id) {
                        return Err(protocol_error("UNKNOWN_PRESET", "Requested preset id is not registered in this Engine."));
                    }
                }
                NativeSessionOperation::SetPaperTexture { texture_id, strength } => {
                    if texture_id.trim().is_empty() || !strength.is_finite() || !(0.0..=1.0).contains(strength) {
                        return Err(protocol_error("INVALID_PAPER_TEXTURE", "Texture id must be non-empty and strength in [0,1]."));
                    }
                }
                NativeSessionOperation::SetSymmetryMode { mode } => {
                    if !["NONE", "VERTICAL", "HORIZONTAL", "QUAD", "RADIAL_6"].contains(&mode.as_str()) {
                        return Err(protocol_error("INVALID_SYMMETRY_MODE", "Unsupported symmetry mode."));
                    }
                }
                _ => {}
            }
        }

        if sample_count > NATIVE_SESSION_MAX_POINTER_SAMPLES {
            return Err(protocol_error("POINTER_BATCH_TOO_LARGE", "A frame may contain at most 512 pointer samples."));
        }
        if imports > 0 && (imports != 1 || request.operations.len() != 1) {
            return Err(protocol_error("IMPORT_MUST_BE_ISOLATED", "import_lumen must be the only operation in its frame."));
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

        let bounds = rect.unwrap_or(SessionRect { x: 0, y: 0, width: 0, height: 0 });
        let snapshot_len = u32::try_from(snapshot.len())
            .map_err(|_| protocol_error("SNAPSHOT_TOO_LARGE", "Snapshot exceeds the binary protocol length field."))?;
        let pixel_len = u32::try_from(pixel_bytes.len())
            .map_err(|_| protocol_error("PIXEL_PAYLOAD_TOO_LARGE", "Pixel payload exceeds the binary protocol length field."))?;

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
            return Err(protocol_error("FRAME_HEADER_SIZE", "Encoded native frame header is not 64 bytes."));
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

#[cfg(test)]
mod tests {
    use super::*;

    fn request(session: &NativeEngineSession, sequence: u64, operations: Vec<NativeSessionOperation>) -> NativeSessionRequest {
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

    #[test]
    fn bootstrap_emits_a_versioned_full_canvas_frame_and_snapshot() {
        let session = NativeEngineSession::new();
        let frame = session.bootstrap_frame().expect("bootstrap must encode");

        assert_eq!(&frame[0..4], b"A4FR");
        assert_eq!(u16::from_le_bytes([frame[4], frame[5]]), NATIVE_SESSION_PROTOCOL_VERSION);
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
        assert_eq!(frame.len(), NATIVE_SESSION_FRAME_HEADER_BYTES + snapshot_len + pixel_len);
        let snapshot: serde_json::Value = serde_json::from_slice(
            &frame[NATIVE_SESSION_FRAME_HEADER_BYTES..NATIVE_SESSION_FRAME_HEADER_BYTES + snapshot_len],
        ).expect("snapshot must deserialize");
        assert_eq!(snapshot["protocolVersion"], 1);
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
            NativeSessionOperation::SelectPreset { preset_id: "g-pen-ink".to_string() },
            NativeSessionOperation::SetActiveColor { color: ColorRGBA::new(217, 83, 79, 255) },
            NativeSessionOperation::PointerDown { sample: wire_sample(42.0, 44.0, 0.0) },
            NativeSessionOperation::PointerMoveBatch {
                samples: vec![
                    wire_sample(44.0, 45.0, 8.0),
                    wire_sample(46.0, 46.0, 16.0),
                ],
            },
            NativeSessionOperation::PointerUp,
        ];
        let frame = session.execute_frame(request(&session, 1, operations))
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
            &frame[NATIVE_SESSION_FRAME_HEADER_BYTES..NATIVE_SESSION_FRAME_HEADER_BYTES + snapshot_len],
        ).expect("snapshot must deserialize");
        assert_eq!(snapshot["documentGeneration"], 1);
        assert_eq!(snapshot["hasOpenDocument"], true);
        assert_eq!(snapshot["canvasWidth"], 128);
        assert_eq!(snapshot["canvasHeight"], 128);
        assert_eq!(snapshot["telemetry"]["canvasPixelHash"].as_str().unwrap().len(), 8);
        assert_eq!(pixel_len, 128 * 128 * 4);
        assert_eq!(session.last_ack_sequence(), 1);
        assert_eq!(session.state_revision(), 1);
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
        session.execute_frame(request(&session, 1, vec![create]))
            .expect("create document frame must execute");

        let down = NativeSessionRequest {
            protocol_version: 1,
            session_id: session.session_id().to_string(),
            sequence: 2,
            expected_state_revision: session.state_revision(),
            expected_document_generation: 1,
            operations: vec![
                NativeSessionOperation::PointerDown { sample: wire_sample(200.0, 200.0, 0.0) },
            ],
        };
        session.execute_frame(down).expect("pointer down frame must execute");

        let move_frame = NativeSessionRequest {
            protocol_version: 1,
            session_id: session.session_id().to_string(),
            sequence: 3,
            expected_state_revision: session.state_revision(),
            expected_document_generation: 1,
            operations: vec![
                NativeSessionOperation::PointerMoveBatch {
                    samples: (1..=24)
                        .map(|step| {
                            let position = 200.0 + step as f64 * 1.25;
                            wire_sample(position, position, step as f64 * 8.0)
                        })
                        .collect(),
                },
            ],
        };
        let frame = session.execute_frame(move_frame).expect("pointer move frame must execute");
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
            protocol_version: 1,
            session_id: session.session_id().to_string(),
            sequence: 4,
            expected_state_revision: session.state_revision(),
            expected_document_generation: 1,
            operations: vec![NativeSessionOperation::PointerUp],
        };
        session.execute_frame(up).expect("pointer up frame must execute");
    }

    #[test]
    fn stale_revision_wrong_session_and_sequence_replay_are_rejected_without_mutation() {
        let mut session = NativeEngineSession::new();
        let mut wrong_session = request(&session, 1, vec![NativeSessionOperation::Undo]);
        wrong_session.session_id = "another-session".to_string();
        let error = session.execute_frame(wrong_session).expect_err("session mismatch expected");
        assert!(error.contains("SESSION_ID_MISMATCH"));
        assert_eq!(session.last_ack_sequence(), 0);

        let mut stale_revision = request(&session, 1, vec![NativeSessionOperation::Undo]);
        stale_revision.expected_state_revision = 8;
        let error = session.execute_frame(stale_revision).expect_err("stale revision expected");
        assert!(error.contains("STALE_STATE_REVISION"));
        assert_eq!(session.last_ack_sequence(), 0);

        let valid = request(&session, 1, vec![NativeSessionOperation::Undo]);
        session.execute_frame(valid).expect("first sequence must be accepted");
        let replay = NativeSessionRequest {
            protocol_version: 1,
            session_id: session.session_id().to_string(),
            sequence: 1,
            expected_state_revision: session.state_revision(),
            expected_document_generation: 0,
            operations: vec![NativeSessionOperation::Undo],
        };
        let error = session.execute_frame(replay).expect_err("sequence replay expected");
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
        session.execute_frame(request(&session, 1, vec![create]))
            .expect("create document must execute");
        let baseline_hash = session.engine.get_telemetry_snapshot().canvas_pixel_hash;

        let cancellation = NativeSessionRequest {
            protocol_version: 1,
            session_id: session.session_id().to_string(),
            sequence: 2,
            expected_state_revision: session.state_revision(),
            expected_document_generation: 1,
            operations: vec![
                NativeSessionOperation::PointerDown { sample: wire_sample(40.0, 40.0, 0.0) },
                NativeSessionOperation::PointerMoveBatch { samples: vec![wire_sample(70.0, 70.0, 8.0)] },
                NativeSessionOperation::PointerCancel,
            ],
        };
        session.execute_frame(cancellation).expect("cancelled stroke frame must execute");
        assert_eq!(session.engine.get_telemetry_snapshot().canvas_pixel_hash, baseline_hash);

        let mixed = NativeSessionRequest {
            protocol_version: 1,
            session_id: session.session_id().to_string(),
            sequence: 3,
            expected_state_revision: session.state_revision(),
            expected_document_generation: 1,
            operations: vec![
                NativeSessionOperation::ImportLumen { json: "{}".to_string() },
                NativeSessionOperation::Undo,
            ],
        };
        let error = session.execute_frame(mixed).expect_err("import must be isolated");
        assert!(error.contains("IMPORT_MUST_BE_ISOLATED"));
        assert_eq!(session.last_ack_sequence(), 2);
        assert_eq!(session.engine.get_telemetry_snapshot().canvas_pixel_hash, baseline_hash);
    }
}


#[cfg(test)]
mod native_session_lifecycle_tests {
    use super::*;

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
        session.execute_frame(request(&session, 1, 0, operations))
            .expect("document creation and committed stroke must execute");

        let committed_hash = session.engine.get_telemetry_snapshot().canvas_pixel_hash;
        let lumen_json = session.export_document().expect("open document must export");
        assert!(lumen_json.contains("Native owner lifecycle roundtrip"));

        session.execute_frame(request(
            &session,
            2,
            1,
            vec![NativeSessionOperation::CloseDocument],
        )).expect("document close must execute");
        assert!(!session.engine.context().has_open_document);
        let closed_hash = session.engine.get_telemetry_snapshot().canvas_pixel_hash;
        assert_ne!(closed_hash, committed_hash);

        session.execute_frame(request(
            &session,
            3,
            2,
            vec![NativeSessionOperation::ImportLumen { json: lumen_json }],
        )).expect("exported document must import");

        assert!(session.engine.context().has_open_document);
        assert_eq!(session.document_generation, 3);
        assert_eq!(session.engine.get_telemetry_snapshot().canvas_pixel_hash, committed_hash);
        assert_eq!(session.last_ack_sequence(), 3);
        assert_eq!(session.state_revision(), 3);
    }

    #[test]
    fn export_without_an_open_document_returns_a_protocol_error() {
        let session = NativeEngineSession::new();
        let error = session.export_document().expect_err("closed session cannot export");
        assert!(error.contains("NO_OPEN_DOCUMENT"));
    }
}
