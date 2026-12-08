import { inflateSync } from "node:zlib";
import { describe, expect, it } from "vitest";
import { VIEW_MODES, type ViewMode } from "@/domain";
import { WeivGraphError } from "@/contracts/errors";
import { exportGraphImage, type ScreenGraph, type ScreenNode } from "./image-export";

const BASE: ImageOptions = {
  format: "svg",
  scope: "full",
  background: "light",
  padding: 16,
};

type ImageOptions = {
  format: "png" | "svg";
  scope: "full" | "selection";
  background: "light" | "dark" | "transparent";
  padding: number;
};

function node(
  overrides: Partial<ScreenNode> & Pick<ScreenNode, "id" | "label">,
): ScreenNode {
  return {
    x: 0,
    y: 0,
    width: 100,
    height: 40,
    kind: "concept",
    summary: null,
    variant: "concept",
    selected: false,
    links: [],
    flow: "horizontal",
    ...overrides,
  };
}

function pair(mode: ViewMode): ScreenGraph {
  const card = mode === "concept_cards";
  return {
    mode,
    nodes: [
      node({
        id: "a",
        label: "Photosynthesis",
        summary: "Converts light",
        x: 0,
        y: 0,
        width: card ? 280 : 180,
        height: card ? 176 : 80,
        variant: card ? "card" : "concept",
        selected: true,
        flow: flowFor(mode),
        links: card ? [{ id: "edge-1", text: "Parent of Chlorophyll" }] : [],
      }),
      node({
        id: "b",
        label: "Chlorophyll",
        x: 320,
        y: 40,
        width: card ? 280 : 180,
        height: card ? 176 : 80,
        variant: card ? "card" : "concept",
        selected: false,
        flow: flowFor(mode),
      }),
    ],
    edges:
      mode === "concept_cards"
        ? []
        : [
            {
              id: "edge-1",
              source: "a",
              target: "b",
              label: "parent",
              curve: mode === "tree" ? "smoothstep" : "bezier",
              selected: false,
            },
          ],
  };
}

function flowFor(mode: ViewMode): ScreenNode["flow"] {
  if (mode === "mind_map") {
    return "around";
  }
  if (mode === "knowledge_graph") {
    return "horizontal";
  }
  return "vertical";
}

function svgOf(graph: ScreenGraph, options: Partial<ImageOptions> = {}): string {
  const file = exportGraphImage(graph, { ...BASE, ...options, format: "svg" });
  return new TextDecoder().decode(file.bytes);
}

function svgSize(svg: string): { width: number; height: number } {
  return {
    width: Number(svg.match(/width="(\d+)"/)?.[1]),
    height: Number(svg.match(/height="(\d+)"/)?.[1]),
  };
}

function readPng(bytes: Uint8Array): {
  width: number;
  height: number;
  corner: { r: number; g: number; b: number; a: number };
} {
  expect(Array.from(bytes.subarray(0, 8))).toEqual([137, 80, 78, 71, 13, 10, 26, 10]);
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let offset = 8;
  let width = 0;
  let height = 0;
  let inflated: Buffer | null = null;
  while (offset + 8 <= bytes.length) {
    const length = view.getUint32(offset);
    const type = new TextDecoder().decode(bytes.subarray(offset + 4, offset + 8));
    const data = bytes.subarray(offset + 8, offset + 8 + length);
    if (type === "IHDR") {
      const header = new DataView(data.buffer, data.byteOffset, data.byteLength);
      width = header.getUint32(0);
      height = header.getUint32(4);
      expect(data[8]).toBe(8);
      expect(data[9]).toBe(6);
    }
    if (type === "IDAT") {
      inflated = inflateSync(Buffer.from(data));
    }
    offset += 12 + length;
    if (type === "IEND") {
      break;
    }
  }
  expect(inflated).not.toBeNull();
  const pixels = inflated ?? Buffer.alloc(0);
  expect(pixels.length).toBe(height * (width * 4 + 1));
  return {
    width,
    height,
    corner: {
      r: pixels[1] ?? 0,
      g: pixels[2] ?? 0,
      b: pixels[3] ?? 0,
      a: pixels[4] ?? 0,
    },
  };
}

