# Frontend (`src/`)

React + TypeScript UI for WeivGraph (Tauri webview).

## Planned layout

```
src/
├── features/
│   ├── canvas/       # Primary graph surface
│   ├── inspector/    # Selection properties
│   ├── search/
│   └── project/      # Open / save / recent
├── lib/
│   ├── ipc/          # Typed Tauri invoke wrappers
│   └── graph-view/   # View-model helpers
├── components/       # Shared presentational pieces
└── styles/           # Theme tokens / global CSS
```

Scaffolding for the app shell lands in Phase 0 (see `docs/ROADMAP.md`). Follow `.cursor/rules/frontend.mdc` and `docs/UI_UX_SPECIFICATION.md`.
