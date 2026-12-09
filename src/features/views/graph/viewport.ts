export const PAN_STEP = 120;
export const ZOOM_FACTOR = 1.25;
export const MIN_ZOOM = 0.15;
export const MAX_ZOOM = 2.5;

export type Viewport = {
  x: number;
  y: number;
  zoom: number;
};

export type PanDirection = "left" | "right" | "up" | "down";

/** Move the view in that direction. Positive x shows content that was off the left. */
export function panViewport(
  viewport: Viewport,
  direction: PanDirection,
  step = PAN_STEP,
): Viewport {
  switch (direction) {
    case "left":
      return { ...viewport, x: viewport.x + step };
    case "right":
      return { ...viewport, x: viewport.x - step };
    case "up":
      return { ...viewport, y: viewport.y + step };
    case "down":
      return { ...viewport, y: viewport.y - step };
  }
}

export function zoomViewport(viewport: Viewport, direction: "in" | "out"): Viewport {
  const next =
    direction === "in" ? viewport.zoom * ZOOM_FACTOR : viewport.zoom / ZOOM_FACTOR;
  return {
    ...viewport,
    zoom: Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, next)),
  };
}
