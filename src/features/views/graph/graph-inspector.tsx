import { useEffect, useState, type ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import type { EditorSelection } from "@/contracts";
import {
  NODE_KINDS,
  RELATION_KINDS,
  type ConceptNode,
  type KnowledgeGraph,
  type NodeKind,
  type RelationEdge,
  type RelationKind,
  type ViewMode,
} from "@/domain";
import type { InspectorTab } from "@/stores/ui-store";
import { cn } from "@/lib/utils";
import { defaultRelation } from "./editor-commands";

const NODE_KIND_LABEL: Record<NodeKind, string> = {
  concept: "Concept",
  fact: "Fact",
  person: "Person",
  event: "Event",
};

const RELATION_LABEL: Record<RelationKind, string> = {
  related_to: "Related to",
  parent_of: "Parent of",
  supports: "Supports",
  contradicts: "Contradicts",
  example_of: "Example of",
  derived_from: "Derived from",
};

const selectClass =
  "border-border bg-surface text-foreground flex h-9 w-full rounded-md border px-3 text-sm shadow-sm";

type GraphInspectorProps = {
  graph: KnowledgeGraph;
  mode: ViewMode;
  selection: EditorSelection;
  onSelectNode: (nodeId: string, extend: boolean) => void;
  onSelectEdge: (edgeId: string, extend: boolean) => void;
  onRename: (nodeId: string, label: string) => void;
  onDescribe: (nodeId: string, description: string) => void;
  onKindChange?: (nodeId: string, kind: NodeKind) => void;
  onCreateConcept?: () => void;
  onAddChild: () => void;
  onDuplicate: () => void;
  onRequestDelete: () => void;
  onConnect: (sourceNodeId: string, targetNodeId: string, relation: RelationKind) => void;
  onEdgeLabel: (edgeId: string, label: string) => void;
  onEdgeRelation: (edgeId: string, relation: RelationKind) => void;
  searchQuery?: string;
  activeTab?: InspectorTab;
  onTabChange?: (tab: InspectorTab) => void;
  sourcesCount?: number;
  sourcesSlot?: ReactNode;
  aiSlot?: ReactNode;
  className?: string;
};

export function GraphInspector({
  graph,
  mode,
  selection,
  onSelectNode,
  onSelectEdge,
  onRename,
  onDescribe,
  onKindChange,
  onCreateConcept,
  onAddChild,
  onDuplicate,
  onRequestDelete,
  onConnect,
  onEdgeLabel,
  onEdgeRelation,
  searchQuery = "",
  activeTab = "details",
  onTabChange,
  sourcesCount,
  sourcesSlot,
  aiSlot,
  className,
}: GraphInspectorProps) {
  const selectedNodes = lookupNodes(graph, selection.nodeIds);
  const selectedEdges = lookupEdges(graph, selection.edgeIds);
  const oneNode =
    selectedNodes.length === 1 && selectedEdges.length === 0 ? selectedNodes[0] : null;
  const oneEdge =
    selectedEdges.length === 1 && selectedNodes.length === 0 ? selectedEdges[0] : null;
  const pair =
    selectedNodes.length === 2 && selectedEdges.length === 0 ? selectedNodes : null;
  const canDelete = selectedNodes.length > 0 || selectedEdges.length > 0;
  const hasTabs = Boolean(onTabChange && (sourcesSlot || aiSlot));

  return (
    <aside
      aria-label="Inspector"
      className={cn(
        "border-border bg-surface flex max-h-72 min-h-0 w-full shrink-0 flex-col gap-4 overflow-y-auto border-t p-4 lg:max-h-none lg:w-80 lg:border-t-0 lg:border-l",
        className,
      )}
    >
      {hasTabs ? (
        <div
          role="tablist"
          aria-label="Inspector sections"
          className="bg-muted/70 grid grid-cols-3 gap-1 rounded-lg p-1"
        >
          {(
            [
              ["details", "Details"],
              [
                "sources",
                typeof sourcesCount === "number" && sourcesCount > 0
                  ? `Sources (${sourcesCount})`
                  : "Sources",
              ],
              ["ai", "AI Assist"],
            ] as const
          ).map(([tab, title]) => (
            <button
              key={tab}
              type="button"
              role="tab"
              aria-selected={activeTab === tab}
              onClick={() => onTabChange?.(tab)}
              className={cn(
                "rounded-md px-2 py-1 text-xs font-medium transition-colors",
                activeTab === tab
                  ? "bg-surface text-foreground shadow-sm"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              {title}
            </button>
          ))}
        </div>
      ) : null}

      {hasTabs && activeTab === "sources" && sourcesSlot ? (
        <div className="flex min-h-0 flex-1 flex-col">{sourcesSlot}</div>
      ) : hasTabs && activeTab === "ai" && aiSlot ? (
        <div className="flex min-h-0 flex-1 flex-col">{aiSlot}</div>
      ) : (
        <>
          <div className="flex flex-col gap-3">
            {oneNode ? (
              <NodeFields
                node={oneNode}
                onRename={onRename}
                onDescribe={onDescribe}
                onKindChange={onKindChange}
              />
            ) : null}
            {oneEdge ? (
              <EdgeFields
                edge={oneEdge}
                onEdgeLabel={onEdgeLabel}
                onEdgeRelation={onEdgeRelation}
              />
            ) : null}
            {pair?.[0] && pair[1] ? (
              <ConnectFields
                source={pair[0]}
                target={pair[1]}
                graph={graph}
                mode={mode}
                onConnect={onConnect}
              />
            ) : null}
            {!oneNode && !oneEdge && !pair ? (
              <p className="text-small text-muted-foreground">
                {canDelete
                  ? `${selectedNodes.length} nodes and ${selectedEdges.length} links selected.`
                  : "Select a node or a link. Shift-click to select more than one."}
              </p>
            ) : null}
            <div className="flex flex-wrap gap-2">
              {onCreateConcept ? (
                <Button type="button" size="sm" variant="outline" onClick={onCreateConcept}>
                  Add node
                </Button>
              ) : null}
              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={onAddChild}
                disabled={!oneNode}
              >
                Add child
              </Button>
              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={onDuplicate}
                disabled={selectedNodes.length === 0}
              >
                Duplicate
              </Button>
              <Button
                type="button"
                size="sm"
                variant="outline"
                className="text-destructive"
                onClick={onRequestDelete}
                disabled={!canDelete}
              >
                Delete
              </Button>
            </div>
          </div>
          <NodeList
            graph={graph}
            selectedIds={selection.nodeIds}
            searchQuery={searchQuery}
            onSelectNode={onSelectNode}
          />
          <EdgeList
            graph={graph}
            selectedIds={selection.edgeIds}
            onSelectEdge={onSelectEdge}
          />
        </>
      )}
    </aside>
  );
}

function NodeFields({
  node,
  onRename,
  onDescribe,
  onKindChange,
}: {
  node: ConceptNode;
  onRename: (nodeId: string, label: string) => void;
  onDescribe: (nodeId: string, description: string) => void;
  onKindChange?: (nodeId: string, kind: NodeKind) => void;
}) {
  const [label, setLabel] = useState(node.label);
  const [description, setDescription] = useState(node.summary ?? "");

  useEffect(() => {
    setLabel(node.label);
    setDescription(node.summary ?? "");
  }, [node.id, node.label, node.summary]);

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-col gap-1.5">
        <Label htmlFor={`node-name-${node.id}`}>Name</Label>
        <Input
          id={`node-name-${node.id}`}
          value={label}
          onChange={(event) => setLabel(event.target.value)}
          onBlur={() => onRename(node.id, label)}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.currentTarget.blur();
            }
          }}
        />
      </div>
      {onKindChange ? (
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`node-kind-${node.id}`}>Type</Label>
          <select
            id={`node-kind-${node.id}`}
            className={selectClass}
            value={node.kind}
            onChange={(event) => {
              const next = event.target.value;
              if ((NODE_KINDS as readonly string[]).includes(next)) {
                onKindChange(node.id, next as NodeKind);
              }
            }}
          >
            {NODE_KINDS.map((kind) => (
              <option key={kind} value={kind}>
                {NODE_KIND_LABEL[kind]}
              </option>
            ))}
          </select>
        </div>
      ) : null}
      <div className="flex flex-col gap-1.5">
        <Label htmlFor={`node-description-${node.id}`}>Description</Label>
        <Textarea
          id={`node-description-${node.id}`}
          value={description}
          onChange={(event) => setDescription(event.target.value)}
          onBlur={() => onDescribe(node.id, description)}
        />
      </div>
    </div>
  );
}

