/**
 * ARCcC Pillar 1 - Core Level 9: Layer Engine & Document Compositor
 * Manifesto Sections 7 & 8:
 * - Immutable increasing UIDs for every layer node.
 * - validateIntegrity() checks unique UIDs, active layer existence, and acyclic structure.
 * - Layer 0 = Paper (continuous color without occupying a bitmap).
 * - 13 Blend Modes + Erase, selected once per pixel (including true RGB vector Luminosity).
 * - Supports both sRGB Encoded and Linear Light compositing via LUTs.
 * - Active stroke scratch overlay is unified with the active layer BEFORE applying layer opacity
 *   and blendMode so pointerMove preview and pointerUp commit produce identical pixels (WYSIWYG).
 * - Sparse mergeLayerDown operates in O(active_tiles) without scanning untouched canvas regions.
 */

import {
  BlendMode,
  ColorRGBA,
  ColorSpaceMode,
  PixelFormat,
  clamp,
} from '../../utils';
import { ColorEngine } from '../color';
import { TextureEngine } from '../texture';
import { SparseTileGrid, TILE_SIZE } from '../canvas';

export interface LayerMetadata {
  readonly uid: number;
  readonly name: string;
  readonly visible: boolean;
  readonly locked: boolean;
  readonly alphaLock: boolean;
  readonly clippingMask: boolean;
  readonly opacity: number; // 0..1
  readonly blendMode: BlendMode;
  readonly activeTileCount: number;
  readonly allocatedKiB: number;
}

export class RasterLayerNode {
  public readonly uid: number;
  public name: string;
  public visible: boolean = true;
  public locked: boolean = false;
  public alphaLock: boolean = false;
  public clippingMask: boolean = false;
  public opacity: number = 1.0;
  public blendMode: BlendMode = BlendMode.NORMAL;
  public grid: SparseTileGrid;

  constructor(uid: number, name: string, format: PixelFormat = PixelFormat.RGBA8, grid?: SparseTileGrid) {
    this.uid = uid;
    this.name = name;
    this.grid = grid ?? new SparseTileGrid(format);
  }

  public cloneCow(): RasterLayerNode {
    const clone = new RasterLayerNode(this.uid, this.name, this.grid.format, this.grid.cloneCow());
    clone.visible = this.visible;
    clone.locked = this.locked;
    clone.alphaLock = this.alphaLock;
    clone.clippingMask = this.clippingMask;
    clone.opacity = this.opacity;
    clone.blendMode = this.blendMode;
    return clone;
  }

  public toMetadata(): LayerMetadata {
    return {
      uid: this.uid,
      name: this.name,
      visible: this.visible,
      locked: this.locked,
      alphaLock: this.alphaLock,
      clippingMask: this.clippingMask,
      opacity: this.opacity,
      blendMode: this.blendMode,
      activeTileCount: this.grid.activeTileCount,
      allocatedKiB: Number((this.grid.allocatedBytes / 1024).toFixed(1)),
    };
  }
}

export interface LayerStackSnapshot {
  layers: RasterLayerNode[];
  activeUid: number;
  paperColor: ColorRGBA;
  paperTextureId?: string;
  paperTextureStrength?: number;
}

export class LayerStackEngine {
  private _nextUid: number = 1;
  private _layers: RasterLayerNode[] = [];
  private _activeLayerUid: number = 1;
  private _paperColor: ColorRGBA = { r: 248, g: 246, b: 240, a: 255 };
  private _paperVisible: boolean = true;
  private _paperTextureId: string = 'none';
  private _paperTextureStrength: number = 0;

  constructor() {
    const baseLayer = new RasterLayerNode(this._nextUid++, 'Lineart & Ink');
    const colorLayer = new RasterLayerNode(this._nextUid++, 'Base Colors');
    this._layers = [colorLayer, baseLayer];
    this._activeLayerUid = baseLayer.uid;
  }

  /**
   * Manifesto Section 7: validate_integrity checks unique UIDs and active layer existence.
   */
  public validateIntegrity(): { valid: boolean; reason?: string } {
    if (this._layers.length === 0) {
      return { valid: false, reason: 'Layer stack cannot be empty' };
    }
    const seen = new Set<number>();
    let activeFound = false;
    for (const l of this._layers) {
      if (seen.has(l.uid)) {
        return { valid: false, reason: `Duplicate layer UID ${l.uid}` };
      }
      seen.add(l.uid);
      if (l.uid === this._activeLayerUid) {
        activeFound = true;
      }
    }
    if (!activeFound) {
      return { valid: false, reason: `Active layer UID ${this._activeLayerUid} does not exist` };
    }
    return { valid: true };
  }

