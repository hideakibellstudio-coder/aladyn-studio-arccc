# Pillar 1: Engine (`src/engine`)

## 1. Single Responsibility
Pure, headless digital painting and illustration engine (`AladynPaintingEngineFacade` and `EngineDocumentContext`). Zero UI or DOM dependencies.

## 2. Internal Hierarchy (Level 1 to Level 11)
1. `core/math` (Lvl 1): Catmull-Rom splines, pointer interpolation, symmetry projections, and invertible 2D affine viewport transforms (`documentToScreenPoint`, `screenToDocumentPoint`).
2. `core/texture` (Lvl 2): Procedural paper grain & canvas weave textures.
3. `core/color` (Lvl 3): 12-bit sRGB <-> Linear Light LUTs, HSV math, and ICC proofing.
4. `core/stroke` (Lvl 4): Pointer stabilization (lazy rope) & distance spacing.
5. `core/canvas` (Lvl 5): 128×128 Sparse Tile Grid (`SparseTileGrid`) with Copy-on-Write (`CowBuffer`) and empty tile pruning.
6. `core/selection` (Lvl 6): Selection mask geometry, inversion, and expand/contract.
7. `core/brush-preset` (Lvl 7): Brush preset catalog and parameter management.
8. `core/brush` (Lvl 8): Dab rasterizer, true alpha erasure, wet color mixing, and selection/alphaLock-aware BFS Flood Fill.
9. `core/layer` (Lvl 9): Layer stack (`LayerStackEngine`), immutable UIDs, 13 blend modes + Erase, WYSIWYG scratch compositing on non-normal/semi-transparent layers, clipping base visibility propagation, and sparse $O(\text{active\_tiles})$ merge-down.
10. `core/history` (Lvl 10): Copy-on-Write Undo/Redo stack (`HistoryEngine`).
11. `core/io` (Lvl 11): Open `.lumen` document serialization and atomic deserialization.

## 3. Stroke Lifecycle & Atomic Cancellation (Manifesto §8)
- `beginStroke()` captures a Copy-on-Write `preStrokeSnapshot` inside `ActiveStrokeSession` without mutating `HistoryEngine`.
- `moveStroke()` rasterizes into `session.scratchGrid` and recomposites only the incremental `stepDamage` rectangle.
- `endStroke()` commits `session.preStrokeSnapshot` to `HistoryEngine` and merges `scratchGrid` into `activeLayer.grid`.
- `cancelStroke()` (`Esc`) discards `ActiveStrokeSession` and restores `preStrokeSnapshot` without touching the Undo or Redo stacks.
