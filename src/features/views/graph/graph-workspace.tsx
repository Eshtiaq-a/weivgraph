import { useCallback, useEffect, useRef, useState } from "react";
import { AppShell } from "@/components/layout/app-shell";
import { Header } from "@/components/layout/header";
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
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { ThemeToggle } from "@/components/theme/theme-toggle";
import type { EditorSelection } from "@/contracts";
import { WeivGraphError } from "@/contracts/errors";
import {
  DEFAULT_VIEW_MODE,
  VIEW_MODES,
  type KnowledgeGraph,
  type RelationKind,
  type ViewMode,
} from "@/domain";
import {
  canRedo,
  canUndo,
  createHistory,
  redo,
  undo,
  type GraphHistory,
} from "@/domain/graph/apply";
import { projectModeSwitch } from "@/lib/xyflow-adapter";
import {
  addChild,
  createEdge,
  defaultRelation,
  deleteConfirmation,
  deleteSelection,
  describeNode,
  duplicateSelection,
  labelEdge,
  moveNodes,
  relateEdge,
  renameNode,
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
  graph?: KnowledgeGraph;
};

type EditResult = {
  history: GraphHistory;
  selection?: EditorSelection;
};

/** Four projections of one knowledge graph. Edits go through the domain history. */
export function GraphWorkspace({ graph = fixtureGraph }: GraphWorkspaceProps) {
  const [history, setHistory] = useState(() => createHistory(graph));
  const [mode, setMode] = useState<ViewMode>(DEFAULT_VIEW_MODE);
  const [selection, setSelection] = useState<EditorSelection>(EMPTY_SELECTION);
  const [error, setError] = useState<string | null>(null);
  const [confirmingDelete, setConfirmingDelete] = useState(false);
  const [exportOpen, setExportOpen] = useState(false);
  const canvasRef = useRef<GraphCanvasHandle>(null);
  const historyRef = useRef(history);
  historyRef.current = history;
  const selectionRef = useRef(selection);
  selectionRef.current = selection;
  const modeRef = useRef(mode);
  modeRef.current = mode;

  const applyEdit = useCallback((change: (current: GraphHistory) => EditResult) => {
    try {
      const result = change(historyRef.current);
      historyRef.current = result.history;
      setHistory(result.history);
      setError(null);
      setSelection((current) =>
        selectionForGraph(result.history.graph, result.selection ?? current, "keep"),
      );
    } catch (caught) {
      if (caught instanceof WeivGraphError) {
        setError(caught.message);
        return;
      }
      throw caught;
    }
  }, []);

  const changeMode = useCallback((next: ViewMode) => {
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
  }, []);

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

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (confirmingDelete) {
        return;
      }
      const typing = isTypingTarget(event.target);
      const meta = event.metaKey || event.ctrlKey;
      if (meta && !event.altKey && event.key.toLowerCase() === "z") {
        if (typing) {
          return;
        }
        event.preventDefault();
        if (event.shiftKey) {
          redoEdit();
        } else {
          undoEdit();
        }
        return;
      }
      if (meta && !event.altKey && !event.shiftKey && event.key.toLowerCase() === "y") {
        if (typing) {
          return;
        }
        event.preventDefault();
        redoEdit();
        return;
      }
      if (meta && !event.altKey && !event.shiftKey) {
        const index = ["1", "2", "3", "4"].indexOf(event.key);
        if (index < 0 || typing) {
          return;
        }
        const next = VIEW_MODES[index];
        if (!next) {
          return;
        }
        event.preventDefault();
        changeMode(next);
        return;
      }
      if (
        (event.key === "Delete" || event.key === "Backspace") &&
        !meta &&
        !event.altKey
      ) {
        if (typing) {
          return;
        }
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
  }, [changeMode, confirmingDelete, redoEdit, undoEdit]);

  const current = history.graph;
  const nodeCount = current.nodes.length;
  const edgeCount = current.edges.length;

  return (
    <AppShell
      className="h-full"
      header={
        <Header
          title="WeivGraph"
          description={`${nodeCount} ${nodeCount === 1 ? "node" : "nodes"} · ${edgeCount} ${edgeCount === 1 ? "edge" : "edges"} · revision ${current.revision}`}
          actions={<ThemeToggle />}
        />
      }
    >
      <div className="flex h-full min-h-0 w-full flex-col overflow-hidden">
        <div className="border-border bg-surface overflow-x-auto border-b px-4 py-2">
          <Tabs
            value={mode}
            onValueChange={(value) => {
              const next = VIEW_MODES.find((item) => item === value);
              if (next) {
                changeMode(next);
              }
            }}
          >
            <TabsList aria-label="View mode" className="w-max">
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
        <div
          role="toolbar"
          aria-label="Graph editing"
          className="border-border flex flex-wrap items-center gap-2 border-b px-4 py-2"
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
          {error ? (
            <p role="alert" className="text-small text-destructive">
              {error}
            </p>
          ) : null}
        </div>
        <div className="flex min-h-0 flex-1 flex-col lg:flex-row">
          <div className="relative min-h-0 min-w-0 flex-1">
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
              />
            </div>
          </div>
          <GraphInspector
            graph={current}
            mode={mode}
            selection={selection}
            onSelectNode={(nodeId, extend) => {
              setError(null);
              setSelection((existing) => selectNode(existing, nodeId, extend));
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
        </div>
      </div>
      <GraphExportDialog
        open={exportOpen}
        onOpenChange={setExportOpen}
        capture={() => canvasRef.current?.screenGraph() ?? null}
      />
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
    </AppShell>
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
