//! ARCcC Pillar 1 - Core Level 9: Layer Engine & Document Compositor
//! Module 1: Hierarchical Layer Tree, Groups & GroupBlender Compositor
//!
//! - Immutable increasing UIDs for every layer node.
//! - validate_integrity() checks unique UIDs, active layer existence, and acyclic parent structure.
//! - Layer 0 = Paper (continuous color without occupying a bitmap).
//! - 13 Blend Modes + Erase + PassThrough, selected once per pixel (including true RGB vector Luminosity).
//! - Supports both sRGB Encoded and Linear Light compositing via LUTs.
//! - Active stroke scratch overlay is unified with the active layer BEFORE applying layer opacity
//!   and blend_mode so pointer_move preview and pointer_up commit produce identical pixels (WYSIWYG).
//! - Sparse merge_layer_down operates in O(active_tiles) without scanning untouched canvas regions.
//! - Group nodes with PassThrough or Isolated compositing (GroupBlender).
//! - Recursive effective opacity and visibility inheritance.
//! - Flatten group into single raster layer in O(active_tiles).

use crate::canvas::{SparseTileGrid, TILE_SIZE};
use crate::color::ColorEngine;
use crate::texture::TextureEngine;
use crate::utils::{clamp, BlendMode, ColorRGBA, ColorSpaceMode, PixelFormat, Rect};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LayerNodeType {
    Drawing,
    Group,
}

