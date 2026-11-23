/**
 * Safe UI-facing API surface.
 *
 * This barrel exports contracts and pure engine value/math helpers only.
 * It deliberately does not export or import EngineBridgeClient, the legacy
 * TypeScript engine facade, WASM bindings, or WASM bootstrap modules.
 */
export * from "./boundary/contracts";
export { ARCCC_MODULE_CATALOG } from "./boundary/contracts/module-catalog";
export { ColorEngine } from "../engine/core/color";
export {
  BrushEngine,
  BrushMaterialFactory,
  StrokeInkLedger,
} from "../engine/core/brush";
export { SparseTileGrid, TILE_SIZE } from "../engine/core/canvas";
export { TextureEngine, BUILTIN_TEXTURES } from "../engine/core/texture";
export {
  TipShapeEngine,
  BUILTIN_TIP_SHAPES,
} from "../engine/core/brush/tip-shape";
export {
  BEZIER_CURVE_PRESETS,
  BezierLutCurve,
} from "../engine/core/math";
export {
  PressureCalibration,
  suggestCalibrationFromSamples,
  summarizePressures,
} from "../engine/core/stroke";
export type {
  CurvePresetId,
  ViewportTransform,
} from "../engine/core/math";
export type { BrushPreset } from "../engine/core/brush-preset";
export type { EngineType } from "../engine/core/brush/materials";
export type {
  TextureDescriptor,
} from "../engine/core/texture";
export type {
  TipShapeDescriptor,
  TipShapeId,
} from "../engine/core/brush/tip-shape";
