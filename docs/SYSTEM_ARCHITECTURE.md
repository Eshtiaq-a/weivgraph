# System Architecture — weivgraph

## Overview

weivgraph is a **Tauri 2** macOS app with a clear split:

| Layer | Location | Role |
|-------|----------|------|
| Renderer UI | `src/` | React + Vite; views, editing chrome, React Flow canvases |
| Native host | `src-tauri/` | Rust; SQLite, Keychain, filesystem, document extraction, Gemini HTTP |
| Contracts | shared types + Zod (TS) / serde (Rust) | Validated IPC and AI payloads |

```
┌──────────────────────────────────────────────────────────┐
│ macOS window (Tauri)                                     │
│  ┌────────────────────────────────────────────────────┐  │
│  │ React UI                                           │  │
│  │  Views (Mind Map · Tree · Graph · Cards)           │  │
│  │  Zustand UI state · Zod parsers · XYFlow adapters  │  │
│  └──────────────────────┬─────────────────────────────┘  │
│                         │ invoke / events (typed)        │
│  ┌──────────────────────▼─────────────────────────────┐  │
│  │ Rust host                                          │  │
│  │  commands · KnowledgeGraph store · extractors      │  │
│  │  Gemini client (Keychain) · SQLite · FS            │  │
│  └────────────────────────────────────────────────────┘  │
└──────────────────────────────────────────────────────────┘
```

## Architectural principles (enforced)

1. Frontend and backend responsibilities stay separated.
2. **AI API credentials never appear in frontend code** or project files.
3. Sensitive operations (AI calls, Keychain, FS, SQLite) go through **Rust/Tauri commands**.
4. One central **`KnowledgeGraph`** model is the source of truth.
5. **Never couple** `KnowledgeGraph` to React Flow types (`Node`/`Edge` from XYFlow are view adapters only).
6. AI generation is separate from graph rendering.
7. Document extraction is separate from AI analysis.
8. All AI-generated graph data is **validated** before merge.
9. Projects persist locally (SQLite).
10. Modules stay small and testable.

## Module map

### Frontend (`src/`)

| Module | Responsibility |
|--------|----------------|
| `features/project` | Open/save/recent, source ingest UI |
| `features/sources` | Notes editor, file drop zones, source list |
| `features/views/mind-map` | Mind map presentation |
| `features/views/tree` | Hierarchical tree presentation |
| `features/views/graph` | Connected knowledge graph (XYFlow) |
| `features/views/cards` | Concept cards presentation |
| `features/editor` | Manual edit tools, inspector |
| `features/ai-review` | Accept/reject AI proposals |
| `src/domain`, `src/contracts` | Normative types and Zod. See `docs/ARCHITECTURE.md` |
| `lib/xyflow-adapter` | `KnowledgeGraph` ↔ React Flow mapping (one way in, one way out) |
| `lib/layout` | ELK.js layout requests keyed by view mode |
| `src/contracts/commands.ts` | Command catalog. `src/services` holds implemented invoke wrappers |
| `stores/` | Zustand stores for UI/ephemeral state only |

### Backend (`src-tauri/`)

| Module | Responsibility |
|--------|----------------|
| `commands` | IPC surface (`project_*`, `graph_*`, `source_*`, `ai_*`) |
| `db` | SQLite schema, migrations, repositories |
| `graph` | Canonical graph mutations, undo stack, invariants |
| `extract` | PDF / DOCX / image text extraction (no AI) |
| `ai` | Prompt build, Gemini HTTP (`GeminiProvider`), response parse, proposal DTOs |
| `secrets` | macOS Keychain read/write for API keys |
| `app` | Menus, paths, window |

## Critical pipelines

### A. Document → extract → analyze → review → commit

```
Source file/bytes
  → extract::*          (plain text / blocks; no LLM)
  → ai::analyze         (Rust; Keychain key; Gemini API)
  → validate proposal   (schema + graph invariants)
  → UI review           (optional confirm)
  → graph::apply_patch  (undoable)
  → persist SQLite
```

### B. Manual edit

```
UI edit intent
  → xyflow-adapter (if from canvas) → domain patch
  → graph::apply_patch
  → persist
  → views re-derive from KnowledgeGraph
```

### C. View switch

```
KnowledgeGraph (canonical)
  → view-specific projection + ELK layout (as needed)
  → XYFlow / cards / tree widgets
```

Switching views **must not** rewrite canonical IDs or invent a second graph store.

## KnowledgeGraph vs React Flow

- **Canonical:** `KnowledgeGraph` { nodes, edges, metadata } — see `DATA_MODEL.md`.
- **View:** XYFlow `Node[]` / `Edge[]` produced by `lib/xyflow-adapter`.
- Positions may be stored per view mode on the canonical node (or a `layouts` table) so Mind Map and Graph can differ spatially without splitting identity.

## State ownership

| State | Owner |
|-------|-------|
| Project + graph + sources | Rust / SQLite |
| Undo/redo stack | Rust |
| Selection, panel open, theme override | Zustand |
| In-progress layout animation | Frontend |
| API keys | Keychain via Rust |

## Performance notes

- Do not send the full graph over IPC every pointer move; batch moves / use patches.
- ELK runs in the frontend worker when possible; very large graphs may later move layout to Rust.
- Target responsive editing for hundreds of nodes in MVP; 10k+ is a later scale goal.

## Related docs

- `DATA_MODEL.md`, `AI_PIPELINE.md`, `SECURITY.md`, `UI_UX_SPECIFICATION.md`
