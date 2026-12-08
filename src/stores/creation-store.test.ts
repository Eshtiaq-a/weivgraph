import { beforeEach, describe, expect, it } from "vitest";
import { useCreationStore } from "./creation-store";

describe("creation store", () => {
  beforeEach(() => {
    useCreationStore.getState().reset();
  });

  it("requires at least one input before generation", () => {
    const result = useCreationStore.getState().prepareGenerationRequest();
    expect(result.ok).toBe(false);
  });

  it("builds a typed generation request from thoughts", () => {
    useCreationStore.getState().setThoughts("Capture meeting notes about onboarding");
    useCreationStore.getState().setDetailLevel("detailed");
    useCreationStore.getState().setVisualizationPreference("knowledge_graph");
    const result = useCreationStore.getState().prepareGenerationRequest();
    expect(result.ok).toBe(true);
    if (result.ok) {
      expect(result.request.metadata.hasText).toBe(true);
      expect(result.request.detailLevel).toBe("detailed");
      expect(result.request.visualizationPreference).toBe("knowledge_graph");
      expect(result.request.workspaceTitle.length).toBeGreaterThan(0);
    }
  });
});
