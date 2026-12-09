import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  Camera,
  Check,
  ClipboardPaste,
  Command,
  FilePlus2,
  FolderOpen,
  LayoutGrid,
  Loader2,
  PanelLeft,
  PanelRight,
  Search,
  Settings,
  Sparkles,
} from "lucide-react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { ThemeToggle } from "@/components/theme/theme-toggle";
import type { EditorSelection } from "@/contracts";
import {
  menuActionSchema,
  type AssistAction,
  type CaptureMode,
  type MenuAction,
} from "@/contracts/assist";
import { WeivGraphError } from "@/contracts/errors";
import {
  DEFAULT_VIEW_MODE,
  VIEW_MODES,
  type BuiltProposalOps,
  type KnowledgeGraph,
  type NodeKind,
  type RelationKind,
  type ViewMode,
} from "@/domain";
import {
  canRedo,
  canUndo,
  commit,
  createHistory,
  redo,
  undo,
  type GraphHistory,
} from "@/domain/graph/apply";
import { AiInspectorPanel, ProposalReviewDialog } from "@/features/ai";
import { CommandMenu } from "@/features/command-menu";
import {
  DropPasteLayer,
  QuickNoteDialog,
  ScreenPermissionDialog,
  SourcesPanel,
} from "@/features/ingestion";
import { SettingsDialog } from "@/features/settings";
import { NewProjectDialog, ProjectSidebar } from "@/features/shell";
import { cn } from "@/lib/utils";
import { projectModeSwitch } from "@/lib/xyflow-adapter";
import { isTauri } from "@/services/api";
import { useAiStore } from "@/stores/ai-store";
import { useUiStore } from "@/stores/ui-store";
import { useWorkspaceStore, type SaveStatus } from "@/stores/workspace-store";
import {
  addChild,
  changeNodeKind,
  createEdge,
  createStandaloneNode,
  defaultRelation,
  deleteConfirmation,
  deleteSelection,
  describeNode,
  duplicateSelection,
  labelEdge,
  moveNodes,
  relateEdge,
  renameNode,
  resetModeLayouts,
} from "./editor-commands";
import { fixtureGraph } from "./fixture";
import { GraphExportDialog } from "./export-dialog";
import { GraphCanvas, type GraphCanvasHandle } from "./graph-canvas";
import { GraphInspector } from "./graph-inspector";
import {
  EMPTY_SELECTION,
  sameSelection,
  selectEdge,
  selectNode,
  selectionForGraph,
} from "./selection";

const VIEW_LABEL: Record<ViewMode, string> = {
  mind_map: "Mind Map",
  tree: "Tree",
  knowledge_graph: "Knowledge Graph",
  concept_cards: "Concept Cards",
};

type GraphWorkspaceProps = {
  /** Optional controlled/initial graph (used in isolated unit tests). */
  graph?: KnowledgeGraph;
};

type EditResult = {
  history: GraphHistory;
  selection?: EditorSelection;
};

/**
 * Main WeivGraph three-panel macOS desktop workspace.
 * Keeps the KnowledgeGraph domain model as single source of truth across all four
 * visualization projections and persists edits to SQLite through `useWorkspaceStore`.
 */
