/**
 * ARCcC Pillar 1 - Core Level 8: Brush Engine & Rasterizer
 * Converts PointerSamples + BrushPreset into DabInstances and delegates rasterization
 * to the polymorphic physical material mini-engines (Inker, Pencil, Marker, Watercolor,
 * Oil Impasto, Eraser, Smudge, Blur, Standard) directly into the 128x128 SparseTileGrid.
 *
 * Law 1: The stroke is sacred. Law 2: Every document pixel lives in the SparseTileGrid.
 */

import {
  ColorRGBA,
  DabInstance,
  PointerSample,
  Rect,
  SymmetryMode,
  clamp,
} from '../../utils';
import { computeSymmetryPoints } from '../math';
import { SparseTileGrid, TILE_SIZE } from '../canvas';
import { SelectionMask } from '../selection';
import { BrushPreset } from '../brush-preset';
import {
  BrushMaterialFactory,
  EngineType,
  StrokeInkLedger,
} from './materials';

export * from './materials';
export * from './tip-shape';

const DEFAULT_FALLBACK_PRESET: BrushPreset = {
  id: 'standard-fallback',
  nameKey: 'brush.standard',
  defaultName: 'Standard Brush',
  category: 'paint',
  engineType: 'standard',
  tipShapeId: 'round',
  sizePx: 20,
  minSizeRatio: 0.25,
  minOpacityRatio: 0.0,
  opacity: 1.0,
  flow: 1.0,
  hardness: 0.8,
  spacingRatio: 0.1,
  stabilizer: 0.2,
  roundness: 1.0,
  angleDeg: 0,
  followTrajectory: false,
  pressureSize: true,
  pressureOpacity: true,
  textureId: 'none',
  textureStrength: 0,
  wetMix: 0,
  isEraser: false,
};

export class BrushEngine {
  /** Resolve independent pressure and velocity sensors into one size multiplier. */
  public static calculateSizeFactor(
    pressure: number,
    velocityPxMs: number | undefined,
    preset: BrushPreset,
  ): number {
    const rawPressure = clamp(pressure, 0.0, 1.0);
    const mappedPressure = preset.pressureSizeCurve
      ? preset.pressureSizeCurve.sample(rawPressure)
      : rawPressure;
    const minimumPressureSize = typeof preset.minSizeRatio === 'number'
      ? clamp(preset.minSizeRatio, 0.0, 1.0)
      : 0.25;
    const pressureFactor = preset.pressureSize
      ? minimumPressureSize + (1.0 - minimumPressureSize) * mappedPressure
      : 1.0;

    const velocityCurve = preset.velocitySizeCurve;
    let velocityFactor = 1.0;
    if (
      velocityCurve?.enabled &&
      typeof velocityPxMs === 'number' &&
      Number.isFinite(velocityPxMs)
    ) {
      const normalizedVelocity = clamp((velocityPxMs - 0.4) / 2.2, 0.0, 1.0);
      const mappedVelocity = velocityCurve.sample(normalizedVelocity);
      const minimumVelocitySize = typeof preset.minVelocitySizeRatio === 'number'
        ? clamp(preset.minVelocitySizeRatio, 0.0, 1.0)
        : 0.1;
      velocityFactor = minimumVelocitySize +
        (1.0 - minimumVelocitySize) * mappedVelocity;
    }

    return clamp(pressureFactor * velocityFactor, 0.0, 1.0);
  }

