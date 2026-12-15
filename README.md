<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="WeivGraph App Icon" width="112" height="112" />

# WeivGraph

**Turn unstructured screenshots, PDFs, lecture notes, and scattered thoughts into structured, editable visual knowledge.**

*A local-first native desktop workspace for **macOS & Windows** crafted with Tauri 2, Rust, SQLite, Liquid Glass chrome, an **Instant Local Offline ML Engine + Built-In OS OCR** (zero API keys required), and optional Cloud AI (NVIDIA NIM + Google Gemini).*

[![CI](https://github.com/Eshtiaq-a/weivgraph/actions/workflows/ci.yml/badge.svg)](https://github.com/Eshtiaq-a/weivgraph/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Eshtiaq-a/weivgraph?include_prereleases&label=Latest%20Release)](https://github.com/Eshtiaq-a/weivgraph/releases/latest)
[![Platform](https://img.shields.io/badge/platform-macOS%2013%2B%20%7C%20Windows%2010%2F11-111111)](https://github.com/Eshtiaq-a/weivgraph/releases/latest)
[![Tauri 2](https://img.shields.io/badge/Tauri-2.x-24C8DB?logo=tauri&logoColor=white)](https://v2.tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-1.94-000000?logo=rust)](src-tauri/Cargo.toml)
[![React 19](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)](package.json)

[**Download Latest (macOS & Windows)**](https://github.com/Eshtiaq-a/weivgraph/releases/latest) · [**Architecture**](docs/ARCHITECTURE.md) · [**AI Pipeline**](docs/AI_PIPELINE.md) · [**Security Model**](docs/SECURITY.md) · [**Changelog**](CHANGELOG.md)

</div>

---

## Why WeivGraph?

People consume dense information every day—pausing educational videos, screenshotting lecture slides, reading multi-page PDFs, and jotting down raw ideas—yet organizing that understanding visually still requires tedious manual diagramming.

**WeivGraph closes the gap between consuming information and seeing how concepts connect:**

```text
INPUT  ──▶  EXTRACTION  ──▶  AI STRUCTURING  ──▶  4 LIVE VIEWS  ──▶  EDITING  ──▶  RETINA EXPORT
```

Instead of returning another wall of chat text, WeivGraph extracts concepts, hierarchies, and typed relationships into a **renderer-independent knowledge graph** stored locally on your Mac in SQLite—projected live as a **Knowledge Graph**, **Mind Map**, **Tree Diagram**, or **Concept Cards**.

---

## Highlights

### 1. Four Synchronized Views, One Canonical Graph
Switch instantaneously (`⌘1`–`⌘4`) without ever losing data, node descriptions, or relationships:
- **Mind Map (`⌘1`)** — Radial ELK layout expanding outward from core ideas into primary and secondary branches.
- **Tree Diagram (`⌘2`)** — Clean top-down parent–child hierarchy governed by single-parent acyclic `parent_of` invariants.
- **Knowledge Graph (`⌘3`)** — Free-form directed & cross-branch semantic network (`parent_of`, `related_to`, `supports`, `contradicts`, `example_of`, `derived_from`).
- **Concept Cards (`⌘4`)** — Structured visual study cards displaying summaries, node types, and incoming/outgoing links.

### 2. Zero-Friction Native macOS Input Surfaces
Feed WeivGraph the way you naturally work on a Mac:
- **Always-Accessible Top Menu Bar Icon** — WeivGraph sits right in your macOS menu bar (next to Wi-Fi, Battery, and Control Center) with a monochrome template icon. Click it from any app to **Open WeivGraph**, **Paste from Clipboard** (images or text), **Capture Screen Region**, or open a **Quick Note**—and closing the window hides WeivGraph to the menu bar for instant recall.
- **Region & Window Screenshot Capture (`⌘⇧2` / `⌘⌥2`)** — Invokes macOS native interactive crosshairs (`screencapture`), imports the image into your space, and offers one-click vision graph generation (with guided Screen Recording permission recovery).
- **Clipboard Paste (`⌘V`)** — Press `⌘⌃⇧4` anywhere on macOS, switch to WeivGraph, and press `⌘V` to ingest clipboard screenshots directly—or paste text/transcripts straight into a prefilled Quick Note.
- **Full-Window Drag & Drop + Native Picker (`⌘O`)** — Drop **PDF**, **PNG**, **JPG**, **WebP**, **Markdown (`.md`)**, or **Text (`.txt`)** files anywhere on the canvas. Every file is magic-byte verified and checksummed in Rust.
- **Quick Note / Video Companion (`⌘⇧N`)** — Type or paste what you just understood from a lecture or tutorial and turn it into a structured graph with an optional focus prompt.
- **Multi-Source Synthesis** — Check multiple PDFs, screenshots, and notes in the **Sources** inspector tab and synthesize them into a single unified knowledge graph with `sourceIds` provenance tracking.

### 3. Instant Local Engine (Default — Zero API Keys) + Optional Cloud AI
- **Instant Local Mode (Default, Offline, < 0.3s)** — Works immediately on first launch with **zero API keys, zero network latency, and zero rate limits**. Our native Rust structural parser extracts hierarchies, definitions, prose relation cues, and cross-concept links from Notes, Markdown, and PDFs, while **on-device Apple Vision OCR** (`VNRecognizeTextRequest`) reads screenshots and lecture slides in ~0.2s. All 7 inspector assist actions (*Expand*, *Explain*, *Summarize*, *Find Missing Connections*, *Improve*, *Simplify*) work offline too.
- **Optional Cloud AI (NVIDIA NIM + Google Gemini)** — Switch to **Cloud AI** anytime in **Settings (`⌘,`) → AI Providers** to run **NVIDIA NIM** (`meta/llama-3.3-70b-instruct` for text and `meta/llama-3.2-90b-vision-instruct` for vision) as primary and **Google Gemini** (`gemini-2.5-flash`) as automatic outage fallback, with long-document chunking, multimodal vision, and JSON repair.
- **Human-in-the-Loop Proposal Review** — Neither the local engine nor Cloud AI ever silently overwrites your work. Every generation opens a **Proposal Review** sheet where you can inspect nodes, edges, provenance tags, and warnings, then **Accept All**, **Accept Selected**, or **Discard** as **one atomic undoable step (`⌘Z`)**.

### 4. Native macOS Craftsmanship & Liquid Glass
- **Unified Overlay Chrome** — Inset macOS traffic lights, native `NSVisualEffectView` sidebar vibrancy, and a disciplined **Liquid Glass** chrome layer (`src/app/liquid-glass.css`) restricted strictly to toolbars, sidebars, and floating islands so canvas typography stays razor-sharp.
- **Accessibility First** — Automatically falls back to high-contrast opaque surfaces when macOS *Reduce Transparency* or *Increase Contrast* is enabled, and respects *Reduce Motion*.
- **Keyboard-Driven Flow** — Full native macOS menu bar (**WeivGraph · File · Edit · View · Window**) plus a Spotlight-style **Command Menu (`⌘K`)** to jump to any concept, space, view mode, or AI action.

### 5. 100% Local-First Privacy & High-DPI Deliverables
- **Zero Cloud Lock-In** — No account, no telemetry, no cloud database. Workspaces live locally in SQLite; API keys live exclusively in **macOS Keychain** (`security-framework`) and never touch SQLite, `localStorage`, or logs.
- **Publication-Ready Export (`⌘E`)** — Export the full graph or selected concepts as **`2×` Retina PNG** or **vector SVG** with **Light**, **Dark**, or **Transparent** backgrounds via the native macOS Save panel.

---

## System Architecture

WeivGraph enforces a strict boundary: **the `KnowledgeGraph` domain model has zero dependency on React, XYFlow, ELK, or Tauri.**

```mermaid
flowchart TB
  subgraph macOS["macOS Native App (WeivGraph.app)"]
    subgraph UI["React 19 + TypeScript + Liquid Glass UI"]
      Shell["Project Sidebar · Unified Glass Toolbar · Command Menu (⌘K)"]
      Canvas["4 Projections (XYFlow Adapter + ELK.js Layout Engine)"]
      Inspector["Contextual Inspector · Sources Panel · AI Assist · Proposal Review"]
    end

    subgraph Domain["Pure KnowledgeGraph Domain & Stores (Zod + Zustand)"]
      GraphDomain["KnowledgeGraph · GraphPatch · 100-Step Undo/Redo · Diff & Proposal Builder"]
      IPCClient["Typed IPC Bridge (src/services/api.ts — Strict Zod Validation)"]
    end

    subgraph Host["Rust Native Host (Tauri 2 Async Commands)"]
      Ingestion["Ingestion & Extraction (screencapture · lopdf · UTF-8/MD · Magic-Byte Guard)"]
      AIRouter["AI Router (Chunker · NIM + Gemini Fallback · 1-Pass JSON Repair · Sanitizer)"]
      Storage["Bundled SQLite (Transactional Graph Persist · Sources · Generation Runs)"]
      Keychain["macOS Keychain (security-framework — NIM & Gemini Secrets)"]
    end
  end

  Shell --> GraphDomain
  Canvas <--> GraphDomain
  Inspector --> GraphDomain
  GraphDomain --> IPCClient
  IPCClient <==>|"Validated JSON IPC"| Ingestion
  IPCClient <==>|"Validated JSON IPC"| AIRouter
  IPCClient <==>|"Transactional Patches"| Storage
  AIRouter --> Keychain
  Ingestion --> Storage
```

---

## Installation (macOS)

WeivGraph ships as a **Universal macOS Disk Image (`.dmg`)** supporting both **Apple Silicon (`arm64`)** and **Intel (`x86_64`)** Macs running **macOS 13 Ventura or newer**.

### Recommended (Zero Gatekeeper Warning — SHA-256 Verified)

**Option A — Homebrew Cask:**
```bash
brew tap Eshtiaq-a/weivgraph https://github.com/Eshtiaq-a/weivgraph.git
brew install --cask --no-quarantine weivgraph
```

**Option B — Verified 1-Line Installer** (downloads the DMG from GitHub Releases, verifies `.sha256`, installs to `/Applications`, and clears quarantine):
```bash
curl -fsSL https://raw.githubusercontent.com/Eshtiaq-a/weivgraph/main/scripts/install-macos.sh | bash
```

### Manual `.dmg` Download
1. Download **`WeivGraph_<version>_universal.dmg`** from [**GitHub Releases**](https://github.com/Eshtiaq-a/weivgraph/releases/latest) (built directly from public source code by GitHub Actions with published `.sha256` checksums).
2. Open the `.dmg` and drag **WeivGraph.app** into **Applications**.
3. Because community builds are ad-hoc signed (`codesign -s -`) without a paid \$99/yr Apple Developer notarization certificate, clear quarantine once in Terminal:
   ```bash
   xattr -dr com.apple.quarantine /Applications/WeivGraph.app
   ```
   *(Maintainers: Hardened Runtime entitlements and automated `xcrun notarytool` + `xcrun stapler` verification are already wired into CI — see [`docs/MACOS_SIGNING.md`](docs/MACOS_SIGNING.md).)*

### Updating an Existing Installation (macOS)

All user data is stored **outside** the application bundle:
- **Projects, Graphs & Imported Files:** `~/Library/Application Support/com.weivgraph.app/`
- **NVIDIA NIM & Google Gemini API Keys:** macOS System Keychain (`weivgraph`)

To update from an older version without losing any work:
1. Inside WeivGraph, open **Settings (`⌘,`) → Privacy & Storage → Check for Updates…** (or visit [**Releases**](https://github.com/Eshtiaq-a/weivgraph/releases/latest)).
2. Quit WeivGraph (`⌘Q`), mount the new `.dmg`, drag **WeivGraph.app** into **Applications**, and click **Replace**.
3. If macOS quarantines the new download, run `xattr -dr com.apple.quarantine /Applications/WeivGraph.app` once and relaunch. Your projects, graphs, settings, and Keychain API keys load automatically.

---

## Installation (Windows 10 / 11)

WeivGraph ships native **Windows x64** installers (**`.exe` NSIS Setup** and **`.msi` Windows Installer**) with full feature parity: Instant Local ML Engine, built-in Windows 10/11 WinRT OCR, screen & clipboard capture, system tray quick-actions, and Windows DPAPI credential encryption.

1. Download **`WeivGraph_<version>_x64-setup.exe`** (recommended) or **`WeivGraph_<version>_x64_en-US.msi`** from [**GitHub Releases**](https://github.com/Eshtiaq-a/weivgraph/releases/latest) (each installer includes a matching `.sha256` checksum).
2. Double-click the installer to install WeivGraph (Microsoft WebView2 Runtime is installed automatically if not already present).
3. Because community builds are unsigned open-source builds, Windows SmartScreen may show **"Windows protected your PC"** — click **More info → Run anyway**.
4. Launch **WeivGraph** from the Start Menu. Your projects and graphs live in `%APPDATA%\com.weivgraph.app\` and survive updates automatically; optional NVIDIA NIM & Google Gemini keys are encrypted per-user with **Windows DPAPI**.

---

## Configuring AI Providers

Open **Settings (`⌘,`) → AI Providers** to add one or both API keys (stored directly in macOS Keychain):

| Provider | Role (Configurable) | Default Text Model | Default Vision Model | Where to Get a Key |
|---|---|---|---|---|
| **NVIDIA NIM** | Primary (Default) | `meta/llama-3.3-70b-instruct` | `meta/llama-3.2-90b-vision-instruct` | [build.nvidia.com](https://build.nvidia.com/) |
| **Google Gemini** | Automatic Fallback | `gemini-2.5-flash` | `gemini-2.5-flash` | [aistudio.google.com](https://aistudio.google.com/) |

> **Tip:** You only need **one** key configured to use WeivGraph. If you only have a Google Gemini key (or only an NVIDIA NIM key), paste it, click **Test Connection**, and WeivGraph routes automatically—or set it as your **Primary Provider**. All model IDs and the NIM Base URL are editable in Settings.

---

## Keyboard Shortcuts

| Action | Shortcut |
|---|---|
| Open Spotlight Command Menu | `⌘K` |
| Capture Screen Region → Image Source | `⌘⇧2` |
| Capture Application Window → Image Source | `⌘⌥2` |
| Quick Note / Video Notes Composer | `⌘⇧N` |
| Import PDF, Image, or Markdown Files | `⌘O` |
| Paste Clipboard Screenshot or Text | `⌘V` |
| New Knowledge Space | `⌘N` |
| Switch View: Mind Map · Tree · Knowledge Graph · Concept Cards | `⌘1` · `⌘2` · `⌘3` · `⌘4` |
| Recompute Automatic ELK Layout | `⌘L` |
| Fit Graph to Viewport / Zoom In / Zoom Out | `⌘0` · `⌘=` · `⌘-` |
| Undo / Redo Graph Edit | `⌘Z` · `⌘⇧Z` |
| Delete Selected Concepts or Links (with confirmation) | `⌫` / `Delete` |
| Export High-DPI PNG or Vector SVG | `⌘E` |
| Toggle Left Spaces Sidebar / Right Inspector | `⌘⌥S` · `⌘⌥I` |
| Open Preferences & AI Keychain Settings | `⌘,` |

---

## Tech Stack

| Layer | Technology |
|---|---|
| **Desktop Runtime** | [Tauri 2](https://v2.tauri.app/) (Rust host, WKWebView, macOS vibrancy & native menus) |
| **Frontend** | React 19, TypeScript 5.8 (strict), Vite 6 |
| **UI & Styling** | Tailwind CSS 4, semantic design tokens, Liquid Glass chrome, Radix UI / shadcn primitives |
| **Graph Visualization** | `@xyflow/react` 13 + `elkjs` 0.12 (radial, layered, `mrtree`, and card projections) |
| **State & Schemas** | Zustand 5 + Zod 3 at every IPC and AI boundary |
| **Database & Extraction** | Bundled SQLite (`rusqlite`), `lopdf`, `sha2`, `ureq` TLS |
| **Credentials** | macOS Keychain via `security-framework` |
| **Testing & Quality** | Vitest 3, Testing Library, Cargo test, Clippy (`-D warnings`), ESLint 9, Prettier |

---

## Building from Source

### Prerequisites

- **macOS 13+** with Xcode Command Line Tools (`xcode-select --install`)
- **Node.js 22+** and **pnpm 10** (`corepack enable`)
- **Rust 1.94** via [`rustup`](https://rustup.rs/) (automatically selected by [`rust-toolchain.toml`](rust-toolchain.toml))

### Quickstart

```bash
# 1. Clone and install dependencies
git clone https://github.com/Eshtiaq-a/weivgraph.git
cd weivgraph
pnpm install

# 2. Run the native macOS desktop app with hot-reload
pnpm tauri:dev

# 3. Build an optimized release macOS .app / .dmg bundle
pnpm tauri:build
```

### Running the Test & Quality Suite

```bash
# Frontend: TypeScript strict check + ESLint + 29 Vitest suites (133 tests) + Vite production build
pnpm check

# Native Rust Host: rustfmt + strict Clippy (-D warnings) + 75 backend unit tests
cd src-tauri
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

---

## Repository Structure

```text
weivgraph/
├── docs/                       # Product spec, architecture, IPC contracts, DB schema, security
├── src/
│   ├── app/                    # Root providers, error boundary, design tokens & liquid-glass.css
│   ├── components/             # Shared Radix/shadcn UI primitives, theme toggle, shell primitives
│   ├── contracts/              # Shared Zod wire schemas (commands, AI proposals, assist, errors)
│   ├── domain/                 # Pure KnowledgeGraph model, patches, undo/redo, diff & proposal ops
│   ├── features/
│   │   ├── ai/                 # Proposal Review modal & contextual AI Assist inspector
│   │   ├── command-menu/       # ⌘K Spotlight command palette
│   │   ├── ingestion/          # Quick Note, Sources panel, Drag/Drop/Paste layer, Permission helper
│   │   ├── settings/           # macOS Preferences (NIM + Gemini Keychain, Appearance, Privacy)
│   │   ├── shell/              # Translucent macOS Project Sidebar & Space creation dialog
│   │   └── views/graph/        # 4-mode XYFlow canvas, inspector, viewport & Retina PNG/SVG export
│   ├── lib/                    # ELK.js layout adapters & XYFlow projection mappers
│   ├── services/               # Typed Tauri IPC client (src/services/api.ts)
│   └── stores/                 # Zustand stores (workspace autosave, AI state, UI chrome, theme)
├── src-tauri/
│   ├── capabilities/           # Least-privilege Tauri v2 ACL permissions
│   ├── migrations/             # SQLite schema migrations (0001_init.sql)
│   └── src/
│       ├── ai/                 # NIM & Gemini clients, router, chunker, merger, repair & assist
│       ├── commands/           # Async Tauri command handlers (projects, graph, sources, capture, ai)
│       ├── db/                 # SQLite connection, migrations & typed repositories
│       ├── extract/            # File classifier, magic-byte verifier, Markdown/UTF-8 & PDF extractors
│       ├── graph/              # Transactional patch engine, validation & undo history
│       ├── secrets/            # macOS Keychain store & in-memory test store
│       └── menu.rs             # Native macOS application menu bar
├── tests/                      # Shared fixtures & end-to-end Tauri IPC integration tests
├── CHANGELOG.md                # Release history
└── HANDOFF.md                  # Multi-agent engineering architecture & handoff log
```

---

## Documentation

| Document | Contents |
|---|---|
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | Layered system boundaries and renderer-independent graph invariants |
| [`docs/DATA_MODEL.md`](docs/DATA_MODEL.md) | Canonical `KnowledgeGraph`, `ConceptNode`, `RelationEdge`, `LayoutPosition`, and `Source` schemas |
| [`docs/API_CONTRACTS.md`](docs/API_CONTRACTS.md) | Tauri IPC command catalog and `AppError` taxonomy |
| [`docs/AI_PIPELINE.md`](docs/AI_PIPELINE.md) | Prompt contracts, JSON repair, NIM/Gemini fallback rules, and proposal validation |
| [`docs/DATABASE_SCHEMA.md`](docs/DATABASE_SCHEMA.md) | SQLite tables, foreign keys, and transactional revision persistence |
| [`docs/SECURITY.md`](docs/SECURITY.md) | Local-first threat model, macOS Keychain isolation, and least-privilege capabilities |
| [`docs/RELEASE_PROCESS.md`](docs/RELEASE_PROCESS.md) | Versioning, universal macOS DMG packaging, ad-hoc signing, and optional notarization |
| [`docs/MACOS_SIGNING.md`](docs/MACOS_SIGNING.md) | 5-minute Apple Developer ID signing & notarization setup to eliminate Gatekeeper warnings |
| [`HANDOFF.md`](HANDOFF.md) | Complete engineering audit, command inventory, and verification log |

---

## Contributing

Contributions are welcome! Please read [`CONTRIBUTING.md`](CONTRIBUTING.md) and ensure `pnpm check` and `cargo test --locked` pass before opening a pull request.
