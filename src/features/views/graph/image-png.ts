import { WeivGraphError } from "@/contracts/errors";

/** Largest PNG this exporter will allocate. Larger graphs stay available as SVG. */
const MAX_PNG_PIXELS = 8_000_000;

type Rgba = { r: number; g: number; b: number; a: number };

type PngScene = {
  width: number;
  height: number;
  theme: {
    background: string | null;
    surface: string;
    border: string;
    edge: string;
    labelBg: string;
  };
  nodes: Array<{
    x: number;
    y: number;
    width: number;
    height: number;
    selected: boolean;
  }>;
  edges: Array<{
    samples: { x: number; y: number }[];
    labelBox: { x: number; y: number; width: number; height: number } | null;
  }>;
};

const CRC_TABLE = buildCrcTable();

export function renderGraphPng(scene: PngScene): Uint8Array {
  const { width, height } = scene;
  if (
    !Number.isFinite(width) ||
    !Number.isFinite(height) ||
    width < 1 ||
    height < 1 ||
    width * height > MAX_PNG_PIXELS
  ) {
    throw new WeivGraphError({
      code: "validation",
      message: "This graph is too large to export as PNG. Export SVG instead.",
      details: null,
    });
  }

  const pixels = new Uint8ClampedArray(width * height * 4);
  const background = scene.theme.background ? parseHex(scene.theme.background) : null;
  if (background) {
    fillRect(pixels, width, height, 0, 0, width, height, background);
  }

  const edge = parseHex(scene.theme.edge);
  const labelBg = parseHex(scene.theme.labelBg);
  const surface = parseHex(scene.theme.surface);
  const border = parseHex(scene.theme.border);

  for (const item of scene.edges) {
    for (let index = 1; index < item.samples.length; index += 1) {
      const from = item.samples[index - 1];
      const to = item.samples[index];
      if (from && to) {
        strokeLine(pixels, width, height, from, to, edge);
      }
    }
    if (item.labelBox) {
      fillRect(
        pixels,
        width,
        height,
        item.labelBox.x,
        item.labelBox.y,
        item.labelBox.width,
        item.labelBox.height,
        labelBg,
      );
    }
  }

  for (const node of scene.nodes) {
    const stroke = node.selected ? edge : border;
    fillRect(pixels, width, height, node.x, node.y, node.width, node.height, stroke);
    fillRect(
      pixels,
      width,
      height,
      node.x + 2,
      node.y + 2,
      Math.max(0, node.width - 4),
      Math.max(0, node.height - 4),
      surface,
    );
  }

  return encodePng(pixels, width, height);
}

function strokeLine(
  pixels: Uint8ClampedArray,
  width: number,
  height: number,
  from: { x: number; y: number },
  to: { x: number; y: number },
  color: Rgba,
): void {
  let x0 = Math.round(from.x);
  let y0 = Math.round(from.y);
  const x1 = Math.round(to.x);
  const y1 = Math.round(to.y);
  const dx = Math.abs(x1 - x0);
  const dy = Math.abs(y1 - y0);
  const sx = x0 < x1 ? 1 : -1;
  const sy = y0 < y1 ? 1 : -1;
  let error = dx - dy;
  for (;;) {
    plot(pixels, width, height, x0, y0, color);
    if (x0 === x1 && y0 === y1) {
      return;
    }
    const doubled = 2 * error;
    if (doubled > -dy) {
      error -= dy;
      x0 += sx;
    }
    if (doubled < dx) {
      error += dx;
      y0 += sy;
    }
  }
}

function plot(
  pixels: Uint8ClampedArray,
  width: number,
  height: number,
  x: number,
  y: number,
  color: Rgba,
): void {
  for (let oy = -1; oy <= 1; oy += 1) {
    for (let ox = -1; ox <= 1; ox += 1) {
      if (ox * ox + oy * oy > 2) {
        continue;
      }
      setPixel(pixels, width, height, x + ox, y + oy, color);
    }
  }
}

function fillRect(
  pixels: Uint8ClampedArray,
  width: number,
  height: number,
  x: number,
  y: number,
  rectWidth: number,
  rectHeight: number,
  color: Rgba,
): void {
  const x0 = clamp(Math.floor(x), 0, width);
  const y0 = clamp(Math.floor(y), 0, height);
  const x1 = clamp(Math.ceil(x + rectWidth), 0, width);
  const y1 = clamp(Math.ceil(y + rectHeight), 0, height);
  for (let py = y0; py < y1; py += 1) {
    const row = py * width * 4;
    for (let px = x0; px < x1; px += 1) {
      const index = row + px * 4;
      pixels[index] = color.r;
      pixels[index + 1] = color.g;
      pixels[index + 2] = color.b;
      pixels[index + 3] = color.a;
    }
  }
}

