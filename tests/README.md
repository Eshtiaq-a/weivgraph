# Tests (`tests/`)

Cross-cutting integration and end-to-end tests for WeivGraph.

## Planned layout

```
tests/
├── fixtures/          # Sample graphs, import files, AI fixtures
├── ipc/               # Command contract tests
└── e2e/               # Critical UI flows (when harness exists)
```

Unit tests live next to code (`src/**/*.test.ts(x)`, Rust `#[cfg(test)]`). See `.cursor/rules/testing.mdc` and `docs/RELEASE_PROCESS.md`.

## Fixtures policy

- Prefer deterministic checked-in samples.
- Do not call live LLM APIs in default CI; use recorded fixtures under `fixtures/ai/`.
