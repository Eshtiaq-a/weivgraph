# Roadmap — weivgraph

Each phase leaves the app buildable. Do not implement a later phase inside an earlier PR.

The previous phase list stopped at phase 6 and bundled the graph, SQLite, and the first canvas together. This list splits that work so agents can proceed without inventing types. Phases 0 and 1 are the current repository. Phases 2 through 10 are not implemented.

## Phase 0 — Shared contracts

Depends on nothing.

- [x] Audit `main` and PR #1 (`docs/DECISIONS.md`)
- [x] Domain Zod schemas and IPC catalog
- [x] Unapplied SQL migration `0001_init.sql`
- [x] `AppError` on both sides of IPC
- [ ] Product features (intentionally not in this phase)

## Phase 1 — Application shell

Depends on phase 0 for the error type. The window, theme, and design system landed on `main` before the contracts.

- [x] Tauri 2 + Vite + React + TypeScript
- [x] Tailwind, shadcn-style primitives, light / dark / system
- [x] `get_app_info`
- [x] `typecheck`, `lint`, `test`, `build`
- [x] Shell error boundary
- [ ] Native macOS menu polish (needs a Mac)

## Phase 2 — Graph apply (pure)

Depends on phase 0. No UI and no SQLite.

- [ ] `applyGraphPatch` in `src/domain/graph/apply.ts`
- [ ] Shared fixtures under `tests/fixtures/graph/`
- [ ] Cover create, update, delete, layout, stale revision, and `parent_of` invariants

The Rust graph module in phase 3 must pass the same fixtures. It must not invent a second patch shape.

## Phase 3 — SQLite and project commands

Depends on phase 0. The runner can start beside phase 2. Command handlers that mutate the graph depend on the Rust port of phase 2.

- [ ] Migration runner for `0001_init.sql`
- [ ] Repositories matching `src/contracts/database.ts`
- [ ] `project_*` and `graph_*` commands
- [ ] In-memory undo / redo
- [ ] Fixture parity with phase 2

## Phase 4 — Knowledge-graph view

Depends on phase 2 for patches. Persistence from phase 3 completes the loop. The canvas can be built against fixtures first.

- [ ] `@xyflow/react` and `elkjs` added in that PR's lockfile
- [ ] Adapter from `GraphViewModel` to XYFlow, outside `src/domain`
- [ ] ELK layout writing `LayoutPosition` for `knowledge_graph`
- [ ] Manual create, connect, and delete through `GraphPatch`

## Phase 5 — Other views

Depends on phase 4's adapter. Mind map, tree, and concept cards can then proceed as separate PRs.

- [ ] Mind map (`parent_of`, radial layout)
- [ ] Tree (one parent, reparent via `parent_of`)
- [ ] Concept cards (nodes as cards, edges as links)
- [ ] Mode switch keeps the selected node id

## Phase 6 — Ingestion

Notes extraction has no new crate and can start after phase 0. PDF, DOCX, and image crates wait until `Cargo.toml` is free. The source UI waits on `source_*` commands from phase 3.

- [ ] Notes
- [ ] PDF text
- [ ] Image ingest without OCR (vision stays in phase 7)
- [ ] DOCX text
- [ ] Extract status in the source list

## Phase 7 — Gemini

The packer and fixtures can start after phase 0. HTTP and Keychain wait on the crate graph. Keychain behavior is verified on macOS.

- [ ] Packer under the context cap
- [ ] `GeminiProvider` only
- [ ] Keychain via Rust
- [ ] Review UI: accept, accept selected, discard
- [ ] `ai_apply_proposal` uses phase 3 persistence
- [ ] No live Gemini call in default CI

## Phase 8 — Editing chrome

Depends on phases 4 and 3 (`graph_undo`).

- [ ] Inspector for label, summary, kind, and relation
- [ ] Shortcut registry from `docs/UI_UX_SPECIFICATION.md`
- [ ] Undo and redo controls

## Phase 9 — Export

Pure serializers can start after phase 0. The save dialog and `export_project` command are later. Native dialogs are verified on macOS.

- [ ] JSON `KnowledgeGraph`
- [ ] Markdown outline
- [ ] `ExportService` backed by the host

## Phase 10 — QA and release

Depends on the phases included in that release.

- [ ] macOS sign and notarize
- [ ] GitHub Release artifact
- [ ] Changelog section for the version
- [ ] End-to-end harness choice (still open: D5)

## What can run in parallel after phase 0

Together, because they do not share a lockfile or `lib.rs`:

- Phase 2 graph apply
- Phase 6 notes extractor only
- Phase 7 packer and fixtures only
- Phase 9 serializers only

Then, in parallel with each other but not with a second edit of the same lockfile:

- Phase 3 SQLite (`Cargo.lock`)
- Phase 4 graph view (`pnpm-lock.yaml`)

See `docs/AGENT_OWNERSHIP.md` for paths.

## Resolved decisions

| ID | Topic | Choice |
|----|-------|--------|
| D1 | AI provider | Google Gemini API |
| D2 | Product name | weivgraph |
| D3 | Persistence | One app SQLite database. Portable package deferred. |
| D4 | Images | Gemini sees bytes at analyze time. No local OCR in v1. |
| D6 | Oversize input | Refuse. Caps in `src/domain/limits.ts`. |
| D8 | Hierarchy | `parent_of`, one parent, no cycles |
| D9 | Model id | `gemini-2.5-flash` |

## Still open

| ID | Topic | Blocks |
|----|-------|--------|
| D5 | E2E harness: Playwright or a Tauri driver | Phase 10 CI |
| D7 | License | Distribution |

Details: `docs/DECISIONS.md`.

## Technical risks

| Risk | Mitigation |
|------|------------|
| PDF and DOCX extract quality | Keep extractors isolated. Show the extract before analyze. |
| Invalid model JSON | Strict schema. Fixtures. No partial apply. |
| XYFlow coupling | Domain lint ban. Adapter module. |
| Key leakage | Keychain in Rust. Never log the credential command body. |
| ELK jank | MVP target is hundreds of nodes. Caps are higher so the schema is not the bottleneck. |
| Lockfile collisions | Parallel PRs listed above do not share a lockfile. |
| macOS-only behavior | `docs/MACOS_VERIFICATION.md`. Do not mark signing, Keychain, or native dialogs done from Linux. |
