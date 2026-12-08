import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { KnowledgeGraph } from "@/domain/graph";
import { useThemeStore } from "@/stores/theme-store";
import { useUiStore } from "@/stores/ui-store";
import { useWorkspaceStore } from "@/stores/workspace-store";
import { CommandMenu } from "./command-menu";

const PROJECT_ID = "11111111-1111-4111-8111-111111111111";
const NODE_ALPHA_ID = "22222222-2222-4222-8222-222222222222";
const NODE_BETA_ID = "33333333-3333-4333-8333-333333333333";

const sampleGraph: KnowledgeGraph = {
  projectId: PROJECT_ID,
  revision: 1,
  nodes: [
    {
      id: NODE_ALPHA_ID,
      projectId: PROJECT_ID,
      label: "Consensus Protocol",
      summary: "Raft leader election and log replication",
      kind: "concept",
      props: {},
      sourceIds: [],
      createdAt: "2026-01-01T00:00:00.000Z",
      updatedAt: "2026-01-01T00:00:00.000Z",
    },
    {
      id: NODE_BETA_ID,
      projectId: PROJECT_ID,
      label: "Vector Clocks",
      summary: "Partial causal ordering across distributed nodes",
      kind: "topic",
      props: {},
      sourceIds: [],
      createdAt: "2026-01-01T00:00:00.000Z",
      updatedAt: "2026-01-01T00:00:00.000Z",
    },
  ],
  edges: [],
  layouts: [],
};

describe("CommandMenu", () => {
  beforeEach(() => {
    useUiStore.setState({ commandMenuOpen: true });
    useThemeStore.setState({ preference: "system", resolved: "light", hydrated: true });
    useWorkspaceStore.setState({
      projects: [
        {
          id: PROJECT_ID,
          name: "Distributed Systems",
          updatedAt: "2026-01-02T00:00:00.000Z",
          defaultView: "mind_map",
          nodeCount: 2,
          edgeCount: 0,
        },
      ],
      activeProject: {
        id: PROJECT_ID,
        name: "Distributed Systems",
        createdAt: "2026-01-01T00:00:00.000Z",
        updatedAt: "2026-01-02T00:00:00.000Z",
        schemaVersion: 1,
        defaultView: "mind_map",
        revision: 1,
      },
      activeGraph: sampleGraph,
    });
  });

  it("renders grouped commands and shortcut badges when open", () => {
    render(<CommandMenu onAction={vi.fn()} onFocusNode={vi.fn()} />);

    expect(screen.getByRole("combobox")).toBeInTheDocument();
    expect(screen.getByText("Input & Capture")).toBeInTheDocument();
    expect(screen.getByText("Views & Canvas")).toBeInTheDocument();
    expect(screen.getByText("AI Actions")).toBeInTheDocument();
    expect(screen.getByText("Switch Space")).toBeInTheDocument();
    expect(screen.getByText("App")).toBeInTheDocument();
    expect(screen.getByText("Capture Screenshot Region")).toBeInTheDocument();
    expect(screen.getByText("⌘⇧2")).toBeInTheDocument();
  });

  it("filters commands and dynamically jumps to matching graph nodes", async () => {
    const user = userEvent.setup();
    const onAction = vi.fn();
    const onFocusNode = vi.fn();

    render(<CommandMenu onAction={onAction} onFocusNode={onFocusNode} />);

    const search = screen.getByRole("combobox");
    await user.type(search, "Consensus");

    expect(screen.getByText("Jump to Node")).toBeInTheDocument();
    const nodeOption = screen.getByRole("option", { name: /Consensus Protocol/i });
    expect(nodeOption).toHaveAttribute("aria-selected", "true");

    await user.keyboard("{Enter}");
    expect(onFocusNode).toHaveBeenCalledWith(NODE_ALPHA_ID);
    expect(useUiStore.getState().commandMenuOpen).toBe(false);
  });

  it("navigates filtered items with ArrowDown, ArrowUp, and Enter", async () => {
    const user = userEvent.setup();
    const onAction = vi.fn();

    render(<CommandMenu onAction={onAction} onFocusNode={vi.fn()} />);

    const search = screen.getByRole("combobox");
    await user.type(search, "Switch to");

    const options = screen.getAllByRole("option");
    expect(options.length).toBe(4);
    expect(options[0]).toHaveAttribute("aria-selected", "true");

    await user.keyboard("{ArrowDown}");
    expect(options[1]).toHaveAttribute("aria-selected", "true");

    await user.keyboard("{ArrowDown}");
    expect(options[2]).toHaveAttribute("aria-selected", "true");

    await user.keyboard("{ArrowUp}");
    expect(options[1]).toHaveAttribute("aria-selected", "true");

    await user.keyboard("{Enter}");
    expect(onAction).toHaveBeenCalledWith("view_tree");
    expect(useUiStore.getState().commandMenuOpen).toBe(false);
  });

  it("closes cleanly when Escape is pressed", async () => {
    const user = userEvent.setup();
    render(<CommandMenu onAction={vi.fn()} onFocusNode={vi.fn()} />);

    await user.keyboard("{Escape}");
    expect(useUiStore.getState().commandMenuOpen).toBe(false);
  });
});
