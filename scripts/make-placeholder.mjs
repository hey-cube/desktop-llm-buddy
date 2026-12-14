import { deflateSync } from "node:zlib";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

function crc32(buffer) {
  let crc = 0xffffffff;
  for (const byte of buffer) {
    crc ^= byte;
    for (let bit = 0; bit < 8; bit += 1) {
      crc = (crc >>> 1) ^ (crc & 1 ? 0xedb88320 : 0);
    }
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const typeBytes = Buffer.from(type);
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const checksum = Buffer.alloc(4);
  checksum.writeUInt32BE(crc32(Buffer.concat([typeBytes, data])));
  return Buffer.concat([length, typeBytes, data, checksum]);
}

function encodePng(width, height, pixels) {
  const raw = Buffer.alloc((width * 4 + 1) * height);
  for (let y = 0; y < height; y += 1) {
    const row = y * (width * 4 + 1);
    raw[row] = 0;
    pixels.copy(raw, row + 1, y * width * 4, (y + 1) * width * 4);
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 8;
  header[9] = 6;
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(raw)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

function blend(pixels, width, x, y, red, green, blue, alpha) {
  if (x < 0 || y < 0 || x >= width || y >= pixels.length / 4 / width) {
    return;
  }
  const offset = (y * width + x) * 4;
  const src = alpha / 255;
  const dst = pixels[offset + 3] / 255;
  const out = src + dst * (1 - src);
  if (out <= 0) {
    return;
  }
  pixels[offset] = Math.round((red * src + pixels[offset] * dst * (1 - src)) / out);
  pixels[offset + 1] = Math.round((green * src + pixels[offset + 1] * dst * (1 - src)) / out);
  pixels[offset + 2] = Math.round((blue * src + pixels[offset + 2] * dst * (1 - src)) / out);
  pixels[offset + 3] = Math.round(out * 255);
}

function fillEllipse(pixels, width, height, cx, cy, rx, ry, color) {
  const [red, green, blue, alpha] = color;
  for (let y = Math.floor(cy - ry); y <= cy + ry; y += 1) {
    for (let x = Math.floor(cx - rx); x <= cx + rx; x += 1) {
      const dx = (x - cx) / rx;
      const dy = (y - cy) / ry;
      if (dx * dx + dy * dy <= 1) {
        blend(pixels, width, x, y, red, green, blue, alpha);
      }
    }
  }
}

function drawBuddy(width, height, mouthOpen) {
  const pixels = Buffer.alloc(width * height * 4);
  const sx = width / 320;
  const sy = height / 400;
  const at = (x, y) => [x * sx, y * sy];
  const [cx, cy] = at(160, 250);
  fillEllipse(pixels, width, height, cx, cy, 108 * sx, 132 * sy, [32, 74, 148, 255]);
  fillEllipse(pixels, width, height, cx, cy, 96 * sx, 120 * sy, [91, 155, 232, 255]);
  const [hx, hy] = at(160, 156);
  fillEllipse(pixels, width, height, hx, hy, 86 * sx, 80 * sy, [28, 66, 130, 255]);
  fillEllipse(pixels, width, height, hx, hy - 4 * sy, 74 * sx, 68 * sy, [255, 224, 196, 255]);
  fillEllipse(pixels, width, height, hx, hy - 28 * sy, 76 * sx, 42 * sy, [47, 99, 184, 255]);
  for (const eye of [128, 192]) {
    const [ex, ey] = at(eye, 156);
    fillEllipse(pixels, width, height, ex, ey, 10 * sx, 14 * sy, [28, 36, 48, 255]);
    fillEllipse(pixels, width, height, ex + 3 * sx, ey - 4 * sy, 3 * sx, 3 * sy, [255, 255, 255, 255]);
  }
  const [mx, my] = at(160, 188);
  if (mouthOpen) {
    fillEllipse(pixels, width, height, mx, my, 18 * sx, 12 * sy, [196, 78, 92, 255]);
  } else {
    fillEllipse(pixels, width, height, mx, my, 16 * sx, 4 * sy, [120, 72, 78, 255]);
  }
  return encodePng(width, height, pixels);
}

function write(path, bytes) {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, bytes);
}

const idle = drawBuddy(320, 400, false);
const talk = drawBuddy(320, 400, true);
write(join(root, "assets/default/idle.png"), idle);
write(join(root, "assets/default/talk.png"), talk);

const icon128 = drawBuddy(128, 128, false);
const icon32 = drawBuddy(32, 32, false);
write(join(root, "src-tauri/icons/128x128.png"), icon128);
write(join(root, "src-tauri/icons/32x32.png"), icon32);

const entry = Buffer.alloc(16);
entry.writeUInt8(32, 0);
entry.writeUInt8(32, 1);
entry.writeUInt16LE(1, 4);
entry.writeUInt16LE(32, 6);
entry.writeUInt32LE(icon32.length, 8);
entry.writeUInt32LE(22, 12);
const header = Buffer.alloc(6);
header.writeUInt16LE(1, 2);
header.writeUInt16LE(1, 4);
write(join(root, "src-tauri/icons/icon.ico"), Buffer.concat([header, entry, icon32]));
