# API contracts — WeivGraph

Normative code:

| Contract | Module |
|----------|--------|
| Graph, patch, layout | `src/domain/graph/schema.ts` |
| Project, source, extract, snapshot | `src/domain/project.ts` |
| Limits | `src/domain/limits.ts` |
| Errors | `src/contracts/errors.ts` |
| Gemini | `src/contracts/ai.ts` |
| Ingestion | `src/contracts/ingestion.ts` |
| Export | `src/contracts/export.ts` |
| Commands | `src/contracts/commands.ts` |
| Rows | `src/contracts/database.ts` |
| UI integration | `src/contracts/ui.ts` |

Do not copy these shapes into a feature. Import them.

Registered commands are `IMPLEMENTED_COMMANDS` in `src/contracts/commands.ts`. This table is the request and response catalog.

## Wire rules

- Invoke names are the string values of `TAURI_COMMANDS`.
- Payloads are camelCase JSON. Zod objects are strict. Extra keys fail, including `position`, `data`, and other React Flow fields.
- Timestamps are ISO-8601 with an offset, for example `2026-01-01T00:00:00.000Z`.
- Stored ids are UUID strings. Proposal-local ids match `tmp_[A-Za-z0-9_-]{1,64}`.
- Success returns the response type below. Failure rejects the invoke. The rejection message is `JSON.stringify(AppError)`. Rust omits `details` when it is null. `parseCommandError` fills `details` with null.
- `AppError.code` is one of: `validation`, `not_found`, `conflict`, `unauthorized`, `unconfigured`, `network`, `provider`, `cancelled`, `io`, `database`, `invariant`, `unsupported`, `internal`.
- A stale `GraphPatch.baseRevision` is `conflict`.
- `ai_set_credential.apiKey` is sent once to Rust. It is not written to Zustand, SQLite, logs, or an error message.

`get_app_info` returns `{ name: string, version: string, platform: string }` validated by `appInfoSchema` in `src/types/ipc.ts`.

## Graph domain

`ViewMode`: `mind_map` | `tree` | `knowledge_graph` | `concept_cards`

`NodeKind`: `concept` | `fact` | `person` | `event`

`RelationKind`: `related_to` | `parent_of` | `supports` | `contradicts` | `example_of` | `derived_from`

`Origin`: `user` | `ai` | `import`

`ConceptNode`: `id`, `projectId`, `label`, `summary | null`, `kind`, `props`, `sourceIds`, `origin`, `createdAt`, `updatedAt`

`RelationEdge`: `id`, `projectId`, `sourceNodeId`, `targetNodeId`, `relation`, `label | null`, `weight | null` (0 through 1), `props`, `sourceIds`, `origin`, `createdAt`, `updatedAt`

`LayoutPosition`: `nodeId`, `viewMode`, `x`, `y`, `width | null`, `height | null`

`KnowledgeGraph`: `projectId`, `revision`, `nodes`, `edges`, `layouts`

Invariants enforced by `knowledgeGraphSchema`:

- Node, edge, and layout ids are unique. Layout uniqueness is `(nodeId, viewMode)`.
- Every node and edge `projectId` matches the graph.
- Edge endpoints exist. Self-edges are rejected.
- The same `(sourceNodeId, targetNodeId, relation)` cannot repeat.
- A node has at most one incoming `parent_of` edge, and `parent_of` edges are acyclic.
- `props` has at most 32 keys and its JSON is at most 8192 bytes.
- A graph has at most 2000 nodes and 4000 edges.

`GraphPatch`: `{ projectId, baseRevision, ops }` with 1 to 500 ops.

Ops: `create_node`, `update_node`, `delete_node`, `create_edge`, `update_edge`, `delete_edge`, `set_layout`, `delete_layout`. Update ops must change at least one field. Create ops include a client-supplied UUID. The host rejects a collision.

`Project.schemaVersion` is `1` (`GRAPH_SCHEMA_VERSION`). `Project.revision` matches `KnowledgeGraph.revision` inside a `ProjectSnapshot`.

`SourceKind`: `note` | `image` | `pdf` | `docx` | `transcript`

`ExtractStatus`: `pending` | `ready` | `failed`

`ExtractBlock`: `{ kind: "paragraph" | "heading" | "page", text, page | null }`

## Commands

