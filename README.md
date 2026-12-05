# MindFlow

**MindFlow** is an AI-powered visual knowledge management app for macOS. It turns notes, screenshots, PDFs, and documents into structured, editable visual knowledge — mind maps, trees, knowledge graphs, and concept cards.

> **Repository:** GitHub repo name is currently `weivgraph`. Product name is **MindFlow**.

## Status

Documentation and Cursor rules only. **No application features are implemented yet.** See [docs/ROADMAP.md](docs/ROADMAP.md).

## Stack (confirmed)

| Layer | Choice |
|-------|--------|
| Platform | macOS first |
| Shell | Tauri 2 |
| UI | React + TypeScript + Vite |
| Styling | Tailwind CSS + shadcn/ui |
| Graph view | React Flow / XYFlow |
| Layout | ELK.js |
| State | Zustand |
| Validation | Zod |
| Database | SQLite |
| Native | Rust |
| Secrets | macOS Keychain |
| Tests | Vitest (+ e2e TBD) |

AI provider for v1 is **unresolved** (Gemini vs OpenAI both appeared in product input). Architecture uses a provider adapter; see [docs/AI_PIPELINE.md](docs/AI_PIPELINE.md) and [docs/ROADMAP.md](docs/ROADMAP.md).

## Repository layout

```
weivgraph/                  # GitHub repo root (product: MindFlow)
├── .cursor/rules/
├── docs/
├── src/                    # Frontend (to be bootstrapped)
├── src-tauri/              # Tauri + Rust (to be bootstrapped)
├── tests/
├── README.md
├── CHANGELOG.md
├── CONTRIBUTING.md
└── .gitignore
```

## Documentation

| Document | Purpose |
|----------|---------|
| [PRODUCT_REQUIREMENTS.md](docs/PRODUCT_REQUIREMENTS.md) | Vision, inputs, views, MVP scope |
| [SYSTEM_ARCHITECTURE.md](docs/SYSTEM_ARCHITECTURE.md) | Layers, modules, pipelines |
| [DATA_MODEL.md](docs/DATA_MODEL.md) | KnowledgeGraph and persistence |
| [UI_UX_SPECIFICATION.md](docs/UI_UX_SPECIFICATION.md) | Modes, flows, chrome |
| [AI_PIPELINE.md](docs/AI_PIPELINE.md) | Extract → analyze → validate → apply |
| [SECURITY.md](docs/SECURITY.md) | Keychain, IPC, privacy |
| [ROADMAP.md](docs/ROADMAP.md) | Phased plan + open decisions |
| [RELEASE_PROCESS.md](docs/RELEASE_PROCESS.md) | Versioning and shipping |

## Architecture in one paragraph

The renderer owns visualization and editing chrome. Rust owns SQLite, filesystem, document extraction, Keychain, and all AI HTTP. A canonical **`KnowledgeGraph`** is never coupled to React Flow types; XYFlow is an adapter. Extraction is separate from AI analysis; AI proposals are validated before merge. Local-first; light and dark themes.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Do not commit API keys or personal documents.

## License

TBD (open decision).
