import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import {
  DEFAULT_GEMINI_MODEL,
  aiGraphResponseSchema,
  analyzeResultSchema,
  parseModelGraphText,
} from "./ai";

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

  it("rejects an OpenAI model id on the host result", () => {
    const proposal = aiGraphResponseSchema.parse(loadProposal());
    const result = analyzeResultSchema.safeParse({
      proposalId: "88888888-8888-4888-8888-888888888888",
      projectId: "11111111-1111-4111-8111-111111111111",
      provider: "nim",
      model: "gpt-4o",
      proposal,
      warnings: [],
    });
    expect(result.success).toBe(false);
    expect(
      analyzeResultSchema.safeParse({
        proposalId: "88888888-8888-4888-8888-888888888888",
        projectId: "11111111-1111-4111-8111-111111111111",
        provider: "gemini",
        model: DEFAULT_GEMINI_MODEL,
        proposal,
        warnings: [],
      }).success,
    ).toBe(true);
    expect(DEFAULT_GEMINI_MODEL).toBe("gemini-2.5-flash");
  });
});

describe("parseModelGraphText", () => {
  it("parses a fenced JSON proposal", () => {
    const fenced = "```json\n" + JSON.stringify(loadProposal()) + "\n```";
    const parsed = parseModelGraphText(fenced);
    expect(parsed.nodes).toHaveLength(2);
    expect(parsed.edges[0]?.relation).toBe("parent_of");
  });

  it("parses the same proposal without a fence", () => {
    const parsed = parseModelGraphText(JSON.stringify(loadProposal()));
    expect(parsed.nodes[0]?.tempId).toBe("tmp_photosynthesis");
  });

  it("rejects a position field inside a fence", () => {
    const proposal = loadProposal() as { nodes: Array<Record<string, unknown>> };
    const node = proposal.nodes[0];
    proposal.nodes[0] = { ...node, position: { x: 1, y: 2 } };
    const fenced = "```json\n" + JSON.stringify(proposal) + "\n```";
    expect(() => parseModelGraphText(fenced)).toThrow();
  });

  it("rejects prose and invalid JSON", () => {
    expect(() => parseModelGraphText("not a graph")).toThrow();
    expect(() => parseModelGraphText("```json\n{]\n```")).toThrow();
  });
});
