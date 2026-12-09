import { create } from "zustand";
import type { CaptureMode, ClipboardInputResult } from "@/contracts/assist";
import { WeivGraphError } from "@/contracts/errors";
import type { IngestionResult } from "@/contracts/ingestion";
import {
  DEFAULT_VIEW_MODE,
  LIMITS,
  diffGraphOps,
  type KnowledgeGraph,
  type Project,
  type ProjectSummary,
  type Source,
  type ViewMode,
} from "@/domain";
import { fixtureGraph } from "@/features/views/graph/fixture";
import { api, errorMessage, isTauri } from "@/services/api";

export type SaveStatus = "saved" | "saving" | "unsaved" | "error" | "local";

const EMPTY_NATIVE_BOOT_GRAPH: KnowledgeGraph = {
  projectId: "00000000-0000-4000-8000-000000000000",
  revision: 0,
  nodes: [],
  edges: [],
  layouts: [],
};

const LAST_PROJECT_STORAGE_KEY = "weivgraph:lastProjectId";

function readLastProjectId(): string | null {
  try {
    return window.localStorage.getItem(LAST_PROJECT_STORAGE_KEY);
  } catch {
    return null;
  }
}

function writeLastProjectId(projectId: string | null): void {
  try {
    if (projectId) {
      window.localStorage.setItem(LAST_PROJECT_STORAGE_KEY, projectId);
    } else {
      window.localStorage.removeItem(LAST_PROJECT_STORAGE_KEY);
    }
  } catch {
    // Ignore storage quota / private mode failures.
  }
}

type WorkspaceStore = {
  bootstrapped: boolean;
  loading: boolean;
  projects: ProjectSummary[];
  activeProject: Project | null;
  activeGraph: KnowledgeGraph;
  /** Monotonic key bumped whenever a different project is opened so the editor resets its history. */
  graphSessionKey: number;
  sources: Source[];
  saveStatus: SaveStatus;
  error: string | null;

  bootstrap: () => Promise<void>;
  refreshProjects: () => Promise<void>;
  createProject: (name: string) => Promise<Project | null>;
  openProject: (projectId: string) => Promise<void>;
  renameProject: (projectId: string, name: string) => Promise<void>;
  deleteProject: (projectId: string) => Promise<void>;
  setDefaultView: (viewMode: ViewMode) => Promise<void>;

  /** Called by the editor whenever the user or AI mutates the in-memory graph. */
  queueGraphSave: (next: KnowledgeGraph) => void;
  flushGraphSave: () => Promise<void>;

  // Sources & inputs
  refreshSources: () => Promise<void>;
  createNoteSource: (title: string, text: string) => Promise<IngestionResult | null>;
  importFilePaths: (paths: string[]) => Promise<IngestionResult[]>;
  importBytesSource: (fileName: string, dataBase64: string) => Promise<IngestionResult | null>;
  pickAndImportFiles: () => Promise<IngestionResult[]>;
  captureScreenshotSource: (
    mode: CaptureMode,
  ) => Promise<{ cancelled: boolean; unauthorized: boolean; result: IngestionResult | null }>;
  pasteFromClipboard: () => Promise<ClipboardInputResult | null>;
  removeSource: (sourceId: string) => Promise<void>;
  clearError: () => void;
};

let persistedSnapshot: KnowledgeGraph | null = null;
let pendingTarget: KnowledgeGraph | null = null;
let debounceTimer: ReturnType<typeof setTimeout> | null = null;
let savingPromise: Promise<void> | null = null;

