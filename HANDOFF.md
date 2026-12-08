# WeivGraph — Multi-Agent Engineering Handoff & Progress Log

> **Keep this file updated after every phase commit** so any subsequent agent or developer can immediately resume without re-auditing the repository.

## 1. Repository Baseline & Context

- **Product:** WeivGraph — Local-first macOS visual knowledge management desktop app (Tauri 2 + React 19 + TypeScript + Tailwind 4 + XYFlow + ELK.js + Zustand + Zod + Rust + SQLite).
- **AI Providers:** **NVIDIA NIM** (primary, `https://integrate.api.nvidia.com/v1`) and **Google Gemini** (fallback, `gemini-2.5-flash`), both backed by macOS Keychain (`src-tauri/src/secrets/keychain.rs`) and never stored in SQLite or frontend storage.
- **Core Architectural Rule:** `src/domain/graph` is the canonical, renderer-independent `KnowledgeGraph` model (`nodes`, `edges`, `layouts`, `revision`). XYFlow and ELK are strictly view adapters (`src/lib/xyflow-adapter`, `src/lib/layout`).

## 2. Phase Status Board

| Phase | Scope | Status | Commit / Evidence |
|---|---|---|---|
| **P0** | Fix `rust-toolchain.toml` (`h[toolchain]` typo) + pin `pnpm@10.12.1` + `pnpm-workspace.yaml` | **VERIFIED** | `ed6b3ba` — 22 JS test files (108 tests) + 59 Rust tests green |
| **P1** | Shared contracts (`src/contracts/assist.ts`, updated `commands.ts`), typed IPC (`src/services/api.ts`), graph diff & proposal->patch converter (`src/domain/graph/{diff,proposal}.ts`), Zustand stores (`src/stores/{workspace,ai,ui}-store.ts`) | **VERIFIED** | 23 JS test files (110 tests) + `pnpm build` green |
| **P2 / P2b** | Native macOS window chrome (`titleBarStyle: Overlay`, vibrancy, traffic lights, menu bar) + Liquid Glass CSS layer + Left sidebar (projects, recent, search) + Settings modal (NIM + Gemini Keychain, models, fallback, theme) | **NOT STARTED** | Parallel Rust (`src-tauri/`) + Frontend UI |
| **P3** | Wire `GraphWorkspace` to `useWorkspaceStore` (SQLite persistence, debounced autosave status badge, mode persistence, search/filter, auto-layout) | **NOT STARTED** | Depends on P1 |
| **P4** | Native input surfaces: macOS Screenshot capture (`screencapture` region/window + ⌘⇧2 + Screen Recording permission dialog), Clipboard Paste (⌘V image & text), Full-window Drag & Drop, Native File Picker (⌘O via `tauri-plugin-dialog`), Quick Note / Video Note composer, Sources panel with thumbnails & multi-source generation | **NOT STARTED** | Rust commands + Frontend ingestion features |
| **P5 / P6** | AI Proposal Review & Apply modal (accept all / accept selected / discard -> single undoable `GraphPatch`), multi-chunk PDF/text generation (`ai_generate`), context-aware AI node/graph assist (`ai_assist`: expand, explain, summarize, explain relation, find relations, simplify, improve) | **NOT STARTED** | Rust `ai/{chunk,merge,assist}.rs` + Frontend `features/ai/` |
| **P7** | Native Save Dialog export (`export_save_image` PNG/SVG, full or selection) + Command Menu (⌘K) | **NOT STARTED** | Rust dialog + Frontend command palette & export dialog update |
| **P8** | End-to-end QA, test suites for new modules, updated `docs/ROADMAP.md` & `docs/ARCHITECTURE.md`, macOS bundle build check | **NOT STARTED** | Final gate |

## 3. Shared Contracts Added in P1 (Must Not Drift Between TS & Rust)

Defined in `src/contracts/assist.ts` and registered in `src/contracts/commands.ts` (`IMPLEMENTED_COMMANDS`) and `src/services/api.ts`:

1. `capture_screenshot` — `{ projectId, mode: "region" | "window" | "screen" }` -> `{ cancelled: boolean, result: IngestionResult | null }` (rejects with `code: "unauthorized"` if macOS Screen Recording permission is denied).
2. `source_import_bytes` — `{ projectId, fileName, dataBase64 }` -> `IngestionResult` (clipboard paste & browser File fallback).
3. `source_pick_and_import` — `{ projectId }` -> `IngestionResult[]` (native macOS file picker via `tauri-plugin-dialog`).
4. `source_preview` — `{ sourceId }` -> `{ sourceId, imageDataUrl, text, pageCount }`.
5. `export_save_image` — `{ suggestedName, format: "png" | "svg", dataBase64 }` -> `{ saved: boolean, path: string | null }`.
6. `ai_generate` — `{ projectId, text, sourceIds, focus }` -> `AiProposalOutcome` (chunks long PDFs/text, runs vision on image sources, merges & dedupes proposals, records run in `generation_runs`).
7. `ai_assist` — `{ projectId, action, nodeIds, edgeIds, instruction }` -> `AiAssistResult` (`expand_node`, `explain_node`, `explain_relation`, `find_relations`, `simplify`, `improve`, `summarize_node`).
8. Global Tauri event `"menu"` emitting `MenuAction` strings from native macOS menu bar items.

## 4. Verification Commands

Always run with `~/.local/bin` on `PATH` (where corepack installed `pnpm` 10.12.1):

```bash
export PATH="$HOME/.local/bin:$PATH"
pnpm typecheck && pnpm lint && pnpm test && pnpm build
(cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test)
```
