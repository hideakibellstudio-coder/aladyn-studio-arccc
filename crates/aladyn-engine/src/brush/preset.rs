//! ARCcC Pillar 1 - Core Level 7: Brush Preset Engine
//! Curated beginner-friendly and pro-grade brush presets with pressure dynamics,
//! stabilizer settings, texture grain, physical material engines, and wet pigment mixing.

use crate::math::BezierLutCurve;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrushCategory {
    #[serde(alias = "Sketch")]
    Sketch,
    #[serde(alias = "Ink")]
    Ink,
    #[serde(alias = "Paint")]
    Paint,
    #[serde(alias = "Airbrush")]
    Airbrush,
    #[serde(alias = "Eraser")]
    Eraser,
    #[serde(alias = "Pixel")]
    Pixel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineType {
    #[serde(alias = "Standard")]
    Standard,
    #[serde(alias = "Pencil")]
    Pencil,
    #[serde(alias = "Inker")]
    Inker,
    #[serde(alias = "Marker")]
    Marker,
    #[serde(alias = "Watercolor")]
    Watercolor,
    #[serde(alias = "OilImpasto")]
    OilImpasto,
    #[serde(alias = "Eraser")]
    Eraser,
    #[serde(alias = "Smudge")]
    Smudge,
    #[serde(alias = "Blur")]
    Blur,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PencilParams {
    #[serde(alias = "graphite_hardness")]
    pub graphite_hardness: f64,
    #[serde(alias = "tilt_shading_enabled")]
    pub tilt_shading_enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkerParams {
    #[serde(alias = "solvent_wetness")]
    pub solvent_wetness: f64,
    #[serde(alias = "edge_darkening")]
    pub edge_darkening: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatercolorParams {
    #[serde(alias = "water_level")]
    pub water_level: f64,
    #[serde(alias = "pigment_bleed")]
    pub pigment_bleed: f64,
    #[serde(alias = "fringe_intensity")]
    pub fringe_intensity: f64,
    pub granulation: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OilImpastoParams {
    #[serde(alias = "impasto_depth")]
    pub impasto_depth: f64,
    #[serde(alias = "bristle_grooves")]
    pub bristle_grooves: f64,
    #[serde(alias = "specular_brilliance")]
    pub specular_brilliance: f64,
    pub viscosity: f64,
    /// Stroke-distance pigment depletion strength: 0 keeps an infinite load; 1 depletes fastest.
    #[serde(alias = "paint_depletion")]
    pub paint_depletion: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmudgeParams {
    #[serde(alias = "mix_ratio")]
    pub mix_ratio: f64,
    #[serde(alias = "color_pickup")]
    pub color_pickup: f64,
    #[serde(alias = "smudge_stretch")]
    pub smudge_stretch: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlurParams {
    #[serde(alias = "blur_radius")]
    pub blur_radius: f64,
    #[serde(alias = "blur_strength")]
    pub blur_strength: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrushPreset {
    pub id: String,
    pub name_key: String,
    pub default_name: String,
    pub category: BrushCategory,
    pub engine_type: EngineType,
    pub tip_shape_id: String,
    pub size_px: f64,
    pub min_size_ratio: f64,
    pub min_opacity_ratio: f64,
    /// Stroke-wide opacity ceiling in [0,1]; zero disables pigment deposition.
    pub opacity: f64,
    /// Per-dab deposition rate in [0,1]; zero disables pigment deposition.
    pub flow: f64,
    pub hardness: f64,
    pub spacing_ratio: f64,
    pub stabilizer: f64,
    pub stabilizer_enabled: bool,
    pub roundness: f64,
    pub angle_deg: f64,
    pub follow_trajectory: bool,
    pub pressure_size: bool,
    pub pressure_opacity: bool,
    pub texture_id: String,
    pub texture_strength: f64,
    pub wet_mix: f64,
    pub is_eraser: bool,

    pub pressure_size_curve: Option<BezierLutCurve>,
    pub pressure_flow_curve: Option<BezierLutCurve>,
    pub velocity_size_curve: Option<BezierLutCurve>,
    /// Minimum size multiplier when the velocity-size sensor reaches its lowest curve output.
    #[serde(default = "default_min_velocity_size_ratio")]
    pub min_velocity_size_ratio: f64,

    pub velocity_to_flow: f64,
    pub scatter_count: usize,
    pub scatter_radius: f64,

    pub end_taper_mode: String,
    pub end_taper_length: f64,

    pub pencil_params: Option<PencilParams>,
    pub marker_params: Option<MarkerParams>,
    pub watercolor_params: Option<WatercolorParams>,
    pub oil_params: Option<OilImpastoParams>,
    pub smudge_params: Option<SmudgeParams>,
    pub blur_params: Option<BlurParams>,
}

fn default_min_velocity_size_ratio() -> f64 {
    0.1
}

impl BrushPreset {
    /// Validates material settings before they become accepted engine state.
    /// Renderers may clamp defensively, but persisted values must match their effective range.
    pub fn validate_material_parameters(&self) -> Result<(), &'static str> {
        let in_unit_interval = |value: f64| value.is_finite() && (0.0..=1.0).contains(&value);

        if !in_unit_interval(self.min_velocity_size_ratio) {
            return Err("minVelocitySizeRatio must be finite and in [0,1]");
        }
        if !in_unit_interval(self.texture_strength) {
            return Err("textureStrength must be finite and in [0,1]");
        }

        if let Some(parameters) = self.pencil_params.as_ref() {
            if !in_unit_interval(parameters.graphite_hardness) {
                return Err("pencilParams.graphiteHardness must be finite and in [0,1]");
            }
        }
        if let Some(parameters) = self.marker_params.as_ref() {
            if !in_unit_interval(parameters.solvent_wetness)
                || !in_unit_interval(parameters.edge_darkening)
            {
                return Err("markerParams values must be finite and in [0,1]");
            }
        }
        if let Some(parameters) = self.watercolor_params.as_ref() {
            if !in_unit_interval(parameters.water_level)
                || !in_unit_interval(parameters.pigment_bleed)
                || !in_unit_interval(parameters.fringe_intensity)
                || !in_unit_interval(parameters.granulation)
            {
                return Err("watercolorParams values must be finite and in [0,1]");
            }
        }
        if let Some(parameters) = self.oil_params.as_ref() {
            if !in_unit_interval(parameters.impasto_depth)
                || !in_unit_interval(parameters.bristle_grooves)
                || !in_unit_interval(parameters.specular_brilliance)
                || !in_unit_interval(parameters.viscosity)
                || !in_unit_interval(parameters.paint_depletion)
            {
                return Err("oilParams values must be finite and in [0,1]");
            }
        }
        if let Some(parameters) = self.smudge_params.as_ref() {
            if !in_unit_interval(parameters.mix_ratio)
                || !in_unit_interval(parameters.color_pickup)
                || !in_unit_interval(parameters.smudge_stretch)
            {
                return Err("smudgeParams values must be finite and in [0,1]");
            }
        }
        if let Some(parameters) = self.blur_params.as_ref() {
            if !parameters.blur_radius.is_finite()
                || !(1.0..=5.0).contains(&parameters.blur_radius)
                || !in_unit_interval(parameters.blur_strength)
            {
                return Err("blurParams.blurRadius must be in [1,5] and blurStrength in [0,1]");
            }
        }

        Ok(())
    }
}

impl Default for BrushPreset {
    fn default() -> Self {
        Self {
            id: "standard-fallback".to_string(),
            name_key: "brush.standard".to_string(),
            default_name: "Standard Brush".to_string(),
            category: BrushCategory::Paint,
            engine_type: EngineType::Standard,
            tip_shape_id: "round".to_string(),
            size_px: 20.0,
            min_size_ratio: 0.25,
            min_opacity_ratio: 0.0,
            opacity: 1.0,
            flow: 1.0,
            hardness: 0.8,
            spacing_ratio: 0.1,
            stabilizer: 0.2,
            stabilizer_enabled: true,
            roundness: 1.0,
            angle_deg: 0.0,
            follow_trajectory: false,
            pressure_size: true,
            pressure_opacity: true,
            texture_id: "none".to_string(),
            texture_strength: 0.0,
            wet_mix: 0.0,
            is_eraser: false,
            pressure_size_curve: None,
            pressure_flow_curve: None,
            velocity_size_curve: None,
            min_velocity_size_ratio: default_min_velocity_size_ratio(),
            velocity_to_flow: 0.0,
            scatter_count: 1,
            scatter_radius: 1.0,
            end_taper_mode: "none".to_string(),
            end_taper_length: 20.0,
            pencil_params: None,
            marker_params: None,
            watercolor_params: None,
            oil_params: None,
            smudge_params: None,
            blur_params: None,
        }
    }
}

#[allow(non_snake_case)]
pub fn DEFAULT_BRUSH_PRESETS() -> Vec<BrushPreset> {
    get_default_brush_presets()
}

pub fn get_default_brush_presets() -> Vec<BrushPreset> {
    vec![
        BrushPreset {
            id: "g-pen-ink".to_string(),
            name_key: "brush.gPenInk".to_string(),
            default_name: "G-Pen Lineart".to_string(),
            category: BrushCategory::Ink,
            engine_type: EngineType::Inker,
            size_px: 12.0,
            min_size_ratio: 0.0,
            min_opacity_ratio: 1.0,
            opacity: 1.0,
            flow: 1.0,
            hardness: 0.98,
            spacing_ratio: 0.05,
            stabilizer: 0.20,
            stabilizer_enabled: true,
            roundness: 1.0,
            angle_deg: 0.0,
            follow_trajectory: false,
            pressure_size: true,
            pressure_opacity: false,
            texture_id: "none".to_string(),
            texture_strength: 0.0,
            wet_mix: 0.0,
            is_eraser: false,
            end_taper_mode: "none".to_string(),
            ..Default::default()
        },
        BrushPreset {
            id: "hb-pencil-sketch".to_string(),
            name_key: "brush.hbPencil".to_string(),
            default_name: "2B Graphite Pencil".to_string(),
            category: BrushCategory::Sketch,
            engine_type: EngineType::Pencil,
            size_px: 8.0,
            min_size_ratio: 0.1,
            min_opacity_ratio: 0.0,
            opacity: 0.85,
            flow: 0.75,
            hardness: 0.45,
            spacing_ratio: 0.08,
            stabilizer: 0.15,
            stabilizer_enabled: true,
            roundness: 0.95,
            angle_deg: 35.0,
            follow_trajectory: false,
            pressure_size: true,
            pressure_opacity: true,
            texture_id: "charcoal-tooth".to_string(),
            texture_strength: 0.85,
            wet_mix: 0.0,
            is_eraser: false,
            end_taper_mode: "none".to_string(),
            pencil_params: Some(PencilParams {
                graphite_hardness: 0.45,
                tilt_shading_enabled: true,
            }),
            ..Default::default()
        },
        BrushPreset {
            id: "soft-airbrush".to_string(),
            name_key: "brush.softAirbrush".to_string(),
            default_name: "Soft Studio Airbrush".to_string(),
            category: BrushCategory::Airbrush,
            engine_type: EngineType::Standard,
            size_px: 50.0,
            min_size_ratio: 0.35,
            min_opacity_ratio: 0.0,
            opacity: 0.65,
            flow: 0.45,
            hardness: 0.0,
            spacing_ratio: 0.08,
            stabilizer: 0.10,
            stabilizer_enabled: true,
            roundness: 1.0,
            angle_deg: 0.0,
            follow_trajectory: false,
            pressure_size: true,
            pressure_opacity: true,
            texture_id: "none".to_string(),
            texture_strength: 0.0,
            wet_mix: 0.0,
            is_eraser: false,
            end_taper_mode: "none".to_string(),
            ..Default::default()
        },
        BrushPreset {
            id: "flat-oil-impasto".to_string(),
            name_key: "brush.flatOil".to_string(),
            default_name: "Flat Oil Impasto".to_string(),
            category: BrushCategory::Paint,
            engine_type: EngineType::OilImpasto,
            size_px: 36.0,
            min_size_ratio: 0.3,
            min_opacity_ratio: 0.4,
            opacity: 0.95,
            flow: 0.85,
            hardness: 0.75,
            spacing_ratio: 0.08,
            stabilizer: 0.20,
            stabilizer_enabled: true,
            roundness: 0.45,
            angle_deg: 45.0,
            follow_trajectory: true,
            pressure_size: true,
            pressure_opacity: false,
            texture_id: "canvas-weave".to_string(),
            texture_strength: 0.65,
            wet_mix: 0.35,
            is_eraser: false,
            end_taper_mode: "none".to_string(),
            oil_params: Some(OilImpastoParams {
                impasto_depth: 0.65,
                bristle_grooves: 0.55,
                specular_brilliance: 0.45,
                viscosity: 0.75,
                paint_depletion: 0.15,
            }),
            ..Default::default()
        },
        BrushPreset {
            id: "watercolor-wash".to_string(),
            name_key: "brush.watercolorWash".to_string(),
            default_name: "Watercolor Wash".to_string(),
            category: BrushCategory::Paint,
            engine_type: EngineType::Watercolor,
            size_px: 40.0,
            min_size_ratio: 0.2,
            min_opacity_ratio: 0.0,
            opacity: 0.7,
            flow: 0.5,
            hardness: 0.4,
            spacing_ratio: 0.08,
            stabilizer: 0.25,
            stabilizer_enabled: true,
            roundness: 0.9,
            angle_deg: 0.0,
            follow_trajectory: false,
            pressure_size: true,
            pressure_opacity: true,
            texture_id: "cold-press".to_string(),
            texture_strength: 0.8,
            wet_mix: 0.6,
            is_eraser: false,
            end_taper_mode: "none".to_string(),
            watercolor_params: Some(WatercolorParams {
                water_level: 0.65,
                pigment_bleed: 0.35,
                fringe_intensity: 0.6,
                granulation: 0.5,
            }),
            ..Default::default()
        },
        BrushPreset {
            id: "copic-marker".to_string(),
            name_key: "brush.marker".to_string(),
            default_name: "Copic Chisel Marker".to_string(),
            category: BrushCategory::Ink,
            engine_type: EngineType::Marker,
            size_px: 28.0,
            min_size_ratio: 0.5,
            min_opacity_ratio: 0.5,
            opacity: 0.85,
            flow: 0.9,
            hardness: 0.85,
            spacing_ratio: 0.06,
            stabilizer: 0.15,
            stabilizer_enabled: true,
            roundness: 0.4,
            angle_deg: 60.0,
            follow_trajectory: false,
            pressure_size: false,
            pressure_opacity: true,
            texture_id: "none".to_string(),
            texture_strength: 0.0,
            wet_mix: 0.0,
            is_eraser: false,
            end_taper_mode: "none".to_string(),
            marker_params: Some(MarkerParams {
                solvent_wetness: 0.35,
                edge_darkening: 0.45,
            }),
            ..Default::default()
        },
        BrushPreset {
            id: "smudge-blender".to_string(),
            name_key: "brush.smudge".to_string(),
            default_name: "Smudge / Esfuminho".to_string(),
            category: BrushCategory::Paint,
            engine_type: EngineType::Smudge,
            size_px: 30.0,
            min_size_ratio: 0.2,
            min_opacity_ratio: 1.0,
            opacity: 1.0,
            flow: 0.8,
            hardness: 0.5,
            spacing_ratio: 0.06,
            stabilizer: 0.25,
            stabilizer_enabled: true,
            roundness: 1.0,
            angle_deg: 0.0,
            follow_trajectory: false,
            pressure_size: true,
            pressure_opacity: false,
            texture_id: "none".to_string(),
            texture_strength: 0.0,
            wet_mix: 0.75,
            is_eraser: false,
            end_taper_mode: "none".to_string(),
            smudge_params: Some(SmudgeParams {
                mix_ratio: 0.75,
                color_pickup: 0.55,
                smudge_stretch: 0.85,
            }),
            ..Default::default()
        },
        BrushPreset {
            id: "pyramid-blur".to_string(),
            name_key: "brush.blur".to_string(),
            default_name: "Defocus Blur Tool".to_string(),
            category: BrushCategory::Paint,
            engine_type: EngineType::Blur,
            size_px: 45.0,
            min_size_ratio: 0.3,
            min_opacity_ratio: 1.0,
            opacity: 0.85,
            flow: 0.75,
            hardness: 0.35,
            spacing_ratio: 0.08,
            stabilizer: 0.15,
            stabilizer_enabled: true,
            roundness: 1.0,
            angle_deg: 0.0,
            follow_trajectory: false,
            pressure_size: true,
            pressure_opacity: true,
            texture_id: "none".to_string(),
            texture_strength: 0.0,
            wet_mix: 0.0,
            is_eraser: false,
            end_taper_mode: "none".to_string(),
            blur_params: Some(BlurParams {
                blur_radius: 2.0,
                blur_strength: 0.8,
            }),
            ..Default::default()
        },
        BrushPreset {
            id: "precision-eraser".to_string(),
            name_key: "brush.eraser".to_string(),
            default_name: "Precision Eraser".to_string(),
            category: BrushCategory::Eraser,
            engine_type: EngineType::Eraser,
            size_px: 24.0,
            min_size_ratio: 0.1,
            min_opacity_ratio: 0.0,
            opacity: 1.0,
            flow: 1.0,
            hardness: 0.9,
            spacing_ratio: 0.08,
            stabilizer: 0.15,
            stabilizer_enabled: true,
            roundness: 1.0,
            angle_deg: 0.0,
            follow_trajectory: false,
            pressure_size: true,
            pressure_opacity: true,
            texture_id: "none".to_string(),
            texture_strength: 0.0,
            wet_mix: 0.0,
            is_eraser: true,
            end_taper_mode: "none".to_string(),
            ..Default::default()
        },
    ]
}

#[derive(Clone)]
pub struct BrushPresetEngine {
    presets: Vec<BrushPreset>,
}

impl Default for BrushPresetEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl BrushPresetEngine {
    pub fn new() -> Self {
        Self {
            presets: DEFAULT_BRUSH_PRESETS(),
        }
    }

    pub fn get_preset(&self, id: &str) -> BrushPreset {
        self.presets
            .iter()
            .find(|p| p.id == id)
            .cloned()
            .unwrap_or_else(|| self.presets[0].clone())
    }

    pub fn list_presets(&self) -> Vec<BrushPreset> {
        self.presets.clone()
    }

    pub fn set_preset(&mut self, preset: BrushPreset) {
        if let Some(idx) = self.presets.iter().position(|p| p.id == preset.id) {
            self.presets[idx] = preset;
        } else {
            self.presets.push(preset);
        }
    }
}
