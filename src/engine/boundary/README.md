# Engine Boundary: Aladyn Painting Engine Facade (`src/engine/boundary`)

## Responsibility
Single public facade for Pillar 1 (`AladynPaintingEngineFacade`) and per-document context (`EngineDocumentContext`).

## Key Capabilities
- **Full Document Lifecycle**:
  - `createDocument(spec: CreateDocumentSpec)`: Creates a new document with custom name, dimensions, DPI, Paper Layer 0 color, Paper surface grain & strength, mathematical color space, ICC profile, and optional starter artwork.
  - `closeDocument()`: Truly closes the active document in the backend, freeing all 128×128 sparse tiles, clearing Undo/Redo history and selection masks, zeroing the composited buffer, and setting `hasOpenDocument = false`.
  - `importLumenPackage(json)` / `exportLumenPackage()`: Lossless `.lumen` v1.1.0 roundtrip I/O.
  - `importRasterImageRgba(width, height, rgbaBytes, name)`: Decodes raster `.PNG`/image bytes into the 128×128 `SparseTileGrid`.
  - `renderExportBuffer(options: ExportRenderOptions)`: Composites an export buffer with optional transparent background (`includePaper: false`), active layer scope (`onlyActiveLayer`), and scaling (`0.5x`, `1x`, `2x`).
- **Stroke & Pixel Operations**: WYSIWYG scratch compositing, atomic `Esc` stroke cancellation, selection-aware flood fill, pixel transforms (flip X/Y, rotate 180°, resize, flatten).
