import type {
  ActiveToolId,
  StudioStateSnapshot,
  ViewportTransform,
} from "./index";
import type {
  BezierLutCurve,
  BlendMode,
  BrushPreset,
  ColorHSV,
  ColorRGBA,
  ColorSpaceMode,
  CreateDocumentSpec,
  ExportRenderOptions,
  ICCProfileId,
  Point2D,
  PointerSample,
  SymmetryMode,
  PressureCalibrationSpec,
  Rect,
} from "../../../engine";
import type { NativePointerDeliveryEvent } from "./pointer-delivery";

/**
 * UI-facing bridge contract.
 *
 * Reads needed during render/viewport drawing are synchronous snapshots of the
 * last accepted owner state. Mutations and IO may be asynchronous and complete
 * only after the engine owner acknowledges them. The union return types keep
 * the existing in-process bridge usable as a migration oracle while the native
 * adapter is introduced; the desktop runtime must install only the native
 * implementation before importing the React application.
 */
export interface StudioBridge {
  subscribe(listener: () => void): () => void;
  subscribeDamage(listener: () => void): () => void;
  /** Optional native-session diagnostics; never required for painting operations. */
  subscribePointerDelivery?(listener: (event: NativePointerDeliveryEvent) => void): () => void;
  getSnapshot(): StudioStateSnapshot;

  screenToDocumentPoint(
    screenX: number,
    screenY: number,
    viewportCenterX: number,
    viewportCenterY: number,
    viewport: ViewportTransform,
  ): Point2D;
  documentToScreenPoint(
    docX: number,
    docY: number,
    viewportCenterX: number,
    viewportCenterY: number,
    viewport: ViewportTransform,
  ): Point2D;

  getCompositedPixels(): Uint8ClampedArray;
  getLastDamageRect(): Rect | null;
  consumePendingDamageRect(): Rect | null;
  getLayerThumbnailPixels(
    uid: number,
    thumbW?: number,
    thumbH?: number,
  ): Uint8ClampedArray | Promise<Uint8ClampedArray>;

  setTool(tool: ActiveToolId): void | Promise<void>;
  selectPreset(presetId: string): void | Promise<void>;
  updateActivePreset(patch: Partial<BrushPreset>): void | Promise<void>;
  getPressureCalibration(): PressureCalibrationSpec;
  setPressureCalibration(floor: number, ceiling: number, gamma: number): void | Promise<void>;
  updateActivePresetCurves(patch: {
    pressureSizeCurve?: BezierLutCurve;
    pressureFlowCurve?: BezierLutCurve;
    velocitySizeCurve?: BezierLutCurve;
  }): void | Promise<void>;

  setColorRgba(color: ColorRGBA): void | Promise<void>;
  setSecondaryColorRgba(color: ColorRGBA): void | Promise<void>;
  setColorHsv(hsv: ColorHSV): void | Promise<void>;
  swapPrimarySecondaryColors(): void | Promise<void>;
  setColorSpace(mode: ColorSpaceMode): void | Promise<void>;
  setIccProfile(profile: ICCProfileId): void | Promise<void>;
  setSymmetryMode(mode: SymmetryMode): void | Promise<void>;

  pointerDown(sample: PointerSample): void | Promise<void>;
  pointerMove(sample: PointerSample, deferRecomposite?: boolean): void | Promise<void>;
  flushStrokeFrame(): void | Promise<void>;
  tickStrokeCatchup(currentTimeMs: number): boolean | Promise<boolean>;
  getActiveStrokeTipPos(): Point2D | null;
  pointerUp(): void | Promise<void>;
  cancelActiveStroke(): void | Promise<void>;

  setSelectionRect(rect: Rect | null): void | Promise<void>;
  invertSelection(): void | Promise<void>;
  expandSelection(px: number): void | Promise<void>;
  selectAll(): void | Promise<void>;
  selectCenterRegion(): void | Promise<void>;

  setActiveLayer(uid: number): void | Promise<void>;
  addLayer(name?: string, parentUid?: number): void | Promise<void>;
  duplicateLayer(uid: number): void | Promise<void>;
  deleteLayer(uid: number): void | Promise<void>;
  reorderLayer(uid: number, direction: "up" | "down"): void | Promise<void>;
  mergeLayerDown(uid: number): void | Promise<void>;
  addGroup(name?: string, parentUid?: number): number | Promise<number>;
  setLayerParent(uid: number, parentUid: number | null): boolean | Promise<boolean>;
  setLayerCollapsed(uid: number, collapsed: boolean): boolean | Promise<boolean>;
  setGroupPassThrough(uid: number, passThrough: boolean): boolean | Promise<boolean>;
  flattenGroup(groupUid: number): boolean | Promise<boolean>;
  isGroup(uid: number): boolean;
  updateLayerProperties(
    uid: number,
    patch: {
      name?: string;
      visible?: boolean;
      locked?: boolean;
      alphaLock?: boolean;
      clippingMask?: boolean;
      opacity?: number;
      blendMode?: BlendMode;
      parentUid?: number | null;
      collapsed?: boolean;
    },
  ): void | Promise<void>;

  setPaperColor(color: ColorRGBA): void | Promise<void>;
  setPaperVisible(visible: boolean): void | Promise<void>;
  setPaperTexture(textureId: string, strength: number): void | Promise<void>;

  undo(): void | Promise<void>;
  redo(): void | Promise<void>;
  sampleColorAt(x: number, y: number): ColorRGBA | Promise<ColorRGBA>;
  floodFill(x: number, y: number, tolerance?: number): void | Promise<void>;
  clearActiveLayer(): void | Promise<void>;
  fillActiveLayerOrSelection(): void | Promise<void>;
  invertActiveLayerColors(): void | Promise<void>;
  flipDocumentPixels(axis: "horizontal" | "vertical"): void | Promise<void>;
  rotateDocument180(): void | Promise<void>;
  resizeCanvasDimensions(newWidth: number, newHeight: number): void | Promise<void>;
  flattenVisibleLayers(): void | Promise<void>;

  createDocument(spec: CreateDocumentSpec): void | Promise<void>;
  closeDocument(): void | Promise<void>;
  resetNewDocument(width?: number, height?: number, seedStarter?: boolean): void | Promise<void>;
  exportLumenJson(): string | Promise<string>;
  importLumenJson(json: string): void | Promise<void>;
  importRasterImageRgba(
    width: number,
    height: number,
    rgbaBytes: Uint8Array | Uint8ClampedArray,
    documentName?: string,
  ): void | Promise<void>;
  renderExportBuffer(options?: ExportRenderOptions): {
    width: number;
    height: number;
    buffer: Uint8ClampedArray;
  } | Promise<{
    width: number;
    height: number;
    buffer: Uint8ClampedArray;
  }>;

  validateArchitectureIntegrity(): {
    valid: boolean;
    tileSizePx: number;
    contractVersion: string;
    layerIntegrity: { valid: boolean; reason?: string };
    modulesCount: number;
  };
}
