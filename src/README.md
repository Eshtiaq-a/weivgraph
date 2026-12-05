# Frontend (`src/`) — WeivGraph

React + TypeScript + Vite UI (Tauri webview).

## Layout

```
src/
├── app/              # App root, global CSS
├── components/ui/    # shadcn/ui primitives (add via CLI)
├── components/layout/
├── features/         # Feature modules
├── hooks/
├── lib/              # Shared helpers (e.g. cn)
├── services/         # Typed Tauri IPC clients
├── stores/           # Zustand (UI state only)
├── types/
└── utils/
```

See `docs/SYSTEM_ARCHITECTURE.md` and `.cursor/rules/frontend.mdc`.
