import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "@/app/App";
import type { KnowledgeGraph, Project, Source } from "@/domain";
import { useAiStore } from "@/stores/ai-store";
import { useUiStore } from "@/stores/ui-store";
import { useWorkspaceStore } from "@/stores/workspace-store";

const invokeMock = vi.fn();
const listenMock = vi.fn(() => Promise.resolve(() => {}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: (...args: unknown[]) => listenMock(...args),
}));

vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: () => Promise.resolve(() => {}),
  }),
}));

class ResizeObserverStub {
  observe(): void {}
  unobserve(): void {}
  disconnect(): void {}
}

class DOMMatrixReadOnlyStub {
  m22 = 1;
  constructor(_transform?: string) {}
}

const PROJECT_ID = "11111111-1111-4111-8111-111111111111";
const SOURCE_ID = "22222222-2222-4222-8222-222222222222";
const PROPOSAL_ID = "33333333-3333-4333-8333-333333333333";
const NOW = "2026-12-08T12:00:00.000Z";

function createMockBackend() {
  let project: Project = {
    id: PROJECT_ID,
    name: "Neurobiology Lecture",
    createdAt: NOW,
    updatedAt: NOW,
    schemaVersion: 1,
    defaultView: "knowledge_graph",
    revision: 0,
  };
  let graph: KnowledgeGraph = {
    projectId: PROJECT_ID,
    revision: 0,
    nodes: [],
    edges: [],
    layouts: [],
  };
  let sources: Source[] = [];
  let nimConfigured = true;
  let captureUnauthorized = false;

  invokeMock.mockImplementation(async (cmd: string, payload?: { request?: Record<string, unknown> }) => {
    const req = payload?.request ?? {};
    switch (cmd) {
      case "project_list":
        return [
          {
            id: project.id,
            name: project.name,
            updatedAt: project.updatedAt,
            defaultView: project.defaultView,
            nodeCount: graph.nodes.length,
            edgeCount: graph.edges.length,
          },
        ];
      case "project_open":
        return { project, sources, graph };
      case "project_set_default_view":
        project = { ...project, defaultView: req.viewMode as Project["defaultView"] };
        return project;
      case "ai_credentials_status":
        return {
          primary: "nim",
          fallback: true,
          nim: { configured: nimConfigured, keySuffix: nimConfigured ? "9f2a" : null },
          gemini: { configured: false, keySuffix: null },
        };
      case "ai_get_settings":
        return {
          primary: "nim",
          fallback: true,
          nimBaseUrl: "https://integrate.api.nvidia.com/v1",
          nimTextModel: "nvidia/nemotron-3-super-120b-a12b",
          nimVisionModel: "nvidia/nemotron-3.5-super-vl-120b-a12b",
          geminiTextModel: "gemini-2.5-flash",
          geminiVisionModel: "gemini-2.5-flash",
        };
      case "ai_set_credential":
        nimConfigured = true;
        return { configured: true, provider: req.provider };
      case "ai_test_nim_connection":
        return {
          ok: true,
          provider: "nim",
          model: "nvidia/nemotron-3-super-120b-a12b",
        };
      case "source_create_note": {
        const noteSource: Source = {
          id: SOURCE_ID,
          projectId: PROJECT_ID,
          kind: "note",
          title: String(req.title ?? "Video Note"),
          createdAt: NOW,
          updatedAt: NOW,
          rawUri: null,
          checksum: null,
          extractStatus: "ready",
          extractError: null,
        };
        sources = [noteSource, ...sources];
        return {
          source: noteSource,
          extract: {
            id: "44444444-4444-4444-8444-444444444444",
            sourceId: SOURCE_ID,
            text: String(req.text ?? ""),
            blocks: [],
            extractedAt: NOW,
          },
          error: null,
        };
      }
      case "source_list":
        return sources;
      case "source_preview":
        return {
          sourceId: String(req.sourceId),
          imageDataUrl: null,
          text: "Neurons transmit signals across synapses.",
          pageCount: null,
        };
      case "ai_generate":
        return {
          proposalId: PROPOSAL_ID,
          projectId: PROJECT_ID,
          provider: "nim",
          model: "nvidia/nemotron-3-super-120b-a12b",
          proposal: {
            nodes: [
              {
                tempId: "tmp_neuron",
                label: "Neuron",
                summary: "Excitable nerve cell",
                kind: "concept",
                props: {},
                sourceIds: [SOURCE_ID],
              },
              {
                tempId: "tmp_synapse",
                label: "Synapse",
                summary: "Junction between neurons",
                kind: "concept",
                props: {},
                sourceIds: [SOURCE_ID],
              },
            ],
            edges: [
              {
                tempId: "tmp_e1",
                sourceRef: "tmp_neuron",
                targetRef: "tmp_synapse",
                relation: "parent_of",
                label: "signals across",
                weight: 0.9,
                props: {},
              },
            ],
            removedNodeIds: [],
            removedEdgeIds: [],
            notes: "Extracted core neurobiology hierarchy.",
          },
          warnings: [],
        };
      case "graph_apply_patch": {
        const patch = req.patch as {
          baseRevision: number;
          ops: Array<Record<string, unknown>>;
        };
        let nodes = [...graph.nodes];
        let edges = [...graph.edges];
        let layouts = [...graph.layouts];
        for (const op of patch.ops) {
          if (op.op === "create_node") {
            nodes.push(op.node as KnowledgeGraph["nodes"][number]);
          } else if (op.op === "delete_node") {
            nodes = nodes.filter((n) => n.id !== op.nodeId);
            edges = edges.filter(
              (e) => e.sourceNodeId !== op.nodeId && e.targetNodeId !== op.nodeId,
            );
          } else if (op.op === "create_edge") {
            edges.push(op.edge as KnowledgeGraph["edges"][number]);
          } else if (op.op === "delete_edge") {
            edges = edges.filter((e) => e.id !== op.edgeId);
          } else if (op.op === "set_layout") {
            const l = op.layout as KnowledgeGraph["layouts"][number];
            layouts = layouts.filter(
              (item) => !(item.nodeId === l.nodeId && item.viewMode === l.viewMode),
            );
            layouts.push(l);
          }
        }
        graph = {
          projectId: PROJECT_ID,
          revision: graph.revision + 1,
          nodes,
          edges,
          layouts,
        };
        project = { ...project, revision: graph.revision };
        return { graph };
      }
      case "capture_screenshot":
        if (captureUnauthorized) {
          throw JSON.stringify({
            code: "unauthorized",
            message: "Grant Screen Recording permission in System Settings.",
            details: null,
          });
        }
        return { cancelled: true, result: null };
      case "export_save_image":
        return { saved: true, path: "/Users/test/Desktop/neurobiology.svg" };
      default:
        throw new Error(`Unhandled mock command: ${cmd}`);
    }
  });

  return {
    getGraph: () => graph,
    setCaptureUnauthorized: (val: boolean) => {
      captureUnauthorized = val;
    },
  };
}

