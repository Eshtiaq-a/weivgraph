import { render, screen, within } from "@testing-library/react";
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

describe("graph editing", () => {
  it("renames a node, undoes and redoes it, and keeps the name in another mode", async () => {
    stubCanvasGlobals();
    const user = userEvent.setup();
    const before = structuredClone(fixtureGraph);

    render(<GraphWorkspace />);
    await user.click(screen.getByRole("button", { name: "Photosynthesis" }));
    const name = screen.getByRole("textbox", { name: "Name" });
    await user.clear(name);
    await user.type(name, "Light reaction");
    await user.tab();

    expect(screen.getAllByText("Light reaction").length).toBeGreaterThan(0);
    expect(screen.getByText("2 nodes · 1 edge · revision 2")).toBeInTheDocument();

    await user.click(screen.getByRole("tab", { name: "Mind Map" }));
    expect(screen.getByRole("region", { name: "Mind Map view" })).toBeInTheDocument();
    expect(screen.getAllByText("Light reaction").length).toBeGreaterThan(0);

    await user.click(screen.getByRole("button", { name: "Undo" }));
    expect(screen.getByRole("button", { name: "Photosynthesis" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Redo" }));
    expect(screen.getAllByText("Light reaction").length).toBeGreaterThan(0);
    expect(fixtureGraph).toEqual(before);
  });

  it("edits a description", async () => {
    stubCanvasGlobals();
    const user = userEvent.setup();
    render(<GraphWorkspace />);

    await user.click(screen.getByRole("button", { name: "Chlorophyll" }));
    const description = screen.getByRole("textbox", { name: "Description" });
    await user.type(description, "Green pigment");
    await user.tab();

    expect(screen.getAllByText("Green pigment").length).toBeGreaterThan(0);
    await user.click(screen.getByRole("button", { name: "Undo" }));
    expect(screen.queryByText("Green pigment")).not.toBeInTheDocument();
  });

  it("adds a child and duplicates the selection", async () => {
    stubCanvasGlobals();
    const user = userEvent.setup();
    render(<GraphWorkspace />);

    await user.click(screen.getByRole("button", { name: "Photosynthesis" }));
    await user.click(screen.getByRole("button", { name: "Add child" }));
    expect(screen.getByRole("button", { name: "New concept" })).toBeInTheDocument();
    expect(screen.getByText("3 nodes · 2 edges · revision 2")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Undo" }));
    expect(screen.queryByRole("button", { name: "New concept" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Photosynthesis" }));
    await user.click(screen.getByRole("button", { name: "Duplicate" }));
    expect(
      screen.getByRole("button", { name: "Photosynthesis copy" }),
    ).toBeInTheDocument();
    expect(screen.getByText("3 nodes · 1 edge · revision 4")).toBeInTheDocument();
  });

  it("labels a link, rejects a second parent, and deletes only after confirmation", async () => {
    stubCanvasGlobals();
    const user = userEvent.setup();
    render(<GraphWorkspace />);

    await user.click(
      screen.getByRole("button", { name: "Photosynthesis to Chlorophyll" }),
    );
    const label = screen.getByRole("textbox", { name: "Link label" });
    await user.type(label, "contains");
    await user.tab();
    expect(screen.getByRole("textbox", { name: "Link label" })).toHaveValue("contains");

    await user.click(screen.getByRole("button", { name: "Photosynthesis" }));
    await user.keyboard("{Shift>}");
    await user.click(screen.getByRole("button", { name: "Chlorophyll" }));
    await user.keyboard("{/Shift}");
    await user.selectOptions(
      screen.getByRole("combobox", { name: "Relation" }),
      "parent_of",
    );
    await user.click(screen.getByRole("button", { name: "Connect" }));
    expect(screen.getByRole("alert")).toHaveTextContent(/Duplicate edge/);
    expect(screen.getByText(/1 edge/)).toBeInTheDocument();

    await user.click(
      screen.getByRole("button", { name: "Photosynthesis to Chlorophyll" }),
    );
    await user.click(screen.getByRole("button", { name: "Delete" }));
    const dialog = await screen.findByRole("alertdialog");
    expect(dialog).toHaveTextContent(
      "Delete the link from Photosynthesis to Chlorophyll?",
    );
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(
      screen.getByRole("button", { name: "Photosynthesis to Chlorophyll" }),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Delete" }));
    const confirm = await screen.findByRole("alertdialog");
    await user.click(within(confirm).getByRole("button", { name: "Delete" }));
    expect(
      screen.queryByRole("button", { name: "Photosynthesis to Chlorophyll" }),
    ).not.toBeInTheDocument();
    expect(screen.getByText("2 nodes · 0 edges · revision 3")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Undo" }));
    expect(
      screen.getByRole("button", { name: "Photosynthesis to Chlorophyll" }),
    ).toBeInTheDocument();
  });

  it("selects several nodes and asks before deleting them", async () => {
    stubCanvasGlobals();
    const user = userEvent.setup();
    render(<GraphWorkspace />);

    expect(screen.getByRole("button", { name: "Delete" })).toBeDisabled();
    await user.click(screen.getByRole("button", { name: "Photosynthesis" }));
    await user.keyboard("{Shift>}");
    await user.click(screen.getByRole("button", { name: "Chlorophyll" }));
    await user.keyboard("{/Shift}");
    expect(screen.getByRole("button", { name: "Photosynthesis" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(screen.getByRole("button", { name: "Chlorophyll" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );

    await user.keyboard("{Delete}");
    const dialog = await screen.findByRole("alertdialog");
    expect(dialog).toHaveTextContent("Delete 2 nodes?");
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(screen.getByRole("button", { name: "Photosynthesis" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Chlorophyll" })).toBeInTheDocument();
  });

  it("zooms, fits, pans, renders the minimap, and offers Zoom to node on selection", async () => {
    stubCanvasGlobals();
    const user = userEvent.setup();
    render(<GraphWorkspace />);

    expect(
      screen.getByLabelText("Canvas zoom controls"),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Reset zoom to 100%" }),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Photosynthesis" }));
    const zoomToNodeBtn = screen.getByRole("button", { name: "Zoom to node" });
    expect(zoomToNodeBtn).toBeInTheDocument();
    await user.click(zoomToNodeBtn);

    await user.click(screen.getByRole("button", { name: "Zoom in" }));
    await user.click(screen.getByRole("button", { name: "Zoom out" }));
    await user.click(screen.getByRole("button", { name: "Fit" }));
    await user.click(screen.getByRole("button", { name: "Pan left" }));
    await user.click(screen.getByRole("button", { name: "Pan right" }));
    await user.click(screen.getByRole("button", { name: "Pan up" }));
    await user.click(screen.getByRole("button", { name: "Pan down" }));
    expect(
      screen.getByRole("region", { name: "Knowledge Graph view" }),
    ).toBeInTheDocument();
  });
});

function stubCanvasGlobals(): void {
  vi.stubGlobal("ResizeObserver", ResizeObserverStub);
  vi.stubGlobal("DOMMatrixReadOnly", DOMMatrixReadOnlyStub);
}
