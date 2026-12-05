# System Architecture — WeivGraph

## Overview

WeivGraph is a **Tauri 2** desktop application:

- **Webview UI** (`src/`): React + TypeScript canvas, inspector, dialogs
- **Native host** (`src-tauri/`): Rust commands, SQLite, filesystem, OS menus, AI orchestration
- **IPC**: typed Tauri commands and events

```
┌─────────────────────────────────────────────┐
│                 macOS Window                │
│  ┌───────────────────────────────────────┐  │
│  │  React UI (src/)                      │  │
│  │  Canvas · Inspector · Search · Menus  │  │
│  └───────────────┬───────────────────────┘  │
│                  │ Tauri IPC                │
│  ┌───────────────▼───────────────────────┐  │
│  │  Rust host (src-tauri/)               │  │
│  │  Commands · Graph engine · AI bridge  │  │
│  │  SQLite · Import/Export · Keychain    │  │
│  └───────────────────────────────────────┘  │
└─────────────────────────────────────────────┘
```

## Module map

### Frontend (`src/`)

| Module | Responsibility |
|--------|----------------|
| `features/canvas` | Viewport, interaction, rendering |
| `features/inspector` | Selection properties |
| `features/search` | Find nodes/edges |
| `features/project` | Open/save/recent UI |
| `lib/ipc` | Typed wrappers around Tauri invoke |
| `lib/graph-view` | View-model derived from host state |

### Backend (`src-tauri/`)

| Module | Responsibility |
|--------|----------------|
| `commands` | IPC surface |
| `db` | SQLite schema, migrations, queries |
| `graph` | Invariants, undo stack, layout hooks |
| `io` | Import/export parsers |
| `ai` | Prompt assembly, provider clients, fixtures |
| `app` | Menu, window, path helpers |

## Data flow

1. UI invokes `create_node` / `move_nodes` / etc.
2. Rust validates, writes SQLite (or staged transaction), updates in-memory working set.
3. Host emits `graph://changed` (or returns a patch) so the UI reconciles.
4. Autosave persists the project file/folder on a debounce.

## Project on disk

A WeivGraph project is a local package (exact packaging TBD in implementation; prefer a single-file or folder with `project.sqlite` + assets). Paths are managed only by the Rust host.

## Cross-cutting concerns

- **Undo/redo:** command pattern in Rust; UI binds Cmd+Z / Shift+Cmd+Z
- **Performance:** spatial index / viewport culling on the side that owns hit-testing
- **Extensibility:** import/export as plugins-style modules behind a common trait

## Related docs

- `DATA_MODEL.md` — entities and schema
- `AI_PIPELINE.md` — AI request path
- `SECURITY.md` — trust boundaries
