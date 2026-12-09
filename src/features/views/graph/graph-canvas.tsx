import { useCallback, useEffect, useRef, useState, type Ref } from "react";
import {
  Background,
  Controls,
  EdgeChangeset,
  MiniMap,
  NodeChangeset,
  ReactFlow,
  ReactFlowProvider,
  useEdgesState,
  useNodesState,
  useReactFlow,
  useViewport,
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
  type PanDirection,
} from "./viewport";
import "./graph-canvas.css";

const nodeTypes = {
  concept: ConceptFlowNode,
  card: CardFlowNode,
} satisfies NodeTypes;

const FIT_VIEW = { padding: 0.18, maxZoom: 1.05 } as const;
const DRAG_EPSILON = 0.5;

function motionMs(defaultMs: number): number {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
    return 0;
  }
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
    return 0;
  }
  return defaultMs;
}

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
  const {
    fitView,
    getViewport,
    setViewport,
    zoomIn: rfZoomIn,
    zoomOut: rfZoomOut,
    zoomTo,
  } = useReactFlow();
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
          void fitViewRef.current({ ...FIT_VIEW, duration: motionMs(420) });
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
      void fitViewRef.current({ ...FIT_VIEW, duration: motionMs(420) });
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

  const focusNodeAnimated = useCallback(
    (nodeId: string) => {
      void fitView({
        nodes: [{ id: nodeId }],
        padding: 0.45,
        minZoom: 0.9,
        maxZoom: 1.35,
        duration: motionMs(420),
      });
    },
    [fitView],
  );

  useEffect(() => {
    const handle: GraphCanvasHandle = {
      zoomIn() {
        void rfZoomIn({ duration: motionMs(260) });
      },
      zoomOut() {
        void rfZoomOut({ duration: motionMs(260) });
      },
      fit() {
        void fitView({ ...FIT_VIEW, duration: motionMs(420) });
      },
      focusNode(nodeId) {
        focusNodeAnimated(nodeId);
      },
      pan(direction) {
        void setViewport(panViewport(getViewport(), direction), {
          duration: motionMs(220),
        });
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
  }, [canvasRef, fitView, focusNodeAnimated, getViewport, rfZoomIn, rfZoomOut, setViewport]);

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
        onNodeDoubleClick={(_event, node) => {
          focusNodeAnimated(node.id);
        }}
        onPaneClick={(event) => {
          if (event.detail === 2) {
            void fitView({ ...FIT_VIEW, duration: motionMs(420) });
          }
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
        selectionOnDrag={false}
        selectionKeyCode="Shift"
        panOnDrag
        panOnScroll
        zoomOnScroll={false}
        zoomOnPinch
        zoomOnDoubleClick={false}
        deleteKeyCode={null}
        multiSelectionKeyCode={["Meta", "Control", "Shift"]}
        className="bg-background"
      >
        <Background />
        <Controls showInteractive={false} />
        {nodes.length > 0 ? (
          <MiniMap
            pannable
            zoomable
            ariaLabel="Graph overview minimap"
            className="graph-minimap"
          />
        ) : null}
      </ReactFlow>
      {nodes.length > 0 ? (
        <CanvasZoomPill
          selectedNodeId={
            selection.nodeIds.length === 1 ? (selection.nodeIds[0] ?? null) : null
          }
          onResetZoom={() => {
            void zoomTo(1, { duration: motionMs(360) });
          }}
          onFocusNode={focusNodeAnimated}
        />
      ) : null}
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

function CanvasZoomPill({
  selectedNodeId,
  onResetZoom,
  onFocusNode,
}: {
  selectedNodeId: string | null;
  onResetZoom: () => void;
  onFocusNode: (nodeId: string) => void;
}) {
  const { zoom } = useViewport();
  const zoomPercent = Math.round((Number.isFinite(zoom) ? zoom : 1) * 100);

  return (
    <div
      className="glass-pill bg-surface/85 border-border/80 absolute bottom-3 left-14 z-10 flex items-center gap-1 rounded-full border px-2 py-1 text-[11px] font-medium text-muted-foreground shadow-sm backdrop-blur-md"
      aria-label="Canvas zoom controls"
    >
      <button
        type="button"
        onClick={onResetZoom}
        aria-label="Reset zoom to 100%"
        title="Reset zoom to 100%"
        className="hover:text-foreground rounded-full px-1.5 py-0.5 tabular-nums transition-colors"
      >
        {zoomPercent}%
      </button>
      {selectedNodeId ? (
        <>
          <span className="bg-border h-3 w-px" aria-hidden="true" />
          <button
            type="button"
            onClick={() => onFocusNode(selectedNodeId)}
            className="text-primary hover:bg-primary/10 rounded-full px-2 py-0.5 transition-colors"
            title="Smoothly zoom in to selected node"
          >
            Zoom to node
          </button>
        </>
      ) : null}
    </div>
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
