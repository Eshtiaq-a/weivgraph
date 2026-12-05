# Database schema — WeivGraph

The SQL contract is `src-tauri/migrations/0001_init.sql`. Row TypeScript is `src/contracts/database.ts`. Neither is executed. The backend agent writes the runner and inserts `1` into `schema_migrations` after a successful apply. That insert is not part of the SQL file.

SQLite file location: the app data directory, one database for all projects. `PRAGMA foreign_keys = ON` for every connection.

IPC names are camelCase. Columns are snake_case. Timestamps are ISO-8601 TEXT with an offset.

## Tables

### schema_migrations

| Column | Type | Notes |
|--------|------|-------|
| `version` | INTEGER PK | `1` for this file |
| `applied_at` | TEXT | Set by the runner |

### projects

| Column | Type | Notes |
|--------|------|-------|
| `id` | TEXT PK | UUID |
| `name` | TEXT | 1–200 chars |
| `created_at`, `updated_at` | TEXT | |
| `schema_version` | INTEGER | `>= 1`. Current value is `1` |
| `default_view` | TEXT | `mind_map`, `tree`, `knowledge_graph`, `concept_cards` |
| `revision` | INTEGER | `>= 0`. Bumps on each accepted mutation |

### sources

| Column | Type | Notes |
|--------|------|-------|
| `id` | TEXT PK | |
| `project_id` | TEXT FK | `projects.id` ON DELETE CASCADE |
| `kind` | TEXT | `note`, `image`, `pdf`, `docx`, `transcript` |
| `title` | TEXT | 1–200 |
| `created_at`, `updated_at` | TEXT | |
| `raw_uri` | TEXT NULL | Path or blob ref inside app data |
| `checksum` | TEXT NULL | |
| `extract_status` | TEXT | `pending`, `ready`, `failed` |
| `extract_error` | TEXT NULL | |

### extracted_contents

| Column | Type | Notes |
|--------|------|-------|
| `id` | TEXT PK | |
| `source_id` | TEXT UNIQUE FK | One extract per source |
| `text` | TEXT | Plain text. Cap is enforced in the app, not as a SQL length check |
| `blocks_json` | TEXT | JSON array of `ExtractBlock`. Default `[]` |
| `extracted_at` | TEXT | |

### concept_nodes

| Column | Type | Notes |
|--------|------|-------|
| `id` | TEXT PK | |
| `project_id` | TEXT FK | CASCADE |
| `label` | TEXT | 1–200 |
| `summary` | TEXT NULL | |
| `kind` | TEXT | `concept`, `fact`, `person`, `event` |
| `props_json` | TEXT | JSON object. Default `{}` |
| `source_ids_json` | TEXT | JSON array of UUID strings. Default `[]` |
| `origin` | TEXT | `user`, `ai`, `import` |
| `created_at`, `updated_at` | TEXT | |

### relation_edges

| Column | Type | Notes |
|--------|------|-------|
| `id` | TEXT PK | |
| `project_id` | TEXT FK | CASCADE |
| `source_node_id`, `target_node_id` | TEXT FK | `concept_nodes.id` CASCADE. Must differ |
| `relation` | TEXT | 1–64 chars. v1 writers use `RelationKind` |
| `label` | TEXT NULL | |
| `weight` | REAL NULL | 0 through 1 when present |
| `props_json`, `source_ids_json` | TEXT | Same defaults as nodes |
| `origin` | TEXT | `user`, `ai`, `import` |
| `created_at`, `updated_at` | TEXT | |

### layouts

Primary key `(node_id, view_mode)`.

| Column | Type | Notes |
|--------|------|-------|
| `node_id` | TEXT FK | CASCADE |
| `view_mode` | TEXT | Same set as `projects.default_view` |
| `x`, `y` | REAL | |
| `width`, `height` | REAL NULL | Positive when present |

### generation_runs

| Column | Type | Notes |
|--------|------|-------|
| `id` | TEXT PK | This is `AnalyzeResult.proposalId` |
| `project_id` | TEXT FK | CASCADE |
| `model` | TEXT | v1 value `gemini-2.5-flash` |
| `status` | TEXT | `succeeded`, `failed`, `applied`, `discarded` |
| `request_json` | TEXT | `AnalyzeRequest`. No API key |
| `proposal_json` | TEXT NULL | `AiGraphResponse` |
| `error_json` | TEXT NULL | `AppError` |
| `created_at` | TEXT | |

## Indexes

- `idx_sources_project`, `idx_nodes_project`, `idx_edges_project`, `idx_edges_source`, `idx_edges_target`, `idx_runs_project`
- `idx_one_parent`: unique `target_node_id` where `relation = 'parent_of'`
- `idx_edge_identity`: unique `(source_node_id, target_node_id, relation)`

## Not enforced in SQL

`parent_of` cycles, matching `project_id` across a node and its project beyond the foreign key, props size, and proposal temp ids. `knowledgeGraphSchema` and the Rust graph module both reject those. The Rust checks must match the Zod schema. Zod is the reference for those rules; SQL is the reference for columns, foreign keys, and the unique indexes above.

## Not stored

Theme, the undo stack, React Flow node objects, API keys, and raw model transcripts beyond `proposal_json` / `error_json` on a generation run.
