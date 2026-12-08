import { WeivGraphError } from "@/contracts/errors";
import type { ViewMode } from "@/domain";
import { renderGraphPng } from "./image-png";

/**
 * Picture of the graph currently drawn on the canvas.
 * Positions, labels, and edges come from the view, not a fresh layout.
 */
export const IMAGE_EXPORT_FORMATS = ["png", "svg"] as const;
export const IMAGE_EXPORT_SCOPES = ["full", "selection"] as const;
export const IMAGE_EXPORT_BACKGROUNDS = ["light", "dark", "transparent"] as const;

export type ImageExportFormat = (typeof IMAGE_EXPORT_FORMATS)[number];
export type ImageExportScope = (typeof IMAGE_EXPORT_SCOPES)[number];
export type ImageExportBackground = (typeof IMAGE_EXPORT_BACKGROUNDS)[number];

export type ImageExportOptions = {
  format: ImageExportFormat;
  scope: ImageExportScope;
  background: ImageExportBackground;
  /** Extra space around nodes, edge curves, and edge labels, in pixels. */
  padding: number;
};

export type ScreenNode = {
  id: string;
  x: number;
  y: number;
  width: number;
  height: number;
  label: string;
  kind: string;
  summary: string | null;
  variant: "concept" | "card";
  selected: boolean;
  links: { id: string; text: string }[];
  flow: "vertical" | "horizontal" | "around";
};

export type ScreenEdge = {
  id: string;
  source: string;
  target: string;
  label: string;
  curve: "bezier" | "smoothstep";
  selected: boolean;
  sourceSide?: "top" | "right" | "bottom" | "left";
  targetSide?: "top" | "right" | "bottom" | "left";
};

export type ScreenGraph = {
  mode: ViewMode;
  nodes: ScreenNode[];
  edges: ScreenEdge[];
};

export type ImageExportFile = {
  format: ImageExportFormat;
  filename: string;
  mimeType: string;
  bytes: Uint8Array;
  width: number;
  height: number;
  nodeCount: number;
  edgeCount: number;
};

export interface GraphImageExportService {
  exportImage(graph: ScreenGraph, options: ImageExportOptions): Promise<ImageExportFile>;
}

const MODE_SLUG: Record<ViewMode, string> = {
  mind_map: "mind-map",
  tree: "tree",
  knowledge_graph: "knowledge-graph",
  concept_cards: "concept-cards",
};

const STROKE = 2;
const LABEL_CHAR = 7;
const LABEL_HEIGHT = 14;
const LABEL_PAD_X = 6;
const LABEL_PAD_Y = 3;
const MAX_PADDING = 240;
const CARD_LINK_LIMIT = 4;

type Side = "top" | "right" | "bottom" | "left";
type Point = { x: number; y: number };

type Theme = {
  background: string | null;
  surface: string;
  foreground: string;
  secondary: string;
  border: string;
  edge: string;
  labelBg: string;
};

const LIGHT: Theme = {
  background: "#f6f5f2",
  surface: "#ffffff",
  foreground: "#1a1a18",
  secondary: "#4a4a45",
  border: "#dddcd4",
  edge: "#2f5d4c",
  labelBg: "#ffffff",
};

const DARK: Theme = {
  background: "#141513",
  surface: "#1c1d1a",
  foreground: "#f2f1ec",
  secondary: "#c4c3ba",
  border: "#30312b",
  edge: "#7eb39a",
  labelBg: "#1c1d1a",
};

type PlacedEdge = {
  id: string;
  label: string;
  d: string;
  samples: Point[];
  labelBox: { x: number; y: number; width: number; height: number } | null;
};

type PlacedNode = ScreenNode;

type ExportScene = {
  width: number;
  height: number;
  background: ImageExportBackground;
  theme: Theme;
  nodes: PlacedNode[];
  edges: PlacedEdge[];
  nodeCount: number;
  edgeCount: number;
};

const OPPOSITE: Record<Side, Side> = {
  top: "bottom",
  bottom: "top",
  left: "right",
  right: "left",
};

export function exportGraphImage(
  graph: ScreenGraph,
  options: ImageExportOptions,
): ImageExportFile {
  const scene = composeScene(graph, options);
  const filename = `weivgraph-${MODE_SLUG[graph.mode]}.${options.format}`;
  if (options.format === "svg") {
    const svg = renderGraphSvg(scene);
    return {
      format: "svg",
      filename,
      mimeType: "image/svg+xml",
      bytes: new TextEncoder().encode(svg),
      width: scene.width,
      height: scene.height,
      nodeCount: scene.nodeCount,
      edgeCount: scene.edgeCount,
    };
  }
  return {
    format: "png",
    filename,
    mimeType: "image/png",
    bytes: renderGraphPng(scene),
    width: scene.width,
    height: scene.height,
    nodeCount: scene.nodeCount,
    edgeCount: scene.edgeCount,
  };
}