describe("graph image export", () => {
  it("writes labels and edges for every view mode", () => {
    for (const mode of VIEW_MODES) {
      const svg = svgOf(pair(mode), { padding: 32 });
      expect(svg).toContain("Photosynthesis");
      expect(svg).toContain("Chlorophyll");
      expect(svg).toContain('data-edge-id="edge-1"');
      if (mode === "concept_cards") {
        expect(svg).toContain("Parent of Chlorophyll");
        expect(svg).not.toContain("<path");
      } else if (mode === "tree") {
        expect(svg).toContain("parent");
        expect(svg).toContain(" L ");
        expect(svg).not.toContain(" C ");
      } else {
        expect(svg).toContain("parent");
        expect(svg).toContain(" C ");
      }
      const size = svgSize(svg);
      expect(size.width).toBeGreaterThan(180);
      expect(size.height).toBeGreaterThan(80);
      expect(drawnInside(svg, size)).toBe(true);
    }
  });

  it("sizes the file from the node bounds plus padding", () => {
    const graph: ScreenGraph = {
      mode: "knowledge_graph",
      nodes: [
        node({ id: "a", label: "A", x: 10, y: 20, width: 100, height: 40 }),
        node({ id: "b", label: "B", kind: "fact", x: 200, y: 20, width: 80, height: 50 }),
      ],
      edges: [],
    };
    const svg = svgOf(graph, { padding: 16 });
    expect(svgSize(svg)).toEqual({ width: 304, height: 84 });

    const tight = exportGraphImage(graph, { ...BASE, padding: 0 });
    const wide = exportGraphImage(graph, { ...BASE, padding: 40 });
    expect(svgSize(new TextDecoder().decode(tight.bytes))).toEqual({
      width: 272,
      height: 52,
    });
    expect(svgSize(new TextDecoder().decode(wide.bytes))).toEqual({
      width: 352,
      height: 132,
    });
  });

  it("keeps edge curves and labels inside the padded view", () => {
    const svg = svgOf(pair("knowledge_graph"), { padding: 8 });
    const size = svgSize(svg);
    expect(drawnInside(svg, size)).toBe(true);
    expect(svg).toContain('data-label-for="edge-1"');
    expect(svg).toContain(">parent</text>");
  });

  it("exports only the selected nodes", () => {
    const svg = svgOf(pair("mind_map"), { scope: "selection", padding: 12 });
    expect(svg).toContain("Photosynthesis");
    expect(svg).not.toContain("Chlorophyll");
    expect(svg).not.toContain('data-edge-id="edge-1"');
  });

  it("exports the edge when both of its nodes are selected", () => {
    const graph = pair("tree");
    graph.nodes[1] = { ...graph.nodes[1]!, selected: true };
    const svg = svgOf(graph, { scope: "selection" });
    expect(svg).toContain("Photosynthesis");
    expect(svg).toContain("Chlorophyll");
    expect(svg).toContain('data-edge-id="edge-1"');
    expect(svg).toContain("parent");
  });

  it("paints light, dark, and transparent backgrounds", () => {
    const graph = pair("knowledge_graph");
    const light = svgOf(graph, { background: "light" });
    const dark = svgOf(graph, { background: "dark" });
    const clear = svgOf(graph, { background: "transparent" });
    expect(light).toContain('data-export-background="light"');
    expect(light).toContain('fill="#f6f5f2"');
    expect(dark).toContain('data-export-background="dark"');
    expect(dark).toContain('fill="#141513"');
    expect(clear).not.toContain("data-export-background");
    expect(clear).toContain("Photosynthesis");
    expect(clear).toContain('data-edge-id="edge-1"');
  });

  it("refuses an empty selection without producing a file", () => {
    const graph = pair("knowledge_graph");
    for (const node of graph.nodes) {
      node.selected = false;
    }
    expect(() => exportGraphImage(graph, { ...BASE, scope: "selection" })).toThrow(
      WeivGraphError,
    );
    expect(() => exportGraphImage(graph, { ...BASE, scope: "selection" })).toThrow(
      /Select at least one node/,
    );
  });

  it("writes a PNG whose pixels match the SVG dimensions and background", () => {
    const graph = pair("mind_map");
    const options = { ...BASE, padding: 24, background: "light" as const };
    const svg = exportGraphImage(graph, { ...options, format: "svg" });
    const png = exportGraphImage(graph, { ...options, format: "png" });
    const image = readPng(png.bytes);
    expect(image).toMatchObject({ width: svg.width, height: svg.height });
    expect(png.width).toBe(image.width);
    expect(png.height).toBe(image.height);
    expect(image.corner).toEqual({ r: 0xf6, g: 0xf5, b: 0xf2, a: 255 });

    const dark = readPng(
      exportGraphImage(graph, { ...options, background: "dark", format: "png" }).bytes,
    );
    expect(dark.corner).toEqual({ r: 0x14, g: 0x15, b: 0x13, a: 255 });
    expect(dark.width).toBe(image.width);

    const clear = readPng(
      exportGraphImage(graph, { ...options, background: "transparent", format: "png" })
        .bytes,
    );
    expect(clear.corner.a).toBe(0);
    expect(clear.width).toBe(image.width);
    expect(clear.height).toBe(image.height);
  });

  it("escapes labels and leaves an oversized graph as SVG", () => {
    const graph: ScreenGraph = {
      mode: "tree",
      nodes: [
        node({ id: "a", label: "A & B <C>", x: 0, y: 0, width: 4000, height: 2500 }),
      ],
      edges: [],
    };
    const svg = svgOf(graph, { padding: 4 });
    expect(svg).toContain("A &amp; B &lt;C&gt;");
    expect(svg).not.toContain("A & B");
    expect(() => exportGraphImage(graph, { ...BASE, format: "png", padding: 4 })).toThrow(
      /too large to export as PNG/,
    );
  });
});

