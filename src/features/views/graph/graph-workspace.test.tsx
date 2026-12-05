import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { fixtureGraph } from "./fixture";
import { GraphWorkspace } from "./graph-workspace";

class ResizeObserverStub {
  observe(): void {}
  unobserve(): void {}
  disconnect(): void {}
}

class DOMMatrixReadOnlyStub {
  m22 = 1;
  constructor(_transform?: string) {}
}

describe("graph workspace", () => {
  it("renders the fixture in every mode without dropping domain data", async () => {
    vi.stubGlobal("ResizeObserver", ResizeObserverStub);
    vi.stubGlobal("DOMMatrixReadOnly", DOMMatrixReadOnlyStub);
    const user = userEvent.setup();
    const before = structuredClone(fixtureGraph);

    render(<GraphWorkspace />);

    for (const label of ["Knowledge Graph", "Mind Map", "Tree", "Concept Cards"]) {
      await user.click(screen.getByRole("tab", { name: label }));
      expect(screen.getByRole("region", { name: `${label} view` })).toBeInTheDocument();
      expect(screen.getAllByText("Photosynthesis").length).toBeGreaterThan(0);
      expect(screen.getAllByText("Chlorophyll").length).toBeGreaterThan(0);
    }

    expect(fixtureGraph).toEqual(before);
    expect(fixtureGraph.nodes).toHaveLength(2);
    expect(fixtureGraph.edges).toHaveLength(1);
    expect(fixtureGraph.layouts).toHaveLength(1);
    expect(screen.getByText("2 nodes · 1 edge · revision 1")).toBeInTheDocument();
  });
});