export function GraphWorkspace({ graph: propGraph }: GraphWorkspaceProps) {
  const isControlledFixture = propGraph !== undefined;
  const activeProject = useWorkspaceStore((s) => s.activeProject);
  const storeGraph = useWorkspaceStore((s) => s.activeGraph);
  const graphSessionKey = useWorkspaceStore((s) => s.graphSessionKey);
  const sources = useWorkspaceStore((s) => s.sources);
  const saveStatus = useWorkspaceStore((s) => s.saveStatus);
  const workspaceError = useWorkspaceStore((s) => s.error);
  const bootstrap = useWorkspaceStore((s) => s.bootstrap);
  const queueGraphSave = useWorkspaceStore((s) => s.queueGraphSave);
  const setDefaultView = useWorkspaceStore((s) => s.setDefaultView);
  const pickAndImportFiles = useWorkspaceStore((s) => s.pickAndImportFiles);
  const captureScreenshotSource = useWorkspaceStore((s) => s.captureScreenshotSource);
  const pasteFromClipboard = useWorkspaceStore((s) => s.pasteFromClipboard);

  const aiBusyLabel = useAiStore((s) => s.busyLabel);
  const refreshAiConfig = useAiStore((s) => s.refreshConfig);
  const generateGraph = useAiStore((s) => s.generateGraph);
  const runAssist = useAiStore((s) => s.runAssist);

  const sidebarOpen = useUiStore((s) => s.sidebarOpen);
  const toggleSidebar = useUiStore((s) => s.toggleSidebar);
  const inspectorOpen = useUiStore((s) => s.inspectorOpen);
  const toggleInspector = useUiStore((s) => s.toggleInspector);
  const inspectorTab = useUiStore((s) => s.inspectorTab);
  const openInspectorTab = useUiStore((s) => s.openInspectorTab);
  const setSettingsOpen = useUiStore((s) => s.setSettingsOpen);
  const setQuickNoteOpen = useUiStore((s) => s.setQuickNoteOpen);
  const setCommandMenuOpen = useUiStore((s) => s.setCommandMenuOpen);
  const setNewProjectOpen = useUiStore((s) => s.setNewProjectOpen);
  const exportOpen = useUiStore((s) => s.exportOpen);
  const setExportOpen = useUiStore((s) => s.setExportOpen);
  const setPermissionHelpOpen = useUiStore((s) => s.setPermissionHelpOpen);
  const searchQuery = useUiStore((s) => s.searchQuery);
  const setSearchQuery = useUiStore((s) => s.setSearchQuery);

  const initialGraph = propGraph ?? (isTauri() ? storeGraph : fixtureGraph);
  const [history, setHistory] = useState(() => createHistory(initialGraph));
  const [mode, setMode] = useState<ViewMode>(
    activeProject?.defaultView ?? DEFAULT_VIEW_MODE,
  );
  const [selection, setSelection] = useState<EditorSelection>(EMPTY_SELECTION);
  const [error, setError] = useState<string | null>(null);
  const [confirmingDelete, setConfirmingDelete] = useState(false);
  const [pastedText, setPastedText] = useState<string | undefined>(undefined);
  const [lastCaptureNotice, setLastCaptureNotice] = useState<{
    sourceId: string;
    title: string;
  } | null>(null);

  const canvasRef = useRef<GraphCanvasHandle>(null);
  const historyRef = useRef(history);
  historyRef.current = history;
  const selectionRef = useRef(selection);
  selectionRef.current = selection;
  const modeRef = useRef(mode);
  modeRef.current = mode;
  const loadedSessionRef = useRef(graphSessionKey);

  // Bootstrap native SQLite workspace, Keychain status & transparent macOS root on startup.
  useEffect(() => {
    if (isControlledFixture) return;
    if (typeof document !== "undefined") {
      document.documentElement.classList.toggle("macos-window-transparent", isTauri());
    }
    void bootstrap();
    void refreshAiConfig();
  }, [bootstrap, isControlledFixture, refreshAiConfig]);

  // Reset editor history cleanly when switching to a different project session.
  useEffect(() => {
    if (isControlledFixture) return;
    if (loadedSessionRef.current === graphSessionKey) return;
    loadedSessionRef.current = graphSessionKey;
    const nextHistory = createHistory(storeGraph);
    historyRef.current = nextHistory;
    setHistory(nextHistory);
    const nextMode = activeProject?.defaultView ?? DEFAULT_VIEW_MODE;
    modeRef.current = nextMode;
    setMode(nextMode);
    setSelection(EMPTY_SELECTION);
    setError(null);
    setLastCaptureNotice(null);
    useAiStore.getState().setPendingProposal(null);
  }, [activeProject?.defaultView, graphSessionKey, isControlledFixture, storeGraph]);

  const applyEdit = useCallback(
    (change: (current: GraphHistory) => EditResult): boolean => {
      try {
        const result = change(historyRef.current);
        const changed = result.history.graph !== historyRef.current.graph;
        historyRef.current = result.history;
        setHistory(result.history);
        setError(null);
        setSelection((current) =>
          selectionForGraph(result.history.graph, result.selection ?? current, "keep"),
        );
        if (changed && !isControlledFixture && isTauri()) {
          queueGraphSave(result.history.graph);
        }
        return true;
      } catch (caught) {
        if (caught instanceof WeivGraphError) {
          setError(caught.message);
          return false;
        }
        throw caught;
      }
    },
    [isControlledFixture, queueGraphSave],
  );

  const changeMode = useCallback(
    (next: ViewMode) => {
      if (next === modeRef.current) {
        return;
      }
      const currentGraph = historyRef.current.graph;
      const projected = projectModeSwitch(currentGraph, {
        projectId: currentGraph.projectId,
        from: modeRef.current,
        to: next,
        selectedNodeId: selectionRef.current.nodeIds[0] ?? null,
      });
      modeRef.current = projected.model.mode;
      setMode(projected.model.mode);
      setSelection((current) => selectionForGraph(projected.model.graph, current, "clear"));
      if (!isControlledFixture) {
        void setDefaultView(projected.model.mode);
      }
    },
    [isControlledFixture, setDefaultView],
  );

  const undoEdit = useCallback(() => {
    applyEdit((current) =>
      canUndo(current) ? { history: undo(current) } : { history: current },
    );
  }, [applyEdit]);

  const redoEdit = useCallback(() => {
    applyEdit((current) =>
      canRedo(current) ? { history: redo(current) } : { history: current },
    );
  }, [applyEdit]);

  const autoLayoutCurrentMode = useCallback(() => {
    applyEdit((current) => ({ history: resetModeLayouts(current, modeRef.current) }));
    requestAnimationFrame(() => {
      canvasRef.current?.fit();
    });
  }, [applyEdit]);

  const createBlankConcept = useCallback(() => {
    const id = crypto.randomUUID();
    const count = historyRef.current.graph.nodes.length;
    applyEdit((editing) => ({
      history: createStandaloneNode(editing, {
        id,
        now: new Date().toISOString(),
        mode: modeRef.current,
        position: { x: (count % 4) * 240, y: Math.floor(count / 4) * 140 },
      }),
      selection: { nodeIds: [id], edgeIds: [] },
    }));
    openInspectorTab("details");
  }, [applyEdit, openInspectorTab]);

  const connectNodes = useCallback(
    (sourceNodeId: string, targetNodeId: string, relation: RelationKind) => {
      const id = crypto.randomUUID();
      applyEdit((current) => ({
        history: createEdge(current, {
          id,
          sourceNodeId,
          targetNodeId,
          relation,
          now: new Date().toISOString(),
        }),
        selection: { nodeIds: [], edgeIds: [id] },
      }));
    },
    [applyEdit],
  );

  const handleCapture = useCallback(
    async (captureMode: CaptureMode) => {
      const outcome = await captureScreenshotSource(captureMode);
      if (outcome.unauthorized) {
        setPermissionHelpOpen(true);
        return;
      }
      if (!outcome.cancelled && outcome.result) {
        openInspectorTab("sources");
        setLastCaptureNotice({
          sourceId: outcome.result.source.id,
          title: outcome.result.source.title,
        });
      }
    },
    [captureScreenshotSource, openInspectorTab, setPermissionHelpOpen],
  );

  const handleImportFiles = useCallback(async () => {
    const imported = await pickAndImportFiles();
    if (imported.length > 0) {
      openInspectorTab("sources");
      const firstReady = imported.find((item) => item.source.extractStatus === "ready");
      if (firstReady) {
        setLastCaptureNotice({
          sourceId: firstReady.source.id,
          title:
            imported.length === 1
              ? firstReady.source.title
              : `${imported.length} imported sources`,
        });
      }
    }
  }, [openInspectorTab, pickAndImportFiles]);

  const handlePasteFromClipboard = useCallback(async () => {
    const res = await pasteFromClipboard();
    if (!res) {
      setQuickNoteOpen(true);
      return;
    }
    if (res.kind === "image" && res.result) {
      openInspectorTab("sources");
      setLastCaptureNotice({
        sourceId: res.result.source.id,
        title: res.result.source.title,
      });
      return;
    }
    if (res.kind === "text" && res.text) {
      setPastedText(res.text);
      setQuickNoteOpen(true);
      return;
    }
    setQuickNoteOpen(true);
  }, [openInspectorTab, pasteFromClipboard, setQuickNoteOpen]);

  const handleApplyProposal = useCallback(
    (built: BuiltProposalOps): boolean => {
      if (built.ops.length === 0) return false;
      const ok = applyEdit((editing) => ({
        history: commit(editing, {
          projectId: editing.graph.projectId,
          baseRevision: editing.graph.revision,
          ops: built.ops,
        }),
        selection:
          built.createdNodeIds.length > 0
            ? { nodeIds: built.createdNodeIds, edgeIds: [] }
            : undefined,
      }));
      if (ok) {
        requestAnimationFrame(() => {
          canvasRef.current?.fit();
        });
      }
      return ok;
    },
    [applyEdit],
  );

  const handleFocusNode = useCallback((nodeId: string) => {
    setSelection({ nodeIds: [nodeId], edgeIds: [] });
    canvasRef.current?.focusNode(nodeId);
  }, []);

  const handleMenuAction = useCallback(
    (action: MenuAction) => {
      switch (action) {
        case "new_project":
          setNewProjectOpen(true);
          break;
        case "import_files":
          void handleImportFiles();
          break;
        case "capture_region":
          void handleCapture("region");
          break;
        case "capture_window":
          void handleCapture("window");
          break;
        case "paste_input":
          void handlePasteFromClipboard();
          break;
        case "quick_note":
          setQuickNoteOpen(true);
          break;
        case "export_image":
          setExportOpen(true);
          break;
        case "settings":
          setSettingsOpen(true);
          break;
        case "undo":
          undoEdit();
          break;
        case "redo":
          redoEdit();
          break;
        case "view_mind_map":
          changeMode("mind_map");
          break;
        case "view_tree":
          changeMode("tree");
          break;
        case "view_knowledge_graph":
          changeMode("knowledge_graph");
          break;
        case "view_concept_cards":
          changeMode("concept_cards");
          break;
        case "fit_view":
          canvasRef.current?.fit();
          break;
        case "zoom_in":
          canvasRef.current?.zoomIn();
          break;
        case "zoom_out":
          canvasRef.current?.zoomOut();
          break;
        case "toggle_sidebar":
          toggleSidebar();
          break;
        case "toggle_inspector":
          toggleInspector();
          break;
        case "command_menu":
          setCommandMenuOpen(true);
          break;
        case "auto_layout":
          autoLayoutCurrentMode();
          break;
      }
    },
    [
      autoLayoutCurrentMode,
      changeMode,
      handleCapture,
      handleImportFiles,
      handlePasteFromClipboard,
      redoEdit,
      setCommandMenuOpen,
      setExportOpen,
      setNewProjectOpen,
      setQuickNoteOpen,
      setSettingsOpen,
      toggleInspector,
      toggleSidebar,
      undoEdit,
    ],
  );

  // Listen to native macOS menu bar events emitted by `src-tauri/src/menu.rs`.
  useEffect(() => {
    if (!isTauri() || isControlledFixture) return;
    let unlisten: (() => void) | undefined;
    void listen<unknown>("menu", (event) => {
      const parsed = menuActionSchema.safeParse(event.payload);
      if (parsed.success) {
        handleMenuAction(parsed.data);
      }
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, [handleMenuAction, isControlledFixture]);

  // Keyboard shortcuts across the workspace.
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (confirmingDelete) {
        return;
      }
      const typing = isTypingTarget(event.target);
      const meta = event.metaKey || event.ctrlKey;
      const lower = event.key.toLowerCase();

      if (meta && !event.altKey && !event.shiftKey && lower === "k") {
        event.preventDefault();
        setCommandMenuOpen(true);
        return;
      }
      if (meta && !event.altKey && !event.shiftKey && event.key === ",") {
        event.preventDefault();
        setSettingsOpen(true);
        return;
      }
      if (meta && !event.altKey && event.shiftKey && lower === "n") {
        event.preventDefault();
        setQuickNoteOpen(true);
        return;
      }
      if (meta && !event.altKey && !event.shiftKey && lower === "o") {
        event.preventDefault();
        void handleImportFiles();
        return;
      }
      if (meta && !event.altKey && event.shiftKey && event.key === "2") {
        event.preventDefault();
        void handleCapture("region");
        return;
      }
      if (meta && event.altKey && !event.shiftKey && event.key === "2") {
        event.preventDefault();
        void handleCapture("window");
        return;
      }
      if (meta && !event.altKey && !event.shiftKey && lower === "e") {
        if (typing) return;
        event.preventDefault();
        setExportOpen(true);
        return;
      }
      if (meta && !event.altKey && !event.shiftKey && lower === "l") {
        if (typing) return;
        event.preventDefault();
        autoLayoutCurrentMode();
        return;
      }
      if (meta && event.altKey && !event.shiftKey && lower === "s") {
        event.preventDefault();
        toggleSidebar();
        return;
      }
      if (meta && event.altKey && !event.shiftKey && lower === "i") {
        event.preventDefault();
        toggleInspector();
        return;
      }
      if (meta && !event.altKey && lower === "z") {
        if (typing) return;
        event.preventDefault();
        if (event.shiftKey) {
          redoEdit();
        } else {
          undoEdit();
        }
        return;
      }
      if (meta && !event.altKey && !event.shiftKey && lower === "y") {
        if (typing) return;
        event.preventDefault();
        redoEdit();
        return;
      }
      if (meta && !event.altKey && !event.shiftKey && event.key === "0") {
        if (typing) return;
        event.preventDefault();
        canvasRef.current?.fit();
        return;
      }
      if (meta && !event.altKey && !event.shiftKey) {
        const index = ["1", "2", "3", "4"].indexOf(event.key);
        if (index >= 0 && !typing) {
          const next = VIEW_MODES[index];
          if (next) {
            event.preventDefault();
            changeMode(next);
            return;
          }
        }
      }
      if (
        (event.key === "Delete" || event.key === "Backspace") &&
        !meta &&
        !event.altKey
      ) {
        if (typing) return;
        const selected = selectionRef.current;
        if (selected.nodeIds.length === 0 && selected.edgeIds.length === 0) {
          return;
        }
        event.preventDefault();
        setConfirmingDelete(true);
      }
    }

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    autoLayoutCurrentMode,
    changeMode,
    confirmingDelete,
    handleCapture,
    handleImportFiles,
    redoEdit,
    setCommandMenuOpen,
    setExportOpen,
    setQuickNoteOpen,
    setSettingsOpen,
    toggleInspector,
    toggleSidebar,
    undoEdit,
  ]);

  const current = history.graph;
  const nodeCount = current.nodes.length;
  const edgeCount = current.edges.length;
  const projectTitle = activeProject?.name ?? "WeivGraph";
  const bannerError = error ?? (!isControlledFixture ? workspaceError : null);

  const handleGlobalAssist = useCallback(
    (action: AssistAction) => {
      openInspectorTab("ai");
      void runAssist({
        projectId: current.projectId,
        action,
        nodeIds: selectionRef.current.nodeIds,
        edgeIds: selectionRef.current.edgeIds,
      });
    },
    [current.projectId, openInspectorTab, runAssist],
  );

  return (
    <div
      className={cn(
        "text-foreground flex h-full min-h-0 w-full overflow-hidden",
        !isTauri() && "bg-background",
      )}
    >
      {!isControlledFixture ? (
        <ProjectSidebar
          onCaptureRegion={() => void handleCapture("region")}
          onImportFiles={() => void handleImportFiles()}
        />
      ) : null}

      <div className="flex h-full min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
        {/* Top macOS Unified Liquid Glass Titlebar & View Switcher */}
        <header
          data-tauri-drag-region
          className={cn(
            "glass-toolbar macos-titlebar-drag border-border flex flex-wrap items-center justify-between gap-3 border-b px-4 py-2.5",
            (!sidebarOpen || isControlledFixture) && isTauri() && "macos-traffic-inset",
          )}
        >
          <div className="macos-no-drag flex min-w-0 items-center gap-2.5">
            {!isControlledFixture && !sidebarOpen ? (
              <Button
                type="button"
                size="sm"
                variant="ghost"
                onClick={toggleSidebar}
                aria-label="Show sidebar"
                title="Show sidebar (⌘⌥S)"
                className="h-8 w-8 p-0"
              >
                <PanelLeft className="h-4 w-4" />
              </Button>
            ) : null}
            <div className="min-w-0">
              <div className="flex items-center gap-2">
                <h1 className="text-foreground truncate text-sm font-semibold tracking-tight">
                  {projectTitle}
                </h1>
                {!isControlledFixture ? <SaveStatusBadge status={saveStatus} /> : null}
                {aiBusyLabel ? (
                  <span className="bg-accent text-accent-foreground inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-[11px] font-medium">
                    <Loader2 className="h-3 w-3 animate-spin" />
                    {aiBusyLabel}
                  </span>
                ) : null}
              </div>
              <p className="text-meta truncate">
                {`${nodeCount} ${nodeCount === 1 ? "node" : "nodes"} · ${edgeCount} ${edgeCount === 1 ? "edge" : "edges"} · revision ${current.revision}`}
              </p>
            </div>
          </div>

          {/* Center 4-Mode Segmented Projection Switcher */}
          <div className="macos-no-drag overflow-x-auto">
            <Tabs
              value={mode}
              onValueChange={(value) => {
                const next = VIEW_MODES.find((item) => item === value);
                if (next) {
                  changeMode(next);
                }
              }}
            >
              <TabsList aria-label="View mode" className="glass-pill w-max">
                {VIEW_MODES.map((item, index) => (
                  <TabsTrigger
                    key={item}
                    value={item}
                    aria-keyshortcuts={`Meta+${index + 1}`}
                  >
                    {VIEW_LABEL[item]}
                  </TabsTrigger>
                ))}
              </TabsList>
            </Tabs>
          </div>

          {/* Right Quick Capture, Search, Command Menu, Settings & Inspector Controls */}
          <div className="macos-no-drag flex items-center gap-1.5">
            <div className="relative hidden xl:block">
              <Search className="text-muted-foreground pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2" />
              <Input
                type="search"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder="Filter concepts…"
                aria-label="Filter concepts"
                className="h-8 w-40 pl-8 text-xs"
              />
            </div>
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={() => void handlePasteFromClipboard()}
              title="Paste image or text from clipboard"
              className="h-8 gap-1.5 text-xs"
            >
              <ClipboardPaste className="h-3.5 w-3.5" />
              <span className="hidden lg:inline">Paste</span>
            </Button>
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={() => void handleCapture("region")}
              title="Capture Screenshot Region (⌘⇧2)"
              className="h-8 gap-1.5 text-xs"
            >
              <Camera className="h-3.5 w-3.5" />
              <span className="hidden md:inline">Capture</span>
            </Button>
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={() => setQuickNoteOpen(true)}
              title="Quick Note / Video Note (⌘⇧N)"
              className="h-8 gap-1.5 text-xs"
            >
              <FilePlus2 className="h-3.5 w-3.5" />
              <span className="hidden md:inline">Note</span>
            </Button>
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={() => void handleImportFiles()}
              title="Import PDF, Image, or Markdown (⌘O)"
              className="h-8 gap-1.5 text-xs"
            >
              <FolderOpen className="h-3.5 w-3.5" />
              <span className="hidden md:inline">Import</span>
            </Button>
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={() => openInspectorTab("ai")}
              title="Open AI Assistant"
              className="h-8 gap-1.5 text-xs"
            >
              <Sparkles className="h-3.5 w-3.5" />
              <span className="hidden sm:inline">AI</span>
            </Button>
            <Button
              type="button"
              size="sm"
              variant="ghost"
              onClick={() => setCommandMenuOpen(true)}
              aria-label="Command menu"
              title="Command Menu (⌘K)"
              className="h-8 gap-1 px-2 text-xs"
            >
              <Command className="h-3.5 w-3.5" />
              <span className="text-muted-foreground text-[11px]">K</span>
            </Button>
            <Button
              type="button"
              size="sm"
              variant="ghost"
              onClick={() => setSettingsOpen(true)}
              aria-label="Open settings"
              title="Settings (⌘,)"
              className="h-8 w-8 p-0"
            >
              <Settings className="h-4 w-4" />
            </Button>
            <ThemeToggle />
            <Button
              type="button"
              size="sm"
              variant="ghost"
              onClick={toggleInspector}
              aria-label="Toggle inspector"
              title="Toggle Inspector (⌘⌥I)"
              className="h-8 w-8 p-0"
            >
              <PanelRight className="h-4 w-4" />
            </Button>
          </div>
        </header>

        {/* Graph Editing & Viewport Toolbar (preserves accessible buttons for editing & tests) */}
        <div
          role="toolbar"
          aria-label="Graph editing"
          className="border-border bg-surface/65 flex flex-wrap items-center gap-1.5 border-b px-4 py-1.5 backdrop-blur-md"
        >
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={undoEdit}
            disabled={!canUndo(history)}
            aria-keyshortcuts="Control+Z"
          >
            Undo
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={redoEdit}
            disabled={!canRedo(history)}
            aria-keyshortcuts="Control+Shift+Z"
          >
            Redo
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={autoLayoutCurrentMode}
            disabled={nodeCount === 0}
            title="Recompute ELK layout (⌘L)"
            className="gap-1.5"
          >
            <LayoutGrid className="h-3.5 w-3.5" />
            Auto layout
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={() => canvasRef.current?.zoomIn()}
          >
            Zoom in
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={() => canvasRef.current?.zoomOut()}
          >
            Zoom out
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={() => canvasRef.current?.fit()}
          >
            Fit
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={() => setExportOpen(true)}
          >
            Export
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={() => canvasRef.current?.pan("left")}
          >
            Pan left
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={() => canvasRef.current?.pan("right")}
          >
            Pan right
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={() => canvasRef.current?.pan("up")}
          >
            Pan up
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={() => canvasRef.current?.pan("down")}
          >
            Pan down
          </Button>

          {lastCaptureNotice ? (
            <div className="glass-pill ml-auto flex items-center gap-2 rounded-full border px-3 py-1 text-xs">
              <span className="text-foreground-secondary max-w-48 truncate">
                Imported {lastCaptureNotice.title}
              </span>
              <button
                type="button"
                className="text-primary font-medium hover:underline"
                onClick={() => {
                  const sourceId = lastCaptureNotice.sourceId;
                  setLastCaptureNotice(null);
                  void generateGraph({
                    projectId: current.projectId,
                    sourceIds: [sourceId],
                  });
                }}
              >
                Generate Graph
              </button>
              <button
                type="button"
                aria-label="Dismiss import notice"
                className="text-muted-foreground hover:text-foreground"
                onClick={() => setLastCaptureNotice(null)}
              >
                ×
              </button>
            </div>
          ) : null}

          {bannerError ? (
            <p role="alert" className="text-small text-destructive ml-2">
              {bannerError}
            </p>
          ) : null}
        </div>

        {/* Center Canvas + Collapsible Right Liquid Glass Inspector */}
        <div className="flex min-h-0 flex-1 flex-col lg:flex-row">
          <DropPasteLayer
            className="bg-background relative min-h-0 min-w-0 flex-1"
            onPasteText={(text) => {
              setPastedText(text);
              setQuickNoteOpen(true);
            }}
          >
            <div className="absolute inset-0">
              <GraphCanvas
                canvasRef={canvasRef}
                graph={current}
                mode={mode}
                selection={selection}
                onSelection={(next) => {
                  setSelection((existing) =>
                    sameMembers(existing, next) ? existing : next,
                  );
                }}
                onMoveNodes={(moves) => {
                  applyEdit((editing) => ({
                    history: moveNodes(editing, modeRef.current, moves),
                  }));
                }}
                onConnectNodes={(sourceNodeId, targetNodeId) => {
                  connectNodes(
                    sourceNodeId,
                    targetNodeId,
                    defaultRelation(
                      modeRef.current,
                      historyRef.current.graph,
                      targetNodeId,
                    ),
                  );
                }}
                emptyActions={
                  !isControlledFixture
                    ? {
                        onCaptureRegion: () => void handleCapture("region"),
                        onQuickNote: () => setQuickNoteOpen(true),
                        onImportFiles: () => void handleImportFiles(),
                        onCreateConcept: createBlankConcept,
                      }
                    : undefined
                }
              />
            </div>
          </DropPasteLayer>

          {inspectorOpen || isControlledFixture ? (
            <GraphInspector
              className="glass-inspector"
              graph={current}
              mode={mode}
              selection={selection}
              searchQuery={searchQuery}
              activeTab={isControlledFixture ? "details" : inspectorTab}
              onTabChange={isControlledFixture ? undefined : openInspectorTab}
              sourcesCount={sources.length}
              sourcesSlot={
                isControlledFixture ? undefined : (
                  <SourcesPanel
                    onCapture={(captureMode) => handleCapture(captureMode)}
                    onImportFiles={handleImportFiles}
                    onOpenQuickNote={() => setQuickNoteOpen(true)}
                  />
                )
              }
              aiSlot={
                isControlledFixture ? undefined : (
                  <AiInspectorPanel
                    graph={current}
                    selection={selection}
                    onApplySummaryToNode={(nodeId, summary) => {
                      applyEdit((editing) => ({
                        history: describeNode(editing, nodeId, summary),
                      }));
                    }}
                  />
                )
              }
              onSelectNode={(nodeId, extend) => {
                setError(null);
                setSelection((existing) => selectNode(existing, nodeId, extend));
                if (!extend) {
                  canvasRef.current?.focusNode(nodeId);
                }
              }}
              onSelectEdge={(edgeId, extend) => {
                setError(null);
                setSelection((existing) => selectEdge(existing, edgeId, extend));
              }}
              onRename={(nodeId, label) => {
                applyEdit((editing) => ({ history: renameNode(editing, nodeId, label) }));
              }}
              onDescribe={(nodeId, description) => {
                applyEdit((editing) => ({
                  history: describeNode(editing, nodeId, description),
                }));
              }}
              onKindChange={(nodeId: string, kind: NodeKind) => {
                applyEdit((editing) => ({
                  history: changeNodeKind(editing, nodeId, kind),
                }));
              }}
              onCreateConcept={isControlledFixture ? undefined : createBlankConcept}
              onAddChild={() => {
                const parentId = selectionRef.current.nodeIds[0];
                if (!parentId || selectionRef.current.nodeIds.length !== 1) {
                  return;
                }
                const childId = crypto.randomUUID();
                const edgeId = crypto.randomUUID();
                const parentPosition = canvasRef.current?.positionOf(parentId) ?? {
                  x: 0,
                  y: 0,
                };
                applyEdit((editing) => ({
                  history: addChild(editing, {
                    parentId,
                    childId,
                    edgeId,
                    now: new Date().toISOString(),
                    mode: modeRef.current,
                    parentPosition,
                  }),
                  selection: { nodeIds: [childId], edgeIds: [] },
                }));
              }}
              onDuplicate={() => {
                const nodeIds = selectionRef.current.nodeIds;
                if (nodeIds.length === 0) {
                  return;
                }
                const positions: Record<string, { x: number; y: number }> = {};
                for (const nodeId of nodeIds) {
                  const point = canvasRef.current?.positionOf(nodeId);
                  if (point) {
                    positions[nodeId] = point;
                  }
                }
                applyEdit((editing) => {
                  const duplicated = duplicateSelection(editing, {
                    nodeIds,
                    nextId: () => crypto.randomUUID(),
                    now: new Date().toISOString(),
                    mode: modeRef.current,
                    positions,
                  });
                  return {
                    history: duplicated.history,
                    selection: { nodeIds: duplicated.nodeIds, edgeIds: [] },
                  };
                });
              }}
              onRequestDelete={() => setConfirmingDelete(true)}
              onConnect={connectNodes}
              onEdgeLabel={(edgeId, label) => {
                applyEdit((editing) => ({ history: labelEdge(editing, edgeId, label) }));
              }}
              onEdgeRelation={(edgeId, relation) => {
                applyEdit((editing) => ({
                  history: relateEdge(editing, edgeId, relation),
                }));
              }}
            />
          ) : null}
        </div>
      </div>

      {/* Global Dialogs & Overlays */}
      <GraphExportDialog
        open={exportOpen}
        onOpenChange={setExportOpen}
        capture={() => canvasRef.current?.screenGraph() ?? null}
      />

      {!isControlledFixture ? (
        <>
          <NewProjectDialog />
          <SettingsDialog />
          <QuickNoteDialog
            initialText={pastedText}
            onInitialTextConsumed={() => setPastedText(undefined)}
          />
          <ScreenPermissionDialog
            onRetryCapture={(captureMode) => handleCapture(captureMode)}
          />
          <ProposalReviewDialog
            currentGraph={current}
            onApplyProposal={handleApplyProposal}
          />
          <CommandMenu
            onAction={handleMenuAction}
            onFocusNode={handleFocusNode}
            onAssist={handleGlobalAssist}
          />
        </>
      ) : null}

      <AlertDialog open={confirmingDelete} onOpenChange={setConfirmingDelete}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Delete selection?</AlertDialogTitle>
            <AlertDialogDescription>
              {deleteConfirmation(current, selection)}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction
              className="bg-destructive text-destructive-foreground hover:opacity-90"
              onClick={() => {
                const selected = selectionRef.current;
                applyEdit((editing) => ({
                  history: deleteSelection(editing, selected),
                  selection: EMPTY_SELECTION,
                }));
              }}
            >
              Delete
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}

function SaveStatusBadge({ status }: { status: SaveStatus }) {
  if (status === "local") {
    return null;
  }
  const copy: Record<Exclude<SaveStatus, "local">, string> = {
    saved: "Saved",
    saving: "Saving…",
    unsaved: "Edited",
    error: "Save failed",
  };
  return (
    <span
      aria-label={`Save status: ${copy[status]}`}
      className={cn(
        "inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-medium",
        status === "saved" && "bg-muted text-muted-foreground",
        (status === "saving" || status === "unsaved") &&
          "bg-accent text-accent-foreground",
        status === "error" && "bg-destructive/15 text-destructive",
      )}
    >
      {status === "saving" ? (
        <Loader2 className="h-2.5 w-2.5 animate-spin" />
      ) : status === "saved" ? (
        <Check className="h-2.5 w-2.5" />
      ) : null}
      {copy[status]}
    </span>
  );
}

function sameMembers(left: EditorSelection, right: EditorSelection): boolean {
  return (
    sameSelection(left, right) ||
    (sameIds(left.nodeIds, right.nodeIds) && sameIds(left.edgeIds, right.edgeIds))
  );
}

function sameIds(left: readonly string[], right: readonly string[]): boolean {
  if (left.length !== right.length) {
    return false;
  }
  const ids = new Set(right);
  return left.every((id) => ids.has(id));
}

function isTypingTarget(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    target instanceof HTMLSelectElement ||
    (target instanceof HTMLElement && target.isContentEditable)
  );
}
