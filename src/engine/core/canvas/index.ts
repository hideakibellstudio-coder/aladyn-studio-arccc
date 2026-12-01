/**
 * ARCcC Pillar 1 - Core Level 5: Tile Engine & Sparse Canvas
 * Manifesto Section 6:
 * - [LAW] Never store a layer as a contiguous bitmap of the document size. Store a sparse grid of tiles.
 * - Reference Tile Size: 128x128 pixels (64 KiB in RGBA8).
 * - Absent tile = transparent. Allocated only on first non-transparent pixel.
 * - Copy-on-Write (ensureUnique) for zero-copy snapshots and history.
 */

import { ColorRGBA, PixelFormat, Rect, clamp, unionRect } from '../../utils';
import { TILE_SIZE } from '../../utils/tile-constants';
export { TILE_SIZE } from '../../utils/tile-constants';
import { CowBuffer } from '../../infrastructure';

export const TILE_PIXEL_COUNT = TILE_SIZE * TILE_SIZE;
export const TILE_BYTE_SIZE_RGBA8 = TILE_PIXEL_COUNT * 4; // 65,536 bytes (64 KiB)

export interface TileCoord {
  readonly tx: number;
  readonly ty: number;
  readonly key: string;
  readonly bounds: Rect;
  readonly refCount: number;
}

export class SparseTile {
  public readonly tx: number;
  public readonly ty: number;
  private _buffer: CowBuffer;

  constructor(tx: number, ty: number, buffer?: CowBuffer) {
    this.tx = tx;
    this.ty = ty;
    this._buffer = buffer ?? new CowBuffer(TILE_BYTE_SIZE_RGBA8);
  }

  public cloneCow(): SparseTile {
    return new SparseTile(this.tx, this.ty, this._buffer.cloneCow());
  }

  public view(): Uint8Array {
    return this._buffer.view();
  }

  public ensureUnique(): Uint8Array {
    return this._buffer.ensureUnique();
  }

  public get refCount(): number {
    return this._buffer.refCount;
  }

  public get byteLength(): number {
    return this._buffer.byteLength;
  }

  /**
   * Checks if all pixels in this 128x128 tile have alpha === 0 so empty tiles can be pruned.
   */
  public isCompletelyTransparent(): boolean {
    const data = this._buffer.view();
    for (let i = 3; i < data.length; i += 4) {
      if (data[i] !== 0) {
        return false;
      }
    }
    return true;
  }
}

export class SparseTileGrid {
  public readonly format: PixelFormat;
  private _tiles: Map<number, SparseTile>;
  private _damageRect: Rect | null = null;
  private _lastTx: number = -999999;
  private _lastTy: number = -999999;
  private _lastTile: SparseTile | undefined = undefined;

  constructor(format: PixelFormat = PixelFormat.RGBA8, tiles?: Map<number, SparseTile>) {
    this.format = format;
    this._tiles = tiles ?? new Map<number, SparseTile>();
  }

  /**
   * Fast integer 32-bit key to eliminate 100% of heap string allocations during lookup/indexing.
   * Supports coordinates in the range [-32768..32767], which exceeds any digital painting document size.
   */
  public static tileKey(tx: number, ty: number): number {
    return (((tx + 32768) & 0xffff) << 16) | ((ty + 32768) & 0xffff);
  }

  public static pixelToTileCoord(px: number, py: number): { tx: number; ty: number; lx: number; ly: number } {
    const tx = Math.floor(px / TILE_SIZE);
    const ty = Math.floor(py / TILE_SIZE);
    const lx = ((px % TILE_SIZE) + TILE_SIZE) % TILE_SIZE;
    const ly = ((py % TILE_SIZE) + TILE_SIZE) % TILE_SIZE;
    return { tx, ty, lx, ly };
  }

  /**
   * Creates a Copy-on-Write snapshot of the entire sparse tile grid in O(active_tiles) time.
   */
  public cloneCow(): SparseTileGrid {
    const clonedMap = new Map<number, SparseTile>();
    for (const [key, tile] of this._tiles.entries()) {
      clonedMap.set(key, tile.cloneCow());
    }
    return new SparseTileGrid(this.format, clonedMap);
  }