  /**
   * Builds one or more symmetrical DabInstances from a stabilized PointerSample.
   * Modulates radius and opacity via universal minSizeRatio and minOpacityRatio
   * governed strictly by stylus pressure and Bézier curve dynamics (Paint Tool SAI / CSP standard).
   */
  public static buildDabsForSample(
    sample: PointerSample,
    trajectoryAngleRad: number,
    preset: BrushPreset,
    activeColor: ColorRGBA,
    canvasWidth: number,
    canvasHeight: number,
    symmetry: SymmetryMode,
    velocityPxMs?: number
  ): DabInstance[] {
    const presetOpacity = clamp(preset.opacity, 0.0, 1.0);
    const presetFlow = clamp(preset.flow, 0.0, 1.0);
    if (presetOpacity <= 0.0 || presetFlow <= 0.0) return [];

    const rawPressure = clamp(sample.pressure, 0.0, 1.0);
    const sizeFactor = BrushEngine.calculateSizeFactor(
      rawPressure,
      velocityPxMs,
      preset,
    );
    const radius = Math.max(0.5, (preset.sizePx * sizeFactor) * 0.5);

    const mappedFlowPressure = preset.pressureFlowCurve ? preset.pressureFlowCurve.sample(rawPressure) : rawPressure;
    const minOpacity = typeof preset.minOpacityRatio === 'number' ? clamp(preset.minOpacityRatio, 0.0, 1.0) : 0.0;
    const opacityFactor = preset.pressureOpacity
      ? minOpacity + (1.0 - minOpacity) * mappedFlowPressure
      : 1.0;

    // Velocity attenuation of ink flow (dry oriental brush gesture at high speeds)
    let velocityFlowFactor = 1.0;
    if (preset.velocityToFlow && preset.velocityToFlow > 0.001 && typeof velocityPxMs === 'number') {
      const normalizedVel = clamp((velocityPxMs - 0.4) / 2.2, 0.0, 1.0);
      velocityFlowFactor = 1.0 - normalizedVel * preset.velocityToFlow * 0.75;
    }

    // Standard material owns flow deposition; opacity is its stroke ceiling.
    // Other materials consume one combined dab strength and must not apply flow twice.
    const materialType = preset.engineType ?? 'standard';
    const materialStrength = materialType === 'standard'
      ? presetOpacity
      : presetOpacity * presetFlow;
    const dabOpacity = clamp(materialStrength * opacityFactor * velocityFlowFactor, 0.0, 1.0);

    const baseAngleRad = (preset.angleDeg * Math.PI) / 180;
    const finalAngleRad = preset.followTrajectory ? trajectoryAngleRad + baseAngleRad : baseAngleRad;

    // Stylus Tilt Shading Dynamics (Graphite side-shading standard in Clip Studio Paint & Procreate)
    let dabRadius = radius;
    let dabRoundness = preset.roundness;
    let dabAngleRad = finalAngleRad;

    if (preset.pencilParams?.tiltShadingEnabled) {
      const tiltMagnitudeDeg = Math.min(
        90,
        Math.hypot(
          clamp(sample.tiltX, -90, 90),
          clamp(sample.tiltY, -90, 90),
        ),
      );
      if (tiltMagnitudeDeg > 25.0) {
        const tiltRatio = (tiltMagnitudeDeg - 25.0) / 65.0;
        // Keep the native Rust contact-area expansion and oval response identical.
        dabRadius = radius * (1.0 + tiltRatio * 2.2);
        dabRoundness = clamp(
          preset.roundness * (1.0 - tiltRatio * 0.55),
          0.25,
          1.0,
        );
        dabAngleRad = Math.atan2(sample.tiltY, sample.tiltX) + Math.PI * 0.5;
      }
    }

    const symPoints = computeSymmetryPoints(
      { x: sample.x, y: sample.y },
      canvasWidth,
      canvasHeight,
      symmetry
    );

    const isEraser = preset.isEraser || preset.engineType === 'eraser';
    const scatterN =
      preset.scatterCount && preset.scatterCount > 1
        ? Math.min(16, Math.max(1, Math.round(preset.scatterCount)))
        : 1;
    const scatterRadiusScale = typeof preset.scatterRadius === 'number' ? preset.scatterRadius : 1.0;

    const allDabs: DabInstance[] = [];

    for (const pt of symPoints) {
      if (scatterN === 1) {
        allDabs.push({
          x: pt.x,
          y: pt.y,
          radius: dabRadius,
          opacity: dabOpacity,
          hardness: preset.hardness,
          angleRad: dabAngleRad,
          roundness: dabRoundness,
          color: activeColor,
          erase: isEraser,
          textureId: preset.textureId,
          textureStrength: preset.textureStrength,
          wetMix: preset.wetMix,
          tipShapeId: preset.tipShapeId ?? 'round',
        });
      } else {
        const perpAngle = dabAngleRad + Math.PI * 0.5;
        const cosPerp = Math.cos(perpAngle);
        const sinPerp = Math.sin(perpAngle);
        const cosTang = Math.cos(dabAngleRad);
        const sinTang = Math.sin(dabAngleRad);

        for (let k = 0; k < scatterN; k++) {
          // Deterministic hash pseudo-random distribution per particle
          const seed = Math.sin(sample.x * 12.9898 + sample.y * 78.233 + k * 37.719) * 43758.5453;
          const r1 = (seed - Math.floor(seed)) * 2.0 - 1.0;
          const seed2 = Math.sin(sample.x * 39.346 + sample.y * 11.135 + k * 83.153) * 23421.631;
          const r2 = (seed2 - Math.floor(seed2)) * 2.0 - 1.0;
          const seed3 = Math.sin(sample.x * 71.192 + sample.y * 43.831 + k * 59.217) * 31234.123;
          const r3 = seed3 - Math.floor(seed3);

          const perpDist = r1 * dabRadius * scatterRadiusScale;
          const tangDist = r2 * dabRadius * 0.35;
          const partX = pt.x + cosPerp * perpDist + cosTang * tangDist;
          const partY = pt.y + sinPerp * perpDist + sinTang * tangDist;
          const partRadius = Math.max(0.6, (dabRadius * (0.35 + 0.65 * r3)) / Math.sqrt(scatterN * 0.4 + 0.6));
          const partOpacity = clamp(dabOpacity * (0.7 + 0.3 * r3), 0.0, 1.0);

          allDabs.push({
            x: partX,
            y: partY,
            radius: partRadius,
            opacity: partOpacity,
            hardness: preset.hardness,
            angleRad: dabAngleRad,
            roundness: dabRoundness,
            color: activeColor,
            erase: isEraser,
            textureId: preset.textureId,
            textureStrength: preset.textureStrength,
            wetMix: preset.wetMix,
            tipShapeId: preset.tipShapeId ?? 'round',
          });
        }
      }
    }

    return allDabs;
  }

