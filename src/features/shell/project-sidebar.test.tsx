import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useAiStore } from "@/stores/ai-store";
import { useUiStore } from "@/stores/ui-store";
import { useWorkspaceStore } from "@/stores/workspace-store";
import { NewProjectDialog } from "./new-project-dialog";
import { ProjectSidebar } from "./project-sidebar";

const PROJECT_A = "11111111-1111-4111-8111-111111111111";
const PROJECT_B = "22222222-2222-4222-8222-222222222222";

describe("ProjectSidebar & NewProjectDialog", () => {
  beforeEach(() => {
    useUiStore.setState({
      sidebarOpen: true,
      settingsOpen: false,
      quickNoteOpen: false,
      newProjectOpen: false,
    });
    useAiStore.setState({
      credentials: {
        primary: "nim",
        fallback: true,
        nim: { configured: true, keySuffix: "99aa" },
        gemini: { configured: false, keySuffix: null },
      },
    });
    useWorkspaceStore.setState({
      projects: [
        {
          id: PROJECT_A,
          name: "Compiler Design",
          updatedAt: new Date().toISOString(),
          defaultView: "mind_map",
          nodeCount: 14,
          edgeCount: 19,
        },
        {
          id: PROJECT_B,
          name: "Operating Systems",
          updatedAt: "2026-01-01T00:00:00.000Z",
          defaultView: "tree",
          nodeCount: 6,
          edgeCount: 5,
        },
      ],
      activeProject: {
        id: PROJECT_A,
        name: "Compiler Design",
        createdAt: "2026-01-01T00:00:00.000Z",
        updatedAt: new Date().toISOString(),
        schemaVersion: 1,
        defaultView: "mind_map",
        revision: 2,
      },
    });
  });

  it("triggers quick capture actions, filters projects, and opens Settings from AI status pill", async () => {
    const user = userEvent.setup();
    const onCaptureRegion = vi.fn();
    const onImportFiles = vi.fn();

    render(
      <ProjectSidebar
        onCaptureRegion={onCaptureRegion}
        onImportFiles={onImportFiles}
      />,
    );

    await user.click(screen.getByRole("button", { name: /Capture Region/i }));
    expect(onCaptureRegion).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole("button", { name: /Quick Note/i }));
    expect(useUiStore.getState().quickNoteOpen).toBe(true);

    await user.click(screen.getByRole("button", { name: /Import File/i }));
    expect(onImportFiles).toHaveBeenCalledTimes(1);

    const filterInput = screen.getByLabelText("Filter spaces");
    await user.type(filterInput, "Operating");
    expect(screen.queryByText("Compiler Design")).not.toBeInTheDocument();
    expect(screen.getByText("Operating Systems")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /AI Provider: Local/i }));
    expect(useUiStore.getState().settingsOpen).toBe(true);
  });

  it("validates space name length and creates a new project in NewProjectDialog", async () => {
    const user = userEvent.setup();
    const createProjectMock = vi.fn(async (name: string) => ({
      id: "33333333-3333-4333-8333-333333333333",
      name,
      createdAt: new Date().toISOString(),
      updatedAt: new Date().toISOString(),
      schemaVersion: 1 as const,
      defaultView: "mind_map" as const,
      revision: 0,
    }));
    useWorkspaceStore.setState({ createProject: createProjectMock });
    useUiStore.setState({ newProjectOpen: true });

    render(<NewProjectDialog />);

    const createButton = screen.getByRole("button", { name: "Create Space" });
    expect(createButton).toBeDisabled();

    const input = screen.getByLabelText("Space Name");
    await user.type(input, "   Quantum Computing   ");
    expect(createButton).toBeEnabled();

    await user.click(createButton);
    expect(createProjectMock).toHaveBeenCalledWith("Quantum Computing");
    expect(useUiStore.getState().newProjectOpen).toBe(false);
  });
});
