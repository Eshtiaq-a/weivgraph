import { create } from "zustand";
import {
  applyThemeClass,
  readStoredTheme,
  resolveTheme,
  type ResolvedTheme,
  type ThemePreference,
  writeStoredTheme,
} from "@/lib/theme";

type ThemeStore = {
  preference: ThemePreference;
  resolved: ResolvedTheme;
  hydrated: boolean;
  setPreference: (preference: ThemePreference) => void;
  hydrate: () => void;
  syncSystem: () => void;
};

function applyPreference(preference: ThemePreference): ResolvedTheme {
  const resolved = resolveTheme(preference);
  applyThemeClass(resolved);
  return resolved;
}

export const useThemeStore = create<ThemeStore>((set, get) => ({
  preference: "system",
  resolved: "light",
  hydrated: false,
  setPreference: (preference) => {
    writeStoredTheme(preference);
    const resolved = applyPreference(preference);
    set({ preference, resolved });
  },
  hydrate: () => {
    if (get().hydrated) {
      return;
    }
    const preference = readStoredTheme();
    const resolved = applyPreference(preference);
    set({ preference, resolved, hydrated: true });
  },
  syncSystem: () => {
    const { preference } = get();
    if (preference !== "system") {
      return;
    }
    const resolved = applyPreference(preference);
    set({ resolved });
  },
}));
