import { useEffect, useRef, useState } from "react";
import {
  Background,
  Controls,
  ReactFlow,
  ReactFlowProvider,
  useEdgesState,
  useNodesState,
  useReactFlow,
  type NodeTypes,
  type OnSelectionChangeFunc,
} from "@xyflow/react";
import "@xyflow/react/dist/style.css";
import type { ViewMode } from "@/domain";
import type { KnowledgeGraph } from "@/domain";
import { hasCompleteLayout, buildLayoutRequest, layoutWithElk } from "@/lib/layout";
import {
  applyLayoutPositions,
  orientConnectorSides,
  xyflowAdapter,
  type GraphFlowEdge,
  type GraphFlowNode,
} from "@/lib/xyflow-adapter";
import { CardFlowNode, ConceptFlowNode } from "./nodes";
import "./graph-canvas.css";

const nodeTypes = {
  concept: ConceptFlowNode,
  card: CardFlowNode,
} satisfies NodeTypes;

const FIT_VIEW = { padding: 0.2, maxZoom: 1 } as const;

const VIEW_LABEL: Record<ViewMode, string> = {
  mind_map: "Mind Map",
  tree: "Tree",
  knowledge_graph: "Knowledge Graph",
  concept_cards: "Concept Cards",
};

type GraphCanvasProps = {
  graph: KnowledgeGraph;
  mode: ViewMode;
  selectedNodeId: string | null;
  onSelectedNodeId: (nodeId: string | null) => void;
};

export function GraphCanvas(props: GraphCanvasProps) {
  return (
    <ReactFlowProvider>
      <GraphCanvasInner {...props} />
    </ReactFlowProvider>
  );
}

function GraphCanvasInner({
  graph,
  mode,
  selectedNodeId,
  onSelectedNodeId,
}: GraphCanvasProps) {
  const [nodes, setNodes, onNodesChange] = useNodesState<GraphFlowNode>([]);
  const [edges, setEdges, onEdgesChange] = useEdgesState<GraphFlowEdge>([]);
  const [layoutFailed, setLayoutFailed] = useState(false);
  const { fitView } = useReactFlow();
  const fitViewRef = useRef(fitView);
  fitViewRef.current = fitView;
  const selectedRef = useRef(selectedNodeId);
  selectedRef.current = selectedNodeId;
  const layoutLock = useRef(false);

  useEffect(() => {
    let cancelled = false;
    layoutLock.current = true;
    setLayoutFailed(false);

    const view = xyflowAdapter.toView({ mode, graph });
    const withSelection = markSelected(view.nodes, selectedRef.current);
    setNodes(withSelection);
    setEdges(view.edges);

    const finish = (nextNodes: GraphFlowNode[]) => {
      if (cancelled) {
        return;
      }
      if (mode === "mind_map") {
        setEdges(orientConnectorSides(nextNodes, view.edges));
      }
      setNodes(markSelected(nextNodes, selectedRef.current));
      layoutLock.current = false;
      void fitViewRef.current(FIT_VIEW);
    };

    if (hasCompleteLayout(graph, mode)) {
      finish(withSelection);
      return () => {
        cancelled = true;
      };
    }

    const request = buildLayoutRequest(graph, mode);
    layoutWithElk(request)
      .then((result) => {
        if (cancelled || result.mode !== mode) {
          return;
        }
        finish(applyLayoutPositions(view.nodes, result));
      })
      .catch(() => {
        if (cancelled) {
          return;
        }
        layoutLock.current = false;
        setLayoutFailed(true);
      });

    return () => {
      cancelled = true;
    };
  }, [graph, mode, setEdges, setNodes]);

  useEffect(() => {
    setNodes((current) => markSelected(current, selectedNodeId));
  }, [selectedNodeId, setNodes]);

  useEffect(() => {
    const onResize = () => {
      void fitViewRef.current(FIT_VIEW);
    };
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  const onSelectionChange: OnSelectionChangeFunc<GraphFlowNode, GraphFlowEdge> = ({
    nodes: selectedNodes,
  }) => {
    if (layoutLock.current) {
      return;
    }
    onSelectedNodeId(selectedNodes[0]?.id ?? null);
  };

  return (
    <section
      aria-label={`${VIEW_LABEL[mode]} view`}
      data-view-mode={mode}
      className="graph-canvas relative h-full min-h-0"
    >
      <ReactFlow
        nodes={nodes}
        edges={edges}
        onNodesChange={onNodesChange}
        onEdgesChange={onEdgesChange}
        onSelectionChange={onSelectionChange}
        nodeTypes={nodeTypes}
        fitView
        fitViewOptions={FIT_VIEW}
        nodesDraggable={false}
        nodesConnectable={false}
        edgesReconnectable={false}
        elementsSelectable
        deleteKeyCode={null}
        multiSelectionKeyCode={null}
        className="bg-background"
      >
        <Background />
        <Controls showInteractive={false} />
      </ReactFlow>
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

function markSelected(
  nodes: GraphFlowNode[],
  selectedNodeId: string | null,
): GraphFlowNode[] {
  return nodes.map((node) => ({
    ...node,
    selected: node.id === selectedNodeId,
  }));
}
