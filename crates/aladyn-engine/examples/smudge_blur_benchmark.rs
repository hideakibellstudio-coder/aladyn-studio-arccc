use aladyn_engine::brush::materials::StrokeInkLedger;
use aladyn_engine::brush::materials::{MaterialProfilingSnapshot, MaterialRenderContext};
use aladyn_engine::brush::{
    BlurParams, BrushEngine, BrushMaterialSession, BrushPreset, BrushPresetEngine, EngineType,
    MarkerParams, SmudgeParams, WatercolorParams,
};
use aladyn_engine::canvas::SparseTileGrid;
use aladyn_engine::utils::{ColorRGBA, PixelFormat, PointerSample, Rect, SymmetryMode};
use serde::Serialize;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

const WIDTH: usize = 256;
const HEIGHT: usize = 192;
const PATH_TABLE_SIZE: usize = 8192;
const WARMUP_RUNS: usize = 1;
const MEASURED_RUNS: usize = 5;

#[derive(Clone, Copy)]
enum Tool {
    Smudge,
    Blur,
    Standard,
    Pencil,
    Marker,
    Inker,
    Eraser,
    Watercolor,
}

impl Tool {
    fn id(self) -> &'static str {
        match self {
            Self::Smudge => "smudge",
            Self::Blur => "blur",
            Self::Standard => "standard",
            Self::Pencil => "pencil",
            Self::Marker => "marker",
            Self::Inker => "inker",
            Self::Eraser => "eraser",
            Self::Watercolor => "watercolor",
        }
    }

    fn preset_id(self) -> &'static str {
        match self {
            Self::Smudge => "smudge-blender",
            Self::Blur => "pyramid-blur",
            Self::Standard => "standard-fallback",
            Self::Pencil => "hb-pencil-sketch",
            Self::Marker => "copic-marker",
            Self::Inker => "g-pen-ink",
            Self::Eraser => "precision-eraser",
            Self::Watercolor => "watercolor-wash",
        }
    }
}

#[derive(Clone, Copy)]
enum SceneKind {
    FineLine,
    TwoColorBoundary,
    FlatField,
    TransparentEdge,
}

#[derive(Clone, Copy)]
struct SceneSpec {
    id: &'static str,
    kind: SceneKind,
    reverse: bool,
}

const SCENES: [SceneSpec; 5] = [
    SceneSpec {
        id: "fine-line-forward",
        kind: SceneKind::FineLine,
        reverse: false,
    },
    SceneSpec {
        id: "two-color-boundary-ltr",
        kind: SceneKind::TwoColorBoundary,
        reverse: false,
    },
    SceneSpec {
        id: "two-color-boundary-rtl",
        kind: SceneKind::TwoColorBoundary,
        reverse: true,
    },
    SceneSpec {
        id: "flat-field",
        kind: SceneKind::FlatField,
        reverse: false,
    },
    SceneSpec {
        id: "transparent-edge",
        kind: SceneKind::TransparentEdge,
        reverse: false,
    },
];

#[derive(Clone, Copy)]
struct Variant {
    id: &'static str,
    size_px: f64,
    spacing_ratio: f64,
    mix_ratio: f64,
    color_pickup: f64,
    smudge_stretch: f64,
    blur_radius: f64,
    blur_strength: f64,
    standard_hardness: f64,
    standard_flow: f64,
    standard_texture_strength: f64,
    pencil_graphite_hardness: f64,
    pencil_pressure: f64,
    pencil_texture_strength: f64,
    marker_solvent_wetness: f64,
    marker_edge_darkening: f64,
    marker_brush_hardness: f64,
    marker_opacity: f64,
    watercolor_water_level: f64,
    watercolor_pigment_bleed: f64,
    watercolor_fringe_intensity: f64,
    watercolor_granulation: f64,
    inker_pressure: f64,
    inker_hardness: f64,
    inker_roundness: f64,
    inker_opacity: f64,
    inker_wet_mix: f64,
    inker_min_opacity_ratio: f64,
    inker_pressure_size: bool,
    inker_pressure_opacity: bool,
    inker_tip_shape: &'static str,
    eraser: Option<EraserVariant>,
}

#[derive(Clone, Copy)]
struct EraserVariant {
    pressure: f64,
    hardness: f64,
    roundness: f64,
    opacity: f64,
    min_size_ratio: f64,
    min_opacity_ratio: f64,
    pressure_size: bool,
    pressure_opacity: bool,
    tip_shape: &'static str,
    angle_deg: f64,
    texture_strength: f64,
}

const fn smudge_variant(
    id: &'static str,
    spacing: f64,
    mix: f64,
    pickup: f64,
    stretch: f64,
) -> Variant {
    Variant {
        id,
        size_px: 30.0,
        spacing_ratio: spacing,
        mix_ratio: mix,
        color_pickup: pickup,
        smudge_stretch: stretch,
        blur_radius: 2.0,
        blur_strength: 0.8,
        standard_hardness: 0.8,
        standard_flow: 0.75,
        standard_texture_strength: 0.0,
        pencil_graphite_hardness: 0.45,
        pencil_pressure: 0.85,
        pencil_texture_strength: 0.85,
        marker_solvent_wetness: 0.35,
        marker_edge_darkening: 0.45,
        marker_brush_hardness: 0.85,
        marker_opacity: 0.85,
        watercolor_water_level: 0.65,
        watercolor_pigment_bleed: 0.35,
        watercolor_fringe_intensity: 0.6,
        watercolor_granulation: 0.5,
        inker_pressure: 1.0,
        inker_hardness: 0.98,
        inker_roundness: 1.0,
        inker_opacity: 1.0,
        inker_wet_mix: 0.0,
        inker_min_opacity_ratio: 1.0,
        inker_pressure_size: true,
        inker_pressure_opacity: false,
        inker_tip_shape: "round",
        eraser: None,
    }
}

const fn blur_variant(
    id: &'static str,
    size: f64,
    spacing: f64,
    radius: f64,
    strength: f64,
) -> Variant {
    Variant {
        id,
        size_px: size,
        spacing_ratio: spacing,
        mix_ratio: 0.75,
        color_pickup: 0.55,
        smudge_stretch: 0.85,
        blur_radius: radius,
        blur_strength: strength,
        standard_hardness: 0.8,
        standard_flow: 0.75,
        standard_texture_strength: 0.0,
        pencil_graphite_hardness: 0.45,
        pencil_pressure: 0.85,
        pencil_texture_strength: 0.85,
        marker_solvent_wetness: 0.35,
        marker_edge_darkening: 0.45,
        marker_brush_hardness: 0.85,
        marker_opacity: 0.85,
        watercolor_water_level: 0.65,
        watercolor_pigment_bleed: 0.35,
        watercolor_fringe_intensity: 0.6,
        watercolor_granulation: 0.5,
        inker_pressure: 1.0,
        inker_hardness: 0.98,
        inker_roundness: 1.0,
        inker_opacity: 1.0,
        inker_wet_mix: 0.0,
        inker_min_opacity_ratio: 1.0,
        inker_pressure_size: true,
        inker_pressure_opacity: false,
        inker_tip_shape: "round",
        eraser: None,
    }
}

// Every variant changes exactly one material control from the built-in preset baseline.
const SMUDGE_VARIANTS: [Variant; 9] = [
    smudge_variant("baseline", 0.06, 0.75, 0.55, 0.85),
    smudge_variant("mix-low", 0.06, 0.35, 0.55, 0.85),
    smudge_variant("mix-high", 0.06, 0.95, 0.55, 0.85),
    smudge_variant("pickup-low", 0.06, 0.75, 0.25, 0.85),
    smudge_variant("pickup-high", 0.06, 0.75, 0.85, 0.85),
    smudge_variant("stretch-low", 0.06, 0.75, 0.55, 0.35),
    smudge_variant("stretch-high", 0.06, 0.75, 0.55, 0.95),
    smudge_variant("spacing-dense", 0.04, 0.75, 0.55, 0.85),
    smudge_variant("spacing-sparse", 0.20, 0.75, 0.55, 0.85),
];

const fn standard_variant(
    id: &'static str,
    size: f64,
    spacing: f64,
    hardness: f64,
    flow: f64,
    texture_strength: f64,
) -> Variant {
    Variant {
        id,
        size_px: size,
        spacing_ratio: spacing,
        mix_ratio: 0.75,
        color_pickup: 0.55,
        smudge_stretch: 0.85,
        blur_radius: 2.0,
        blur_strength: 0.8,
        standard_hardness: hardness,
        standard_flow: flow,
        standard_texture_strength: texture_strength,
        pencil_graphite_hardness: 0.45,
        pencil_pressure: 0.85,
        pencil_texture_strength: 0.85,
        marker_solvent_wetness: 0.35,
        marker_edge_darkening: 0.45,
        marker_brush_hardness: 0.85,
        marker_opacity: 0.85,
        watercolor_water_level: 0.65,
        watercolor_pigment_bleed: 0.35,
        watercolor_fringe_intensity: 0.6,
        watercolor_granulation: 0.5,
        inker_pressure: 1.0,
        inker_hardness: 0.98,
        inker_roundness: 1.0,
        inker_opacity: 1.0,
        inker_wet_mix: 0.0,
        inker_min_opacity_ratio: 1.0,
        inker_pressure_size: true,
        inker_pressure_opacity: false,
        inker_tip_shape: "round",
        eraser: None,
    }
}

