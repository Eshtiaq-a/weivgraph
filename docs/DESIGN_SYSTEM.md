# WeivGraph Design System

## Purpose

This document describes the visual and interaction foundation for WeivGraph: a premium, minimal macOS knowledge workspace. The system prioritizes clarity, calm surfaces, and reusable primitives. It does **not** include the product dashboard, graph editor, Gemini, or SQLite.

## Identity

- Neutral paper/ink surfaces with a restrained **forest-teal** primary accent.
- No decorative AI gradients, glow stacks, or crowded card grids.
- Typography leans on SF Pro / system UI fonts for native Mac feel.
- Motion is short and interruptible; `prefers-reduced-motion` is honored.

## Tokens

Defined in `src/app/globals.css` as CSS variables, mapped into Tailwind via `@theme inline`.

| Category | Examples |
|----------|----------|
| Surfaces | `--background`, `--sidebar`, `--surface`, `--surface-secondary`, `--surface-elevated` |
| Text | `--foreground`, `--foreground-secondary`, `--muted-foreground` |
| Borders / focus | `--border`, `--border-strong`, `--ring` |
| Actions | `--primary`, `--secondary`, `--accent`, `--destructive` |
| Status | `--success`, `--warning`, `--info` |
| Shape | `--radius-sm|md|lg|xl` |
| Elevation | `--shadow-sm|md|lg` |
| Motion | `--motion-fast|normal|slow`, `--ease-standard` |

Utility classes: `.text-display`, `.text-page`, `.text-section`, `.text-body`, `.text-small`, `.text-label`, `.text-meta`, `.shadow-elevated`, `.transition-theme`.

## Themes

Preferences: **Light**, **Dark**, **System**.

- Storage key: `weivgraph.theme` in `localStorage`
- Boot script in `index.html` prevents FOUC
- Runtime: `ThemeProvider` + `useThemeStore` (`src/stores/theme-store.ts`)
- Toggle: `ThemeToggle`

## Components

Reusable UI lives under `src/components/ui/` (shadcn-style + Radix). Layout primitives live under `src/components/layout/`.

Review them interactively via the in-app **Design system showcase** (`src/features/design-system/design-system-showcase.tsx`), which is the current app root.

## Accessibility

- Visible `:focus-visible` rings using `--ring`
- Dialogs / menus / tooltips via Radix (focus trap, keyboard)
- Labels paired with controls; icon buttons require `aria-label`
- Reduced-motion media query disables nonessential transitions

## Review instructions

```bash
pnpm install
pnpm tauri:dev   # or pnpm dev for webview-only
```

1. Open the showcase.
2. Switch Light / Dark / System; restart the app and confirm persistence.
3. Tab through buttons, inputs, dialogs, menus.
4. Resize the window and drag the sample resizable panels.
5. Trigger a toast from **Show toast**.

## Out of scope (later prompts)

Dashboard, workspace creation, KnowledgeGraph / XYFlow, SQLite, Gemini.
