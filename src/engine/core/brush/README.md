# Brush Engine (`src/engine/core/brush`)

Core Level 8 jurisdiction. Converts stabilized pointer samples into symmetrical `DabInstance` descriptors and rasterizes them into 128×128 sparse tiles using premultiplied alpha math over straight-alpha storage, true alpha erase, alpha lock, and paper grain modulation.

## Key Capabilities & Invariants
- **Premultiplied Alpha Dab Rasterization (`rasterize-dab`)**: Eliminates dark/gray halos on semi-transparent edges while preserving straight-alpha RGB values in storage (Manifesto Section 6).
- **True Alpha Erase**: Reduces destination alpha cleanly to zero without painting white (Manifesto Section 16.9).
- **Selection & Alpha-Locked Flood Fill (`selection-confined-flood-fill`, `alpha-locked-flood-fill`)**: Confines BFS queue memory and pixel writes strictly to the active `SelectionMask` bounding box and preserves existing layer transparency when `alphaLock` is enabled (Law 5 & Law 12).
