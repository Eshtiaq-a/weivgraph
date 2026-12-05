import { describe, expect, it } from "vitest";
import { WeivGraphError, parseCommandError } from "./errors";

describe("parseCommandError", () => {
  it("parses a JSON host payload", () => {
    const error = parseCommandError(
      JSON.stringify({ code: "not_found", message: "missing project" }),
    );
    expect(error).toEqual({
      code: "not_found",
      message: "missing project",
      details: null,
    });
  });

  it("parses an already-decoded payload", () => {
    const error = parseCommandError({
      code: "conflict",
      message: "stale revision",
      details: { revision: 3 },
    });
    expect(error.code).toBe("conflict");
    expect(error.details).toEqual({ revision: 3 });
  });

  it("wraps unknown failures as internal", () => {
    const error = parseCommandError(new Error("ipc down"));
    expect(error).toEqual({
      code: "internal",
      message: "ipc down",
      details: null,
    });
  });

  it("preserves the code on WeivGraphError", () => {
    const error = new WeivGraphError({
      code: "invariant",
      message: "broken",
      details: null,
    });
    expect(error).toBeInstanceOf(Error);
    expect(error.code).toBe("invariant");
    expect(parseCommandError(error)).toEqual({
      code: "invariant",
      message: "broken",
      details: null,
    });
  });
});
