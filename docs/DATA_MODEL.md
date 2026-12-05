# Data Model — WeivGraph

## Conceptual model

```
Project
  └── Graph (one primary graph per project in v1)
        ├── Node
        ├── Edge
        ├── Layer / Group (optional)
        └── ViewportPreset (optional)
```

## Entities

### Project

| Field | Type | Notes |
|-------|------|-------|
| `id` | UUID | Stable |
| `name` | string | Display name |
| `created_at` | datetime | UTC |
| `updated_at` | datetime | UTC |
| `schema_version` | int | Migration watermark |

### Graph

| Field | Type | Notes |
|-------|------|-------|
| `id` | UUID | |
| `project_id` | UUID | FK |
| `title` | string | |
| `directed` | bool | Default true |

### Node

| Field | Type | Notes |
|-------|------|-------|
| `id` | UUID | |
| `graph_id` | UUID | FK |
| `label` | string | |
| `x`, `y` | f64 | Canvas coordinates |
| `width`, `height` | f64? | Optional explicit size |
| `kind` | string | User/domain type tag |
| `props` | JSON | Arbitrary attributes |
| `created_at` / `updated_at` | datetime | |

### Edge

| Field | Type | Notes |
|-------|------|-------|
| `id` | UUID | |
| `graph_id` | UUID | FK |
| `source_id` | UUID | Node FK |
| `target_id` | UUID | Node FK |
| `label` | string? | |
| `kind` | string | |
| `weight` | f64? | |
| `props` | JSON | |
| `created_at` / `updated_at` | datetime | |

### Constraints

- Edges must reference nodes in the same graph.
- Deleting a node deletes incident edges (or soft-deletes — implementation choice; document in migrations).
- `props` keys should be strings; values JSON-serializable.

## Working set vs store

- **Store:** SQLite tables matching the entities above.
- **Working set:** in-memory structures used for layout and interaction; flushed via transactions.

## Import / export shapes

External formats map into Node/Edge; unknown columns land in `props`. Round-trip fidelity for WeivGraph JSON is a release requirement; other formats are best-effort.

## Migrations

- All schema changes are numbered migrations in `src-tauri`.
- Bump `schema_version` and update this document in the same PR.