// Each Standard variant changes one material control from the hard-round baseline.
const STANDARD_VARIANTS: [Variant; 9] = [
    standard_variant("baseline", 30.0, 0.08, 0.80, 0.75, 0.0),
    standard_variant("soft-airbrush", 30.0, 0.08, 0.00, 0.75, 0.0),
    standard_variant("soft-hardness-transition", 30.0, 0.08, 0.49, 0.75, 0.0),
    standard_variant("hard-tip", 30.0, 0.08, 0.98, 0.75, 0.0),
    standard_variant("flow-low", 30.0, 0.08, 0.80, 0.25, 0.0),
    standard_variant("flow-full", 30.0, 0.08, 0.80, 1.00, 0.0),
    standard_variant("paper-cold-press", 30.0, 0.08, 0.80, 0.75, 0.65),
    standard_variant("spacing-dense", 30.0, 0.04, 0.80, 0.75, 0.0),
    standard_variant("diameter-large", 72.0, 0.08, 0.80, 0.75, 0.0),
];
const fn pencil_variant(
    id: &'static str,
    size: f64,
    spacing: f64,
    graphite_hardness: f64,
    pressure: f64,
    texture_strength: f64,
) -> Variant {
    Variant {
        id,
        size_px: size,
        spacing_ratio: spacing,
        mix_ratio: 0.75,
        color_pickup: 0.55,
        smudge_stretch: 0.85,
        blur_radius: 2.0,
        blur_strength: 0.8,
        standard_hardness: 0.8,
        standard_flow: 0.75,
        standard_texture_strength: 0.0,
        pencil_graphite_hardness: graphite_hardness,
        pencil_pressure: pressure,
        pencil_texture_strength: texture_strength,
        marker_solvent_wetness: 0.35,
        marker_edge_darkening: 0.45,
        marker_brush_hardness: 0.85,
        marker_opacity: 0.85,
        watercolor_water_level: 0.65,
        watercolor_pigment_bleed: 0.35,
        watercolor_fringe_intensity: 0.6,
        watercolor_granulation: 0.5,
        inker_pressure: 1.0,
        inker_hardness: 0.98,
        inker_roundness: 1.0,
        inker_opacity: 1.0,
        inker_wet_mix: 0.0,
        inker_min_opacity_ratio: 1.0,
        inker_pressure_size: true,
        inker_pressure_opacity: false,
        inker_tip_shape: "round",
        eraser: None,
    }
}

// Each Pencil variant changes one physical control from the built-in HB baseline.
const PENCIL_VARIANTS: [Variant; 9] = [
    pencil_variant("baseline", 8.0, 0.08, 0.45, 0.85, 0.85),
    pencil_variant("graphite-soft", 8.0, 0.08, 0.10, 0.85, 0.85),
    pencil_variant("graphite-hard", 8.0, 0.08, 0.90, 0.85, 0.85),
    pencil_variant("pressure-light", 8.0, 0.08, 0.45, 0.30, 0.85),
    pencil_variant("pressure-firm", 8.0, 0.08, 0.45, 1.00, 0.85),
    pencil_variant("paper-tooth-low", 8.0, 0.08, 0.45, 0.85, 0.35),
    pencil_variant("paper-tooth-high", 8.0, 0.08, 0.45, 0.85, 1.00),
    pencil_variant("spacing-dense", 8.0, 0.04, 0.45, 0.85, 0.85),
    pencil_variant("diameter-large", 20.0, 0.08, 0.45, 0.85, 0.85),
];

const fn marker_variant(
    id: &'static str,
    size: f64,
    spacing: f64,
    solvent_wetness: f64,
    edge_darkening: f64,
    brush_hardness: f64,
    opacity: f64,
) -> Variant {
    Variant {
        id,
        size_px: size,
        spacing_ratio: spacing,
        mix_ratio: 0.75,
        color_pickup: 0.55,
        smudge_stretch: 0.85,
        blur_radius: 2.0,
        blur_strength: 0.8,
        standard_hardness: 0.8,
        standard_flow: 0.75,
        standard_texture_strength: 0.0,
        pencil_graphite_hardness: 0.45,
        pencil_pressure: 0.85,
        pencil_texture_strength: 0.85,
        marker_solvent_wetness: solvent_wetness,
        marker_edge_darkening: edge_darkening,
        marker_brush_hardness: brush_hardness,
        marker_opacity: opacity,
        watercolor_water_level: 0.65,
        watercolor_pigment_bleed: 0.35,
        watercolor_fringe_intensity: 0.6,
        watercolor_granulation: 0.5,
        inker_pressure: 1.0,
        inker_hardness: 0.98,
        inker_roundness: 1.0,
        inker_opacity: 1.0,
        inker_wet_mix: 0.0,
        inker_min_opacity_ratio: 1.0,
        inker_pressure_size: true,
        inker_pressure_opacity: false,
        inker_tip_shape: "round",
        eraser: None,
    }
}

const MARKER_VARIANTS: [Variant; 9] = [
    marker_variant("baseline", 28.0, 0.06, 0.35, 0.45, 0.85, 0.85),
    marker_variant("solvent-dry", 28.0, 0.06, 0.00, 0.45, 0.85, 0.85),
    marker_variant("solvent-wet", 28.0, 0.06, 1.00, 0.45, 0.85, 0.85),
    marker_variant("rim-disabled", 28.0, 0.06, 0.35, 0.00, 0.85, 0.85),
    marker_variant("rim-strong", 28.0, 0.06, 0.35, 1.00, 0.85, 0.85),
    marker_variant("nib-soft", 28.0, 0.06, 0.35, 0.45, 0.20, 0.85),
    marker_variant("opacity-light", 28.0, 0.06, 0.35, 0.45, 0.85, 0.35),
    marker_variant("spacing-dense", 28.0, 0.03, 0.35, 0.45, 0.85, 0.85),
    marker_variant("diameter-large", 56.0, 0.06, 0.35, 0.45, 0.85, 0.85),
];

const fn watercolor_variant(
    id: &'static str,
    size: f64,
    spacing: f64,
    water_level: f64,
    pigment_bleed: f64,
    fringe_intensity: f64,
    granulation: f64,
) -> Variant {
    Variant {
        id,
        size_px: size,
        spacing_ratio: spacing,
        mix_ratio: 0.75,
        color_pickup: 0.55,
        smudge_stretch: 0.85,
        blur_radius: 2.0,
        blur_strength: 0.8,
        standard_hardness: 0.8,
        standard_flow: 0.75,
        standard_texture_strength: 0.0,
        pencil_graphite_hardness: 0.45,
        pencil_pressure: 0.85,
        pencil_texture_strength: 0.85,
        marker_solvent_wetness: 0.35,
        marker_edge_darkening: 0.45,
        marker_brush_hardness: 0.85,
        marker_opacity: 0.85,
        watercolor_water_level: water_level,
        watercolor_pigment_bleed: pigment_bleed,
        watercolor_fringe_intensity: fringe_intensity,
        watercolor_granulation: granulation,
        inker_pressure: 1.0,
        inker_hardness: 0.98,
        inker_roundness: 1.0,
        inker_opacity: 1.0,
        inker_wet_mix: 0.0,
        inker_min_opacity_ratio: 1.0,
        inker_pressure_size: true,
        inker_pressure_opacity: false,
        inker_tip_shape: "round",
        eraser: None,
    }
}

const fn inker_variant(
    id: &'static str,
    size: f64,
    spacing: f64,
    pressure: f64,
    hardness: f64,
    roundness: f64,
    opacity: f64,
    wet_mix: f64,
    min_opacity_ratio: f64,
    pressure_size: bool,
    pressure_opacity: bool,
    tip_shape: &'static str,
) -> Variant {
    Variant {
        id,
        size_px: size,
        spacing_ratio: spacing,
        mix_ratio: 0.75,
        color_pickup: 0.55,
        smudge_stretch: 0.85,
        blur_radius: 2.0,
        blur_strength: 0.8,
        standard_hardness: 0.8,
        standard_flow: 0.75,
        standard_texture_strength: 0.0,
        pencil_graphite_hardness: 0.45,
        pencil_pressure: 0.85,
        pencil_texture_strength: 0.85,
        marker_solvent_wetness: 0.35,
        marker_edge_darkening: 0.45,
        marker_brush_hardness: 0.85,
        marker_opacity: 0.85,
        watercolor_water_level: 0.65,
        watercolor_pigment_bleed: 0.35,
        watercolor_fringe_intensity: 0.6,
        watercolor_granulation: 0.5,
        inker_pressure: pressure,
        inker_hardness: hardness,
        inker_roundness: roundness,
        inker_opacity: opacity,
        inker_wet_mix: wet_mix,
        inker_min_opacity_ratio: min_opacity_ratio,
        inker_pressure_size: pressure_size,
        inker_pressure_opacity: pressure_opacity,
        inker_tip_shape: tip_shape,
        eraser: None,
    }
}