describe("WeivGraph native Tauri IPC integration", () => {
  beforeEach(() => {
    vi.stubGlobal("ResizeObserver", ResizeObserverStub);
    vi.stubGlobal("DOMMatrixReadOnly", DOMMatrixReadOnlyStub);
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      value: {},
      configurable: true,
      writable: true,
    });
    invokeMock.mockReset();
    useWorkspaceStore.setState({
      bootstrapped: false,
      loading: false,
      projects: [],
      activeProject: null,
      sources: [],
      graphSessionKey: 0,
      saveStatus: "saved",
      error: null,
    });
    useAiStore.setState({
      credentials: null,
      settings: null,
      pendingProposal: null,
      explanation: null,
      busyLabel: null,
      error: null,
    });
    useUiStore.setState({
      sidebarOpen: true,
      inspectorOpen: true,
      inspectorTab: "details",
      settingsOpen: false,
      quickNoteOpen: false,
      commandMenuOpen: false,
      newProjectOpen: false,
      exportOpen: false,
      permissionHelpOpen: false,
      searchQuery: "",
    });
  });

  afterEach(() => {
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
  });

  it("bootstraps from SQLite, generates a graph from Quick Note via NIM, reviews & persists the proposal, and switches modes", async () => {
    const backend = createMockBackend();
    const user = userEvent.setup();

    render(<App />);

    // 1. Project loaded from Tauri backend
    expect(await screen.findAllByText("Neurobiology Lecture")).not.toHaveLength(0);
    expect(screen.getByText("Start building visual knowledge")).toBeInTheDocument();

    // 2. Open Quick Note composer, write video notes, and generate graph via NIM
    await user.click(screen.getAllByRole("button", { name: /Quick Note ⌘⇧N/i })[0]!);
    const noteDialog = await screen.findByRole("dialog");
    const textarea = within(noteDialog).getByRole("textbox", { name: /Notes/i });
    await user.type(textarea, "Neurons transmit signals across synapses.");
    await user.click(
      within(noteDialog).getByRole("button", { name: /Generate Knowledge Graph/i }),
    );

    // 3. Proposal Review Dialog opens with Neuron -> Synapse from NVIDIA NIM
    const reviewDialog = await screen.findByRole("dialog");
    expect(within(reviewDialog).getByText(/NVIDIA NIM/i)).toBeInTheDocument();
    expect(within(reviewDialog).getAllByText("Neuron").length).toBeGreaterThan(0);
    expect(within(reviewDialog).getAllByText("Synapse").length).toBeGreaterThan(0);

    // 4. Accept All -> commits single undoable GraphPatch & autosaves to SQLite
    await user.click(within(reviewDialog).getByRole("button", { name: /Accept All/i }));

    await waitFor(() => {
      expect(backend.getGraph().nodes).toHaveLength(2);
      expect(backend.getGraph().edges).toHaveLength(1);
    });

    // 5. Switch across Mind Map and Tree views without losing nodes
    await user.click(screen.getByRole("tab", { name: "Mind Map" }));
    expect(screen.getByRole("region", { name: "Mind Map view" })).toBeInTheDocument();
    expect(screen.getAllByText("Neuron").length).toBeGreaterThan(0);

    // 6. Undo reverses the entire AI proposal in one step
    await user.click(screen.getByRole("button", { name: "Undo" }));
    await waitFor(() => {
      expect(backend.getGraph().nodes).toHaveLength(0);
    });
  });

  it("shows macOS Screen Recording permission guidance when screencapture is unauthorized", async () => {
    const backend = createMockBackend();
    backend.setCaptureUnauthorized(true);
    const user = userEvent.setup();

    render(<App />);
    await screen.findAllByText("Neurobiology Lecture");

    await user.click(screen.getByRole("button", { name: /Capture Screenshot ⌘⇧2/i }));

    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getAllByText(/Screen Recording/i).length).toBeGreaterThan(0);
  });
});
