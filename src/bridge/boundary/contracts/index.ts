/**
 * ARCcC Pillar 3 - Bridge Contracts
 * Single versioned source of truth for communication between UI (Pillar 2),
 * Engine (Pillar 1), MCP Practical Vision (Pillar 4), and Telemetry Judge (Pillar 5).
 * Rule 15.4: Bridge has zero business logic; it only defines contracts, serializes, and maps errors.
 */

import {
  BEZIER_CURVE_PRESETS,
  BezierLutCurve,
} from '../../../engine/core/math';
import {
  BlendMode,
  ColorSpaceMode,
  ICCProfileId,
  PixelFormat,
  SymmetryMode,
} from '../../../engine/utils';
import type {
  BrushPreset,
  DabInstance,
  EngineType,
  PencilParams,
  MarkerParams,
  WatercolorParams,
  OilImpastoParams,
  SmudgeParams,
  BlurParams,
  ColorHSV,
  ColorRGBA,
  CreateDocumentSpec,
  CurvePresetId,
  EngineTelemetrySnapshot,
  ExportRenderOptions,
  LayerMetadata,
  LayerNodeType,
  Point2D,
  PointerSample,
  PressureCalibrationSpec,
  Rect,
  TextureDescriptor,
  TileCoord,
  ViewportTransform,
} from '../../../engine';

export const BRIDGE_CONTRACT_VERSION = '1.3.0';

export {
  NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES,
  NATIVE_ENGINE_SESSION_FRAME_MAGIC,
  NATIVE_ENGINE_SESSION_MAX_OPERATIONS,
  NATIVE_ENGINE_SESSION_MAX_POINTER_SAMPLES,
  NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
  NativeSessionFrameFlag,
  NativeSessionProtocolError,
  decodeNativeSessionFrame,
  validateNativeSessionRequest,
} from './native-session';
export type {
  NativeEngineSnapshot,
  NativeSessionFrameResponse,
  NativeSessionOperation,
  NativeSessionRequest,
} from './native-session';
export type {
  NativePointerDeliveryCompletionEvent,
  NativePointerDeliveryEvent,
  NativePointerDeliveryFrame,
  NativePointerDeliverySubmissionEvent,
} from './pointer-delivery';

export type ActiveToolId =
  | 'brush'
  | 'eraser'
  | 'fill'
  | 'eyedropper'
  | 'selection'
  | 'pan'
  | 'rotate';

export interface StudioStateSnapshot {
  readonly contractVersion: string;
  readonly hasOpenDocument: boolean;
  readonly documentName: string;
  readonly dpi: number;
  readonly canvasWidth: number;
  readonly canvasHeight: number;
  readonly activeTool: ActiveToolId;
  readonly activePresetId: string;
  readonly activePreset: BrushPreset;
  readonly presets: readonly BrushPreset[];
  readonly textures: readonly TextureDescriptor[];
  readonly activeColor: ColorRGBA;
  readonly secondaryColor: ColorRGBA;
  readonly activeHsv: ColorHSV;
  readonly gamutWarning: boolean;
  readonly colorSpace: ColorSpaceMode;
  readonly iccProfile: ICCProfileId;
  readonly symmetryMode: SymmetryMode;
  readonly layers: readonly LayerMetadata[];
  readonly activeLayerUid: number;
  readonly paperColor: ColorRGBA;
  readonly paperVisible: boolean;
  readonly paperTextureId: string;
  readonly paperTextureStrength: number;
  readonly canUndo: boolean;
  readonly canRedo: boolean;
  readonly undoCount: number;
  readonly redoCount: number;
  readonly selectionRect: Rect | null;
  readonly selectionInverted: boolean;
  readonly activeTiles: readonly TileCoord[];
  readonly pressureCalibration: PressureCalibrationSpec;
  readonly telemetry: EngineTelemetrySnapshot;
}

export interface ArcccModuleRegistryEntry {
  readonly id: string;
  readonly pillar: 'engine' | 'bridge' | 'ui' | 'mcp-practical-vision' | 'telemetry-benchmarking';
  readonly path: string;
  readonly level: number;
  readonly responsibility: string;
  readonly contractExports: readonly string[];
  readonly capabilities: readonly string[];
}

export {
  BlendMode,
  ColorSpaceMode,
  ICCProfileId,
  PixelFormat,
  SymmetryMode,
};

export type {
  BrushPreset,
  DabInstance,
  EngineType,
  PencilParams,
  MarkerParams,
  WatercolorParams,
  OilImpastoParams,
  SmudgeParams,
  BlurParams,
  ColorHSV,
  ColorRGBA,
  CreateDocumentSpec,
  EngineTelemetrySnapshot,
  ExportRenderOptions,
  LayerMetadata,
  LayerNodeType,
  Point2D,
  PointerSample,
  PressureCalibrationSpec,
  Rect,
  TextureDescriptor,
  TileCoord,
  ViewportTransform,
};

export {
  BezierLutCurve,
  BEZIER_CURVE_PRESETS,
};

export type {
  CurvePresetId,
};

export type { StudioBridge } from './studio-bridge';
export { ARCCC_MODULE_CATALOG } from './module-catalog';
