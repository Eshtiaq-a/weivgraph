# Contributing to weivgrapgh

## Read first

1. [docs/PRODUCT_REQUIREMENTS.md](docs/PRODUCT_REQUIREMENTS.md)
2. [docs/SYSTEM_ARCHITECTURE.md](docs/SYSTEM_ARCHITECTURE.md)
3. [docs/ROADMAP.md](docs/ROADMAP.md) — including unresolved decisions
4. `.cursor/rules/` — enforced architecture and coding standards

## Rules of engagement

- Implement **incrementally** along the roadmap; do not build the whole app in one PR.
- Inspect existing code before changing it; do not rewrite working modules without cause.
- Keep frontend/backend responsibilities split; never put AI keys in the renderer.
- Keep `KnowledgeGraph` independent of React Flow.
- Strict TypeScript; focused functions; explicit error handling.
- Tests for important business logic (Vitest / Rust tests).
- No API keys, Keychain material, or personal documents in git.

## Workflow

1. Branch from `main`.
2. Update docs when behavior or contracts change.
3. Add tests and note manual smoke steps in the PR.
4. Update `CHANGELOG.md` under `[Unreleased]` for user-visible changes.

## Security

See [docs/SECURITY.md](docs/SECURITY.md).