export const graphImageExportService: GraphImageExportService = {
  async exportImage(graph, options) {
    if (options.format === "png" && canUseBrowserSvgRasterizer()) {
      const scene = composeScene(graph, options);
      const svg = renderGraphSvg(scene);
      const retinaBytes = await rasterizeSvgToPng(svg, scene.width, scene.height, 2);
      if (retinaBytes && retinaBytes.byteLength > 0) {
        return {
          format: "png",
          filename: `weivgraph-${MODE_SLUG[graph.mode]}.png`,
          mimeType: "image/png",
          bytes: retinaBytes,
          width: scene.width * 2,
          height: scene.height * 2,
          nodeCount: scene.nodeCount,
          edgeCount: scene.edgeCount,
        };
      }
    }
    return exportGraphImage(graph, options);
  },
};

function canUseBrowserSvgRasterizer(): boolean {
  if (typeof document === "undefined" || typeof Image === "undefined") {
    return false;
  }
  if (typeof navigator !== "undefined" && /jsdom/i.test(navigator.userAgent)) {
    return false;
  }
  return true;
}

async function rasterizeSvgToPng(
  svg: string,
  width: number,
  height: number,
  scale: number,
): Promise<Uint8Array | null> {
  try {
    const canvas = document.createElement("canvas");
    canvas.width = Math.max(1, Math.round(width * scale));
    canvas.height = Math.max(1, Math.round(height * scale));
    const ctx = canvas.getContext("2d");
    if (!ctx) {
      return null;
    }
    const dataUrl = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
    await new Promise<void>((resolve, reject) => {
      const img = new Image();
      img.onload = () => {
        ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
        resolve();
      };
      img.onerror = () => reject(new Error("SVG image decode failed"));
      img.src = dataUrl;
    });
    const blob = await new Promise<Blob | null>((resolve) =>
      canvas.toBlob((b) => resolve(b), "image/png"),
    );
    if (!blob) {
      return null;
    }
    return new Uint8Array(await blob.arrayBuffer());
  } catch {
    return null;
  }
}

function composeScene(graph: ScreenGraph, options: ImageExportOptions): ExportScene {
  assertOptions(options);
  const nodes = nodesForScope(graph, options.scope);
  const ids = new Set(nodes.map((node) => node.id));
  const edges = graph.edges.filter(
    (edge) => ids.has(edge.source) && ids.has(edge.target) && edge.source !== edge.target,
  );
  const theme = options.background === "dark" ? DARK : { ...LIGHT, background: null };
  if (options.background === "light") {
    theme.background = LIGHT.background;
  }

  let minX = Number.POSITIVE_INFINITY;
  let minY = Number.POSITIVE_INFINITY;
  let maxX = Number.NEGATIVE_INFINITY;
  let maxY = Number.NEGATIVE_INFINITY;
  const grow = (x: number, y: number) => {
    minX = Math.min(minX, x);
    minY = Math.min(minY, y);
    maxX = Math.max(maxX, x);
    maxY = Math.max(maxY, y);
  };
  const growRect = (
    x: number,
    y: number,
    width: number,
    height: number,
    pad = STROKE / 2,
  ) => {
    grow(x - pad, y - pad);
    grow(x + width + pad, y + height + pad);
  };

  const byId = new Map(nodes.map((node) => [node.id, node]));
  const routed = edges.map((edge) => {
    const source = byId.get(edge.source);
    const target = byId.get(edge.target);
    if (!source || !target) {
      return null;
    }
    const sides = resolveSides(edge, source, target);
    const from = anchor(source, sides.source);
    const to = anchor(target, sides.target);
    const route =
      edge.curve === "smoothstep"
        ? smoothStep(from, to, sides.source)
        : bezier(from, to, sides.source, sides.target);
    for (const point of route.samples) {
      growRect(point.x, point.y, 0, 0);
    }
    for (const point of route.controls ?? []) {
      growRect(point.x, point.y, 0, 0);
    }
    const labelBox = edge.label.trim() ? textBox(edge.label, route.midpoint) : null;
    if (labelBox) {
      growRect(labelBox.x, labelBox.y, labelBox.width, labelBox.height, 0);
    }
    return { edge, route, labelBox };
  });

  for (const node of nodes) {
    growRect(node.x, node.y, node.width, node.height);
  }

  const width = Math.ceil(maxX - minX + options.padding * 2);
  const height = Math.ceil(maxY - minY + options.padding * 2);
  const offsetX = options.padding - minX;
  const offsetY = options.padding - minY;
  const shift = (point: Point): Point => ({ x: point.x + offsetX, y: point.y + offsetY });
  const placedEdges = routed.flatMap((item) => {
    if (!item) {
      return [];
    }
    const samples = item.route.samples.map(shift);
    const controls = item.route.controls
      ? ([shift(item.route.controls[0]), shift(item.route.controls[1])] as [Point, Point])
      : null;
    const labelBox = item.labelBox
      ? {
          x: item.labelBox.x + offsetX,
          y: item.labelBox.y + offsetY,
          width: item.labelBox.width,
          height: item.labelBox.height,
        }
      : null;
    return [
      {
        id: item.edge.id,
        label: item.edge.label,
        samples,
        d: pathData(samples, item.edge.curve, controls),
        labelBox,
      },
    ];
  });

  return {
    width,
    height,
    background: options.background,
    theme,
    nodeCount: nodes.length,
    edgeCount:
      placedEdges.length +
      nodes.reduce(
        (sum, node) =>
          sum +
          (node.variant === "card" ? Math.min(node.links.length, CARD_LINK_LIMIT) : 0),
        0,
      ),
    nodes: nodes.map((node) => ({
      ...node,
      x: node.x + offsetX,
      y: node.y + offsetY,
      links: node.variant === "card" ? node.links.slice(0, CARD_LINK_LIMIT) : [],
    })),
    edges: placedEdges,
  };
}

