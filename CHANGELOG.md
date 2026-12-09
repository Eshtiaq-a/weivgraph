# Changelog

All notable changes to **WeivGraph** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.0] - 2026-12-09

### Added

- **macOS Top Menu Bar Icon (System Tray):** Monochrome adaptive template icon (`src-tauri/icons/tray-template.png`, `src-tauri/src/tray.rs`) always accessible in the macOS menu bar with quick actions: **Open WeivGraph**, **Paste from Clipboard**, **Capture Screen Region**, **Capture Window**, **Quick Note…**, **Import Files…**, and **Quit WeivGraph**. Closing the main window on macOS keeps WeivGraph ready in the menu bar and restores cleanly from either the tray or Dock.
- **Instant Clipboard Paste from Menu Bar & Top Toolbar (`clipboard_read_input`):** Reads macOS clipboard images (PNG or TIFF auto-converted via `sips`) directly into the active space as ready image sources—or prefills Quick Note with clipboard text—without browser paste permission popups.
- **Apple Developer ID Hardened Runtime & Notarization Pipeline:** Added `src-tauri/entitlements.plist`, enabled `"hardenedRuntime": true`, upgraded `.github/workflows/release.yml` with App Store Connect API Key support, `xcrun stapler staple`/`validate`, and `spctl --assess` Gatekeeper verification, and added [`docs/MACOS_SIGNING.md`](docs/MACOS_SIGNING.md).

## [0.2.0] - 2026-12-09

### Added

- **Four Synchronized Graph Projections**: Canonical renderer-independent `KnowledgeGraph` domain model (`src/domain/graph`) projected live across **Knowledge Graph**, **Mind Map**, **Tree Diagram**, and **Concept Cards** (`⌘1`–`⌘4`) with ELK.js automatic layouts and zero data loss across mode switches.
- **Native macOS Liquid Glass Experience**:
  - Overlay unified titlebar (`titleBarStyle: "Overlay"`, inset traffic lights, WKWebView drag regions), native `NSVisualEffectView` sidebar vibrancy, and layered Liquid Glass chrome (`src/app/liquid-glass.css`) with automatic opaque fallbacks for *Reduce Transparency* and *Increase Contrast*.
  - Full native macOS menu bar (**WeivGraph**, **File**, **Edit**, **View**, **Window**) wired to workspace actions, plus a Spotlight-style **Command Menu (`⌘K`)**.
  - Collapsible three-region desktop layout (Project Spaces Sidebar, Interactive XYFlow Canvas, and 3-tab Details / Sources / AI Assist Inspector) with Light, Dark, and System themes.
- **Zero-Friction macOS Input Surfaces**:
  - **Screen Capture (`⌘⇧2` Region / `⌘⌥2` Window)** powered by native macOS `screencapture` with guided Screen Recording permission recovery (`ScreenPermissionDialog`).
  - **Global Clipboard Paste (`⌘V`)** converting clipboard images directly into project image sources and pasted text into prefilled Quick Notes.
  - **Full-Window Drag & Drop** (native Tauri filesystem paths + HTML5 File byte fallback) and **Native File Picker (`⌘O`)** via `tauri-plugin-dialog` supporting PDF (page-numbered extraction), PNG, JPEG, WebP, Markdown, and plain text with magic-byte verification.
  - **Quick Note / Video Notes Composer (`⌘⇧N`)** and **Multi-Source Synthesis** in the Sources panel to combine multiple PDFs, screenshots, and notes into one unified graph with `sourceIds` provenance.
- **Dual-Provider AI Engine (NVIDIA NIM + Google Gemini)**:
  - **NVIDIA NIM** primary provider + **Google Gemini** automatic outage fallback (user-switchable in **Settings `⌘,`**), with separate credentials isolated in **macOS Keychain** (`security-framework`) and persistent model/endpoint preferences.
  - Paragraph- and page-aware chunking (`ai_generate`), multimodal screenshot/slide vision analysis, cross-chunk concept deduplication, single-repair JSON recovery, and hierarchy cycle/multi-parent conflict demotion.
  - **Reversible Proposal Review Dialog** (*Accept All*, *Accept Selected*, *Discard*) committing AI results as a single undoable `GraphPatch`.
  - **7 Context-Aware AI Assist Actions (`ai_assist`)**: *Expand Concept*, *Explain Concept*, *Summarize into Node*, *Explain Connection*, *Find Missing Connections*, *Improve Structure*, and *Simplify Graph*.
- **Local-First SQLite Persistence & High-DPI Export**:
  - Multi-project SQLite repository layer (`rusqlite` bundled) with debounced transactional autosave, live save-status indicator, and bounded 100-step undo/redo.
  - `2×` Retina **PNG** (with full typography, node badges, summaries, and edge labels) and vector **SVG** export (full graph or selected nodes; light, dark, or transparent background) saved via the native macOS Save panel (`⌘E`).
  - Built-in **Check for Updates…** launcher in Settings (`⌘,`) and automated Universal macOS DMG GitHub Release workflow (`.github/workflows/release.yml`).

### Fixed

- Resolved macOS release build proc-macro symbol stripping (`[profile.release] strip = "debuginfo"` + `[profile.release.build-override] strip = false`).
- Enforced explicit cascading edge and layout deletion ops when applying AI `Simplify` node removals on the frontend undo stack.
- Added Tauri v2 window dragging (`core:window:allow-start-dragging`) and `x-apple.systempreferences:*` URL opener scope capabilities.

## [0.1.0-alpha.1] - 2026-12-08

### Added

- Initial Tauri 2 + React 19 + TypeScript + Vite scaffold, design system tokens, shared domain/IPC Zod schemas, SQLite repositories, and unsigned macOS DMG GitHub Actions workflow.
