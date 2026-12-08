# WeivGraph

**WeivGraph** is an AI-powered visual knowledge workspace for macOS. Users capture thoughts, screenshots, and documents, then turn them into editable visual knowledge structures (mind maps, trees, knowledge graphs, and concept cards).

This repository currently includes the **PROMPT 01 foundation** plus the **PROMPT 02 design system**: Tauri 2 + React + TypeScript + Vite, semantic tokens, light/dark/system themes, reusable UI/layout components, and an in-app design showcase. Graph editing, SQLite, and Gemini are intentionally not implemented yet.

Design system details: [`docs/DESIGN_SYSTEM.md`](docs/DESIGN_SYSTEM.md).

## Stack

| Layer | Choice |
|-------|--------|
| Shell | Tauri 2 |
| UI | React + TypeScript + Vite |
| Styling | Tailwind CSS (+ shadcn/ui ready via `components.json`) |
| State | Zustand |
| Validation | Zod |
| Native | Rust |
| AI (later) | Google Gemini API via Rust + Keychain |
| Graph (later) | React Flow / XYFlow + ELK.js |
| DB (later) | SQLite |

## Prerequisites (macOS)

- [Node.js](https://nodejs.org/) 20+ and [pnpm](https://pnpm.io/)
- [Rust](https://rustup.rs/) stable
- Xcode Command Line Tools
- Tauri Linux/macOS prerequisites: https://tauri.app/start/prerequisites/

## Setup

```bash
pnpm install
```

## Development

```bash
# Native desktop window (recommended)
pnpm tauri:dev

# Frontend only (Vite). Tauri IPC will fail in a plain browser — expected.
pnpm dev
```

## Checks

```bash
pnpm typecheck
pnpm lint
pnpm test
pnpm build
# or all of the above:
pnpm check
```

Rust unit tests:

```bash
cd src-tauri && cargo test
```

## Production build

```bash
pnpm tauri:build
```

Artifacts are produced under `src-tauri/target/release/bundle/`.

## Install

Download the `.dmg` from [GitHub Releases](https://github.com/Eshtiaq-a/weivgraph/releases).

1. Open the disk image and drag WeivGraph to Applications.
2. For the first launch, right-click WeivGraph and choose Open, or use System Settings > Privacy & Security > Open Anyway.
3. If macOS still blocks the app:

```bash
xattr -dr com.apple.quarantine /Applications/WeivGraph.app
```

The published DMG is ad-hoc signed so it can launch on Apple Silicon. It is not notarized.

## Repository layout

```
weivgraph/
├── .cursor/rules/       # Agent / contributor rules
├── docs/                # Product & architecture specs
├── src/                 # React frontend
│   ├── app/
│   ├── components/
│   ├── features/
│   ├── hooks/
│   ├── lib/
│   ├── services/        # Typed IPC clients (no secrets)
│   ├── stores/
│   ├── types/
│   └── utils/
├── src-tauri/           # Tauri + Rust host
│   ├── capabilities/
│   ├── migrations/      # Reserved for SQLite (later)
│   └── src/commands/
├── tests/
├── components.json      # shadcn/ui config
└── package.json
```

## Documentation

Contracts: [ARCHITECTURE.md](docs/ARCHITECTURE.md), [API_CONTRACTS.md](docs/API_CONTRACTS.md), [DATABASE_SCHEMA.md](docs/DATABASE_SCHEMA.md). Product and plan: [PRODUCT_SPEC.md](docs/PRODUCT_SPEC.md), [ROADMAP.md](docs/ROADMAP.md). macOS gaps: [MACOS_VERIFICATION.md](docs/MACOS_VERIFICATION.md).

## Architecture notes (foundation)

- Frontend never holds Gemini API keys or touches SQLite/filesystem directly.
- IPC goes through typed services (`src/services`) validated with Zod.
- Business/host logic stays in Rust command modules under `src-tauri/src/commands`.
- `components/ui` and `components/layout` hold the shared design system; the app currently opens the design showcase.

## License

TBD.
