//! ARCcC Pillar 1 - Core Level 10: Native History Engine
//! Copy-on-Write (COW) document snapshots for Undo/Redo.
//! Law 8: Atomicity. Law 12: Memory proportional to what was painted.

use crate::engine::layer_engine::RasterLayerNode;
use crate::engine::types::ColorRGBA;

pub struct HistorySnapshot {
    pub layers: Vec<RasterLayerNode>,
    pub active_uid: u32,
    pub paper_color: ColorRGBA,
}

pub struct HistoryEntry {
    pub id: u32,
    pub label: String,
    pub snapshot: HistorySnapshot,
}

pub struct HistoryEngine {
    undo_stack: Vec<HistoryEntry>,
    redo_stack: Vec<HistoryEntry>,
    next_id: u32,
    max_entries: usize,
}

impl HistoryEngine {
    pub fn new(max_entries: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            next_id: 1,
            max_entries,
        }
    }

    pub fn push_snapshot(&mut self, label: String, snapshot: HistorySnapshot) {
        self.undo_stack.push(HistoryEntry {
            id: self.next_id,
            label,
            snapshot,
        });
        self.next_id += 1;

        if self.undo_stack.len() > self.max_entries {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn undo(&mut self, current_snapshot: HistorySnapshot) -> Option<HistoryEntry> {
        let prev = self.undo_stack.pop()?;
        self.redo_stack.push(HistoryEntry {
            id: self.next_id,
            label: prev.label.clone(),
            snapshot: current_snapshot,
        });
        self.next_id += 1;
        Some(prev)
    }

    pub fn redo(&mut self, current_snapshot: HistorySnapshot) -> Option<HistoryEntry> {
        let next = self.redo_stack.pop()?;
        self.undo_stack.push(HistoryEntry {
            id: self.next_id,
            label: next.label.clone(),
            snapshot: current_snapshot,
        });
        self.next_id += 1;
        Some(next)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_count(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_count(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}