type Route = {
  samples: Point[];
  midpoint: Point;
  controls: [Point, Point] | null;
};

function bezier(from: Point, to: Point, sourceSide: Side, targetSide: Side): Route {
  const distance = Math.hypot(to.x - from.x, to.y - from.y);
  const bend = Math.max(48, distance * 0.25);
  const sourceVector = sideVector(sourceSide);
  const targetVector = sideVector(targetSide);
  const c1 = { x: from.x + sourceVector.x * bend, y: from.y + sourceVector.y * bend };
  const c2 = { x: to.x + targetVector.x * bend, y: to.y + targetVector.y * bend };
  const samples: Point[] = [];
  for (let step = 0; step <= 32; step += 1) {
    samples.push(cubic(from, c1, c2, to, step / 32));
  }
  return { samples, midpoint: cubic(from, c1, c2, to, 0.5), controls: [c1, c2] };
}

function smoothStep(from: Point, to: Point, sourceSide: Side): Route {
  const offset = 24;
  const vector = sideVector(sourceSide);
  const elbow = { x: from.x + vector.x * offset, y: from.y + vector.y * offset };
  const corner =
    sourceSide === "left" || sourceSide === "right"
      ? { x: elbow.x, y: to.y }
      : { x: to.x, y: elbow.y };
  const samples = [from, elbow, corner, to];
  return {
    samples,
    midpoint: polylineMid(samples),
    controls: null,
  };
}

function polylineMid(points: Point[]): Point {
  let length = 0;
  const spans: number[] = [];
  for (let index = 1; index < points.length; index += 1) {
    const previous = points[index - 1];
    const point = points[index];
    if (!previous || !point) {
      continue;
    }
    const span = Math.hypot(point.x - previous.x, point.y - previous.y);
    spans.push(span);
    length += span;
  }
  let walk = length / 2;
  for (let index = 1; index < points.length; index += 1) {
    const previous = points[index - 1];
    const point = points[index];
    const span = spans[index - 1] ?? 0;
    if (!previous || !point) {
      continue;
    }
    if (walk <= span || index === points.length - 1) {
      const t = span === 0 ? 0 : walk / span;
      return {
        x: previous.x + (point.x - previous.x) * t,
        y: previous.y + (point.y - previous.y) * t,
      };
    }
    walk -= span;
  }
  return points[0] ?? { x: 0, y: 0 };
}

function pathData(
  samples: Point[],
  curve: ScreenEdge["curve"],
  controls: [Point, Point] | null,
): string {
  const start = samples[0];
  if (!start) {
    return "";
  }
  if (curve === "bezier" && controls) {
    const end = samples[samples.length - 1] ?? start;
    return `M ${fmt(start.x)} ${fmt(start.y)} C ${fmt(controls[0].x)} ${fmt(controls[0].y)}, ${fmt(controls[1].x)} ${fmt(controls[1].y)}, ${fmt(end.x)} ${fmt(end.y)}`;
  }
  return samples
    .map((point, index) => `${index === 0 ? "M" : "L"} ${fmt(point.x)} ${fmt(point.y)}`)
    .join(" ");
}

