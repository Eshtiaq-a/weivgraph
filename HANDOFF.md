# WeivGraph — Multi-Agent Engineering Handoff & Master Status

> **For the next agent or engineer:** Read this file first. It records what existed before this session, everything built and verified across the frontend and Rust/Tauri backend, the exact file ownership map, IPC contracts, and how to test or extend the product.

---

## 1. Executive Summary

When this session began, the repository (~19.5k LoC from an unfinished Grok/Cursor build) had a solid domain graph engine, SQLite repositories, and Rust NIM/Gemini HTTP clients, **but the React application was completely disconnected from the backend** — `App.tsx` mounted a hardcoded 2-node `fixtureGraph` with no project management, no settings UI for API keys, no way for a user to input screenshots/files/notes, no AI proposal review/apply flow, no context-aware AI node actions, no native macOS window chrome, and two immediate build blockers (`h[toolchain]` typo in `rust-toolchain.toml` and missing `pnpm`).

All MVP gaps have now been designed, implemented, integrated, and verified.

---

## 2. Completed Work Breakdown

### Baseline & Tooling (P0)
- Fixed typo `h[toolchain]` → `[toolchain]` in [`rust-toolchain.toml`](rust-toolchain.toml) and aligned Rust toolchain to `1.94` across `rust-toolchain.toml`, [`.github/workflows/ci.yml`](.github/workflows/ci.yml), and [`.github/workflows/release.yml`](.github/workflows/release.yml) (required by `tauri-plugin-dialog` v2 transitive crates).
- Enabled `pnpm@10.12.1` via Corepack (`packageManager` in `package.json` + `pnpm-workspace.yaml` allowing `esbuild`).

### Shared Contracts, Typed IPC & Domain Utilities (P1)
- [`src/contracts/assist.ts`](src/contracts/assist.ts) & [`src/contracts/commands.ts`](src/contracts/commands.ts): Added strict Zod contracts for native inputs (`capture_screenshot`, `source_import_bytes`, `source_pick_and_import`, `source_preview`), native export (`export_save_image`), chunked multi-source generation (`ai_generate`), context-aware graph/node AI actions (`ai_assist`), and native macOS menu events (`MENU_ACTIONS`).
- [`src/services/api.ts`](src/services/api.ts): Typed, Zod-validated Tauri IPC client wrapping all commands and normalizing errors into `WeivGraphError`.
- [`src/domain/graph/diff.ts`](src/domain/graph/diff.ts): Computes minimal, invariant-safe `GraphPatchOp[]` diffs between persisted and in-memory `KnowledgeGraph` snapshots (ordering deletes, node creates/updates, hierarchy demotions, edge creates, and layouts).
- [`src/domain/graph/proposal.ts`](src/domain/graph/proposal.ts) (+ [`proposal.test.ts`](src/domain/graph/proposal.test.ts)): Converts an `AiGraphResponse` (or user-checked subset) into atomic `GraphPatchOp[]`, mapping `tmp_*` IDs to UUIDs, resolving existing node UUID refs, deduplicating edges, and demoting conflicting `parent_of` edges to `related_to` so single-parent acyclicity is never violated.
- Zustand stores:
  - [`src/stores/workspace-store.ts`](src/stores/workspace-store.ts): Project CRUD, last-opened project recovery, debounced SQLite autosave queue (`diffGraphOps` → `graph_apply_patch` in `LIMITS.maxPatchOps` batches), and source management. Gracefully falls back to in-memory `fixtureGraph` when `!isTauri()` (Vite browser preview & unit tests).
  - [`src/stores/ai-store.ts`](src/stores/ai-store.ts): NVIDIA NIM & Google Gemini Keychain credential status, provider/model settings, connection testing, `generateGraph`, `runAssist`, `pendingProposal`, and `explanation` state.
  - [`src/stores/ui-store.ts`](src/stores/ui-store.ts): Sidebar/inspector collapse state, active inspector tab (`details` | `sources` | `ai`), search filter, and modal open states.

