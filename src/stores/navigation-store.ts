import { create } from "zustand";

export type AppView =
  | "home"
  | "all"
  | "favorites"
  | "recent"
  | "create"
  | "settings"
  | "graph"
  | "design-system";

export type SettingsSection = "general" | "appearance" | "ai" | "storage" | "about";

type NavigationStore = {
  view: AppView;
  settingsSection: SettingsSection;
  sidebarCollapsed: boolean;
  setView: (view: AppView) => void;
  setSettingsSection: (section: SettingsSection) => void;
  toggleSidebar: () => void;
  setSidebarCollapsed: (collapsed: boolean) => void;
};

export const useNavigationStore = create<NavigationStore>((set) => ({
  view: "home",
  settingsSection: "general",
  sidebarCollapsed: false,
  setView: (view) => set({ view }),
  setSettingsSection: (settingsSection) => set({ settingsSection }),
  toggleSidebar: () => set((s) => ({ sidebarCollapsed: !s.sidebarCollapsed })),
  setSidebarCollapsed: (sidebarCollapsed) => set({ sidebarCollapsed }),
}));