function cubic(p0: Point, p1: Point, p2: Point, p3: Point, t: number): Point {
  const u = 1 - t;
  return {
    x: u ** 3 * p0.x + 3 * u ** 2 * t * p1.x + 3 * u * t ** 2 * p2.x + t ** 3 * p3.x,
    y: u ** 3 * p0.y + 3 * u ** 2 * t * p1.y + 3 * u * t ** 2 * p2.y + t ** 3 * p3.y,
  };
}

function resolveSides(
  edge: ScreenEdge,
  source: ScreenNode,
  target: ScreenNode,
): { source: Side; target: Side } {
  if (edge.sourceSide && edge.targetSide) {
    return { source: edge.sourceSide, target: edge.targetSide };
  }
  if (source.flow === "horizontal") {
    return { source: "right", target: "left" };
  }
  if (source.flow === "vertical") {
    return { source: "bottom", target: "top" };
  }
  const dx = target.x + target.width / 2 - (source.x + source.width / 2);
  const dy = target.y + target.height / 2 - (source.y + source.height / 2);
  const from: Side =
    Math.abs(dx) >= Math.abs(dy)
      ? dx >= 0
        ? "right"
        : "left"
      : dy >= 0
        ? "bottom"
        : "top";
  return { source: from, target: OPPOSITE[from] };
}

function anchor(node: ScreenNode, side: Side): Point {
  switch (side) {
    case "top":
      return { x: node.x + node.width / 2, y: node.y };
    case "bottom":
      return { x: node.x + node.width / 2, y: node.y + node.height };
    case "left":
      return { x: node.x, y: node.y + node.height / 2 };
    case "right":
      return { x: node.x + node.width, y: node.y + node.height / 2 };
  }
}

function sideVector(side: Side): Point {
  switch (side) {
    case "top":
      return { x: 0, y: -1 };
    case "bottom":
      return { x: 0, y: 1 };
    case "left":
      return { x: -1, y: 0 };
    case "right":
      return { x: 1, y: 0 };
  }
}

function textBox(
  text: string,
  center: Point,
): { x: number; y: number; width: number; height: number } {
  const width = text.length * LABEL_CHAR + LABEL_PAD_X * 2;
  const height = LABEL_HEIGHT + LABEL_PAD_Y * 2;
  return {
    x: center.x - width / 2,
    y: center.y - height / 2,
    width,
    height,
  };
}

function nodesForScope(graph: ScreenGraph, scope: ImageExportScope): ScreenNode[] {
  const nodes =
    scope === "selection" ? graph.nodes.filter((node) => node.selected) : graph.nodes;
  if (nodes.length === 0) {
    throw new WeivGraphError({
      code: "validation",
      message:
        scope === "selection"
          ? "Select at least one node to export."
          : "There is nothing on screen to export.",
      details: null,
    });
  }
  return nodes.map((node) => ({
    ...node,
    width: Math.max(1, node.width),
    height: Math.max(1, node.height),
  }));
}

function assertOptions(options: ImageExportOptions): void {
  if (!IMAGE_EXPORT_FORMATS.includes(options.format)) {
    throw invalid("Choose SVG or PNG.");
  }
  if (!IMAGE_EXPORT_SCOPES.includes(options.scope)) {
    throw invalid("Choose the full graph or the selected nodes.");
  }
  if (!IMAGE_EXPORT_BACKGROUNDS.includes(options.background)) {
    throw invalid("Choose a light, dark, or transparent background.");
  }
  if (
    !Number.isInteger(options.padding) ||
    options.padding < 0 ||
    options.padding > MAX_PADDING
  ) {
    throw invalid(`Padding must be a whole number from 0 to ${MAX_PADDING}.`);
  }
}

function invalid(message: string): WeivGraphError {
  return new WeivGraphError({ code: "validation", message, details: null });
}

