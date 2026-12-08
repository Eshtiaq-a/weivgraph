import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { inflateSync } from "node:zlib";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { GraphExportDialog } from "./export-dialog";
import {
  graphImageExportService,
  type ImageExportFile,
  type ScreenGraph,
} from "./image-export";
import { GraphWorkspace } from "./graph-workspace";

class ResizeObserverStub {
  observe(): void {}
  unobserve(): void {}
  disconnect(): void {}
}

class DOMMatrixReadOnlyStub {
  m22 = 1;
  constructor(_transform?: string) {}
}

const graph: ScreenGraph = {
  mode: "mind_map",
  nodes: [
    {
      id: "a",
      x: 0,
      y: 0,
      width: 180,
      height: 80,
      label: "Photosynthesis",
      kind: "concept",
      summary: "Converts light",
      variant: "concept",
      selected: true,
      links: [],
      flow: "around",
    },
    {
      id: "b",
      x: 280,
      y: 40,
      width: 180,
      height: 80,
      label: "Chlorophyll",
      kind: "concept",
      summary: null,
      variant: "concept",
      selected: false,
      links: [],
      flow: "around",
    },
  ],
  edges: [
    {
      id: "edge-1",
      source: "a",
      target: "b",
      label: "parent",
      curve: "bezier",
      selected: false,
    },
  ],
};

