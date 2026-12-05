# Product Requirements — weivgrapgh

**Product name:** weivgrapgh  
**GitHub repository:** `Eshtiaq-a/weivgraph` (repo slug differs slightly from product spelling)  
**Platform:** macOS first (Apple Silicon + Intel), desktop via Tauri 2  
**AI provider (v1):** Google Gemini API

## Vision

weivgrapgh is an **AI-powered visual knowledge management** application for macOS. It transforms unstructured information into structured, meaningful, **editable** visual knowledge.

Users feed weivgrapgh raw material. weivgrapgh extracts concepts, facts, and relationships, then presents them as visual structures the user can refine by hand.

## Problem

Notes, screenshots, PDFs, and documents stay trapped as linear text or opaque files. Existing tools either:

- leave extraction to the user (whiteboards, manual mind maps), or
- produce AI summaries that are not editable graph structures, or
- run primarily in the browser with weak local-first guarantees.

weivgrapgh bridges capture → AI structuring → native visual editing on the Mac, with data staying local by default.

## Inputs (sources)

| Priority | Source | v1 intent |
|----------|--------|-----------|
| P0 | Typed thoughts and notes | First-class |
| P0 | Screenshots and images | OCR / vision via AI pipeline |
| P0 | PDF documents | Text (+ optional page images) extraction |
| P1 | DOCX documents | Text extraction |
| Later | Video transcripts | Deferred; schema should not block |

## Core outputs — visualization modes

weivgrapgh must support **four** views over the same underlying `KnowledgeGraph`:

1. **Mind Map** — radial / organic concept expansion from a central topic
2. **Hierarchical Tree** — parent–child outline structure
3. **Connected Knowledge Graph** — free-form multi-relational graph
4. **Concept Cards** — card grid / stack focused on concepts and facts (less spatial wiring)

The user must be able to **manually edit** any generated structure (nodes, edges, labels, layout positions where applicable). AI never owns the graph after generation; it proposes, the user (or explicit accept flow) commits.

## Goals (MVP)

1. Create a local project, paste/type notes, run AI structuring, get an editable knowledge graph.
2. Switch among the four visualization modes without losing the canonical graph data.
3. Import PDF and images into a project; extract text/signals; analyze into graph proposals.
4. Persist projects locally (SQLite); reopen with fidelity.
5. Store AI credentials in **macOS Keychain**; never in frontend bundles or project files.
6. Dark and light appearance.

## Non-goals (MVP)

- Realtime multiplayer collaboration
- Cloud-hosted primary database
- iOS / iPad companion
- Training custom models on user data
- Full PDF layout fidelity / desktop publishing
- Video ingestion (transcripts only in a later release)

## Personas

| Persona | Job to be done |
|---------|----------------|
| Student / researcher | Turn papers and notes into a revisable concept map |
| Knowledge worker | Capture meeting notes and screenshots into linked concepts |
| Writer / strategist | Explore idea relationships before committing to prose |

## Success criteria (qualitative)

- A new user can go from blank project → notes → first mind map in under five minutes (with API key configured).
- Generated graphs are editable; undo works for AI apply and manual edits.
- Offline: open/edit/save existing projects without network; AI actions fail clearly when offline/unconfigured.
- No API keys visible in renderer process memory dumps via shipped frontend code (keys stay in Rust/Keychain path).

## Confirmed stack (product decisions)

| Concern | Choice |
|---------|--------|
| Shell | Tauri 2 |
| UI | React + TypeScript + Vite |
| Styling | Tailwind CSS + shadcn/ui |
| Graph rendering | React Flow / XYFlow |
| Layout | ELK.js |
| Client state | Zustand |
| Validation | Zod |
| DB | SQLite (via Rust) |
| Native | Rust |
| Secrets | macOS Keychain |
| AI provider | Google Gemini API |
| Tests | Vitest (+ e2e harness TBD) |
| Themes | Light + dark |
| Storage model | Local-first |
| VCS | GitHub |
| Product name | weivgrapgh |

## Resolved decisions

| Decision | Choice |
|----------|--------|
| Product name | **weivgrapgh** |
| AI provider (v1) | **Google Gemini API** (Keychain-backed; Rust-only HTTP) |

## Open product decisions

Documented in [ROADMAP.md](ROADMAP.md) § Unresolved decisions. Remaining MVP-affecting items:

- **GitHub repo rename:** keep `weivgraph` or rename to match `weivgrapgh`?
- **Project file format:** single-file vs directory package.
- **OCR strategy for images:** on-device vs Gemini vision.

## Related docs

- Architecture → `SYSTEM_ARCHITECTURE.md`
- Schema → `DATA_MODEL.md`
- UI → `UI_UX_SPECIFICATION.md`
- AI → `AI_PIPELINE.md`
- Security → `SECURITY.md`
- Delivery → `ROADMAP.md`, `RELEASE_PROCESS.md`
