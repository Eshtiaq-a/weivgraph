# AI Pipeline — weivgraph

## Normative contract

The executable schema is `src/contracts/ai.ts`. Limits are `LIMITS` in `src/domain/limits.ts`.

- Provider and model: `gemini` / `gemini-2.5-flash` (`DEFAULT_GEMINI_MODEL`). No other provider parses as `AnalyzeResult`.
- The model returns `AiGraphResponse` only. The host wraps it as `AnalyzeResult` and does not apply it until `ai_apply_proposal`.
- Extractors do not call Gemini. Image bytes are attached inside analyze. A ready image may have a null extract.
- Context above `maxAnalyzeContextChars` (100000) is refused. Proposals above 200 nodes or 400 edges are refused.
- `parseAiGraphResponse` is strict. Strip a markdown fence before parsing. Do not accept `position` or other React Flow fields.
- Default CI uses fixtures under `tests/fixtures/ai/`. No live Gemini call.

## Purpose

Turn **extracted source text** (and optional image signals) into a validated **`GraphProposal`** that the user can review and apply onto the canonical `KnowledgeGraph`.

AI is central to weivgraph’s value, but it is **not** the renderer and **not** the source of truth after apply.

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

Architecture uses a Rust `AiProvider` trait so HTTP details stay isolated. **v1 primary provider is Google Gemini.**

### Confirmed: Gemini for v1

- Implement `GeminiProvider` as the production adapter.
- Settings copy and docs refer to Gemini API keys.
- Keep the trait so a second provider could be added later without rewriting extract/validate/apply — **do not** build multi-provider UI in MVP unless requested.
- Model id (e.g. which Gemini variant) may be pinned in config; record the choice in Settings when implemented.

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