  public get layers(): readonly RasterLayerNode[] {
    return this._layers;
  }

  public get activeLayerUid(): number {
    return this._activeLayerUid;
  }

  public set activeLayerUid(uid: number) {
    if (this._layers.some((l) => l.uid === uid)) {
      this._activeLayerUid = uid;
    }
  }

  public getActiveLayer(): RasterLayerNode {
    return this._layers.find((l) => l.uid === this._activeLayerUid) ?? this._layers[this._layers.length - 1];
  }

  public getLayerByUid(uid: number): RasterLayerNode | undefined {
    return this._layers.find((l) => l.uid === uid);
  }

  public get paperColor(): ColorRGBA {
    return this._paperColor;
  }

  public set paperColor(color: ColorRGBA) {
    this._paperColor = { ...color };
  }

  public get paperVisible(): boolean {
    return this._paperVisible;
  }

  public set paperVisible(visible: boolean) {
    this._paperVisible = visible;
  }

  public get paperTextureId(): string {
    return this._paperTextureId;
  }

  public set paperTextureId(textureId: string) {
    this._paperTextureId = textureId;
  }

  public get paperTextureStrength(): number {
    return this._paperTextureStrength;
  }

  public set paperTextureStrength(strength: number) {
    this._paperTextureStrength = clamp(strength, 0, 1);
  }

  public addLayer(name?: string): RasterLayerNode {
    const uid = this._nextUid++;
    const layer = new RasterLayerNode(uid, name ?? `Layer ${uid}`);
    const activeIdx = this._layers.findIndex((l) => l.uid === this._activeLayerUid);
    if (activeIdx >= 0) {
      this._layers.splice(activeIdx + 1, 0, layer);
    } else {
      this._layers.push(layer);
    }
    this._activeLayerUid = layer.uid;
    return layer;
  }

  public duplicateLayer(uid: number): RasterLayerNode | null {
    const idx = this._layers.findIndex((l) => l.uid === uid);
    if (idx < 0) return null;
    const src = this._layers[idx];
    const newUid = this._nextUid++;
    const copy = new RasterLayerNode(newUid, `${src.name} Copy`, src.grid.format, src.grid.cloneCow());
    copy.visible = src.visible;
    copy.alphaLock = src.alphaLock;
    copy.clippingMask = src.clippingMask;
    copy.opacity = src.opacity;
    copy.blendMode = src.blendMode;
    this._layers.splice(idx + 1, 0, copy);
    this._activeLayerUid = copy.uid;
    return copy;
  }

  public deleteLayer(uid: number): boolean {
    if (this._layers.length <= 1) return false;
    const idx = this._layers.findIndex((l) => l.uid === uid);
    if (idx < 0) return false;
    this._layers.splice(idx, 1);
    if (this._activeLayerUid === uid) {
      const nextIdx = Math.max(0, idx - 1);
      this._activeLayerUid = this._layers[nextIdx].uid;
    }
    return true;
  }

  public reorderLayer(uid: number, direction: 'up' | 'down'): boolean {
    const idx = this._layers.findIndex((l) => l.uid === uid);
    if (idx < 0) return false;
    const targetIdx = direction === 'up' ? idx + 1 : idx - 1;
    if (targetIdx < 0 || targetIdx >= this._layers.length) return false;
    const [item] = this._layers.splice(idx, 1);
    this._layers.splice(targetIdx, 0, item);
    return true;
  }

