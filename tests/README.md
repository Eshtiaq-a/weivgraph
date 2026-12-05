# Tests (`tests/`) — weivgrapgh

Integration / e2e and shared fixtures. Unit tests colocated under `src/` (Vitest) and `src-tauri` (Rust).

Planned: `fixtures/` (sample sources, AI proposal JSON), IPC contract tests, e2e flows once the harness (D5) is chosen.

No live AI provider calls in default CI. See `.cursor/rules/testing.mdc`.