function EdgeFields({
  edge,
  onEdgeLabel,
  onEdgeRelation,
}: {
  edge: RelationEdge;
  onEdgeLabel: (edgeId: string, label: string) => void;
  onEdgeRelation: (edgeId: string, relation: RelationKind) => void;
}) {
  const [label, setLabel] = useState(edge.label ?? "");

  useEffect(() => {
    setLabel(edge.label ?? "");
  }, [edge.id, edge.label]);

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-col gap-1.5">
        <Label htmlFor={`edge-label-${edge.id}`}>Link label</Label>
        <Input
          id={`edge-label-${edge.id}`}
          value={label}
          onChange={(event) => setLabel(event.target.value)}
          onBlur={() => onEdgeLabel(edge.id, label)}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.currentTarget.blur();
            }
          }}
        />
      </div>
      <RelationSelect
        id={`edge-relation-${edge.id}`}
        value={edge.relation}
        onChange={(relation) => onEdgeRelation(edge.id, relation)}
      />
    </div>
  );
}

function ConnectFields({
  source,
  target,
  graph,
  mode,
  onConnect,
}: {
  source: ConceptNode;
  target: ConceptNode;
  graph: KnowledgeGraph;
  mode: ViewMode;
  onConnect: (sourceNodeId: string, targetNodeId: string, relation: RelationKind) => void;
}) {
  const [relation, setRelation] = useState<RelationKind>(() =>
    defaultRelation(mode, graph, target.id),
  );

  useEffect(() => {
    setRelation(defaultRelation(mode, graph, target.id));
  }, [graph, mode, target.id]);

  return (
    <div className="flex flex-col gap-3">
      <p className="text-small">
        Link {source.label} to {target.label}
      </p>
      <RelationSelect id="new-relation" value={relation} onChange={setRelation} />
      <Button
        type="button"
        size="sm"
        onClick={() => onConnect(source.id, target.id, relation)}
      >
        Connect
      </Button>
    </div>
  );
}