  /**
   * Sparse O(active_tiles) Merge Down (Manifesto Section 7 & Law 12):
   * Composites only the active 128x128 tiles affected by `top`, using zero-copy COW
   * for untouched `bottom` tiles when `bottom` is opaque, and returns the damaged Rect
   * so the engine only recomposites the affected region.
   */
  public mergeLayerDown(
    uid: number,
    canvasWidth: number,
    canvasHeight: number,
    colorSpace: ColorSpaceMode
  ): { merged: boolean; dirtyRect: { x: number; y: number; width: number; height: number } | null } {
    const idx = this._layers.findIndex((l) => l.uid === uid);
    if (idx <= 0) return { merged: false, dirtyRect: null };
    const top = this._layers[idx];
    const bottom = this._layers[idx - 1];

    const canReuseUntouchedBottomCow = bottom.visible && bottom.opacity >= 0.999;
    const nextGrid = canReuseUntouchedBottomCow
      ? bottom.grid.cloneCow()
      : new SparseTileGrid(bottom.grid.format);

    const tileCoordsMap = new Map<string, { tx: number; ty: number }>();
    if (!canReuseUntouchedBottomCow) {
      for (const [key, t] of bottom.grid.entries()) {
        tileCoordsMap.set(key, { tx: t.tx, ty: t.ty });
      }
    }
    for (const [key, t] of top.grid.entries()) {
      tileCoordsMap.set(key, { tx: t.tx, ty: t.ty });
    }

    const tileScratchBuf = new Uint8ClampedArray(TILE_SIZE * TILE_SIZE * 4);
    let minX = canvasWidth;
    let minY = canvasHeight;
    let maxX = -1;
    let maxY = -1;

    for (const { tx, ty } of tileCoordsMap.values()) {
      const originX = tx * TILE_SIZE;
      const originY = ty * TILE_SIZE;
      if (originX >= canvasWidth || originY >= canvasHeight) continue;

      const regionW = Math.min(TILE_SIZE, canvasWidth - originX);
      const regionH = Math.min(TILE_SIZE, canvasHeight - originY);

      if (originX < minX) minX = originX;
      if (originY < minY) minY = originY;
      if (originX + regionW > maxX) maxX = originX + regionW;
      if (originY + regionH > maxY) maxY = originY + regionH;

      // Composite [bottom, top] for this single 128x128 tile region
      tileScratchBuf.fill(0);
      const bTile = bottom.grid.getTile(tx, ty);
      const tTile = top.grid.getTile(tx, ty);

      if (bTile && bottom.visible && bottom.opacity > 0.001) {
        const bBytes = bTile.view();
        if (bottom.opacity >= 0.999) {
          tileScratchBuf.set(bBytes);
        } else {
          for (let i = 0; i < bBytes.length; i += 4) {
            const a = Math.round(bBytes[i + 3] * bottom.opacity);
            if (a > 0) {
              tileScratchBuf[i] = bBytes[i];
              tileScratchBuf[i + 1] = bBytes[i + 1];
              tileScratchBuf[i + 2] = bBytes[i + 2];
              tileScratchBuf[i + 3] = a;
            }
          }
        }
      }

      if (tTile && top.visible && top.opacity > 0.001) {
        const tBytes = tTile.view();
        for (let ly = 0; ly < regionH; ly++) {
          for (let lx = 0; lx < regionW; lx++) {
            const off = (ly * TILE_SIZE + lx) * 4;
            const rawSrcA = tBytes[off + 3];
            if (rawSrcA === 0) continue;

            const dstA = tileScratchBuf[off + 3] / 255.0;
            let srcA = (rawSrcA / 255.0) * top.opacity;
            if (top.clippingMask) {
              srcA *= dstA;
              if (srcA <= 0.001) continue;
            }

            if (top.blendMode === BlendMode.ERASE) {
              tileScratchBuf[off + 3] = clamp(Math.round(dstA * (1.0 - srcA) * 255), 0, 255);
              if (tileScratchBuf[off + 3] === 0) {
                tileScratchBuf[off] = 0;
                tileScratchBuf[off + 1] = 0;
                tileScratchBuf[off + 2] = 0;
              }
              continue;
            }

            LayerStackEngine.blendPixelRgba8Into(
              tileScratchBuf,
              off,
              tBytes[off],
              tBytes[off + 1],
              tBytes[off + 2],
              srcA,
              tileScratchBuf[off],
              tileScratchBuf[off + 1],
              tileScratchBuf[off + 2],
              dstA,
              top.blendMode,
              colorSpace
            );
          }
        }
      }

      const outTileBytes = nextGrid.getOrCreateMutableTile(tx, ty);
      outTileBytes.set(tileScratchBuf);
    }

    nextGrid.pruneEmptyTiles();
    bottom.grid = nextGrid;
    bottom.opacity = 1.0;
    this._layers.splice(idx, 1);
    this._activeLayerUid = bottom.uid;

    const dirtyRect =
      maxX > minX && maxY > minY
        ? { x: minX, y: minY, width: maxX - minX, height: maxY - minY }
        : null;
    return { merged: true, dirtyRect };
  }

