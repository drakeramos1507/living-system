// Generates the application icon without external tooling.
// 64x64 pixel-art "monitor" mark, emitted as PNG and ICO (PNG-compressed entry).
import { deflateSync } from "node:zlib";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const icons = join(root, "src-tauri", "icons");
mkdirSync(icons, { recursive: true });

const SIZE = 64;
const px = new Uint8Array(SIZE * SIZE * 4);

const palette = {
  bg: [5, 7, 12, 255],
  frame: [255, 46, 136, 255],
  screen: [8, 20, 30, 255],
  cyan: [53, 240, 255, 255],
  green: [89, 255, 122, 255],
  yellow: [255, 225, 77, 255],
  dim: [29, 48, 72, 255],
};

function set(x, y, color) {
  if (x < 0 || y < 0 || x >= SIZE || y >= SIZE) return;
  const index = (y * SIZE + x) * 4;
  px[index] = color[0];
  px[index + 1] = color[1];
  px[index + 2] = color[2];
  px[index + 3] = color[3];
}

function rect(x, y, w, h, color) {
  for (let yy = y; yy < y + h; yy += 1) {
    for (let xx = x; xx < x + w; xx += 1) set(xx, yy, color);
  }
}

rect(0, 0, SIZE, SIZE, palette.bg);
// Monitor frame
rect(8, 10, 48, 34, palette.frame);
rect(11, 13, 42, 28, palette.screen);
// Screen contents: a minimal "living system" graph
rect(15, 18, 6, 6, palette.cyan);
rect(27, 24, 6, 6, palette.green);
rect(39, 17, 6, 6, palette.magenta ?? palette.yellow);
rect(15, 31, 30, 2, palette.dim);
rect(31, 22, 2, 9, palette.dim);
rect(21, 27, 6, 2, palette.dim);
rect(33, 25, 6, 2, palette.dim);
rect(15, 36, 8, 2, palette.yellow);
rect(25, 36, 16, 2, palette.cyan);
// Stand
rect(27, 44, 10, 6, palette.frame);
rect(20, 50, 24, 4, palette.frame);
rect(17, 56, 30, 3, palette.dim);

function crc32(buffer) {
  let crc = 0xffffffff;
  for (const byte of buffer) {
    crc ^= byte;
    for (let bit = 0; bit < 8; bit += 1) {
      crc = (crc >>> 1) ^ (0xedb88320 & -(crc & 1));
    }
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length, 0);
  const typeBuffer = Buffer.from(type, "ascii");
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([typeBuffer, data])), 0);
  return Buffer.concat([length, typeBuffer, data, crc]);
}

const signature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const ihdr = Buffer.alloc(13);
ihdr.writeUInt32BE(SIZE, 0);
ihdr.writeUInt32BE(SIZE, 4);
ihdr[8] = 8;
ihdr[9] = 6;
const raw = Buffer.alloc((SIZE * 4 + 1) * SIZE);
for (let y = 0; y < SIZE; y += 1) {
  raw[y * (SIZE * 4 + 1)] = 0;
  Buffer.from(px.buffer, y * SIZE * 4, SIZE * 4).copy(raw, y * (SIZE * 4 + 1) + 1);
}
const png = Buffer.concat([
  signature,
  chunk("IHDR", ihdr),
  chunk("IDAT", deflateSync(raw, { level: 9 })),
  chunk("IEND", Buffer.alloc(0)),
]);
writeFileSync(join(icons, "icon.png"), png);

const header = Buffer.alloc(6);
header.writeUInt16LE(0, 0);
header.writeUInt16LE(1, 2);
header.writeUInt16LE(1, 4);
const entry = Buffer.alloc(16);
entry[0] = SIZE;
entry[1] = SIZE;
entry[2] = 0;
entry[3] = 0;
entry.writeUInt16LE(1, 4);
entry.writeUInt16LE(32, 6);
entry.writeUInt32LE(png.length, 8);
entry.writeUInt32LE(22, 12);
writeFileSync(join(icons, "icon.ico"), Buffer.concat([header, entry, png]));

console.log(`icons written: ${png.length} bytes png`);
