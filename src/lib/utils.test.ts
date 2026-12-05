import { describe, expect, it } from "vitest";
import { cn } from "./utils";

describe("cn", () => {
  it("merges class names and resolves Tailwind conflicts", () => {
    const maybeHidden = false;
    expect(cn("px-2", "px-4", maybeHidden && "hidden", "text-sm")).toBe("px-4 text-sm");
  });
});
