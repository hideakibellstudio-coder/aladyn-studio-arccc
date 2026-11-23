# Color Engine (`src/engine/core/color`)

Core Level 3 jurisdiction. Implements precomputed 12-bit sRGB ↔ Linear Light lookup tables (zero `Math.pow` in hot loops per Manifesto Section 8), HSV ↔ RGB conversions, Linear Light wet pigment mixing, and ICC profile gamut warnings.
