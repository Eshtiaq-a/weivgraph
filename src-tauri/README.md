# Native host (`src-tauri/`) — WeivGraph

Tauri 2 + Rust backend.

## Layout

```
src-tauri/
├── capabilities/     # Tauri permission manifests
├── migrations/       # SQLite migrations (later phase)
├── src/
│   ├── commands/     # IPC command modules
│   ├── lib.rs
│   └── main.rs
├── Cargo.toml
└── tauri.conf.json
```

Sensitive work (filesystem, SQLite, Keychain, Gemini HTTP) belongs here. The renderer never holds API keys.

See `docs/SYSTEM_ARCHITECTURE.md` and `.cursor/rules/backend.mdc`.
