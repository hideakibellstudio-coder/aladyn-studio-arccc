//! ARCcC Pillar 1 - Core Level 11: IO Engine
//! Law 13: The file belongs to the artist. Open, versioned, migratable .lumen format
//! with embedded ICC profile, document metadata, paper texture, and sparse tile payloads.

use crate::canvas::{SparseTileGrid, TILE_SIZE};
use crate::layer::RasterLayerNode;
use crate::utils::{BlendMode, ColorRGBA, ColorSpaceMode, ICCProfileId, PixelFormat};
use serde::{Deserialize, Serialize};

pub const LUMEN_FORMAT_VERSION: &str = "1.1.0";

const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    let mut i = 0;
    while i < data.len() {
        let b0 = data[i];
        let b1 = if i + 1 < data.len() { data[i + 1] } else { 0 };
        let b2 = if i + 2 < data.len() { data[i + 2] } else { 0 };

        let triple = ((b0 as u32) << 16) | ((b1 as u32) << 8) | (b2 as u32);

        out.push(BASE64_ALPHABET[((triple >> 18) & 0x3F) as usize] as char);
        out.push(BASE64_ALPHABET[((triple >> 12) & 0x3F) as usize] as char);
        if i + 1 < data.len() {
            out.push(BASE64_ALPHABET[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < data.len() {
            out.push(BASE64_ALPHABET[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

pub fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.len() % 4 != 0 {
        return Err("Invalid base64 length".to_string());
    }
    let mut lut = [255u8; 256];
    for (i, &b) in BASE64_ALPHABET.iter().enumerate() {
        lut[b as usize] = i as u8;
    }
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.chunks_exact(4) {
        let c0 = chunk[0];
        let c1 = chunk[1];
        let c2 = chunk[2];
        let c3 = chunk[3];

        let v0 = lut[c0 as usize];
        let v1 = lut[c1 as usize];
        if v0 == 255 || v1 == 255 {
            return Err("Invalid base64 character".to_string());
        }
        let v2 = if c2 == b'=' { 0 } else { lut[c2 as usize] };
        let v3 = if c3 == b'=' { 0 } else { lut[c3 as usize] };
        if (c2 != b'=' && v2 == 255) || (c3 != b'=' && v3 == 255) {
            return Err("Invalid base64 character".to_string());
        }

        let triple = ((v0 as u32) << 18) | ((v1 as u32) << 12) | ((v2 as u32) << 6) | (v3 as u32);
        out.push(((triple >> 16) & 0xFF) as u8);
        if c2 != b'=' {
            out.push(((triple >> 8) & 0xFF) as u8);
        }
        if c3 != b'=' {
            out.push((triple & 0xFF) as u8);
        }
    }
    Ok(out)
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SerializedTilePayload {
    pub tx: i32,
    pub ty: i32,
    pub base64_rgba: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SerializedLayerPayload {
    pub uid: u32,
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub alpha_lock: bool,
    pub clipping_mask: bool,
    pub opacity: f64,
    pub blend_mode: String,
    pub tiles: Vec<SerializedTilePayload>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_uid: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collapsed: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LumenDocumentPackage {
    pub format: String,
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dpi: Option<f64>,
    pub width: usize,
    pub height: usize,
    pub pixel_format: String,
    pub color_space: String,
    pub icc_profile: String,
    pub paper_color: ColorRGBA,
    pub paper_visible: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paper_texture_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paper_texture_strength: Option<f64>,
    pub active_layer_uid: u32,
    pub layers: Vec<SerializedLayerPayload>,
}

pub struct DeserializedDocument {
    pub document_name: String,
    pub dpi: f64,
    pub width: usize,
    pub height: usize,
    pub pixel_format: PixelFormat,
    pub color_space: ColorSpaceMode,
    pub icc_profile: ICCProfileId,
    pub paper_color: ColorRGBA,
    pub paper_visible: bool,
    pub paper_texture_id: String,
    pub paper_texture_strength: f64,
    pub active_layer_uid: u32,
    pub layers: Vec<RasterLayerNode>,
}

pub struct IoEngine;

impl IoEngine {
    pub fn serialize_document(
        document_name: Option<String>,
        dpi: Option<f64>,
        width: usize,
        height: usize,
        pixel_format: PixelFormat,
        color_space: ColorSpaceMode,
        icc_profile: ICCProfileId,
        paper_color: ColorRGBA,
        paper_visible: bool,
        paper_texture_id: Option<String>,
        paper_texture_strength: Option<f64>,
        active_layer_uid: u32,
        layers: &[RasterLayerNode],
    ) -> Result<String, String> {
        let serialized_layers: Vec<SerializedLayerPayload> = layers
            .iter()
            .map(|layer| {
                let mut tiles = Vec::new();
                for (_, tile) in layer.grid.entries() {
                    if !tile.is_completely_transparent() {
                        tiles.push(SerializedTilePayload {
                            tx: tile.tx(),
                            ty: tile.ty(),
                            base64_rgba: base64_encode(tile.view()),
                        });
                    }
                }
                SerializedLayerPayload {
                    uid: layer.uid,
                    name: layer.name.clone(),
                    visible: layer.visible,
                    locked: layer.locked,
                    alpha_lock: layer.alpha_lock,
                    clipping_mask: layer.clipping_mask,
                    opacity: layer.opacity,
                    blend_mode: layer.blend_mode.as_str().to_string(),
                    tiles,
                    node_type: Some(match layer.node_type {
                        crate::layer::LayerNodeType::Drawing => "drawing".to_string(),
                        crate::layer::LayerNodeType::Group => "group".to_string(),
                    }),
                    parent_uid: layer.parent_uid,
                    collapsed: if layer.collapsed { Some(true) } else { None },
                }
            })
            .collect();

        let pkg = LumenDocumentPackage {
            format: "LUMENIA_OPEN_DOCUMENT".to_string(),
            version: LUMEN_FORMAT_VERSION.to_string(),
            document_name: Some(document_name.unwrap_or_else(|| "Artwork".to_string())),
            dpi: Some(dpi.unwrap_or(300.0)),
            width,
            height,
            pixel_format: pixel_format.as_str().to_string(),
            color_space: color_space.as_str().to_string(),
            icc_profile: icc_profile.as_str().to_string(),
            paper_color,
            paper_visible,
            paper_texture_id: Some(paper_texture_id.unwrap_or_else(|| "none".to_string())),
            paper_texture_strength: Some(paper_texture_strength.unwrap_or(0.0)),
            active_layer_uid,
            layers: serialized_layers,
        };

        serde_json::to_string_pretty(&pkg).map_err(|e| e.to_string())
    }

    pub fn deserialize_document(json_string: &str) -> Result<DeserializedDocument, String> {
        let pkg: LumenDocumentPackage =
            serde_json::from_str(json_string).map_err(|e| e.to_string())?;

        if pkg.format != "LUMENIA_OPEN_DOCUMENT" || pkg.layers.is_empty() {
            return Err("Invalid .lumen document package".to_string());
        }

        let pixel_format = PixelFormat::from_str(&pkg.pixel_format);
        let color_space = ColorSpaceMode::from_str(&pkg.color_space);
        let icc_profile = ICCProfileId::from_str(&pkg.icc_profile);

        let mut layers = Vec::with_capacity(pkg.layers.len());
        for l in pkg.layers {
            let mut grid = SparseTileGrid::new(pixel_format);
            for t in l.tiles {
                let bytes = base64_decode(&t.base64_rgba)?;
                if bytes.len() == TILE_SIZE * TILE_SIZE * 4 {
                    grid.set_tile_direct(t.tx, t.ty, &bytes);
                }
            }
            let is_group = l.node_type.as_deref() == Some("group");
            let mut node = if is_group {
                RasterLayerNode::new_group(l.uid, l.name, pixel_format)
            } else {
                RasterLayerNode::new(l.uid, l.name, pixel_format, Some(grid))
            };
            node.visible = l.visible;
            node.locked = l.locked;
            node.alpha_lock = l.alpha_lock;
            node.clipping_mask = l.clipping_mask;
            node.opacity = l.opacity;
            node.blend_mode = BlendMode::from_str(&l.blend_mode);
            node.parent_uid = l.parent_uid;
            node.collapsed = l.collapsed.unwrap_or(false);
            layers.push(node);
        }

        Ok(DeserializedDocument {
            document_name: pkg.document_name.unwrap_or_else(|| "Artwork".to_string()),
            dpi: pkg.dpi.unwrap_or(300.0),
            width: pkg.width,
            height: pkg.height,
            pixel_format,
            color_space,
            icc_profile,
            paper_color: pkg.paper_color,
            paper_visible: pkg.paper_visible,
            paper_texture_id: pkg.paper_texture_id.unwrap_or_else(|| "none".to_string()),
            paper_texture_strength: pkg.paper_texture_strength.unwrap_or(0.0),
            active_layer_uid: pkg.active_layer_uid,
            layers,
        })
    }
}