  public getTile(tx: number, ty: number): SparseTile | undefined {
    if (tx === this._lastTx && ty === this._lastTy && this._lastTile) {
      return this._lastTile;
    }
    const tile = this._tiles.get(SparseTileGrid.tileKey(tx, ty));
    this._lastTx = tx;
    this._lastTy = ty;
    this._lastTile = tile;
    return tile;
  }

  public getOrCreateMutableTile(tx: number, ty: number): Uint8Array {
    let tile: SparseTile | undefined;
    if (tx === this._lastTx && ty === this._lastTy && this._lastTile) {
      tile = this._lastTile;
    } else {
      const key = SparseTileGrid.tileKey(tx, ty);
      tile = this._tiles.get(key);
      if (!tile) {
        tile = new SparseTile(tx, ty);
        this._tiles.set(key, tile);
      }
      this._lastTx = tx;
      this._lastTy = ty;
      this._lastTile = tile;
    }
    return tile.ensureUnique();
  }

  public readPixel(px: number, py: number): ColorRGBA {
    const ix = Math.floor(px);
    const iy = Math.floor(py);
    const { tx, ty, lx, ly } = SparseTileGrid.pixelToTileCoord(ix, iy);
    const tile = this._tiles.get(SparseTileGrid.tileKey(tx, ty));
    if (!tile) {
      return { r: 0, g: 0, b: 0, a: 0 };
    }
    const data = tile.view();
    const offset = (ly * TILE_SIZE + lx) * 4;
    return {
      r: data[offset],
      g: data[offset + 1],
      b: data[offset + 2],
      a: data[offset + 3],
    };
  }

  public writePixel(px: number, py: number, color: ColorRGBA): void {
    const ix = Math.floor(px);
    const iy = Math.floor(py);
    const { tx, ty, lx, ly } = SparseTileGrid.pixelToTileCoord(ix, iy);
    const key = SparseTileGrid.tileKey(tx, ty);
    if (color.a === 0 && !this._tiles.has(key)) {
      return; // Law 12: Never allocate a tile to write transparent zero
    }
    const data = this.getOrCreateMutableTile(tx, ty);
    const offset = (ly * TILE_SIZE + lx) * 4;
    data[offset] = clamp(color.r, 0, 255);
    data[offset + 1] = clamp(color.g, 0, 255);
    data[offset + 2] = clamp(color.b, 0, 255);
    data[offset + 3] = clamp(color.a, 0, 255);
    this.recordDamage({ x: ix, y: iy, width: 1, height: 1 });
  }

  public clear(): void {
    this._tiles.clear();
    this._lastTx = -999999;
    this._lastTy = -999999;
    this._lastTile = undefined;
  }

  public pruneEmptyTiles(): number {
    let pruned = 0;
    for (const [key, tile] of this._tiles.entries()) {
      if (tile.isCompletelyTransparent()) {
        this._tiles.delete(key);
        pruned++;
      }
    }
    if (pruned > 0) {
      this._lastTx = -999999;
      this._lastTy = -999999;
      this._lastTile = undefined;
    }
    return pruned;
  }

  public recordDamage(rect: Rect): void {
    this._damageRect = unionRect(this._damageRect, rect);
  }

  public consumeDamage(): Rect | null {
    const d = this._damageRect;
    this._damageRect = null;
    return d;
  }

  public get activeTileCount(): number {
    return this._tiles.size;
  }

  public get allocatedBytes(): number {
    return this._tiles.size * TILE_BYTE_SIZE_RGBA8;
  }

  public listTileCoords(): TileCoord[] {
    const coords: TileCoord[] = [];
    for (const [, tile] of this._tiles.entries()) {
      coords.push({
        tx: tile.tx,
        ty: tile.ty,
        key: `T(${tile.tx},${tile.ty})`,
        bounds: {
          x: tile.tx * TILE_SIZE,
          y: tile.ty * TILE_SIZE,
          width: TILE_SIZE,
          height: TILE_SIZE,
        },
        refCount: tile.refCount,
      });
    }
    return coords;
  }

  public entries(): IterableIterator<[number, SparseTile]> {
    return this._tiles.entries();
  }

  public setTileDirect(tx: number, ty: number, rawBytes: Uint8Array): void {
    const buf = new CowBuffer(new Uint8Array(rawBytes));
    const tile = new SparseTile(tx, ty, buf);
    this._tiles.set(SparseTileGrid.tileKey(tx, ty), tile);
    this._lastTx = tx;
    this._lastTy = ty;
    this._lastTile = tile;
  }
}
