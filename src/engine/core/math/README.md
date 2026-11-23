# Math Engine (`src/engine/core/math`)

Core Level 1 jurisdiction. Implements Catmull-Rom splines, pointer sample interpolation, document symmetry projections (`VERTICAL`, `HORIZONTAL`, `QUAD`, `RADIAL_6`), and invertible 2D affine viewport transformations (`documentToScreenPoint` and `screenToDocumentPoint`).

## Key Capabilities & Invariants
- **Invertible Viewport Affine Transform (`viewport-affine-transform`)**: Maps screen pointer coordinates to document space under arbitrary combinations of `panX`, `panY`, `zoom`, `rotationDeg` (`-180°..+180°`), and horizontal mirror (`flipX`), ensuring zero cursor drift (Manifesto Promise 1 & Law 4).
- **Symmetry Projection (`symmetry-projection`)**: Generates exact symmetrical coordinates around `(canvasWidth / 2, canvasHeight / 2)`.
