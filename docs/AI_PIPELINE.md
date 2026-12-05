# AI Pipeline — MindFlow

## Purpose

Turn **extracted source text** (and optional image signals) into a validated **`GraphProposal`** that the user can review and apply onto the canonical `KnowledgeGraph`.

AI is central to MindFlow’s value, but it is **not** the renderer and **not** the source of truth after apply.

## Hard separations

```
[extract]  →  plain text / blocks     (no provider calls)
[ai]       →  GraphProposal           (provider calls in Rust only)
[graph]    →  apply / undo            (domain mutations)
[views]    →  React Flow / cards      (presentation only)
```

Violating these boundaries (e.g. calling the provider from React, or writing XYFlow nodes straight from the model JSON) is considered an architecture bug.

## End-to-end flow

```
Sources ready (extract_status = ready)
  → user triggers Analyze
  → Rust builds AnalyzeRequest (bounded context)
  → secrets::api_key from Keychain
  → provider adapter (HTTP)
  → raw JSON → Zod/serde validate → GraphProposal
  → optional UI review
  → graph::apply_proposal (UUID allocation, invariants)
  → persist + layout hint for current ViewMode
```

## Context packing

Include, within strict size limits:

- Project name / user-stated focus topic (if any)
- Selected source texts (or concatenated extracts with per-source caps)
- Optional existing graph summary (labels + relations) for incremental updates

Exclude by default:

- Full binary files
- API keys
- Unrelated OS paths

## Provider adapter

Architecture assumes a **provider-agnostic** Rust trait, e.g. `AiProvider::analyze(req) -> Result<RawModelOutput>`.

### Unresolved: primary provider for v1

Product input currently names **both**:

- Gemini API
- OpenAI API

**Decision required before AI implementation.** Until then:

- Implement the trait + DTO validation.
- Do not hard-code product copy to a single vendor in the UI beyond Settings.
- Recommended default for first implementation: pick **one** primary; keep the trait so the second can be added without rewriting the pipeline.

Credentials: always Keychain via `secrets` module — see `SECURITY.md`.

## Prompt contract

The model must return JSON matching the proposal schema (see `DATA_MODEL.md`):

- Temporary ids for new nodes/edges
- Labels, optional summaries, kinds
- Relations with endpoints referring to temp ids or existing UUIDs
- No React Flow fields (`position` optional only as soft layout hints, never required for validity)

## Validation (mandatory)

Before UI review or apply:

1. Parse JSON (reject markdown wrappers when possible; strip fenced blocks carefully).
2. Zod (frontend boundary) and/or serde+rules (Rust) schema check.
3. Graph invariants: endpoints resolve; no empty labels; node/edge caps per run.
4. On failure: surface error; **do not** partially apply.

## Review UX

- Default: show proposal summary (counts + list) and Accept / Accept selected / Discard.
- Accepted items become normal undoable graph commands.
- Rejected items are dropped (run may still be logged later).

## Capabilities by release

| Capability | MVP | Later |
|------------|-----|-------|
| Notes → graph proposal | Yes | |
| PDF text → graph | Yes | |
| Image → text/vision → graph | Yes (strategy TBD: vision API vs OCR) | |
| DOCX → graph | Stretch / P1 | |
| Incremental “update graph from new source” | Yes if feasible | Refine |
| Transcripts | | Yes |
| Local/on-device models | | Maybe |

## Failure modes

| Case | Behavior |
|------|----------|
| No API key | Block analyze; link to Settings |
| Network / timeout | Error toast; retry; no apply |
| Invalid JSON / schema | Error; log raw truncated payload to app log (not project) |
| Oversize sources | Refuse or auto-chunk with user notice — **decision TBD** |

## Testing

- Unit-test packer limits and proposal validation with fixtures.
- **No live provider calls in default CI**; use recorded fixtures under `tests/fixtures/ai/`.
- Do not ship mock providers as production defaults.

## Non-goals

- Autonomous background rewriting of the graph
- Sending the entire SQLite file to a vendor
- Training on user content without explicit consent
