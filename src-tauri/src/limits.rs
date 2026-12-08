//! Caps copied from `src/domain/limits.ts` and `src/domain/graph/schema.ts`.
//! Those TypeScript modules are the reference for vocabulary and size checks.

pub const GRAPH_SCHEMA_VERSION: i64 = 1;

pub const PROJECT_NAME_MAX: usize = 200;
pub const NOTE_TITLE_MAX: usize = 200;
pub const NODE_LABEL_MAX: usize = 200;
pub const NODE_SUMMARY_MAX: usize = 2_000;
pub const EDGE_LABEL_MAX: usize = 200;
pub const PROPS_KEY_MAX: usize = 64;
pub const PROPS_KEYS_MAX: usize = 32;
pub const PROPS_JSON_MAX_BYTES: usize = 8_192;
pub const SOURCE_IDS_PER_ENTITY: usize = 32;
pub const MAX_NODES_PER_GRAPH: usize = 2_000;
pub const MAX_EDGES_PER_GRAPH: usize = 4_000;
pub const MAX_LAYOUTS_PER_GRAPH: usize = 8_000;
pub const MAX_EXTRACT_CHARS_PER_SOURCE: usize = 200_000;
pub const MAX_EXTRACT_BLOCKS: usize = 5_000;
/// Copied from `LIMITS.extractChunkChars`.
pub const EXTRACT_CHUNK_CHARS: usize = 4_000;
/// Copied from `LIMITS.maxImportFiles`.
pub const MAX_IMPORT_FILES: usize = 20;
/// Copied from `LIMITS.maxImportFileBytes`.
pub const MAX_IMPORT_FILE_BYTES: usize = 20 * 1024 * 1024;
/// `sourceImportRequestSchema` caps each path at 4096 characters.
pub const MAX_IMPORT_PATH_CHARS: usize = 4_096;
/// `projectSnapshotSchema` caps sources at `maxSourcesPerAnalyze * 20`.
pub const MAX_SOURCES_PER_PROJECT: usize = 400;
pub const MAX_PATCH_OPS: usize = 500;
pub const MAX_PROPOSAL_NODES: usize = 200;
pub const MAX_PROPOSAL_EDGES: usize = 400;
pub const MAX_SOURCES_PER_ANALYZE: usize = 20;
pub const MAX_ANALYZE_CONTEXT_CHARS: usize = 100_000;
pub const FOCUS_MAX: usize = 500;
pub const AI_NOTES_MAX: usize = 2_000;
pub const WARNING_MAX: usize = 500;
pub const MAX_WARNINGS: usize = 50;
pub const MAX_PREVIEW_IMAGE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_PREVIEW_TEXT_CHARS: usize = 1_200;

pub const DEFAULT_VIEW: &str = "knowledge_graph";
pub const HIERARCHY_RELATION: &str = "parent_of";
pub const DATABASE_FILE_NAME: &str = "weivgraph.sqlite";

pub const VIEW_MODES: &[&str] = &["mind_map", "tree", "knowledge_graph", "concept_cards"];
pub const NODE_KINDS: &[&str] = &["concept", "fact", "person", "event"];
pub const RELATION_KINDS: &[&str] = &[
    "related_to",
    "parent_of",
    "supports",
    "contradicts",
    "example_of",
    "derived_from",
];
pub const ORIGINS: &[&str] = &["user", "ai", "import"];
pub const SOURCE_KINDS: &[&str] = &["note", "image", "pdf", "docx", "transcript"];
pub const EXTRACT_STATUSES: &[&str] = &["pending", "ready", "failed"];
pub const RUN_STATUSES: &[&str] = &["succeeded", "failed", "applied", "discarded"];
pub const BLOCK_KINDS: &[&str] = &["paragraph", "heading", "page"];

pub fn char_len(value: &str) -> usize {
    value.chars().count()
}
