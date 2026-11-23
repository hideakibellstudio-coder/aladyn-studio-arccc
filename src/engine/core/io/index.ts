/**
 * ARCcC Pillar 1 - Core Level 11: IO Engine
 * Law 13: The file belongs to the artist. Open, versioned, migratable .lumen format
 * with embedded ICC profile, document metadata, paper texture, and sparse tile payloads.
 */

import {
  BlendMode,
  ColorRGBA,
  ColorSpaceMode,
  ICCProfileId,
  PixelFormat,
} from '../../utils';
import { SparseTileGrid } from '../canvas';
import { RasterLayerNode } from '../layer';

export const LUMEN_FORMAT_VERSION = '1.1.0';

export interface SerializedTilePayload {
  readonly tx: number;
  readonly ty: number;
  readonly base64Rgba: string;
}

export interface SerializedLayerPayload {
  readonly uid: number;
  readonly name: string;
  readonly visible: boolean;
  readonly locked: boolean;
  readonly alphaLock: boolean;
  readonly clippingMask: boolean;
  readonly opacity: number;
  readonly blendMode: BlendMode;
  readonly tiles: SerializedTilePayload[];
}

export interface LumenDocumentPackage {
  readonly format: 'LUMENIA_OPEN_DOCUMENT';
  readonly version: string;
  readonly documentName?: string;
  readonly dpi?: number;
  readonly width: number;
  readonly height: number;
  readonly pixelFormat: PixelFormat;
  readonly colorSpace: ColorSpaceMode;
  readonly iccProfile: ICCProfileId;
  readonly paperColor: ColorRGBA;
  readonly paperVisible: boolean;
  readonly paperTextureId?: string;
  readonly paperTextureStrength?: number;
  readonly activeLayerUid: number;
  readonly layers: SerializedLayerPayload[];
}

function uint8ToBase64(bytes: Uint8Array): string {
  let binary = '';
  for (let i = 0; i < bytes.byteLength; i++) {
    binary += String.fromCharCode(bytes[i]);
  }
  if (typeof btoa === 'function') {
    return btoa(binary);
  }
  return Buffer.from(bytes).toString('base64');
}

function base64ToUint8(base64: string): Uint8Array {
  if (typeof atob === 'function') {
    const binary = atob(base64);
    const out = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i++) {
      out[i] = binary.charCodeAt(i);
    }
    return out;
  }
  return new Uint8Array(Buffer.from(base64, 'base64'));
}

export class IoEngine {
  /**
   * Serializes the document and sparse tile stack into an open .lumen JSON package (Law 13).
   */
  public static serializeDocument(params: {
    documentName?: string;
    dpi?: number;
    width: number;
    height: number;
    pixelFormat: PixelFormat;
    colorSpace: ColorSpaceMode;
    iccProfile: ICCProfileId;
    paperColor: ColorRGBA;
    paperVisible: boolean;
    paperTextureId?: string;
    paperTextureStrength?: number;
    activeLayerUid: number;
    layers: readonly RasterLayerNode[];
  }): string {
    const serializedLayers: SerializedLayerPayload[] = params.layers.map((layer) => {
      const tiles: SerializedTilePayload[] = [];
      for (const [, tile] of layer.grid.entries()) {
        if (!tile.isCompletelyTransparent()) {
          tiles.push({
            tx: tile.tx,
            ty: tile.ty,
            base64Rgba: uint8ToBase64(tile.view()),
          });
        }
      }
      return {
        uid: layer.uid,
        name: layer.name,
        visible: layer.visible,
        locked: layer.locked,
        alphaLock: layer.alphaLock,
        clippingMask: layer.clippingMask,
        opacity: layer.opacity,
        blendMode: layer.blendMode,
        tiles,
      };
    });

    const pkg: LumenDocumentPackage = {
      format: 'LUMENIA_OPEN_DOCUMENT',
      version: LUMEN_FORMAT_VERSION,
      documentName: params.documentName ?? 'Artwork',
      dpi: params.dpi ?? 300,
      width: params.width,
      height: params.height,
      pixelFormat: params.pixelFormat,
      colorSpace: params.colorSpace,
      iccProfile: params.iccProfile,
      paperColor: params.paperColor,
      paperVisible: params.paperVisible,
      paperTextureId: params.paperTextureId ?? 'none',
      paperTextureStrength: params.paperTextureStrength ?? 0,
      activeLayerUid: params.activeLayerUid,
      layers: serializedLayers,
    };

    return JSON.stringify(pkg, null, 2);
  }

  /**
   * Deserializes and validates a .lumen JSON package atomically (Law 8).
   */
  public static deserializeDocument(jsonString: string): {
    documentName: string;
    dpi: number;
    width: number;
    height: number;
    pixelFormat: PixelFormat;
    colorSpace: ColorSpaceMode;
    iccProfile: ICCProfileId;
    paperColor: ColorRGBA;
    paperVisible: boolean;
    paperTextureId: string;
    paperTextureStrength: number;
    activeLayerUid: number;
    layers: RasterLayerNode[];
  } {
    const pkg = JSON.parse(jsonString) as LumenDocumentPackage;
    if (pkg.format !== 'LUMENIA_OPEN_DOCUMENT' || !Array.isArray(pkg.layers) || pkg.layers.length === 0) {
      throw new Error('Invalid .lumen document package');
    }

    const layers: RasterLayerNode[] = pkg.layers.map((l) => {
      const grid = new SparseTileGrid(pkg.pixelFormat);
      for (const t of l.tiles) {
        const bytes = base64ToUint8(t.base64Rgba);
        grid.setTileDirect(t.tx, t.ty, bytes);
      }
      const node = new RasterLayerNode(l.uid, l.name, pkg.pixelFormat, grid);
      node.visible = Boolean(l.visible);
      node.locked = Boolean(l.locked);
      node.alphaLock = Boolean(l.alphaLock);
      node.clippingMask = Boolean(l.clippingMask);
      node.opacity = l.opacity;
      node.blendMode = l.blendMode;
      return node;
    });

    return {
      documentName: pkg.documentName ?? 'Artwork',
      dpi: pkg.dpi ?? 300,
      width: pkg.width,
      height: pkg.height,
      pixelFormat: pkg.pixelFormat,
      colorSpace: pkg.colorSpace,
      iccProfile: pkg.iccProfile,
      paperColor: pkg.paperColor,
      paperVisible: pkg.paperVisible,
      paperTextureId: pkg.paperTextureId ?? 'none',
      paperTextureStrength: pkg.paperTextureStrength ?? 0,
      activeLayerUid: pkg.activeLayerUid,
      layers,
    };
  }
}
