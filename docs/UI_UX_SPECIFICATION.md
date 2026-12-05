# UI / UX Specification — WeivGraph

## Design intent

WeivGraph should feel like a **native Mac canvas tool**: quiet chrome, immediate pointer response, and a graph that stays the hero of the window. Avoid dashboard clutter, card grids in the main view, and decorative overlays on the canvas.

## Window anatomy

```
┌─ traffic lights ──────────────────────────────────────────┐
│  [ project title ]                    [ search ] [ AI ]   │
├──────────┬───────────────────────────────────────┬────────┤
│ Optional │                                       │ Inspect│
│  nav /   │              CANVAS                   │  or    │
│  layers  │         (primary surface)             │ empty  │
│          │                                       │        │
├──────────┴───────────────────────────────────────┴────────┤
│  status: node/edge counts · zoom · layout mode            │
└───────────────────────────────────────────────────────────┘
```

- First-run / empty project: brand mark + short prompt (“Double-click to add a node”) — not a marketing landing page inside the app.
- Side panels collapse; canvas can go nearly full-bleed.

## Interactions

| Action | Behavior |
|--------|----------|
| Double-click empty canvas | Create node |
| Drag from node handle | Create edge |
| Click | Select |
| Shift/Cmd-click | Multi-select |
| Drag selection | Move |
| Scroll / pinch | Zoom |
| Space-drag / middle-drag | Pan |
| Delete / Backspace | Delete selection |
| Cmd+Z / Shift+Cmd+Z | Undo / redo |

## Visual language

- Typography: prefer distinctive UI fonts suitable for macOS; avoid generic Inter/Roboto stacks for branded empty states.
- Theme: light and dark following system appearance; define semantic CSS variables (`--bg`, `--canvas`, `--node-fill`, `--edge`, `--accent`, `--danger`).
- Nodes: readable labels at common zoom levels; LOD (hide labels when zoomed out).
- Edges: clear routing; selected path emphasized without glow spam.

## Inspector

- Shows properties for the current selection only.
- One purpose: edit data, not browse the whole graph.
- Bulk edit when multiple items share fields.

## Search

- Spotlight-like or toolbar search: jump to node by label/id.
- Results do not cover the canvas with opaque cards; highlight on-canvas.

## AI surfaces

- AI actions are explicit and opt-in (toolbar or selection context menu).
- Suggestions appear as reviewable diffs / ghost edges — never silent graph mutation.
- See `AI_PIPELINE.md`.

## Accessibility

- Keyboard reachable for primary commands.
- Sufficient contrast for labels on canvas backgrounds.
- Respect Reduce Motion where animations are decorative.

## Motion

- Use restrained motion for panel open/close and camera “fit to selection”.
- Do not animate every node continuously; layout transitions should be interruptible.