const INKER_VARIANTS: [Variant; 12] = [
    inker_variant(
        "baseline", 12.0, 0.05, 1.00, 0.98, 1.00, 1.00, 0.00, 1.00, true, false, "round",
    ),
    inker_variant(
        "pressure-light",
        12.0,
        0.05,
        0.25,
        0.98,
        1.00,
        1.00,
        0.00,
        1.00,
        true,
        false,
        "round",
    ),
    inker_variant(
        "pressure-mid",
        12.0,
        0.05,
        0.50,
        0.98,
        1.00,
        1.00,
        0.00,
        1.00,
        true,
        false,
        "round",
    ),
    inker_variant(
        "pressure-size-fixed",
        12.0,
        0.05,
        0.25,
        0.98,
        1.00,
        1.00,
        0.00,
        1.00,
        false,
        false,
        "round",
    ),
    inker_variant(
        "pressure-opacity-light",
        12.0,
        0.05,
        0.25,
        0.98,
        1.00,
        1.00,
        0.00,
        0.05,
        false,
        true,
        "round",
    ),
    inker_variant(
        "pressure-opacity-full",
        12.0,
        0.05,
        1.00,
        0.98,
        1.00,
        1.00,
        0.00,
        0.05,
        false,
        true,
        "round",
    ),
    inker_variant(
        "chisel-tip",
        12.0,
        0.05,
        1.00,
        0.80,
        1.00,
        1.00,
        0.00,
        1.00,
        true,
        false,
        "chisel",
    ),
    inker_variant(
        "chisel-soft",
        12.0,
        0.05,
        1.00,
        0.25,
        1.00,
        1.00,
        0.00,
        1.00,
        true,
        false,
        "chisel",
    ),
    inker_variant(
        "roundness-oval",
        12.0,
        0.05,
        1.00,
        0.98,
        0.65,
        1.00,
        0.00,
        1.00,
        true,
        false,
        "round",
    ),
    inker_variant(
        "wet-mix", 12.0, 0.05, 1.00, 0.98, 1.00, 1.00, 0.75, 1.00, true, false, "round",
    ),
    inker_variant(
        "spacing-dense",
        12.0,
        0.025,
        1.00,
        0.98,
        1.00,
        1.00,
        0.00,
        1.00,
        true,
        false,
        "round",
    ),
    inker_variant(
        "diameter-large",
        24.0,
        0.05,
        1.00,
        0.98,
        1.00,
        1.00,
        0.00,
        1.00,
        true,
        false,
        "round",
    ),
];

const fn eraser_variant(
    id: &'static str,
    size: f64,
    spacing: f64,
    pressure: f64,
    hardness: f64,
    roundness: f64,
    opacity: f64,
    min_size_ratio: f64,
    min_opacity_ratio: f64,
    pressure_size: bool,
    pressure_opacity: bool,
    tip_shape: &'static str,
    angle_deg: f64,
    texture_strength: f64,
) -> Variant {
    let mut variant = inker_variant(
        id,
        size,
        spacing,
        pressure,
        hardness,
        roundness,
        opacity,
        0.0,
        min_opacity_ratio,
        pressure_size,
        pressure_opacity,
        "round",
    );
    variant.eraser = Some(EraserVariant {
        pressure,
        hardness,
        roundness,
        opacity,
        min_size_ratio,
        min_opacity_ratio,
        pressure_size,
        pressure_opacity,
        tip_shape,
        angle_deg,
        texture_strength,
    });
    variant
}

const ERASER_VARIANTS: [Variant; 13] = [
    eraser_variant(
        "baseline", 24.0, 0.08, 1.00, 0.90, 1.00, 1.00, 0.10, 0.00, true, true, "round", 0.0, 0.00,
    ),
    eraser_variant(
        "pressure-light",
        24.0,
        0.08,
        0.25,
        0.90,
        1.00,
        1.00,
        0.10,
        0.00,
        true,
        true,
        "round",
        0.0,
        0.00,
    ),
    eraser_variant(
        "pressure-size-disabled",
        24.0,
        0.08,
        0.25,
        0.90,
        1.00,
        1.00,
        0.10,
        0.00,
        false,
        true,
        "round",
        0.0,
        0.00,
    ),
    eraser_variant(
        "pressure-opacity-disabled",
        24.0,
        0.08,
        0.25,
        0.90,
        1.00,
        1.00,
        0.10,
        0.00,
        true,
        false,
        "round",
        0.0,
        0.00,
    ),
    eraser_variant(
        "opacity-half",
        24.0,
        0.08,
        1.00,
        0.90,
        1.00,
        0.50,
        0.10,
        0.00,
        true,
        true,
        "round",
        0.0,
        0.00,
    ),
    eraser_variant(
        "hardness-soft",
        24.0,
        0.08,
        1.00,
        0.20,
        1.00,
        1.00,
        0.10,
        0.00,
        true,
        true,
        "round",
        0.0,
        0.00,
    ),
    eraser_variant(
        "roundness-oval",
        24.0,
        0.08,
        1.00,
        0.90,
        0.62,
        1.00,
        0.10,
        0.00,
        true,
        true,
        "round",
        0.0,
        0.00,
    ),
    eraser_variant(
        "chisel-tip",
        24.0,
        0.08,
        1.00,
        0.90,
        1.00,
        1.00,
        0.10,
        0.00,
        true,
        true,
        "chisel",
        0.0,
        0.00,
    ),
    eraser_variant(
        "splatter-round-angle",
        24.0,
        0.08,
        1.00,
        0.90,
        1.00,
        1.00,
        0.10,
        0.00,
        true,
        true,
        "ink-splatter",
        45.0,
        0.00,
    ),
    eraser_variant(
        "splatter-oval-angle",
        24.0,
        0.08,
        1.00,
        0.90,
        0.62,
        1.00,
        0.10,
        0.00,
        true,
        true,
        "ink-splatter",
        45.0,
        0.00,
    ),
    eraser_variant(
        "paper-tooth",
        24.0,
        0.08,
        1.00,
        0.90,
        1.00,
        1.00,
        0.10,
        0.00,
        true,
        true,
        "round",
        0.0,
        0.65,
    ),
    eraser_variant(
        "spacing-dense",
        24.0,
        0.04,
        1.00,
        0.90,
        1.00,
        1.00,
        0.10,
        0.00,
        true,
        true,
        "round",
        0.0,
        0.00,
    ),
    eraser_variant(
        "diameter-large",
        72.0,
        0.08,
        1.00,
        0.90,
        1.00,
        1.00,
        0.10,
        0.00,
        true,
        true,
        "round",
        0.0,
        0.00,
    ),
];

const WATERCOLOR_VARIANTS: [Variant; 11] = [
    watercolor_variant("baseline", 40.0, 0.08, 0.65, 0.35, 0.60, 0.50),
    watercolor_variant("water-low", 40.0, 0.08, 0.00, 0.35, 0.60, 0.50),
    watercolor_variant("water-high", 40.0, 0.08, 1.00, 0.35, 0.60, 0.50),
    watercolor_variant("bleed-disabled", 40.0, 0.08, 0.65, 0.00, 0.60, 0.50),
    watercolor_variant("bleed-high", 40.0, 0.08, 0.65, 1.00, 0.60, 0.50),
    watercolor_variant("fringe-disabled", 40.0, 0.08, 0.65, 0.35, 0.00, 0.50),
    watercolor_variant("fringe-high", 40.0, 0.08, 0.65, 0.35, 1.00, 0.50),
    watercolor_variant("granulation-disabled", 40.0, 0.08, 0.65, 0.35, 0.60, 0.00),
    watercolor_variant("granulation-high", 40.0, 0.08, 0.65, 0.35, 0.60, 1.00),
    watercolor_variant("spacing-dense", 40.0, 0.04, 0.65, 0.35, 0.60, 0.50),
    watercolor_variant("diameter-large", 72.0, 0.08, 0.65, 0.35, 0.60, 0.50),
];
const BLUR_VARIANTS: [Variant; 9] = [
    blur_variant("baseline", 45.0, 0.08, 2.0, 0.8),
    blur_variant("kernel-min", 45.0, 0.08, 1.0, 0.8),
    blur_variant("kernel-max", 45.0, 0.08, 5.0, 0.8),
    blur_variant("strength-low", 45.0, 0.08, 2.0, 0.25),
    blur_variant("strength-max", 45.0, 0.08, 2.0, 1.0),
    blur_variant("spacing-dense", 45.0, 0.04, 2.0, 0.8),
    blur_variant("spacing-sparse", 45.0, 0.20, 2.0, 0.8),
    blur_variant("diameter-small", 12.0, 0.08, 2.0, 0.8),
    blur_variant("diameter-large", 72.0, 0.08, 2.0, 0.8),
];

#[derive(Clone)]
struct DabStep {
    dab: aladyn_engine::utils::DabInstance,
    stroke_distance_px: f64,
}

struct RenderRun {
    rgba: Vec<u8>,
    render_ms: f64,
    end_stroke_ms: f64,
    damage: Option<Rect>,
    active_tiles: usize,
    allocated_bytes: usize,
    ledger_planes_before_end: usize,
    ledger_bytes_before_end: usize,
    material_profile: Option<MaterialProfilingSnapshot>,
}

