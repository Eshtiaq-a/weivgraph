# Release Process — WeivGraph

## Versioning

- Semantic Versioning: `MAJOR.MINOR.PATCH`
- App version lives in `src-tauri/tauri.conf.json` (and package manifest once present)
- User-facing notes go in `CHANGELOG.md`

## Branching

- `main` — stable, releasable
- Feature branches: `cursor/<description>-NNNN` or team convention
- Releases tagged `vX.Y.Z`

## Pre-release checklist

1. Docs and code agree for shipped features
2. Unit tests green; critical `tests/` flows green
3. Manual smoke on macOS (Apple Silicon required; Intel when available): open, edit, save, reopen, import sample
4. No secrets in the tree or release artifacts
5. `CHANGELOG.md` updated under `[X.Y.Z]`

## Build & sign (macOS)

1. Produce Tauri release build
2. Sign with Developer ID Application
3. Notarize with Apple
4. Attach artifacts to the GitHub Release

Exact signing identities and CI secrets are maintained outside this repo (team password manager / CI secrets). Do not commit `.p12` files or notary credentials.

## Hotfixes

- Branch from the release tag, bump PATCH, run the checklist, tag, and release.

## Rollback

- GitHub Release can mark a version as pre-release or leave prior `v*` as latest.
- Document known issues in `CHANGELOG.md`.
