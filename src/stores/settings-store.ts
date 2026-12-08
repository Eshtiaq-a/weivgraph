import { create } from "zustand";

const STORAGE_KEY = "weivgraph.settings";

export type StartupView = "home" | "last";

type SettingsState = {
  startupView: StartupView;
  showWelcomeBanner: boolean;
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
  };
  if (typeof window === "undefined") return defaults;
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return defaults;
    const parsed: unknown = JSON.parse(raw);
    if (typeof parsed !== "object" || parsed === null) return defaults;
    const record = parsed as Record<string, unknown>;
    return {
      startupView: record.startupView === "last" ? "last" : "home",
      showWelcomeBanner: record.showWelcomeBanner !== false,
    };
  } catch {
    return defaults;
  }
}

function persist(state: SettingsState) {
  try {
    window.localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify({
        startupView: state.startupView,
        showWelcomeBanner: state.showWelcomeBanner,
      }),
    );
  } catch {
    // ignore quota and private-mode failures
  }
}

/** Local UI preferences only. API keys never belong in this store. */
export const useSettingsStore = create<SettingsStore>((set, get) => ({
  startupView: "home",
  showWelcomeBanner: true,
  hydrated: false,
  hydrate: () => {
    if (get().hydrated) return;
    set({ ...load(), hydrated: true });
  },
  setStartupView: (startupView) => {
    set((state) => {
      const next = { ...state, startupView };
      persist(next);
      return { startupView };
    });
  },
  setShowWelcomeBanner: (showWelcomeBanner) => {
    set((state) => {
      const next = { ...state, showWelcomeBanner };
      persist(next);
      return { showWelcomeBanner };
    });
  },
}));
