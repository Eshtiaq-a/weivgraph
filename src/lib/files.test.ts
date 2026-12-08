import { describe, expect, it } from "vitest";
import { formatBytes, validateDocumentFile, validateImageFile } from "./files";

function file(name: string, type: string, size: number) {
  const blob = new Blob([new Uint8Array(Math.max(size, 1))], { type });
  return new File([blob], name, { type });
}

describe("file validation", () => {
  it("accepts supported images under the size limit", () => {
    const result = validateImageFile(file("shot.png", "image/png", 1024));
    expect(result.ok).toBe(true);
  });

  it("rejects unsupported image types", () => {
    const result = validateImageFile(file("x.gif", "image/gif", 1024));
    expect(result.ok).toBe(false);
    if (!result.ok) expect(result.error).toBe("unsupported_type");
  });

  it("accepts pdf and docx", () => {
    expect(validateDocumentFile(file("a.pdf", "application/pdf", 2048)).ok).toBe(true);
    expect(
      validateDocumentFile(
        file(
          "a.docx",
          "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
          2048,
        ),
      ).ok,
    ).toBe(true);
  });

  it("formats byte sizes", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(2048)).toBe("2.0 KB");
  });
});
