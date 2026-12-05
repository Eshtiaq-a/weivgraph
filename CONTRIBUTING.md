# Contributing to WeivGraph

Thanks for helping build WeivGraph.

## Before you start

1. Read [docs/PRODUCT_REQUIREMENTS.md](docs/PRODUCT_REQUIREMENTS.md) and [docs/SYSTEM_ARCHITECTURE.md](docs/SYSTEM_ARCHITECTURE.md).
2. Skim the Cursor rules under `.cursor/rules/` — they encode the same boundaries for humans and agents.
3. Prefer small PRs that update docs when behavior changes.

## Branching

- Branch from `main`.
- Use descriptive names (e.g. `cursor/canvas-selection-6a28`).

## Workflow

1. Implement against the specs in `docs/`.
2. Add or update tests (`src/**/*.test.*`, Rust unit tests, or `tests/`).
3. Update `CHANGELOG.md` under `[Unreleased]` for user-visible changes.
4. Open a PR with a clear summary and test notes.

## Code boundaries

- Frontend: `src/` — no direct filesystem or SQLite access.
- Backend: `src-tauri/` — validate IPC; own persistence and OS APIs.
- Do not commit secrets, API keys, or personal `.weiv` / SQLite files.

## Security

See [docs/SECURITY.md](docs/SECURITY.md). Report vulnerabilities privately to the maintainers when possible.
