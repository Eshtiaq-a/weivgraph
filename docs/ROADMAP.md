# Roadmap — WeivGraph

All core MVP phases (Phases 0 through 10) are implemented and verified by automated TypeScript, React, integration, and Rust test suites.

## Completed Phases

- [x] **Phase 0 — Shared Contracts**: Zod domain schemas (`src/domain/*`), IPC command catalog (`src/contracts/commands.ts`, `src/contracts/assist.ts`), `AppError` across Rust & TypeScript, SQLite migration `0001_init.sql`.
- [x] **Phase 1 — Application Shell & Native macOS Chrome**: Tauri 2 + React 19 + Vite 6 + Tailwind 4, light/dark/system theme, macOS overlay titlebar (`titleBarStyle: Overlay`, native sidebar vibrancy, Liquid Glass chrome layer with `prefers-reduced-transparency` / `prefers-contrast` solid fallbacks), native macOS menu bar (`src-tauri/src/menu.rs`).
- [x] **Phase 2 — Renderer-Independent Graph Domain**: `KnowledgeGraph` (`nodes`, `edges`, `layouts`, `revision`), `applyPatch`, `GraphHistory` undo/redo, search/filter, `diffGraphOps`, `proposalToPatchOps`, single-parent acyclic `parent_of` invariants.
- [x] **Phase 3 — SQLite Persistence & Project Commands**: Bundled `rusqlite` repositories (`projects`, `nodes`, `edges`, `layouts`, `sources`, `extracts`, `generation_runs`, `settings`), transactional `graph_apply_patch`, frontend `useWorkspaceStore` debounced autosave with live status indicator.
- [x] **Phase 4 & 5 — Four Visualization Modes & ELK Layouts**: Renderer-independent `xyflow-adapter` + `elkjs` layouts for **Knowledge Graph**, **Mind Map**, **Tree Diagram**, and **Concept Cards**, preserving underlying domain data across mode switches.
- [x] **Phase 6 — Native macOS Input & Ingestion Pipeline**:
  - Region (`⌘⇧2`) & Window (`⌘⌥2`) screenshot capture via `/usr/sbin/screencapture` + Screen Recording permission dialog.
  - Global clipboard paste (`⌘V`) for images and text.
  - Full-window drag-and-drop (native Tauri paths + HTML5 File bytes fallback).
  - Native macOS file picker (`⌘O`, `tauri-plugin-dialog`) for PDF, PNG, JPG/JPEG, WEBP, TXT, and Markdown.
  - Quick Note / Video Note composer (`⌘⇧N`) and Sources inspector panel with image thumbnails, PDF page-aware text previews, and multi-source synthesis.
- [x] **Phase 7 — NVIDIA NIM + Google Gemini AI Pipeline**:
  - Dual-provider router (`NimProvider` primary + `GeminiProvider` fallback, user-configurable in Settings) with separate macOS Keychain slots and key redaction.
  - Multi-chunk PDF/text extraction & multimodal vision analysis (`ai_generate`) with label deduplication, hierarchy conflict demotion, and `sourceIds` provenance.
  - Reversible **Proposal Review Dialog** (Accept All, Accept Selected, Discard) applying changes as a single undoable `GraphPatch`.
  - Context-aware **AI Assist** (`ai_assist`): expand concept, explain concept, summarize into node, explain connection, find missing connections, improve structure, simplify graph.
- [x] **Phase 8 — Interactive Editing & Command Menu**: Node/edge creation, rename, description, node kind, relation kind, multi-select, delete confirmation, auto-layout (`⌘L`), filter concepts, and `⌘K` Spotlight Command Menu.
- [x] **Phase 9 — Native PNG & SVG Export**: High-resolution PNG and SVG export (full graph or selected nodes; light, dark, or transparent background; configurable padding) saved via the native macOS Save dialog (`export_save_image`, `⌘E`).
- [x] **Phase 10 — QA & macOS Release Workflow**: 29 Vitest suites (132 tests including full Tauri IPC integration tests), 74 Rust unit tests, strict `clippy -D warnings`, and universal macOS DMG GitHub Release workflow (`.github/workflows/release.yml`).

## Future Backlog (Post-MVP)

- Optional DOCX / EPUB / audio transcript extractors (`RESERVED_SOURCE_KINDS` already reserved in schema).
- Optional Apple Developer ID notarization secrets in GitHub repository settings (workflow already supports automatic switch from ad-hoc signing when secrets are present).
- Optional portable `.weivgraph` single-file project export/import archive.
