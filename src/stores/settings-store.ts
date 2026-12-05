import { create } from "zustand";

const STORAGE_KEY = "weivgraph.settings";

export type StartupView = "home" | "last";

type SettingsState = {
  startupView: StartupView;
  showWelcomeBanner: boolean;
  geminiKeyConfigured: boolean;
};

type SettingsStore = SettingsState & {
  hydrated: boolean;
  hydrate: () => void;
  setStartupView: (startupView: StartupView) => void;
  setShowWelcomeBanner: (showWelcomeBanner: boolean) => void;
};

function load(): SettingsState {
  const defaults: SettingsState = {
    startupView: "home",
    showWelcomeBanner: true,
    geminiKeyConfigured: false,
  };
  if (typeof window === "undefined") return defaults;
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return defaults;
    return { ...defaults, ...(JSON.parse(raw) as Partial<SettingsState>) };
  } catch {
    return defaults;
  }
}

function persist(state: SettingsState) {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(state));
  } catch {
    // ignore
  }
}

export const useSettingsStore = create<SettingsStore>((set, get) => ({
  startupView: "home",
  showWelcomeBanner: true,
  geminiKeyConfigured: false,
  hydrated: false,
  hydrate: () => {
    if (get().hydrated) return;
    set({ ...load(), hydrated: true });
  },
  setStartupView: (startupView) => {
    set((state) => {
      const next = { ...state, startupView };
      persist({
        startupView: next.startupView,
        showWelcomeBanner: next.showWelcomeBanner,
        geminiKeyConfigured: next.geminiKeyConfigured,
      });
      return { startupView };
    });
  },
  setShowWelcomeBanner: (showWelcomeBanner) => {
    set((state) => {
      const next = { ...state, showWelcomeBanner };
      persist({
        startupView: next.startupView,
        showWelcomeBanner: next.showWelcomeBanner,
        geminiKeyConfigured: next.geminiKeyConfigured,
      });
      return { showWelcomeBanner };
    });
  },
}));
