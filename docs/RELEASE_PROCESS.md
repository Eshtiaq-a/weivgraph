# Release Process — weivgrapgh

## Versioning

- Semantic Versioning: `MAJOR.MINOR.PATCH`
- Keep app version aligned across the Vite/frontend package manifest and `src-tauri/tauri.conf.json` once the shell exists
- Record user-visible changes in `CHANGELOG.md`

## Branching

- `main` — releasable history
- Feature work on short-lived branches (e.g. `cursor/<description>-6a28`)
- Release tags: `vX.Y.Z`

## Pre-release checklist

1. Docs match shipped behavior (especially AI, security, and data model).
2. Vitest (and e2e when present) green for the release commit.
3. Manual macOS smoke:
   - New project → add note → (if AI configured) analyze → edit → save → reopen
   - Theme light/dark
   - Mode switch across implemented views
4. Confirm no API keys, Keychain dumps, or personal documents in the repo or artifacts.
5. `CHANGELOG.md` has a section for `X.Y.Z`.

## Build & notarization (macOS)

1. Production Tauri build
2. Sign with Developer ID Application
3. Notarize with Apple
4. Publish GitHub Release with DMG/app artifact and changelog notes

Signing material lives in CI secrets / the developer’s secure storage — **never** commit `.p12`, notary credentials, or API keys.

## Hotfix

Branch from the release tag, bump PATCH, run the checklist, tag, and publish.

## Rollback

Leave the previous GitHub Release as the recommended download; document known issues under the newer changelog entry.