function renderGraphSvg(scene: ExportScene): string {
  const parts: string[] = [
    `<svg xmlns="http://www.w3.org/2000/svg" width="${scene.width}" height="${scene.height}" viewBox="0 0 ${scene.width} ${scene.height}" role="img">`,
  ];
  if (scene.theme.background) {
    parts.push(
      `<rect data-export-background="${scene.background}" width="${scene.width}" height="${scene.height}" fill="${scene.theme.background}" />`,
    );
  }
  for (const edge of scene.edges) {
    parts.push(
      `<path data-edge-id="${escapeXml(edge.id)}" d="${edge.d}" fill="none" stroke="${scene.theme.edge}" stroke-width="${STROKE}" stroke-linecap="round" stroke-linejoin="round" />`,
    );
    if (edge.labelBox && edge.label.trim()) {
      const box = edge.labelBox;
      parts.push(
        `<rect data-label-for="${escapeXml(edge.id)}" x="${fmt(box.x)}" y="${fmt(box.y)}" width="${fmt(box.width)}" height="${fmt(box.height)}" rx="4" fill="${scene.theme.labelBg}" />`,
        `<text data-edge-id="${escapeXml(edge.id)}" x="${fmt(box.x + box.width / 2)}" y="${fmt(box.y + box.height / 2)}" text-anchor="middle" dominant-baseline="middle" fill="${scene.theme.secondary}" font-family="ui-sans-serif, system-ui, sans-serif" font-size="12">${escapeXml(edge.label)}</text>`,
      );
    }
  }
  for (const node of scene.nodes) {
    parts.push(renderNode(node, scene.theme));
  }
  parts.push("</svg>");
  return parts.join("");
}

function renderNode(node: PlacedNode, theme: Theme): string {
  const stroke = node.selected ? theme.edge : theme.border;
  const radius = node.variant === "card" ? 12 : 8;
  const lines: string[] = [
    `<g data-node-id="${escapeXml(node.id)}">`,
    `<rect x="${fmt(node.x)}" y="${fmt(node.y)}" width="${fmt(node.width)}" height="${fmt(node.height)}" rx="${radius}" fill="${theme.surface}" stroke="${stroke}" stroke-width="${STROKE}" />`,
  ];
  if (node.variant === "card") {
    lines.push(
      text(
        node.x + 12,
        node.y + 28,
        fit(node.label, node.width - 88),
        theme.foreground,
        14,
        "600",
      ),
      `<text x="${fmt(node.x + node.width - 12)}" y="${fmt(node.y + 28)}" text-anchor="end" fill="${theme.secondary}" font-family="ui-sans-serif, system-ui, sans-serif" font-size="12">${escapeXml(capitalize(node.kind))}</text>`,
      text(
        node.x + 12,
        node.y + 52,
        fit(node.summary ?? "No summary", node.width - 24),
        theme.secondary,
        12,
        "400",
      ),
    );
    if (node.links.length === 0) {
      lines.push(text(node.x + 12, node.y + 84, "No links", theme.secondary, 11, "400"));
    } else {
      node.links.forEach((link, index) => {
        lines.push(
          `<text data-edge-id="${escapeXml(link.id)}" x="${fmt(node.x + 12)}" y="${fmt(node.y + 84 + index * 16)}" fill="${theme.secondary}" font-family="ui-sans-serif, system-ui, sans-serif" font-size="11">${escapeXml(fit(link.text, node.width - 24))}</text>`,
        );
      });
    }
  } else {
    const block = node.summary ? 36 : 20;
    const top = node.y + node.height / 2 - block / 2;
    lines.push(
      text(
        node.x + 12,
        top + 12,
        fit(node.label, node.width - 24),
        theme.foreground,
        14,
        "500",
      ),
      text(node.x + 12, top + 28, capitalize(node.kind), theme.secondary, 11, "400"),
    );
    if (node.summary) {
      lines.push(
        text(
          node.x + 12,
          top + 44,
          fit(node.summary, node.width - 24),
          theme.secondary,
          11,
          "400",
        ),
      );
    }
  }
  lines.push("</g>");
  return lines.join("");
}

function text(
  x: number,
  y: number,
  value: string,
  fill: string,
  size: number,
  weight: string,
): string {
  return `<text x="${fmt(x)}" y="${fmt(y)}" fill="${fill}" font-family="ui-sans-serif, system-ui, sans-serif" font-size="${size}" font-weight="${weight}">${escapeXml(value)}</text>`;
}

function fit(value: string, maxWidth: number): string {
  const maxChars = Math.max(1, Math.floor(maxWidth / LABEL_CHAR));
  if (value.length <= maxChars) {
    return value;
  }
  return `${value.slice(0, Math.max(1, maxChars - 1))}…`;
}

function capitalize(value: string): string {
  if (!value) {
    return value;
  }
  return value.charAt(0).toUpperCase() + value.slice(1);
}

function escapeXml(value: string): string {
  return value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function fmt(value: number): string {
  return Number(value.toFixed(2)).toString();
}
