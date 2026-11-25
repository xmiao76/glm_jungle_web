// Writes RGBA8 frames as PNG files, for the release evidence. Node only.
import { mkdir, writeFile } from "node:fs/promises";
import { dirname } from "node:path";
import { deflateSync } from "node:zlib";

const CRC_TABLE = new Uint32Array(256).map((_, index) => {
  let crc = index;
  for (let bit = 0; bit < 8; bit += 1) crc = crc & 1 ? 0xedb88320 ^ (crc >>> 1) : crc >>> 1;
  return crc >>> 0;
});

function crc32(bytes) {
  let crc = -1;
  for (const byte of bytes) crc = CRC_TABLE[(crc ^ byte) & 0xff] ^ (crc >>> 8);
  return (crc ^ -1) >>> 0;
}

function chunk(out, type, data) {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const kind = Buffer.from(type, "ascii");
  const checksum = Buffer.alloc(4);
  checksum.writeUInt32BE(crc32(Buffer.concat([kind, data])));
  out.push(length, kind, data, checksum);
}

/**
 * Encodes an RGBA8 canvas as a PNG file.
 *
 * @param {number} width
 * @param {number} height
 * @param {Uint8Array} rgba top row first, four bytes per pixel
 * @returns {Buffer}
 */
export function encodePng(width, height, rgba) {
  if (rgba.length !== width * height * 4) {
    throw new Error(`a ${width} by ${height} RGBA frame has ${width * height * 4} bytes, got ${rgba.length}`);
  }
  const stride = width * 4;
  // Every scanline is prefixed with filter type 0 (none).
  const raw = Buffer.alloc((stride + 1) * height);
  for (let row = 0; row < height; row += 1) {
    Buffer.from(rgba.buffer, rgba.byteOffset + row * stride, stride).copy(raw, row * (stride + 1) + 1);
  }
  const out = [Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])];
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 8; // bit depth
  header[9] = 6; // colour type: RGBA
  chunk(out, "IHDR", header);
  chunk(out, "IDAT", deflateSync(raw));
  chunk(out, "IEND", Buffer.alloc(0));
  return Buffer.concat(out);
}

/**
 * Writes a frame as a PNG file, creating its directory.
 *
 * @param {string} path
 * @param {number} width
 * @param {number} height
 * @param {Uint8Array} rgba
 */
export async function writePng(path, width, height, rgba) {
  await mkdir(dirname(path), { recursive: true });
  await writeFile(path, encodePng(width, height, rgba));
}
