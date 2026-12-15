# Changelog

All notable changes to **WeivGraph** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.4.4] - 2026-12-15

### Fixed

- **Windows release build:** `macos-private-api` is a macOS-only Cargo feature, so it matches `macOSPrivateApi: false` in the Windows config. Overlay title bar, transparency, and sidebar vibrancy stay in the shared window config. Tauri 2.13 does not require the private-API flag for those.
- **Linux Clippy:** clipboard image and text variants are compiled for tests and for macOS and Windows, not for the Linux library build.
- **Installers:** the Homebrew cask and `scripts/install-macos.sh` default to the published v0.4.2 DMG. Tag `v0.4.3` was left in place because it has no release and must not be moved.

## [0.4.3] - 2026-12-10

### Added

- **Native Windows 10/11 Support (Full Feature Parity):**
  - Native Windows x64 installers (**NSIS `.exe` Setup** and **`.msi` Windows Installer**) published alongside the macOS Universal `.dmg` on every release, with matching `.sha256` checksums and step-by-step installation guides.
  - Built-in **Windows 10/11 WinRT OCR** (`Windows.Media.Ocr.OcrEngine`) for offline screenshot & image analysis, **Windows DPAPI** encrypted credential storage (`src-tauri/src/secrets/windows_cred.rs`), native Windows screen & clipboard capture, and system tray quick actions.
- **Unified macOS + Windows GitHub Releases Page (`.github/workflows/release.yml`):**
  - Isolated parallel `macos` (`macos-latest`) and `windows` (`windows-latest`) build jobs feeding a single `publish` job so both macOS and Windows users see a clean Downloads table and platform-specific installation instructions at the top of the Release page.
- **Researcher-Grade Offline ML Model (`weivgraph-local-ml-v6`):**
  - Expanded training corpus to 521 real-world multi-domain examples (99.04% 5-fold OOF accuracy / 99.62% precision / 0.9906 F1).
  - Added abbreviation ↔ full-form deduplication (e.g. `CNN` ↔ `Convolutional Neural Network (CNN)`), parent-detail absorption so minor explanations enrich parent descriptions instead of spawning noisy child nodes, 12-type semantic relationship cues (`IS_A`, `PART_OF`, `CAUSES`, `DEPENDS_ON`, `RESULTS_IN`, `SUPPORTS`, `CONTRADICTS`, `EXPLAINS`, `USES`, `REQUIRES`, `COMPARED_WITH`, `RELATED_TO`), a Final Quality-Control Pass, and researcher-grade cloud prompt refinements.

### Fixed

- **Windows CI Unit Test Failure (`src-tauri/src/secrets/mod.rs`):** Fixed `skips_live_write_when_no_key_is_available` so it no longer expects `Unsupported` on Windows now that `WindowsDpapiStore` is active.

## [0.4.2] - 2026-12-09

### Added

- **Curated AI Model Picker in Settings (`⌘,`):** Replaced raw model text inputs with curated dropdown pickers for both **NVIDIA NIM** (Text & Vision) and **Google Gemini** (Text & Vision) featuring recommendation badges, speed/accuracy guidance, and a **`Custom model ID…`** fallback.

### Fixed

- **NVIDIA NIM Graph Generation & Vision Requests (`src-tauri/src/ai/nim.rs`):**
  - Removed the unsupported `guided_json` parameter that caused NVIDIA NIM `chat/completions` to reject requests with HTTP `400`/`422`.
  - Added automatic retry without `response_format` when a NIM vision/reasoning model rejects `json_object` format.
  - Updated default NIM models to verified live models (`meta/llama-3.3-70b-instruct` for text and `meta/llama-3.2-90b-vision-instruct` for vision).
  - Stripped `<think>...</think>` reasoning preambles before JSON parsing, surfaced NIM's actual error detail (redacted), and enabled automatic fallback to Google Gemini on HTTP `400`/`404`/`422` NIM errors.

## [0.4.1] - 2026-12-09

### Added

