import type { Workspace } from "@/types/workspace";

export type WorkspaceSort = "modified" | "created" | "alphabetical";

export function filterWorkspaces(
  workspaces: Workspace[],
  options: {
    query: string;
    favoritesOnly?: boolean;
    recentOnly?: boolean;
    recentLimit?: number;
  },
): Workspace[] {
  const q = options.query.trim().toLowerCase();
  let list = [...workspaces];

  if (options.favoritesOnly) {
    list = list.filter((w) => w.favorite);
  }

  if (q) {
    list = list.filter(
      (w) =>
        w.title.toLowerCase().includes(q) ||
        w.description.toLowerCase().includes(q),
    );
  }

  if (options.recentOnly) {
    list = [...list]
      .sort((a, b) => b.updatedAt.localeCompare(a.updatedAt))
      .slice(0, options.recentLimit ?? 8);
  }

  return list;
}

export function sortWorkspaces(
  workspaces: Workspace[],
  sort: WorkspaceSort,
): Workspace[] {
  const list = [...workspaces];
  switch (sort) {
    case "created":
      return list.sort((a, b) => b.createdAt.localeCompare(a.createdAt));
    case "alphabetical":
      return list.sort((a, b) => a.title.localeCompare(b.title));
    case "modified":
    default:
      return list.sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
  }
}

export function formatRelativeDate(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return "Unknown";
  return new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(date);
}

export function visualizationLabel(
  value: Workspace["visualizationPreference"],
): string {
  switch (value) {
    case "automatic":
      return "Automatic";
    case "mind_map":
      return "Mind Map";
    case "tree":
      return "Tree";
    case "knowledge_graph":
      return "Knowledge Graph";
    case "concept_cards":
      return "Concept Cards";
  }
}
