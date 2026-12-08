import { describe, expect, it } from "vitest";
import { LIMITS } from "@/domain";
import {
  base64ToBytes,
  blobToBase64,
  bytesToBase64,
  deriveNoteTitle,
  isApiKeyError,
  isEditableTarget,
  isImportableFileName,
  pastedScreenshotFileName,
} from "./file-bytes";

describe("file-bytes utilities", () => {
  it("encodes and decodes empty and small byte buffers cleanly", () => {
    expect(bytesToBase64(new Uint8Array(0))).toBe("");
    expect(base64ToBytes("")).toEqual(new Uint8Array(0));

    const sample = new Uint8Array(new TextEncoder().encode("WeivGraph visual knowledge space"));
    const encoded = bytesToBase64(sample);
    expect(encoded).toBe(btoa("WeivGraph visual knowledge space"));
    expect(base64ToBytes(encoded)).toEqual(sample);
    expect(base64ToBytes(`data:text/plain;base64,${encoded}`)).toEqual(sample);
  });

  it("handles large multi-chunk buffers (> 64 KB) without call stack overflow", () => {
    const length = 96_000;
    const large = new Uint8Array(length);
    for (let i = 0; i < length; i += 1) {
      large[i] = (i * 31) % 256;
    }

    const encoded = bytesToBase64(large);
    expect(encoded.length).toBeGreaterThan(120_000);

    const roundTrip = base64ToBytes(encoded);
    expect(roundTrip.byteLength).toBe(length);
    expect(roundTrip[0]).toBe(large[0]);
    expect(roundTrip[40_000]).toBe(large[40_000]);
    expect(roundTrip[length - 1]).toBe(large[length - 1]);
  });

  it("converts a Blob/File to base64 and enforces empty / max-size bounds", async () => {
    const payload = new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]);
    const file = new File([payload], "slide.png", { type: "image/png" });
    const encoded = await blobToBase64(file);
    expect(base64ToBytes(encoded)).toEqual(payload);

    const empty = new Blob([], { type: "image/png" });
    await expect(blobToBase64(empty)).rejects.toThrow(/empty/i);

    const oversized = {
      size: LIMITS.maxImportFileBytes + 1,
      type: "application/pdf",
      arrayBuffer: async () => new ArrayBuffer(0),
    } as unknown as Blob;
    await expect(blobToBase64(oversized)).rejects.toThrow(/limit/i);
  });

  it("validates importable extensions and generates timestamped paste filenames", () => {
    expect(isImportableFileName("paper.pdf")).toBe(true);
    expect(isImportableFileName("/Users/demo/Desktop/Screen Shot.PNG")).toBe(true);
    expect(isImportableFileName("notes.markdown")).toBe(true);
    expect(isImportableFileName("archive.zip")).toBe(false);
    expect(isImportableFileName(".hidden")).toBe(false);

    const fixed = new Date("2026-12-08T10:08:27.000Z");
    expect(pastedScreenshotFileName("image/png", fixed)).toMatch(
      /^Screenshot-paste-2026-12-08T10-08-27-000\.png$/,
    );
    expect(pastedScreenshotFileName("image/jpeg", fixed)).toMatch(/\.jpg$/);
    expect(pastedScreenshotFileName("image/webp", fixed)).toMatch(/\.webp$/);
  });

  it("derives note titles from explicit input, first markdown line, or timestamp", () => {
    expect(deriveNoteTitle("  Lecture 4: Transformers  ", "Body text")).toBe(
      "Lecture 4: Transformers",
    );
    expect(deriveNoteTitle("", "\n## Self-Attention Mechanism\nQueries, keys, values")).toBe(
      "Self-Attention Mechanism",
    );
    const fixed = new Date("2026-12-08T10:15:00.000Z");
    expect(deriveNoteTitle("   ", "   \n  ", fixed)).toBe("Quick Note — 2026-12-08 10:15");
  });

  it("detects editable DOM targets and API key error messages", () => {
    const input = document.createElement("input");
    const textarea = document.createElement("textarea");
    const div = document.createElement("div");
    expect(isEditableTarget(input)).toBe(true);
    expect(isEditableTarget(textarea)).toBe(true);
    expect(isEditableTarget(div)).toBe(false);
    expect(isEditableTarget(null)).toBe(false);

    expect(isApiKeyError("NVIDIA NIM API key is not configured in Keychain")).toBe(true);
    expect(isApiKeyError("Network timeout while reaching endpoint")).toBe(false);
  });
});
