import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AiProposalOutcome } from "@/contracts/assist";
import type { BuiltProposalOps, KnowledgeGraph } from "@/domain";
import { useAiStore } from "@/stores/ai-store";
import { useWorkspaceStore } from "@/stores/workspace-store";
import { ProposalReviewDialog } from "./proposal-review-dialog";

const PROJECT_ID = "11111111-1111-4111-8111-111111111111";
const EXISTING_NODE_A = "22222222-2222-4222-8222-222222222222";
const EXISTING_NODE_NOISE = "33333333-3333-4333-8333-333333333333";
const SOURCE_ID = "44444444-4444-4444-8444-444444444444";
const PROPOSAL_ID = "55555555-5555-4555-8555-555555555555";
const NOW = "2026-12-08T10:00:00.000Z";

function buildBaseGraph(): KnowledgeGraph {
  return {
    projectId: PROJECT_ID,
    revision: 1,
    nodes: [
      {
        id: EXISTING_NODE_A,
        projectId: PROJECT_ID,
        label: "Neural Networks",
        summary: "Foundational deep learning models",
        kind: "concept",
        props: {},
        sourceIds: [],
        origin: "user",
        createdAt: NOW,
        updatedAt: NOW,
      },
      {
        id: EXISTING_NODE_NOISE,
        projectId: PROJECT_ID,
        label: "Duplicate Scratch Node",
        summary: null,
        kind: "fact",
        props: {},
        sourceIds: [],
        origin: "user",
        createdAt: NOW,
        updatedAt: NOW,
      },
    ],
    edges: [],
    layouts: [],
  };
}

function buildSampleProposalOutcome(): AiProposalOutcome {
  return {
    proposalId: PROPOSAL_ID,
    projectId: PROJECT_ID,
    provider: "nim",
    model: "nvidia/nemotron-3-super-120b-a12b",
    warnings: ["Chunk 2 had minor overlap that was deduplicated."],
    proposal: {
      notes: "Extracted attention hierarchy and linked to existing Neural Networks concept.",
      nodes: [
        {
          tempId: "tmp_n1",
          label: "Transformers",
          summary: "Sequence architecture built around self-attention.",
          kind: "concept",
          props: {},
          sourceIds: [SOURCE_ID],
        },
        {
          tempId: "tmp_n2",
          label: "Self-Attention",
          summary: "Computes pairwise token relevance weights.",
          kind: "concept",
          props: {},
          sourceIds: [SOURCE_ID],
        },
      ],
      edges: [
        {
          tempId: "tmp_e1",
          sourceRef: EXISTING_NODE_A,
          targetRef: "tmp_n1",
          relation: "parent_of",
          label: "includes architecture",
          weight: 0.9,
          props: {},
        },
        {
          tempId: "tmp_e2",
          sourceRef: "tmp_n1",
          targetRef: "tmp_n2",
          relation: "parent_of",
          label: null,
          weight: 0.95,
          props: {},
        },
      ],
      removedNodeIds: [EXISTING_NODE_NOISE],
      removedEdgeIds: [],
    },
  };
}