#[derive(Clone, Serialize)]
struct BlurProfileSummary {
    dab_count: usize,
    setup_median_ns: u128,
    source_snapshot_median_ns: u128,
    horizontal_convolution_median_ns: u128,
    vertical_convolution_median_ns: u128,
    mix_write_median_ns: u128,
    profiled_stage_sum_median_ns: u128,
    profiled_stage_pct_of_render: f64,
    unattributed_render_median_ms: f64,
    setup_median_us_per_dab: f64,
    source_snapshot_median_us_per_dab: f64,
    horizontal_convolution_median_us_per_dab: f64,
    vertical_convolution_median_us_per_dab: f64,
    mix_write_median_us_per_dab: f64,
    capacity_growth_events_median: usize,
    peak_scratch_bytes_median: usize,
    retained_scratch_bytes_after_end_median: usize,
    peak_source_pixels_median: usize,
    peak_horizontal_pixels_median: usize,
    peak_output_pixels_median: usize,
    peak_kernel_width_median: usize,
}

#[derive(Clone, Serialize)]
struct DamageBounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    area_px: f64,
}

#[derive(Clone, Serialize)]
struct SceneMetrics {
    changed_pixels: usize,
    damage_bounds: Option<DamageBounds>,
    alpha_added_pixels: usize,
    alpha_removed_pixels: usize,
    transparent_rgb_nonzero_pixels: usize,
    flat_field_max_delta: Option<u8>,
    flat_field_invariant: Option<bool>,
    boundary_transition_width_10_90_px: Option<f64>,
    fine_line_darkness_mass: Option<f64>,
}

#[derive(Serialize)]
struct BenchmarkResult {
    tool: String,
    scene: String,
    variant: String,
    diameter_px: f64,
    spacing_ratio: f64,
    mix_ratio: Option<f64>,
    color_pickup: Option<f64>,
    smudge_stretch: Option<f64>,
    blur_kernel_scale: Option<f64>,
    blur_strength: Option<f64>,
    standard_hardness: Option<f64>,
    standard_flow: Option<f64>,
    standard_texture_strength: Option<f64>,
    pencil_graphite_hardness: Option<f64>,
    pencil_pressure: Option<f64>,
    pencil_texture_strength: Option<f64>,
    marker_solvent_wetness: Option<f64>,
    marker_edge_darkening: Option<f64>,
    marker_brush_hardness: Option<f64>,
    marker_opacity: Option<f64>,
    watercolor_water_level: Option<f64>,
    watercolor_pigment_bleed: Option<f64>,
    watercolor_fringe_intensity: Option<f64>,
    watercolor_granulation: Option<f64>,
    inker_pressure: Option<f64>,
    inker_hardness: Option<f64>,
    inker_roundness: Option<f64>,
    inker_opacity: Option<f64>,
    inker_wet_mix: Option<f64>,
    inker_min_opacity_ratio: Option<f64>,
    inker_pressure_size: Option<bool>,
    inker_pressure_opacity: Option<bool>,
    inker_tip_shape: Option<String>,
    eraser_pressure: Option<f64>,
    eraser_hardness: Option<f64>,
    eraser_roundness: Option<f64>,
    eraser_opacity: Option<f64>,
    eraser_min_size_ratio: Option<f64>,
    eraser_min_opacity_ratio: Option<f64>,
    eraser_pressure_size: Option<bool>,
    eraser_pressure_opacity: Option<bool>,
    eraser_tip_shape: Option<String>,
    eraser_angle_deg: Option<f64>,
    eraser_texture_strength: Option<f64>,
    dab_count: usize,
    dab_generation_ms: f64,
    render_ms_median: f64,
    render_ms_per_dab_median: f64,
    end_stroke_ms_median: f64,
    render_samples_ms: Vec<f64>,
    end_stroke_samples_ms: Vec<f64>,
    source_rgba_fnv1a64: String,
    output_rgba_fnv1a64: String,
    rgba_file: String,
    scene_metrics: SceneMetrics,
    active_canvas_tiles: usize,
    canvas_allocated_bytes: usize,
    ledger_planes_before_end: usize,
    ledger_bytes_before_end: usize,
    blur_profile: Option<BlurProfileSummary>,
    determinism_verified: bool,
    transparent_rgb_integrity: bool,
}

#[derive(Serialize)]
struct BenchmarkReport {
    benchmark: &'static str,
    benchmark_version: &'static str,
    engine: &'static str,
    crate_version: &'static str,
    git_head: String,
    canvas_width: usize,
    canvas_height: usize,
    warmup_runs: usize,
    measured_runs: usize,
    timing_scope: &'static str,
    scene_order: Vec<String>,
    results: Vec<BenchmarkResult>,
}

fn build_preset(tool: Tool, variant: Variant, presets: &BrushPresetEngine) -> BrushPreset {
    let mut preset = if matches!(tool, Tool::Standard) {
        BrushPreset::default()
    } else {
        presets.get_preset(tool.preset_id())
    };
    preset.size_px = variant.size_px;
    preset.spacing_ratio = variant.spacing_ratio;

    match tool {
        Tool::Smudge => {
            preset.smudge_params = Some(SmudgeParams {
                mix_ratio: variant.mix_ratio,
                color_pickup: variant.color_pickup,
                smudge_stretch: variant.smudge_stretch,
            });
        }
        Tool::Blur => {
            preset.blur_params = Some(BlurParams {
                blur_radius: variant.blur_radius,
                blur_strength: variant.blur_strength,
            });
        }
        Tool::Standard => {
            preset.hardness = variant.standard_hardness;
            preset.flow = variant.standard_flow;
            preset.texture_id = if variant.standard_texture_strength > 0.0 {
                "cold-press".to_string()
            } else {
                "none".to_string()
            };
            preset.texture_strength = variant.standard_texture_strength;
        }
        Tool::Pencil => {
            preset
                .pencil_params
                .as_mut()
                .expect("the built-in pencil preset must expose graphite parameters")
                .graphite_hardness = variant.pencil_graphite_hardness;
            preset.opacity = variant.pencil_pressure;
            preset.texture_id = "charcoal-tooth".to_string();
            preset.texture_strength = variant.pencil_texture_strength;
        }
        Tool::Inker => {
            preset.hardness = variant.inker_hardness;
            preset.roundness = variant.inker_roundness;
            preset.opacity = variant.inker_opacity;
            preset.wet_mix = variant.inker_wet_mix;
            preset.min_opacity_ratio = variant.inker_min_opacity_ratio;
            preset.pressure_size = variant.inker_pressure_size;
            preset.pressure_opacity = variant.inker_pressure_opacity;
            preset.tip_shape_id = variant.inker_tip_shape.to_string();
        }
        Tool::Marker => {
            let parameters = preset.marker_params.get_or_insert(MarkerParams {
                solvent_wetness: variant.marker_solvent_wetness,
                edge_darkening: variant.marker_edge_darkening,
            });
            parameters.solvent_wetness = variant.marker_solvent_wetness;
            parameters.edge_darkening = variant.marker_edge_darkening;
            preset.hardness = variant.marker_brush_hardness;
            preset.opacity = variant.marker_opacity;
        }
        Tool::Eraser => {
            let parameters = variant
                .eraser
                .expect("Eraser variants must expose eraser controls");
            preset.hardness = parameters.hardness;
            preset.roundness = parameters.roundness;
            preset.opacity = parameters.opacity;
            preset.min_size_ratio = parameters.min_size_ratio;
            preset.min_opacity_ratio = parameters.min_opacity_ratio;
            preset.pressure_size = parameters.pressure_size;
            preset.pressure_opacity = parameters.pressure_opacity;
            preset.tip_shape_id = parameters.tip_shape.to_string();
            preset.angle_deg = parameters.angle_deg;
            preset.texture_id = if parameters.texture_strength > 0.0 {
                "cold-press".to_string()
            } else {
                "none".to_string()
            };
            preset.texture_strength = parameters.texture_strength;
        }
        Tool::Watercolor => {
            preset.watercolor_params = Some(WatercolorParams {
                water_level: variant.watercolor_water_level,
                pigment_bleed: variant.watercolor_pigment_bleed,
                fringe_intensity: variant.watercolor_fringe_intensity,
                granulation: variant.watercolor_granulation,
            });
        }
    }

    preset
        .validate_material_parameters()
        .expect("benchmark preset must satisfy the native material contract");
    preset
}
fn path_point(t: f64) -> (f64, f64) {
    (
        46.0 + 164.0 * t,
        HEIGHT as f64 * 0.5 + 8.0 * (std::f64::consts::TAU * t).sin(),
    )
}

fn path_tangent(t: f64) -> f64 {
    let dy = 8.0 * std::f64::consts::TAU * (std::f64::consts::TAU * t).cos();
    dy.atan2(164.0)
}

fn path_table() -> Vec<(f64, f64)> {
    let mut table = Vec::with_capacity(PATH_TABLE_SIZE + 1);
    let (mut previous_x, mut previous_y) = path_point(0.0);
    let mut distance = 0.0;
    table.push((0.0, 0.0));

    for index in 1..=PATH_TABLE_SIZE {
        let t = index as f64 / PATH_TABLE_SIZE as f64;
        let (x, y) = path_point(t);
        distance += (x - previous_x).hypot(y - previous_y);
        table.push((t, distance));
        previous_x = x;
        previous_y = y;
    }

    table
}

