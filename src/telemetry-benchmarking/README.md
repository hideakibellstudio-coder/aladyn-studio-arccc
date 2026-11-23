# Pillar 5: Telemetry & Benchmarking (`src/telemetry-benchmarking`)

## 1. Single Responsibility
Sovereign quality judge (`TelemetryBenchmarkJudge`) that compares runtime metrics, memory proportionality, FNV-1a pixel hashes, and User Profile behavioral invariants against immutable JSON baselines (`performance-baseline.json` and `memory-budget.json`).

## 2. Evaluated Gates
- **Sparse Tile Geometry (Manifesto §6)**: Verifies 128×128 tile geometry.
- **Stroke Latency Budget**: `<= 60.0 ms` for 120-sample reference stroke.
- **Per-Dab Rasterization Cost**: `<= 0.45 ms/dab`.
- **Layer Stack Compositing Time**: `<= 45.0 ms` at 1024×768.
- **Sparse Memory Proportionality (Law 12)**: Allocated KiB proportional to painted tiles (`<= 3072 KiB`).
- **User Profile Behavioral Gates**: Injected by Pillar 4 (`mcp-practical-vision`) to verify WYSIWYG scratch parity, `Esc` Redo preservation, Selection/AlphaLock Flood Fill confinement, Clipping Base visibility propagation, Sparse MergeDown latency (`<= 20.0 ms`), and Viewport Affine Roundtrip Error (`< 0.01 px`).
