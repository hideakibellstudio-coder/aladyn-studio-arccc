/**
 * ARCcC Pillar 1 - Engine Infrastructure
 * Copy-on-Write (COW) shared pixel buffers and runtime telemetry counters.
 * Law 6: Measure before claiming. Law 12: Memory proportional to what was painted.
 */

export class CowBuffer {
  private _data: Uint8Array;
  private _refCount: { count: number };

  constructor(byteLengthOrSource: number | Uint8Array, refCountObj?: { count: number }) {
    if (typeof byteLengthOrSource === 'number') {
      this._data = new Uint8Array(byteLengthOrSource);
      this._refCount = { count: 1 };
    } else {
      this._data = byteLengthOrSource;
      this._refCount = refCountObj ?? { count: 1 };
    }
  }

  /**
   * Creates a lightweight Copy-on-Write clone sharing the underlying pixel memory.
   */
  public cloneCow(): CowBuffer {
    this._refCount.count += 1;
    return new CowBuffer(this._data, this._refCount);
  }

  /**
   * Read-only view of the buffer without duplicating memory.
   */
  public view(): Uint8Array {
    return this._data;
  }

  /**
   * Ensures exclusive ownership before mutating pixels (Manifesto Section 6: ensureUnique).
   */
  public ensureUnique(): Uint8Array {
    if (this._refCount.count > 1) {
      this._refCount.count -= 1;
      const copy = new Uint8Array(this._data.length);
      copy.set(this._data);
      this._data = copy;
      this._refCount = { count: 1 };
      EngineTelemetryCollector.recordCowDetachment();
    }
    return this._data;
  }

  public get refCount(): number {
    return this._refCount.count;
  }

  public get byteLength(): number {
    return this._data.byteLength;
  }

  public release(): void {
    if (this._refCount.count > 1) {
      this._refCount.count -= 1;
    }
  }
}

export interface EngineTelemetrySnapshot {
  readonly totalStrokes: number;
  readonly totalDabs: number;
  readonly lastStrokeMs: number;
  readonly avgMsPerDab: number;
  readonly lastCompositingMs: number;
  readonly cowDetachments: number;
  readonly activeTilesCount: number;
  readonly allocatedMemoryKiB: number;
  readonly canvasPixelHash: string;
}

export class EngineTelemetryCollector {
  private static _totalStrokes = 0;
  private static _totalDabs = 0;
  private static _lastStrokeMs = 0;
  private static _avgMsPerDab = 0;
  private static _lastCompositingMs = 0;
  private static _cowDetachments = 0;
  private static _activeTilesCount = 0;
  private static _allocatedMemoryKiB = 0;
  private static _canvasPixelHash = '00000000';

  public static recordStroke(dabsCount: number, durationMs: number): void {
    this._totalStrokes += 1;
    this._totalDabs += dabsCount;
    this._lastStrokeMs = Number(durationMs.toFixed(6));
    this._avgMsPerDab = dabsCount > 0 ? Number((durationMs / dabsCount).toFixed(6)) : 0;
  }

  public static recordCompositing(durationMs: number, hash: string): void {
    this._lastCompositingMs = Number(durationMs.toFixed(6));
    this._canvasPixelHash = hash;
  }

  public static recordCowDetachment(): void {
    this._cowDetachments += 1;
  }

  public static updateTileMemory(activeTiles: number, bytesAllocated: number): void {
    this._activeTilesCount = activeTiles;
    this._allocatedMemoryKiB = Number((bytesAllocated / 1024).toFixed(1));
  }

  public static snapshot(): EngineTelemetrySnapshot {
    return {
      totalStrokes: this._totalStrokes,
      totalDabs: this._totalDabs,
      lastStrokeMs: this._lastStrokeMs,
      avgMsPerDab: this._avgMsPerDab,
      lastCompositingMs: this._lastCompositingMs,
      cowDetachments: this._cowDetachments,
      activeTilesCount: this._activeTilesCount,
      allocatedMemoryKiB: this._allocatedMemoryKiB,
      canvasPixelHash: this._canvasPixelHash,
    };
  }

  public static reset(): void {
    this._totalStrokes = 0;
    this._totalDabs = 0;
    this._lastStrokeMs = 0;
    this._avgMsPerDab = 0;
    this._lastCompositingMs = 0;
    this._cowDetachments = 0;
  }
}
