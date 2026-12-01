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

export type LayerNodeType = 'drawing' | 'group';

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
  readonly nodeType?: LayerNodeType;
  readonly parentUid?: number | null;
  readonly collapsed?: boolean;
  readonly passThrough?: boolean;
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
  public nodeType: LayerNodeType = 'drawing';
  public parentUid: number | null = null;
  public collapsed: boolean = false;

  constructor(
    uid: number,
    name: string,
    format: PixelFormat = PixelFormat.RGBA8,
    grid?: SparseTileGrid,
    nodeType: LayerNodeType = 'drawing',
    parentUid: number | null = null,
    collapsed: boolean = false
  ) {
    this.uid = uid;
    this.name = name;
    this.grid = grid ?? new SparseTileGrid(format);
    this.nodeType = nodeType;
    this.parentUid = parentUid;
    this.collapsed = collapsed;
  }

  public static newGroup(uid: number, name: string, parentUid: number | null = null): RasterLayerNode {
    const node = new RasterLayerNode(uid, name, PixelFormat.RGBA8, new SparseTileGrid(PixelFormat.RGBA8), 'group', parentUid, false);
    node.blendMode = BlendMode.PASS_THROUGH;
    return node;
  }

  public isGroup(): boolean {
    return this.nodeType === 'group';
  }

  public cloneCow(): RasterLayerNode {
    const clone = new RasterLayerNode(
      this.uid,
      this.name,
      this.grid.format,
      this.grid.cloneCow(),
      this.nodeType,
      this.parentUid,
      this.collapsed
    );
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
      nodeType: this.nodeType,
      parentUid: this.parentUid,
      collapsed: this.collapsed,
      passThrough: this.blendMode === BlendMode.PASS_THROUGH,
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

export const PAPER_LAYER_UID: number = 0;

export class LayerStackEngine {
  private _nextUid: number = 2;
  private _layers: RasterLayerNode[] = [];
  private _activeLayerUid: number = 1;
  private _paperColor: ColorRGBA = { r: 248, g: 246, b: 240, a: 255 };
  private _paperVisible: boolean = true;
  private _paperTextureId: string = 'none';
  private _paperTextureStrength: number = 0;

  constructor() {
    // Layer 0 is Paper / Background (Papel / Fundo).
    // First drawing layer is Layer 1.
    const layer1 = new RasterLayerNode(1, 'Layer 1');
    this._layers = [layer1];
    this._activeLayerUid = 1;
  }

  /**
   * Manifesto Section 7: validate_integrity checks unique UIDs, active layer existence, and acyclic DAG.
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
    for (const l of this._layers) {
      let curr = l.parentUid;
      const visited = new Set<number>([l.uid]);
      while (curr !== null && curr !== undefined) {
        if (visited.has(curr)) {
          return { valid: false, reason: `Cycle detected involving layer UID ${curr}` };
        }
        visited.add(curr);
        const parent = this._layers.find((p) => p.uid === curr);
        if (!parent) {
          return { valid: false, reason: `Parent UID ${curr} does not exist for layer ${l.uid}` };
        }
        curr = parent.parentUid;
      }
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

  public addLayer(name?: string, parentUid?: number | null): RasterLayerNode {
    const uid = this._nextUid++;
    const layer = new RasterLayerNode(uid, name ?? `Layer ${uid}`, PixelFormat.RGBA8, undefined, 'drawing', null);

    let targetParent: number | null = parentUid ?? null;
    if (targetParent === null) {
      const active = this._layers.find((l) => l.uid === this._activeLayerUid);
      if (active) {
        if (active.isGroup()) {
          targetParent = active.uid;
        } else if (active.parentUid !== null) {
          targetParent = active.parentUid;
        }
      }
    }

    if (targetParent !== null) {
      const parent = this.getLayerByUid(targetParent);
      if (parent && parent.isGroup()) {
        layer.parentUid = targetParent;
        parent.collapsed = false;
      }
    }

    let insertIdx: number;
    if (layer.parentUid !== null) {
      const p = layer.parentUid;
      const activeIdx = this._layers.findIndex((l) => l.uid === this._activeLayerUid);
      const activeIsSibling = activeIdx >= 0 && this._layers[activeIdx].parentUid === p;
      if (activeIsSibling) {
        insertIdx = activeIdx + 1;
      } else {
        const pIdx = this._layers.findIndex((l) => l.uid === p);
        let lastDescendantIdx = pIdx >= 0 ? pIdx : this._layers.length - 1;
        const descendantUids = new Set<number>([p]);
        for (let i = pIdx + 1; i < this._layers.length; i++) {
          const cP = this._layers[i].parentUid;
          if (cP !== null && descendantUids.has(cP)) {
            descendantUids.add(this._layers[i].uid);
            lastDescendantIdx = i;
          }
        }
        insertIdx = lastDescendantIdx + 1;
      }
    } else {
      const activeIdx = this._layers.findIndex((l) => l.uid === this._activeLayerUid);
      if (activeIdx >= 0) {
        let lastDescendantIdx = activeIdx;
        const descendantUids = new Set<number>([this._layers[activeIdx].uid]);
        for (let i = activeIdx + 1; i < this._layers.length; i++) {
          const cP = this._layers[i].parentUid;
          if (cP !== null && descendantUids.has(cP)) {
            descendantUids.add(this._layers[i].uid);
            lastDescendantIdx = i;
          }
        }
        insertIdx = lastDescendantIdx + 1;
      } else {
        insertIdx = this._layers.length;
      }
    }

    const boundedIdx = Math.min(insertIdx, this._layers.length);
    this._layers.splice(boundedIdx, 0, layer);
    this._activeLayerUid = layer.uid;
    return layer;
  }

  public addGroup(name?: string, parentUid?: number | null): RasterLayerNode {
    const uid = this._nextUid++;
    const group = RasterLayerNode.newGroup(uid, name ?? `Group ${uid}`, null);

    let targetParent: number | null = parentUid ?? null;
    if (targetParent === null) {
      const active = this._layers.find((l) => l.uid === this._activeLayerUid);
      if (active) {
        if (active.isGroup()) {
          targetParent = active.uid;
        } else if (active.parentUid !== null) {
          targetParent = active.parentUid;
        }
      }
    }

    if (targetParent !== null) {
      const parent = this.getLayerByUid(targetParent);
      if (parent && parent.isGroup()) {
        group.parentUid = targetParent;
        parent.collapsed = false;
      }
    }

    let insertIdx: number;
    if (group.parentUid !== null) {
      const p = group.parentUid;
      const activeIdx = this._layers.findIndex((l) => l.uid === this._activeLayerUid);
      const activeIsSibling = activeIdx >= 0 && this._layers[activeIdx].parentUid === p;
      if (activeIsSibling) {
        insertIdx = activeIdx + 1;
      } else {
        const pIdx = this._layers.findIndex((l) => l.uid === p);
        let lastDescendantIdx = pIdx >= 0 ? pIdx : this._layers.length - 1;
        const descendantUids = new Set<number>([p]);
        for (let i = pIdx + 1; i < this._layers.length; i++) {
          const cP = this._layers[i].parentUid;
          if (cP !== null && descendantUids.has(cP)) {
            descendantUids.add(this._layers[i].uid);
            lastDescendantIdx = i;
          }
        }
        insertIdx = lastDescendantIdx + 1;
      }
    } else {
      const activeIdx = this._layers.findIndex((l) => l.uid === this._activeLayerUid);
      if (activeIdx >= 0) {
        let lastDescendantIdx = activeIdx;
        const descendantUids = new Set<number>([this._layers[activeIdx].uid]);
        for (let i = activeIdx + 1; i < this._layers.length; i++) {
          const cP = this._layers[i].parentUid;
          if (cP !== null && descendantUids.has(cP)) {
            descendantUids.add(this._layers[i].uid);
            lastDescendantIdx = i;
          }
        }
        insertIdx = lastDescendantIdx + 1;
      } else {
        insertIdx = this._layers.length;
      }
    }

    const boundedIdx = Math.min(insertIdx, this._layers.length);
    this._layers.splice(boundedIdx, 0, group);
    this._activeLayerUid = group.uid;
    return group;
  }

  public setLayerParent(uid: number, parentUid: number | null): boolean {
    if (uid === parentUid) return false;
    const layer = this.getLayerByUid(uid);
    if (!layer) return false;
    if (parentUid !== null && parentUid !== undefined) {
      const parent = this.getLayerByUid(parentUid);
      if (!parent || !parent.isGroup()) return false;
      let curr: number | null | undefined = parentUid;
      const visited = new Set<number>();
      while (curr !== null && curr !== undefined) {
        if (curr === uid) return false;
        if (visited.has(curr)) break;
        visited.add(curr);
        const p = this.getLayerByUid(curr);
        curr = p?.parentUid;
      }
    }
    layer.parentUid = parentUid ?? null;
    if (parentUid !== null && parentUid !== undefined) {
      const parent = this.getLayerByUid(parentUid);
      if (parent) parent.collapsed = false;
    }
    this.rebuildHierarchicalOrder();
    return true;
  }

  /** Keep the flat compositor stack in the same depth-first order as the layer tree. */
  private rebuildHierarchicalOrder(): void {
    const originalUids = this._layers.map((layer) => layer.uid);
    const knownUids = new Set(originalUids);
    const groupUids = new Set(
      this._layers.filter((layer) => layer.isGroup()).map((layer) => layer.uid),
    );
    const childrenByParent = new Map<number | null, number[]>();

    // Scanning bottom-to-top preserves the current z-order for each sibling set.
    for (const layer of this._layers) {
      const parentUid =
        layer.parentUid !== null && knownUids.has(layer.parentUid)
          ? layer.parentUid
          : null;
      const children = childrenByParent.get(parentUid) ?? [];
      children.push(layer.uid);
      childrenByParent.set(parentUid, children);
    }

    const visited = new Set<number>();
    const orderedUids: number[] = [];
    const appendSubtree = (uid: number): void => {
      if (visited.has(uid)) return;
      visited.add(uid);
      orderedUids.push(uid);

      if (!groupUids.has(uid)) return;
      for (const childUid of childrenByParent.get(uid) ?? []) {
        appendSubtree(childUid);
      }
    };

    for (const rootUid of childrenByParent.get(null) ?? []) {
      appendSubtree(rootUid);
    }

    // Keep legacy orphaned/cyclic nodes deterministically instead of losing data.
    for (const uid of originalUids) {
      appendSubtree(uid);
    }

    const nodesByUid = new Map(this._layers.map((layer) => [layer.uid, layer]));
    this._layers = orderedUids
      .map((uid) => nodesByUid.get(uid))
      .filter((layer): layer is RasterLayerNode => layer !== undefined);
  }

  public setLayerCollapsed(uid: number, collapsed: boolean): boolean {
    const layer = this.getLayerByUid(uid);
    if (!layer) return false;
    layer.collapsed = collapsed;
    return true;
  }

  public setGroupPassThrough(uid: number, passThrough: boolean): boolean {
    const layer = this.getLayerByUid(uid);
    if (!layer || !layer.isGroup()) return false;
    layer.blendMode = passThrough ? BlendMode.PASS_THROUGH : BlendMode.NORMAL;
    return true;
  }

  public isGroup(uid: number): boolean {
    return this.getLayerByUid(uid)?.isGroup() ?? false;
  }

  public getEffectiveOpacity(uid: number): number {
    return LayerStackEngine.getEffectiveOpacityFromList(this._layers, uid);
  }

  public isEffectivelyVisible(uid: number): boolean {
    return LayerStackEngine.isEffectivelyVisibleFromList(this._layers, uid);
  }

  public getIsolatedGroupAncestor(uid: number): number | null {
    return LayerStackEngine.getIsolatedGroupAncestorFromList(this._layers, uid);
  }

  public getRelativeOpacity(uid: number, isolatedAncestorUid: number): number {
    return LayerStackEngine.getRelativeOpacityFromList(this._layers, uid, isolatedAncestorUid);
  }

  public static getEffectiveOpacityFromList(layers: readonly RasterLayerNode[], uid: number): number {
    const layer = layers.find((l) => l.uid === uid);
    if (!layer || !layer.visible) return 0.0;
    let eff = layer.opacity;
    let curr = layer.parentUid;
    const visited = new Set<number>([uid]);
    while (curr !== null && curr !== undefined) {
      if (visited.has(curr)) break;
      visited.add(curr);
      const parent = layers.find((l) => l.uid === curr);
      if (!parent || !parent.visible) return 0.0;
      eff *= parent.opacity;
      curr = parent.parentUid;
    }
    return eff;
  }

  public static isEffectivelyVisibleFromList(layers: readonly RasterLayerNode[], uid: number): boolean {
    const layer = layers.find((l) => l.uid === uid);
    if (!layer || !layer.visible) return false;
    let curr = layer.parentUid;
    const visited = new Set<number>([uid]);
    while (curr !== null && curr !== undefined) {
      if (visited.has(curr)) break;
      visited.add(curr);
      const parent = layers.find((l) => l.uid === curr);
      if (!parent || !parent.visible) return false;
      curr = parent.parentUid;
    }
    return true;
  }

  public static getIsolatedGroupAncestorFromList(layers: readonly RasterLayerNode[], uid: number): number | null {
    const layer = layers.find((l) => l.uid === uid);
    if (!layer) return null;
    let curr = layer.parentUid;
    const visited = new Set<number>([uid]);
    while (curr !== null && curr !== undefined) {
      if (visited.has(curr)) break;
      visited.add(curr);
      const parent = layers.find((l) => l.uid === curr);
      if (!parent) break;
      if (parent.isGroup() && parent.blendMode !== BlendMode.PASS_THROUGH) {
        return parent.uid;
      }
      curr = parent.parentUid;
    }
    return null;
  }

  public static getRelativeOpacityFromList(
    layers: readonly RasterLayerNode[],
    uid: number,
    isolatedAncestorUid: number
  ): number {
    const layer = layers.find((l) => l.uid === uid);
    if (!layer || !layer.visible) return 0.0;
    let eff = layer.opacity;
    let curr = layer.parentUid;
    const visited = new Set<number>([uid]);
    while (curr !== null && curr !== undefined && curr !== isolatedAncestorUid) {
      if (visited.has(curr)) break;
      visited.add(curr);
      const parent = layers.find((l) => l.uid === curr);
      if (!parent || !parent.visible) return 0.0;
      eff *= parent.opacity;
      curr = parent.parentUid;
    }
    return eff;
  }

  public duplicateLayer(uid: number): RasterLayerNode | null {
    const idx = this._layers.findIndex((l) => l.uid === uid);
    if (idx < 0) return null;
    const src = this._layers[idx];

    if (!src.isGroup()) {
      const newUid = this._nextUid++;
      const copy = new RasterLayerNode(
        newUid,
        `${src.name} Copy`,
        src.grid.format,
        src.grid.cloneCow(),
        src.nodeType,
        src.parentUid,
        src.collapsed
      );
      copy.visible = src.visible;
      copy.alphaLock = src.alphaLock;
      copy.clippingMask = src.clippingMask;
      copy.opacity = src.opacity;
      copy.blendMode = src.blendMode;
      this._layers.splice(idx + 1, 0, copy);
      this._activeLayerUid = copy.uid;
      return copy;
    }

    const descendantUids = new Set<number>();
    let changed = true;
    while (changed) {
      changed = false;
      for (const l of this._layers) {
        if (l.parentUid !== null && l.parentUid !== undefined) {
          if (l.parentUid === uid || descendantUids.has(l.parentUid)) {
            if (!descendantUids.has(l.uid)) {
              descendantUids.add(l.uid);
              changed = true;
            }
          }
        }
      }
    }

    const uidMap = new Map<number, number>();
    const newGroupUid = this._nextUid++;
    uidMap.set(uid, newGroupUid);

    const groupCopy = new RasterLayerNode(
      newGroupUid,
      `${src.name} Copy`,
      src.grid.format,
      src.grid.cloneCow(),
      'group',
      src.parentUid,
      src.collapsed
    );
    groupCopy.visible = src.visible;
    groupCopy.opacity = src.opacity;
    groupCopy.blendMode = src.blendMode;

    const clonedLayers: RasterLayerNode[] = [groupCopy];

    for (const child of this._layers) {
      if (descendantUids.has(child.uid)) {
        const childNewUid = this._nextUid++;
        uidMap.set(child.uid, childNewUid);
        const childParentUid = child.parentUid !== null && child.parentUid !== undefined
          ? (uidMap.get(child.parentUid) ?? child.parentUid)
          : null;
        const childCopy = new RasterLayerNode(
          childNewUid,
          `${child.name} Copy`,
          child.grid.format,
          child.grid.cloneCow(),
          child.nodeType,
          childParentUid,
          child.collapsed
        );
        childCopy.visible = child.visible;
        childCopy.alphaLock = child.alphaLock;
        childCopy.clippingMask = child.clippingMask;
        childCopy.opacity = child.opacity;
        childCopy.blendMode = child.blendMode;
        clonedLayers.push(childCopy);
      }
    }

    this._layers.splice(idx + 1, 0, ...clonedLayers);
    this.rebuildHierarchicalOrder();
    this._activeLayerUid = newGroupUid;
    return groupCopy;
  }

  public deleteLayer(uid: number): boolean {
    if (this._layers.length <= 1) return false;
    const idx = this._layers.findIndex((l) => l.uid === uid);
    if (idx < 0) return false;
    const target = this._layers[idx];

    const toDelete = new Set<number>([uid]);
    if (target.isGroup()) {
      let changed = true;
      while (changed) {
        changed = false;
        for (const l of this._layers) {
          if (l.parentUid !== null && l.parentUid !== undefined && toDelete.has(l.parentUid)) {
            if (!toDelete.has(l.uid)) {
              toDelete.add(l.uid);
              changed = true;
            }
          }
        }
      }
    }

    if (this._layers.length <= toDelete.size) {
      return false;
    }

    this._layers = this._layers.filter((l) => !toDelete.has(l.uid));
    if (toDelete.has(this._activeLayerUid)) {
      const nextIdx = Math.min(idx, this._layers.length - 1);
      this._activeLayerUid = this._layers[Math.max(0, nextIdx)].uid;
    }
    return true;
  }

  public flattenGroup(
    groupUid: number,
    _canvasWidth: number,
    _canvasHeight: number,
    colorSpace: ColorSpaceMode
  ): boolean {
    const grpIdx = this._layers.findIndex((l) => l.uid === groupUid);
    if (grpIdx < 0) return false;
    const grp = this._layers[grpIdx];
    if (!grp.isGroup()) return false;

    const descendantUids = new Set<number>();
    let changed = true;
    while (changed) {
      changed = false;
      for (const l of this._layers) {
        if (l.parentUid !== null && l.parentUid !== undefined) {
          if (l.parentUid === groupUid || descendantUids.has(l.parentUid)) {
            if (!descendantUids.has(l.uid)) {
              descendantUids.add(l.uid);
              changed = true;
            }
          }
        }
      }
    }

    if (descendantUids.size === 0) {
      grp.nodeType = 'drawing';
      if (grp.blendMode === BlendMode.PASS_THROUGH) {
        grp.blendMode = BlendMode.NORMAL;
      }
      return true;
    }

    const mergedGrid = new SparseTileGrid(grp.grid.format);
    const childLayers = this._layers.filter((l) => descendantUids.has(l.uid));

    const tileCoords = new Set<string>();
    for (const child of childLayers) {
      for (const [, tile] of child.grid.entries()) {
        tileCoords.add(`${tile.tx},${tile.ty}`);
      }
    }

    const tileScratchBuf = new Uint8ClampedArray(TILE_SIZE * TILE_SIZE * 4);
    for (const key of tileCoords) {
      const [txStr, tyStr] = key.split(',');
      const tx = parseInt(txStr, 10);
      const ty = parseInt(tyStr, 10);
      tileScratchBuf.fill(0);

      for (const child of childLayers) {
        if (!child.visible || child.isGroup()) continue;
        const cTile = child.grid.getTile(tx, ty);
        if (!cTile) continue;
        const cBytes = cTile.view();
        const effOp = this.getRelativeOpacity(child.uid, groupUid);
        if (effOp <= 0.001) continue;

        for (let i = 0; i < TILE_SIZE * TILE_SIZE; i++) {
          const off = i * 4;
          const rawA = cBytes[off + 3];
          if (rawA === 0) continue;
          const srcA = (rawA / 255.0) * effOp;
          const dstA = tileScratchBuf[off + 3] / 255.0;

          LayerStackEngine.blendPixelRgba8Into(
            tileScratchBuf,
            off,
            cBytes[off],
            cBytes[off + 1],
            cBytes[off + 2],
            srcA,
            tileScratchBuf[off],
            tileScratchBuf[off + 1],
            tileScratchBuf[off + 2],
            dstA,
            child.blendMode,
            colorSpace
          );
        }
      }

      let hasAlpha = false;
      for (let i = 3; i < tileScratchBuf.length; i += 4) {
        if (tileScratchBuf[i] > 0) {
          hasAlpha = true;
          break;
        }
      }
      if (hasAlpha) {
        mergedGrid.getOrCreateMutableTile(tx, ty).set(tileScratchBuf);
      }
    }

    grp.nodeType = 'drawing';
    grp.grid = mergedGrid;
    if (grp.blendMode === BlendMode.PASS_THROUGH) {
      grp.blendMode = BlendMode.NORMAL;
    }

    this._layers = this._layers.filter((l) => !descendantUids.has(l.uid));
    if (descendantUids.has(this._activeLayerUid)) {
      this._activeLayerUid = grp.uid;
    }
    return true;
  }

  /** Move within the sibling set; a group always travels with its subtree. */
  public reorderLayer(uid: number, direction: 'up' | 'down'): boolean {
    const layer = this.getLayerByUid(uid);
    if (!layer) return false;
    const siblings = this._layers
      .filter((candidate) => candidate.parentUid === layer.parentUid)
      .map((candidate) => candidate.uid);
    const siblingIndex = siblings.indexOf(uid);
    if (siblingIndex < 0) return false;

    const targetIndex = direction === 'up' ? siblingIndex + 1 : siblingIndex - 1;
    const targetUid = siblings[targetIndex];
    if (targetUid === undefined) return false;

    const currentIndex = this._layers.findIndex((candidate) => candidate.uid === uid);
    const targetLayerIndex = this._layers.findIndex((candidate) => candidate.uid === targetUid);
    if (currentIndex < 0 || targetLayerIndex < 0) return false;

    [this._layers[currentIndex], this._layers[targetLayerIndex]] = [
      this._layers[targetLayerIndex],
      this._layers[currentIndex],
    ];
    this.rebuildHierarchicalOrder();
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
    if (idx < 0) return { merged: false, dirtyRect: null };
    const topLayer = this._layers[idx];
    if (topLayer.isGroup()) return { merged: false, dirtyRect: null };

    const siblings = this._layers.filter(
      (layer) => layer.parentUid === topLayer.parentUid,
    );
    const siblingIndex = siblings.findIndex((layer) => layer.uid === uid);
    if (siblingIndex <= 0) return { merged: false, dirtyRect: null };
    const bottomUid = siblings[siblingIndex - 1].uid;
    const bottomIndex = this._layers.findIndex((layer) => layer.uid === bottomUid);
    if (
      bottomIndex < 0 ||
      this._layers[bottomIndex].isGroup() ||
      bottomIndex + 1 !== idx
    ) {
      return { merged: false, dirtyRect: null };
    }

    const top = this._layers[idx];
    const bottom = this._layers[bottomIndex];

    const canReuseUntouchedBottomCow = bottom.visible && bottom.opacity >= 0.999;
    const nextGrid = canReuseUntouchedBottomCow
      ? bottom.grid.cloneCow()
      : new SparseTileGrid(bottom.grid.format);

    const tileCoordsMap = new Map<number, { tx: number; ty: number }>();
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
      case BlendMode.PASS_THROUGH:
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

    // Fast-path for Normal blend mode (most common pass in digital painting)
    // Eliminates per-pixel function branching and 14-case switch overhead
    if (mode === BlendMode.NORMAL) {
      if (colorSpace === ColorSpaceMode.LINEAR_LIGHT) {
        const sR = ColorEngine.srgb8ToLinear(sR8);
        const sG = ColorEngine.srgb8ToLinear(sG8);
        const sB = ColorEngine.srgb8ToLinear(sB8);

        const dR = ColorEngine.srgb8ToLinear(dR8);
        const dG = ColorEngine.srgb8ToLinear(dG8);
        const dB = ColorEngine.srgb8ToLinear(dB8);

        const effBR = dstA < 0.001 ? sR : dR + (sR - dR) * dstA;
        const effBG = dstA < 0.001 ? sG : dG + (sG - dG) * dstA;
        const effBB = dstA < 0.001 ? sB : dB + (sB - dB) * dstA;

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

        const effBR = dstA < 0.001 ? sR : dR + (sR - dR) * dstA;
        const effBG = dstA < 0.001 ? sG : dG + (sG - dG) * dstA;
        const effBB = dstA < 0.001 ? sB : dB + (sB - dB) * dstA;

        const mixR = (effBR * srcA + dR * dstA * (1.0 - srcA)) * invOutA;
        const mixG = (effBG * srcA + dG * dstA * (1.0 - srcA)) * invOutA;
        const mixB = (effBB * srcA + dB * dstA * (1.0 - srcA)) * invOutA;

        outBuffer[outOff] = clamp(Math.round(mixR * 255), 0, 255);
        outBuffer[outOff + 1] = clamp(Math.round(mixG * 255), 0, 255);
        outBuffer[outOff + 2] = clamp(Math.round(mixB * 255), 0, 255);
        outBuffer[outOff + 3] = clamp(Math.round(outA * 255), 0, 255);
      }
      return;
    }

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

    // GroupBlender: Track active isolated group
    let activeIsolatedGroup: number | null = null;
    let groupScratchBuffer: Uint8ClampedArray | null = null;

    const flushActiveGroup = (activeGrpUid: number) => {
      if (!groupScratchBuffer) return;
      const grpLayer = layers.find((l) => l.uid === activeGrpUid);
      if (!grpLayer) return;
      const gEffOpacity = LayerStackEngine.getEffectiveOpacityFromList(layers, activeGrpUid);
      if (gEffOpacity <= 0.001) return;

      for (let py = regionY0; py <= regionY1; py++) {
        const rowCanvasIdx = py * canvasWidth;
        const rowRegionIdx = (py - regionY0) * regionW;
        for (let px = regionX0; px <= regionX1; px++) {
          const gOff = (rowRegionIdx + (px - regionX0)) * 4;
          const gRawA = groupScratchBuffer[gOff + 3];
          if (gRawA === 0) continue;

          const srcA = (gRawA / 255.0) * gEffOpacity;
          const outOff = (rowCanvasIdx + px) * 4;
          const dstA = outBuffer[outOff + 3] / 255.0;

          if (grpLayer.blendMode === BlendMode.ERASE) {
            const nextA = dstA * (1.0 - srcA);
            outBuffer[outOff + 3] = clamp(Math.round(nextA * 255), 0, 255);
            continue;
          }

          LayerStackEngine.blendPixelRgba8Into(
            outBuffer,
            outOff,
            groupScratchBuffer[gOff],
            groupScratchBuffer[gOff + 1],
            groupScratchBuffer[gOff + 2],
            srcA,
            outBuffer[outOff],
            outBuffer[outOff + 1],
            outBuffer[outOff + 2],
            dstA,
            grpLayer.blendMode,
            colorSpace
          );
        }
      }
    };

    for (let layerIdx = 0; layerIdx < layers.length; layerIdx++) {
      const layer = layers[layerIdx];

      if (layer.isGroup()) {
        if (activeIsolatedGroup === layer.uid) {
          flushActiveGroup(layer.uid);
          activeIsolatedGroup = null;
          if (groupScratchBuffer) groupScratchBuffer.fill(0);
        }
        continue;
      }

      const isoAncestor = LayerStackEngine.getIsolatedGroupAncestorFromList(layers, layer.uid);
      if (isoAncestor !== activeIsolatedGroup) {
        if (activeIsolatedGroup !== null) {
          flushActiveGroup(activeIsolatedGroup);
          if (groupScratchBuffer) groupScratchBuffer.fill(0);
        }
        if (isoAncestor !== null) {
          activeIsolatedGroup = isoAncestor;
          if (!groupScratchBuffer || groupScratchBuffer.length !== regionW * regionH * 4) {
            groupScratchBuffer = new Uint8ClampedArray(regionW * regionH * 4);
          } else {
            groupScratchBuffer.fill(0);
          }
        } else {
          activeIsolatedGroup = null;
        }
      }

      const effectiveVisible = LayerStackEngine.isEffectivelyVisibleFromList(layers, layer.uid);
      const effectiveOpacity = activeIsolatedGroup !== null
        ? LayerStackEngine.getRelativeOpacityFromList(layers, layer.uid, activeIsolatedGroup)
        : LayerStackEngine.getEffectiveOpacityFromList(layers, layer.uid);

      const nextLayerIsClipped =
        anyClippingMask && layerIdx + 1 < layers.length && layers[layerIdx + 1].clippingMask;
      const recordAsClippingBase = !layer.clippingMask && nextLayerIsClipped && baseLayerAlpha !== null;

      if (!layer.clippingMask) {
        if (recordAsClippingBase && baseLayerAlpha) {
          baseLayerAlpha.fill(0);
        }
        clippingBaseVisible = effectiveVisible;
      }

      if (!effectiveVisible) continue;
      if (layer.clippingMask && !clippingBaseVisible) continue;

      const hasScratchOverlay = Boolean(scratchGrid && layer.uid === scratchTargetLayerUid);
      const isInIsolatedGroup = activeIsolatedGroup !== null;

      if (!hasScratchOverlay) {
        if (effectiveOpacity <= 0.001) continue;

        // Direct bounded tile iteration (GroupBlender optimization from legacy C++ engine):
        // Only inspect tiles strictly intersecting the dirty region [regionX0..regionX1, regionY0..regionY1]
        const startTx = Math.max(0, Math.floor(regionX0 / TILE_SIZE));
        const endTx = Math.min(Math.ceil(canvasWidth / TILE_SIZE) - 1, Math.floor(regionX1 / TILE_SIZE));
        const startTy = Math.max(0, Math.floor(regionY0 / TILE_SIZE));
        const endTy = Math.min(Math.ceil(canvasHeight / TILE_SIZE) - 1, Math.floor(regionY1 / TILE_SIZE));

        for (let ty = startTy; ty <= endTy; ty++) {
          for (let tx = startTx; tx <= endTx; tx++) {
            const tile = layer.grid.getTile(tx, ty);
            if (!tile) continue;

            const tileOriginX = tx * TILE_SIZE;
            const tileOriginY = ty * TILE_SIZE;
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

              let srcA = (rawSrcA / 255.0) * effectiveOpacity;
              if (layer.clippingMask && baseLayerAlpha) {
                srcA *= baseLayerAlpha[regionIdx] / 255.0;
                if (srcA <= 0.001) continue;
              }

              if (isInIsolatedGroup && groupScratchBuffer) {
                const targetOff = regionIdx * 4;
                const dstA = groupScratchBuffer[targetOff + 3] / 255.0;

                if (layer.blendMode === BlendMode.ERASE) {
                  const nextA = dstA * (1.0 - srcA);
                  groupScratchBuffer[targetOff + 3] = clamp(Math.round(nextA * 255), 0, 255);
                  continue;
                }

                LayerStackEngine.blendPixelRgba8Into(
                  groupScratchBuffer,
                  targetOff,
                  tileBytes[tOff],
                  tileBytes[tOff + 1],
                  tileBytes[tOff + 2],
                  srcA,
                  groupScratchBuffer[targetOff],
                  groupScratchBuffer[targetOff + 1],
                  groupScratchBuffer[targetOff + 2],
                  dstA,
                  layer.blendMode,
                  colorSpace
                );
              } else {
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
                if (uA === 0 || effectiveOpacity <= 0.001) continue;

                let srcA = (uA / 255.0) * effectiveOpacity;
                if (layer.clippingMask && baseLayerAlpha) {
                  srcA *= baseLayerAlpha[regionIdx] / 255.0;
                  if (srcA <= 0.001) continue;
                }

                if (isInIsolatedGroup && groupScratchBuffer) {
                  const targetOff = regionIdx * 4;
                  const dstA = groupScratchBuffer[targetOff + 3] / 255.0;

                  if (layer.blendMode === BlendMode.ERASE) {
                    const nextA = dstA * (1.0 - srcA);
                    groupScratchBuffer[targetOff + 3] = clamp(Math.round(nextA * 255), 0, 255);
                    continue;
                  }

                  LayerStackEngine.blendPixelRgba8Into(
                    groupScratchBuffer,
                    targetOff,
                    uR,
                    uG,
                    uB,
                    srcA,
                    groupScratchBuffer[targetOff],
                    groupScratchBuffer[targetOff + 1],
                    groupScratchBuffer[targetOff + 2],
                    dstA,
                    layer.blendMode,
                    colorSpace
                  );
                } else {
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

    if (activeIsolatedGroup !== null) {
      flushActiveGroup(activeIsolatedGroup);
    }
  }
}