### Native macOS Chrome, Liquid Glass, Shell, Settings & Command Menu (P2 / P2b / P7)
- [`src-tauri/tauri.conf.json`](src-tauri/tauri.conf.json) & [`src-tauri/Cargo.toml`](src-tauri/Cargo.toml): Enabled `macOSPrivateApi: true`, `titleBarStyle: "Overlay"`, `hiddenTitle: true`, `transparent: true`, and native macOS `NSVisualEffectView` `sidebar` vibrancy (`followsWindowActiveState`).
- [`src-tauri/src/menu.rs`](src-tauri/src/menu.rs): Full native macOS menu bar (**WeivGraph**, **File**, **Edit**, **View**, **Window**) emitting `"menu"` events to the webview while keeping native Cut/Copy/Paste/SelectAll predefined so text fields and `⌘V` clipboard paste work natively.
- [`src/app/liquid-glass.css`](src/app/liquid-glass.css): Layered Liquid Glass chrome classes (`.glass-toolbar`, `.glass-sidebar`, `.glass-inspector`, `.glass-pill`, `.glass-floating`, `.macos-titlebar-drag`, `.macos-traffic-inset`) applied strictly to chrome—never graph nodes—with `@media (prefers-reduced-transparency: reduce)` and `(prefers-contrast: more)` opaque fallbacks.
- [`src/features/shell/`](src/features/shell/): Collapsible left `ProjectSidebar` (traffic-light safe header, quick capture launchers, space search, inline rename, delete confirmation, AI provider readiness badge) and `NewProjectDialog`.
- [`src/features/settings/`](src/features/settings/): 3-tab macOS Preferences (`AI Providers` with NVIDIA NIM + Google Gemini Keychain cards, primary selector, automatic fallback toggle, live connection tests, editable base URL & text/vision model IDs; `Appearance` light/dark/system; `Privacy & Storage` local-first disclosure).
- [`src/features/command-menu/`](src/features/command-menu/): `⌘K` Spotlight Command Menu searching capture/import commands, view modes, layout/viewport controls, AI graph actions, live concept nodes (`onFocusNode`), and projects.

### User Input Surfaces, Ingestion & AI Review / Assist UI (P4 / P5 / P6)
- [`src/features/ingestion/quick-note-dialog.tsx`](src/features/ingestion/quick-note-dialog.tsx): Quick Note / Video Note composer (`⌘⇧N`) with auto-derived title, AI focus instruction, provenance toggle, **Save as Source Only**, and **Generate Knowledge Graph**.
- [`src/features/ingestion/sources-panel.tsx`](src/features/ingestion/sources-panel.tsx): Right-inspector **Sources** tab with Screenshot (`⌘⇧2` region / `⌘⌥2` window), Import (`⌘O`), and Note (`⌘⇧N`) buttons, lazy thumbnails & PDF page-count text previews (`source_preview`), per-source generate/delete, and multi-source checkbox selection for **Synthesize Selected (N) into Graph**.
- [`src/features/ingestion/drop-paste-layer.tsx`](src/features/ingestion/drop-paste-layer.tsx): Full-window native Tauri path drag-and-drop + HTML5 File bytes fallback + global `⌘V` paste handler (clipboard screenshot images → `source_import_bytes`; pasted text → prefilled `QuickNoteDialog`) + 1-click "Generate Graph" toast banner.
- [`src/features/ingestion/screen-permission-dialog.tsx`](src/features/ingestion/screen-permission-dialog.tsx): Step-by-step macOS Screen Recording permission helper when `screencapture` returns `unauthorized`.
- [`src/features/ai/proposal-review-dialog.tsx`](src/features/ai/proposal-review-dialog.tsx): Reversible AI review modal displaying provider/model badge, notes, warnings, per-node/edge/removal checkboxes (resolving both `tmp_*` and existing graph UUID labels), **Discard**, **Accept Selected**, and **Accept All**.
- [`src/features/ai/ai-inspector-panel.tsx`](src/features/ai/ai-inspector-panel.tsx): Contextual **AI Assist** inspector tab for selection actions (`expand_node`, `explain_node`, `summarize_node`, `explain_relation`) and whole-graph actions (`find_relations`, `improve`, `simplify`), plus 1-click **Save to Node Summary**.

