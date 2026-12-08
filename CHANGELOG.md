# Changelog

All notable changes to weivgraph will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Shared domain and IPC contracts (`src/domain`, `src/contracts`), unapplied SQLite migration, and shell error boundary. Graph editing, Gemini, ingestion, and export are not implemented.
- weivgraph product documentation set under `docs/` (requirements, architecture, data model, UI/UX, AI pipeline, security, roadmap, release process).
- Cursor rules enforcing architecture and coding standards.
- Tauri 2 + React + TypeScript + Vite application foundation.
- Design system: semantic tokens, light/dark/system themes with persistence, reusable UI + layout components, showcase (`docs/DESIGN_SYSTEM.md`).
- Dashboard, collapsible sidebar, workspace creation, and a Settings screen that stores NVIDIA NIM and Gemini API keys through Keychain commands.
- Tailwind CSS + shadcn/ui architecture, Zustand, Zod.
- ESLint, Prettier, and Vitest tooling.
- Typed Rust IPC command `get_app_info` with frontend service wrapper.
- Folder structure under `src/` and `src-tauri/` (including `capabilities/` and `migrations/`).

### Changed

- Locked product name to **weivgraph** and v1 AI provider to **Google Gemini API**.

### Notes

- Graph editor, SQLite persistence, and Gemini integration are not part of this foundation milestone.
