import { useCallback, useEffect, useRef, useState, type Ref } from "react";
import {
  Background,
  Controls,
  EdgeChangeset,
  NodeChangeset,
  ReactFlow,
  ReactFlowProvider,
  useEdgesState,
  useNodesState,
  useReactFlow,
  type NodeTypes,
  type OnSelectionChangeFunc,
} from "@xyflow/react";
import "@xyflow/react/dist/style.css";
import type { EditorSelection } from "@/contracts";
import type { KnowledgeGraph, ViewMode } from "@/domain";
import { buildLayoutRequest, layoutWithElk } from "@/lib/layout";
import {
  applyLayoutPositions,
  orientConnectorSides,
  xyflowAdapter,
  type GraphFlowEdge,
  type GraphFlowNode,
} from "@/lib/xyflow-adapter";
import {
  emptyPositionMemory,
  rememberAutomaticLayout,
  resolveDisplayedPositions,
  type Point,
  type PositionMemory,
} from "./canvas-positions";
import type { NodeMove } from "./editor-commands";
import type { ScreenGraph } from "./image-export";
import { CardFlowNode, ConceptFlowNode } from "./nodes";
import { toScreenGraph } from "./screen-graph";
import {
  MAX_ZOOM,
  MIN_ZOOM,
  panViewport,
  zoomViewport,
  type PanDirection,
} from "./viewport";
import "./graph-canvas.css";

const nodeTypes = {
  concept: ConceptFlowNode,
  card: CardFlowNode,
} satisfies NodeTypes;

const FIT_VIEW = { padding: 0.2, maxZoom: 1 } as const;
const DRAG_EPSILON = 0.5;

const VIEW_LABEL: Record<ViewMode, string> = {
  mind_map: "Mind Map",
  tree: "Tree",
  knowledge_graph: "Knowledge Graph",
  concept_cards: "Concept Cards",
};

export type GraphCanvasHandle = {
  zoomIn: () => void;
  zoomOut: () => void;
  fit: () => void;
  focusNode: (nodeId: string) => void;
  pan: (direction: PanDirection) => void;
  positionOf: (nodeId: string) => Point | null;
  /** Nodes and edges currently drawn, including dragged positions. */
  screenGraph: () => ScreenGraph | null;
};

type GraphCanvasProps = {
  canvasRef?: Ref<GraphCanvasHandle>;
  graph: KnowledgeGraph;
  mode: ViewMode;
  selection: EditorSelection;
  onSelection: (selection: EditorSelection) => void;
  onMoveNodes: (moves: NodeMove[]) => void;
  onConnectNodes: (sourceNodeId: string, targetNodeId: string) => void;
  emptyActions?: {
    onQuickNote?: () => void;
    onCaptureRegion?: () => void;
    onImportFiles?: () => void;
    onCreateConcept?: () => void;
  };
};

export function GraphCanvas(props: GraphCanvasProps) {
  return (
    <ReactFlowProvider>
      <GraphCanvasInner {...props} />
    </ReactFlowProvider>
  );
}

