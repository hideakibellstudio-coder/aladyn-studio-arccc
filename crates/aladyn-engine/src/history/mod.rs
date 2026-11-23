//! ARCcC Pillar 1 - Core Level 10: History Engine
//! Copy-on-Write (COW) document snapshots for Undo/Redo.
//! Law 8: Atomicity. Law 12: Memory proportional to what was painted.

use crate::layer::LayerStackSnapshot;

#[derive(Clone)]
pub struct HistoryEntry {
    pub id: u32,
    pub label: String,
    pub timestamp_ms: f64,
    pub snapshot: LayerStackSnapshot,
}

pub struct HistoryEngine {
    undo_stack: Vec<HistoryEntry>,
    redo_stack: Vec<HistoryEntry>,
    next_id: u32,
    max_entries: usize,
}

impl Default for HistoryEngine {
    fn default() -> Self {
        Self::new(50)
    }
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

    pub fn push_snapshot(&mut self, label: String, snapshot: LayerStackSnapshot) {
        let id = self.next_id;
        self.next_id += 1;
        self.undo_stack.push(HistoryEntry {
            id,
            label,
            timestamp_ms: 0.0,
            snapshot,
        });
        if self.undo_stack.len() > self.max_entries {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn undo(&mut self, current_snapshot: LayerStackSnapshot) -> Option<HistoryEntry> {
        let prev = self.undo_stack.pop()?;
        let id = self.next_id;
        self.next_id += 1;
        self.redo_stack.push(HistoryEntry {
            id,
            label: prev.label.clone(),
            timestamp_ms: 0.0,
            snapshot: current_snapshot,
        });
        Some(prev)
    }

    pub fn redo(&mut self, current_snapshot: LayerStackSnapshot) -> Option<HistoryEntry> {
        let next = self.redo_stack.pop()?;
        let id = self.next_id;
        self.next_id += 1;
        self.undo_stack.push(HistoryEntry {
            id,
            label: next.label.clone(),
            timestamp_ms: 0.0,
            snapshot: current_snapshot,
        });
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

    pub fn list_entries(&self) -> Vec<(u32, String)> {
        self.undo_stack
            .iter()
            .map(|e| (e.id, e.label.clone()))
            .collect()
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}
