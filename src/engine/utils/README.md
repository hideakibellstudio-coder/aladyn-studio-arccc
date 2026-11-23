# Engine Utils (`src/engine/utils`)

Lowest layer of Pillar 1 (`engine/`). Contains pure value types (`Point2D`, `Rect`, `ColorRGBA`, `DabInstance`, `BlendMode`, `PixelFormat`), rectangle algebra, and deterministic integer hash functions (`deterministicNoise2D`, `fnv1aHashBytes`).

## Invariants
- Zero external or upward imports (Manifesto Section 3).
- 100% deterministic integer math (Law 10).
