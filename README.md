# WeivGraph

macOS-native graph app for creating, exploring, and analyzing node–edge graphs. Built with **Tauri 2**, **React**, and **Rust**. Local-first storage with optional AI assist.

## Repository layout

```
weivgraph/
├── .cursor/rules/     # Cursor / agent project rules
├── docs/              # Product & engineering specs
├── src/               # Frontend (React + TypeScript)
├── src-tauri/         # Tauri shell + Rust backend
├── tests/             # Integration / e2e tests
├── README.md
├── CHANGELOG.md
├── CONTRIBUTING.md
└── .gitignore
```

## Documentation

| Doc | Description |
|-----|-------------|
| [Product requirements](docs/PRODUCT_REQUIREMENTS.md) | Vision, goals, non-goals |
| [System architecture](docs/SYSTEM_ARCHITECTURE.md) | Modules and data flow |
| [Data model](docs/DATA_MODEL.md) | Entities and persistence |
| [UI/UX specification](docs/UI_UX_SPECIFICATION.md) | Canvas-first interaction |
| [AI pipeline](docs/AI_PIPELINE.md) | Optional AI assist design |
| [Security](docs/SECURITY.md) | Trust boundaries |
| [Roadmap](docs/ROADMAP.md) | Phased delivery |
| [Release process](docs/RELEASE_PROCESS.md) | Versioning and shipping |

## Status

Phase 0 foundation: repository structure and specs are in place. Application shell and graph editing land in later phases — see [ROADMAP.md](docs/ROADMAP.md).

## Development

Application toolchain setup (Node, Rust, Tauri) will land with the Phase 0 app shell. Until then, treat `docs/` as the source of truth for product and architecture decisions.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

License TBD.
