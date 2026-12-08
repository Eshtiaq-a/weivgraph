import {
  AlertTriangle,
  ArrowRight,
  CheckCheck,
  FileCheck2,
  GitBranchPlus,
  Sparkles,
  Trash2,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  proposalToPatchOps,
  type BuiltProposalOps,
  type KnowledgeGraph,
} from "@/domain";
import { cn } from "@/lib/utils";
import { useAiStore } from "@/stores/ai-store";
import { useWorkspaceStore } from "@/stores/workspace-store";
import {
  NODE_KIND_LABELS,
  PROVIDER_LABELS,
  describeExistingEdge,
  formatEdgeRelationTag,
  formatProvenanceLabel,
  resolveProposalEndpoint,
} from "./ai-helpers";

export type ProposalReviewDialogProps = {
  /** Current graph to validate and resolve references against (defaults to `activeGraph` in `useWorkspaceStore`). */
  currentGraph?: KnowledgeGraph;
  /** Invoked with validated `BuiltProposalOps` when the user clicks Accept Selected or Accept All. Return `false` if apply failed. */
  onApplyProposal: (built: BuiltProposalOps) => boolean | void;
};

export function ProposalReviewDialog({
  currentGraph: currentGraphProp,
  onApplyProposal,
}: ProposalReviewDialogProps) {
  const pendingProposal = useAiStore((s) => s.pendingProposal);
  const setPendingProposal = useAiStore((s) => s.setPendingProposal);
  const storeGraph = useWorkspaceStore((s) => s.activeGraph);
  const sources = useWorkspaceStore((s) => s.sources);

  const currentGraph = currentGraphProp ?? storeGraph;

  const [selectedNodeTempIds, setSelectedNodeTempIds] = useState<Set<string>>(() => new Set());
  const [selectedEdgeTempIds, setSelectedEdgeTempIds] = useState<Set<string>>(() => new Set());
  const [selectedRemovedNodeIds, setSelectedRemovedNodeIds] = useState<Set<string>>(
    () => new Set(),
  );
  const [selectedRemovedEdgeIds, setSelectedRemovedEdgeIds] = useState<Set<string>>(
    () => new Set(),
  );

  // Reset checkboxes to all-checked whenever a new proposal arrives.
  useEffect(() => {
    if (!pendingProposal) {
      return;
    }
    const { proposal } = pendingProposal;
    setSelectedNodeTempIds(new Set(proposal.nodes.map((n) => n.tempId)));
    setSelectedEdgeTempIds(new Set(proposal.edges.map((e) => e.tempId)));
    setSelectedRemovedNodeIds(new Set(proposal.removedNodeIds));
    setSelectedRemovedEdgeIds(new Set(proposal.removedEdgeIds));
  }, [pendingProposal]);

  const selectedBuilt = useMemo<BuiltProposalOps | null>(() => {
    if (!pendingProposal) {
      return null;
    }
    return proposalToPatchOps(currentGraph, pendingProposal.proposal, {
      selection: {
        nodeTempIds: selectedNodeTempIds,
        edgeTempIds: selectedEdgeTempIds,
        removedNodeIds: selectedRemovedNodeIds,
        removedEdgeIds: selectedRemovedEdgeIds,
      },
    });
  }, [
    pendingProposal,
    currentGraph,
    selectedNodeTempIds,
    selectedEdgeTempIds,
    selectedRemovedNodeIds,
    selectedRemovedEdgeIds,
  ]);

  const allBuilt = useMemo<BuiltProposalOps | null>(() => {
    if (!pendingProposal) {
      return null;
    }
    return proposalToPatchOps(currentGraph, pendingProposal.proposal);
  }, [pendingProposal, currentGraph]);

  if (
    !pendingProposal ||
    pendingProposal.projectId !== currentGraph.projectId ||
    !selectedBuilt ||
    !allBuilt
  ) {
    return null;
  }

  const { proposal, provider, model } = pendingProposal;
  const hasRemovals =
    proposal.removedNodeIds.length > 0 || proposal.removedEdgeIds.length > 0;

  const totalItems =
    proposal.nodes.length +
    proposal.edges.length +
    proposal.removedNodeIds.length +
    proposal.removedEdgeIds.length;
  const checkedItemsCount =
    selectedNodeTempIds.size +
    selectedEdgeTempIds.size +
    selectedRemovedNodeIds.size +
    selectedRemovedEdgeIds.size;

  const combinedWarnings = Array.from(
    new Set([...pendingProposal.warnings, ...selectedBuilt.warnings]),
  );

  const deleteOpsCount = selectedBuilt.ops.filter(
    (op) => op.op === "delete_node" || op.op === "delete_edge",
  ).length;

  function toggleSetItem(
    setter: React.Dispatch<React.SetStateAction<Set<string>>>,
    id: string,
    checked: boolean,
  ) {
    setter((prev) => {
      const next = new Set(prev);
      if (checked) {
        next.add(id);
      } else {
        next.delete(id);
      }
      return next;
    });
  }

  function handleSelectAll() {
    setSelectedNodeTempIds(new Set(proposal.nodes.map((n) => n.tempId)));
    setSelectedEdgeTempIds(new Set(proposal.edges.map((e) => e.tempId)));
    setSelectedRemovedNodeIds(new Set(proposal.removedNodeIds));
    setSelectedRemovedEdgeIds(new Set(proposal.removedEdgeIds));
  }

  function handleSelectNone() {
    setSelectedNodeTempIds(new Set());
    setSelectedEdgeTempIds(new Set());
    setSelectedRemovedNodeIds(new Set());
    setSelectedRemovedEdgeIds(new Set());
  }

  function handleDiscard() {
    setPendingProposal(null);
  }

  function handleAcceptSelected() {
    if (!selectedBuilt || selectedBuilt.ops.length === 0) {
      return;
    }
    if (onApplyProposal(selectedBuilt) !== false) {
      setPendingProposal(null);
    }
  }

  function handleAcceptAll() {
    if (!allBuilt || allBuilt.ops.length === 0) {
      return;
    }
    if (onApplyProposal(allBuilt) !== false) {
      setPendingProposal(null);
    }
  }

  function isEndpointActive(ref: string): boolean {
    if (ref.startsWith("tmp_")) {
      return selectedNodeTempIds.has(ref);
    }
    if (selectedRemovedNodeIds.has(ref)) {
      return false;
    }
    return currentGraph.nodes.some((n) => n.id === ref);
  }

  return (
    <Dialog
      open={true}
      onOpenChange={(nextOpen) => {
        if (!nextOpen) {
          handleDiscard();
        }
      }}
    >
      <DialogContent className="flex max-h-[86vh] max-w-2xl flex-col gap-4 overflow-hidden">
        <DialogHeader>
          <div className="flex flex-wrap items-center justify-between gap-2 pr-6">
            <DialogTitle className="flex items-center gap-2">
              <Sparkles className="text-primary size-4" aria-hidden />
              Review AI Graph Proposal
            </DialogTitle>
            <div className="flex flex-wrap items-center gap-1.5">
              <Badge variant="info">{PROVIDER_LABELS[provider]}</Badge>
              <Badge variant="outline" className="font-mono text-[11px]">
                {model}
              </Badge>
            </div>
          </div>
          <DialogDescription>
            Preview every proposed change before applying it to your canvas. Applied proposals
            can be undone in a single step.
          </DialogDescription>
        </DialogHeader>

        {/* Global Select All / None & Patch Summary Bar */}
        <div className="border-border bg-surface-secondary flex flex-wrap items-center justify-between gap-2 rounded-md border px-3 py-2 text-xs">
          <div className="text-foreground-secondary flex flex-wrap items-center gap-2">
            <span className="text-foreground font-medium">
              Preview:{" "}
              <span className="tabular-nums">
                +{selectedBuilt.createdNodeIds.length} concepts
              </span>
              ,{" "}
              <span className="tabular-nums">
                +{selectedBuilt.createdEdgeIds.length} connections
              </span>
              {deleteOpsCount > 0 ? (
                <span className="text-warning ml-1 tabular-nums">
                  , −{deleteOpsCount} {deleteOpsCount === 1 ? "removal" : "removals"}
                </span>
              ) : null}
            </span>
          </div>
          {totalItems > 0 ? (
            <div className="flex items-center gap-2">
              <button
                type="button"
                className="text-primary font-medium hover:underline disabled:opacity-50"
                disabled={checkedItemsCount === totalItems}
                onClick={handleSelectAll}
              >
                Select All
              </button>
              <span className="text-muted-foreground" aria-hidden>
                ·
              </span>
              <button
                type="button"
                className="text-muted-foreground hover:text-foreground font-medium hover:underline disabled:opacity-50"
                disabled={checkedItemsCount === 0}
                onClick={handleSelectNone}
              >
                Select None
              </button>
            </div>
          ) : null}
        </div>

        {/* Scrollable Proposal Sections */}
        <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto pr-1">
          {proposal.notes ? (
            <div className="border-border bg-surface-secondary/60 rounded-lg border p-3">
              <p className="text-label mb-1">AI Summary</p>
              <p className="text-foreground-secondary text-xs leading-relaxed">
                {proposal.notes}
              </p>
            </div>
          ) : null}

          {combinedWarnings.length > 0 ? (
            <Alert variant="warning">
              <AlertTriangle className="size-4" />
              <AlertTitle className="text-xs font-semibold">Proposal notices</AlertTitle>
              <AlertDescription className="mt-1">
                <ul className="list-disc space-y-0.5 pl-4 text-xs">
                  {combinedWarnings.map((warning, idx) => (
                    <li key={`${idx}-${warning}`}>{warning}</li>
                  ))}
                </ul>
              </AlertDescription>
            </Alert>
          ) : null}

          {/* Proposed Concepts */}
          {proposal.nodes.length > 0 ? (
            <div className="flex flex-col gap-2">
              <div className="flex items-center justify-between">
                <h4 className="text-xs font-semibold tracking-wide uppercase">
                  Proposed Concepts ({selectedNodeTempIds.size}/{proposal.nodes.length})
                </h4>
              </div>
              <ul aria-label="Proposed concepts" className="grid gap-2">
                {proposal.nodes.map((node) => {
                  const checked = selectedNodeTempIds.has(node.tempId);
                  const provenance = formatProvenanceLabel(node.sourceIds, sources);
                  const checkboxId = `proposal-node-${node.tempId}`;
                  return (
                    <li
                      key={node.tempId}
                      className={cn(
                        "border-border bg-surface flex items-start gap-2.5 rounded-lg border p-2.5 transition-colors",
                        checked ? "border-border-strong" : "opacity-60",
                      )}
                    >
                      <Checkbox
                        id={checkboxId}
                        aria-label={`Include concept ${node.label}`}
                        checked={checked}
                        onCheckedChange={(next) =>
                          toggleSetItem(setSelectedNodeTempIds, node.tempId, next === true)
                        }
                        className="mt-0.5"
                      />
                      <label
                        htmlFor={checkboxId}
                        className="min-w-0 flex-1 cursor-pointer space-y-1"
                      >
                        <div className="flex flex-wrap items-center gap-1.5">
                          <span className="text-foreground text-sm font-medium">
                            {node.label}
                          </span>
                          <Badge variant="secondary" className="px-1.5 py-0 text-[10px]">
                            {NODE_KIND_LABELS[node.kind]}
                          </Badge>
                          {provenance ? (
                            <Badge variant="outline" className="gap-1 px-1.5 py-0 text-[10px]">
                              <FileCheck2 className="size-2.5" aria-hidden />
                              {provenance}
                            </Badge>
                          ) : null}
                        </div>
                        {node.summary ? (
                          <p className="text-small leading-relaxed">{node.summary}</p>
                        ) : null}
                      </label>
                    </li>
                  );
                })}
              </ul>
            </div>
          ) : null}

          {/* Proposed Connections */}
          {proposal.edges.length > 0 ? (
            <div className="flex flex-col gap-2">
              <div className="flex items-center justify-between">
                <h4 className="text-xs font-semibold tracking-wide uppercase">
                  Proposed Connections ({selectedEdgeTempIds.size}/{proposal.edges.length})
                </h4>
              </div>
              <ul aria-label="Proposed connections" className="grid gap-1.5">
                {proposal.edges.map((edge) => {
                  const checked = selectedEdgeTempIds.has(edge.tempId);
                  const sourceEndpoint = resolveProposalEndpoint(
                    edge.sourceRef,
                    proposal,
                    currentGraph,
                  );
                  const targetEndpoint = resolveProposalEndpoint(
                    edge.targetRef,
                    proposal,
                    currentGraph,
                  );
                  const endpointsReady =
                    isEndpointActive(edge.sourceRef) && isEndpointActive(edge.targetRef);
                  const relationTag = formatEdgeRelationTag(edge.relation, edge.label);
                  const checkboxId = `proposal-edge-${edge.tempId}`;

                  return (
                    <li
                      key={edge.tempId}
                      className={cn(
                        "border-border bg-surface flex items-start gap-2.5 rounded-lg border px-2.5 py-2 transition-colors",
                        (!checked || !endpointsReady) && "opacity-60",
                      )}
                    >
                      <Checkbox
                        id={checkboxId}
                        aria-label={`Include connection ${sourceEndpoint.label} to ${targetEndpoint.label}`}
                        checked={checked}
                        onCheckedChange={(next) =>
                          toggleSetItem(setSelectedEdgeTempIds, edge.tempId, next === true)
                        }
                        className="mt-0.5"
                      />
                      <label
                        htmlFor={checkboxId}
                        className="min-w-0 flex-1 cursor-pointer text-xs"
                      >
                        <div className="flex flex-wrap items-center gap-1.5">
                          <GitBranchPlus
                            className="text-muted-foreground size-3.5 shrink-0"
                            aria-hidden
                          />
                          <span className="text-foreground font-medium">
                            {sourceEndpoint.label}
                          </span>
                          <span className="text-muted-foreground font-mono text-[11px]">
                            —[{relationTag}]→
                          </span>
                          <span className="text-foreground font-medium">
                            {targetEndpoint.label}
                          </span>
                          {(sourceEndpoint.origin === "existing" ||
                            targetEndpoint.origin === "existing") && (
                            <Badge variant="outline" className="px-1.5 py-0 text-[10px]">
                              links existing
                            </Badge>
                          )}
                        </div>
                        {checked && !endpointsReady ? (
                          <p className="text-warning mt-0.5 text-[11px]">
                            Skipped unless both endpoint concepts are kept.
                          </p>
                        ) : null}
                      </label>
                    </li>
                  );
                })}
              </ul>
            </div>
          ) : null}

          {/* Proposed Removals (e.g. from Simplify) */}
          {hasRemovals ? (
            <div className="border-warning/40 bg-warning/10 flex flex-col gap-2 rounded-lg border p-3">
              <div className="flex items-center gap-1.5">
                <Trash2 className="text-warning size-4 shrink-0" aria-hidden />
                <h4 className="text-foreground text-xs font-semibold tracking-wide uppercase">
                  Proposed Removals — Explicit Approval Required
                </h4>
              </div>
              <p className="text-small">
                Uncheck any concept or connection below that you prefer to keep in your graph.
              </p>

              <ul aria-label="Proposed removals" className="grid gap-1.5">
                {proposal.removedNodeIds.map((nodeId) => {
                  const existingNode = currentGraph.nodes.find((n) => n.id === nodeId);
                  const label = existingNode?.label ?? `Node (${nodeId.slice(0, 8)})`;
                  const checked = selectedRemovedNodeIds.has(nodeId);
                  const checkboxId = `proposal-remove-node-${nodeId}`;
                  return (
                    <li
                      key={`rm-node-${nodeId}`}
                      className="border-warning/40 bg-surface flex items-center gap-2.5 rounded-md border px-2.5 py-2 text-xs"
                    >
                      <Checkbox
                        id={checkboxId}
                        aria-label={`Approve removing concept ${label}`}
                        checked={checked}
                        onCheckedChange={(next) =>
                          toggleSetItem(setSelectedRemovedNodeIds, nodeId, next === true)
                        }
                      />
                      <label
                        htmlFor={checkboxId}
                        className="flex flex-1 cursor-pointer items-center justify-between gap-2"
                      >
                        <span className="text-foreground font-medium">{label}</span>
                        <Badge variant="warning" className="px-1.5 py-0 text-[10px]">
                          Remove Concept
                        </Badge>
                      </label>
                    </li>
                  );
                })}

                {proposal.removedEdgeIds.map((edgeId) => {
                  const description = describeExistingEdge(edgeId, currentGraph);
                  const checked = selectedRemovedEdgeIds.has(edgeId);
                  const checkboxId = `proposal-remove-edge-${edgeId}`;
                  return (
                    <li
                      key={`rm-edge-${edgeId}`}
                      className="border-warning/40 bg-surface flex items-center gap-2.5 rounded-md border px-2.5 py-2 text-xs"
                    >
                      <Checkbox
                        id={checkboxId}
                        aria-label={`Approve removing connection ${description}`}
                        checked={checked}
                        onCheckedChange={(next) =>
                          toggleSetItem(setSelectedRemovedEdgeIds, edgeId, next === true)
                        }
                      />
                      <label
                        htmlFor={checkboxId}
                        className="flex flex-1 cursor-pointer items-center justify-between gap-2"
                      >
                        <span className="text-foreground font-medium">{description}</span>
                        <Badge variant="warning" className="px-1.5 py-0 text-[10px]">
                          Remove Link
                        </Badge>
                      </label>
                    </li>
                  );
                })}
              </ul>
            </div>
          ) : null}

          {totalItems === 0 ? (
            <p className="text-small py-6 text-center">
              The model found no new concepts or changes to propose.
            </p>
          ) : null}
        </div>

        <DialogFooter className="border-border gap-2 border-t pt-3 sm:justify-between">
          <Button type="button" variant="ghost" onClick={handleDiscard}>
            Discard
          </Button>
          <div className="flex flex-col-reverse gap-2 sm:flex-row">
            <Button
              type="button"
              variant="outline"
              disabled={selectedBuilt.ops.length === 0}
              onClick={handleAcceptSelected}
            >
              <ArrowRight />
              Accept Selected ({selectedBuilt.ops.length})
            </Button>
            <Button
              type="button"
              disabled={allBuilt.ops.length === 0}
              onClick={handleAcceptAll}
            >
              <CheckCheck />
              Accept All
            </Button>
          </div>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
