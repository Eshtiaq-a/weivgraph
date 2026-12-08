import { useCallback, useEffect, useState } from "react";
import { AppShell } from "@/components/layout/app-shell";
import { Header } from "@/components/layout/header";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { ThemeToggle } from "@/components/theme/theme-toggle";
import {
  DEFAULT_VIEW_MODE,
  VIEW_MODES,
  type KnowledgeGraph,
  type ViewMode,
} from "@/domain";
import { projectModeSwitch } from "@/lib/xyflow-adapter";
import { fixtureGraph } from "./fixture";
import { GraphCanvas } from "./graph-canvas";

const VIEW_LABEL: Record<ViewMode, string> = {
  mind_map: "Mind Map",
  tree: "Tree",
  knowledge_graph: "Knowledge Graph",
  concept_cards: "Concept Cards",
};

type GraphWorkspaceProps = {
  graph?: KnowledgeGraph;
};

/** Four projections of one knowledge graph. Mode changes do not edit the graph. */
export function GraphWorkspace({ graph = fixtureGraph }: GraphWorkspaceProps) {
  const [mode, setMode] = useState<ViewMode>(DEFAULT_VIEW_MODE);
  const [selectedNodeId, setSelectedNodeId] = useState<string | null>(null);

  const changeMode = useCallback(
    (next: ViewMode) => {
      setMode((current) => {
        if (next === current) {
          return current;
        }
        const projected = projectModeSwitch(graph, {
          projectId: graph.projectId,
          from: current,
          to: next,
          selectedNodeId,
        });
        setSelectedNodeId(projected.selection.nodeIds[0] ?? null);
        return projected.model.mode;
      });
    },
    [graph, selectedNodeId],
  );

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (!(event.metaKey || event.ctrlKey) || event.altKey || event.shiftKey) {
        return;
      }
      const target = event.target;
      if (
        target instanceof HTMLInputElement ||
        target instanceof HTMLTextAreaElement ||
        target instanceof HTMLSelectElement
      ) {
        return;
      }
      const index = ["1", "2", "3", "4"].indexOf(event.key);
      if (index < 0) {
        return;
      }
      const next = VIEW_MODES[index];
      if (!next) {
        return;
      }
      event.preventDefault();
      changeMode(next);
    }

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [changeMode]);

  return (
    <AppShell
      className="h-full"
      header={
        <Header
          title="WeivGraph"
          description={`${graph.nodes.length} ${graph.nodes.length === 1 ? "node" : "nodes"} · ${graph.edges.length} ${graph.edges.length === 1 ? "edge" : "edges"} · revision ${graph.revision}`}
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
        <div className="relative min-h-0 flex-1">
          <div className="absolute inset-0">
            <GraphCanvas
              graph={graph}
              mode={mode}
              selectedNodeId={selectedNodeId}
              onSelectedNodeId={setSelectedNodeId}
            />
          </div>
        </div>
      </div>
    </AppShell>
  );
}
