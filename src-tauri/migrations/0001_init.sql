-- Contract migration 0001.
-- Not executed by the application. The backend agent owns the runner.
-- Column names match src/contracts/database.ts and docs/DATABASE_SCHEMA.md.
-- Do not rename a column without updating both.

PRAGMA foreign_keys = ON;

CREATE TABLE schema_migrations (
  version INTEGER PRIMARY KEY,
  applied_at TEXT NOT NULL
);

CREATE TABLE projects (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 200),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  schema_version INTEGER NOT NULL CHECK (schema_version >= 1),
  default_view TEXT NOT NULL CHECK (
    default_view IN ('mind_map', 'tree', 'knowledge_graph', 'concept_cards')
  ),
  revision INTEGER NOT NULL DEFAULT 0 CHECK (revision >= 0)
);

CREATE TABLE sources (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('note', 'image', 'pdf', 'docx', 'transcript')),
  title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  raw_uri TEXT,
  checksum TEXT,
  extract_status TEXT NOT NULL CHECK (extract_status IN ('pending', 'ready', 'failed')),
  extract_error TEXT
);

CREATE TABLE extracted_contents (
  id TEXT PRIMARY KEY,
  source_id TEXT NOT NULL UNIQUE REFERENCES sources (id) ON DELETE CASCADE,
  text TEXT NOT NULL,
  blocks_json TEXT NOT NULL DEFAULT '[]',
  extracted_at TEXT NOT NULL
);

CREATE TABLE concept_nodes (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
  label TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 200),
  summary TEXT,
  kind TEXT NOT NULL CHECK (kind IN ('concept', 'fact', 'person', 'event')),
  props_json TEXT NOT NULL DEFAULT '{}',
  source_ids_json TEXT NOT NULL DEFAULT '[]',
  origin TEXT NOT NULL CHECK (origin IN ('user', 'ai', 'import')),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE relation_edges (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
  source_node_id TEXT NOT NULL REFERENCES concept_nodes (id) ON DELETE CASCADE,
  target_node_id TEXT NOT NULL REFERENCES concept_nodes (id) ON DELETE CASCADE,
  relation TEXT NOT NULL CHECK (length(relation) BETWEEN 1 AND 64),
  label TEXT,
  weight REAL CHECK (weight IS NULL OR (weight >= 0 AND weight <= 1)),
  props_json TEXT NOT NULL DEFAULT '{}',
  source_ids_json TEXT NOT NULL DEFAULT '[]',
  origin TEXT NOT NULL CHECK (origin IN ('user', 'ai', 'import')),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  CHECK (source_node_id <> target_node_id)
);

CREATE TABLE layouts (
  node_id TEXT NOT NULL REFERENCES concept_nodes (id) ON DELETE CASCADE,
  view_mode TEXT NOT NULL CHECK (
    view_mode IN ('mind_map', 'tree', 'knowledge_graph', 'concept_cards')
  ),
  x REAL NOT NULL,
  y REAL NOT NULL,
  width REAL CHECK (width IS NULL OR width > 0),
  height REAL CHECK (height IS NULL OR height > 0),
  PRIMARY KEY (node_id, view_mode)
);

CREATE TABLE generation_runs (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
  model TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('succeeded', 'failed', 'applied', 'discarded')),
  request_json TEXT NOT NULL,
  proposal_json TEXT,
  error_json TEXT,
  created_at TEXT NOT NULL
);

CREATE INDEX idx_sources_project ON sources (project_id);
CREATE INDEX idx_nodes_project ON concept_nodes (project_id);
CREATE INDEX idx_edges_project ON relation_edges (project_id);
CREATE INDEX idx_edges_source ON relation_edges (source_node_id);
CREATE INDEX idx_edges_target ON relation_edges (target_node_id);
CREATE INDEX idx_runs_project ON generation_runs (project_id);

-- At most one parent_of parent per node. Cycles are rejected in the domain schema.
CREATE UNIQUE INDEX idx_one_parent
  ON relation_edges (target_node_id)
  WHERE relation = 'parent_of';

CREATE UNIQUE INDEX idx_edge_identity
  ON relation_edges (source_node_id, target_node_id, relation);
