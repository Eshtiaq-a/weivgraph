import { useEffect, type ReactNode } from "react";
import { useThemeStore } from "@/stores/theme-store";

type ThemeProviderProps = {
  children: ReactNode;
};

/** Hydrates theme preference and keeps system appearance in sync. */
export function ThemeProvider({ children }: ThemeProviderProps) {
  const hydrate = useThemeStore((s) => s.hydrate);
  const syncSystem = useThemeStore((s) => s.syncSystem);

  useEffect(() => {
    hydrate();
  }, [hydrate]);

  useEffect(() => {
    if (typeof window.matchMedia !== "function") {
      return;
    }
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = () => syncSystem();
    media.addEventListener("change", onChange);
    return () => media.removeEventListener("change", onChange);
  }, [syncSystem]);

  return children;
}
