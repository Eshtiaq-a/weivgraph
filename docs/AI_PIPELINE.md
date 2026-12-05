# AI Pipeline — WeivGraph

## Purpose

Optional AI features help users **structure and understand** graphs without becoming the product’s core dependency. Core editing works fully offline.

## Capabilities (planned)

| Capability | Input | Output |
|------------|-------|--------|
| Label suggest | Node neighborhood + props | Suggested label/kind |
| Link suggest | Selected nodes | Candidate edges with rationale |
| Cluster / tag | Subgraph | Group labels or kind tags |
| Summarize | Neighborhood or whole graph (bounded) | Short prose summary |
| Import assist | Raw text / notes | Draft nodes and edges for review |

## Pipeline stages

```
UI intent → context packer (Rust) → provider adapter → normalize → review UI → apply commands
```

1. **Context packer** — builds a bounded JSON context (selected ids, labels, props, hop-limited neighbors). Enforces size and PII redaction policies.
2. **Provider adapter** — local model and/or remote API. Timeouts and cancellation required.
3. **Normalize** — map model output into typed proposals (`ProposedNode`, `ProposedEdge`, `ProposedPatch`).
4. **Review UI** — user accepts/rejects; accepted items become normal graph commands (undoable).

## Trust and privacy

- Default: **no** automatic upload of full projects.
- User opts into provider and sees what context will be sent.
- API keys stored via secure storage (see `SECURITY.md`).
- Prefer local/on-device models when available for sensitive graphs.

## Failure modes

- Timeout / network error → actionable message; no partial silent apply.
- Malformed model output → discard with log; do not crash host.
- Oversized graph → refuse with “narrow selection” guidance.

## Testing

- Unit-test packer bounds and redaction.
- Fixture-based normalize tests; no live LLM calls in default CI.

## Non-goals

- Autonomously rewriting the graph in the background
- Training on user graphs without explicit consent
