import { beforeEach, describe, expect, it } from "vitest";
import { THEME_STORAGE_KEY } from "@/lib/theme";
import { useThemeStore } from "./theme-store";

describe("theme store", () => {
  beforeEach(() => {
    window.localStorage.clear();
    document.documentElement.className = "";
    useThemeStore.setState({
      preference: "system",
      resolved: "light",
      hydrated: false,
    });
  });

  it("hydrates from storage and applies class", () => {
    window.localStorage.setItem(THEME_STORAGE_KEY, "dark");
    useThemeStore.getState().hydrate();
    expect(useThemeStore.getState().preference).toBe("dark");
    expect(useThemeStore.getState().resolved).toBe("dark");
    expect(document.documentElement.classList.contains("dark")).toBe(true);
    expect(useThemeStore.getState().hydrated).toBe(true);
  });

  it("persists preference changes", () => {
    useThemeStore.getState().hydrate();
    useThemeStore.getState().setPreference("light");
    expect(window.localStorage.getItem(THEME_STORAGE_KEY)).toBe("light");
    expect(document.documentElement.classList.contains("dark")).toBe(false);
  });
});