fn t_at_distance(table: &[(f64, f64)], target: f64) -> f64 {
    let mut low = 0usize;
    let mut high = table.len() - 1;
    while low + 1 < high {
        let middle = (low + high) / 2;
        if table[middle].1 < target {
            low = middle;
        } else {
            high = middle;
        }
    }

    let (t0, d0) = table[low];
    let (t1, d1) = table[high];
    let fraction = if d1 > d0 {
        (target - d0) / (d1 - d0)
    } else {
        0.0
    };
    t0 + (t1 - t0) * fraction.clamp(0.0, 1.0)
}

fn build_dab_sequence(
    preset: &BrushPreset,
    scene: SceneSpec,
    table: &[(f64, f64)],
    pressure: f64,
) -> (Vec<DabStep>, f64, f64) {
    let started = Instant::now();
    let path_length = table.last().expect("path table has an endpoint").1;
    let step = (preset.size_px * preset.spacing_ratio).max(0.5);
    let mut distances = Vec::new();
    let mut distance = 0.0;

    while distance < path_length {
        distances.push(distance);
        distance += step;
    }
    if distances
        .last()
        .map(|last| (path_length - last).abs() > 1e-6)
        .unwrap_or(true)
    {
        distances.push(path_length);
    }

    let mut result = Vec::with_capacity(distances.len());
    for distance in distances {
        let path_distance = if scene.reverse {
            path_length - distance
        } else {
            distance
        };
        let t = t_at_distance(table, path_distance);
        let (x, y) = path_point(t);
        let angle = path_tangent(t)
            + if scene.reverse {
                std::f64::consts::PI
            } else {
                0.0
            };
        let sample = PointerSample {
            x,
            y,
            pressure,
            tilt_x: 0.0,
            tilt_y: 0.0,
            timestamp_ms: distance,
        };

        let dabs = BrushEngine::build_dabs_for_sample(
            &sample,
            angle,
            preset,
            ColorRGBA::new(24, 28, 36, 255),
            WIDTH as f64,
            HEIGHT as f64,
            SymmetryMode::None,
            None,
        );

        for dab in dabs {
            result.push(DabStep {
                dab,
                stroke_distance_px: distance,
            });
        }
    }

    (
        result,
        started.elapsed().as_secs_f64() * 1000.0,
        path_length,
    )
}

fn seed_scene(scene: SceneKind) -> SparseTileGrid {
    let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);

    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let pixel = match scene {
                SceneKind::FineLine => {
                    if (126..=129).contains(&x) && (36..=156).contains(&y) {
                        ColorRGBA::new(24, 28, 36, 255)
                    } else {
                        ColorRGBA::new(238, 234, 222, 255)
                    }
                }
                SceneKind::TwoColorBoundary => {
                    if x < WIDTH / 2 {
                        ColorRGBA::new(220, 72, 43, 255)
                    } else {
                        ColorRGBA::new(40, 102, 220, 255)
                    }
                }
                SceneKind::FlatField => ColorRGBA::new(116, 132, 148, 255),
                SceneKind::TransparentEdge => {
                    if x < WIDTH / 2 {
                        ColorRGBA::new(218, 112, 42, 255)
                    } else {
                        ColorRGBA::new(0, 0, 0, 0)
                    }
                }
            };
            if pixel.a > 0 {
                grid.write_pixel(x as f64, y as f64, pixel);
            }
        }
    }

    grid.take_damage_rect();
    grid
}

fn run_once(
    base: &SparseTileGrid,
    preset: &BrushPreset,
    dabs: &[DabStep],
    path_length: f64,
) -> RenderRun {
    let mut grid = base.clone_cow();
    let mut material = BrushMaterialSession::new(preset.engine_type);
    // Standard's opacity ceiling is stroke-scoped; benchmark it with the production ledger.
    let mut ledger = matches!(
        preset.engine_type,
        EngineType::Standard | EngineType::Pencil | EngineType::Marker | EngineType::Watercolor
    )
    .then(StrokeInkLedger::new);

    let render_started = Instant::now();
    for step in dabs {
        let _ = BrushEngine::rasterize_dab_with_material_session_at_stroke_distance(
            &mut grid,
            &step.dab,
            preset,
            WIDTH as f64,
            HEIGHT as f64,
            false,
            None,
            ledger.as_mut(),
            None,
            None,
            None,
            step.stroke_distance_px,
            &mut material,
        );
    }
    let render_ms = render_started.elapsed().as_secs_f64() * 1000.0;
    let ledger_planes_before_end = ledger
        .as_ref()
        .map(StrokeInkLedger::active_planes_count)
        .unwrap_or(0);
    let ledger_bytes_before_end = ledger_planes_before_end * 196_608;

    let end_started = Instant::now();
    {
        let mut context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: WIDTH as f64,
            canvas_height: HEIGHT as f64,
            alpha_lock: false,
            selection: None,
            ledger: ledger.as_mut(),
            scratch_grid: None,
            base_grid: None,
            paper_color: None,
            stroke_distance_px: path_length,
        };
        material.end_stroke(preset, &mut context);
        if preset.engine_type == EngineType::Eraser {
            grid.prune_empty_tiles();
        }
    }
    let end_stroke_ms = end_started.elapsed().as_secs_f64() * 1000.0;

    let damage = grid.damage_rect();
    let active_tiles = grid.active_tile_count();
    let allocated_bytes = grid.allocated_bytes();
    let rgba = read_rgba(&grid);

    RenderRun {
        rgba,
        render_ms,
        end_stroke_ms,
        damage,
        active_tiles,
        allocated_bytes,
        ledger_planes_before_end,
        ledger_bytes_before_end,
        material_profile: material.profiling_snapshot(),
    }
}
fn read_rgba(grid: &SparseTileGrid) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(WIDTH * HEIGHT * 4);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let pixel = grid.read_pixel(x as f64, y as f64);
            rgba.extend_from_slice(&[pixel.r, pixel.g, pixel.b, pixel.a]);
        }
    }
    rgba
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn damage_bounds(rect: Option<Rect>) -> Option<DamageBounds> {
    rect.map(|value| DamageBounds {
        x: value.x,
        y: value.y,
        width: value.width,
        height: value.height,
        area_px: value.width.max(0.0) * value.height.max(0.0),
    })
}

fn boundary_transition_width(rgba: &[u8]) -> Option<f64> {
    let left = [220.0, 72.0, 43.0];
    let right = [40.0, 102.0, 220.0];
    let delta = [right[0] - left[0], right[1] - left[1], right[2] - left[2]];
    let denominator = delta.iter().map(|value| value * value).sum::<f64>();
    let y = HEIGHT / 2;
    let mut projection = Vec::with_capacity(WIDTH);

    for x in 0..WIDTH {
        let index = (y * WIDTH + x) * 4;
        let pixel = [
            rgba[index] as f64,
            rgba[index + 1] as f64,
            rgba[index + 2] as f64,
        ];
        let value = ((0..3)
            .map(|channel| (pixel[channel] - left[channel]) * delta[channel])
            .sum::<f64>()
            / denominator)
            .clamp(0.0, 1.0);
        projection.push(value);
    }

    let crossing = |threshold: f64| -> Option<f64> {
        for x in 1..projection.len() {
            let previous = projection[x - 1];
            let current = projection[x];
            if previous <= threshold && current >= threshold && current > previous {
                let fraction = (threshold - previous) / (current - previous);
                return Some((x - 1) as f64 + fraction);
            }
        }
        None
    };

    Some(crossing(0.9)? - crossing(0.1)?)
}

fn fine_line_darkness_mass(rgba: &[u8]) -> f64 {
    let mut mass = 0.0;
    for y in 42..150 {
        for x in 96..160 {
            let index = (y * WIDTH + x) * 4;
            let r = rgba[index] as f64;
            let g = rgba[index + 1] as f64;
            let b = rgba[index + 2] as f64;
            let alpha = rgba[index + 3] as f64 / 255.0;
            let luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            mass += (255.0 - luminance) * alpha;
        }
    }
    mass
}

fn analyze_scene(
    scene: SceneSpec,
    tool: Tool,
    source: &[u8],
    output: &[u8],
    damage: Option<Rect>,
) -> SceneMetrics {
    let mut changed_pixels = 0usize;
    let mut alpha_added_pixels = 0usize;
    let mut alpha_removed_pixels = 0usize;
    let mut transparent_rgb_nonzero_pixels = 0usize;
    let mut flat_field_max_delta = 0u8;

    for pixel_index in 0..(WIDTH * HEIGHT) {
        let index = pixel_index * 4;
        let src = &source[index..index + 4];
        let out = &output[index..index + 4];

        if src != out {
            changed_pixels += 1;
        }
        if src[3] == 0 && out[3] > 0 {
            alpha_added_pixels += 1;
        }
        if src[3] > 0 && out[3] == 0 {
            alpha_removed_pixels += 1;
        }
        if out[3] == 0 && (out[0] != 0 || out[1] != 0 || out[2] != 0) {
            transparent_rgb_nonzero_pixels += 1;
        }
        if matches!(scene.kind, SceneKind::FlatField) {
            for channel in 0..4 {
                flat_field_max_delta =
                    flat_field_max_delta.max(src[channel].abs_diff(out[channel]));
            }
        }
    }

    let flat_field_invariant = if matches!(scene.kind, SceneKind::FlatField)
        && !matches!(
            tool,
            Tool::Standard
                | Tool::Pencil
                | Tool::Marker
                | Tool::Watercolor
                | Tool::Inker
                | Tool::Eraser
        ) {
        Some(changed_pixels == 0 && flat_field_max_delta == 0)
    } else {
        None
    };

    SceneMetrics {
        changed_pixels,
        damage_bounds: damage_bounds(damage),
        alpha_added_pixels,
        alpha_removed_pixels,
        transparent_rgb_nonzero_pixels,
        flat_field_max_delta: matches!(scene.kind, SceneKind::FlatField)
            .then_some(flat_field_max_delta),
        flat_field_invariant,
        boundary_transition_width_10_90_px: matches!(scene.kind, SceneKind::TwoColorBoundary)
            .then(|| boundary_transition_width(output))
            .flatten(),
        fine_line_darkness_mass: matches!(scene.kind, SceneKind::FineLine)
            .then(|| fine_line_darkness_mass(output)),
    }
}