- **Trained Offline ML Concept-Salience Classifier (`weivgraph-local-ml-v5`):**
  - Trained a 32-feature L2-regularized Logistic Regression classifier (`scripts/train_local_concept_model.py`, embedded in `src-tauri/src/ai/local_model.rs`) on 436 multi-domain labeled academic & student examples with 5-fold stratified cross-validation (**98.85% OOF accuracy / 99.55% OOF precision / 0.9888 F1**).
  - Keeps genuine concepts while filtering out raw code syntax across 7 languages, shell/SQL commands, academic citations (`Vaswani et al.`, `Fig. 3.2`, `arXiv:...`), generic headers (`Introduction`, `Overview`, `References`, `Conclusion`, `Related Work`), video/web UI chrome (`Subscribe`, `Privacy Policy`, `1080p HD`, timestamps), vague filler, dangling clauses, and OCR artifacts.
  - Added a **Code-to-Concept Summarizer** that distills embedded code blocks into clean high-level concepts (`Node Structure`, `Dynamic Memory Allocation`, `List Traversal`, `Head Pointer Update`, helper routines) instead of raw syntax nodes.
- **Native macOS Academic PDF Reading (`PDFKit` + `Apple Vision` OCR + Structure Normalizer):**
  - Upgraded `src-tauri/src/extract/pdf.rs` to extract multi-column LaTeX/arXiv/Keynote/textbook PDFs via native macOS **`PDFKit`**, automatically falling back to **on-device Apple Vision OCR** on scanned/image-only PDF pages.
  - Normalizes PDF ligatures, rejoins hyphenated line breaks, strips inline citations & boilerplate, promotes numbered academic headings (`2.1 Scaled Dot-Product Attention`) and textbook callouts (`Definition`, `Theorem`, `Lemma`), and truncates trailing `References`/`Bibliography` sections.
- **Pure-Rust Offline NLP & Layout-Aware Vision OCR (`local_nlp.rs`, `vision_ocr.rs`):**
  - Hybrid RAKE + Definition Mining + light English stemmer + 30+ singular/plural semantic relation triples + automatic 3-level TF-IDF topic clustering + layout-aware Vision OCR (same-row merging, wrapped bullet reconstruction, indentation nesting).
- **Smooth Canvas Zoom Animations, Trackpad/Click-Drag Panning & Interactive MiniMap:**
  - Fixed left-click drag panning (`panOnDrag`) and MacBook trackpad two-finger panning + pinch-to-zoom (`panOnScroll`, `zoomOnPinch`, `Shift + drag` box-select).
  - Added smooth animated zoom-in/fly-to on **Inspector node click**, **node double-click**, **canvas double-click to fit**, toolbar controls, a live zero-rerender **Zoom % / Zoom to node** pill, and a pannable glass **MiniMap**.
- **Zero-Warning Homebrew Cask & SHA-256 Verified macOS Installer:**
  - Added [`Casks/weivgraph.rb`](Casks/weivgraph.rb) (`brew tap Eshtiaq-a/weivgraph ... && brew install --cask --no-quarantine weivgraph`), [`scripts/install-macos.sh`](scripts/install-macos.sh), and verifiable GitHub Actions build links in Release notes.

## [0.4.0] - 2026-12-09

### Added

- **Instant Local Offline Engine (Default — Zero API Key, Zero Network, < 0.3s):**
  - **Offline Rust Knowledge Graph Extractor (`src-tauri/src/ai/local.rs`):** Turns Markdown headings, nested bullet trees, `Term: Definition` lines, PDF pages, `[[WikiLinks]]`, prose relation cues (`example_of`, `contradicts`, `supports`, `derived_from`, `parent_of`), and shared-concept cross-links into validated, deduplicated `KnowledgeGraph` proposals with automatic `kind` classification (`concept`, `fact`, `question`, `source`) — with zero API keys, zero cloud latency, and zero rate-limit errors.
  - **Native macOS Apple Vision OCR (`src-tauri/src/extract/vision_ocr.rs`):** Screenshots, slides, and imported images (PNG/JPG/WebP) are analyzed completely on-device using macOS's built-in Apple Vision framework (`VNRecognizeTextRequest`), converting visual text hierarchy and bounding-box heights into structured headings and bullets in ~0.2s.
  - **Offline Local Assist (`ai_assist`):** All 7 inspector assist actions (*Expand Concept*, *Explain Concept*, *Summarize into Node*, *Explain Connection*, *Find Missing Connections*, *Improve Structure*, and *Simplify Graph*) now work instantaneously offline in Instant Local mode.
  - **Engine Mode Toggle in Settings (`⌘,`):** **Instant Local** is now the default engine out of the box; users who want deeper LLM synthesis can opt into **Cloud AI (NVIDIA NIM + Google Gemini)** anytime from **Settings → AI Providers** or the sidebar status pill.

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