### Rust / Tauri Native Backend Upgrades (P4 / P6 / P7)
- [`src-tauri/src/state.rs`](src-tauri/src/state.rs) & [`src-tauri/src/commands/`](src-tauri/src/commands/): Wrapped shared state in `Arc` (`AppState` is `Clone`) and converted blocking HTTP/dialog/process commands to `async fn` using `tauri::async_runtime::spawn_blocking` so AI calls and dialogs never block the macOS UI thread.
- [`src-tauri/src/commands/capture.rs`](src-tauri/src/commands/capture.rs): Implemented `capture_screenshot` (`/usr/sbin/screencapture` region `-i`, window `-iWo`, screen `-x` with mockable process runner and Screen Recording `unauthorized` detection) and `export_save_image` (native save dialog via `tauri-plugin-dialog`).
- [`src-tauri/src/commands/sources.rs`](src-tauri/src/commands/sources.rs): Added `source_import_bytes` (base64 + PDF/PNG/JPEG/WEBP/UTF-8 magic-byte verification), `source_pick_and_import` (native multi-file picker), and `source_preview` (image data URLs ≤4 MB + text snippets + PDF page count).
- [`src-tauri/src/ai/chunk.rs`](src-tauri/src/ai/chunk.rs), [`merge.rs`](src-tauri/src/ai/merge.rs), [`assist.rs`](src-tauri/src/ai/assist.rs), [`router.rs`](src-tauri/src/ai/router.rs), [`nim.rs`](src-tauri/src/ai/nim.rs), [`gemini.rs`](src-tauri/src/ai/gemini.rs):
  - Added plain-text completion (`complete_text` + `complete_text_with_fallback`) alongside structured JSON graph generation on both NIM and Gemini providers.
  - Implemented `ai_generate` (paragraph/page-aware text chunking up to 8 chunks, multimodal vision on image sources, cross-chunk node deduplication, `sourceIds` provenance tagging, hierarchy conflict demotion, and `generation_runs` audit logging).
  - Implemented `ai_assist` for all 7 node/edge/graph actions with live-graph sanitization (30% removal cap on `simplify`, duplicate/cycle prevention, unknown-UUID filtering).
- [`src-tauri/src/commands/boundary.rs`](src-tauri/src/commands/boundary.rs) & [`src-tauri/src/lib.rs`](src-tauri/src/lib.rs): Registered all 31 active commands, matching `IMPLEMENTED_COMMANDS` in TypeScript.

### Workspace & Export Integration + QA (P3 / P7 / P8)
- [`src/features/views/graph/graph-workspace.tsx`](src/features/views/graph/graph-workspace.tsx), [`graph-canvas.tsx`](src/features/views/graph/graph-canvas.tsx), [`graph-inspector.tsx`](src/features/views/graph/graph-inspector.tsx), [`editor-commands.ts`](src/features/views/graph/editor-commands.ts), [`export-dialog.tsx`](src/features/views/graph/export-dialog.tsx):
  - Connected the 4-view canvas editor to `useWorkspaceStore`, `useAiStore`, `useUiStore`, native `"menu"` events, global shortcuts, `focusNode`, empty-canvas onboarding actions, node `kind` editing, `Auto layout` (`⌘L`), and native Save Dialog image export.
- [`tests/integration/workspace-ipc.test.tsx`](tests/integration/workspace-ipc.test.tsx): End-to-end `<App />` ↔ Tauri IPC integration suite covering SQLite bootstrap, Quick Note → NIM `ai_generate` → `ProposalReviewDialog` → `graph_apply_patch` persistence → mode switching → single-step Undo, plus Screen Recording permission guidance.