fn preview_rgb(rgba: &[u8]) -> Vec<u8> {
    let mut rgb = vec![0u8; WIDTH * HEIGHT * 3];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let source_index = (y * WIDTH + x) * 4;
            let target_index = (y * WIDTH + x) * 3;
            let alpha = rgba[source_index + 3] as u32;
            let inverse = 255 - alpha;
            let checker = if ((x / 16) + (y / 16)) % 2 == 0 {
                242u32
            } else {
                210u32
            };
            for channel in 0..3 {
                rgb[target_index + channel] =
                    ((rgba[source_index + channel] as u32 * alpha + checker * inverse) / 255) as u8;
            }
        }
    }
    rgb
}

fn write_bmp(path: &Path, width: usize, height: usize, rgb: &[u8]) -> io::Result<()> {
    if rgb.len() != width * height * 3 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "RGB buffer length does not match BMP dimensions",
        ));
    }

    let stride = (width * 3 + 3) & !3;
    let image_size = stride * height;
    let mut file = File::create(path)?;
    file.write_all(b"BM")?;
    file.write_all(&((54 + image_size) as u32).to_le_bytes())?;
    file.write_all(&[0; 4])?;
    file.write_all(&(54u32).to_le_bytes())?;
    file.write_all(&(40u32).to_le_bytes())?;
    file.write_all(&(width as i32).to_le_bytes())?;
    file.write_all(&(height as i32).to_le_bytes())?;
    file.write_all(&(1u16).to_le_bytes())?;
    file.write_all(&(24u16).to_le_bytes())?;
    file.write_all(&(0u32).to_le_bytes())?;
    file.write_all(&(image_size as u32).to_le_bytes())?;
    file.write_all(&(2835i32).to_le_bytes())?;
    file.write_all(&(2835i32).to_le_bytes())?;
    file.write_all(&(0u32).to_le_bytes())?;
    file.write_all(&(0u32).to_le_bytes())?;

    let padding = vec![0u8; stride - width * 3];
    for y in (0..height).rev() {
        for x in 0..width {
            let index = (y * width + x) * 3;
            file.write_all(&[rgb[index + 2], rgb[index + 1], rgb[index]])?;
        }
        file.write_all(&padding)?;
    }
    Ok(())
}

fn median(values: &mut [f64]) -> f64 {
    assert!(!values.is_empty(), "median requires at least one sample");
    values.sort_by(|left, right| left.total_cmp(right));
    values[values.len() / 2]
}

fn median_u128(values: &mut [u128]) -> u128 {
    assert!(!values.is_empty(), "median requires at least one sample");
    values.sort_unstable();
    values[values.len() / 2]
}

fn median_usize(values: &mut [usize]) -> usize {
    assert!(!values.is_empty(), "median requires at least one sample");
    values.sort_unstable();
    values[values.len() / 2]
}

fn summarize_blur_profiles(
    samples: &[MaterialProfilingSnapshot],
    render_samples_ms: &[f64],
) -> Option<BlurProfileSummary> {
    if samples.is_empty() {
        return None;
    }
    assert_eq!(
        samples.len(),
        render_samples_ms.len(),
        "each measured Blur render must have one profiling snapshot"
    );

    let mut dab_counts: Vec<usize> = samples.iter().map(|sample| sample.blur_dab_count).collect();
    let mut setup = samples
        .iter()
        .map(|sample| sample.blur_setup_ns)
        .collect::<Vec<_>>();
    let mut snapshot = samples
        .iter()
        .map(|sample| sample.blur_source_snapshot_ns)
        .collect::<Vec<_>>();
    let mut horizontal = samples
        .iter()
        .map(|sample| sample.blur_horizontal_convolution_ns)
        .collect::<Vec<_>>();
    let mut vertical = samples
        .iter()
        .map(|sample| sample.blur_vertical_convolution_ns)
        .collect::<Vec<_>>();
    let mut mix_write = samples
        .iter()
        .map(|sample| sample.blur_mix_write_ns)
        .collect::<Vec<_>>();

    let mut stage_sums = samples
        .iter()
        .map(|sample| {
            sample.blur_setup_ns
                + sample.blur_source_snapshot_ns
                + sample.blur_horizontal_convolution_ns
                + sample.blur_vertical_convolution_ns
                + sample.blur_mix_write_ns
        })
        .collect::<Vec<_>>();
    let mut capacity_growths = samples
        .iter()
        .map(|sample| sample.blur_capacity_growth_events)
        .collect::<Vec<_>>();
    let mut peak_scratch = samples
        .iter()
        .map(|sample| sample.blur_peak_scratch_bytes)
        .collect::<Vec<_>>();
    let mut retained_scratch = samples
        .iter()
        .map(|sample| sample.blur_retained_scratch_bytes)
        .collect::<Vec<_>>();
    let mut peak_source = samples
        .iter()
        .map(|sample| sample.blur_peak_source_pixels)
        .collect::<Vec<_>>();
    let mut peak_horizontal = samples
        .iter()
        .map(|sample| sample.blur_peak_horizontal_pixels)
        .collect::<Vec<_>>();
    let mut peak_output = samples
        .iter()
        .map(|sample| sample.blur_peak_output_pixels)
        .collect::<Vec<_>>();
    let mut peak_kernel = samples
        .iter()
        .map(|sample| sample.blur_peak_kernel_width)
        .collect::<Vec<_>>();
    let mut unattributed = Vec::with_capacity(samples.len());

    for (sample, render_ms) in samples.iter().zip(render_samples_ms.iter().copied()) {
        let profiled_ns = sample.blur_setup_ns
            + sample.blur_source_snapshot_ns
            + sample.blur_horizontal_convolution_ns
            + sample.blur_vertical_convolution_ns
            + sample.blur_mix_write_ns;
        let external_ns = (render_ms * 1_000_000.0).round().max(0.0) as u128;
        unattributed.push(external_ns.saturating_sub(profiled_ns));
    }

    let dab_count = median_usize(&mut dab_counts).max(1);
    let setup_median_ns = median_u128(&mut setup);
    let source_snapshot_median_ns = median_u128(&mut snapshot);
    let horizontal_convolution_median_ns = median_u128(&mut horizontal);
    let vertical_convolution_median_ns = median_u128(&mut vertical);
    let mix_write_median_ns = median_u128(&mut mix_write);

    let profiled_stage_sum_median_ns = median_u128(&mut stage_sums);
    let external_render_median_ms = {
        let mut values = render_samples_ms.to_vec();
        median(&mut values)
    };
    let profiled_stage_pct_of_render = if external_render_median_ms > 0.0 {
        profiled_stage_sum_median_ns as f64 / (external_render_median_ms * 1_000_000.0) * 100.0
    } else {
        0.0
    };

    Some(BlurProfileSummary {
        dab_count,
        setup_median_ns,
        source_snapshot_median_ns,
        horizontal_convolution_median_ns,
        vertical_convolution_median_ns,
        mix_write_median_ns,

        profiled_stage_sum_median_ns,
        profiled_stage_pct_of_render,
        unattributed_render_median_ms: median_u128(&mut unattributed) as f64 / 1_000_000.0,
        setup_median_us_per_dab: setup_median_ns as f64 / dab_count as f64 / 1_000.0,
        source_snapshot_median_us_per_dab: source_snapshot_median_ns as f64
            / dab_count as f64
            / 1_000.0,
        horizontal_convolution_median_us_per_dab: horizontal_convolution_median_ns as f64
            / dab_count as f64
            / 1_000.0,
        vertical_convolution_median_us_per_dab: vertical_convolution_median_ns as f64
            / dab_count as f64
            / 1_000.0,
        mix_write_median_us_per_dab: mix_write_median_ns as f64 / dab_count as f64 / 1_000.0,

        capacity_growth_events_median: median_usize(&mut capacity_growths),
        peak_scratch_bytes_median: median_usize(&mut peak_scratch),
        retained_scratch_bytes_after_end_median: median_usize(&mut retained_scratch),
        peak_source_pixels_median: median_usize(&mut peak_source),
        peak_horizontal_pixels_median: median_usize(&mut peak_horizontal),
        peak_output_pixels_median: median_usize(&mut peak_output),
        peak_kernel_width_median: median_usize(&mut peak_kernel),
    })
}

