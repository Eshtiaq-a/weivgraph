import rawFixture from "../../../../tests/fixtures/graph/valid-graph.json";
import { parseKnowledgeGraph, type KnowledgeGraph } from "@/domain";

/** Shared graph fixture. Every view reads this object; none of them replace it. */
export const fixtureGraph: KnowledgeGraph = parseKnowledgeGraph(rawFixture);
