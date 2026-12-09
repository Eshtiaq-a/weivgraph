import {
  AlertCircle,
  BookOpenText,
  Check,
  FileText,
  GitCompareArrows,
  GitFork,
  KeyRound,
  Minimize2,
  Network,
  Settings2,
  Sparkles,
  WandSparkles,
  X,
} from "lucide-react";
import { useEffect, useState } from "react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Spinner } from "@/components/ui/spinner";
import type { EditorSelection } from "@/contracts";
import type { AssistAction } from "@/contracts/assist";
import {
  LIMITS,
  type ConceptNode,
  type KnowledgeGraph,
  type RelationEdge,
} from "@/domain";
import { cn } from "@/lib/utils";
import { isTauri } from "@/services/api";
import { useAiStore } from "@/stores/ai-store";
import { useUiStore } from "@/stores/ui-store";
import {
  ASSIST_ACTION_LABELS,
  PROVIDER_LABELS,
  isAiKeyError,
} from "./ai-helpers";

export type AiInspectorPanelProps = {
  graph: KnowledgeGraph;
  selection: EditorSelection;
  onApplySummaryToNode: (nodeId: string, summary: string) => void;
  className?: string;
};

export function AiInspectorPanel({
  graph,
  selection,
  onApplySummaryToNode,
  className,
}: AiInspectorPanelProps) {
  const credentials = useAiStore((s) => s.credentials);
  const settings = useAiStore((s) => s.settings);
  const loadingConfig = useAiStore((s) => s.loadingConfig);
  const busyLabel = useAiStore((s) => s.busyLabel);
  const explanation = useAiStore((s) => s.explanation);
  const error = useAiStore((s) => s.error);
  const refreshConfig = useAiStore((s) => s.refreshConfig);
  const updateSettings = useAiStore((s) => s.updateSettings);
  const runAssist = useAiStore((s) => s.runAssist);
  const clearExplanation = useAiStore((s) => s.clearExplanation);
  const clearError = useAiStore((s) => s.clearError);

  const setSettingsOpen = useUiStore((s) => s.setSettingsOpen);

  const [instruction, setInstruction] = useState("");
  const [savedSummaryForKey, setSavedSummaryForKey] = useState<string | null>(null);

  useEffect(() => {
    if (isTauri() && credentials === null && !loadingConfig) {
      void refreshConfig();
    }
  }, [credentials, loadingConfig, refreshConfig]);

  const selectedNodes: ConceptNode[] = selection.nodeIds.flatMap((id) => {
    const found = graph.nodes.find((n) => n.id === id);
    return found ? [found] : [];
  });
  const selectedEdges: RelationEdge[] = selection.edgeIds.flatMap((id) => {
    const found = graph.edges.find((e) => e.id === id);
    return found ? [found] : [];
  });

  const singleNode =
    selectedNodes.length === 1 && selectedEdges.length === 0 ? (selectedNodes[0] ?? null) : null;
  const singleEdge =
    selectedEdges.length === 1 && selectedNodes.length === 0 ? (selectedEdges[0] ?? null) : null;
  const nodePair =
    selectedNodes.length === 2 && selectedEdges.length === 0 && selectedNodes[0] && selectedNodes[1]
      ? ([selectedNodes[0], selectedNodes[1]] as const)
      : null;

  const engineMode = settings?.engineMode ?? "local";
  const hasNim = Boolean(credentials?.nim.configured);
  const hasGemini = Boolean(credentials?.gemini.configured);
  const anyKeyConfigured = hasNim || hasGemini;

  const primaryPref = settings?.primary ?? credentials?.primary ?? "nim";
  const activeProvider =
    primaryPref === "nim"
      ? hasNim
        ? "nim"
        : hasGemini
          ? "gemini"
          : null
      : hasGemini
        ? "gemini"
        : hasNim
          ? "nim"
          : null;

  const activeModel =
    activeProvider === "nim"
      ? settings?.nimTextModel
      : activeProvider === "gemini"
        ? settings?.geminiTextModel
        : null;

  const isBusy = busyLabel !== null;
  const canRunWholeGraph = graph.nodes.length >= 2 && !isBusy;

  const explanationTargetNode = explanation?.targetNodeId
    ? (graph.nodes.find((n) => n.id === explanation.targetNodeId) ?? null)
    : null;
  const explanationKey = explanation
    ? `${explanation.action}:${explanation.targetNodeId ?? ""}:${explanation.text}`
    : null;
  const summaryJustSaved = explanationKey !== null && savedSummaryForKey === explanationKey;

  async function triggerAssist(
    action: AssistAction,
    nodeIds: string[],
    edgeIds: string[],
    targetTitle?: string,
  ) {
    if (isBusy) {
      return;
    }
    const trimmed = instruction.trim();
    await runAssist(
      {
        projectId: graph.projectId,
        action,
        nodeIds,
        edgeIds,
        instruction: trimmed.length > 0 ? trimmed : null,
      },
      targetTitle,
    );
  }

  function handleExplainRelation() {
    if (singleEdge) {
      const srcLabel =
        graph.nodes.find((n) => n.id === singleEdge.sourceNodeId)?.label ?? "Source";
      const tgtLabel =
        graph.nodes.find((n) => n.id === singleEdge.targetNodeId)?.label ?? "Target";
      void triggerAssist(
        "explain_relation",
        [singleEdge.sourceNodeId, singleEdge.targetNodeId],
        [singleEdge.id],
        `${srcLabel} → ${tgtLabel}`,
      );
      return;
    }
    if (nodePair) {
      const [nodeA, nodeB] = nodePair;
      const existingEdge = graph.edges.find(
        (e) =>
          (e.sourceNodeId === nodeA.id && e.targetNodeId === nodeB.id) ||
          (e.sourceNodeId === nodeB.id && e.targetNodeId === nodeA.id),
      );
      void triggerAssist(
        "explain_relation",
        [nodeA.id, nodeB.id],
        existingEdge ? [existingEdge.id] : [],
        `${nodeA.label} ↔ ${nodeB.label}`,
      );
    }
  }

  function handleSaveSummary() {
    if (!explanation || !explanationTargetNode || !explanationKey) {
      return;
    }
    const summaryText = explanation.text.trim().slice(0, LIMITS.nodeSummaryMax);
    onApplySummaryToNode(explanationTargetNode.id, summaryText);
    setSavedSummaryForKey(explanationKey);
  }

  const relationTargetLabel = (() => {
    if (singleEdge) {
      const src = graph.nodes.find((n) => n.id === singleEdge.sourceNodeId)?.label ?? "Source";
      const tgt = graph.nodes.find((n) => n.id === singleEdge.targetNodeId)?.label ?? "Target";
      return `${src} → ${tgt}`;
    }
    if (nodePair) {
      return `${nodePair[0].label} ↔ ${nodePair[1].label}`;
    }
    return null;
  })();

  return (
    <section
      aria-label="AI Assistant"
      className={cn("bg-surface flex h-full min-h-0 flex-col", className)}
    >
      {/* Provider Status Header */}
      <div className="border-border flex flex-col gap-2.5 border-b p-3">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-1.5">
            <Sparkles className="text-primary size-4" aria-hidden />
            <h3 className="text-sm font-semibold">AI Assistant</h3>
          </div>
          {engineMode === "local" ? (
            <button
              type="button"
              onClick={() => setSettingsOpen(true)}
              title="Instant Local Engine (offline, no API key needed). Click to change in Settings."
              className="border-border bg-surface-secondary hover:bg-muted inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs font-medium transition-colors"
            >
              <span className="bg-success size-1.5 rounded-full" aria-hidden />
              <span>Instant Local</span>
              <Settings2 className="text-muted-foreground size-3" aria-hidden />
            </button>
          ) : anyKeyConfigured && activeProvider ? (
            <button
              type="button"
              onClick={() => setSettingsOpen(true)}
              title={activeModel ? `${PROVIDER_LABELS[activeProvider]} (${activeModel})` : undefined}
              className="border-border bg-surface-secondary hover:bg-muted inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs font-medium transition-colors"
            >
              <span className="bg-success size-1.5 rounded-full" aria-hidden />
              <span>{PROVIDER_LABELS[activeProvider]}</span>
              <Settings2 className="text-muted-foreground size-3" aria-hidden />
            </button>
          ) : null}
        </div>

        {engineMode === "cloud" && !anyKeyConfigured ? (
          <div className="border-border bg-surface-secondary flex flex-col gap-2 rounded-lg border p-2.5">
            <p className="text-small">
              Cloud AI mode needs an NVIDIA NIM or Google Gemini key, or switch to Instant Local
              mode for zero-key offline analysis.
            </p>
            <div className="flex flex-col gap-1.5">
              <Button
                type="button"
                size="sm"
                variant="outline"
                className="w-full justify-center"
                onClick={() => setSettingsOpen(true)}
              >
                <KeyRound />
                Set NIM / Gemini API Key
              </Button>
              <Button
                type="button"
                size="sm"
                variant="ghost"
                className="w-full justify-center text-xs"
                onClick={() => void updateSettings({ engineMode: "local" })}
              >
                Use Instant Local (No API Key)
              </Button>
            </div>
          </div>
        ) : null}

        <div className="grid gap-1">
          <Label htmlFor="ai-inspector-instruction" className="text-xs">
            Custom instruction (optional)
          </Label>
          <Input
            id="ai-inspector-instruction"
            placeholder="Optional focus or instruction…"
            maxLength={LIMITS.focusMax}
            value={instruction}
            disabled={isBusy}
            className="h-8 text-xs"
            onChange={(e) => setInstruction(e.target.value)}
          />
        </div>
      </div>

      <ScrollArea className="min-h-0 flex-1">
        <div className="flex flex-col gap-4 p-3">
          {/* Live Progress Indicator */}
          {isBusy ? (
            <div
              role="status"
              className="border-border bg-surface-secondary flex items-center gap-2.5 rounded-lg border px-3 py-2.5 text-xs"
            >
              <Spinner label={busyLabel ?? "Working"} />
              <span className="text-foreground font-medium">{busyLabel}</span>
            </div>
          ) : null}

          {/* Error Alert */}
          {error ? (
            <Alert variant="destructive" className="py-2.5">
              <AlertCircle className="size-4" />
              <AlertTitle className="text-xs font-semibold">AI request failed</AlertTitle>
              <AlertDescription className="mt-1 flex flex-col gap-2 text-xs">
                <span>{error}</span>
                <div className="flex flex-wrap items-center gap-2">
                  {isAiKeyError(error) ? (
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      onClick={() => setSettingsOpen(true)}
                    >
                      <KeyRound />
                      Configure API Key…
                    </Button>
                  ) : null}
                  <Button type="button" size="sm" variant="ghost" onClick={clearError}>
                    Dismiss
                  </Button>
                </div>
              </AlertDescription>
            </Alert>
          ) : null}

          {/* Selection-Aware Actions */}
          <div className="flex flex-col gap-2">
            <div className="flex items-center justify-between gap-2">
              <h4 className="text-label">Selection Actions</h4>
              {singleNode ? (
                <Badge variant="secondary" className="max-w-36 truncate text-[10px]">
                  {singleNode.label}
                </Badge>
              ) : relationTargetLabel ? (
                <Badge variant="secondary" className="max-w-40 truncate text-[10px]">
                  {relationTargetLabel}
                </Badge>
              ) : null}
            </div>

            {singleNode ? (
              <div className="grid gap-1.5">
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  className="justify-start"
                  disabled={isBusy}
                  onClick={() =>
                    void triggerAssist("expand_node", [singleNode.id], [], singleNode.label)
                  }
                >
                  <GitFork />
                  Expand Concept
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  className="justify-start"
                  disabled={isBusy}
                  onClick={() =>
                    void triggerAssist("explain_node", [singleNode.id], [], singleNode.label)
                  }
                >
                  <BookOpenText />
                  Explain Concept
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  className="justify-start"
                  disabled={isBusy}
                  onClick={() =>
                    void triggerAssist("summarize_node", [singleNode.id], [], singleNode.label)
                  }
                >
                  <FileText />
                  Summarize Node
                </Button>
              </div>
            ) : singleEdge || nodePair ? (
              <div className="grid gap-1.5">
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  className="justify-start"
                  disabled={isBusy}
                  onClick={handleExplainRelation}
                >
                  <GitCompareArrows />
                  Explain Connection
                </Button>
              </div>
            ) : (
              <p className="border-border bg-surface-secondary/60 text-small rounded-md border border-dashed p-2.5">
                Select <strong>1 concept</strong> to expand, explain, or summarize — or select{" "}
                <strong>2 concepts / 1 link</strong> to explain their relationship.
              </p>
            )}
          </div>

          {/* Whole-Graph Actions */}
          <div className="flex flex-col gap-2">
            <div className="flex items-center justify-between">
              <h4 className="text-label">Whole-Graph Actions</h4>
              <span className="text-meta tabular-nums">{graph.nodes.length} nodes</span>
            </div>

            <div className="grid gap-1.5">
              <Button
                type="button"
                size="sm"
                variant="outline"
                className="justify-start"
                disabled={!canRunWholeGraph}
                onClick={() => void triggerAssist("find_relations", [], [], "Missing Connections")}
              >
                <Network />
                Find Missing Connections
              </Button>
              <Button
                type="button"
                size="sm"
                variant="outline"
                className="justify-start"
                disabled={!canRunWholeGraph}
                onClick={() => void triggerAssist("improve", [], [], "Graph Structure")}
              >
                <WandSparkles />
                Improve Structure
              </Button>
              <Button
                type="button"
                size="sm"
                variant="outline"
                className="justify-start"
                disabled={!canRunWholeGraph}
                onClick={() => void triggerAssist("simplify", [], [], "Simplify Graph")}
              >
                <Minimize2 />
                Simplify Graph
              </Button>
            </div>

            {graph.nodes.length < 2 ? (
              <p className="text-meta">
                Add at least 2 concepts to unlock whole-graph reasoning.
              </p>
            ) : null}
          </div>

          {/* Explanation Result Card */}
          {explanation ? (
            <div
              aria-label="AI Explanation Result"
              className="border-border bg-surface-secondary/80 flex flex-col gap-2.5 rounded-lg border p-3"
            >
              <div className="flex items-start justify-between gap-2">
                <div className="min-w-0 space-y-0.5">
                  <Badge variant="outline" className="px-1.5 py-0 text-[10px]">
                    {ASSIST_ACTION_LABELS[explanation.action]}
                  </Badge>
                  <h5 className="text-foreground truncate text-xs font-semibold">
                    {explanation.title}
                  </h5>
                </div>
                <button
                  type="button"
                  aria-label="Clear explanation"
                  onClick={clearExplanation}
                  className="text-muted-foreground hover:text-foreground rounded p-0.5"
                >
                  <X className="size-3.5" />
                </button>
              </div>

              <p className="text-foreground-secondary text-xs leading-relaxed whitespace-pre-wrap">
                {explanation.text}
              </p>

              <div className="border-border flex flex-wrap items-center justify-between gap-2 border-t pt-2">
                <span className="text-meta">
                  {PROVIDER_LABELS[explanation.provider]} · {explanation.model}
                </span>

                {explanationTargetNode ? (
                  <Button
                    type="button"
                    size="sm"
                    variant={summaryJustSaved ? "secondary" : "default"}
                    className="h-7 px-2.5 text-xs"
                    onClick={handleSaveSummary}
                  >
                    {summaryJustSaved ? (
                      <>
                        <Check className="size-3.5" />
                        Saved to Summary
                      </>
                    ) : (
                      "Save to Node Summary"
                    )}
                  </Button>
                ) : null}
              </div>
            </div>
          ) : null}
        </div>
      </ScrollArea>
    </section>
  );
}