fn optional_f64(value: Option<f64>) -> String {
    value
        .map(|number| format!("{number:.5}"))
        .unwrap_or_default()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "artifacts/material-raster-benchmark".to_string());
    let output_dir = PathBuf::from(&output);
    fs::create_dir_all(&output_dir)?;

    let presets = BrushPresetEngine::new();
    let table = path_table();
    let mut results = Vec::new();
    let mut csv = String::from(
        "tool,scene,variant,diameter_px,spacing_ratio,mix_ratio,color_pickup,smudge_stretch,blur_kernel_scale,blur_strength,dab_count,dab_generation_ms,render_ms_median,render_ms_per_dab_median,end_stroke_ms_median,changed_pixels,damage_width_px,damage_height_px,damage_area_px,alpha_added_pixels,alpha_removed_pixels,transparent_rgb_nonzero_pixels,flat_field_max_delta,boundary_transition_width_10_90_px,fine_line_darkness_mass,source_rgba_fnv1a64,output_rgba_fnv1a64,rgba_file,eraser_pressure,eraser_hardness,eraser_roundness,eraser_opacity,eraser_min_size_ratio,eraser_min_opacity_ratio,eraser_pressure_size,eraser_pressure_opacity,eraser_tip_shape,eraser_angle_deg,eraser_texture_strength\n",
    );
    let mut profile_csv = String::from(
        "scene,variant,dab_count,render_ms_median,setup_median_ns,source_snapshot_median_ns,horizontal_convolution_median_ns,vertical_convolution_median_ns,mix_write_median_ns,profiled_stage_sum_median_ns,profiled_stage_pct_of_render,unattributed_render_median_ms,capacity_growth_events_median,peak_scratch_bytes_median,retained_scratch_bytes_after_end_median,peak_source_pixels_median,peak_horizontal_pixels_median,peak_output_pixels_median,peak_kernel_width_median\n",
    );
    let mut any_invariant_failed = false;
    let mut any_transparent_rgb_leak = false;

    for scene in SCENES {
        let base = seed_scene(scene.kind);
        let source_rgba = read_rgba(&base);
        let source_hash = format!("{:016x}", fnv1a64(&source_rgba));
        let source_rgba_name = format!("source__{}.rgba", scene.id);
        fs::write(output_dir.join(&source_rgba_name), &source_rgba)?;
        write_bmp(
            &output_dir.join(format!("source__{}.bmp", scene.id)),
            WIDTH,
            HEIGHT,
            &preview_rgb(&source_rgba),
        )?;

        for tool in [
            Tool::Smudge,
            Tool::Blur,
            Tool::Standard,
            Tool::Pencil,
            Tool::Marker,
            Tool::Inker,
            Tool::Eraser,
            Tool::Watercolor,
        ] {
            let variants: &[Variant] = match tool {
                Tool::Smudge => &SMUDGE_VARIANTS,
                Tool::Blur => &BLUR_VARIANTS,
                Tool::Standard => &STANDARD_VARIANTS,
                Tool::Pencil => &PENCIL_VARIANTS,
                Tool::Marker => &MARKER_VARIANTS,
                Tool::Inker => &INKER_VARIANTS,
                Tool::Eraser => &ERASER_VARIANTS,
                Tool::Watercolor => &WATERCOLOR_VARIANTS,
            };
            let mut montage = Vec::with_capacity(WIDTH * HEIGHT * variants.len() * 3);

            for variant in variants.iter().copied() {
                let preset = build_preset(tool, variant, &presets);
                let (dabs, dab_generation_ms, path_length) = build_dab_sequence(
                    &preset,
                    scene,
                    &table,
                    if matches!(tool, Tool::Inker) {
                        variant.inker_pressure
                    } else if matches!(tool, Tool::Eraser) {
                        variant.eraser.expect("Eraser variant controls").pressure
                    } else {
                        1.0
                    },
                );
                assert!(!dabs.is_empty(), "each benchmark path must generate dabs");

                let mut render_samples_ms = Vec::with_capacity(MEASURED_RUNS);
                let mut end_stroke_samples_ms = Vec::with_capacity(MEASURED_RUNS);
                let mut blur_profile_samples = Vec::with_capacity(MEASURED_RUNS);
                let mut reference_rgba: Option<Vec<u8>> = None;
                let mut final_run: Option<RenderRun> = None;

                for iteration in 0..(WARMUP_RUNS + MEASURED_RUNS) {
                    let run = run_once(&base, &preset, &dabs, path_length);
                    if let Some(expected) = reference_rgba.as_ref() {
                        assert_eq!(
                            expected,
                            &run.rgba,
                            "non-deterministic RGBA output: {} / {} / {}",
                            tool.id(),
                            scene.id,
                            variant.id
                        );
                    } else {
                        reference_rgba = Some(run.rgba.clone());
                    }

                    if iteration >= WARMUP_RUNS {
                        render_samples_ms.push(run.render_ms);
                        end_stroke_samples_ms.push(run.end_stroke_ms);
                        if let Some(profile) = run.material_profile.as_ref() {
                            blur_profile_samples.push(profile.clone());
                        }
                    }
                    final_run = Some(run);
                }

                let final_run = final_run.expect("benchmark has at least one run");
                let output_hash = format!("{:016x}", fnv1a64(&final_run.rgba));
                let metrics =
                    analyze_scene(scene, tool, &source_rgba, &final_run.rgba, final_run.damage);

                if metrics.flat_field_invariant == Some(false) {
                    any_invariant_failed = true;
                }
                let rgb_integrity = if matches!(tool, Tool::Eraser) {
                    source_rgba
                        .chunks_exact(4)
                        .zip(final_run.rgba.chunks_exact(4))
                        .all(|(source, output)| source[..3] == output[..3])
                } else {
                    metrics.transparent_rgb_nonzero_pixels == 0
                };
                if !rgb_integrity {
                    any_transparent_rgb_leak = true;
                }

                let rgba_name = format!("{}__{}__{}.rgba", tool.id(), scene.id, variant.id);
                fs::write(output_dir.join(&rgba_name), &final_run.rgba)?;
                let preview = preview_rgb(&final_run.rgba);
                montage.extend_from_slice(&preview);

                let mut render_timing_copy = render_samples_ms.clone();
                let mut end_timing_copy = end_stroke_samples_ms.clone();
                let render_median = median(&mut render_timing_copy);
                let end_stroke_median = median(&mut end_timing_copy);
                let per_dab_median = render_median / dabs.len() as f64;
                let blur_profile =
                    summarize_blur_profiles(&blur_profile_samples, &render_samples_ms);
                if let Some(profile) = blur_profile.as_ref() {
                    profile_csv.push_str(&format!(
                        "{},{},{},{:.5},{},{},{},{},{},{},{:.4},{:.5},{},{},{},{},{},{},{}\n",
                        scene.id,
                        variant.id,
                        profile.dab_count,
                        render_median,
                        profile.setup_median_ns,
                        profile.source_snapshot_median_ns,
                        profile.horizontal_convolution_median_ns,
                        profile.vertical_convolution_median_ns,
                        profile.mix_write_median_ns,
                        profile.profiled_stage_sum_median_ns,
                        profile.profiled_stage_pct_of_render,
                        profile.unattributed_render_median_ms,
                        profile.capacity_growth_events_median,
                        profile.peak_scratch_bytes_median,
                        profile.retained_scratch_bytes_after_end_median,
                        profile.peak_source_pixels_median,
                        profile.peak_horizontal_pixels_median,
                        profile.peak_output_pixels_median,
                        profile.peak_kernel_width_median
                    ));
                }

                let damage = metrics.damage_bounds.as_ref();
                let damage_width = damage.map(|value| value.width).unwrap_or(0.0);
                let damage_height = damage.map(|value| value.height).unwrap_or(0.0);
                let damage_area = damage.map(|value| value.area_px).unwrap_or(0.0);

                csv.push_str(&format!(
                    "{},{},{},{:.3},{:.4},{},{},{},{},{},{},{:.5},{:.5},{:.7},{:.5},{},{:.3},{:.3},{:.3},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                    tool.id(),
                    scene.id,
                    variant.id,
                    variant.size_px,
                    variant.spacing_ratio,
                    if matches!(tool, Tool::Smudge) { optional_f64(Some(variant.mix_ratio)) } else { String::new() },
                    if matches!(tool, Tool::Smudge) { optional_f64(Some(variant.color_pickup)) } else { String::new() },
                    if matches!(tool, Tool::Smudge) { optional_f64(Some(variant.smudge_stretch)) } else { String::new() },
                    if matches!(tool, Tool::Blur) { optional_f64(Some(variant.blur_radius)) } else { String::new() },
                    if matches!(tool, Tool::Blur) { optional_f64(Some(variant.blur_strength)) } else { String::new() },
                    dabs.len(),
                    dab_generation_ms,
                    render_median,
                    per_dab_median,
                    end_stroke_median,
                    metrics.changed_pixels,
                    damage_width,
                    damage_height,
                    damage_area,
                    metrics.alpha_added_pixels,
                    metrics.alpha_removed_pixels,
                    metrics.transparent_rgb_nonzero_pixels,
                    metrics.flat_field_max_delta.map(|value| value.to_string()).unwrap_or_default(),
                    optional_f64(metrics.boundary_transition_width_10_90_px),
                    optional_f64(metrics.fine_line_darkness_mass),
                    source_hash,
                    output_hash,
                    rgba_name,
                    variant.eraser.map(|value| optional_f64(Some(value.pressure))).unwrap_or_default(),
                    variant.eraser.map(|value| optional_f64(Some(value.hardness))).unwrap_or_default(),
                    variant.eraser.map(|value| optional_f64(Some(value.roundness))).unwrap_or_default(),
                    variant.eraser.map(|value| optional_f64(Some(value.opacity))).unwrap_or_default(),
                    variant.eraser.map(|value| optional_f64(Some(value.min_size_ratio))).unwrap_or_default(),
                    variant.eraser.map(|value| optional_f64(Some(value.min_opacity_ratio))).unwrap_or_default(),
                    variant.eraser.map(|value| value.pressure_size.to_string()).unwrap_or_default(),
                    variant.eraser.map(|value| value.pressure_opacity.to_string()).unwrap_or_default(),
                    variant.eraser.map(|value| value.tip_shape).unwrap_or_default(),
                    variant.eraser.map(|value| optional_f64(Some(value.angle_deg))).unwrap_or_default(),
                    variant.eraser.map(|value| optional_f64(Some(value.texture_strength))).unwrap_or_default()
                ));

                results.push(BenchmarkResult {
                    tool: tool.id().to_string(),
                    scene: scene.id.to_string(),
                    variant: variant.id.to_string(),
                    diameter_px: variant.size_px,
                    spacing_ratio: variant.spacing_ratio,
                    mix_ratio: matches!(tool, Tool::Smudge).then_some(variant.mix_ratio),
                    color_pickup: matches!(tool, Tool::Smudge).then_some(variant.color_pickup),
                    smudge_stretch: matches!(tool, Tool::Smudge).then_some(variant.smudge_stretch),
                    blur_kernel_scale: matches!(tool, Tool::Blur).then_some(variant.blur_radius),
                    blur_strength: matches!(tool, Tool::Blur).then_some(variant.blur_strength),
                    standard_hardness: matches!(tool, Tool::Standard)
                        .then_some(variant.standard_hardness),
                    standard_flow: matches!(tool, Tool::Standard).then_some(variant.standard_flow),
                    standard_texture_strength: matches!(tool, Tool::Standard)
                        .then_some(variant.standard_texture_strength),
                    pencil_graphite_hardness: matches!(tool, Tool::Pencil)
                        .then_some(variant.pencil_graphite_hardness),
                    pencil_pressure: matches!(tool, Tool::Pencil)
                        .then_some(variant.pencil_pressure),
                    pencil_texture_strength: matches!(tool, Tool::Pencil)
                        .then_some(variant.pencil_texture_strength),
                    marker_solvent_wetness: matches!(tool, Tool::Marker)
                        .then_some(variant.marker_solvent_wetness),
                    marker_edge_darkening: matches!(tool, Tool::Marker)
                        .then_some(variant.marker_edge_darkening),
                    marker_brush_hardness: matches!(tool, Tool::Marker)
                        .then_some(variant.marker_brush_hardness),
                    marker_opacity: matches!(tool, Tool::Marker).then_some(variant.marker_opacity),
                    watercolor_water_level: matches!(tool, Tool::Watercolor)
                        .then_some(variant.watercolor_water_level),
                    watercolor_pigment_bleed: matches!(tool, Tool::Watercolor)
                        .then_some(variant.watercolor_pigment_bleed),
                    watercolor_fringe_intensity: matches!(tool, Tool::Watercolor)
                        .then_some(variant.watercolor_fringe_intensity),
                    watercolor_granulation: matches!(tool, Tool::Watercolor)
                        .then_some(variant.watercolor_granulation),
                    inker_pressure: matches!(tool, Tool::Inker).then_some(variant.inker_pressure),
                    inker_hardness: matches!(tool, Tool::Inker).then_some(variant.inker_hardness),
                    inker_roundness: matches!(tool, Tool::Inker).then_some(variant.inker_roundness),
                    inker_opacity: matches!(tool, Tool::Inker).then_some(variant.inker_opacity),
                    inker_wet_mix: matches!(tool, Tool::Inker).then_some(variant.inker_wet_mix),
                    inker_min_opacity_ratio: matches!(tool, Tool::Inker)
                        .then_some(variant.inker_min_opacity_ratio),
                    inker_pressure_size: matches!(tool, Tool::Inker)
                        .then_some(variant.inker_pressure_size),
                    inker_pressure_opacity: matches!(tool, Tool::Inker)
                        .then_some(variant.inker_pressure_opacity),
                    inker_tip_shape: matches!(tool, Tool::Inker)
                        .then(|| variant.inker_tip_shape.to_string()),
                    eraser_pressure: variant.eraser.map(|value| value.pressure),
                    eraser_hardness: variant.eraser.map(|value| value.hardness),
                    eraser_roundness: variant.eraser.map(|value| value.roundness),
                    eraser_opacity: variant.eraser.map(|value| value.opacity),
                    eraser_min_size_ratio: variant.eraser.map(|value| value.min_size_ratio),
                    eraser_min_opacity_ratio: variant.eraser.map(|value| value.min_opacity_ratio),
                    eraser_pressure_size: variant.eraser.map(|value| value.pressure_size),
                    eraser_pressure_opacity: variant.eraser.map(|value| value.pressure_opacity),
                    eraser_tip_shape: variant.eraser.map(|value| value.tip_shape.to_string()),
                    eraser_angle_deg: variant.eraser.map(|value| value.angle_deg),
                    eraser_texture_strength: variant.eraser.map(|value| value.texture_strength),
                    dab_count: dabs.len(),
                    dab_generation_ms,
                    render_ms_median: render_median,
                    render_ms_per_dab_median: per_dab_median,
                    end_stroke_ms_median: end_stroke_median,
                    render_samples_ms,
                    end_stroke_samples_ms,
                    source_rgba_fnv1a64: source_hash.clone(),
                    output_rgba_fnv1a64: output_hash,
                    rgba_file: rgba_name,
                    scene_metrics: metrics.clone(),
                    active_canvas_tiles: final_run.active_tiles,
                    canvas_allocated_bytes: final_run.allocated_bytes,
                    ledger_planes_before_end: final_run.ledger_planes_before_end,
                    ledger_bytes_before_end: final_run.ledger_bytes_before_end,
                    blur_profile,
                    determinism_verified: true,
                    transparent_rgb_integrity: rgb_integrity,
                });
            }

            write_bmp(
                &output_dir.join(format!("{}__{}__matrix.bmp", tool.id(), scene.id)),
                WIDTH,
                HEIGHT * variants.len(),
                &montage,
            )?;
        }
    }

    let report = BenchmarkReport {
        benchmark: "aladyn-material-deterministic-raster-benchmark",
        benchmark_version: "1.7.0",
        engine: "production BrushEngine + persistent BrushMaterialSession; Standard, Pencil, Marker and Watercolor use StrokeInkLedger; Inker uses tile-local rasterization (native Rust; opt-in feature-gated Blur stage profiling)",
        crate_version: env!("CARGO_PKG_VERSION"),
        git_head: std::env::var("ALADYN_BENCHMARK_GIT_HEAD")
            .unwrap_or_else(|_| "not-provided".to_string()),
        canvas_width: WIDTH,
        canvas_height: HEIGHT,
        warmup_runs: WARMUP_RUNS,
        measured_runs: MEASURED_RUNS,
        timing_scope: "dab rasterization and material end_stroke; scene seeding, RGBA readback, hashing, image output and UI/bridge are excluded",
        scene_order: SCENES.iter().map(|scene| scene.id.to_string()).collect(),
        results,
    };

    fs::write(
        output_dir.join("material-raster-results.csv"),
        csv.as_bytes(),
    )?;
    fs::write(
        output_dir.join("blur-stage-profile.csv"),
        profile_csv.as_bytes(),
    )?;
    fs::write(
        output_dir.join("material-raster-report.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;

    println!("Aladyn material deterministic raster benchmark complete");
    println!("Canvas: {}x{}", WIDTH, HEIGHT);
    println!("Scenes: {}", SCENES.len());
    println!(
        "Variants per tool: {} (Inker: {}, Eraser: {}, Watercolor: {})",
        STANDARD_VARIANTS.len(),
        INKER_VARIANTS.len(),
        ERASER_VARIANTS.len(),
        WATERCOLOR_VARIANTS.len()
    );
    println!(
        "Warm-up / measured runs: {} / {}",
        WARMUP_RUNS, MEASURED_RUNS
    );
    println!("Result rows: {}", report.results.len());
    println!("Output: {}", output_dir.display());
    println!(
        "Flat-field invariant: {}",
        if any_invariant_failed {
            "FAILED"
        } else {
            "PASS"
        }
    );
    println!(
        "Transparent RGB integrity: {}",
        if any_transparent_rgb_leak {
            "FAILED"
        } else {
            "PASS"
        }
    );

    if any_invariant_failed || any_transparent_rgb_leak {
        return Err("benchmark invariants failed; inspect the JSON and RGBA artifacts".into());
    }

    Ok(())
}
