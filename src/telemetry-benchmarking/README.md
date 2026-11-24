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

## 3. Pen Input Evidence — Diagnostic, Not Yet a Gate

The Developer Inspector's **Caneta** tab captures the normalized sample batches submitted by CanvasViewport to StudioBridge, using a 4,096-sample ring and bounded-rate local UI subscription. The v2 JSON report adds correlation with the existing NativeEngineSessionClient request/ACK sequence: pointer sample counts submitted, acknowledged, still in flight, or left unconfirmed after an uncertain response, plus bounded ACK round-trip observations and per-request sequence records.

The timing is measured from Tauri transport invocation through response validation and pixel-frame adoption in WebView2. It includes host processing and response decoding; it is not pure IPC, raster-presentation latency, or pen-to-photon latency. An unconfirmed result may already have committed in Rust if the response was lost.

The diagnostic has automated recorder, batching, sequence-correlation, acknowledgement, and uncertain-commit tests, alongside Windows device enumeration. It does not set pressure-linearity, jitter, sampling-rate, or end-to-end presentation pass/fail thresholds. Those require repeated physical traces and evidence from the same tablet/driver configuration.

Measurement procedure and field semantics: [PEN-INPUT-VALIDATION.md](./PEN-INPUT-VALIDATION.md).
