import type { ExtractStatus, SourceKind } from "@/domain/project";
import type { Origin, ViewMode } from "@/domain/graph";

/**
 * SQLite row shapes for `src-tauri/migrations/0001_init.sql`.
 * Column names are snake_case. IPC types in `src/domain` are camelCase.
 * The renderer never queries these tables. The Rust repository maps between them.
 */

export interface ProjectRow {
  id: string;
  name: string;
  created_at: string;
  updated_at: string;
  schema_version: number;
  default_view: ViewMode;
  revision: number;
}

export interface SourceRow {
  id: string;
  project_id: string;
  kind: SourceKind;
  title: string;
  created_at: string;
  updated_at: string;
  raw_uri: string | null;
  checksum: string | null;
  extract_status: ExtractStatus;
  extract_error: string | null;
}

export interface ExtractedContentRow {
  id: string;
  source_id: string;
  text: string;
  blocks_json: string;
  extracted_at: string;
}

export interface ConceptNodeRow {
  id: string;
  project_id: string;
  label: string;
  summary: string | null;
  kind: string;
  props_json: string;
  source_ids_json: string;
  origin: Origin;
  created_at: string;
  updated_at: string;
}

export interface RelationEdgeRow {
  id: string;
  project_id: string;
  source_node_id: string;
  target_node_id: string;
  /** v1 writers use `RelationKind`. The column stays TEXT so a later vocabulary does not need a rebuild. */
  relation: string;
  label: string | null;
  weight: number | null;
  props_json: string;
  source_ids_json: string;
  origin: Origin;
  created_at: string;
  updated_at: string;
}

export interface LayoutRow {
  node_id: string;
  view_mode: ViewMode;
  x: number;
  y: number;
  width: number | null;
  height: number | null;
}

export type GenerationRunStatus = "succeeded" | "failed" | "applied" | "discarded";

export interface GenerationRunRow {
  id: string;
  project_id: string;
  model: string;
  status: GenerationRunStatus;
  request_json: string;
  proposal_json: string | null;
  error_json: string | null;
  created_at: string;
}

export interface SchemaMigrationRow {
  version: number;
  applied_at: string;
}
