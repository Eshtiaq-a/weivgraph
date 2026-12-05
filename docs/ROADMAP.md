# Roadmap — WeivGraph

High-level sequencing. Dates are intentionally omitted; order is priority.

## Phase 0 — Foundation

- [x] Repository structure, docs, Cursor rules
- [ ] Tauri 2 + React app shell boots on macOS
- [ ] Native menu bar, window chrome, empty canvas state

## Phase 1 — Core graph editing

- [ ] Node/edge create, select, move, delete
- [ ] SQLite persistence + open/save project
- [ ] Undo/redo
- [ ] Basic force / hierarchical / manual layout

## Phase 2 — Scale & file IO

- [ ] Import/export (JSON, CSV; then GraphML)
- [ ] Search and fit-to-selection
- [ ] Performance pass for ~10k nodes
- [ ] Autosave + crash recovery

## Phase 3 — AI assist

- [ ] Context packer + review UI
- [ ] One provider adapter (API) + optional local stub
- [ ] Link suggest + summarize on selection

## Phase 4 — Polish

- [ ] Minimap, LOD labels, themes
- [ ] Signed notarized macOS releases
- [ ] In-app release notes / update check

## Later / maybe

- Multi-graph projects, plugins, Windows/Linux builds, collaboration

See `PRODUCT_REQUIREMENTS.md` for scope boundaries and `RELEASE_PROCESS.md` for shipping gates.
