/**
 * ARCcC Pillar 1 - Core Level 10: History Engine
 * Copy-on-Write (COW) document snapshots for Undo/Redo.
 * Law 8: Atomicity. Law 12: Memory proportional to what was painted.
 */

import { ColorRGBA } from '../../utils';
import { RasterLayerNode } from '../layer';

export interface HistoryEntry {
  readonly id: number;
  readonly label: string;
  readonly timestampMs: number;
  readonly snapshot: {
    layers: RasterLayerNode[];
    activeUid: number;
    paperColor: ColorRGBA;
  };
}

export class HistoryEngine {
  private _undoStack: HistoryEntry[] = [];
  private _redoStack: HistoryEntry[] = [];
  private _nextId: number = 1;
  private readonly _maxEntries: number;

  constructor(maxEntries: number = 50) {
    this._maxEntries = maxEntries;
  }

  public pushSnapshot(
    label: string,
    snapshot: { layers: RasterLayerNode[]; activeUid: number; paperColor: ColorRGBA }
  ): void {
    this._undoStack.push({
      id: this._nextId++,
      label,
      timestampMs: Date.now(),
      snapshot,
    });
    if (this._undoStack.length > this._maxEntries) {
      this._undoStack.shift();
    }
    this._redoStack = [];
  }

  public undo(
    currentSnapshot: { layers: RasterLayerNode[]; activeUid: number; paperColor: ColorRGBA }
  ): HistoryEntry | null {
    const prev = this._undoStack.pop();
    if (!prev) return null;

    this._redoStack.push({
      id: this._nextId++,
      label: prev.label,
      timestampMs: Date.now(),
      snapshot: currentSnapshot,
    });
    return prev;
  }

  public redo(
    currentSnapshot: { layers: RasterLayerNode[]; activeUid: number; paperColor: ColorRGBA }
  ): HistoryEntry | null {
    const next = this._redoStack.pop();
    if (!next) return null;

    this._undoStack.push({
      id: this._nextId++,
      label: next.label,
      timestampMs: Date.now(),
      snapshot: currentSnapshot,
    });
    return next;
  }

  public get canUndo(): boolean {
    return this._undoStack.length > 0;
  }

  public get canRedo(): boolean {
    return this._redoStack.length > 0;
  }

  public get undoCount(): number {
    return this._undoStack.length;
  }

  public get redoCount(): number {
    return this._redoStack.length;
  }

  public listEntries(): { id: number; label: string }[] {
    return this._undoStack.map((e) => ({ id: e.id, label: e.label }));
  }

  public clear(): void {
    this._undoStack = [];
    this._redoStack = [];
  }
}
