import { createHash } from 'node:crypto';
import { writeFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { deflateSync } from 'node:zlib';

const directory = dirname(fileURLToPath(import.meta.url));

const crcTable = new Uint32Array(256);
for (let n = 0; n < 256; n++) {
  let c = n;
  for (let k = 0; k < 8; k++) {
    c = (c & 1) ? (0xedb88320 ^ (c >>> 1)) : (c >>> 1);
  }
  crcTable[n] = c >>> 0;
}

function crc32(buffer: Buffer): number {
  let crc = 0xffffffff;
  for (const byte of buffer) {
    crc = (crc >>> 8) ^ crcTable[(crc ^ byte) & 0xff];
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function pngChunk(type: string, data: Buffer): Buffer {
  const typeBuffer = Buffer.from(type, 'ascii');
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length, 0);
  const crcInput = Buffer.concat([typeBuffer, data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(crcInput), 0);
  return Buffer.concat([length, typeBuffer, data, crc]);
}

export function writeRgbaPngArtifacts(
  runtimeName: string,
  rgba: Uint8Array,
  width: number,
  height: number
) {
  const expectedLength = width * height * 4;
  if (rgba.byteLength !== expectedLength) {
    throw new Error(
      `Invalid RGBA buffer length for ${runtimeName}: expected ${expectedLength}, got ${rgba.byteLength}`
    );
  }

  const rawPath = join(directory, `${runtimeName}-golden.rgba`);
  const pngPath = join(directory, `${runtimeName}-golden.png`);
  const rgbaBytes = Buffer.from(rgba);

  const scanlineLength = width * 4 + 1;
  const scanlines = Buffer.alloc(scanlineLength * height);
  for (let y = 0; y < height; y++) {
    const targetOffset = y * scanlineLength;
    scanlines[targetOffset] = 0;
    const sourceStart = y * width * 4;
    rgbaBytes.copy(scanlines, targetOffset + 1, sourceStart, sourceStart + width * 4);
  }

  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  ihdr[10] = 0; // compression
  ihdr[11] = 0; // filter
  ihdr[12] = 0; // no interlace

  const png = Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    pngChunk('IHDR', ihdr),
    pngChunk('IDAT', deflateSync(scanlines, { level: 9 })),
    pngChunk('IEND', Buffer.alloc(0)),
  ]);

  writeFileSync(rawPath, rgbaBytes);
  writeFileSync(pngPath, png);

  return {
    width,
    height,
    bytesRgba: rgbaBytes.byteLength,
    bytesPng: png.byteLength,
    rgbaFile: `${runtimeName}-golden.rgba`,
    pngFile: `${runtimeName}-golden.png`,
    rgbaSha256: createHash('sha256').update(rgbaBytes).digest('hex'),
    pngSha256: createHash('sha256').update(png).digest('hex'),
  };
}
