# Architecture — WeivGraph

The TypeScript files under `src/domain` and `src/contracts` are the normative wire and domain contracts. This document says where they live. `docs/SYSTEM_ARCHITECTURE.md` is the narrative version of the same split. If they disagree, the TypeScript and this file win until both are updated together.

## What exists today

The shell on `main` is a Tauri 2 window, a Vite React app, Tailwind tokens, light/dark/system theme, shadcn-style primitives, and one command: `get_app_info`.

This change adds the shared types those later features must import. It does not add a graph canvas, a database connection, or a Gemini client.

## Layers

| Layer | Path | May do | Must not do |
|-------|------|--------|-------------|
| Domain | `src/domain/` | Zod schemas and plain types for the graph, project, and source | Import React, React Flow, ELK, or Tauri |
| Contracts | `src/contracts/` | IPC catalog, AI proposal, ingestion result, export service, row types, UI integration types, `AppError` | Import React, React Flow, ELK, or Tauri |
| UI | `src/features/`, `src/components/` | Views, chrome, adapters | Persist React Flow nodes, hold API keys, open SQLite |
| Host | `src-tauri/` | SQLite, files, Keychain, extractors, Gemini HTTP, undo | Import a second graph model |

ESLint rejects those imports inside `src/domain` and `src/contracts`.

Dependency direction: `src/contracts` may import `src/domain`. `src/domain` must not import `src/contracts`. Features may import both. The host mirrors the contracts in Rust; it does not invent alternate field names.

## Contract map

| Concern | Path |
|---------|------|
| Limits and schema version | `src/domain/limits.ts` |
| Timestamps | `src/domain/time.ts` |
| `KnowledgeGraph`, patches, layouts | `src/domain/graph/schema.ts` |
| Project, source, extract, snapshot | `src/domain/project.ts` |
| `AppError` and `parseCommandError` | `src/contracts/errors.ts` |
| Gemini proposal and analyze result | `src/contracts/ai.ts` |
| Ingestion result | `src/contracts/ingestion.ts` |
| Export request, result, `ExportService` | `src/contracts/export.ts` |
| Command names and payloads | `src/contracts/commands.ts` |
| SQLite row types | `src/contracts/database.ts` |
| Selection, layout request, view adapter | `src/contracts/ui.ts` |
| SQL | `src-tauri/migrations/0001_init.sql` |
| Rust error skeleton | `src-tauri/src/error.rs` |
| Existing app-info schema | `src/types/ipc.ts` |

Barrels: `@/domain` and `@/contracts`.

## Pipelines

Extract, analyze, apply, and render stay separate. See `docs/AI_PIPELINE.md`.

```
source bytes -> extract (no Gemini) -> IngestionResult
selected sources -> ai_analyze (Rust, Keychain, Gemini) -> AnalyzeResult
accepted proposal -> host allocates UUIDs -> graph revision bump -> SQLite
KnowledgeGraph -> LayoutRequest -> layout positions -> view adapter -> canvas
```

Switching Mind Map, Tree, Knowledge Graph, or Concept Cards changes the projection. It does not copy the graph or call the model.

## Identity and layout

`ConceptNode.id` is stable across views. Positions live in `layouts`, keyed by node id and `ViewMode`. Mind Map and the free graph may disagree on coordinates. Tree layout may ignore stored positions and recompute from `parent_of`. Concept Cards may ignore coordinates.

React Flow `Node` and `Edge` are view types. They are not columns and they are not fields on `KnowledgeGraph`.

## State

| State | Owner |
|-------|--------|
| Project, sources, graph, revision | SQLite, once the runner exists |
| Undo / redo | In-memory host stack |
| Selection, panels, theme override | Zustand and `localStorage` for theme |
| API key | macOS Keychain via Rust |

## IPC

Command names are the values of `TAURI_COMMANDS`. Only `get_app_info` is registered. A failure is a rejected invoke whose message is JSON `AppError`. The renderer parses it with `parseCommandError`.

Patches carry `baseRevision`. The host returns `conflict` when the revision is stale. Pointer moves should batch into one patch, not one invoke per pixel.
