import { describe, expect, it } from "vitest";
import { filterWorkspaces, sortWorkspaces } from "./workspaces";
import type { Workspace } from "@/types/workspace";

const sample: Workspace[] = [
  {
    id: "11111111-1111-4111-8111-111111111111",
    title: "Quantum notes",
    description: "Physics fragments",
    favorite: true,
    visualizationPreference: "mind_map",
    detailLevel: "balanced",
    sourceCount: 2,
    createdAt: "2026-01-01T10:00:00.000Z",
    updatedAt: "2026-01-03T10:00:00.000Z",
  },
  {
    id: "22222222-2222-4222-8222-222222222222",
    title: "Alpha project",
    description: "Startup ideas",
    favorite: false,
    visualizationPreference: "tree",
    detailLevel: "simple",
    sourceCount: 1,
    createdAt: "2026-01-02T10:00:00.000Z",
    updatedAt: "2026-01-02T12:00:00.000Z",
  },
];

describe("workspace list helpers", () => {
  it("filters by case-insensitive query across title and description", () => {
    expect(filterWorkspaces(sample, { query: "quantum" })).toHaveLength(1);
    expect(filterWorkspaces(sample, { query: "STARTUP" })).toHaveLength(1);
  });

  it("filters favorites", () => {
    expect(filterWorkspaces(sample, { query: "", favoritesOnly: true })).toHaveLength(1);
  });

  it("sorts alphabetically", () => {
    const sorted = sortWorkspaces(sample, "alphabetical");
    expect(sorted[0]?.title).toBe("Alpha project");
  });
});
