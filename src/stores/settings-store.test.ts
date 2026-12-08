import { beforeEach, describe, expect, it } from "vitest";
import { useSettingsStore } from "@/stores/settings-store";

describe("settings store", () => {
  beforeEach(() => {
    localStorage.clear();
    useSettingsStore.setState({
      startupView: "home",
      showWelcomeBanner: true,
      hydrated: false,
    });
  });

  it("persists startup preferences and drops any stored key material", () => {
    localStorage.setItem(
      "weivgraph.settings",
      JSON.stringify({
        startupView: "last",
        showWelcomeBanner: false,
        geminiKeyConfigured: true,
        apiKey: "should-not-survive",
      }),
    );

    useSettingsStore.getState().hydrate();
    useSettingsStore.getState().setShowWelcomeBanner(false);

    const raw = localStorage.getItem("weivgraph.settings");
    expect(raw).not.toBeNull();
    const parsed = JSON.parse(raw ?? "{}") as Record<string, unknown>;
    expect(Object.keys(parsed).sort()).toEqual(["showWelcomeBanner", "startupView"]);
    expect(parsed).toEqual({ startupView: "last", showWelcomeBanner: false });
    expect(raw).not.toContain("should-not-survive");
    expect(raw).not.toContain("apiKey");
  });
});
