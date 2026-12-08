import { describe, expect, it } from "vitest";
import { IMPLEMENTED_COMMANDS, TAURI_COMMANDS, commandNamesMatchMap } from "./commands";

describe("Tauri command catalog", () => {
  it("stays aligned with the command map", () => {
    expect(commandNamesMatchMap).toEqual([true, true]);
  });

  it("implements only get_app_info in this revision", () => {
    expect([...IMPLEMENTED_COMMANDS]).toEqual(["get_app_info"]);
    expect(Object.values(TAURI_COMMANDS)).toContain("get_app_info");
  });
});
