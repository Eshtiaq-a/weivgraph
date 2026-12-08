# WeivGraph

**WeivGraph** is a local-first macOS visual knowledge management desktop application. Capture screenshots, paste video notes or scattered thoughts, drop PDFs, images, or Markdown files, and turn unstructured inputs into editable, interconnected visual knowledge across four synchronized projections: **Knowledge Graph**, **Mind Map**, **Tree Diagram**, and **Concept Cards**.

> **Agent / Developer Handoff:** See [`HANDOFF.md`](HANDOFF.md) for the complete architecture summary, file ownership map, implemented Tauri IPC commands, and test verification checklist.

## Stack

| Layer | Technology |
|---|---|
| Desktop Shell | Tauri 2 (`titleBarStyle: Overlay`, macOS vibrancy + Liquid Glass chrome, native menu bar) |
| Frontend | React 19 + TypeScript + Vite 6 |
| Styling | Tailwind CSS 4 + semantic tokens + Liquid Glass chrome (`src/app/liquid-glass.css`) + shadcn/Radix UI |
| Graph Domain & Views | Renderer-independent `KnowledgeGraph` (`src/domain/graph`) → XYFlow / React Flow + ELK.js |
| State & Validation | Zustand + Zod |
| Native Backend & Persistence | Rust + SQLite (`rusqlite` bundled, migrations in `src-tauri/migrations/0001_init.sql`) |
| AI Providers | **NVIDIA NIM** (primary) + **Google Gemini** (automatic fallback), keys in macOS Keychain |

## Key Capabilities

- **4 Synchronized Views:** Switch seamlessly between **Mind Map**, **Tree**, **Knowledge Graph**, and **Concept Cards** (`⌘1`–`⌘4`) over one canonical `KnowledgeGraph` without data loss.
- **Native macOS Input Surfaces:**
  - **Capture Screenshot:** Region (`⌘⇧2`) or Window (`⌘⌥2`) via native macOS `screencapture`, with Screen Recording permission guidance.
  - **Clipboard Paste (`⌘V`):** Paste a clipboard image (e.g. from `⌘⌃⇧4`) to import as an image source, or paste text to open Quick Note.
  - **Drag & Drop:** Drop PDF, PNG, JPG, WEBP, TXT, or Markdown files anywhere onto the window.
  - **Native File Picker (`⌘O`):** Multi-file macOS open dialog via `tauri-plugin-dialog`.
  - **Quick Note / Video Notes (`⌘⇧N`):** Write or paste notes while watching lectures or tutorials and generate a graph directly.
  - **Multi-Source Synthesis:** Select multiple imported PDFs, screenshots, and notes in the **Sources** inspector tab and synthesize them into one unified graph.
- **NVIDIA NIM + Google Gemini AI Pipeline:**
  - Separate API keys stored in **macOS Keychain** (never stored in SQLite, localStorage, or logs), configurable primary provider, automatic outage fallback, and live connection testing in **Settings (`⌘,`)**.
  - Automatic paragraph/page chunking for long PDFs and notes, multimodal vision analysis for screenshots/images, proposal merging & label deduplication, and `sourceIds` provenance.
  - **Reversible Proposal Review:** Preview proposed concepts, connections, and removals; choose **Accept All**, **Accept Selected**, or **Discard** — applied as a single undoable `GraphPatch`.
  - **Context-Aware AI Assist:** Expand concept, explain concept, summarize into node, explain relationship, find missing connections, improve structure, and simplify graph.
- **Local-First SQLite Persistence & Export:**
  - Multi-space project sidebar (create, rename, switch, delete) with debounced SQLite autosave and live save-status indicator.
  - High-resolution **SVG** and **PNG** export (full graph or selected nodes; light, dark, or transparent background) saved via the native macOS Save panel (`⌘E`).
  - Spotlight-style **Command Menu (`⌘K`)** for keyboard-driven navigation.

## Prerequisites (macOS)

- [Node.js](https://nodejs.org/) 22+ and `pnpm` 10 (`corepack enable`)
- [Rust](https://rustup.rs/) (`1.94`, pinned in `rust-toolchain.toml`)
- Xcode Command Line Tools

## Setup & Development

```bash
pnpm install

# Launch the native macOS desktop application
pnpm tauri:dev

# Frontend-only Vite dev server (falls back to in-memory sample fixture without SQLite/Keychain)
pnpm dev
```

## Quality Checks

```bash
# TypeScript + ESLint + Vitest + Vite production build
pnpm check

# Rust formatting, strict Clippy, and backend unit tests
cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

## Production Build & Install

```bash
pnpm tauri:build
```

Bundles are written under `src-tauri/target/release/bundle/`. For unsigned/ad-hoc signed DMG installation from [GitHub Releases](https://github.com/Eshtiaq-a/weivgraph/releases):

1. Open the `.dmg` and drag **WeivGraph** to **Applications**.
2. On first launch, right-click **WeivGraph** → **Open** (or allow in **System Settings → Privacy & Security → Open Anyway**).
3. If macOS Gatekeeper still quarantines the ad-hoc bundle:
   ```bash
   xattr -dr com.apple.quarantine /Applications/WeivGraph.app
   ```

## Documentation

- Engineering Handoff & Progress Log: [`HANDOFF.md`](HANDOFF.md)
- System & Domain Architecture: [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md), [`docs/DATA_MODEL.md`](docs/DATA_MODEL.md)
- IPC & AI Contracts: [`docs/API_CONTRACTS.md`](docs/API_CONTRACTS.md), [`docs/AI_PIPELINE.md`](docs/AI_PIPELINE.md)
- Database & Security: [`docs/DATABASE_SCHEMA.md`](docs/DATABASE_SCHEMA.md), [`docs/SECURITY.md`](docs/SECURITY.md)
- Roadmap & Release: [`docs/ROADMAP.md`](docs/ROADMAP.md), [`docs/RELEASE_PROCESS.md`](docs/RELEASE_PROCESS.md)
