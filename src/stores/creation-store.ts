import { create } from "zustand";
import { createId } from "@/lib/files";
import type { DetailLevel, VisualizationPreference } from "@/types/workspace";
import type { GenerationRequest } from "@/types/generation";

export type StagedFile = {
  id: string;
  kind: "image" | "document";
  name: string;
  mimeType: string;
  sizeBytes: number;
  previewUrl?: string;
  status: "ready" | "invalid";
  error?: string;
};

type CreationStore = {
  title: string;
  thoughts: string;
  images: StagedFile[];
  documents: StagedFile[];
  visualizationPreference: VisualizationPreference;
  detailLevel: DetailLevel;
  lastPreparedRequest: GenerationRequest | null;
  generationNotice: string | null;
  setTitle: (title: string) => void;
  setThoughts: (thoughts: string) => void;
  setVisualizationPreference: (value: VisualizationPreference) => void;
  setDetailLevel: (value: DetailLevel) => void;
  addImages: (files: StagedFile[]) => void;
  addDocuments: (files: StagedFile[]) => void;
  removeImage: (id: string) => void;
  removeDocument: (id: string) => void;
  clearNotice: () => void;
  reset: () => void;
  hasValidInput: () => boolean;
  prepareGenerationRequest: () =>
    | { ok: true; request: GenerationRequest }
    | { ok: false; message: string };
};

const initialState = {
  title: "",
  thoughts: "",
  images: [] as StagedFile[],
  documents: [] as StagedFile[],
  visualizationPreference: "automatic" as VisualizationPreference,
  detailLevel: "balanced" as DetailLevel,
  lastPreparedRequest: null as GenerationRequest | null,
  generationNotice: null as string | null,
};

export const useCreationStore = create<CreationStore>((set, get) => ({
  ...initialState,
  setTitle: (title) => set({ title }),
  setThoughts: (thoughts) => set({ thoughts }),
  setVisualizationPreference: (visualizationPreference) =>
    set({ visualizationPreference }),
  setDetailLevel: (detailLevel) => set({ detailLevel }),
  addImages: (files) =>
    set((state) => ({ images: [...state.images, ...files] })),
  addDocuments: (files) =>
    set((state) => ({ documents: [...state.documents, ...files] })),
  removeImage: (id) =>
    set((state) => {
      const target = state.images.find((f) => f.id === id);
      if (target?.previewUrl) URL.revokeObjectURL(target.previewUrl);
      return { images: state.images.filter((f) => f.id !== id) };
    }),
  removeDocument: (id) =>
    set((state) => ({
      documents: state.documents.filter((f) => f.id !== id),
    })),
  clearNotice: () => set({ generationNotice: null }),
  reset: () => {
    const { images } = get();
    for (const file of images) {
      if (file.previewUrl) URL.revokeObjectURL(file.previewUrl);
    }
    set({ ...initialState });
  },
  hasValidInput: () => {
    const { thoughts, images, documents } = get();
    const readyImages = images.filter((f) => f.status === "ready");
    const readyDocs = documents.filter((f) => f.status === "ready");
    return thoughts.trim().length > 0 || readyImages.length > 0 || readyDocs.length > 0;
  },
  prepareGenerationRequest: () => {
    const state = get();
    if (!state.hasValidInput()) {
      return {
        ok: false as const,
        message:
          "Add written thoughts, at least one image, or a document before generating.",
      };
    }

    const readyImages = state.images.filter((f) => f.status === "ready");
    const readyDocs = state.documents.filter((f) => f.status === "ready");
    const title =
      state.title.trim() ||
      state.thoughts.trim().slice(0, 48) ||
      "Untitled workspace";

    const request: GenerationRequest = {
      workspaceTitle: title,
      textContent: state.thoughts.trim(),
      visualizationPreference: state.visualizationPreference,
      detailLevel: state.detailLevel,
      files: [...readyImages, ...readyDocs].map((f) => ({
        id: f.id,
        name: f.name,
        kind: f.kind,
        mimeType: f.mimeType,
        sizeBytes: f.sizeBytes,
      })),
      metadata: {
        createdAt: new Date().toISOString(),
        sourceCount: (state.thoughts.trim() ? 1 : 0) + readyImages.length + readyDocs.length,
        hasText: state.thoughts.trim().length > 0,
        hasImages: readyImages.length > 0,
        hasDocuments: readyDocs.length > 0,
      },
    };

    set({
      lastPreparedRequest: request,
      generationNotice:
        "Generation pipeline is not connected yet. Your workspace was saved locally; AI mapping arrives in a later phase.",
    });

    return { ok: true as const, request };
  },
}));

export function stageFileFromBrowser(
  file: File,
  kind: "image" | "document",
  error?: string,
): StagedFile {
  return {
    id: createId(),
    kind,
    name: file.name,
    mimeType: file.type || "application/octet-stream",
    sizeBytes: file.size,
    previewUrl: kind === "image" ? URL.createObjectURL(file) : undefined,
    status: error ? "invalid" : "ready",
    error,
  };
}
