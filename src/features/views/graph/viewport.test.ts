import { describe, expect, it } from "vitest";
import {
  MAX_ZOOM,
  MIN_ZOOM,
  PAN_STEP,
  ZOOM_FACTOR,
  panViewport,
  zoomViewport,
} from "./viewport";

const start = { x: 10, y: 20, zoom: 1 };

describe("graph viewport", () => {
  it("pans by a fixed step in each direction", () => {
    expect(panViewport(start, "left")).toEqual({ x: 10 + PAN_STEP, y: 20, zoom: 1 });
    expect(panViewport(start, "right")).toEqual({ x: 10 - PAN_STEP, y: 20, zoom: 1 });
    expect(panViewport(start, "up")).toEqual({ x: 10, y: 20 + PAN_STEP, zoom: 1 });
    expect(panViewport(start, "down")).toEqual({ x: 10, y: 20 - PAN_STEP, zoom: 1 });
  });

  it("zooms around the current pan and stays inside the limits", () => {
    const closer = zoomViewport(start, "in");
    expect(closer.x).toBe(10);
    expect(closer.y).toBe(20);
    expect(closer.zoom).toBeCloseTo(ZOOM_FACTOR);

    let zoomed = start;
    for (let step = 0; step < 20; step += 1) {
      zoomed = zoomViewport(zoomed, "in");
    }
    expect(zoomed.zoom).toBe(MAX_ZOOM);

    zoomed = start;
    for (let step = 0; step < 20; step += 1) {
      zoomed = zoomViewport(zoomed, "out");
    }
    expect(zoomed.zoom).toBe(MIN_ZOOM);
  });
});