export const useWorkspaceStore = create<WorkspaceStore>((set, get) => {
  async function drainSaveQueue(): Promise<void> {
    if (!isTauri()) {
      set({ saveStatus: "local" });
      return;
    }
    if (savingPromise) {
      return savingPromise;
    }

    savingPromise = (async () => {
      while (pendingTarget && persistedSnapshot) {
        const target = pendingTarget;
        if (target.projectId !== persistedSnapshot.projectId) {
          pendingTarget = null;
          break;
        }
        const ops = diffGraphOps(persistedSnapshot, target);
        if (ops.length === 0) {
          pendingTarget = null;
          set({ saveStatus: "saved" });
          break;
        }

        set({ saveStatus: "saving", error: null });
        try {
          let currentPersisted = persistedSnapshot;
          for (let i = 0; i < ops.length; i += LIMITS.maxPatchOps) {
            const slice = ops.slice(i, i + LIMITS.maxPatchOps);
            const res = await api.applyPatch({
              projectId: currentPersisted.projectId,
              baseRevision: currentPersisted.revision,
              ops: slice,
            });
            currentPersisted = res.graph;
            persistedSnapshot = currentPersisted;
          }

          if (pendingTarget === target) {
            pendingTarget = null;
          }

          const nodeCount = currentPersisted.nodes.length;
          const edgeCount = currentPersisted.edges.length;
          const nowIso = new Date().toISOString();
          set((state) => ({
            saveStatus: pendingTarget ? "saving" : "saved",
            projects: state.projects.map((p) =>
              p.id === currentPersisted.projectId
                ? { ...p, nodeCount, edgeCount, updatedAt: nowIso }
                : p,
            ),
          }));
        } catch (caught) {
          // If revision drifted externally, reload server graph baseline once and retry on next edit.
          if (caught instanceof WeivGraphError && caught.code === "conflict" && persistedSnapshot) {
            try {
              persistedSnapshot = await api.getGraph(persistedSnapshot.projectId);
            } catch {
              // Keep existing error handling below.
            }
          }
          pendingTarget = null;
          set({ saveStatus: "error", error: errorMessage(caught) });
          break;
        }
      }
    })().finally(() => {
      savingPromise = null;
    });

    return savingPromise;
  }

  return {
    bootstrapped: false,
    loading: false,
    projects: [],
    activeProject: null,
    activeGraph: isTauri() ? EMPTY_NATIVE_BOOT_GRAPH : fixtureGraph,
    graphSessionKey: 0,
    sources: [],
    saveStatus: isTauri() ? "saved" : "local",
    error: null,

    bootstrap: async () => {
      if (get().bootstrapped || get().loading) return;
      if (!isTauri()) {
        set({
          bootstrapped: true,
          loading: false,
          saveStatus: "local",
          activeGraph: isTauri() ? EMPTY_NATIVE_BOOT_GRAPH : fixtureGraph,
        });
        return;
      }

      set({ loading: true, error: null });
      try {
        let projects = await api.listProjects();
        if (projects.length === 0) {
          const created = await api.createProject("First Knowledge Space");
          projects = [
            {
              id: created.id,
              name: created.name,
              updatedAt: created.updatedAt,
              defaultView: created.defaultView,
              nodeCount: 0,
              edgeCount: 0,
            },
          ];
        }

        const remembered = readLastProjectId();
        const targetId =
          projects.find((p) => p.id === remembered)?.id ?? projects[0]!.id;
        const snapshot = await api.openProject(targetId);
        persistedSnapshot = snapshot.graph;
        pendingTarget = null;
        writeLastProjectId(snapshot.project.id);

        set((s) => ({
          bootstrapped: true,
          loading: false,
          projects,
          activeProject: snapshot.project,
          activeGraph: snapshot.graph,
          sources: snapshot.sources,
          graphSessionKey: s.graphSessionKey + 1,
          saveStatus: "saved",
        }));
      } catch (caught) {
        set({
          bootstrapped: true,
          loading: false,
          error: errorMessage(caught),
        });
      }
    },

    refreshProjects: async () => {
      if (!isTauri()) return;
      const projects = await api.listProjects();
      set({ projects });
    },

    createProject: async (name) => {
      const trimmed = name.trim();
      if (!trimmed) return null;
      if (!isTauri()) {
        const fakeId = crypto.randomUUID();
        const now = new Date().toISOString();
        const project: Project = {
          id: fakeId,
          name: trimmed,
          createdAt: now,
          updatedAt: now,
          schemaVersion: 1,
          defaultView: DEFAULT_VIEW_MODE,
          revision: 0,
        };
        const empty: KnowledgeGraph = {
          projectId: fakeId,
          revision: 0,
          nodes: [],
          edges: [],
          layouts: [],
        };
        set((s) => ({
          activeProject: project,
          activeGraph: empty,
          sources: [],
          graphSessionKey: s.graphSessionKey + 1,
          projects: [
            {
              id: fakeId,
              name: trimmed,
              updatedAt: now,
              defaultView: DEFAULT_VIEW_MODE,
              nodeCount: 0,
              edgeCount: 0,
            },
            ...s.projects,
          ],
        }));
        return project;
      }

      set({ error: null });
      try {
        await get().flushGraphSave();
        const created = await api.createProject(trimmed);
        await get().openProject(created.id);
        await get().refreshProjects();
        return created;
      } catch (caught) {
        set({ error: errorMessage(caught) });
        return null;
      }
    },

    openProject: async (projectId) => {
      if (!isTauri()) return;
      set({ loading: true, error: null });
      try {
        await get().flushGraphSave();
        const snapshot = await api.openProject(projectId);
        persistedSnapshot = snapshot.graph;
        pendingTarget = null;
        writeLastProjectId(snapshot.project.id);
        set((s) => ({
          loading: false,
          activeProject: snapshot.project,
          activeGraph: snapshot.graph,
          sources: snapshot.sources,
          graphSessionKey: s.graphSessionKey + 1,
          saveStatus: "saved",
        }));
      } catch (caught) {
        set({ loading: false, error: errorMessage(caught) });
      }
    },

    renameProject: async (projectId, name) => {
      const trimmed = name.trim();
      if (!trimmed) return;
      if (!isTauri()) {
        set((s) => ({
          projects: s.projects.map((p) => (p.id === projectId ? { ...p, name: trimmed } : p)),
          activeProject:
            s.activeProject?.id === projectId
              ? { ...s.activeProject, name: trimmed }
              : s.activeProject,
        }));
        return;
      }
      try {
        const updated = await api.renameProject(projectId, trimmed);
        set((s) => ({
          projects: s.projects.map((p) =>
            p.id === projectId ? { ...p, name: updated.name, updatedAt: updated.updatedAt } : p,
          ),
          activeProject: s.activeProject?.id === projectId ? updated : s.activeProject,
        }));
      } catch (caught) {
        set({ error: errorMessage(caught) });
      }
    },

    deleteProject: async (projectId) => {
      if (!isTauri()) return;
      try {
        if (pendingTarget?.projectId === projectId) {
          if (debounceTimer) {
            clearTimeout(debounceTimer);
            debounceTimer = null;
          }
          pendingTarget = null;
        }
        if (persistedSnapshot?.projectId === projectId) {
          persistedSnapshot = null;
        }
        await api.deleteProject(projectId);
        const remaining = await api.listProjects();
        if (remaining.length === 0) {
          const fresh = await api.createProject("Untitled Space");
          await get().openProject(fresh.id);
          await get().refreshProjects();
        } else if (get().activeProject?.id === projectId) {
          set({ projects: remaining });
          await get().openProject(remaining[0]!.id);
        } else {
          set({ projects: remaining });
        }
      } catch (caught) {
        set({ error: errorMessage(caught) });
      }
    },

    setDefaultView: async (viewMode) => {
      const active = get().activeProject;
      if (!active || !isTauri()) return;
      try {
        const updated = await api.setDefaultView(active.id, viewMode);
        set((s) => ({
          activeProject: updated,
          projects: s.projects.map((p) =>
            p.id === updated.id ? { ...p, defaultView: updated.defaultView } : p,
          ),
        }));
      } catch {
        // Non-fatal preference update.
      }
    },

    queueGraphSave: (next) => {
      set({ activeGraph: next });
      if (!isTauri()) {
        set({ saveStatus: "local" });
        return;
      }
      pendingTarget = next;
      set({ saveStatus: "unsaved" });
      if (debounceTimer) {
        clearTimeout(debounceTimer);
      }
      debounceTimer = setTimeout(() => {
        debounceTimer = null;
        void drainSaveQueue();
      }, 320);
    },

    flushGraphSave: async () => {
      if (debounceTimer) {
        clearTimeout(debounceTimer);
        debounceTimer = null;
      }
      await drainSaveQueue();
    },

    refreshSources: async () => {
      const active = get().activeProject;
      if (!active || !isTauri()) return;
      const sources = await api.listSources(active.id);
      set({ sources });
    },

    createNoteSource: async (title, text) => {
      const active = get().activeProject;
      if (!active || !isTauri()) return null;
      try {
        const res = await api.createNote(active.id, title, text);
        await get().refreshSources();
        return res;
      } catch (caught) {
        set({ error: errorMessage(caught) });
        return null;
      }
    },

    importFilePaths: async (paths) => {
      const active = get().activeProject;
      if (!active || !isTauri() || paths.length === 0) return [];
      try {
        const results = await api.importPaths(active.id, paths);
        await get().refreshSources();
        return results;
      } catch (caught) {
        set({ error: errorMessage(caught) });
        return [];
      }
    },

    importBytesSource: async (fileName, dataBase64) => {
      const active = get().activeProject;
      if (!active || !isTauri()) return null;
      try {
        const res = await api.importBytes(active.id, fileName, dataBase64);
        await get().refreshSources();
        return res;
      } catch (caught) {
        set({ error: errorMessage(caught) });
        return null;
      }
    },

    pickAndImportFiles: async () => {
      const active = get().activeProject;
      if (!active || !isTauri()) return [];
      try {
        const results = await api.pickAndImport(active.id);
        if (results.length > 0) {
          await get().refreshSources();
        }
        return results;
      } catch (caught) {
        set({ error: errorMessage(caught) });
        return [];
      }
    },

    captureScreenshotSource: async (mode) => {
      const active = get().activeProject;
      if (!active || !isTauri()) {
        return { cancelled: true, unauthorized: false, result: null };
      }
      try {
        const res = await api.captureScreenshot(active.id, mode);
        if (!res.cancelled && res.result) {
          await get().refreshSources();
        }
        return { cancelled: res.cancelled, unauthorized: false, result: res.result };
      } catch (caught) {
        if (caught instanceof WeivGraphError && caught.code === "unauthorized") {
          return { cancelled: false, unauthorized: true, result: null };
        }
        set({ error: errorMessage(caught) });
        return { cancelled: false, unauthorized: false, result: null };
      }
    },

    pasteFromClipboard: async () => {
      const active = get().activeProject;
      if (!active || !isTauri()) {
        return null;
      }
      try {
        const res = await api.readClipboardInput(active.id);
        if (res.kind === "image" && res.result) {
          await get().refreshSources();
        }
        return res;
      } catch (caught) {
        set({ error: errorMessage(caught) });
        return null;
      }
    },

    removeSource: async (sourceId) => {
      if (!isTauri()) return;
      try {
        await api.deleteSource(sourceId);
        set((s) => ({ sources: s.sources.filter((src) => src.id !== sourceId) }));
      } catch (caught) {
        set({ error: errorMessage(caught) });
      }
    },

    clearError: () => set({ error: null }),
  };
});
