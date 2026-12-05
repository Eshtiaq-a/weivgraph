# Roadmap — weivgrapgh

Incremental delivery. Do **not** implement the entire application in one step. Each phase should leave the app buildable and testable.

## Phase 0 — Documentation & repo foundation

- [x] Repository layout (`docs/`, `.cursor/rules/`, `src/`, `src-tauri/`, `tests/`)
- [x] Product and architecture documentation aligned to weivgrapgh
- [x] Product name locked: **weivgrapgh**; AI provider locked: **Gemini**
- [ ] Resolve remaining open decisions (below)

## Phase 1 — Application shell

- [ ] Tauri 2 + Vite + React + TypeScript bootstrap
- [ ] Tailwind + shadcn/ui baseline; light/dark theme toggle
- [ ] Native macOS window/menu stub
- [ ] Empty shell smoke test

## Phase 2 — Canonical graph + one view

- [ ] `KnowledgeGraph` types + Zod schemas
- [ ] SQLite persistence (projects, nodes, edges, layouts)
- [ ] Manual create/edit/delete via **Connected Knowledge Graph** (XYFlow adapter)
- [ ] Undo/redo for domain patches
- [ ] ELK layout for graph mode

## Phase 3 — Remaining views

- [ ] Mind Map projection + layout
- [ ] Hierarchical Tree projection + layout
- [ ] Concept Cards projection
- [ ] Mode switch preserving selection / identity

## Phase 4 — Sources & extraction

- [ ] Notes source
- [ ] PDF text extraction (Rust)
- [ ] Image ingest (+ OCR/vision decision)
- [ ] DOCX extraction
- [ ] Extract status UX

## Phase 5 — AI analyze pipeline

- [ ] Keychain secret storage (Gemini API key)
- [ ] `GeminiProvider` adapter (+ `AiProvider` trait)
- [ ] Context packer + proposal validation
- [ ] Review UI + apply_proposal
- [ ] Fixture-based tests (no live Gemini calls in CI)

## Phase 6 — Polish & release

- [ ] Autosave / crash recovery
- [ ] Settings, shortcuts, empty states
- [ ] Signed notarized macOS build
- [ ] CHANGELOG + tag release

---

## Resolved decisions

| ID | Topic | Choice |
|----|-------|--------|
| D1 | AI provider for v1 | **Google Gemini API** |
| D2a | Product name | **weivgrapgh** |

## Unresolved decisions (need developer input)

| ID | Topic | Options / notes | Blocks |
|----|-------|-----------------|--------|
| D2b | **GitHub repo rename** | Keep `weivgraph` or rename to `weivgrapgh`? | Branding only |
| D3 | **Project package format** | Single file (sqlite zip) vs folder (`.weivgrapgh/`) | Phase 2 persistence UX |
| D4 | **Image understanding** | Gemini vision vs local OCR then Gemini text | Phase 4–5 |
| D5 | **E2E harness** | Playwright vs Tauri driver / other | CI for UI |
| D6 | **Oversized source policy** | Hard refuse vs chunked analyze | Phase 5 |
| D7 | **License** | TBD | Distribution |
| D8 | **Default hierarchy relation** | Which edge type defines Tree/Mind Map parent links (`parent_of`?) | Phase 3 |
| D9 | **Gemini model id** | Which Gemini model to pin for analyze (and vision if used) | Phase 5 |

## Notes on earlier contradictions

1. **Provider clash (resolved):** Brief had named both Gemini and OpenAI; **Gemini is now the v1 provider.**
2. **Naming (resolved for product):** Product is **weivgrapgh**. GitHub repo slug `weivgraph` may stay or be renamed (D2b).
3. **Scope:** Docs follow the AI-structuring-of-unstructured-inputs product loop (not a generic graph editor with optional AI).

## Technical risks

| Risk | Impact | Mitigation |
|------|--------|------------|
| PDF/DOCX extraction quality variance | Bad AI context | Isolate extractors; show extract preview before Analyze |
| Model returns invalid / partial JSON | Broken apply | Strict validation; fixtures; refuse partial apply |
| Coupling to XYFlow | Unmaintainable views | Adapter layer + lint/review against importing XYFlow in domain modules |
| Key leakage via logs or error payloads | Security | Scrub secrets; never echo Authorization headers |
| ELK + React Flow performance | Jank on large graphs | Cap MVP sizes; workers; incremental layout |
| Scope creep across four views + four source types + AI | Slippage | Follow phases; one view before all sources |

## Recommended sequence reminder

Shell → canonical graph + one editable view → other views → extraction → AI → release polish.