### Independent Agent 08 Adversarial QA Audit & Native `.app` Release Hardening (P9 / P10)
An independent read-only QA & Security Auditor inspected every contract, persistence path, Tauri v2 ACL capability, and macOS release setting, identifying 12 runtime/polish issues plus a macOS release proc-macro strip bug — **all resolved and verified**:
1. **Cascading node removals in AI `Simplify` proposals (`CRITICAL-01`):** `proposalToPatchOps` ([`src/domain/graph/proposal.ts`](src/domain/graph/proposal.ts)) now emits explicit `delete_edge` and `delete_layout` ops before `delete_node`, making `simplify` removals succeed in frontend `GraphHistory` and round-trip cleanly through single-step Undo. `ProposalReviewDialog` also preserves `pendingProposal` if `onApplyProposal` returns `false`.
2. **High-DPI Retina PNG Export with Full Typography (`CRITICAL-02`):** `graphImageExportService` ([`src/features/views/graph/image-export.ts`](src/features/views/graph/image-export.ts)) rasterizes `renderGraphSvg(scene)` onto a `2×` HTML `<canvas>` in macOS WKWebView/browsers so exported PNGs include every node label, kind pill, summary, curved/orthogonal edge, and edge label (retaining `renderGraphPng` fallback for headless jsdom tests).
3. **Persisted AI Provider & Model Settings (`HIGH-03`):** Non-secret `AiSettings` (`primary`, `fallback`, NIM base URL, NIM/Gemini text & vision model IDs) now persist atomically to `<app_data_dir>/ai-settings.json` ([`src-tauri/src/commands/ai.rs`](src-tauri/src/commands/ai.rs), [`src-tauri/src/state.rs`](src-tauri/src/state.rs)) and reload on startup.
4. **macOS WKWebView Overlay Titlebar Dragging (`HIGH-04`):** Added `data-tauri-drag-region` to the unified toolbar and sidebar header plus `"core:window:allow-start-dragging"` in [`src-tauri/capabilities/default.json`](src-tauri/capabilities/default.json).
5. **macOS System Settings Opener Scope (`HIGH-05`):** Added scoped `opener:allow-open-url` (`x-apple.systempreferences:*`) in [`src-tauri/capabilities/default.json`](src-tauri/capabilities/default.json) so **Open System Settings** in `ScreenPermissionDialog` opens macOS Privacy & Security → Screen Recording.
6. **Vibrancy, Timeouts & Hygiene (`MEDIUM-01..05`, `LOW-06..07`, Release Strip):**
   - Toggled `html.macos-window-transparent` on native startup and restricted `bg-background` to the canvas column so macOS `NSVisualEffectView` vibrancy shines through `.glass-sidebar` and `.glass-inspector`.
   - Increased `UreqClient` timeout from 30s → 90s for 120B NIM text/vision models ([`src-tauri/src/ai/http.rs`](src-tauri/src/ai/http.rs)).
   - Prevented stale debounced patch flushes on project deletion, eliminated startup fixture flash in native mode, cleared import/proposal state on project switch, capped undo stacks at 100 entries, unlinked managed capture/import copies on `source_delete`, guarded `<4` char Keychain suffixes, stripped credential-shaped LLM `props` keys before `runs::insert`, and set `[profile.release] strip = "debuginfo"` + `[profile.release.build-override] strip = false` in [`src-tauri/Cargo.toml`](src-tauri/Cargo.toml) so macOS proc-macro `.dylib`s load cleanly during `tauri build`.

---

## 3. Registered Tauri Commands (31 Total)

Synced across [`src/contracts/commands.ts`](src/contracts/commands.ts), [`src/services/api.ts`](src/services/api.ts), [`src-tauri/src/commands/boundary.rs`](src-tauri/src/commands/boundary.rs), and [`src-tauri/src/lib.rs`](src-tauri/src/lib.rs):

- **App & Projects:** `get_app_info`, `project_create`, `project_list`, `project_open`, `project_rename`, `project_delete`, `project_set_default_view`
- **Graph Persistence:** `graph_get`, `graph_apply_patch`, `graph_undo`, `graph_redo`
- **Sources & Native Inputs:** `source_create_note`, `source_import`, `source_import_bytes`, `source_pick_and_import`, `capture_screenshot`, `source_list`, `source_preview`, `source_delete`
- **AI Credentials & Settings (NIM + Gemini):** `ai_credentials_status`, `ai_set_credential`, `ai_clear_credential`, `ai_test_connection`, `ai_test_nim_connection`, `ai_test_gemini_connection`, `ai_get_settings`, `ai_set_settings`
- **AI Generation & Assist:** `ai_analyze`, `ai_generate`, `ai_assist`
- **Export:** `export_save_image`

