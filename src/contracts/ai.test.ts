import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { DEFAULT_GEMINI_MODEL, aiGraphResponseSchema, analyzeResultSchema } from "./ai";

const fixturePath = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  "../../tests/fixtures/ai/valid-proposal.json",
);

function loadProposal(): unknown {
  return JSON.parse(readFileSync(fixturePath, "utf8"));
}

describe("aiGraphResponseSchema", () => {
  it("parses the shared proposal fixture", () => {
    const result = aiGraphResponseSchema.safeParse(loadProposal());
    expect(result.success).toBe(true);
  });

  it("rejects React Flow position fields", () => {
    const proposal = loadProposal() as { nodes: Array<Record<string, unknown>> };
    const node = proposal.nodes[0];
    expect(node).toBeDefined();
    proposal.nodes[0] = { ...node, position: { x: 0, y: 0 } };
    expect(aiGraphResponseSchema.safeParse(proposal).success).toBe(false);
  });

  it("rejects an unknown temp id on an edge", () => {
    const proposal = loadProposal() as {
      edges: Array<Record<string, unknown>>;
    };
    const edge = proposal.edges[0];
    proposal.edges[0] = { ...edge, targetRef: "tmp_missing" };
    expect(aiGraphResponseSchema.safeParse(proposal).success).toBe(false);
  });

  it("rejects a model id other than the pinned Gemini model on the host result", () => {
    const proposal = aiGraphResponseSchema.parse(loadProposal());
    const result = analyzeResultSchema.safeParse({
      proposalId: "88888888-8888-4888-8888-888888888888",
      projectId: "11111111-1111-4111-8111-111111111111",
      model: "gpt-4o",
      proposal,
      warnings: [],
    });
    expect(result.success).toBe(false);
    expect(DEFAULT_GEMINI_MODEL).toBe("gemini-2.5-flash");
  });
});
