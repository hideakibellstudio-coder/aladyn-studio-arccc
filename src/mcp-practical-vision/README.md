# Pillar 4: MCP Practical Vision (`src/mcp-practical-vision`)

## 1. Single Responsibility
Autonomous simulation executor (`mcpExecutePracticalFlow` and `discoverSimulatableModules`) that inspects ARCcC module manifests and executes deterministic technical flows and full **User Profile** journeys against `EngineBridgeClient`, reporting empirical telemetry and behavioral invariants to Pillar 5 (`TelemetryBenchmarkJudge`).

## 2. Supported Simulation Commands
### Technical Micro-Flows
- `simulate-120-sample-spiral-stroke`: 120-sample pressure-modulated G-Pen spiral stroke.
- `simulate-symmetry-mandala`: 6-axis radial symmetry HB Pencil botanical mandala.
- `simulate-wet-oil-blend`: 50-sample wet impasto linear-light color mixing stroke.

### User Profile Journeys (Empirical QA)
- `profile-beginner-sketch-and-fill`: Simulates a beginner artist sketching, undoing, starting a stroke and cancelling with `Esc` (verifying Redo stack preservation and pixel hash restoration), and executing a rectangular-selection-confined Flood Fill.
- `profile-illustrator-layers-clipping-wysiwyg`: Simulates a digital illustrator painting overlapping dabs on a 55% opacity `MULTIPLY` layer (verifying $\Delta\text{RGB} \le 1$ WYSIWYG parity between `pointerMove` and `pointerUp`) and executing a sparse $O(\text{active\_tiles})$ `mergeLayerDown`.
- `profile-pro-painter-viewport-icc-io`: Simulates a professional painter painting on a rotated ($30^\circ$), zoomed ($1.35\times$), and flipped (`flipX = true`) viewport (verifying affine roundtrip error $< 0.01\text{px}$) and verifying bit-exact `.lumen` IO serialization with Display P3 ICC metadata.
- `profile-desktop-user-edge-cases`: Simulates desktop edge cases: drawing and tool actions on closed document (must cleanly no-op with 0 tiles), single layer protection (cannot delete final remaining layer), bottom-most layer merge protection (no phantom undo entries), locked layer paint rejection, inverted selection paint boundary isolation, primary/secondary color swap roundtrip, and extreme viewport affine accuracy (0.15x / 6.0x).

## 3. Autonomous Execution
Run the full suite of micro-flows and user profiles directly via CLI:
```bash
npm run mcp:audit
# or
npx tsx src/mcp-practical-vision/runner.ts
```
