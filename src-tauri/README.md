# Native host (`src-tauri/`)

Tauri 2 + Rust backend for WeivGraph: IPC commands, SQLite, import/export, OS integration, AI orchestration.

## Planned layout

```
src-tauri/
├── src/
│   ├── main.rs
│   ├── lib.rs
│   ├── commands/
│   ├── db/
│   ├── graph/
│   ├── io/
│   ├── ai/
│   └── app/
├── Cargo.toml
└── tauri.conf.json
```

The Tauri project files will be generated when the app shell is initialized. Follow `.cursor/rules/backend.mdc`, `docs/SYSTEM_ARCHITECTURE.md`, and `docs/DATA_MODEL.md`.
