# Data Model — weivgrapgh

## Design rules

- The **`KnowledgeGraph`** is the single canonical structure for concepts and relationships.
- React Flow / XYFlow types are **not** persisted and are **not** the domain model.
- AI output must parse into this model (via Zod on the boundary and/or serde in Rust) before apply.
- Sources (notes, files) are first-class; the graph is derived and then independently editable.

## Conceptual model

```
Project
├── Settings (theme preference, default view, …)
├── Sources[]
│     └── ExtractedContent (text blocks, page refs, checksums)
├── KnowledgeGraph
│     ├── ConceptNode[]
│     ├── RelationEdge[]
│     └── Layouts (optional per ViewMode)
└── GenerationRuns[] (audit of AI proposals; optional in MVP)
```

## Enumerations

### `ViewMode`

`mind_map` | `tree` | `knowledge_graph` | `concept_cards`

### `SourceKind`

`note` | `image` | `pdf` | `docx` | `transcript` (transcript reserved; not MVP)

### `RelationType` (extensible string; suggested starters)

`related_to` | `parent_of` | `supports` | `contradicts` | `example_of` | `derived_from`

Prefer a controlled vocabulary in AI prompts; store as string for flexibility.

## Entities

### Project

| Field | Type | Notes |
|-------|------|-------|
| `id` | UUID | |
| `name` | string | |
| `created_at` | datetime UTC | |
| `updated_at` | datetime UTC | |
| `schema_version` | int | Migrations |
| `default_view` | ViewMode | |

### Source

| Field | Type | Notes |
|-------|------|-------|
| `id` | UUID | |
| `project_id` | UUID | |
| `kind` | SourceKind | |
| `title` | string | |
| `created_at` | datetime | |
| `raw_uri` or blob ref | string | Path inside project package or content-addressed store |
| `checksum` | string | Integrity |
| `extract_status` | `pending` \| `ready` \| `failed` | |
| `extract_error` | string? | |

### ExtractedContent

| Field | Type | Notes |
|-------|------|-------|
| `id` | UUID | |
| `source_id` | UUID | |
| `text` | string | Normalized plain text for analysis |
| `blocks` | JSON | Optional structure (pages, headings) |
| `extracted_at` | datetime | |

Extraction modules write here. AI reads text/blocks — it does not re-parse PDFs.

### ConceptNode (graph node)

| Field | Type | Notes |
|-------|------|-------|
| `id` | UUID | Stable; generated in Rust on persist |
| `project_id` | UUID | |
| `label` | string | Required |
| `summary` | string? | Short fact / definition |
| `kind` | string | e.g. `concept`, `fact`, `person`, `event` |
| `props` | JSON object | Extra attributes |
| `source_ids` | UUID[] | Provenance |
| `created_at` / `updated_at` | datetime | |
| `origin` | `user` \| `ai` \| `import` | |

**Not stored on the canonical node:** React Flow `type`, `measured`, handles, etc.

### RelationEdge

| Field | Type | Notes |
|-------|------|-------|
| `id` | UUID | |
| `project_id` | UUID | |
| `source_node_id` | UUID | |
| `target_node_id` | UUID | |
| `relation` | string | RelationType |
| `label` | string? | Display override |
| `weight` | f64? | |
| `props` | JSON | |
| `source_ids` | UUID[] | Provenance |
| `origin` | `user` \| `ai` \| `import` | |
| `created_at` / `updated_at` | datetime | |

Constraints: endpoints must belong to the same project; no self-edge unless explicitly allowed later.

### Layouts

Per-node (or per-graph) positions keyed by `ViewMode`:

| Field | Type | Notes |
|-------|------|-------|
| `node_id` | UUID | |
| `view_mode` | ViewMode | |
| `x`, `y` | f64 | |
| `width`, `height` | f64? | |

Mind Map and Knowledge Graph may disagree on `(x,y)` without splitting node identity. Tree view may ignore free positions and use ELK hierarchy. Concept Cards may ignore coordinates.

### KnowledgeGraph (aggregate)

Logical aggregate used in IPC and AI proposals:

```ts
// Conceptual TypeScript shape (Zod-validated at boundaries)
type KnowledgeGraph = {
  projectId: string
  nodes: ConceptNode[]
  edges: RelationEdge[]
  layouts?: LayoutPosition[]
}
```

### AI proposal (before commit)

```ts
type GraphProposal = {
  nodes: Array<Omit<ConceptNode, 'id'> & { tempId: string }>
  edges: Array<Omit<RelationEdge, 'id'> & {
    tempId: string
    sourceTempId: string
    targetTempId: string
  }>
  removedNodeIds?: string[]
  removedEdgeIds?: string[]
}
```

Proposals are validated, then mapped to real UUIDs inside `graph::apply_proposal`.

## Persistence

- SQLite is authoritative for projects.
- On-disk packaging (single `.weivgrapgh` file vs folder) is an **open decision**; schema above is packaging-agnostic.
- Migrations live in `src-tauri`; bump `schema_version` and update this doc together.

## Mapping to views

| ViewMode | Uses |
|----------|------|
| `mind_map` | Nodes + edges; prefer tree-like `parent_of` + radial ELK/custom |
| `tree` | Hierarchy from `parent_of` (or designated root) |
| `knowledge_graph` | All relation types; XYFlow free canvas |
| `concept_cards` | Nodes as cards; edges as optional metadata / links list |

Adapters never persist XYFlow-only fields back into SQLite except through domain patches (label, summary, relation, layout positions).
