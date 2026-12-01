import { deflateSync } from 'node:zlib';
import { mkdirSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';

const OUT_DIR = resolve('src-tauri/icons');
mkdirSync(OUT_DIR, { recursive: true });

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c ^= buf[i];
    for (let k = 0; k < 8; k++) {
      c = (c >>> 1) ^ (c & 1 ? 0xedb88320 : 0);
    }
  }
  return (c ^ 0xffffffff) >>> 0;
}

function pngChunk(type, data) {
  const typeBuf = Buffer.from(type, 'ascii');
  const lenBuf = Buffer.alloc(4);
  lenBuf.writeUInt32BE(data.length, 0);
  const crcInput = Buffer.concat([typeBuf, data]);
  const crcBuf = Buffer.alloc(4);
  crcBuf.writeUInt32BE(crc32(crcInput), 0);
  return Buffer.concat([lenBuf, typeBuf, data, crcBuf]);
}

function encodePng(width, height, rgba) {
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;

  const stride = width * 4;
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y++) {
    raw[y * (stride + 1)] = 0;
    rgba.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
  }
  const idat = deflateSync(raw, { level: 9 });
  return Buffer.concat([
    sig,
    pngChunk('IHDR', ihdr),
    pngChunk('IDAT', idat),
    pngChunk('IEND', Buffer.alloc(0)),
  ]);
}

function drawIcon(size) {
  const rgba = Buffer.alloc(size * size * 4);
  const cx = (size - 1) / 2;
  const cy = (size - 1) / 2;
  const r = size * 0.44;
  const corner = size * 0.22;

  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const dx = Math.abs(x - cx) - (r - corner);
      const dy = Math.abs(y - cy) - (r - corner);
      const dist =
        Math.hypot(Math.max(dx, 0), Math.max(dy, 0)) + Math.min(Math.max(dx, dy), 0) - corner;

      const idx = (y * size + x) * 4;
      if (dist > 0.75) {
        continue;
      }

      const alpha = Math.max(0, Math.min(1, 0.75 - dist));
      const nx = (x - cx) / size;
      const ny = (y - cy) / size;

      // Deep slate-blue diagonal gradient background
      const t = (x + y) / (2 * size);
      let red = Math.round(14 + t * 18);
      let green = Math.round(28 + t * 48);
      let blue = Math.round(58 + t * 72);

      // Subtle inner cyan ring
      const ringDist = Math.abs(Math.hypot(nx, ny) - 0.31);
      if (ringDist < 0.032) {
        const blend = 1 - ringDist / 0.032;
        red = Math.round(red * (1 - blend) + 56 * blend);
        green = Math.round(green * (1 - blend) + 189 * blend);
        blue = Math.round(blue * (1 - blend) + 248 * blend);
      }

      // Crisp electric lightning bolt in center
      const inUpperBolt =
        ny >= -0.22 && ny <= 0.02 && nx >= -0.02 - (ny + 0.22) * 0.48 && nx <= 0.09 - (ny + 0.22) * 0.12;
      const inLowerBolt =
        ny >= -0.02 && ny <= 0.23 && nx >= -0.09 - (ny - 0.23) * 0.12 && nx <= 0.02 - (ny - 0.23) * 0.48;
      if (inUpperBolt || inLowerBolt) {
        red = 125;
        green = 235;
        blue = 255;
      }

      rgba[idx] = red;
      rgba[idx + 1] = green;
      rgba[idx + 2] = blue;
      rgba[idx + 3] = Math.round(alpha * 255);
    }
  }
  return encodePng(size, size, rgba);
}

function encodeIco(pngEntries) {
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0); // reserved
  header.writeUInt16LE(1, 2); // type 1 = ICO
  header.writeUInt16LE(pngEntries.length, 4);

  const dirEntries = [];
  let offset = 6 + pngEntries.length * 16;

  for (const { size, data } of pngEntries) {
    const entry = Buffer.alloc(16);
    entry[0] = size >= 256 ? 0 : size;
    entry[1] = size >= 256 ? 0 : size;
    entry[2] = 0; // palette
    entry[3] = 0; // reserved
    entry.writeUInt16LE(1, 4); // planes
    entry.writeUInt16LE(32, 6); // bpp
    entry.writeUInt32LE(data.length, 8);
    entry.writeUInt32LE(offset, 12);
    dirEntries.push(entry);
    offset += data.length;
  }

  return Buffer.concat([header, ...dirEntries, ...pngEntries.map((e) => e.data)]);
}

const png32 = drawIcon(32);
const png128 = drawIcon(128);
const png256 = drawIcon(256);

writeFileSync(resolve(OUT_DIR, '32x32.png'), png32);
writeFileSync(resolve(OUT_DIR, '128x128.png'), png128);
writeFileSync(resolve(OUT_DIR, '128x128@2x.png'), png256);
writeFileSync(
  resolve(OUT_DIR, 'icon.ico'),
  encodeIco([
    { size: 32, data: png32 },
    { size: 128, data: png128 },
    { size: 256, data: png256 },
  ]),
);

console.log('Generated Tauri icons in src-tauri/icons');