  public cloneStackCow(): LayerStackSnapshot {
    return {
      layers: this._layers.map((l) => l.cloneCow()),
      activeUid: this._activeLayerUid,
      paperColor: { ...this._paperColor },
      paperTextureId: this._paperTextureId,
      paperTextureStrength: this._paperTextureStrength,
    };
  }

  public restoreStackCow(snapshot: LayerStackSnapshot): void {
    this._layers = snapshot.layers.map((l) => l.cloneCow());
    this._activeLayerUid = snapshot.activeUid;
    this._paperColor = { ...snapshot.paperColor };
    if (snapshot.paperTextureId !== undefined) {
      this._paperTextureId = snapshot.paperTextureId;
    }
    if (snapshot.paperTextureStrength !== undefined) {
      this._paperTextureStrength = snapshot.paperTextureStrength;
    }
    for (const l of this._layers) {
      if (l.uid >= this._nextUid) {
        this._nextUid = l.uid + 1;
      }
    }
  }

  /**
   * Blends a single channel value (0..1) according to the separable mathematical blend modes.
   */
  public static blendChannel(mode: BlendMode, src: number, dst: number): number {
    switch (mode) {
      case BlendMode.NORMAL:
        return src;
      case BlendMode.MULTIPLY:
        return src * dst;
      case BlendMode.SCREEN:
        return src + dst - src * dst;
      case BlendMode.OVERLAY:
        return dst < 0.5 ? 2 * src * dst : 1 - 2 * (1 - src) * (1 - dst);
      case BlendMode.DARKEN:
        return Math.min(src, dst);
      case BlendMode.LIGHTEN:
        return Math.max(src, dst);
      case BlendMode.COLOR_DODGE:
        return src >= 0.999 ? 1.0 : Math.min(1.0, dst / (1.0 - src));
      case BlendMode.COLOR_BURN:
        return src <= 0.001 ? 0.0 : 1.0 - Math.min(1.0, (1.0 - dst) / src);
      case BlendMode.HARD_LIGHT:
        return src < 0.5 ? 2 * src * dst : 1 - 2 * (1 - src) * (1 - dst);
      case BlendMode.SOFT_LIGHT:
        return (1 - 2 * src) * dst * dst + 2 * src * dst;
      case BlendMode.DIFFERENCE:
        return Math.abs(dst - src);
      case BlendMode.EXCLUSION:
        return src + dst - 2 * src * dst;
      case BlendMode.LUMINOSITY:
        return src;
      case BlendMode.ERASE:
        return dst;
    }
  }

  /**
   * Non-separable RGB vector Luminosity blend (Rec. 601 / PDF specification):
   * Preserves the hue and saturation of `dst` while adopting the luminance of `src`.
   */
  public static blendLuminosityRgb(
    sR: number,
    sG: number,
    sB: number,
    dR: number,
    dG: number,
    dB: number
  ): [number, number, number] {
    const lumSrc = 0.299 * sR + 0.587 * sG + 0.114 * sB;
    const lumDst = 0.299 * dR + 0.587 * dG + 0.114 * dB;
    const diff = lumSrc - lumDst;
    let r = dR + diff;
    let g = dG + diff;
    let b = dB + diff;

    const l = 0.299 * r + 0.587 * g + 0.114 * b;
    const minC = Math.min(r, g, b);
    const maxC = Math.max(r, g, b);
    if (minC < 0.0 && l !== minC) {
      const factor = l / (l - minC);
      r = l + (r - l) * factor;
      g = l + (g - l) * factor;
      b = l + (b - l) * factor;
    }
    if (maxC > 1.0 && maxC !== l) {
      const factor = (1.0 - l) / (maxC - l);
      r = l + (r - l) * factor;
      g = l + (g - l) * factor;
      b = l + (b - l) * factor;
    }
    return [clamp(r, 0, 1), clamp(g, 0, 1), clamp(b, 0, 1)];
  }

