# UI / UX Specification — weivgrapgh

## Design intent

weivgrapgh should feel like a **native Mac knowledge studio**: calm chrome, strong focus on the current visualization, and clear separation between **sources**, **AI structuring**, and **manual editing**.

Avoid dashboard clutter, marketing-style hero chrome inside the app, and card grids as the default home when a canvas view is active.

## Appearance

- **Light and dark** themes; follow system appearance by default with an in-app override.
- Semantic tokens via CSS variables / Tailwind theme (`background`, `foreground`, `muted`, `accent`, `destructive`, `canvas`, `node`, `edge`).
- Use **shadcn/ui** for dialogs, menus, forms, and inspector controls — not for the graph canvas itself.
- Prefer readable Mac-native density; respect safe areas under traffic lights when using custom title bars.

## Primary window layout

```
┌─ traffic lights ── weivgrapgh ── [project name] ─────────────┐
│ Sources │ Mode: Mind Map | Tree | Graph | Cards │ AI │ ··· │
├─────────┬─────────────────────────────────────────┬────────┤
│ Source  │                                         │ Inspect│
│ list /  │         ACTIVE VIEW SURFACE             │ or     │
│ notes   │                                         │ review │
│         │                                         │        │
├─────────┴─────────────────────────────────────────┴────────┤
│ status: sources · nodes/edges · AI state · zoom            │
└────────────────────────────────────────────────────────────┘
```

- **One job per region:** sources browse, view surface, inspector/review.
- Side panels collapse so the view can go nearly full-bleed.
- Empty project: product name + short instruction (“Add a note or drop a PDF”) — not a promotional landing page.

## Visualization modes

All four modes read the same `KnowledgeGraph`. Mode switch is a projection change, not a data reload from AI.

| Mode | Surface | Editing |
|------|---------|---------|
| Mind Map | Radial / organic canvas (XYFlow or specialized renderer) | Drag, edit labels, add/remove nodes & links |
| Hierarchical Tree | Tree / outline + optional ELK tree layout | Reparent, rename, expand/collapse |
| Connected Knowledge Graph | XYFlow free graph | Full relational editing |
| Concept Cards | Card list/grid of concepts | Edit card fields; show related links without requiring spatial layout |

**Manual edit is mandatory in every mode.** AI output is a starting point.

## Core flows

### 1. Capture → structure

1. User creates/opens a project.
2. Adds a note and/or drops PDF/image/DOCX into Sources.
3. Extraction runs (progress on the source row).
4. User triggers **Analyze** (explicit).
5. Review UI shows proposed nodes/edges (diff-style or ghost overlay).
6. User accepts all/selected → graph commits → layout runs for current mode.

### 2. Manual refine

- Double-click background / explicit “Add concept” to create nodes.
- Connect handles (graph modes) or reparent (tree/mind map).
- Inspector edits `label`, `summary`, `kind`, `relation`.
- Delete with confirmation when degree is high (optional soft confirm).

### 3. Mode switch

- Preserve selection by node id when the entity exists in the target projection.
- Re-run or apply cached ELK layout for that mode if positions missing.

## AI surfaces

- AI actions are **explicit** (toolbar / command).
- Never silently mutate the graph.
- Show errors for missing API key, network failure, or validation failure with a next step (“Add API key in Settings”).
- Settings: paste API key → stored via Rust into Keychain; UI only knows “configured / not configured”.

## Keyboard (Mac)

| Shortcut | Action |
|----------|--------|
| ⌘N | New project (or new note — finalize in implementation) |
| ⌘O / ⌘S | Open / Save |
| ⌘Z / ⇧⌘Z | Undo / Redo |
| ⌘1–⌘4 | Switch view modes |
| Delete | Delete selection |
| ⌘Enter | Analyze selection / project (confirm) |

Exact binding list may expand; keep a single shortcut registry.

## Motion

- Panel open/close and camera “fit selection”: short, interruptible.
- Layout transitions after AI apply: one coherent animation; honor Reduce Motion.

## Accessibility

- Controls (not canvas internals) meet contrast guidelines.
- Keyboard path for analyze, mode switch, undo, save.
- Canvas: visible focus for selected nodes.

## Out of scope for UI MVP

- Collaborative cursors
- Mobile layouts
- Heavy illustration / generative image backgrounds as product chrome