  /**
   * Rasterizes a single DabInstance onto a target SparseTileGrid.
   * Delegates to the specialized physical material engine (Inker, Pencil, Marker, Watercolor,
   * Oil, Eraser, Smudge, Blur, Standard).
   * Respects canvas bounds, SelectionMask, and Layer Alpha Lock.
   */
  public static rasterizeDab(
    grid: SparseTileGrid,
    dab: DabInstance,
    canvasWidth: number,
    canvasHeight: number,
    alphaLock: boolean,
    selection?: SelectionMask,
    preset?: BrushPreset,
    ledger?: StrokeInkLedger,
    scratchGrid?: SparseTileGrid,
    baseGrid?: SparseTileGrid,
    paperColor?: ColorRGBA,
    strokeDistancePx: number = 0,
  ): Rect | null {
    if (dab.opacity <= 0.0) return null;
    let resolvedType: EngineType = preset?.engineType ?? 'standard';
    if (dab.erase) {
      resolvedType = 'eraser';
    }
    const material = BrushMaterialFactory.getEngine(resolvedType);
    return material.renderDab(dab, preset ?? DEFAULT_FALLBACK_PRESET, {
      grid,
      canvasWidth,
      canvasHeight,
      alphaLock,
      selection,
      ledger,
      scratchGrid,
      baseGrid,
      paperColor,
      strokeDistancePx,
    });
  }

