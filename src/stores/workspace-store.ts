import { create } from "zustand";
import { createId } from "@/lib/files";
import {
  workspaceSchema,
  type DetailLevel,
  type VisualizationPreference,
  type Workspace,
} from "@/types/workspace";

const STORAGE_KEY = "weivgraph.workspaces";

function loadWorkspaces(): Workspace[] {
  if (typeof window === "undefined") return [];
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw) as unknown;
    if (!Array.isArray(parsed)) return [];
    return parsed
      .map((item) => workspaceSchema.safeParse(item))
      .filter((r) => r.success)
      .map((r) => r.data);
  } catch {
    return [];
  }
}

function saveWorkspaces(workspaces: Workspace[]) {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(workspaces));
  } catch {
    // Ignore quota errors
  }
}

type CreateWorkspaceInput = {
  title: string;
  description?: string;
  visualizationPreference: VisualizationPreference;
  detailLevel: DetailLevel;
  sourceCount: number;
};

type WorkspaceStore = {
  workspaces: Workspace[];
  hydrated: boolean;
  hydrate: () => void;
  createWorkspace: (input: CreateWorkspaceInput) => Workspace;
  renameWorkspace: (id: string, title: string) => void;
  duplicateWorkspace: (id: string) => Workspace | null;
  toggleFavorite: (id: string) => void;
  deleteWorkspace: (id: string) => void;
  touchWorkspace: (id: string) => void;
};

export const useWorkspaceStore = create<WorkspaceStore>((set, get) => ({
  workspaces: [],
  hydrated: false,
  hydrate: () => {
    if (get().hydrated) return;
    set({ workspaces: loadWorkspaces(), hydrated: true });
  },
  createWorkspace: (input) => {
    const now = new Date().toISOString();
    const workspace: Workspace = {
      id: createId(),
      title: input.title.trim() || "Untitled workspace",
      description: input.description?.trim() ?? "",
      favorite: false,
      visualizationPreference: input.visualizationPreference,
      detailLevel: input.detailLevel,
      sourceCount: input.sourceCount,
      createdAt: now,
      updatedAt: now,
    };
    set((state) => {
      const workspaces = [workspace, ...state.workspaces];
      saveWorkspaces(workspaces);
      return { workspaces };
    });
    return workspace;
  },
  renameWorkspace: (id, title) => {
    const nextTitle = title.trim();
    if (!nextTitle) return;
    set((state) => {
      const workspaces = state.workspaces.map((w) =>
        w.id === id
          ? { ...w, title: nextTitle, updatedAt: new Date().toISOString() }
          : w,
      );
      saveWorkspaces(workspaces);
      return { workspaces };
    });
  },
  duplicateWorkspace: (id) => {
    const source = get().workspaces.find((w) => w.id === id);
    if (!source) return null;
    const now = new Date().toISOString();
    const copy: Workspace = {
      ...source,
      id: createId(),
      title: `${source.title} copy`,
      favorite: false,
      createdAt: now,
      updatedAt: now,
    };
    set((state) => {
      const workspaces = [copy, ...state.workspaces];
      saveWorkspaces(workspaces);
      return { workspaces };
    });
    return copy;
  },
  toggleFavorite: (id) => {
    set((state) => {
      const workspaces = state.workspaces.map((w) =>
        w.id === id
          ? { ...w, favorite: !w.favorite, updatedAt: new Date().toISOString() }
          : w,
      );
      saveWorkspaces(workspaces);
      return { workspaces };
    });
  },
  deleteWorkspace: (id) => {
    set((state) => {
      const workspaces = state.workspaces.filter((w) => w.id !== id);
      saveWorkspaces(workspaces);
      return { workspaces };
    });
  },
  touchWorkspace: (id) => {
    set((state) => {
      const workspaces = state.workspaces.map((w) =>
        w.id === id ? { ...w, updatedAt: new Date().toISOString() } : w,
      );
      saveWorkspaces(workspaces);
      return { workspaces };
    });
  },
}));
