import { create } from "zustand";
import type { AssistAction } from "@/contracts/assist";

export type InspectorTab = "details" | "sources" | "ai";

type UiStore = {
  sidebarOpen: boolean;
  inspectorOpen: boolean;
  inspectorTab: InspectorTab;
  settingsOpen: boolean;
  quickNoteOpen: boolean;
  commandMenuOpen: boolean;
  newProjectOpen: boolean;
  exportOpen: boolean;
  permissionHelpOpen: boolean;
  searchQuery: string;
  pendingAssistFocus: AssistAction | null;

  toggleSidebar: () => void;
  setSidebarOpen: (open: boolean) => void;
  toggleInspector: () => void;
  setInspectorOpen: (open: boolean) => void;
  openInspectorTab: (tab: InspectorTab) => void;
  setSettingsOpen: (open: boolean) => void;
  setQuickNoteOpen: (open: boolean) => void;
  setCommandMenuOpen: (open: boolean) => void;
  setNewProjectOpen: (open: boolean) => void;
  setExportOpen: (open: boolean) => void;
  setPermissionHelpOpen: (open: boolean) => void;
  setSearchQuery: (query: string) => void;
};

export const useUiStore = create<UiStore>((set) => ({
  sidebarOpen: true,
  inspectorOpen: true,
  inspectorTab: "details",
  settingsOpen: false,
  quickNoteOpen: false,
  commandMenuOpen: false,
  newProjectOpen: false,
  exportOpen: false,
  permissionHelpOpen: false,
  searchQuery: "",
  pendingAssistFocus: null,

  toggleSidebar: () => set((s) => ({ sidebarOpen: !s.sidebarOpen })),
  setSidebarOpen: (sidebarOpen) => set({ sidebarOpen }),
  toggleInspector: () => set((s) => ({ inspectorOpen: !s.inspectorOpen })),
  setInspectorOpen: (inspectorOpen) => set({ inspectorOpen }),
  openInspectorTab: (inspectorTab) => set({ inspectorOpen: true, inspectorTab }),
  setSettingsOpen: (settingsOpen) => set({ settingsOpen }),
  setQuickNoteOpen: (quickNoteOpen) => set({ quickNoteOpen }),
  setCommandMenuOpen: (commandMenuOpen) => set({ commandMenuOpen }),
  setNewProjectOpen: (newProjectOpen) => set({ newProjectOpen }),
  setExportOpen: (exportOpen) => set({ exportOpen }),
  setPermissionHelpOpen: (permissionHelpOpen) => set({ permissionHelpOpen }),
  setSearchQuery: (searchQuery) => set({ searchQuery }),
}));
