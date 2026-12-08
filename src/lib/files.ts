export const IMAGE_ACCEPT = ".png,.jpg,.jpeg,.webp";
export const DOCUMENT_ACCEPT = ".pdf,.docx";
export const IMAGE_MIME = new Set(["image/png", "image/jpeg", "image/webp"]);
export const DOCUMENT_EXT = new Set([".pdf", ".docx"]);

/** Soft limits for UI validation (processing comes later). */
export const MAX_IMAGE_BYTES = 15 * 1024 * 1024;
export const MAX_DOCUMENT_BYTES = 25 * 1024 * 1024;

export type FileValidationError =
  | "unsupported_type"
  | "too_large"
  | "empty";

export type FileValidationResult =
  | { ok: true; kind: "image" | "document" }
  | { ok: false; error: FileValidationError; message: string };

function extensionOf(name: string): string {
  const idx = name.lastIndexOf(".");
  return idx >= 0 ? name.slice(idx).toLowerCase() : "";
}

export function validateImageFile(file: File): FileValidationResult {
  if (file.size <= 0) {
    return { ok: false, error: "empty", message: "The selected file is empty." };
  }
  const ext = extensionOf(file.name);
  const mimeOk = IMAGE_MIME.has(file.type) || [".png", ".jpg", ".jpeg", ".webp"].includes(ext);
  if (!mimeOk) {
    return {
      ok: false,
      error: "unsupported_type",
      message: `${file.name} is not a supported image (PNG, JPG, JPEG, WEBP).`,
    };
  }
  if (file.size > MAX_IMAGE_BYTES) {
    return {
      ok: false,
      error: "too_large",
      message: `${file.name} exceeds the 15 MB image limit.`,
    };
  }
  return { ok: true, kind: "image" };
}

export function validateDocumentFile(file: File): FileValidationResult {
  if (file.size <= 0) {
    return { ok: false, error: "empty", message: "The selected file is empty." };
  }
  const ext = extensionOf(file.name);
  const mimeOk =
    file.type === "application/pdf" ||
    file.type ===
      "application/vnd.openxmlformats-officedocument.wordprocessingml.document" ||
    DOCUMENT_EXT.has(ext);
  if (!mimeOk) {
    return {
      ok: false,
      error: "unsupported_type",
      message: `${file.name} is not a supported document (PDF, DOCX).`,
    };
  }
  if (file.size > MAX_DOCUMENT_BYTES) {
    return {
      ok: false,
      error: "too_large",
      message: `${file.name} exceeds the 25 MB document limit.`,
    };
  }
  return { ok: true, kind: "document" };
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function createId(): string {
  return crypto.randomUUID();
}