function GraphCanvasInner({
  canvasRef,
  graph,
  mode,
  selection,
  onSelection,
  onMoveNodes,
  onConnectNodes,
  emptyActions,
}: GraphCanvasProps) {
  const [nodes, setNodes, onNodesChange] = useNodesState<GraphFlowNode>([]);
  const [edges, setEdges, onEdgesChange] = useEdgesState<GraphFlowEdge>([]);
  const [layoutFailed, setLayoutFailed] = useState(false);
  const { fitView, getViewport, setViewport } = useReactFlow();
  const fitViewRef = useRef(fitView);
  fitViewRef.current = fitView;
  const nodesRef = useRef(nodes);
  nodesRef.current = nodes;
  const edgesRef = useRef(edges);
  edgesRef.current = edges;
  const selectionRef = useRef(selection);
  selectionRef.current = selection;
  const modeRef = useRef<ViewMode | null>(null);
  const memoryRef = useRef<PositionMemory>(emptyPositionMemory());
  const layoutLock = useRef(false);
  const syncing = useRef(false);
  const pointerInCanvas = useRef(false);
  const dragStart = useRef(new Map<string, Point>());

  const beginSync = useCallback(() => {
    syncing.current = true;
    requestAnimationFrame(() => {
      syncing.current = false;
    });
  }, []);

  useEffect(() => {
    let cancelled = false;
    const sameMode = modeRef.current === mode;
    const previous = sameMode
      ? new Map(nodesRef.current.map((node) => [node.id, node.position]))
      : new Map<string, Point>();
    modeRef.current = mode;
    setLayoutFailed(false);

    const view = xyflowAdapter.toView({ mode, graph });
    const stored = storedPoints(graph, mode);
    const resolved = resolveDisplayedPositions(
      mode,
      view.nodes,
      stored,
      previous,
      memoryRef.current,
    );

    const show = (nextNodes: GraphFlowNode[], memory: PositionMemory) => {
      if (cancelled) {
        return;
      }
      memoryRef.current = memory;
      const selectedNodes = applyNodeSelection(
        enableEditing(nextNodes),
        selectionRef.current.nodeIds,
      );
      const oriented =
        mode === "mind_map"
          ? orientConnectorSides(selectedNodes, view.edges)
          : view.edges;
      beginSync();
      setNodes(selectedNodes);
      setEdges(
        applyEdgeSelection(enableEdgeEditing(oriented), selectionRef.current.edgeIds),
      );
    };

    if (resolved.elk) {
      layoutLock.current = true;
      show(resolved.nodes, memoryRef.current);
      const request = buildLayoutRequest(graph, mode);
      layoutWithElk(request)
        .then((result) => {
          if (cancelled || result.mode !== mode) {
            return;
          }
          const laidOut = applyLayoutPositions(view.nodes, result);
          const remembered = rememberAutomaticLayout(
            memoryRef.current,
            mode,
            laidOut,
            stored,
          );
          show(remembered.nodes, remembered.memory);
          layoutLock.current = false;
          void fitViewRef.current(FIT_VIEW);
        })
        .catch(() => {
          if (cancelled) {
            return;
          }
          const remembered = rememberAutomaticLayout(
            memoryRef.current,
            mode,
            resolved.nodes,
            stored,
          );
          show(remembered.nodes, remembered.memory);
          layoutLock.current = false;
          setLayoutFailed(true);
        });
      return () => {
        cancelled = true;
      };
    }

    show(resolved.nodes, resolved.memory);
    layoutLock.current = false;
    if (!sameMode) {
      void fitViewRef.current(FIT_VIEW);
    }

    return () => {
      cancelled = true;
    };
  }, [beginSync, graph, mode, setEdges, setLayoutFailed, setNodes]);

  useEffect(() => {
    beginSync();
    setNodes((current) => applyNodeSelection(current, selection.nodeIds));
    setEdges((current) => applyEdgeSelection(current, selection.edgeIds));
  }, [beginSync, selection, setEdges, setNodes]);

  useEffect(() => {
    const onResize = () => {
      void fitViewRef.current(FIT_VIEW);
    };
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  useEffect(() => {
    const handle: GraphCanvasHandle = {
      zoomIn() {
        void setViewport(zoomViewport(getViewport(), "in"), { duration: 0 });
      },
      zoomOut() {
        void setViewport(zoomViewport(getViewport(), "out"), { duration: 0 });
      },
      fit() {
        void fitView(FIT_VIEW);
      },
      focusNode(nodeId) {
        void fitView({
          nodes: [{ id: nodeId }],
          padding: 0.5,
          maxZoom: 1.15,
          duration: 200,
        });
      },
      pan(direction) {
        void setViewport(panViewport(getViewport(), direction), { duration: 0 });
      },
      positionOf(nodeId) {
        const node = nodesRef.current.find((item) => item.id === nodeId);
        return node ? { x: node.position.x, y: node.position.y } : null;
      },
      screenGraph() {
        const currentMode = modeRef.current;
        if (!currentMode) {
          return null;
        }
        return toScreenGraph(currentMode, nodesRef.current, edgesRef.current);
      },
    };
    if (!canvasRef) {
      return;
    }
    if (typeof canvasRef === "function") {
      canvasRef(handle);
      return () => {
        canvasRef(null);
      };
    }
    canvasRef.current = handle;
    return () => {
      canvasRef.current = null;
    };
  }, [canvasRef, fitView, getViewport, setViewport]);

  const onSelectionChange: OnSelectionChangeFunc<GraphFlowNode, GraphFlowEdge> = ({
    nodes: selectedNodes,
    edges: selectedEdges,
  }) => {
    if (layoutLock.current || syncing.current || !pointerInCanvas.current) {
      return;
    }
    pointerInCanvas.current = false;
    onSelection(
      xyflowAdapter.toSelection(
        selectedNodes.map((node) => node.id),
        selectedEdges.map((edge) => edge.id),
      ),
    );
  };

  return (
    <section
      aria-label={`${VIEW_LABEL[mode]} view`}
      data-view-mode={mode}
      className="graph-canvas relative h-full min-h-0"
      onPointerDown={(event) => {
        if (event.button === 0) {
          pointerInCanvas.current = true;
        }
      }}
      onPointerUp={() => {
        requestAnimationFrame(() => {
          pointerInCanvas.current = false;
        });
      }}
    >
      <ReactFlow
        nodes={nodes}
        edges={edges}
        onNodesChange={(changes) => {
          const rest = changes
            .toArray()
            .filter((change) => change.type !== "select" && change.type !== "remove");
          if (rest.length > 0) {
            onNodesChange(new NodeChangeset(rest));
          }
        }}
        onEdgesChange={(changes) => {
          const rest = changes
            .toArray()
            .filter((change) => change.type !== "select" && change.type !== "remove");
          if (rest.length > 0) {
            onEdgesChange(new EdgeChangeset(rest));
          }
        }}
        onSelectionChange={onSelectionChange}
        onNodeDragStart={(_event, _node, dragged) => {
          dragStart.current = new Map(
            dragged.map((node) => [node.id, { x: node.position.x, y: node.position.y }]),
          );
        }}
        onNodeDragStop={(_event, _node, dragged) => {
          const moves = dragged
            .filter((node) => {
              const start = dragStart.current.get(node.id);
              if (!start) {
                return true;
              }
              return (
                Math.abs(start.x - node.position.x) > DRAG_EPSILON ||
                Math.abs(start.y - node.position.y) > DRAG_EPSILON
              );
            })
            .map((node) => ({
              nodeId: node.id,
              x: node.position.x,
              y: node.position.y,
            }));
          if (moves.length > 0) {
            onMoveNodes(moves);
          }
        }}
        onConnect={(connection) => {
          if (!connection.source || !connection.target) {
            return;
          }
          if (connection.source === connection.target) {
            return;
          }
          onConnectNodes(connection.source, connection.target);
        }}
        nodeTypes={nodeTypes}
        fitView
        fitViewOptions={FIT_VIEW}
        minZoom={MIN_ZOOM}
        maxZoom={MAX_ZOOM}
        nodesDraggable
        nodesConnectable
        edgesReconnectable={false}
        elementsSelectable
        selectionOnDrag
        panOnScroll
        panOnDrag={[1, 2]}
        zoomOnScroll
        zoomOnPinch
        deleteKeyCode={null}
        multiSelectionKeyCode={["Meta", "Control", "Shift"]}
        className="bg-background"
      >
        <Background />
        <Controls showInteractive={false} />
      </ReactFlow>
      {graph.nodes.length === 0 && emptyActions ? (
        <div className="pointer-events-none absolute inset-0 flex items-center justify-center p-6">
          <div className="glass-floating bg-surface/90 border-border pointer-events-auto flex max-w-md flex-col items-center gap-3 rounded-2xl border p-6 text-center shadow-lg">
            <h3 className="text-foreground text-base font-semibold">
              Start building visual knowledge
            </h3>
            <p className="text-muted-foreground text-xs leading-relaxed">
              Capture a lecture slide or screenshot, paste notes from a video, drop a PDF or
              image anywhere on the window, or create a concept manually.
            </p>
            <div className="mt-1 flex flex-wrap items-center justify-center gap-2">
              {emptyActions.onCaptureRegion ? (
                <button
                  type="button"
                  onClick={emptyActions.onCaptureRegion}
                  className="bg-primary text-primary-foreground rounded-lg px-3 py-1.5 text-xs font-medium shadow-sm hover:opacity-95"
                >
                  Capture Screenshot ⌘⇧2
                </button>
              ) : null}
              {emptyActions.onQuickNote ? (
                <button
                  type="button"
                  onClick={emptyActions.onQuickNote}
                  className="bg-secondary text-secondary-foreground hover:bg-muted rounded-lg px-3 py-1.5 text-xs font-medium"
                >
                  Quick Note ⌘⇧N
                </button>
              ) : null}
              {emptyActions.onImportFiles ? (
                <button
                  type="button"
                  onClick={emptyActions.onImportFiles}
                  className="bg-secondary text-secondary-foreground hover:bg-muted rounded-lg px-3 py-1.5 text-xs font-medium"
                >
                  Import File… ⌘O
                </button>
              ) : null}
              {emptyActions.onCreateConcept ? (
                <button
                  type="button"
                  onClick={emptyActions.onCreateConcept}
                  className="border-border text-foreground hover:bg-muted rounded-lg border px-3 py-1.5 text-xs font-medium"
                >
                  + Blank Concept
                </button>
              ) : null}
            </div>
          </div>
        </div>
      ) : null}
      {layoutFailed ? (
        <p
          className="text-meta bg-surface/90 border-border absolute bottom-3 left-14 rounded-md border px-2 py-1"
          role="status"
        >
          Showing a fallback arrangement. Layout did not finish.
        </p>
      ) : null}
    </section>
  );
}

function storedPoints(graph: KnowledgeGraph, mode: ViewMode): Map<string, Point> {
  const points = new Map<string, Point>();
  for (const layout of graph.layouts) {
    if (layout.viewMode === mode) {
      points.set(layout.nodeId, { x: layout.x, y: layout.y });
    }
  }
  return points;
}

function enableEditing(nodes: GraphFlowNode[]): GraphFlowNode[] {
  return nodes.map((node) => ({
    ...node,
    draggable: true,
    connectable: true,
    selectable: true,
    deletable: false,
  }));
}

function enableEdgeEditing(edges: GraphFlowEdge[]): GraphFlowEdge[] {
  return edges.map((edge) => ({
    ...edge,
    selectable: true,
    deletable: false,
    reconnectable: false,
  }));
}

function applyNodeSelection(
  nodes: GraphFlowNode[],
  nodeIds: readonly string[],
): GraphFlowNode[] {
  const selected = new Set(nodeIds);
  let changed = false;
  const next = nodes.map((node) => {
    const isSelected = selected.has(node.id);
    if (Boolean(node.selected) === isSelected) {
      return node;
    }
    changed = true;
    return { ...node, selected: isSelected };
  });
  return changed ? next : nodes;
}

function applyEdgeSelection(
  edges: GraphFlowEdge[],
  edgeIds: readonly string[],
): GraphFlowEdge[] {
  const selected = new Set(edgeIds);
  let changed = false;
  const next = edges.map((edge) => {
    const isSelected = selected.has(edge.id);
    if (Boolean(edge.selected) === isSelected) {
      return edge;
    }
    changed = true;
    return { ...edge, selected: isSelected };
  });
  return changed ? next : edges;
}
