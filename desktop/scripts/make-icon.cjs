'use strict';
/**
 * 生成安装包与应用图标：build/icon.ico（多尺寸，内嵌 PNG）+ build/icon.png（256）。
 * 图案与 main.cjs 的运行时托盘图标一致：圆角渐变底板 + 白色时钟（无角标）。
 * 用法：node scripts/make-icon.cjs
 */
const fs = require('node:fs');
const path = require('node:path');
const zlib = require('node:zlib');

function crc32(buf) {
  let c;
  let crc = 0xffffffff;
  for (let n = 0; n < buf.length; n++) {
    c = (crc ^ buf[n]) & 0xff;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    crc = (crc >>> 8) ^ c;
  }
  return (crc ^ 0xffffffff) >>> 0;
}
function pngChunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const td = Buffer.concat([Buffer.from(type, 'ascii'), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(td), 0);
  return Buffer.concat([len, td, crc]);
}
function encodePng(w, h, rgba) {
  const stride = w * 4 + 1;
  const raw = Buffer.alloc(stride * h);
  for (let y = 0; y < h; y++) {
    raw[y * stride] = 0;
    rgba.copy(raw, y * stride + 1, y * w * 4, (y + 1) * w * 4);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0);
  ihdr.writeUInt32BE(h, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    pngChunk('IHDR', ihdr),
    pngChunk('IDAT', zlib.deflateSync(raw, { level: 9 })),
    pngChunk('IEND', Buffer.alloc(0)),
  ]);
}

function makeIconPng(size) {
  const rgba = Buffer.alloc(size * size * 4);
  const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
  const sdRoundRect = (x, y, cx, cy, hw, hh, r) => {
    const qx = Math.abs(x - cx) - (hw - r);
    const qy = Math.abs(y - cy) - (hh - r);
    return Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0) - r;
  };
  const sdSegment = (x, y, ax, ay, bx, by) => {
    const pax = x - ax, pay = y - ay, bax = bx - ax, bay = by - ay;
    const h = clamp((pax * bax + pay * bay) / (bax * bax + bay * bay), 0, 1);
    return Math.hypot(pax - bax * h, pay - bay * h);
  };
  const k = 32 / size; // 像素 → 32 设计单位
  for (let py = 0; py < size; py++) {
    for (let px = 0; px < size; px++) {
      let r = 0, g = 0, b = 0, a = 0;
      for (let sy = 0; sy < 2; sy++) {
        for (let sx = 0; sx < 2; sx++) {
          const x = (px + (sx + 0.5) / 2) * k;
          const y = (py + (sy + 0.5) / 2) * k;
          let cr = 0, cg = 0, cb = 0, ca = 0;
          // 圆角方形底板：#7c8cff → #5ad8ff 对角线渐变，顶部略提亮
          const dBase = sdRoundRect(x, y, 16, 16, 14.5, 14.5, 8.5);
          const cBase = clamp(0.5 - dBase, 0, 1);
          if (cBase > 0) {
            const t = clamp((x + y) / 64, 0, 1);
            cr = 124 + (90 - 124) * t + 22 * (1 - y / 32);
            cg = 140 + (216 - 140) * t + 22 * (1 - y / 32);
            cb = 255;
            ca = cBase;
          }
          // 时钟：圆环 + 指针
          const dRing = Math.abs(Math.hypot(x - 16, y - 16.2) - 8.0) - 1.2;
          const cRing = clamp(0.5 - dRing, 0, 1);
          const dHand = Math.min(sdSegment(x, y, 16, 16.2, 16, 11.2), sdSegment(x, y, 16, 16.2, 20.2, 16.2)) - 0.95;
          const cHand = clamp(0.5 - dHand, 0, 1);
          const cClock = Math.max(cRing, cHand);
          if (cClock > 0) {
            cr = cr + (255 - cr) * cClock;
            cg = cg + (255 - cg) * cClock;
            cb = cb + (255 - cb) * cClock;
            ca = Math.max(ca, cClock);
          }
          r += cr * ca;
          g += cg * ca;
          b += cb * ca;
          a += ca;
        }
      }
      const i = (py * size + px) * 4;
      const alpha = Math.min(1, a / 4);
      if (alpha > 0.001) {
        rgba[i] = Math.round(clamp(r / a, 0, 255));
        rgba[i + 1] = Math.round(clamp(g / a, 0, 255));
        rgba[i + 2] = Math.round(clamp(b / a, 0, 255));
        rgba[i + 3] = Math.round(alpha * 255);
      }
    }
  }
  return encodePng(size, size, rgba);
}

/** 组装 ICO：每个尺寸直接内嵌 PNG（Vista+ 支持）。 */
function buildIco(images) {
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(images.length, 4);
  const entries = [];
  let offset = 6 + 16 * images.length;
  for (const { size, data } of images) {
    const e = Buffer.alloc(16);
    e[0] = size >= 256 ? 0 : size;
    e[1] = size >= 256 ? 0 : size;
    e[2] = 0;
    e[3] = 0;
    e.writeUInt16LE(1, 4); // planes
    e.writeUInt16LE(32, 6); // bpp
    e.writeUInt32LE(data.length, 8);
    e.writeUInt32LE(offset, 12);
    entries.push(e);
    offset += data.length;
  }
  return Buffer.concat([header, ...entries, ...images.map((i) => i.data)]);
}

const outDir = path.join(__dirname, '..', 'build');
fs.mkdirSync(outDir, { recursive: true });
const sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256];
const images = sizes.map((size) => ({ size, data: makeIconPng(size) }));
fs.writeFileSync(path.join(outDir, 'icon.ico'), buildIco(images));
fs.writeFileSync(path.join(outDir, 'icon.png'), images[images.length - 1].data);
console.log('icon.ico / icon.png written:', sizes.join(', '));