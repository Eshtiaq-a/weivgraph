# Agent ownership — WeivGraph

Paths are repository paths. A later agent may add files inside an owned directory. Editing a chief-owned file requires that the PR say why and touch only the lines the feature needs. Two open PRs must not edit the same chief-owned file.

## Chief-owned shared files

| Path | Why |
|------|-----|
| `package.json`, `pnpm-lock.yaml` | One package manager, one script list |
| `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` | One crate graph |
| `tsconfig.json`, `tsconfig.app.json`, `tsconfig.node.json`, `vite.config.ts`, `eslint.config.js` | Shared compiler and lint setup |
| `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json` | Window, bundle, permissions |
| `src/domain/limits.ts`, `src/domain/time.ts`, `src/domain/graph/schema.ts`, `src/domain/project.ts`, `src/domain/index.ts`, `src/domain/graph/index.ts` | Canonical types |
| `src/contracts/**` | IPC, AI, ingestion, export, rows, UI integration |
| `src/app/globals.css`, `src/app/App.tsx`, `src/main.tsx` | Tokens and app shell |
| `src/components/theme/**`, `src/components/ui/**` | Design system |
| `src-tauri/migrations/0001_init.sql` | Schema contract. The runner is separate. |
| `src-tauri/src/error.rs` | Shared error codes |
| `docs/ARCHITECTURE.md`, `docs/API_CONTRACTS.md`, `docs/DATABASE_SCHEMA.md`, `docs/AGENT_OWNERSHIP.md`, `docs/DECISIONS.md` | Contract docs |

Dependency exception: a feature PR may add a package or crate only in the commit that first imports it, using pnpm (never npm or yarn) or Cargo, and only when no other open PR is editing that lockfile. Do not change scripts, path aliases, or `tauri.conf.json` in that commit.

## Feature ownership

| Role | Owns | Does not own |
|------|------|----------------|
| UI | `src/features/workspace/**`, `src/features/views/**`, `src/lib/xyflow-adapter/**`, `src/lib/layout/**` | Domain schema, tokens, `components/ui` |
| Graph domain | `src/domain/graph/apply.ts` and graph fixtures under `tests/fixtures/graph/` | `schema.ts`, React Flow, SQLite |
| Rust / SQLite / Tauri | `src-tauri/src/db/**`, `src-tauri/src/graph/**`, `src-tauri/src/commands/project.rs`, `src-tauri/src/commands/graph.rs` | Gemini HTTP, extractors, export formatting |
| Gemini | `src-tauri/src/ai/**`, `src-tauri/src/secrets/**`, `src/features/ai-review/**` | OpenAI, Keychain reads from React, extractors that call the model |
| Ingestion | `src-tauri/src/extract/**`, `src/features/sources/**` | Provider HTTP, graph apply |
| Editing | `src/features/editor/**` | A second patch format. Use `GraphPatch`. |
| Export | `src/features/export/**`, `src-tauri/src/export/**` | A new on-disk graph schema. Serialize `KnowledgeGraph`. |
| QA | `tests/**` other than the fixtures a feature PR adds with its code, plus test reviews | Product rewrites. macOS signing. |

`src-tauri/src/lib.rs` is the command registration point. Only the PR that implements a command edits the handler list.

## Rules that keep parallel PRs compatible

- Import domain types from `@/domain` and IPC types from `@/contracts`. Do not redeclare them.
- Do not import `@xyflow/react`, `reactflow`, or `elkjs` from `src/domain` or `src/contracts`.
- New edges use `RelationKind`. Hierarchy is `parent_of` only.
- Model JSON must parse with `aiGraphResponseSchema` before the UI sees it.
- Do not store API keys in Zustand, SQLite, logs, or the frontend bundle.
- pnpm only. No `package-lock.json` and no `yarn.lock`.
- Do not force-push. Do not commit secrets.

## Suggested next PRs

These four can run together. None of them edits a lockfile or `lib.rs`.

| PR | Paths |
|----|--------|
| Graph apply (pure TS) | `src/domain/graph/apply.ts`, `src/domain/graph/apply.test.ts`, extra files in `tests/fixtures/graph/` |
| Export serializers | `src/features/export/serialize.ts` and its test |
| Analyze packer, no HTTP | `src/features/ai-review/pack.ts`, extra files in `tests/fixtures/ai/` |
| Notes extractor | `src-tauri/src/extract/note.rs` and a Rust unit test |

After those, one PR at a time for lockfiles:

| PR | Paths | Adds |
|----|--------|------|
| SQLite runner and project/graph commands | `src-tauri/src/db/**`, `src-tauri/src/graph/**`, `src-tauri/src/commands/project.rs`, `src-tauri/src/commands/graph.rs`, `src-tauri/src/lib.rs`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` | SQLite crate |
| Knowledge-graph view | `src/features/views/graph/**`, `src/lib/xyflow-adapter/**`, `src/lib/layout/**`, `package.json`, `pnpm-lock.yaml` | `@xyflow/react`, `elkjs` |

The SQLite PR and the knowledge-graph view PR edit different lockfiles (`Cargo.lock` and `pnpm-lock.yaml`), so they can run in parallel. The view PR must not edit `src-tauri/src/lib.rs`. The SQLite PR is the one that registers commands.

Mind map, tree, and concept cards wait until the graph view has an adapter to copy. PDF, DOCX, and image crates wait until `Cargo.toml` is free. Gemini HTTP and Keychain wait until `Cargo.toml` is free. Keychain behavior is verified on macOS, not on this Linux VM.
