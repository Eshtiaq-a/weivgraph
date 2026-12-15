# Product spec — WeivGraph

WeivGraph is a local-first macOS app that turns notes, screenshots, and documents into one editable knowledge graph. The user can look at that graph as a mind map, a tree, a free knowledge graph, or concept cards, and can change it by hand after generation. The full requirements stay in `docs/PRODUCT_REQUIREMENTS.md`. This page is the summary agents should follow.

## Who it is for

Students, researchers, and knowledge workers who already have linear notes or files and want a structure they can revise. The job is capture, then structure, then manual edit. It is not a slideshow tool and not a multiplayer whiteboard.

## Inputs

| Priority | Input | v1 |
|----------|--------|----|
| P0 | Typed notes | Yes |
| P0 | Screenshots and images | Yes. Text extract is optional. Understanding happens in analyze. |
| P0 | PDF | Text extract, then analyze |
| P1 | DOCX | Text extract, then analyze |
| Later | Video transcripts | The `transcript` source kind is reserved and not implemented |

## The graph

There is one `KnowledgeGraph` per project: concept nodes, relation edges, and optional positions per view. The four views are projections:

1. Mind Map
2. Hierarchical Tree (`parent_of` only)
3. Connected Knowledge Graph
4. Concept Cards

AI proposes a change. The user accepts it. After that, the graph is ordinary data the user can edit. Generation does not keep writing the graph in the background.

## MVP

1. Create a local project, add a note, run analyze, get an editable graph.
2. Switch views without changing node identity.
3. Import a PDF or an image, extract what v1 supports, analyze into a proposal.
4. Reopen the project from SQLite with the same ids and revision.
5. Keep the Gemini API key in the macOS Keychain. The window only learns whether a key is configured.
6. Light, dark, and system appearance.

Offline open, edit, and save must work. Analyze fails clearly when the machine is offline or the key is missing.

## Explicitly out of the MVP

Realtime collaboration, a cloud database, an iOS client, training models on user notes, desktop-publishing PDF layout, and video ingestion.

## Stack

Tauri 2, React, TypeScript, Vite, Tailwind, shadcn/ui, React Flow / XYFlow, ELK.js, Zustand, Zod, SQLite, Rust, NVIDIA NIM (primary), Google Gemini (backup), pnpm, GitHub Releases for macOS and Windows. The graph domain does not import React Flow. XYFlow and ELK are view and layout tools. They are not dependencies of the contract layer.

## What is not built yet

Video transcripts. The `transcript` source kind is reserved.

Graph editing, AI analysis, file import, PNG and SVG export, and reopening a project from SQLite are in the app. NVIDIA NIM is the primary provider. Google Gemini is the backup. API keys stay in the macOS Keychain or Windows DPAPI.