function drawnInside(svg: string, size: { width: number; height: number }): boolean {
  const numbers = svg.matchAll(
    /<(?:path|rect|text)\b[^>]*\s(?:d|x|y|width|height)="([^"]+)"/g,
  );
  for (const match of numbers) {
    const values = match[1]?.match(/-?\d+(?:\.\d+)?/g)?.map(Number) ?? [];
    if (match[0].includes(" d=")) {
      for (let index = 0; index < values.length; index += 2) {
        const x = values[index] ?? 0;
        const y = values[index + 1] ?? 0;
        if (x < -0.01 || y < -0.01 || x > size.width + 0.01 || y > size.height + 0.01) {
          return false;
        }
      }
      continue;
    }
  }
  for (const match of svg.matchAll(/<rect\b([^>]*)>/g)) {
    const attrs = attributes(match[1] ?? "");
    if (attrs["data-export-background"]) {
      continue;
    }
    const x = Number(attrs.x ?? 0);
    const y = Number(attrs.y ?? 0);
    const width = Number(attrs.width ?? 0);
    const height = Number(attrs.height ?? 0);
    if (
      x < -0.01 ||
      y < -0.01 ||
      x + width > size.width + 0.01 ||
      y + height > size.height + 0.01
    ) {
      return false;
    }
  }
  return true;
}

function attributes(source: string): Record<string, string> {
  const attrs: Record<string, string> = {};
  for (const match of source.matchAll(/([\w:-]+)="([^"]*)"/g)) {
    const key = match[1];
    const value = match[2];
    if (key && value !== undefined) {
      attrs[key] = value;
    }
  }
  return attrs;
}