  /**
   * Blends a source pixel directly into a destination buffer at outOff with ZERO heap allocations.
   */
  public static blendPixelRgba8Into(
    outBuffer: Uint8ClampedArray | Uint8Array,
    outOff: number,
    sR8: number,
    sG8: number,
    sB8: number,
    srcA: number,
    dR8: number,
    dG8: number,
    dB8: number,
    dstA: number,
    mode: BlendMode,
    colorSpace: ColorSpaceMode
  ): void {
    const outA = srcA + dstA * (1.0 - srcA);
    if (outA <= 0.0001) {
      outBuffer[outOff] = 0;
      outBuffer[outOff + 1] = 0;
      outBuffer[outOff + 2] = 0;
      outBuffer[outOff + 3] = 0;
      return;
    }
    const invOutA = 1.0 / outA;

    if (colorSpace === ColorSpaceMode.LINEAR_LIGHT) {
      const sR = ColorEngine.srgb8ToLinear(sR8);
      const sG = ColorEngine.srgb8ToLinear(sG8);
      const sB = ColorEngine.srgb8ToLinear(sB8);

      const dR = ColorEngine.srgb8ToLinear(dR8);
      const dG = ColorEngine.srgb8ToLinear(dG8);
      const dB = ColorEngine.srgb8ToLinear(dB8);

      let bR: number;
      let bG: number;
      let bB: number;
      if (mode === BlendMode.LUMINOSITY) {
        [bR, bG, bB] = LayerStackEngine.blendLuminosityRgb(sR, sG, sB, dR, dG, dB);
      } else {
        bR = LayerStackEngine.blendChannel(mode, sR, dR);
        bG = LayerStackEngine.blendChannel(mode, sG, dG);
        bB = LayerStackEngine.blendChannel(mode, sB, dB);
      }

      const effBR = dstA < 0.001 ? sR : dR + (bR - dR) * dstA;
      const effBG = dstA < 0.001 ? sG : dG + (bG - dG) * dstA;
      const effBB = dstA < 0.001 ? sB : dB + (bB - dB) * dstA;

      const mixR = (effBR * srcA + dR * dstA * (1.0 - srcA)) * invOutA;
      const mixG = (effBG * srcA + dG * dstA * (1.0 - srcA)) * invOutA;
      const mixB = (effBB * srcA + dB * dstA * (1.0 - srcA)) * invOutA;

      outBuffer[outOff] = ColorEngine.linearToSrgb8(mixR);
      outBuffer[outOff + 1] = ColorEngine.linearToSrgb8(mixG);
      outBuffer[outOff + 2] = ColorEngine.linearToSrgb8(mixB);
      outBuffer[outOff + 3] = clamp(Math.round(outA * 255), 0, 255);
    } else {
      const sR = sR8 / 255.0;
      const sG = sG8 / 255.0;
      const sB = sB8 / 255.0;

      const dR = dR8 / 255.0;
      const dG = dG8 / 255.0;
      const dB = dB8 / 255.0;

      let bR: number;
      let bG: number;
      let bB: number;
      if (mode === BlendMode.LUMINOSITY) {
        [bR, bG, bB] = LayerStackEngine.blendLuminosityRgb(sR, sG, sB, dR, dG, dB);
      } else {
        bR = LayerStackEngine.blendChannel(mode, sR, dR);
        bG = LayerStackEngine.blendChannel(mode, sG, dG);
        bB = LayerStackEngine.blendChannel(mode, sB, dB);
      }

      const effBR = dstA < 0.001 ? sR : dR + (bR - dR) * dstA;
      const effBG = dstA < 0.001 ? sG : dG + (bG - dG) * dstA;
      const effBB = dstA < 0.001 ? sB : dB + (bB - dB) * dstA;

      const mixR = (effBR * srcA + dR * dstA * (1.0 - srcA)) * invOutA;
      const mixG = (effBG * srcA + dG * dstA * (1.0 - srcA)) * invOutA;
      const mixB = (effBB * srcA + dB * dstA * (1.0 - srcA)) * invOutA;

      outBuffer[outOff] = clamp(Math.round(mixR * 255), 0, 255);
      outBuffer[outOff + 1] = clamp(Math.round(mixG * 255), 0, 255);
      outBuffer[outOff + 2] = clamp(Math.round(mixB * 255), 0, 255);
      outBuffer[outOff + 3] = clamp(Math.round(outA * 255), 0, 255);
    }
  }

