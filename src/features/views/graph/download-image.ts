import type { ImageExportFile } from "./image-export";

/** Starts a real browser download. Call this only after the file bytes exist. */
export function downloadImageFile(file: ImageExportFile): void {
  const blob = new Blob([file.bytes], { type: file.mimeType });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = file.filename;
  anchor.rel = "noopener";
  document.body.append(anchor);
  anchor.click();
  anchor.remove();
  URL.revokeObjectURL(url);
}