function RelationSelect({
  id,
  value,
  onChange,
}: {
  id: string;
  value: RelationKind;
  onChange: (relation: RelationKind) => void;
}) {
  return (
    <div className="flex flex-col gap-1.5">
      <Label htmlFor={id}>Relation</Label>
      <select
        id={id}
        className={selectClass}
        value={value}
        onChange={(event) => {
          const next = event.target.value;
          if (isRelation(next)) {
            onChange(next);
          }
        }}
      >
        {RELATION_KINDS.map((kind) => (
          <option key={kind} value={kind}>
            {RELATION_LABEL[kind]}
          </option>
        ))}
      </select>
    </div>
  );
}

function NodeList({
  graph,
  selectedIds,
  searchQuery = "",
  onSelectNode,
}: {
  graph: KnowledgeGraph;
  selectedIds: readonly string[];
  searchQuery?: string;
  onSelectNode: (nodeId: string, extend: boolean) => void;
}) {
  const needle = searchQuery.trim().toLowerCase();
  const visibleNodes = needle
    ? graph.nodes.filter(
        (n) =>
          n.label.toLowerCase().includes(needle) ||
          (n.summary ?? "").toLowerCase().includes(needle),
      )
    : graph.nodes;

  return (
    <div className="flex flex-col gap-1.5">
      <h2 className="text-meta">
        Nodes{needle ? ` (${visibleNodes.length}/${graph.nodes.length})` : ""}
      </h2>
      <ul aria-label="Nodes" className="flex flex-col gap-1">
        {visibleNodes.map((node) => {
          const selected = selectedIds.includes(node.id);
          return (
            <li key={node.id}>
              <button
                type="button"
                aria-pressed={selected}
                className={cn(
                  "hover:bg-muted w-full truncate rounded-md px-2 py-1 text-left text-sm",
                  selected && "bg-muted",
                )}
                onClick={(event) =>
                  onSelectNode(node.id, event.shiftKey || event.metaKey || event.ctrlKey)
                }
              >
                {node.label}
              </button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

function EdgeList({
  graph,
  selectedIds,
  onSelectEdge,
}: {
  graph: KnowledgeGraph;
  selectedIds: readonly string[];
  onSelectEdge: (edgeId: string, extend: boolean) => void;
}) {
  return (
    <div className="flex flex-col gap-1.5">
      <h2 className="text-meta">Links</h2>
      <ul aria-label="Links" className="flex flex-col gap-1">
        {graph.edges.map((edge) => {
          const selected = selectedIds.includes(edge.id);
          return (
            <li key={edge.id}>
              <button
                type="button"
                aria-pressed={selected}
                className={cn(
                  "hover:bg-muted w-full truncate rounded-md px-2 py-1 text-left text-sm",
                  selected && "bg-muted",
                )}
                onClick={(event) =>
                  onSelectEdge(edge.id, event.shiftKey || event.metaKey || event.ctrlKey)
                }
              >
                {linkTitle(graph, edge)}
              </button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

function linkTitle(graph: KnowledgeGraph, edge: RelationEdge): string {
  const source =
    graph.nodes.find((node) => node.id === edge.sourceNodeId)?.label ?? "Unknown";
  const target =
    graph.nodes.find((node) => node.id === edge.targetNodeId)?.label ?? "Unknown";
  const twins = graph.edges.filter(
    (item) =>
      item.sourceNodeId === edge.sourceNodeId && item.targetNodeId === edge.targetNodeId,
  );
  const base = `${source} to ${target}`;
  return twins.length > 1 ? `${base}, ${RELATION_LABEL[edge.relation]}` : base;
}

function lookupNodes(graph: KnowledgeGraph, ids: readonly string[]): ConceptNode[] {
  return ids.flatMap((id) => {
    const node = graph.nodes.find((item) => item.id === id);
    return node ? [node] : [];
  });
}

function lookupEdges(graph: KnowledgeGraph, ids: readonly string[]): RelationEdge[] {
  return ids.flatMap((id) => {
    const edge = graph.edges.find((item) => item.id === id);
    return edge ? [edge] : [];
  });
}

function isRelation(value: string): value is RelationKind {
  return (RELATION_KINDS as readonly string[]).includes(value);
}