| Command | Request | Response | Status |
|---------|---------|----------|--------|
| `get_app_info` | none | `AppInfo` | implemented |
| `project_create` | `{ name }` | `Project` | contract |
| `project_list` | none | `ProjectSummary[]` | contract |
| `project_open` | `{ projectId }` | `ProjectSnapshot` | contract |
| `project_rename` | `{ projectId, name }` | `Project` | contract |
| `project_delete` | `{ projectId }` | `{ deleted: true }` | contract |
| `project_set_default_view` | `{ projectId, viewMode }` | `Project` | contract |
| `graph_get` | `{ projectId }` | `KnowledgeGraph` | contract |
| `graph_apply_patch` | `{ patch: GraphPatch }` | `{ graph: KnowledgeGraph }` | contract |
| `graph_undo` | `{ projectId }` | `{ graph: KnowledgeGraph }` | contract |
| `graph_redo` | `{ projectId }` | `{ graph: KnowledgeGraph }` | contract |
| `source_create_note` | `{ projectId, title, text }` | `IngestionResult` | contract |
| `source_import` | `{ projectId, paths }` | `IngestionResult[]` | implemented |
| `source_list` | `{ projectId }` | `Source[]` | contract |
| `source_delete` | `{ sourceId }` | `{ deleted: true }` | contract |
| `ai_credentials_status` | none | `{ configured, provider: "gemini" }` | implemented |
| `ai_set_credential` | `{ apiKey }` | `{ configured: true }` | implemented |
| `ai_clear_credential` | none | `{ configured: false }` | implemented |
| `ai_test_connection` | none | `{ ok: true, provider: "gemini", model: "gemini-2.5-flash" }` | implemented |
| `ai_analyze` | `{ projectId, text }` or `{ projectId, sourceId }` | `AnalyzeResult` | implemented |
| `ai_apply_proposal` | `{ projectId, proposalId }` | `{ graph: KnowledgeGraph }` | contract |
| `ai_discard_proposal` | `{ proposalId }` | `{ discarded: true }` | contract |
| `export_project` | `ExportRequest` | `ExportResult` | contract |

`ProjectSummary` adds `nodeCount` and `edgeCount` to the list fields. It is not the full graph.

`paths` on import are absolute paths the user picked. The host canonicalizes them. The renderer does not read the files.

Name length max is 200. A note's text max is 200000 characters. Import accepts 1 to 20 paths.

## AI request and response

`ai_analyze` accepts plain text `{ projectId, text }` or one ready image `{ projectId, sourceId }`. `text` is at most 100000 characters. An image source uses one vision call: NVIDIA NIM `nvidia/nemotron-3.5-super-vl-120b-a12b` by default, or Gemini `gemini-2.5-flash` multimodal when that backup route is selected. The response is still `AnalyzeResult`. The proposal is not stored. `AnalyzeRequest` (`projectId`, `sourceIds`, `focus`, `includeExistingGraph`) remains the packed request for a later step.

`AnalyzeRequest`: `{ projectId, sourceIds, focus | null, includeExistingGraph }`

`sourceIds` has 1 to 20 ids. `focus` is at most 500 characters. The packed context sent to Gemini is at most 100000 characters (`LIMITS.maxAnalyzeContextChars`). Larger input is `validation`, not a silent chunk.

The model must return `AiGraphResponse` and nothing else:

- `nodes[]`: `tempId`, `label`, `summary | null`, `kind`, `props`, `sourceIds`
- `edges[]`: `tempId`, `sourceRef`, `targetRef`, `relation`, `label | null`, `weight | null`, `props`
- `removedNodeIds`, `removedEdgeIds` (UUID arrays)
- `notes | null`

`sourceRef` and `targetRef` are either a `tempId` in this proposal or a UUID of a stored node. Refs must differ. Temp ids are unique across the proposal. At most 200 nodes and 400 edges. There is no position field. Layout runs after apply.

`AnalyzeResult` is host-built: `{ proposalId, projectId, model, proposal, warnings }`. `model` is the NIM text model, the NIM vision model `nvidia/nemotron-3.5-super-vl-120b-a12b`, or the Gemini backup `gemini-2.5-flash`. `ai_analyze` does not apply or store the proposal. `ai_apply_proposal` allocates UUIDs, checks invariants, bumps `revision`, and persists.

Strip a markdown fence before calling `parseAiGraphResponse`. The schema itself rejects non-JSON.

## Ingestion result

`IngestionResult`: `{ source, extract | null, error | null }`

- `failed` requires `error` and no success extract requirement.
- `pending` and `ready` must not include `error`.
- `ready` notes, PDFs, and DOCX require `extract`.
- `ready` images may have a null `extract`.
- `transcript` cannot leave `pending`.
- `extract.sourceId` matches `source.id`.

## Export service

```ts
interface ExportService {
  exportProject(request: ExportRequest): Promise<ExportResult>;
}
```

`ExportRequest`: `{ projectId, format: "json" | "markdown", destinationPath }`

`ExportResult`: `{ format, path, bytesWritten, nodeCount, edgeCount }`

JSON export is the `KnowledgeGraph` object. Markdown is an outline derived from `parent_of`, then remaining nodes. No other format is in v1.

## UI integration

`GraphViewModel`: `{ mode: ViewMode, graph: KnowledgeGraph }`

`EditorSelection`: `{ nodeIds, edgeIds }`

`ViewModeSwitch`: `{ projectId, from, to, selectedNodeId | null }`

`LayoutRequest`: `{ mode, nodes: { id, width, height }[], edges: { id, source, target }[], direction: "RIGHT" | "DOWN" | "RADIAL" }`

`LayoutResult`: `{ mode, positions: LayoutPosition[] }`

`source` and `target` on `LayoutEdgeInput` are layout endpoints only. They are not persisted under those names.

`ViewAdapter<TNode, TEdge>` has `toView(model)` and `toSelection(nodeIds, edgeIds)`. The view module supplies the canvas types. The domain module never sees them.

## Database

Row fields are the snake_case columns in `docs/DATABASE_SCHEMA.md`. Repositories map them onto the camelCase types above. The renderer does not run SQL.
