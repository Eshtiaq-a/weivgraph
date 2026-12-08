import { IMPORTABLE_EXTENSIONS } from "@/contracts/assist";
import { LIMITS } from "@/domain";

const CHUNK_SIZE = 0x8000;

/**
 * Encode raw bytes to standard base64 without a `data:` prefix.
 * Uses chunked conversion so multi-megabyte PDFs and Retina screenshots
 * never overflow the JS call stack.
 */
export function bytesToBase64(bytes: Uint8Array): string {
  if (bytes.byteLength === 0) {
    return "";
  }
  const parts: string[] = [];
  for (let offset = 0; offset < bytes.byteLength; offset += CHUNK_SIZE) {
    const slice = bytes.subarray(offset, offset + CHUNK_SIZE);
    parts.push(String.fromCharCode(...slice));
  }
  return btoa(parts.join(""));
}

/**
 * Decode a base64 string (with or without a `data:...;base64,` prefix) back into bytes.
 */
export function base64ToBytes(input: string): Uint8Array {
  const commaIndex = input.indexOf(",");
  const raw = input.startsWith("data:") && commaIndex !== -1 ? input.slice(commaIndex + 1) : input;
  const cleaned = raw.trim();
  if (cleaned.length === 0) {
    return new Uint8Array(0);
  }
  const binary = atob(cleaned);
  const out = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) {
    out[i] = binary.charCodeAt(i);
  }
  return out;
}

async function readBlobArrayBuffer(blob: Blob): Promise<ArrayBuffer> {
  if (typeof blob.arrayBuffer === "function") {
    return blob.arrayBuffer();
  }
  return new Promise<ArrayBuffer>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      if (reader.result instanceof ArrayBuffer) {
        resolve(reader.result);
      } else {
        reject(new Error("Failed to read file bytes."));
      }
    };
    reader.onerror = () => reject(reader.error ?? new Error("Failed to read file bytes."));
    reader.readAsArrayBuffer(blob);
  });
}

/**
 * Validate size bounds against `LIMITS.maxImportFileBytes` and encode a `Blob` or `File` to base64.
 */
export async function blobToBase64(blob: Blob): Promise<string> {
  if (blob.size === 0) {
    throw new Error("Cannot import an empty file.");
  }
  if (blob.size > LIMITS.maxImportFileBytes) {
    const maxMb = Math.round(LIMITS.maxImportFileBytes / (1024 * 1024));
    throw new Error(`File exceeds the ${maxMb} MB import limit.`);
  }
  const buffer = await readBlobArrayBuffer(blob);
  return bytesToBase64(new Uint8Array(buffer));
}

const IMPORTABLE_SET = new Set<string>(IMPORTABLE_EXTENSIONS);

/** Check whether a filename or path has an importable extension. */
export function isImportableFileName(fileName: string): boolean {
  const trimmed = fileName.trim();
  const dot = trimmed.lastIndexOf(".");
  if (dot <= 0 || dot === trimmed.length - 1) {
    return false;
  }
  const ext = trimmed.slice(dot + 1).toLowerCase();
  return IMPORTABLE_SET.has(ext);
}

/** Generate a timestamped filename for a pasted clipboard image blob. */
export function pastedScreenshotFileName(mimeType: string, now: Date = new Date()): string {
  const lowered = mimeType.toLowerCase();
  let ext = "png";
  if (lowered.includes("jpeg") || lowered.includes("jpg")) {
    ext = "jpg";
  } else if (lowered.includes("webp")) {
    ext = "webp";
  }
  const stamp = now.toISOString().replace(/[:.]/g, "-").replace("Z", "");
  return `Screenshot-paste-${stamp}.${ext}`;
}

/**
 * Derive a clean note title up to `LIMITS.noteTitleMax` chars:
 * uses explicit title if provided, else first meaningful line of text, else a timestamped label.
 */
export function deriveNoteTitle(rawTitle: string, text: string, now: Date = new Date()): string {
  const explicit = rawTitle.trim();
  if (explicit.length > 0) {
    return explicit.slice(0, LIMITS.noteTitleMax);
  }
  const firstLine = text
    .split(/\r?\n/)
    .map((line) => line.replace(/^[#>*\-\s]+/, "").trim())
    .find((line) => line.length > 0);
  if (firstLine) {
    if (firstLine.length <= 72) {
      return firstLine.slice(0, LIMITS.noteTitleMax);
    }
    return `${firstLine.slice(0, 69).trimEnd()}…`;
  }
  const shortTime = now.toISOString().slice(0, 16).replace("T", " ");
  return `Quick Note — ${shortTime}`.slice(0, LIMITS.noteTitleMax);
}

/**
 * Returns true if the event target or focused element is a text-editing control
 * where native clipboard paste (`⌘V`) should not be intercepted.
 */
export function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) {
    return false;
  }
  const tag = target.tagName;
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") {
    return true;
  }
  if (target.isContentEditable) {
    return true;
  }
  return target.closest('[contenteditable="true"], [contenteditable=""]') !== null;
}

/** Detect errors caused by missing or rejected AI provider API keys. */
export function isApiKeyError(message: string | null | undefined): boolean {
  if (!message) {
    return false;
  }
  return /api[\s_-]*key|keychain|credential|unconfigured|not configured|no provider|missing key|401|403/i.test(
    message,
  );
}