function setPixel(
  pixels: Uint8ClampedArray,
  width: number,
  height: number,
  x: number,
  y: number,
  color: Rgba,
): void {
  if (x < 0 || y < 0 || x >= width || y >= height) {
    return;
  }
  const index = (y * width + x) * 4;
  pixels[index] = color.r;
  pixels[index + 1] = color.g;
  pixels[index + 2] = color.b;
  pixels[index + 3] = color.a;
}

function encodePng(pixels: Uint8ClampedArray, width: number, height: number): Uint8Array {
  const signature = Uint8Array.of(137, 80, 78, 71, 13, 10, 26, 10);
  const ihdr = new Uint8Array(13);
  const header = new DataView(ihdr.buffer);
  header.setUint32(0, width);
  header.setUint32(4, height);
  ihdr[8] = 8;
  ihdr[9] = 6;
  const raw = new Uint8Array(height * (width * 4 + 1));
  const stride = width * 4;
  for (let y = 0; y < height; y += 1) {
    const dest = y * (stride + 1);
    raw[dest] = 0;
    raw.set(pixels.subarray(y * stride, y * stride + stride), dest + 1);
  }
  const parts = [
    signature,
    chunk("IHDR", ihdr),
    chunk("IDAT", zlibStore(raw)),
    chunk("IEND", new Uint8Array()),
  ];
  const bytes = new Uint8Array(parts.reduce((sum, part) => sum + part.length, 0));
  let offset = 0;
  for (const part of parts) {
    bytes.set(part, offset);
    offset += part.length;
  }
  return bytes;
}

function zlibStore(data: Uint8Array): Uint8Array {
  const blocks = Math.max(1, Math.ceil(data.length / 65535));
  const out = new Uint8Array(2 + blocks * 5 + data.length + 4);
  out[0] = 0x78;
  out[1] = 0x01;
  let offset = 0;
  let written = 2;
  if (data.length === 0) {
    out[written++] = 1;
    out[written++] = 0;
    out[written++] = 0;
    out[written++] = 0xff;
    out[written++] = 0xff;
  }
  while (offset < data.length) {
    const size = Math.min(65535, data.length - offset);
    const last = offset + size >= data.length;
    out[written++] = last ? 1 : 0;
    out[written++] = size & 0xff;
    out[written++] = (size >> 8) & 0xff;
    const complement = ~size & 0xffff;
    out[written++] = complement & 0xff;
    out[written++] = (complement >> 8) & 0xff;
    out.set(data.subarray(offset, offset + size), written);
    written += size;
    offset += size;
  }
  const checksum = adler32(data);
  out[written++] = (checksum >>> 24) & 0xff;
  out[written++] = (checksum >>> 16) & 0xff;
  out[written++] = (checksum >>> 8) & 0xff;
  out[written++] = checksum & 0xff;
  return out.subarray(0, written);
}

function adler32(data: Uint8Array): number {
  let a = 1;
  let b = 0;
  for (let index = 0; index < data.length; index += 1) {
    a = (a + (data[index] ?? 0)) % 65521;
    b = (b + a) % 65521;
  }
  return ((b << 16) | a) >>> 0;
}

function chunk(type: string, data: Uint8Array): Uint8Array {
  const out = new Uint8Array(12 + data.length);
  const view = new DataView(out.buffer);
  view.setUint32(0, data.length);
  out[4] = type.charCodeAt(0);
  out[5] = type.charCodeAt(1);
  out[6] = type.charCodeAt(2);
  out[7] = type.charCodeAt(3);
  out.set(data, 8);
  view.setUint32(8 + data.length, crc32(out.subarray(4, 8 + data.length)));
  return out;
}

function crc32(bytes: Uint8Array): number {
  let crc = 0xffffffff;
  for (let index = 0; index < bytes.length; index += 1) {
    crc = (CRC_TABLE[(crc ^ (bytes[index] ?? 0)) & 0xff] ?? 0) ^ (crc >>> 8);
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function buildCrcTable(): Uint32Array {
  const table = new Uint32Array(256);
  for (let value = 0; value < 256; value += 1) {
    let crc = value;
    for (let bit = 0; bit < 8; bit += 1) {
      crc = crc & 1 ? 0xedb88320 ^ (crc >>> 1) : crc >>> 1;
    }
    table[value] = crc >>> 0;
  }
  return table;
}

function parseHex(value: string): Rgba {
  const hex = value.replace("#", "");
  const color = Number.parseInt(hex, 16);
  return {
    r: (color >> 16) & 255,
    g: (color >> 8) & 255,
    b: color & 255,
    a: 255,
  };
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}
