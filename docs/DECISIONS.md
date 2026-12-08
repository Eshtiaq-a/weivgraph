# Decisions — WeivGraph

## Audit of PR #1

PR [#1](https://github.com/Eshtiaq-a/weivgraph/pull/1) (`cursor/scaffold-repo-structure-6a28`) is documentation and Cursor rules. It is not a Tauri 2 application scaffold. It has no `package.json`, no Rust crate, and no React app.

Current `main` already contains that documentation plus a working shell:

- `a877f24` — Tauri 2 + React + TypeScript + Vite foundation (PR #2)
- `9d0488d` — design system, light/dark/system themes, and UI primitives (PR #3)

GitHub reports PR #1 as dirty. `main` has moved ahead of its branch, and the same docs now live on `main`. Branching from PR #1 would drop the working shell or force a conflict-heavy merge. This change branches from current `main` and leaves PR #1 untouched. Its history was not rewritten.

## What this change implements

Shared TypeScript contracts, a Rust `AppError` skeleton, an unapplied SQL migration, and a shell error boundary. It does not implement the graph editor, Gemini calls, ingestion, export UI, or a database runner.

## Engineering choices

| ID | Choice |
|----|--------|
| D3 (partial) | Persistence is one SQLite file in the app data directory. A portable project package is deferred. v1 export is a JSON graph or a Markdown outline, not a bundle format. |
| D4 | Extractors never call Gemini. Images may finish ingest as `ready` with a null extract. `ai_analyze` is where image bytes are sent. v1 has no local OCR. |
| D5 | End-to-end harness is still open. Unit tests are Vitest and Rust `cargo test`. |
| D6 | Over-limit sources and proposals are refused. v1 does not silently chunk. Caps live in `src/domain/limits.ts`. |
| D7 | License stays TBD. |
| D8 | `parent_of` is the only hierarchy edge. A node has at most one such parent, and those edges are acyclic. Other relations may form cycles. |
| D9 | The analyze model id is `gemini-2.5-flash`, pinned as `DEFAULT_GEMINI_MODEL` in `src/contracts/ai.ts`. Change it only together with the Rust constant that the Gemini agent adds later. |
| Undo | The undo stack is in memory in the host process. It is not a table. `revision` is persisted. A patch whose `baseRevision` is stale returns `conflict`. |
| IDs | Stored ids are UUID strings. The client supplies them for user-created nodes and edges; the host rejects collisions. Model output uses `tmp_*` ids, and the host allocates UUIDs when a proposal is applied. |
| JSON | IPC and Zod schemas are camelCase and `.strict()`. SQL columns are snake_case. Unknown keys, including React Flow fields, fail validation. |
| Vocabulary | v1 node kinds and relations are closed in Zod. SQL checks node kind. `relation` stays TEXT with a length check so widening the vocabulary later does not rebuild the table. |
| Theme | Light, dark, and system stay in `localStorage` under `weivgraph.theme`. Theme is not a SQLite column. |
| Default view | New projects use `knowledge_graph`. The other three modes are projections, not separate graphs. |
| Provider | Google Gemini only. No OpenAI client, model id, or command. |
| Transcripts | `transcript` is a reserved `SourceKind`. An ingestion result cannot mark it `ready` in v1. |

## Host toolchain on this Linux VM

Rust 1.83 cannot parse the already-committed lockfile (`digest` 0.11.3 requires Cargo edition 2024). GTK and WebKit are not installed, so this VM also cannot link a Tauri shell. `cargo test` was not run. The frontend scripts were. See `docs/TESTING.md` and `docs/MACOS_VERIFICATION.md`.

## SQLite runner

`cargo-platform` 0.3.3 in the committed lockfile needs Rust 1.91. The Tauri 2.13 crates in that lockfile need Rust 1.92. `cargo test` for the runner used `rustc` 1.92.0 (18 tests passed). `Cargo.lock` was not regenerated; it only gained `rusqlite` 0.32.1 and bundled SQLite.

`ai_credentials_status`, `ai_set_credential`, and `ai_clear_credential` are not registered. Nothing in this change calls Gemini or writes an API key to SQLite, logs, or errors. Keychain storage is a later change. `ai_analyze`, `ai_apply_proposal`, `ai_discard_proposal`, `source_import`, and `export_project` are also unregistered.

There is no settings table. Theme stays in `localStorage`. The persisted setting is `projects.default_view`, written by `project_set_default_view`. The workspace is the one SQLite file in the app data directory. Undo and redo stay in memory. `revision` increases on each accepted graph write.
