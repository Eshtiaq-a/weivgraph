/**
 * Shared numeric limits and the graph document version.
 * Feature agents must import these constants instead of inventing their own caps.
 * Domain modules stay free of React, React Flow, ELK, and Tauri.
 */

/** Written to `projects.schema_version` and `Project.schemaVersion`. */
export const GRAPH_SCHEMA_VERSION = 1 as const;

export const LIMITS = {
  projectNameMax: 200,
  noteTitleMax: 200,
  nodeLabelMax: 200,
  nodeSummaryMax: 2_000,
  edgeLabelMax: 200,
  /** SQL TEXT cap if the closed v1 vocabularies are widened later. */
  kindMax: 64,
  relationMax: 64,
  propsKeyMax: 64,
  propsKeysMax: 32,
  propsJsonMaxBytes: 8_192,
  sourceIdsPerEntity: 32,
  maxNodesPerGraph: 2_000,
  maxEdgesPerGraph: 4_000,
  maxLayoutsPerGraph: 8_000,
  maxProposalNodes: 200,
  maxProposalEdges: 400,
  maxSourcesPerAnalyze: 20,
  maxExtractCharsPerSource: 200_000,
  /** Packer cap. Extracted text above this is refused, not silently chunked. */
  maxAnalyzeContextChars: 100_000,
  maxExtractBlocks: 5_000,
  /** One extract block. Long pages and paragraphs are split, not dropped. */
  extractChunkChars: 4_000,
  focusMax: 500,
  maxImportFiles: 20,
  /** Host refuses a larger file before reading it into a source. */
  maxImportFileBytes: 20 * 1024 * 1024,
  maxPatchOps: 500,
  aiNotesMax: 2_000,
  warningMax: 500,
  maxWarnings: 50,
} as const;
