# Pillar 3: Bridge (`src/bridge`)

## 1. Single Responsibility
Typed versioned contract layer (`BRIDGE_CONTRACT_VERSION = "1.3.0"`) and single-writer adapter (`EngineBridgeClient`) connecting Pillar 2 (`ui/`) and Pillar 4 (`mcp-practical-vision/`) to Pillar 1 (`engine/`).

## 2. Exported Contracts & Adapter Methods
- `EngineBridgeClient`: Single writer for pointer gestures (`pointerDown`, `pointerMove`, `pointerUp`, `cancelActiveStroke`), viewport affine coordinate transformations (`screenToDocumentPoint`, `documentToScreenPoint`), layer mutations (`addLayer`, `duplicateLayer`, `deleteLayer`, `reorderLayer`, `mergeLayerDown`, `updateLayerProperties`), selection masks, and `.lumen` IO.
- `ARCCC_MODULE_CATALOG`: Sovereign manifest registry of all 16 ARCcC jurisdictions across the 5 pillars.