  /**
   * Blends a source pixel (sR8, sG8, sB8, srcA) over a destination pixel (dR8, dG8, dB8, dstA)
   * in either LINEAR_LIGHT or SRGB_ENCODED space.
   */
  public static blendPixelRgba8(
    sR8: number,
    sG8: number,
    sB8: number,
    srcA: number,
    dR8: number,
    dG8: number,
    dB8: number,
    dstA: number,
    mode: BlendMode,
    colorSpace: ColorSpaceMode
  ): [number, number, number, number] {
    const tmp = new Uint8ClampedArray(4);
    LayerStackEngine.blendPixelRgba8Into(tmp, 0, sR8, sG8, sB8, srcA, dR8, dG8, dB8, dstA, mode, colorSpace);
    return [tmp[0], tmp[1], tmp[2], tmp[3]];
  }

  /**
   * Manifesto Section 8: Composites the layer stack + optional WYSIWYG scratch stroke grid
   * into an RGBA8 output buffer (`outBuffer`).
   * Unifies `layer.grid` and `scratchGrid` BEFORE applying `layer.opacity` and `layer.blendMode`
   * so that live stroke preview and committed stroke are 100% byte-for-byte identical.
   */
  public static compositeLayersToBuffer(
    layers: readonly RasterLayerNode[],
    scratchGrid: SparseTileGrid | null,
    scratchTargetLayerUid: number,
    paperColor: ColorRGBA,
    paperVisible: boolean,
    canvasWidth: number,
    canvasHeight: number,
    colorSpace: ColorSpaceMode,
    outBuffer: Uint8ClampedArray,
    dirtyRect?: { x: number; y: number; width: number; height: number } | null,
    paperTextureId: string = 'none',
    paperTextureStrength: number = 0
  ): void {
    const regionX0 = dirtyRect ? Math.max(0, Math.floor(dirtyRect.x)) : 0;
    const regionY0 = dirtyRect ? Math.max(0, Math.floor(dirtyRect.y)) : 0;
    const regionX1 = dirtyRect
      ? Math.min(canvasWidth - 1, Math.ceil(dirtyRect.x + dirtyRect.width - 1))
      : canvasWidth - 1;
    const regionY1 = dirtyRect
      ? Math.min(canvasHeight - 1, Math.ceil(dirtyRect.y + dirtyRect.height - 1))
      : canvasHeight - 1;

    if (regionX1 < regionX0 || regionY1 < regionY0) {
      return;
    }

    // 1. Initialize region with Paper Layer 0 (Manifesto Section 7), including optional Paper Grain Texture
    const pr = paperVisible ? paperColor.r : 0;
    const pg = paperVisible ? paperColor.g : 0;
    const pb = paperVisible ? paperColor.b : 0;
    const pa = paperVisible ? paperColor.a : 0;
    const hasPaperGrain =
      paperVisible && paperTextureId !== 'none' && paperTextureStrength > 0.001;

    if (!hasPaperGrain && !dirtyRect) {
      const u32 = new Uint32Array(outBuffer.buffer, outBuffer.byteOffset, outBuffer.byteLength >> 2);
      const packedPaper = ((pa & 0xff) << 24) | ((pb & 0xff) << 16) | ((pg & 0xff) << 8) | (pr & 0xff);
      u32.fill(packedPaper >>> 0);
    } else if (!hasPaperGrain) {
      const u32 = new Uint32Array(outBuffer.buffer, outBuffer.byteOffset, outBuffer.byteLength >> 2);
      const packedPaper = ((pa & 0xff) << 24) | ((pb & 0xff) << 16) | ((pg & 0xff) << 8) | (pr & 0xff);
      const widthInRow = regionX1 - regionX0 + 1;
      for (let py = regionY0; py <= regionY1; py++) {
        const rowStart = py * canvasWidth + regionX0;
        u32.fill(packedPaper, rowStart, rowStart + widthInRow);
      }
    } else {
      // Modulate Paper Layer 0 with procedural paper grain (subtle surface tooth shading)
      const grainDepth = paperTextureStrength * 0.18;
      for (let py = regionY0; py <= regionY1; py++) {
        let off = (py * canvasWidth + regionX0) * 4;
        for (let px = regionX0; px <= regionX1; px++) {
          const gVal = TextureEngine.samplePaperGrain(px, py, paperTextureId, 1.0);
          const shade = 1.0 - (1.0 - gVal) * grainDepth;
          outBuffer[off] = clamp(Math.round(pr * shade), 0, 255);
          outBuffer[off + 1] = clamp(Math.round(pg * shade), 0, 255);
          outBuffer[off + 2] = clamp(Math.round(pb * shade), 0, 255);
          outBuffer[off + 3] = pa;
          off += 4;
        }
      }
    }

    const regionW = regionX1 - regionX0 + 1;
    const regionH = regionY1 - regionY0 + 1;
    const anyClippingMask = layers.some((l) => l.clippingMask);
    const baseLayerAlpha = anyClippingMask ? new Uint8Array(regionW * regionH) : null;
    let clippingBaseVisible = false;

    for (let layerIdx = 0; layerIdx < layers.length; layerIdx++) {
      const layer = layers[layerIdx];
      const nextLayerIsClipped =
        anyClippingMask && layerIdx + 1 < layers.length && layers[layerIdx + 1].clippingMask;
      const recordAsClippingBase = !layer.clippingMask && nextLayerIsClipped && baseLayerAlpha !== null;

      if (!layer.clippingMask) {
        if (recordAsClippingBase && baseLayerAlpha) {
          baseLayerAlpha.fill(0);
        }
        clippingBaseVisible = layer.visible;
      }

      if (!layer.visible) continue;
      if (layer.clippingMask && !clippingBaseVisible) continue;

      const hasScratchOverlay = Boolean(scratchGrid && layer.uid === scratchTargetLayerUid);

      if (!hasScratchOverlay) {
        if (layer.opacity <= 0.001) continue;
        for (const [, tile] of layer.grid.entries()) {
          const tileOriginX = tile.tx * TILE_SIZE;
          const tileOriginY = tile.ty * TILE_SIZE;
          if (
            tileOriginX > regionX1 ||
            tileOriginY > regionY1 ||
            tileOriginX + TILE_SIZE - 1 < regionX0 ||
            tileOriginY + TILE_SIZE - 1 < regionY0
          ) {
            continue;
          }

          const x0 = Math.max(regionX0, tileOriginX);
          const x1 = Math.min(regionX1, tileOriginX + TILE_SIZE - 1);
          const y0 = Math.max(regionY0, tileOriginY);
          const y1 = Math.min(regionY1, tileOriginY + TILE_SIZE - 1);
          const tileBytes = tile.view();

          for (let py = y0; py <= y1; py++) {
            const ly = py - tileOriginY;
            const rowCanvasIdx = py * canvasWidth;
            const rowRegionIdx = (py - regionY0) * regionW;

            for (let px = x0; px <= x1; px++) {
              const lx = px - tileOriginX;
              const tOff = (ly * TILE_SIZE + lx) * 4;
              const rawSrcA = tileBytes[tOff + 3];

              const regionIdx = rowRegionIdx + (px - regionX0);
              if (recordAsClippingBase && baseLayerAlpha) {
                baseLayerAlpha[regionIdx] = rawSrcA;
              }
              if (rawSrcA === 0) continue;

              let srcA = (rawSrcA / 255.0) * layer.opacity;
              if (layer.clippingMask && baseLayerAlpha) {
                srcA *= baseLayerAlpha[regionIdx] / 255.0;
                if (srcA <= 0.001) continue;
              }

              const outOff = (rowCanvasIdx + px) * 4;
              const dstA = outBuffer[outOff + 3] / 255.0;

              if (layer.blendMode === BlendMode.ERASE) {
                const nextA = dstA * (1.0 - srcA);
                outBuffer[outOff + 3] = clamp(Math.round(nextA * 255), 0, 255);
                continue;
              }

              LayerStackEngine.blendPixelRgba8Into(
                outBuffer,
                outOff,
                tileBytes[tOff],
                tileBytes[tOff + 1],
                tileBytes[tOff + 2],
                srcA,
                outBuffer[outOff],
                outBuffer[outOff + 1],
                outBuffer[outOff + 2],
                dstA,
                layer.blendMode,
                colorSpace
              );
            }
          }
        }
      } else if (scratchGrid) {
        // Direct bounded tile iteration: check only tiles that intersect [regionX0..regionX1, regionY0..regionY1]
        const startTx = Math.floor(regionX0 / TILE_SIZE);
        const endTx = Math.floor(regionX1 / TILE_SIZE);
        const startTy = Math.floor(regionY0 / TILE_SIZE);
        const endTy = Math.floor(regionY1 / TILE_SIZE);

        for (let ty = startTy; ty <= endTy; ty++) {
          for (let tx = startTx; tx <= endTx; tx++) {
            const lTile = layer.grid.getTile(tx, ty);
            const sTile = scratchGrid.getTile(tx, ty);
            if (!lTile && !sTile) continue;

            const tileOriginX = tx * TILE_SIZE;
            const tileOriginY = ty * TILE_SIZE;
            const x0 = Math.max(regionX0, tileOriginX);
            const x1 = Math.min(regionX1, tileOriginX + TILE_SIZE - 1);
            const y0 = Math.max(regionY0, tileOriginY);
            const y1 = Math.min(regionY1, tileOriginY + TILE_SIZE - 1);

            const lBytes = lTile ? lTile.view() : null;
            const sBytes = sTile ? sTile.view() : null;

            for (let py = y0; py <= y1; py++) {
              const ly = py - tileOriginY;
              const rowCanvasIdx = py * canvasWidth;
              const rowRegionIdx = (py - regionY0) * regionW;

              for (let px = x0; px <= x1; px++) {
                const lx = px - tileOriginX;
                const tOff = (ly * TILE_SIZE + lx) * 4;

                // Merge scratch pixel over layer pixel in local straight-alpha space (identical to endStroke!)
                let uR = lBytes ? lBytes[tOff] : 0;
                let uG = lBytes ? lBytes[tOff + 1] : 0;
                let uB = lBytes ? lBytes[tOff + 2] : 0;
                let uA = lBytes ? lBytes[tOff + 3] : 0;

                if (sBytes) {
                  const sA = sBytes[tOff + 3];
                  if (sA === 255 || uA === 0) {
                    if (sA > 0) {
                      uR = sBytes[tOff];
                      uG = sBytes[tOff + 1];
                      uB = sBytes[tOff + 2];
                      uA = sA;
                    }
                  } else if (sA > 0) {
                    const sAf = sA / 255.0;
                    const dAf = uA / 255.0;
                    const combA = sAf + dAf * (1.0 - sAf);
                    if (combA > 0.0001) {
                      const invCombA = 1.0 / combA;
                      uR = Math.round((sBytes[tOff] * sAf + uR * dAf * (1.0 - sAf)) * invCombA);
                      uG = Math.round((sBytes[tOff + 1] * sAf + uG * dAf * (1.0 - sAf)) * invCombA);
                      uB = Math.round((sBytes[tOff + 2] * sAf + uB * dAf * (1.0 - sAf)) * invCombA);
                      uA = Math.round(combA * 255);
                    }
                  }
                }

                const regionIdx = rowRegionIdx + (px - regionX0);
                if (recordAsClippingBase && baseLayerAlpha) {
                  baseLayerAlpha[regionIdx] = uA;
                }
                if (uA === 0 || layer.opacity <= 0.001) continue;

                let srcA = (uA / 255.0) * layer.opacity;
                if (layer.clippingMask && baseLayerAlpha) {
                  srcA *= baseLayerAlpha[regionIdx] / 255.0;
                  if (srcA <= 0.001) continue;
                }

                const outOff = (rowCanvasIdx + px) * 4;
                const dstA = outBuffer[outOff + 3] / 255.0;

                if (layer.blendMode === BlendMode.ERASE) {
                  const nextA = dstA * (1.0 - srcA);
                  outBuffer[outOff + 3] = clamp(Math.round(nextA * 255), 0, 255);
                  continue;
                }

                LayerStackEngine.blendPixelRgba8Into(
                  outBuffer,
                  outOff,
                  uR,
                  uG,
                  uB,
                  srcA,
                  outBuffer[outOff],
                  outBuffer[outOff + 1],
                  outBuffer[outOff + 2],
                  dstA,
                  layer.blendMode,
                  colorSpace
                );
              }
            }
          }
        }
      }
    }
  }
}