  /**
   * Contiguous Flood Fill (Bucket Tool) directly into the SparseTileGrid.
   * Respects SelectionMask bounds and layer Alpha Lock (Law 5 & Law 12).
   */
  public static floodFill(
    grid: SparseTileGrid,
    startX: number,
    startY: number,
    fillColor: ColorRGBA,
    tolerance: number,
    canvasWidth: number,
    canvasHeight: number,
    alphaLock: boolean = false,
    selection?: SelectionMask
  ): Rect | null {
    const sx = clamp(Math.floor(startX), 0, canvasWidth - 1);
    const sy = clamp(Math.floor(startY), 0, canvasHeight - 1);

    if (selection && !selection.isSelected(sx, sy)) {
      return null;
    }

    const target = grid.readPixel(sx, sy);
    if (alphaLock && target.a === 0) {
      return null;
    }

    if (
      Math.abs(target.r - fillColor.r) <= 1 &&
      Math.abs(target.g - fillColor.g) <= 1 &&
      Math.abs(target.b - fillColor.b) <= 1 &&
      (alphaLock || Math.abs(target.a - fillColor.a) <= 1)
    ) {
      return null;
    }

    // Constrain BFS bounding box to active non-inverted SelectionMask when present
    const selRect =
      selection && selection.activeRect && !selection.isInverted
        ? selection.activeRect
        : { x: 0, y: 0, width: canvasWidth, height: canvasHeight };

    const boundMinX = clamp(selRect.x, 0, canvasWidth - 1);
    const boundMinY = clamp(selRect.y, 0, canvasHeight - 1);
    const boundMaxX = clamp(selRect.x + selRect.width - 1, 0, canvasWidth - 1);
    const boundMaxY = clamp(selRect.y + selRect.height - 1, 0, canvasHeight - 1);

    const boxW = boundMaxX - boundMinX + 1;
    const boxH = boundMaxY - boundMinY + 1;
    if (boxW <= 0 || boxH <= 0) return null;

    const visited = new Uint8Array(boxW * boxH);
    const queue = new Int32Array(boxW * boxH);
    let head = 0;
    let tail = 0;

    const localStartIdx = (sy - boundMinY) * boxW + (sx - boundMinX);
    visited[localStartIdx] = 1;
    queue[tail++] = localStartIdx;

    let minX = sx;
    let maxX = sx;
    let minY = sy;
    let maxY = sy;

    const tol = clamp(tolerance, 0, 255);
    const fr = clamp(fillColor.r, 0, 255);
    const fg = clamp(fillColor.g, 0, 255);
    const fb = clamp(fillColor.b, 0, 255);
    const fa = clamp(fillColor.a, 0, 255);

    while (head < tail) {
      const curr = queue[head++];
      const lxBox = curr % boxW;
      const lyBox = (curr / boxW) | 0;
      const cx = boundMinX + lxBox;
      const cy = boundMinY + lyBox;

      const { tx, ty, lx, ly } = SparseTileGrid.pixelToTileCoord(cx, cy);
      const tileData = grid.getOrCreateMutableTile(tx, ty);
      const tOff = (ly * TILE_SIZE + lx) * 4;

      tileData[tOff] = fr;
      tileData[tOff + 1] = fg;
      tileData[tOff + 2] = fb;
      if (!alphaLock) {
        tileData[tOff + 3] = fa;
      }

      if (cx < minX) minX = cx;
      if (cx > maxX) maxX = cx;
      if (cy < minY) minY = cy;
      if (cy > maxY) maxY = cy;

      const nCoords = [
        cx > boundMinX ? [cx - 1, cy, curr - 1] : null,
        cx < boundMaxX ? [cx + 1, cy, curr + 1] : null,
        cy > boundMinY ? [cx, cy - 1, curr - boxW] : null,
        cy < boundMaxY ? [cx, cy + 1, curr + boxW] : null,
      ];

      for (let i = 0; i < 4; i++) {
        const n = nCoords[i];
        if (!n) continue;
        const [nx, ny, nIdx] = n;
        if (visited[nIdx]) continue;
        if (selection && !selection.isSelected(nx, ny)) {
          visited[nIdx] = 1;
          continue;
        }
        const px = grid.readPixel(nx, ny);
        if (alphaLock && px.a === 0) {
          visited[nIdx] = 1;
          continue;
        }
        const diff = Math.max(
          Math.abs(px.r - target.r),
          Math.abs(px.g - target.g),
          Math.abs(px.b - target.b),
          alphaLock ? 0 : Math.abs(px.a - target.a)
        );
        if (diff <= tol) {
          visited[nIdx] = 1;
          queue[tail++] = nIdx;
        }
      }
    }

    const damage: Rect = {
      x: minX,
      y: minY,
      width: maxX - minX + 1,
      height: maxY - minY + 1,
    };
    grid.recordDamage(damage);
    return damage;
  }
}
