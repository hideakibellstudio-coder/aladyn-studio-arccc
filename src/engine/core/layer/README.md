# Engine Core Level 9: Layer Stack Engine (`src/engine/core/layer`)

## Responsibility
Manages the multi-layer document stack with immutable monotonically increasing UIDs, structural integrity validation (`validateIntegrity()`), 13 mathematical blend modes + Erase, Alpha Lock, Clipping Mask (`clippingMask`), Paper Layer 0 color + procedural paper surface grain (`paperTextureId`, `paperTextureStrength`), WYSIWYG active stroke scratch overlay, and sparse bounding-box `mergeLayerDown`.

## Exports
- `LayerStackEngine`
- `RasterLayerNode`
- `LayerMetadata`
- `LayerStackSnapshot`
