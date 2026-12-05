# Product Requirements — WeivGraph

## Vision

WeivGraph is a **macOS-native desktop app** for building and exploring graphs: knowledge maps, relationship networks, org charts, and similar node–edge structures. It prioritizes fluid canvas interaction, local-first storage, and optional AI assistance for structuring and explaining graphs.

## Problem

Existing graph tools are either heavy web apps (latency, browser chrome, weak offline), niche research tools (steep learning curve), or general whiteboards that treat graphs as drawings rather than data. Users who think in relationships need a fast native surface with a real graph model underneath.

## Goals (v1)

1. Create, edit, and navigate medium-sized graphs (up to ~10k nodes) smoothly on Apple Silicon Macs.
2. Persist projects locally with reliable save / open / recent files.
3. Import and export common formats (at minimum: JSON graph, GraphML or CSV nodes/edges).
4. Provide layout modes (force-directed, hierarchical, manual) with undo/redo.
5. Optional AI helpers: suggest labels, cluster nodes, summarize neighborhoods — offline or API-backed, user-controlled.

## Non-goals (v1)

- Multiplayer realtime collaboration
- Mobile / iOS companion
- Hosted cloud graph database as the default store
- Full business-intelligence dashboards

## Personas

| Persona | Need |
|---------|------|
| Knowledge worker | Map notes, people, and concepts; find paths and clusters |
| Analyst | Import tabular/network data; inspect structure; export results |
| Builder / researcher | Prototype graph UIs and algorithms on real local data |

## Core user journeys

1. **Blank project** → add nodes/edges on canvas → save `.weiv` project → reopen later.
2. **Import CSV/JSON** → auto-layout → filter / search → export.
3. **Select neighborhood** → ask AI for summary or suggested links → accept/reject edits.
4. **Large graph** → pan/zoom, minimap, lod labels → stay responsive.

## Success metrics (qualitative for early versions)

- Time-to-first-node under 30 seconds for a new user
- Open → edit → save round-trip feels instant for graphs under 1k nodes
- No unexplained data loss; crash recovery restores last autosave

## Platforms

- **Primary:** macOS 13+ (Apple Silicon and Intel)
- Later: evaluate Windows/Linux via Tauri only after Mac UX is solid

## Related docs

- Architecture: `SYSTEM_ARCHITECTURE.md`
- Data: `DATA_MODEL.md`
- UI: `UI_UX_SPECIFICATION.md`
- AI: `AI_PIPELINE.md`
- Security: `SECURITY.md`
- Roadmap: `ROADMAP.md`