describe("graph export dialog", () => {
  beforeEach(() => {
    vi.stubGlobal("ResizeObserver", ResizeObserverStub);
    vi.stubGlobal("DOMMatrixReadOnly", DOMMatrixReadOnlyStub);
  });

  it("downloads an SVG of the labels and edges", async () => {
    const user = userEvent.setup();
    const saved: ImageExportFile[] = [];
    render(
      <GraphExportDialog
        open
        onOpenChange={() => undefined}
        capture={() => graph}
        service={graphImageExportService}
        save={(file) => saved.push(file)}
      />,
    );

    await user.click(
      within(screen.getByRole("dialog")).getByRole("button", { name: "Export" }),
    );

    expect(saved).toHaveLength(1);
    const file = saved[0];
    expect(file?.bytes.byteLength).toBeGreaterThan(0);
    const svg = new TextDecoder().decode(file?.bytes);
    expect(svg).toContain("Photosynthesis");
    expect(svg).toContain("Chlorophyll");
    expect(svg).toContain('data-edge-id="edge-1"');
    expect(svg).toContain(">parent</text>");
    expect(svg).toContain('data-export-background="light"');
    expect(screen.getByRole("status")).toHaveTextContent(
      `Downloaded weivgraph-mind-map.svg (${file?.width}×${file?.height}).`,
    );

    await user.click(screen.getByRole("radio", { name: "Transparent" }));
    await user.clear(screen.getByLabelText("Padding"));
    await user.type(screen.getByLabelText("Padding"), "8");
    await user.click(
      within(screen.getByRole("dialog")).getByRole("button", { name: "Export" }),
    );

    const second = saved[1];
    const clear = new TextDecoder().decode(second?.bytes);
    expect(clear).not.toContain("data-export-background");
    expect(clear).toContain('data-edge-id="edge-1"');
    expect(second?.width).toBe((file?.width ?? 0) - 48);
    expect(second?.height).toBe((file?.height ?? 0) - 48);
  });

  it("downloads a PNG with the reported dimensions", async () => {
    const user = userEvent.setup();
    const saved: ImageExportFile[] = [];
    render(
      <GraphExportDialog
        open
        onOpenChange={() => undefined}
        capture={() => graph}
        service={graphImageExportService}
        save={(file) => saved.push(file)}
      />,
    );

    await user.click(screen.getByRole("radio", { name: "PNG" }));
    await user.click(
      within(screen.getByRole("dialog")).getByRole("button", { name: "Export" }),
    );

    const file = saved[0];
    expect(file?.format).toBe("png");
    expect(file?.bytes.byteLength).toBeGreaterThan(0);
    const image = readPng(file?.bytes ?? new Uint8Array());
    expect(image.width).toBe(file?.width);
    expect(image.height).toBe(file?.height);
    const inflated = image.pixels;
    expect(inflated).toBe((file?.height ?? 0) * ((file?.width ?? 0) * 4 + 1));
    expect(screen.getByRole("status")).toHaveTextContent(
      `Downloaded weivgraph-mind-map.png (${file?.width}×${file?.height}).`,
    );
  });

  it("shows an error and does not save when no node is selected", async () => {
    const user = userEvent.setup();
    const saved: ImageExportFile[] = [];
    render(
      <GraphExportDialog
        open
        onOpenChange={() => undefined}
        capture={() => ({
          ...graph,
          nodes: graph.nodes.map((node) => ({ ...node, selected: false })),
        })}
        service={graphImageExportService}
        save={(file) => saved.push(file)}
      />,
    );

    await user.click(screen.getByRole("radio", { name: "Selected nodes" }));
    await user.click(
      within(screen.getByRole("dialog")).getByRole("button", { name: "Export" }),
    );

    expect(saved).toHaveLength(0);
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Select at least one node to export.",
    );
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });

  it("exports the graph that is on the workspace canvas", async () => {
    const blobs: Blob[] = [];
    const urlApi = URL as unknown as {
      createObjectURL?: (blob: Blob) => string;
      revokeObjectURL?: (url: string) => void;
    };
    const previousCreate = urlApi.createObjectURL;
    const previousRevoke = urlApi.revokeObjectURL;
    urlApi.createObjectURL = (blob: Blob) => {
      blobs.push(blob);
      return "blob:graph";
    };
    urlApi.revokeObjectURL = () => undefined;
    const click = vi
      .spyOn(HTMLAnchorElement.prototype, "click")
      .mockImplementation(() => undefined);
    const user = userEvent.setup();

    try {
      render(<GraphWorkspace />);
      expect(await screen.findAllByText("Photosynthesis")).not.toHaveLength(0);
      await user.click(screen.getByRole("button", { name: "Export" }));
      await user.click(
        within(screen.getByRole("dialog")).getByRole("button", { name: "Export" }),
      );

      expect(blobs).toHaveLength(1);
      const svg = await readBlob(blobs[0]);
      expect(svg).toContain("Photosynthesis");
      expect(svg).toContain("Chlorophyll");
      expect(svg).toContain('data-edge-id="44444444-4444-4444-8444-444444444444"');
      expect(svg).toContain(">parent</text>");
      expect(screen.getByRole("status")).toHaveTextContent(
        /Downloaded weivgraph-knowledge-graph\.svg/,
      );
    } finally {
      urlApi.createObjectURL = previousCreate;
      urlApi.revokeObjectURL = previousRevoke;
      click.mockRestore();
    }
  });
});

function readBlob(blob: Blob | undefined): Promise<string> {
  if (!blob) {
    return Promise.resolve("");
  }
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(reader.error);
    reader.readAsText(blob);
  });
}

function readPng(bytes: Uint8Array): { width: number; height: number; pixels: number } {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  expect(Array.from(bytes.subarray(0, 8))).toEqual([137, 80, 78, 71, 13, 10, 26, 10]);
  let offset = 8;
  let width = 0;
  let height = 0;
  let pixels = 0;
  while (offset + 8 <= bytes.length) {
    const length = view.getUint32(offset);
    const type = new TextDecoder().decode(bytes.subarray(offset + 4, offset + 8));
    const data = bytes.subarray(offset + 8, offset + 8 + length);
    if (type === "IHDR") {
      const header = new DataView(data.buffer, data.byteOffset, data.byteLength);
      width = header.getUint32(0);
      height = header.getUint32(4);
    }
    if (type === "IDAT") {
      pixels = inflateSync(Buffer.from(data)).length;
    }
    offset += 12 + length;
    if (type === "IEND") {
      break;
    }
  }
  return { width, height, pixels };
}
