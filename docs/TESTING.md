# Testing — WeivGraph

## Commands

```bash
pnpm typecheck
pnpm lint
pnpm test
pnpm build
pnpm check          # all four
cd src-tauri && cargo test
```

Frontend tests are Vitest (`src/**/*.test.ts(x)`). Rust tests sit next to the host code. Default CI must not call Gemini. Fixtures live in `tests/fixtures/graph/` and `tests/fixtures/ai/`.

## Covered now

- `knowledgeGraphSchema`: fixture, empty label, React Flow field, self-edge, two parents, cycle, wrong project id
- `aiGraphResponseSchema`: fixture, position field, unknown temp id, non-Gemini model id
- `parseCommandError` and the shell error boundary
- Command catalog alignment (`get_app_info` is the only implemented command)
- Existing theme, store, and design-system unit tests

## Not covered here

Graph apply, SQLite, extractors, Gemini HTTP, export bytes, and the macOS bundle. Those belong to the feature PRs in `docs/ROADMAP.md`.

## This milestone (Linux)

`pnpm check` passed: typecheck, lint, 29 tests, production Vite build. The build warns that the JS chunk is over 500 kB. That comes from the existing design-system bundle, not from a new feature.

`cargo test` did not run. Rust 1.83 cannot parse the committed lockfile (`digest` 0.11.3 requires edition 2024). GTK and WebKit are not installed, so this VM also cannot link Tauri. Do not treat that as a passing Rust suite.

## Later agents

- Graph apply and the Rust port share `tests/fixtures/graph/`.
- AI tests add fixtures under `tests/fixtures/ai/`. No live key.
- A migration test should apply `0001_init.sql` to a temporary database and check the `parent_of` unique index.
- E2E harness is still undecided (`docs/DECISIONS.md`, D5).