impl Default for LayerNodeType {
    fn default() -> Self {
        LayerNodeType::Drawing
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerMetadata {
    pub uid: u32,
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub alpha_lock: bool,
    pub clipping_mask: bool,
    pub opacity: f64,
    pub blend_mode: BlendMode,
    pub active_tile_count: usize,
    pub allocated_kib: f64,
    #[serde(default)]
    pub node_type: LayerNodeType,
    #[serde(default)]
    pub parent_uid: Option<u32>,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub pass_through: bool,
}

#[derive(Clone)]
pub struct RasterLayerNode {
    pub uid: u32,
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub alpha_lock: bool,
    pub clipping_mask: bool,
    pub opacity: f64,
    pub blend_mode: BlendMode,
    pub grid: SparseTileGrid,
    pub node_type: LayerNodeType,
    pub parent_uid: Option<u32>,
    pub collapsed: bool,
}

impl RasterLayerNode {
    pub fn new(uid: u32, name: String, format: PixelFormat, grid: Option<SparseTileGrid>) -> Self {
        Self {
            uid,
            name,
            visible: true,
            locked: false,
            alpha_lock: false,
            clipping_mask: false,
            opacity: 1.0,
            blend_mode: BlendMode::Normal,
            grid: grid.unwrap_or_else(|| SparseTileGrid::new(format)),
            node_type: LayerNodeType::Drawing,
            parent_uid: None,
            collapsed: false,
        }
    }

    pub fn new_group(uid: u32, name: String, format: PixelFormat) -> Self {
        Self {
            uid,
            name,
            visible: true,
            locked: false,
            alpha_lock: false,
            clipping_mask: false,
            opacity: 1.0,
            blend_mode: BlendMode::PassThrough,
            grid: SparseTileGrid::new(format),
            node_type: LayerNodeType::Group,
            parent_uid: None,
            collapsed: false,
        }
    }

    pub fn is_group(&self) -> bool {
        self.node_type == LayerNodeType::Group
    }

    pub fn clone_cow(&self) -> Self {
        Self {
            uid: self.uid,
            name: self.name.clone(),
            visible: self.visible,
            locked: self.locked,
            alpha_lock: self.alpha_lock,
            clipping_mask: self.clipping_mask,
            opacity: self.opacity,
            blend_mode: self.blend_mode,
            grid: self.grid.clone_cow(),
            node_type: self.node_type,
            parent_uid: self.parent_uid,
            collapsed: self.collapsed,
        }
    }

    pub fn to_metadata(&self) -> LayerMetadata {
        LayerMetadata {
            uid: self.uid,
            name: self.name.clone(),
            visible: self.visible,
            locked: self.locked,
            alpha_lock: self.alpha_lock,
            clipping_mask: self.clipping_mask,
            opacity: self.opacity,
            blend_mode: self.blend_mode,
            active_tile_count: self.grid.active_tile_count(),
            allocated_kib: ((self.grid.allocated_bytes() as f64) / 1024.0 * 10.0).round() / 10.0,
            node_type: self.node_type,
            parent_uid: self.parent_uid,
            collapsed: self.collapsed,
            pass_through: self.blend_mode == BlendMode::PassThrough,
        }
    }
}

#[derive(Clone)]
pub struct LayerStackSnapshot {
    pub layers: Vec<RasterLayerNode>,
    pub active_uid: u32,
    pub paper_color: ColorRGBA,
    pub paper_texture_id: String,
    pub paper_texture_strength: f64,
}

pub const PAPER_LAYER_UID: u32 = 0;

pub struct LayerStackEngine {
    next_uid: u32,
    layers: Vec<RasterLayerNode>,
    active_layer_uid: u32,
    paper_color: ColorRGBA,
    paper_visible: bool,
    paper_texture_id: String,
    paper_texture_strength: f64,
}

impl Default for LayerStackEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl LayerStackEngine {
    pub fn new() -> Self {
        let mut engine = Self {
            next_uid: 2,
            layers: Vec::new(),
            active_layer_uid: 1,
            paper_color: ColorRGBA {
                r: 248,
                g: 246,
                b: 240,
                a: 255,
            },
            paper_visible: true,
            paper_texture_id: "none".to_string(),
            paper_texture_strength: 0.0,
        };

        // Layer 0 is Paper / Background (Papel / Fundo).
        // First drawing layer is Layer 1.
        let layer1 = RasterLayerNode::new(1, "Layer 1".to_string(), PixelFormat::RGBA8, None);
        engine.layers = vec![layer1];
        engine.active_layer_uid = 1;
        engine
    }

    pub fn validate_integrity(&self) -> (bool, Option<String>) {
        if self.layers.is_empty() {
            return (false, Some("Layer stack cannot be empty".to_string()));
        }
        let mut seen = HashSet::new();
        let mut active_found = false;
        for l in &self.layers {
            if seen.contains(&l.uid) {
                return (false, Some(format!("Duplicate layer UID {}", l.uid)));
            }
            seen.insert(l.uid);
            if l.uid == self.active_layer_uid {
                active_found = true;
            }
        }
        if !active_found {
            return (
                false,
                Some(format!(
                    "Active layer UID {} does not exist",
                    self.active_layer_uid
                )),
            );
        }

        // Parent validation and cycle guard
        for l in &self.layers {
            if let Some(p) = l.parent_uid {
                if !seen.contains(&p) {
                    return (
                        false,
                        Some(format!(
                            "Layer UID {} references non-existent parent {}",
                            l.uid, p
                        )),
                    );
                }
                let mut curr = Some(p);
                let mut visited = HashSet::new();
                visited.insert(l.uid);
                while let Some(ancestor) = curr {
                    if visited.contains(&ancestor) {
                        return (
                            false,
                            Some(format!("Cycle detected in hierarchy for layer {}", l.uid)),
                        );
                    }
                    visited.insert(ancestor);
                    curr = self
                        .layers
                        .iter()
                        .find(|node| node.uid == ancestor)
                        .and_then(|node| node.parent_uid);
                }
            }
        }

        (true, None)
    }

    pub fn layers(&self) -> &[RasterLayerNode] {
        &self.layers
    }

    pub fn layers_mut(&mut self) -> &mut [RasterLayerNode] {
        &mut self.layers
    }

    pub fn active_layer_uid(&self) -> u32 {
        self.active_layer_uid
    }

    pub fn set_active_layer_uid(&mut self, uid: u32) {
        if self.layers.iter().any(|l| l.uid == uid) {
            self.active_layer_uid = uid;
        }
    }

    pub fn get_active_layer(&self) -> &RasterLayerNode {
        self.layers
            .iter()
            .find(|l| l.uid == self.active_layer_uid)
            .unwrap_or_else(|| self.layers.last().expect("Layer stack cannot be empty"))
    }

    pub fn get_active_layer_mut(&mut self) -> &mut RasterLayerNode {
        let active_uid = self.active_layer_uid;
        if let Some(pos) = self.layers.iter().position(|l| l.uid == active_uid) {
            &mut self.layers[pos]
        } else {
            self.layers.last_mut().expect("Layer stack cannot be empty")
        }
    }

    pub fn get_layer_by_uid(&self, uid: u32) -> Option<&RasterLayerNode> {
        self.layers.iter().find(|l| l.uid == uid)
    }

    pub fn get_layer_by_uid_mut(&mut self, uid: u32) -> Option<&mut RasterLayerNode> {
        self.layers.iter_mut().find(|l| l.uid == uid)
    }

    pub fn is_group(&self, uid: u32) -> bool {
        self.get_layer_by_uid(uid)
            .map(|l| l.is_group())
            .unwrap_or(false)
    }

    pub fn paper_color(&self) -> ColorRGBA {
        self.paper_color
    }

    pub fn set_paper_color(&mut self, color: ColorRGBA) {
        self.paper_color = color;
    }

    pub fn paper_visible(&self) -> bool {
        self.paper_visible
    }

    pub fn set_paper_visible(&mut self, visible: bool) {
        self.paper_visible = visible;
    }

    pub fn paper_texture_id(&self) -> &str {
        &self.paper_texture_id
    }

    pub fn set_paper_texture_id(&mut self, texture_id: String) {
        self.paper_texture_id = texture_id;
    }

    pub fn paper_texture_strength(&self) -> f64 {
        self.paper_texture_strength
    }

    pub fn set_paper_texture_strength(&mut self, strength: f64) {
        self.paper_texture_strength = clamp(strength, 0.0, 1.0);
    }

    pub fn add_layer(
        &mut self,
        name: Option<String>,
        parent_uid: Option<u32>,
    ) -> &mut RasterLayerNode {
        let uid = self.next_uid;
        self.next_uid += 1;
        let layer_name = name.unwrap_or_else(|| format!("Layer {}", uid));
        let mut layer = RasterLayerNode::new(uid, layer_name, PixelFormat::RGBA8, None);

        // Determine effective parent
        let mut target_parent = parent_uid;
        if target_parent.is_none() {
            if let Some(active) = self.layers.iter().find(|l| l.uid == self.active_layer_uid) {
                if active.is_group() {
                    target_parent = Some(active.uid);
                } else if active.parent_uid.is_some() {
                    target_parent = active.parent_uid;
                }
            }
        }

        // Validate target parent exists and is a group
        if let Some(p) = target_parent {
            if let Some(pos) = self.layers.iter().position(|l| l.uid == p && l.is_group()) {
                layer.parent_uid = Some(p);
                // Auto-expand parent group so the user immediately sees the new layer
                self.layers[pos].collapsed = false;
            }
        }

        // Determine insertion position in layer stack
        let insert_idx = if let Some(p) = layer.parent_uid {
            let active_idx = self
                .layers
                .iter()
                .position(|l| l.uid == self.active_layer_uid);
            let active_is_sibling = active_idx
                .and_then(|i| self.layers[i].parent_uid)
                .map(|p_act| p_act == p)
                .unwrap_or(false);

            if active_is_sibling {
                active_idx.unwrap() + 1
            } else {
                let p_idx = self
                    .layers
                    .iter()
                    .position(|l| l.uid == p)
                    .unwrap_or(self.layers.len() - 1);
                let mut last_descendant_idx = p_idx;
                let mut descendant_uids = HashSet::new();
                descendant_uids.insert(p);
                for i in (p_idx + 1)..self.layers.len() {
                    if let Some(child_p) = self.layers[i].parent_uid {
                        if descendant_uids.contains(&child_p) {
                            descendant_uids.insert(self.layers[i].uid);
                            last_descendant_idx = i;
                        }
                    }
                }
                last_descendant_idx + 1
            }
        } else {
            let active_idx = self
                .layers
                .iter()
                .position(|l| l.uid == self.active_layer_uid);
            match active_idx {
                Some(idx) => {
                    let mut last_descendant_idx = idx;
                    let mut descendant_uids = HashSet::new();
                    descendant_uids.insert(self.layers[idx].uid);
                    for i in (idx + 1)..self.layers.len() {
                        if let Some(child_p) = self.layers[i].parent_uid {
                            if descendant_uids.contains(&child_p) {
                                descendant_uids.insert(self.layers[i].uid);
                                last_descendant_idx = i;
                            }
                        }
                    }
                    last_descendant_idx + 1
                }
                None => self.layers.len(),
            }
        };

        let bounded_idx = insert_idx.min(self.layers.len());
        self.layers.insert(bounded_idx, layer);
        self.active_layer_uid = uid;
        &mut self.layers[bounded_idx]
    }

    pub fn add_group(
        &mut self,
        name: Option<String>,
        parent_uid: Option<u32>,
    ) -> &mut RasterLayerNode {
        let uid = self.next_uid;
        self.next_uid += 1;
        let group_name = name.unwrap_or_else(|| format!("Group {}", uid));
        let mut group = RasterLayerNode::new_group(uid, group_name, PixelFormat::RGBA8);

        // Determine effective parent
        let mut target_parent = parent_uid;
        if target_parent.is_none() {
            if let Some(active) = self.layers.iter().find(|l| l.uid == self.active_layer_uid) {
                if active.is_group() {
                    target_parent = Some(active.uid);
                } else if active.parent_uid.is_some() {
                    target_parent = active.parent_uid;
                }
            }
        }

        // Validate target parent exists and is a group
        if let Some(p) = target_parent {
            if let Some(pos) = self.layers.iter().position(|l| l.uid == p && l.is_group()) {
                group.parent_uid = Some(p);
                // Auto-expand parent group so the user immediately sees the new subgroup
                self.layers[pos].collapsed = false;
            }
        }

        // Determine insertion position in layer stack
        let insert_idx = if let Some(p) = group.parent_uid {
            let active_idx = self
                .layers
                .iter()
                .position(|l| l.uid == self.active_layer_uid);
            let active_is_sibling = active_idx
                .and_then(|i| self.layers[i].parent_uid)
                .map(|p_act| p_act == p)
                .unwrap_or(false);

            if active_is_sibling {
                active_idx.unwrap() + 1
            } else {
                let p_idx = self
                    .layers
                    .iter()
                    .position(|l| l.uid == p)
                    .unwrap_or(self.layers.len() - 1);
                let mut last_descendant_idx = p_idx;
                let mut descendant_uids = HashSet::new();
                descendant_uids.insert(p);
                for i in (p_idx + 1)..self.layers.len() {
                    if let Some(child_p) = self.layers[i].parent_uid {
                        if descendant_uids.contains(&child_p) {
                            descendant_uids.insert(self.layers[i].uid);
                            last_descendant_idx = i;
                        }
                    }
                }
                last_descendant_idx + 1
            }
        } else {
            let active_idx = self
                .layers
                .iter()
                .position(|l| l.uid == self.active_layer_uid);
            match active_idx {
                Some(idx) => {
                    let mut last_descendant_idx = idx;
                    let mut descendant_uids = HashSet::new();
                    descendant_uids.insert(self.layers[idx].uid);
                    for i in (idx + 1)..self.layers.len() {
                        if let Some(child_p) = self.layers[i].parent_uid {
                            if descendant_uids.contains(&child_p) {
                                descendant_uids.insert(self.layers[i].uid);
                                last_descendant_idx = i;
                            }
                        }
                    }
                    last_descendant_idx + 1
                }
                None => self.layers.len(),
            }
        };

        let bounded_idx = insert_idx.min(self.layers.len());
        self.layers.insert(bounded_idx, group);
        self.active_layer_uid = uid;
        &mut self.layers[bounded_idx]
    }

    pub fn set_layer_parent(&mut self, uid: u32, parent_uid: Option<u32>) -> bool {
        if let Some(p) = parent_uid {
            if p == uid {
                return false;
            }
            if !self
                .get_layer_by_uid(p)
                .map(|l| l.is_group())
                .unwrap_or(false)
            {
                return false;
            }
            // Cycle guard
            let mut curr = Some(p);
            let mut visited = HashSet::new();
            visited.insert(uid);
            while let Some(ancestor) = curr {
                if visited.contains(&ancestor) {
                    return false;
                }
                visited.insert(ancestor);
                curr = self
                    .get_layer_by_uid(ancestor)
                    .and_then(|node| node.parent_uid);
            }
        }

        let Some(layer) = self.get_layer_by_uid_mut(uid) else {
            return false;
        };
        layer.parent_uid = parent_uid;

        if let Some(parent_uid) = parent_uid {
            if let Some(parent) = self.get_layer_by_uid_mut(parent_uid) {
                parent.collapsed = false;
            }
        }

        self.rebuild_hierarchical_order();
        true
    }

    /// Rebuild the compositor stack as a deterministic depth-first traversal
    /// of the hierarchy. Root and sibling order are preserved from the current
    /// stack; every group's complete subtree remains contiguous.
    fn rebuild_hierarchical_order(&mut self) {
        fn append_subtree(
            uid: u32,
            children_by_parent: &HashMap<Option<u32>, Vec<u32>>,
            group_uids: &HashSet<u32>,
            visited: &mut HashSet<u32>,
            ordered_uids: &mut Vec<u32>,
        ) {
            if !visited.insert(uid) {
                return;
            }
            ordered_uids.push(uid);

            if !group_uids.contains(&uid) {
                return;
            }

            if let Some(children) = children_by_parent.get(&Some(uid)) {
                for child_uid in children {
                    append_subtree(
                        *child_uid,
                        children_by_parent,
                        group_uids,
                        visited,
                        ordered_uids,
                    );
                }
            }
        }

        let original_uids: Vec<u32> = self.layers.iter().map(|layer| layer.uid).collect();
        let known_uids: HashSet<u32> = original_uids.iter().copied().collect();
        let group_uids: HashSet<u32> = self
            .layers
            .iter()
            .filter(|layer| layer.is_group())
            .map(|layer| layer.uid)
            .collect();
        let mut children_by_parent: HashMap<Option<u32>, Vec<u32>> = HashMap::new();

        // Scanning the current stack preserves z-order within every sibling set.
        for layer in &self.layers {
            let parent_uid = layer
                .parent_uid
                .filter(|parent_uid| known_uids.contains(parent_uid));
            children_by_parent
                .entry(parent_uid)
                .or_default()
                .push(layer.uid);
        }

        let mut visited = HashSet::with_capacity(self.layers.len());
        let mut ordered_uids = Vec::with_capacity(self.layers.len());

        if let Some(roots) = children_by_parent.get(&None) {
            for root_uid in roots {
                append_subtree(
                    *root_uid,
                    &children_by_parent,
                    &group_uids,
                    &mut visited,
                    &mut ordered_uids,
                );
            }
        }

        // Preserve malformed/orphaned or cyclic legacy nodes deterministically
        // rather than dropping document data during a structural operation.
        for uid in original_uids {
            append_subtree(
                uid,
                &children_by_parent,
                &group_uids,
                &mut visited,
                &mut ordered_uids,
            );
        }

        let mut nodes_by_uid: HashMap<u32, RasterLayerNode> = std::mem::take(&mut self.layers)
            .into_iter()
            .map(|layer| (layer.uid, layer))
            .collect();
        self.layers = ordered_uids
            .into_iter()
            .filter_map(|uid| nodes_by_uid.remove(&uid))
            .collect();
    }

    pub fn set_layer_collapsed(&mut self, uid: u32, collapsed: bool) -> bool {
        if let Some(layer) = self.get_layer_by_uid_mut(uid) {
            layer.collapsed = collapsed;
            true
        } else {
            false
        }
    }

    pub fn set_group_pass_through(&mut self, uid: u32, pass_through: bool) -> bool {
        if let Some(layer) = self.get_layer_by_uid_mut(uid) {
            if layer.is_group() {
                layer.blend_mode = if pass_through {
                    BlendMode::PassThrough
                } else {
                    BlendMode::Normal
                };
                return true;
            }
        }
        false
    }

    pub fn get_effective_opacity(&self, uid: u32) -> f64 {
        get_effective_opacity_from_slice(&self.layers, uid)
    }

    pub fn is_effectively_visible(&self, uid: u32) -> bool {
        is_effectively_visible_from_slice(&self.layers, uid)
    }

    pub fn get_isolated_group_ancestor(&self, uid: u32) -> Option<u32> {
        get_isolated_group_ancestor_from_slice(&self.layers, uid)
    }

    pub fn get_relative_opacity(&self, uid: u32, isolated_ancestor_uid: u32) -> f64 {
        get_relative_opacity_from_slice(&self.layers, uid, isolated_ancestor_uid)
    }

    pub fn duplicate_layer(&mut self, uid: u32) -> Option<u32> {
        let idx = self.layers.iter().position(|l| l.uid == uid)?;
        let src = &self.layers[idx];

        if !src.is_group() {
            let new_uid = self.next_uid;
            self.next_uid += 1;
            let mut copy = RasterLayerNode::new(
                new_uid,
                format!("{} Copy", src.name),
                src.grid.format(),
                Some(src.grid.clone_cow()),
            );
            copy.visible = src.visible;
            copy.locked = src.locked;
            copy.alpha_lock = src.alpha_lock;
            copy.clipping_mask = src.clipping_mask;
            copy.opacity = src.opacity;
            copy.blend_mode = src.blend_mode;
            copy.parent_uid = src.parent_uid;
            copy.collapsed = src.collapsed;

            self.layers.insert(idx + 1, copy);
            self.active_layer_uid = new_uid;
            Some(new_uid)
        } else {
            // Group duplicate: duplicate group and all descendants
            let mut descendant_indices = Vec::new();
            let mut descendant_uids = HashSet::new();
            descendant_uids.insert(uid);

            let mut changed = true;
            while changed {
                changed = false;
                for (i, l) in self.layers.iter().enumerate() {
                    if let Some(p) = l.parent_uid {
                        if descendant_uids.contains(&p) && !descendant_uids.contains(&l.uid) {
                            descendant_uids.insert(l.uid);
                            descendant_indices.push(i);
                            changed = true;
                        }
                    }
                }
            }

            let mut uid_map: HashMap<u32, u32> = HashMap::new();
            let new_group_uid = self.next_uid;
            self.next_uid += 1;
            uid_map.insert(uid, new_group_uid);

            for &di in &descendant_indices {
                let old_u = self.layers[di].uid;
                let new_u = self.next_uid;
                self.next_uid += 1;
                uid_map.insert(old_u, new_u);
            }

            let mut new_nodes = Vec::new();
            let orig_group = &self.layers[idx];
            let mut copy_group = RasterLayerNode::new_group(
                new_group_uid,
                format!("{} Copy", orig_group.name),
                orig_group.grid.format(),
            );
            copy_group.visible = orig_group.visible;
            copy_group.locked = orig_group.locked;
            copy_group.opacity = orig_group.opacity;
            copy_group.blend_mode = orig_group.blend_mode;
            copy_group.parent_uid = orig_group.parent_uid;
            copy_group.collapsed = orig_group.collapsed;
            new_nodes.push(copy_group);

            for &di in &descendant_indices {
                let child = &self.layers[di];
                let new_c_uid = uid_map[&child.uid];
                let new_p_uid = child.parent_uid.and_then(|p| uid_map.get(&p).copied());
                let mut copy_child = if child.is_group() {
                    RasterLayerNode::new_group(new_c_uid, child.name.clone(), child.grid.format())
                } else {
                    RasterLayerNode::new(
                        new_c_uid,
                        child.name.clone(),
                        child.grid.format(),
                        Some(child.grid.clone_cow()),
                    )
                };
                copy_child.visible = child.visible;
                copy_child.locked = child.locked;
                copy_child.alpha_lock = child.alpha_lock;
                copy_child.clipping_mask = child.clipping_mask;
                copy_child.opacity = child.opacity;
                copy_child.blend_mode = child.blend_mode;
                copy_child.parent_uid = new_p_uid;
                copy_child.collapsed = child.collapsed;
                new_nodes.push(copy_child);
            }

            let insert_pos = idx + 1;
            for (offset, node) in new_nodes.into_iter().enumerate() {
                self.layers.insert(insert_pos + offset, node);
            }

            self.rebuild_hierarchical_order();
            self.active_layer_uid = new_group_uid;
            Some(new_group_uid)
        }
    }

    pub fn delete_layer(&mut self, uid: u32) -> bool {
        if self.layers.len() <= 1 {
            return false;
        }

        let mut uids_to_remove = HashSet::new();
        uids_to_remove.insert(uid);
        let mut changed = true;
        while changed {
            changed = false;
            for l in &self.layers {
                if let Some(p) = l.parent_uid {
                    if uids_to_remove.contains(&p) && !uids_to_remove.contains(&l.uid) {
                        uids_to_remove.insert(l.uid);
                        changed = true;
                    }
                }
            }
        }

        if self.layers.len() <= uids_to_remove.len() {
            return false;
        }

        self.layers.retain(|l| !uids_to_remove.contains(&l.uid));

        if uids_to_remove.contains(&self.active_layer_uid) {
            self.active_layer_uid = self.layers.last().map(|l| l.uid).unwrap_or(0);
        }
        true
    }

    /// Move a layer one position within its sibling set. Groups move with
    /// their complete subtrees; a move never crosses a parent boundary.
    pub fn reorder_layer(&mut self, uid: u32, direction_up: bool) -> bool {
        let Some(layer) = self.layers.iter().find(|layer| layer.uid == uid) else {
            return false;
        };
        let parent_uid = layer.parent_uid;
        let siblings: Vec<u32> = self
            .layers
            .iter()
            .filter(|candidate| candidate.parent_uid == parent_uid)
            .map(|candidate| candidate.uid)
            .collect();
        let Some(sibling_idx) = siblings.iter().position(|sibling_uid| *sibling_uid == uid) else {
            return false;
        };

        let target_sibling_idx = if direction_up {
            sibling_idx + 1
        } else if sibling_idx > 0 {
            sibling_idx - 1
        } else {
            return false;
        };
        let Some(target_uid) = siblings.get(target_sibling_idx).copied() else {
            return false;
        };

        let Some(current_idx) = self.layers.iter().position(|layer| layer.uid == uid) else {
            return false;
        };
        let Some(target_idx) = self.layers.iter().position(|layer| layer.uid == target_uid) else {
            return false;
        };

        self.layers.swap(current_idx, target_idx);
        self.rebuild_hierarchical_order();
        true
    }

    pub fn reorder_and_reparent(
        &mut self,
        new_uids: &[u32],
        parent_map: &HashMap<u32, Option<u32>>,
    ) -> bool {
        if new_uids.len() != self.layers.len() {
            return false;
        }
        let current_set: HashSet<u32> = self.layers.iter().map(|l| l.uid).collect();
        for u in new_uids {
            if !current_set.contains(u) {
                return false;
            }
        }

        // Validate cycle freedom with proposed parent_map
        for &u in new_uids {
            if let Some(target_p) = parent_map.get(&u).copied().flatten() {
                if target_p == u {
                    return false;
                }
                let mut curr = Some(target_p);
                let mut visited = HashSet::new();
                visited.insert(u);
                while let Some(ancestor) = curr {
                    if visited.contains(&ancestor) {
                        return false;
                    }
                    visited.insert(ancestor);
                    curr = parent_map.get(&ancestor).copied().unwrap_or_else(|| {
                        self.layers
                            .iter()
                            .find(|l| l.uid == ancestor)
                            .and_then(|l| l.parent_uid)
                    });
                }
            }
        }

        let mut reordered = Vec::with_capacity(new_uids.len());
        for &u in new_uids {
            if let Some(pos) = self.layers.iter().position(|l| l.uid == u) {
                let mut node = self.layers.remove(pos);
                if let Some(new_p) = parent_map.get(&u) {
                    node.parent_uid = *new_p;
                }
                reordered.push(node);
            }
        }

        self.layers = reordered;
        if !self.layers.iter().any(|l| l.uid == self.active_layer_uid) {
            self.active_layer_uid = self.layers.last().map(|l| l.uid).unwrap_or(0);
        }
        self.rebuild_hierarchical_order();
        true
    }

    pub fn merge_layer_down(
        &mut self,
        uid: u32,
        canvas_width: usize,
        canvas_height: usize,
        color_space: ColorSpaceMode,
    ) -> (bool, Option<Rect>) {
        let idx = match self.layers.iter().position(|l| l.uid == uid) {
            Some(i) => i,
            None => return (false, None),
        };
        let top_layer = &self.layers[idx];
        if top_layer.is_group() {
            return (false, None);
        }

        let parent_uid = top_layer.parent_uid;
        let siblings: Vec<u32> = self
            .layers
            .iter()
            .filter(|layer| layer.parent_uid == parent_uid)
            .map(|layer| layer.uid)
            .collect();
        let Some(sibling_idx) = siblings.iter().position(|sibling_uid| *sibling_uid == uid) else {
            return (false, None);
        };
        if sibling_idx == 0 {
            return (false, None);
        }
        let bottom_uid = siblings[sibling_idx - 1];
        let Some(bottom_idx) = self.layers.iter().position(|layer| layer.uid == bottom_uid) else {
            return (false, None);
        };

        // Merge only into the immediately preceding drawing sibling. This
        // prevents a nested layer from merging into a parent group or across
        // a group boundary.
        if self.layers[bottom_idx].is_group() || bottom_idx + 1 != idx {
            return (false, None);
        }

        let top = self.layers.remove(idx);
        let bottom = &mut self.layers[bottom_idx];

        let can_reuse_untouched_bottom_cow = bottom.visible && bottom.opacity >= 0.999;
        let mut next_grid = if can_reuse_untouched_bottom_cow {
            bottom.grid.clone_cow()
        } else {
            SparseTileGrid::new(bottom.grid.format())
        };

        let mut tile_coords_map: HashMap<(i32, i32), ()> = HashMap::new();
        if !can_reuse_untouched_bottom_cow {
            for (_key, tile) in bottom.grid.entries() {
                tile_coords_map.insert((tile.tx(), tile.ty()), ());
            }
        }
        for (_key, tile) in top.grid.entries() {
            tile_coords_map.insert((tile.tx(), tile.ty()), ());
        }

        let mut tile_scratch_buf = vec![0u8; TILE_SIZE * TILE_SIZE * 4];
        let mut min_x = canvas_width as i32;
        let mut min_y = canvas_height as i32;
        let mut max_x = -1i32;
        let mut max_y = -1i32;

        for &(tx, ty) in tile_coords_map.keys() {
            let origin_x = tx * TILE_SIZE as i32;
            let origin_y = ty * TILE_SIZE as i32;
            if origin_x >= canvas_width as i32 || origin_y >= canvas_height as i32 {
                continue;
            }

            let region_w = (TILE_SIZE as i32).min(canvas_width as i32 - origin_x);
            let region_h = (TILE_SIZE as i32).min(canvas_height as i32 - origin_y);

            if origin_x < min_x {
                min_x = origin_x;
            }
            if origin_y < min_y {
                min_y = origin_y;
            }
            if origin_x + region_w > max_x {
                max_x = origin_x + region_w;
            }
            if origin_y + region_h > max_y {
                max_y = origin_y + region_h;
            }

            tile_scratch_buf.fill(0);
            let b_tile = bottom.grid.get_tile(tx, ty);
            let t_tile = top.grid.get_tile(tx, ty);

            if let Some(b) = b_tile {
                if bottom.visible && bottom.opacity > 0.001 {
                    let b_bytes = b.view();
                    if bottom.opacity >= 0.999 {
                        tile_scratch_buf.copy_from_slice(b_bytes);
                    } else {
                        for i in (0..b_bytes.len()).step_by(4) {
                            let a = ((b_bytes[i + 3] as f64) * bottom.opacity).round() as u8;
                            if a > 0 {
                                tile_scratch_buf[i] = b_bytes[i];
                                tile_scratch_buf[i + 1] = b_bytes[i + 1];
                                tile_scratch_buf[i + 2] = b_bytes[i + 2];
                                tile_scratch_buf[i + 3] = a;
                            }
                        }
                    }
                }
            }

            if let Some(t) = t_tile {
                if top.visible && top.opacity > 0.001 {
                    let t_bytes = t.view();
                    for ly in 0..region_h as usize {
                        for lx in 0..region_w as usize {
                            let off = (ly * TILE_SIZE + lx) * 4;
                            let raw_src_a = t_bytes[off + 3];
                            if raw_src_a == 0 {
                                continue;
                            }

                            let dst_a = (tile_scratch_buf[off + 3] as f32) / 255.0;
                            let mut src_a = ((raw_src_a as f32) / 255.0) * (top.opacity as f32);
                            if top.clipping_mask {
                                src_a *= dst_a;
                                if src_a <= 0.001 {
                                    continue;
                                }
                            }

                            if top.blend_mode == BlendMode::Erase {
                                let next_a =
                                    clamp((dst_a * (1.0 - src_a) * 255.0).round() as i32, 0, 255)
                                        as u8;
                                tile_scratch_buf[off + 3] = next_a;
                                if next_a == 0 {
                                    tile_scratch_buf[off] = 0;
                                    tile_scratch_buf[off + 1] = 0;
                                    tile_scratch_buf[off + 2] = 0;
                                }
                                continue;
                            }

                            let d_r = tile_scratch_buf[off];
                            let d_g = tile_scratch_buf[off + 1];
                            let d_b = tile_scratch_buf[off + 2];

                            Self::blend_pixel_rgba8_into(
                                &mut tile_scratch_buf,
                                off,
                                t_bytes[off],
                                t_bytes[off + 1],
                                t_bytes[off + 2],
                                src_a,
                                d_r,
                                d_g,
                                d_b,
                                dst_a,
                                top.blend_mode,
                                color_space,
                            );
                        }
                    }
                }
            }

            let out_tile_bytes = next_grid.get_or_create_mutable_tile(tx, ty);
            out_tile_bytes.copy_from_slice(&tile_scratch_buf);
        }

        next_grid.prune_empty_tiles();
        bottom.grid = next_grid;
        bottom.opacity = 1.0;
        self.active_layer_uid = bottom.uid;

        let dirty_rect = if max_x > min_x && max_y > min_y {
            Some(Rect {
                x: min_x as f64,
                y: min_y as f64,
                width: (max_x - min_x) as f64,
                height: (max_y - min_y) as f64,
            })
        } else {
            None
        };

        (true, dirty_rect)
    }

    pub fn flatten_group(
        &mut self,
        group_uid: u32,
        canvas_width: usize,
        canvas_height: usize,
        color_space: ColorSpaceMode,
    ) -> (bool, Option<Rect>) {
        let group_idx = match self.layers.iter().position(|l| l.uid == group_uid) {
            Some(i) => i,
            None => return (false, None),
        };

        if !self.layers[group_idx].is_group() {
            return (false, None);
        }

        let mut descendant_uids = HashSet::new();
        descendant_uids.insert(group_uid);
        let mut changed = true;
        while changed {
            changed = false;
            for l in &self.layers {
                if let Some(p) = l.parent_uid {
                    if descendant_uids.contains(&p) && !descendant_uids.contains(&l.uid) {
                        descendant_uids.insert(l.uid);
                        changed = true;
                    }
                }
            }
        }
        descendant_uids.remove(&group_uid);

        if descendant_uids.is_empty() {
            let g = &mut self.layers[group_idx];
            g.node_type = LayerNodeType::Drawing;
            if g.blend_mode == BlendMode::PassThrough {
                g.blend_mode = BlendMode::Normal;
            }
            return (true, None);
        }

        let children: Vec<RasterLayerNode> = self
            .layers
            .iter()
            .filter(|l| descendant_uids.contains(&l.uid))
            .cloned()
            .collect();

        let mut min_tx = i32::MAX;
        let mut max_tx = i32::MIN;
        let mut min_ty = i32::MAX;
        let mut max_ty = i32::MIN;
        let mut has_any_tile = false;

        for child in &children {
            for (_key, tile) in child.grid.entries() {
                has_any_tile = true;
                if tile.tx() < min_tx {
                    min_tx = tile.tx();
                }
                if tile.tx() > max_tx {
                    max_tx = tile.tx();
                }
                if tile.ty() < min_ty {
                    min_ty = tile.ty();
                }
                if tile.ty() > max_ty {
                    max_ty = tile.ty();
                }
            }
        }

        let mut flattened_grid = SparseTileGrid::new(PixelFormat::RGBA8);

        if has_any_tile {
            let mut tile_buf = vec![0u8; TILE_SIZE * TILE_SIZE * 4];

            for ty in min_ty..=max_ty {
                for tx in min_tx..=max_tx {
                    tile_buf.fill(0);
                    let mut tile_has_pixels = false;

                    for child in &children {
                        if !child.visible || child.opacity <= 0.001 {
                            continue;
                        }
                        let c_tile = match child.grid.get_tile(tx, ty) {
                            Some(t) => t,
                            None => continue,
                        };
                        let c_bytes = c_tile.view();

                        for i in 0..(TILE_SIZE * TILE_SIZE) {
                            let off = i * 4;
                            let raw_src_a = c_bytes[off + 3];
                            if raw_src_a == 0 {
                                continue;
                            }
                            let src_a = ((raw_src_a as f32) / 255.0) * (child.opacity as f32);
                            let dst_a = (tile_buf[off + 3] as f32) / 255.0;

                            if child.blend_mode == BlendMode::Erase {
                                let next_a =
                                    clamp((dst_a * (1.0 - src_a) * 255.0).round() as i32, 0, 255)
                                        as u8;
                                tile_buf[off + 3] = next_a;
                                if next_a > 0 {
                                    tile_has_pixels = true;
                                }
                                continue;
                            }

                            let d_r = tile_buf[off];
                            let d_g = tile_buf[off + 1];
                            let d_b = tile_buf[off + 2];

                            Self::blend_pixel_rgba8_into(
                                &mut tile_buf,
                                off,
                                c_bytes[off],
                                c_bytes[off + 1],
                                c_bytes[off + 2],
                                src_a,
                                d_r,
                                d_g,
                                d_b,
                                dst_a,
                                child.blend_mode,
                                color_space,
                            );
                            if tile_buf[off + 3] > 0 {
                                tile_has_pixels = true;
                            }
                        }
                    }

                    if tile_has_pixels {
                        flattened_grid.set_tile_direct(tx, ty, &tile_buf);
                    }
                }
            }
        }

        self.layers.retain(|l| !descendant_uids.contains(&l.uid));

        if let Some(pos) = self.layers.iter().position(|l| l.uid == group_uid) {
            let g = &mut self.layers[pos];
            g.node_type = LayerNodeType::Drawing;
            if g.blend_mode == BlendMode::PassThrough {
                g.blend_mode = BlendMode::Normal;
            }
            g.grid = flattened_grid;
        }

        self.active_layer_uid = group_uid;

        let dirty_rect = if has_any_tile {
            let x0 = (min_tx * TILE_SIZE as i32).max(0) as f64;
            let y0 = (min_ty * TILE_SIZE as i32).max(0) as f64;
            let x1 = (((max_tx + 1) * TILE_SIZE as i32) as usize).min(canvas_width) as f64;
            let y1 = (((max_ty + 1) * TILE_SIZE as i32) as usize).min(canvas_height) as f64;
            Some(Rect {
                x: x0,
                y: y0,
                width: (x1 - x0).max(1.0),
                height: (y1 - y0).max(1.0),
            })
        } else {
            None
        };

        (true, dirty_rect)
    }

    pub fn clone_stack_cow(&self) -> LayerStackSnapshot {
        LayerStackSnapshot {
            layers: self.layers.iter().map(|l| l.clone_cow()).collect(),
            active_uid: self.active_layer_uid,
            paper_color: self.paper_color,
            paper_texture_id: self.paper_texture_id.clone(),
            paper_texture_strength: self.paper_texture_strength,
        }
    }

    pub fn restore_stack_cow(&mut self, snapshot: LayerStackSnapshot) {
        self.layers = snapshot.layers.iter().map(|l| l.clone_cow()).collect();
        self.active_layer_uid = snapshot.active_uid;
        self.paper_color = snapshot.paper_color;
        self.paper_texture_id = snapshot.paper_texture_id;
        self.paper_texture_strength = snapshot.paper_texture_strength;

        for l in &self.layers {
            if l.uid >= self.next_uid {
                self.next_uid = l.uid + 1;
            }
        }
    }

    #[inline]
    pub fn blend_channel(mode: BlendMode, src: f32, dst: f32) -> f32 {
        match mode {
            BlendMode::Normal | BlendMode::PassThrough => src,
            BlendMode::Multiply => src * dst,
            BlendMode::Screen => src + dst - src * dst,
            BlendMode::Overlay => {
                if dst < 0.5 {
                    2.0 * src * dst
                } else {
                    1.0 - 2.0 * (1.0 - src) * (1.0 - dst)
                }
            }
            BlendMode::Darken => src.min(dst),
            BlendMode::Lighten => src.max(dst),
            BlendMode::ColorDodge => {
                if src >= 0.999 {
                    1.0
                } else {
                    (dst / (1.0 - src)).min(1.0)
                }
            }
            BlendMode::ColorBurn => {
                if src <= 0.001 {
                    0.0
                } else {
                    1.0 - ((1.0 - dst) / src).min(1.0)
                }
            }
            BlendMode::HardLight => {
                if src < 0.5 {
                    2.0 * src * dst
                } else {
                    1.0 - 2.0 * (1.0 - src) * (1.0 - dst)
                }
            }
            BlendMode::SoftLight => (1.0 - 2.0 * src) * dst * dst + 2.0 * src * dst,
            BlendMode::Difference => (dst - src).abs(),
            BlendMode::Exclusion => src + dst - 2.0 * src * dst,
            BlendMode::Luminosity => src,
            BlendMode::Erase => dst,
        }
    }

    pub fn blend_luminosity_rgb(
        s_r: f32,
        s_g: f32,
        s_b: f32,
        d_r: f32,
        d_g: f32,
        d_b: f32,
    ) -> (f32, f32, f32) {
        let lum_src = 0.299 * s_r + 0.587 * s_g + 0.114 * s_b;
        let lum_dst = 0.299 * d_r + 0.587 * d_g + 0.114 * d_b;
        let diff = lum_src - lum_dst;
        let mut r = d_r + diff;
        let mut g = d_g + diff;
        let mut b = d_b + diff;

        let l = 0.299 * r + 0.587 * g + 0.114 * b;
        let min_c = r.min(g).min(b);
        let max_c = r.max(g).max(b);

        if min_c < 0.0 && (l - min_c).abs() > 1e-6 {
            let factor = l / (l - min_c);
            r = l + (r - l) * factor;
            g = l + (g - l) * factor;
            b = l + (b - l) * factor;
        }
        if max_c > 1.0 && (max_c - l).abs() > 1e-6 {
            let factor = (1.0 - l) / (max_c - l);
            r = l + (r - l) * factor;
            g = l + (g - l) * factor;
            b = l + (b - l) * factor;
        }
        (clamp(r, 0.0, 1.0), clamp(g, 0.0, 1.0), clamp(b, 0.0, 1.0))
    }

    #[inline]
    pub fn blend_pixel_rgba8_into(
        out_buffer: &mut [u8],
        out_off: usize,
        s_r8: u8,
        s_g8: u8,
        s_b8: u8,
        src_a: f32,
        d_r8: u8,
        d_g8: u8,
        d_b8: u8,
        dst_a: f32,
        mode: BlendMode,
        color_space: ColorSpaceMode,
    ) {
        let out_a = src_a + dst_a * (1.0 - src_a);
        if out_a <= 0.0001 {
            out_buffer[out_off] = 0;
            out_buffer[out_off + 1] = 0;
            out_buffer[out_off + 2] = 0;
            out_buffer[out_off + 3] = 0;
            return;
        }
        let inv_out_a = 1.0 / out_a;

        if mode == BlendMode::Normal || mode == BlendMode::PassThrough {
            if color_space == ColorSpaceMode::LinearLight {
                let s_r = ColorEngine::srgb8_to_linear(s_r8);
                let s_g = ColorEngine::srgb8_to_linear(s_g8);
                let s_b = ColorEngine::srgb8_to_linear(s_b8);

                let d_r = ColorEngine::srgb8_to_linear(d_r8);
                let d_g = ColorEngine::srgb8_to_linear(d_g8);
                let d_b = ColorEngine::srgb8_to_linear(d_b8);

                let eff_b_r = if dst_a < 0.001 {
                    s_r
                } else {
                    d_r + (s_r - d_r) * dst_a
                };
                let eff_b_g = if dst_a < 0.001 {
                    s_g
                } else {
                    d_g + (s_g - d_g) * dst_a
                };
                let eff_b_b = if dst_a < 0.001 {
                    s_b
                } else {
                    d_b + (s_b - d_b) * dst_a
                };

                let mix_r = (eff_b_r * src_a + d_r * dst_a * (1.0 - src_a)) * inv_out_a;
                let mix_g = (eff_b_g * src_a + d_g * dst_a * (1.0 - src_a)) * inv_out_a;
                let mix_b = (eff_b_b * src_a + d_b * dst_a * (1.0 - src_a)) * inv_out_a;

                out_buffer[out_off] = ColorEngine::linear_to_srgb8(mix_r);
                out_buffer[out_off + 1] = ColorEngine::linear_to_srgb8(mix_g);
                out_buffer[out_off + 2] = ColorEngine::linear_to_srgb8(mix_b);
                out_buffer[out_off + 3] = clamp((out_a * 255.0).round() as i32, 0, 255) as u8;
            } else {
                let s_r = (s_r8 as f32) / 255.0;
                let s_g = (s_g8 as f32) / 255.0;
                let s_b = (s_b8 as f32) / 255.0;

                let d_r = (d_r8 as f32) / 255.0;
                let d_g = (d_g8 as f32) / 255.0;
                let d_b = (d_b8 as f32) / 255.0;

                let eff_b_r = if dst_a < 0.001 {
                    s_r
                } else {
                    d_r + (s_r - d_r) * dst_a
                };
                let eff_b_g = if dst_a < 0.001 {
                    s_g
                } else {
                    d_g + (s_g - d_g) * dst_a
                };
                let eff_b_b = if dst_a < 0.001 {
                    s_b
                } else {
                    d_b + (s_b - d_b) * dst_a
                };

                let mix_r = (eff_b_r * src_a + d_r * dst_a * (1.0 - src_a)) * inv_out_a;
                let mix_g = (eff_b_g * src_a + d_g * dst_a * (1.0 - src_a)) * inv_out_a;
                let mix_b = (eff_b_b * src_a + d_b * dst_a * (1.0 - src_a)) * inv_out_a;

                out_buffer[out_off] = clamp((mix_r * 255.0).round() as i32, 0, 255) as u8;
                out_buffer[out_off + 1] = clamp((mix_g * 255.0).round() as i32, 0, 255) as u8;
                out_buffer[out_off + 2] = clamp((mix_b * 255.0).round() as i32, 0, 255) as u8;
                out_buffer[out_off + 3] = clamp((out_a * 255.0).round() as i32, 0, 255) as u8;
            }
            return;
        }

        if color_space == ColorSpaceMode::LinearLight {
            let s_r = ColorEngine::srgb8_to_linear(s_r8);
            let s_g = ColorEngine::srgb8_to_linear(s_g8);
            let s_b = ColorEngine::srgb8_to_linear(s_b8);

            let d_r = ColorEngine::srgb8_to_linear(d_r8);
            let d_g = ColorEngine::srgb8_to_linear(d_g8);
            let d_b = ColorEngine::srgb8_to_linear(d_b8);

            let (b_r, b_g, b_b) = if mode == BlendMode::Luminosity {
                Self::blend_luminosity_rgb(s_r, s_g, s_b, d_r, d_g, d_b)
            } else {
                (
                    Self::blend_channel(mode, s_r, d_r),
                    Self::blend_channel(mode, s_g, d_g),
                    Self::blend_channel(mode, s_b, d_b),
                )
            };

            let eff_b_r = if dst_a < 0.001 {
                s_r
            } else {
                d_r + (b_r - d_r) * dst_a
            };
            let eff_b_g = if dst_a < 0.001 {
                s_g
            } else {
                d_g + (b_g - d_g) * dst_a
            };
            let eff_b_b = if dst_a < 0.001 {
                s_b
            } else {
                d_b + (b_b - d_b) * dst_a
            };

            let mix_r = (eff_b_r * src_a + d_r * dst_a * (1.0 - src_a)) * inv_out_a;
            let mix_g = (eff_b_g * src_a + d_g * dst_a * (1.0 - src_a)) * inv_out_a;
            let mix_b = (eff_b_b * src_a + d_b * dst_a * (1.0 - src_a)) * inv_out_a;

            out_buffer[out_off] = ColorEngine::linear_to_srgb8(mix_r);
            out_buffer[out_off + 1] = ColorEngine::linear_to_srgb8(mix_g);
            out_buffer[out_off + 2] = ColorEngine::linear_to_srgb8(mix_b);
            out_buffer[out_off + 3] = clamp((out_a * 255.0).round() as i32, 0, 255) as u8;
        } else {
            let s_r = (s_r8 as f32) / 255.0;
            let s_g = (s_g8 as f32) / 255.0;
            let s_b = (s_b8 as f32) / 255.0;

            let d_r = (d_r8 as f32) / 255.0;
            let d_g = (d_g8 as f32) / 255.0;
            let d_b = (d_b8 as f32) / 255.0;

            let (b_r, b_g, b_b) = if mode == BlendMode::Luminosity {
                Self::blend_luminosity_rgb(s_r, s_g, s_b, d_r, d_g, d_b)
            } else {
                (
                    Self::blend_channel(mode, s_r, d_r),
                    Self::blend_channel(mode, s_g, d_g),
                    Self::blend_channel(mode, s_b, d_b),
                )
            };

            let eff_b_r = if dst_a < 0.001 {
                s_r
            } else {
                d_r + (b_r - d_r) * dst_a
            };
            let eff_b_g = if dst_a < 0.001 {
                s_g
            } else {
                d_g + (b_g - d_g) * dst_a
            };
            let eff_b_b = if dst_a < 0.001 {
                s_b
            } else {
                d_b + (b_b - d_b) * dst_a
            };

            let mix_r = (eff_b_r * src_a + d_r * dst_a * (1.0 - src_a)) * inv_out_a;
            let mix_g = (eff_b_g * src_a + d_g * dst_a * (1.0 - src_a)) * inv_out_a;
            let mix_b = (eff_b_b * src_a + d_b * dst_a * (1.0 - src_a)) * inv_out_a;

            out_buffer[out_off] = clamp((mix_r * 255.0).round() as i32, 0, 255) as u8;
            out_buffer[out_off + 1] = clamp((mix_g * 255.0).round() as i32, 0, 255) as u8;
            out_buffer[out_off + 2] = clamp((mix_b * 255.0).round() as i32, 0, 255) as u8;
            out_buffer[out_off + 3] = clamp((out_a * 255.0).round() as i32, 0, 255) as u8;
        }
    }

    pub fn composite_layers_to_buffer(
        layers: &[RasterLayerNode],
        scratch_grid: Option<&SparseTileGrid>,
        scratch_target_layer_uid: u32,
        paper_color: ColorRGBA,
        paper_visible: bool,
        canvas_width: usize,
        canvas_height: usize,
        color_space: ColorSpaceMode,
        out_buffer: &mut [u8],
        dirty_rect: Option<Rect>,
        paper_texture_id: &str,
        paper_texture_strength: f64,
    ) {
        let (region_x0, region_y0, region_x1, region_y1) = if let Some(rect) = dirty_rect {
            let x0 = (rect.x.floor() as i32).max(0);
            let y0 = (rect.y.floor() as i32).max(0);
            let x1 = ((rect.x + rect.width - 1.0).ceil() as i32).min(canvas_width as i32 - 1);
            let y1 = ((rect.y + rect.height - 1.0).ceil() as i32).min(canvas_height as i32 - 1);
            (x0, y0, x1, y1)
        } else {
            (0, 0, canvas_width as i32 - 1, canvas_height as i32 - 1)
        };

        if region_x1 < region_x0 || region_y1 < region_y0 {
            return;
        }

        let pr = if paper_visible { paper_color.r } else { 0 };
        let pg = if paper_visible { paper_color.g } else { 0 };
        let pb = if paper_visible { paper_color.b } else { 0 };
        let pa = if paper_visible { paper_color.a } else { 0 };
        let has_paper_grain =
            paper_visible && paper_texture_id != "none" && paper_texture_strength > 0.001;

        if !has_paper_grain && dirty_rect.is_none() {
            let packed_paper = u32::from_le_bytes([pr, pg, pb, pa]);
            let u32_slice: &mut [u32] = bytemuck_cast_u8_to_u32(out_buffer);
            u32_slice.fill(packed_paper);
        } else if !has_paper_grain {
            let packed_paper = u32::from_le_bytes([pr, pg, pb, pa]);
            let u32_slice: &mut [u32] = bytemuck_cast_u8_to_u32(out_buffer);
            let width_in_row = (region_x1 - region_x0 + 1) as usize;
            for py in region_y0..=region_y1 {
                let row_start = (py as usize) * canvas_width + (region_x0 as usize);
                u32_slice[row_start..row_start + width_in_row].fill(packed_paper);
            }
        } else {
            let grain_depth = paper_texture_strength * 0.18;
            for py in region_y0..=region_y1 {
                let mut off = ((py as usize) * canvas_width + (region_x0 as usize)) * 4;
                for px in region_x0..=region_x1 {
                    let g_val = TextureEngine::sample_paper_grain(
                        px as f64,
                        py as f64,
                        paper_texture_id,
                        1.0,
                    );
                    let shade = 1.0 - (1.0 - g_val) * grain_depth;
                    out_buffer[off] = clamp(((pr as f64) * shade).round() as i32, 0, 255) as u8;
                    out_buffer[off + 1] = clamp(((pg as f64) * shade).round() as i32, 0, 255) as u8;
                    out_buffer[off + 2] = clamp(((pb as f64) * shade).round() as i32, 0, 255) as u8;
                    out_buffer[off + 3] = pa;
                    off += 4;
                }
            }
        }

        let region_w = (region_x1 - region_x0 + 1) as usize;
        let region_h = (region_y1 - region_y0 + 1) as usize;
        let any_clipping_mask = layers.iter().any(|l| l.clipping_mask);
        let mut base_layer_alpha = if any_clipping_mask {
            Some(vec![0u8; region_w * region_h])
        } else {
            None
        };
        let mut clipping_base_visible = false;

        // GroupBlender: Track active isolated group
        let mut active_isolated_group: Option<u32> = None;
        let mut group_scratch_buffer: Vec<u8> = Vec::new();

        let flush_active_group = |active_grp_uid: u32, grp_buf: &[u8], out_buf: &mut [u8]| {
            if let Some(grp_layer) = layers.iter().find(|l| l.uid == active_grp_uid) {
                let g_eff_opacity = get_effective_opacity_from_slice(layers, active_grp_uid);
                if g_eff_opacity > 0.001 {
                    for py in region_y0..=region_y1 {
                        let row_canvas_idx = (py as usize) * canvas_width;
                        let row_region_idx = ((py - region_y0) as usize) * region_w;
                        for px in region_x0..=region_x1 {
                            let g_off = (row_region_idx + ((px - region_x0) as usize)) * 4;
                            let g_raw_a = grp_buf[g_off + 3];
                            if g_raw_a == 0 {
                                continue;
                            }
                            let src_a = ((g_raw_a as f32) / 255.0) * (g_eff_opacity as f32);
                            let out_off = (row_canvas_idx + (px as usize)) * 4;
                            let dst_a = (out_buf[out_off + 3] as f32) / 255.0;

                            if grp_layer.blend_mode == BlendMode::Erase {
                                let next_a = dst_a * (1.0 - src_a);
                                out_buf[out_off + 3] =
                                    clamp((next_a * 255.0).round() as i32, 0, 255) as u8;
                                continue;
                            }

                            let d_r = out_buf[out_off];
                            let d_g = out_buf[out_off + 1];
                            let d_b = out_buf[out_off + 2];

                            Self::blend_pixel_rgba8_into(
                                out_buf,
                                out_off,
                                grp_buf[g_off],
                                grp_buf[g_off + 1],
                                grp_buf[g_off + 2],
                                src_a,
                                d_r,
                                d_g,
                                d_b,
                                dst_a,
                                grp_layer.blend_mode,
                                color_space,
                            );
                        }
                    }
                }
            }
        };

        for layer_idx in 0..layers.len() {
            let layer = &layers[layer_idx];

            if layer.is_group() {
                if active_isolated_group == Some(layer.uid) {
                    flush_active_group(layer.uid, &group_scratch_buffer, out_buffer);
                    active_isolated_group = None;
                    group_scratch_buffer.clear();
                }
                continue;
            }

            let iso_ancestor = get_isolated_group_ancestor_from_slice(layers, layer.uid);
            if iso_ancestor != active_isolated_group {
                if let Some(prev_grp) = active_isolated_group {
                    flush_active_group(prev_grp, &group_scratch_buffer, out_buffer);
                    group_scratch_buffer.clear();
                }
                if let Some(new_grp) = iso_ancestor {
                    active_isolated_group = Some(new_grp);
                    group_scratch_buffer.resize(region_w * region_h * 4, 0);
                    group_scratch_buffer.fill(0);
                } else {
                    active_isolated_group = None;
                }
            }

            let effective_visible = is_effectively_visible_from_slice(layers, layer.uid);
            let effective_opacity = if let Some(grp_uid) = active_isolated_group {
                get_relative_opacity_from_slice(layers, layer.uid, grp_uid)
            } else {
                get_effective_opacity_from_slice(layers, layer.uid)
            };

            let next_layer_is_clipped = any_clipping_mask
                && (layer_idx + 1 < layers.len())
                && layers[layer_idx + 1].clipping_mask;
            let record_as_clipping_base =
                !layer.clipping_mask && next_layer_is_clipped && base_layer_alpha.is_some();

            if !layer.clipping_mask {
                if record_as_clipping_base {
                    if let Some(alpha_buf) = base_layer_alpha.as_mut() {
                        alpha_buf.fill(0);
                    }
                }
                clipping_base_visible = effective_visible;
            }

            if !effective_visible {
                continue;
            }
            if layer.clipping_mask && !clipping_base_visible {
                continue;
            }

            let has_scratch_overlay =
                scratch_grid.is_some() && (layer.uid == scratch_target_layer_uid);
            let is_in_isolated_group = active_isolated_group.is_some();

            if !has_scratch_overlay {
                if effective_opacity <= 0.001 {
                    continue;
                }

                let start_tx = (region_x0 / TILE_SIZE as i32).max(0);
                let end_tx = (region_x1 / TILE_SIZE as i32)
                    .min((canvas_width as i32 + TILE_SIZE as i32 - 1) / TILE_SIZE as i32 - 1);
                let start_ty = (region_y0 / TILE_SIZE as i32).max(0);
                let end_ty = (region_y1 / TILE_SIZE as i32)
                    .min((canvas_height as i32 + TILE_SIZE as i32 - 1) / TILE_SIZE as i32 - 1);

                for ty in start_ty..=end_ty {
                    for tx in start_tx..=end_tx {
                        let tile = match layer.grid.get_tile(tx, ty) {
                            Some(t) => t,
                            None => continue,
                        };

                        let tile_origin_x = tx * TILE_SIZE as i32;
                        let tile_origin_y = ty * TILE_SIZE as i32;
                        let x0 = region_x0.max(tile_origin_x);
                        let x1 = region_x1.min(tile_origin_x + TILE_SIZE as i32 - 1);
                        let y0 = region_y0.max(tile_origin_y);
                        let y1 = region_y1.min(tile_origin_y + TILE_SIZE as i32 - 1);
                        let tile_bytes = tile.view();

                        for py in y0..=y1 {
                            let ly = (py - tile_origin_y) as usize;
                            let row_canvas_idx = (py as usize) * canvas_width;
                            let row_region_idx = ((py - region_y0) as usize) * region_w;

                            for px in x0..=x1 {
                                let lx = (px - tile_origin_x) as usize;
                                let t_off = (ly * TILE_SIZE + lx) * 4;
                                let raw_src_a = tile_bytes[t_off + 3];

                                let region_idx = row_region_idx + ((px - region_x0) as usize);
                                if record_as_clipping_base {
                                    if let Some(alpha_buf) = base_layer_alpha.as_mut() {
                                        alpha_buf[region_idx] = raw_src_a;
                                    }
                                }
                                if raw_src_a == 0 {
                                    continue;
                                }

                                let mut src_a =
                                    ((raw_src_a as f32) / 255.0) * (effective_opacity as f32);
                                if layer.clipping_mask {
                                    if let Some(alpha_buf) = base_layer_alpha.as_ref() {
                                        src_a *= (alpha_buf[region_idx] as f32) / 255.0;
                                        if src_a <= 0.001 {
                                            continue;
                                        }
                                    }
                                }

                                if is_in_isolated_group {
                                    let target_off = region_idx * 4;
                                    let dst_a =
                                        (group_scratch_buffer[target_off + 3] as f32) / 255.0;

                                    if layer.blend_mode == BlendMode::Erase {
                                        let next_a = dst_a * (1.0 - src_a);
                                        group_scratch_buffer[target_off + 3] =
                                            clamp((next_a * 255.0).round() as i32, 0, 255) as u8;
                                        continue;
                                    }

                                    let d_r = group_scratch_buffer[target_off];
                                    let d_g = group_scratch_buffer[target_off + 1];
                                    let d_b = group_scratch_buffer[target_off + 2];

                                    Self::blend_pixel_rgba8_into(
                                        &mut group_scratch_buffer,
                                        target_off,
                                        tile_bytes[t_off],
                                        tile_bytes[t_off + 1],
                                        tile_bytes[t_off + 2],
                                        src_a,
                                        d_r,
                                        d_g,
                                        d_b,
                                        dst_a,
                                        layer.blend_mode,
                                        color_space,
                                    );
                                } else {
                                    let out_off = (row_canvas_idx + (px as usize)) * 4;
                                    let dst_a = (out_buffer[out_off + 3] as f32) / 255.0;

                                    if layer.blend_mode == BlendMode::Erase {
                                        let next_a = dst_a * (1.0 - src_a);
                                        out_buffer[out_off + 3] =
                                            clamp((next_a * 255.0).round() as i32, 0, 255) as u8;
                                        continue;
                                    }

                                    let d_r = out_buffer[out_off];
                                    let d_g = out_buffer[out_off + 1];
                                    let d_b = out_buffer[out_off + 2];

                                    Self::blend_pixel_rgba8_into(
                                        out_buffer,
                                        out_off,
                                        tile_bytes[t_off],
                                        tile_bytes[t_off + 1],
                                        tile_bytes[t_off + 2],
                                        src_a,
                                        d_r,
                                        d_g,
                                        d_b,
                                        dst_a,
                                        layer.blend_mode,
                                        color_space,
                                    );
                                }
                            }
                        }
                    }
                }
            } else if let Some(scratch) = scratch_grid {
                let start_tx = (region_x0 / TILE_SIZE as i32).max(0);
                let end_tx = (region_x1 / TILE_SIZE as i32)
                    .min((canvas_width as i32 + TILE_SIZE as i32 - 1) / TILE_SIZE as i32 - 1);
                let start_ty = (region_y0 / TILE_SIZE as i32).max(0);
                let end_ty = (region_y1 / TILE_SIZE as i32)
                    .min((canvas_height as i32 + TILE_SIZE as i32 - 1) / TILE_SIZE as i32 - 1);

                for ty in start_ty..=end_ty {
                    for tx in start_tx..=end_tx {
                        let l_tile = layer.grid.get_tile(tx, ty);
                        let s_tile = scratch.get_tile(tx, ty);
                        if l_tile.is_none() && s_tile.is_none() {
                            continue;
                        }

                        let tile_origin_x = tx * TILE_SIZE as i32;
                        let tile_origin_y = ty * TILE_SIZE as i32;
                        let x0 = region_x0.max(tile_origin_x);
                        let x1 = region_x1.min(tile_origin_x + TILE_SIZE as i32 - 1);
                        let y0 = region_y0.max(tile_origin_y);
                        let y1 = region_y1.min(tile_origin_y + TILE_SIZE as i32 - 1);

                        let l_bytes = l_tile.map(|t| t.view());
                        let s_bytes = s_tile.map(|t| t.view());

                        for py in y0..=y1 {
                            let ly = (py - tile_origin_y) as usize;
                            let row_canvas_idx = (py as usize) * canvas_width;
                            let row_region_idx = ((py - region_y0) as usize) * region_w;

                            for px in x0..=x1 {
                                let lx = (px - tile_origin_x) as usize;
                                let t_off = (ly * TILE_SIZE + lx) * 4;

                                let mut u_r = l_bytes.map(|b| b[t_off]).unwrap_or(0);
                                let mut u_g = l_bytes.map(|b| b[t_off + 1]).unwrap_or(0);
                                let mut u_b = l_bytes.map(|b| b[t_off + 2]).unwrap_or(0);
                                let mut u_a = l_bytes.map(|b| b[t_off + 3]).unwrap_or(0);

                                if let Some(s) = s_bytes {
                                    let s_a = s[t_off + 3];
                                    if s_a == 255 || u_a == 0 {
                                        if s_a > 0 {
                                            u_r = s[t_off];
                                            u_g = s[t_off + 1];
                                            u_b = s[t_off + 2];
                                            u_a = s_a;
                                        }
                                    } else if s_a > 0 {
                                        let s_af = (s_a as f32) / 255.0;
                                        let d_af = (u_a as f32) / 255.0;
                                        let comb_a = s_af + d_af * (1.0 - s_af);
                                        if comb_a > 0.0001 {
                                            let inv_comb_a = 1.0 / comb_a;
                                            u_r = (((s[t_off] as f32) * s_af
                                                + (u_r as f32) * d_af * (1.0 - s_af))
                                                * inv_comb_a)
                                                .round()
                                                as u8;
                                            u_g = (((s[t_off + 1] as f32) * s_af
                                                + (u_g as f32) * d_af * (1.0 - s_af))
                                                * inv_comb_a)
                                                .round()
                                                as u8;
                                            u_b = (((s[t_off + 2] as f32) * s_af
                                                + (u_b as f32) * d_af * (1.0 - s_af))
                                                * inv_comb_a)
                                                .round()
                                                as u8;
                                            u_a = (comb_a * 255.0).round() as u8;
                                        }
                                    }
                                }

                                let region_idx = row_region_idx + ((px - region_x0) as usize);
                                if record_as_clipping_base {
                                    if let Some(alpha_buf) = base_layer_alpha.as_mut() {
                                        alpha_buf[region_idx] = u_a;
                                    }
                                }
                                if u_a == 0 || effective_opacity <= 0.001 {
                                    continue;
                                }

                                let mut src_a = ((u_a as f32) / 255.0) * (effective_opacity as f32);
                                if layer.clipping_mask {
                                    if let Some(alpha_buf) = base_layer_alpha.as_ref() {
                                        src_a *= (alpha_buf[region_idx] as f32) / 255.0;
                                        if src_a <= 0.001 {
                                            continue;
                                        }
                                    }
                                }

                                if is_in_isolated_group {
                                    let target_off = region_idx * 4;
                                    let dst_a =
                                        (group_scratch_buffer[target_off + 3] as f32) / 255.0;

                                    if layer.blend_mode == BlendMode::Erase {
                                        let next_a = dst_a * (1.0 - src_a);
                                        group_scratch_buffer[target_off + 3] =
                                            clamp((next_a * 255.0).round() as i32, 0, 255) as u8;
                                        continue;
                                    }

                                    let d_r = group_scratch_buffer[target_off];
                                    let d_g = group_scratch_buffer[target_off + 1];
                                    let d_b = group_scratch_buffer[target_off + 2];

                                    Self::blend_pixel_rgba8_into(
                                        &mut group_scratch_buffer,
                                        target_off,
                                        u_r,
                                        u_g,
                                        u_b,
                                        src_a,
                                        d_r,
                                        d_g,
                                        d_b,
                                        dst_a,
                                        layer.blend_mode,
                                        color_space,
                                    );
                                } else {
                                    let out_off = (row_canvas_idx + (px as usize)) * 4;
                                    let dst_a = (out_buffer[out_off + 3] as f32) / 255.0;

                                    if layer.blend_mode == BlendMode::Erase {
                                        let next_a = dst_a * (1.0 - src_a);
                                        out_buffer[out_off + 3] =
                                            clamp((next_a * 255.0).round() as i32, 0, 255) as u8;
                                        continue;
                                    }

                                    let d_r = out_buffer[out_off];
                                    let d_g = out_buffer[out_off + 1];
                                    let d_b = out_buffer[out_off + 2];

                                    Self::blend_pixel_rgba8_into(
                                        out_buffer,
                                        out_off,
                                        u_r,
                                        u_g,
                                        u_b,
                                        src_a,
                                        d_r,
                                        d_g,
                                        d_b,
                                        dst_a,
                                        layer.blend_mode,
                                        color_space,
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }

        if let Some(final_grp) = active_isolated_group {
            flush_active_group(final_grp, &group_scratch_buffer, out_buffer);
        }
    }
}

#[inline]
pub fn get_effective_opacity_from_slice(layers: &[RasterLayerNode], uid: u32) -> f64 {
    let layer = match layers.iter().find(|l| l.uid == uid) {
        Some(l) => l,
        None => return 0.0,
    };
    if !layer.visible {
        return 0.0;
    }
    let mut eff = layer.opacity;
    let mut curr_p = layer.parent_uid;
    let mut depth = 0;
    while let Some(p_uid) = curr_p {
        depth += 1;
        if depth > 32 {
            break;
        }
        if let Some(parent) = layers.iter().find(|l| l.uid == p_uid) {
            if !parent.visible {
                return 0.0;
            }
            eff *= parent.opacity;
            curr_p = parent.parent_uid;
        } else {
            break;
        }
    }
    eff
}

#[inline]
pub fn is_effectively_visible_from_slice(layers: &[RasterLayerNode], uid: u32) -> bool {
    let layer = match layers.iter().find(|l| l.uid == uid) {
        Some(l) => l,
        None => return false,
    };
    if !layer.visible {
        return false;
    }
    let mut curr_p = layer.parent_uid;
    let mut depth = 0;
    while let Some(p_uid) = curr_p {
        depth += 1;
        if depth > 32 {
            break;
        }
        if let Some(parent) = layers.iter().find(|l| l.uid == p_uid) {
            if !parent.visible {
                return false;
            }
            curr_p = parent.parent_uid;
        } else {
            break;
        }
    }
    true
}

#[inline]
pub fn get_isolated_group_ancestor_from_slice(layers: &[RasterLayerNode], uid: u32) -> Option<u32> {
    let layer = layers.iter().find(|l| l.uid == uid)?;
    let mut curr_p = layer.parent_uid;
    let mut depth = 0;
    while let Some(p_uid) = curr_p {
        depth += 1;
        if depth > 32 {
            break;
        }
        if let Some(parent) = layers.iter().find(|l| l.uid == p_uid) {
            if parent.is_group() && parent.blend_mode != BlendMode::PassThrough {
                return Some(p_uid);
            }
            curr_p = parent.parent_uid;
        } else {
            break;
        }
    }
    None
}

#[inline]
pub fn get_relative_opacity_from_slice(
    layers: &[RasterLayerNode],
    uid: u32,
    isolated_ancestor_uid: u32,
) -> f64 {
    let layer = match layers.iter().find(|l| l.uid == uid) {
        Some(l) => l,
        None => return 0.0,
    };
    if !layer.visible {
        return 0.0;
    }
    let mut eff = layer.opacity;
    let mut curr_p = layer.parent_uid;
    let mut depth = 0;
    while let Some(p_uid) = curr_p {
        if p_uid == isolated_ancestor_uid {
            break;
        }
        depth += 1;
        if depth > 32 {
            break;
        }
        if let Some(parent) = layers.iter().find(|l| l.uid == p_uid) {
            if !parent.visible {
                return 0.0;
            }
            eff *= parent.opacity;
            curr_p = parent.parent_uid;
        } else {
            break;
        }
    }
    eff
}

#[inline(always)]
fn bytemuck_cast_u8_to_u32(slice: &mut [u8]) -> &mut [u32] {
    let ptr = slice.as_mut_ptr() as *mut u32;
    let len = slice.len() / 4;
    unsafe { std::slice::from_raw_parts_mut(ptr, len) }
}