describe("ProposalReviewDialog", () => {
  beforeEach(() => {
    useAiStore.setState({
      pendingProposal: null,
      busyLabel: null,
      error: null,
      explanation: null,
    });
    useWorkspaceStore.setState({
      sources: [
        {
          id: SOURCE_ID,
          projectId: PROJECT_ID,
          kind: "pdf",
          title: "Attention Is All You Need.pdf",
          createdAt: NOW,
          updatedAt: NOW,
          rawUri: null,
          checksum: null,
          extractStatus: "ready",
          extractError: null,
        },
      ],
    });
  });

  it("renders nothing when pendingProposal is null", () => {
    const onApply = vi.fn();
    render(<ProposalReviewDialog currentGraph={buildBaseGraph()} onApplyProposal={onApply} />);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("displays provider badge, resolved endpoints across tempIds & UUIDs, removals, and supports Accept All", async () => {
    const user = userEvent.setup();
    const onApply = vi.fn<(built: BuiltProposalOps) => void>();
    useAiStore.setState({ pendingProposal: buildSampleProposalOutcome() });

    render(<ProposalReviewDialog currentGraph={buildBaseGraph()} onApplyProposal={onApply} />);

    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getByText("NVIDIA NIM")).toBeInTheDocument();
    expect(within(dialog).getByText("nvidia/nemotron-3-super-120b-a12b")).toBeInTheDocument();
    expect(
      within(dialog).getByText(/Extracted attention hierarchy and linked to existing/),
    ).toBeInTheDocument();

    // Resolves existing UUID ("Neural Networks") -> proposed tempId ("Transformers")
    const connectionsList = within(dialog).getByRole("list", { name: "Proposed connections" });
    expect(within(connectionsList).getByText("Neural Networks")).toBeInTheDocument();
    expect(
      within(connectionsList).getByText(/parent of \/ includes architecture/),
    ).toBeInTheDocument();

    // Shows removal section for EXISTING_NODE_NOISE
    const removalsList = within(dialog).getByRole("list", { name: "Proposed removals" });
    expect(within(removalsList).getByText("Duplicate Scratch Node")).toBeInTheDocument();

    await user.click(within(dialog).getByRole("button", { name: /Accept All/i }));

    expect(onApply).toHaveBeenCalledTimes(1);
    const built = onApply.mock.calls[0]?.[0];
    expect(built).toBeDefined();
    // 1 delete_node + 2 create_node + 2 create_edge = 5 ops
    expect(built?.ops).toHaveLength(5);
    expect(built?.createdNodeIds).toHaveLength(2);
    expect(built?.createdEdgeIds).toHaveLength(2);
    expect(useAiStore.getState().pendingProposal).toBeNull();
  });

  it("supports partial selection (unchecking a node drops its dependent edge and unchecking removal preserves existing node)", async () => {
    const user = userEvent.setup();
    const onApply = vi.fn<(built: BuiltProposalOps) => void>();
    useAiStore.setState({ pendingProposal: buildSampleProposalOutcome() });

    render(<ProposalReviewDialog currentGraph={buildBaseGraph()} onApplyProposal={onApply} />);

    const dialog = await screen.findByRole("dialog");

    // Uncheck "Self-Attention" (tmp_n2) -> tmp_e2 (Transformers -> Self-Attention) should also be dropped
    await user.click(
      within(dialog).getByRole("checkbox", { name: "Include concept Self-Attention" }),
    );
    // Uncheck removal of "Duplicate Scratch Node"
    await user.click(
      within(dialog).getByRole("checkbox", {
        name: "Approve removing concept Duplicate Scratch Node",
      }),
    );

    // Remaining ops: create_node (Transformers) + create_edge (Neural Networks -> Transformers) = 2 ops
    const acceptSelectedBtn = within(dialog).getByRole("button", {
      name: /Accept Selected \(2\)/i,
    });
    await user.click(acceptSelectedBtn);

    expect(onApply).toHaveBeenCalledTimes(1);
    const built = onApply.mock.calls[0]?.[0];
    expect(built?.createdNodeIds).toHaveLength(1);
    expect(built?.createdEdgeIds).toHaveLength(1);
    expect(built?.ops).toHaveLength(2);
    expect(built?.ops.some((op) => op.op === "delete_node")).toBe(false);
    expect(useAiStore.getState().pendingProposal).toBeNull();
  });

  it("clears pendingProposal without invoking onApplyProposal when Discard is clicked", async () => {
    const user = userEvent.setup();
    const onApply = vi.fn();
    useAiStore.setState({ pendingProposal: buildSampleProposalOutcome() });

    render(<ProposalReviewDialog currentGraph={buildBaseGraph()} onApplyProposal={onApply} />);

    const dialog = await screen.findByRole("dialog");
    await user.click(within(dialog).getByRole("button", { name: "Discard" }));

    expect(onApply).not.toHaveBeenCalled();
    expect(useAiStore.getState().pendingProposal).toBeNull();
  });
});
