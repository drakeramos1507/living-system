// Generates the application icon set without external tooling.
// The "monitor" mark is drawn on a 64-unit grid and rendered at every size
// Windows commonly requests, then packed into a multi-resolution ICO.
import { deflateSync } from "node:zlib";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const icons = join(root, "src-tauri", "icons");
mkdirSync(icons, { recursive: true });

const palette = {
  bg: [5, 7, 12, 255],
  frame: [255, 46, 136, 255],
  screen: [8, 20, 30, 255],
  cyan: [53, 240, 255, 255],
  green: [89, 255, 122, 255],
  yellow: [255, 225, 77, 255],
  dim: [29, 48, 72, 255],
};

// Draw the 64-unit artwork at an arbitrary square size.
function render(size) {
  const px = new Uint8Array(size * size * 4);
  const unit = size / 64;

  const set = (x, y, color) => {
    if (x < 0 || y < 0 || x >= size || y >= size) return;
    const index = (y * size + x) * 4;
    px[index] = color[0];
    px[index + 1] = color[1];
    px[index + 2] = color[2];
    px[index + 3] = color[3];
  };

  // Coordinates and dimensions are expressed in the 64-unit design grid.
  const rect = (x, y, w, h, color) => {
    const x0 = Math.round(x * unit);
    const y0 = Math.round(y * unit);
    const x1 = Math.max(x0 + 1, Math.round((x + w) * unit));
    const y1 = Math.max(y0 + 1, Math.round((y + h) * unit));
    for (let yy = y0; yy < y1; yy += 1) {
      for (let xx = x0; xx < x1; xx += 1) set(xx, yy, color);
    }
  };

  rect(0, 0, 64, 64, palette.bg);
  // Monitor frame and screen.
  rect(8, 10, 48, 34, palette.frame);
  rect(11, 13, 42, 28, palette.screen);
  // A minimal live-system graph.
  rect(15, 18, 6, 6, palette.cyan);
  rect(27, 24, 6, 6, palette.green);
  rect(39, 17, 6, 6, palette.yellow);
  rect(15, 31, 30, 2, palette.dim);
  rect(31, 22, 2, 9, palette.dim);
  rect(21, 27, 6, 2, palette.dim);
  rect(33, 25, 6, 2, palette.dim);
  rect(15, 36, 8, 2, palette.yellow);
  rect(25, 36, 16, 2, palette.cyan);
  // Stand and base shadow.
  rect(27, 44, 10, 6, palette.frame);
  rect(20, 50, 24, 4, palette.frame);
  rect(17, 56, 30, 3, palette.dim);

  return px;
}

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

function encodePng(size, px) {
  const signature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  const stride = size * 4;
  const raw = Buffer.alloc((stride + 1) * size);
  for (let y = 0; y < size; y += 1) {
    raw[y * (stride + 1)] = 0;
    Buffer.from(px.buffer, y * stride, stride).copy(raw, y * (stride + 1) + 1);
  }
  return Buffer.concat([
    signature,
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(raw, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

const sizes = [16, 24, 32, 48, 64, 128, 256];
const pngs = sizes.map((size) => ({ size, data: encodePng(size, render(size)) }));

// Tauri's generic PNG icon is the 256px rendering.
writeFileSync(join(icons, "icon.png"), pngs.at(-1).data);

// ICO directory: every image is a PNG-compressed entry (supported since Vista).
const header = Buffer.alloc(6);
header.writeUInt16LE(0, 0);
header.writeUInt16LE(1, 2);
header.writeUInt16LE(pngs.length, 4);
const entries = [];
let offset = 6 + pngs.length * 16;
for (const png of pngs) {
  const entry = Buffer.alloc(16);
  entry[0] = png.size >= 256 ? 0 : png.size;
  entry[1] = png.size >= 256 ? 0 : png.size;
  entry[2] = 0;
  entry[3] = 0;
  entry.writeUInt16LE(1, 4);
  entry.writeUInt16LE(32, 6);
  entry.writeUInt32LE(png.data.length, 8);
  entry.writeUInt32LE(offset, 12);
  entries.push(entry);
  offset += png.data.length;
}
writeFileSync(
  join(icons, "icon.ico"),
  Buffer.concat([header, ...entries, ...pngs.map((png) => png.data)]),
);

console.log(
  `icons written: icon.ico (${sizes.join(", ")}) ${pngs.at(-1).data.length} bytes png`,
);