---

## 4. Verification Checklist & Commands

 Note: On this Mac, `pnpm` 10.12.1 was enabled via Corepack into `~/.local/bin/pnpm`. Include `~/.local/bin` on `PATH` when running shell commands:

```bash
export PATH="$HOME/.local/bin:$PATH"

# 1. Full frontend gate (tsc + eslint + vitest 29 suites / 132 tests + vite build)
pnpm check

# 2. Full Rust backend gate (rustfmt + clippy -D warnings + 74 unit tests)
cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test

# 3. Interactive native macOS manual verification (requires user GUI session)
pnpm tauri:dev
```

---

## 5. Known Notes & Next Steps for Future Agents

1. **Interactive macOS GUI Smoke Test:** Because Keychain prompts, `NSVisualEffectView` vibrancy, native file dialogs, and `/usr/sbin/screencapture` require an interactive macOS WindowServer session, run `pnpm tauri:dev` on macOS to visually verify traffic-light alignment, Screen Recording permission flow, and live NIM/Gemini API calls with real keys.
2. **NIM Model IDs:** Defaults are `nvidia/nemotron-3-super-120b-a12b` (text) and `nvidia/nemotron-3.5-super-vl-120b-a12b` (vision) as specified in `src/contracts/ai.ts`. Both can be customized at runtime in **Settings (`⌘,`) → AI Providers** without code changes.
3. **Git & Release Status (`v0.4.0`):**
   - `v0.3.0`: Added macOS menu bar tray icon (`src-tauri/src/tray.rs`), native clipboard paste (`clipboard_read_input`), Hardened Runtime entitlements (`src-tauri/entitlements.plist`), full Apple Notarization + Stapler + Gatekeeper verification in `.github/workflows/release.yml`, and [`docs/MACOS_SIGNING.md`](docs/MACOS_SIGNING.md).
   - `v0.4.0`: Added **Instant Local Offline Engine** (`src-tauri/src/ai/local.rs`) + **macOS Apple Vision OCR** (`src-tauri/src/extract/vision_ocr.rs`) as the default `engine_mode = "local"` in `ai_generate`, `ai_assist`, and `SettingsDialog`, keeping NVIDIA NIM + Google Gemini available as optional `Cloud AI` mode. Verified 134 frontend tests + 81 Rust tests.
   - `v0.4.1`: Upgraded Instant Local Mode to **`weivgraph-local-ml-v5`** (32-feature trained Logistic Regression classifier + Code-to-Concept Summarizer + pure-Rust NLP/clustering + layout-aware Vision OCR), upgraded PDF reader with native macOS **PDFKit + Vision OCR + Academic PDF Normalizer**, fixed click-drag/trackpad canvas panning with smooth zoom animations + interactive MiniMap, and added **Homebrew Cask (`Casks/weivgraph.rb`)** + SHA-256 verified macOS installer (`scripts/install-macos.sh`).
   - `v0.4.2`: Added curated **NVIDIA NIM & Google Gemini Model Picker** in Settings (`src/contracts/ai.ts`, `settings-dialog.tsx`) and fixed NVIDIA NIM generation (`nim.rs`, `repair.rs`: removed unsupported `guided_json`, auto-retry without `response_format` on 400/422, updated default NIM models to `meta/llama-3.3-70b-instruct` & `meta/llama-3.2-90b-vision-instruct`, stripped `<think>` blocks, enabled automatic Gemini fallback).
   - `v0.4.3`: Upgraded offline ML model to **`weivgraph-local-ml-v6`** (521 examples, 99.04% OOF accuracy, abbreviation deduplication, parent-detail absorption, 12-type relation cues, Final Quality-Control Pass), added full **Windows 10/11** backend parity (DPAPI, WinRT OCR, screen/clipboard capture, NSIS/MSI), fixed the Windows secrets unit test (`src-tauri/src/secrets/mod.rs`), and unified `.github/workflows/release.yml` so every `v*` tag builds both macOS Universal `.dmg` and Windows x64 `.exe`/`.msi` into ONE clean Release page with a Downloads table and platform install guides.
