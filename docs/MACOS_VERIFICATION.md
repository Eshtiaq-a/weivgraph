# macOS verification — WeivGraph

Development of this change ran on Linux. Nothing below was executed, signed, or observed on a Mac. Do not mark these done from a Linux log.

## What Linux cannot prove

| Check | Why it needs macOS |
|-------|--------------------|
| Developer ID signature | No Apple certificate on this VM |
| Notarization and stapling | Requires Apple notary service and a signed app |
| Keychain read/write | Linux has no macOS Keychain. `secrets` compiles that path; live writes are skipped when no key is available. The release workflow runs the credential tests on macOS. |
| Native open/save dialogs | Not built. GTK file dialogs would not match the Mac ones |
| `.app` / DMG bundle | Tauri bundling was not run. WebKitGTK is not installed here |
| Finder icon and `icon.icns` | Present in the repo, not launched in Finder |
| Traffic-light title bar and menu bar | No AppKit window was opened |
| System appearance | Theme logic is unit-tested in jsdom, not against macOS appearance |
| Gatekeeper first launch | No notarized binary |

## When a Mac is available

1. `pnpm install && pnpm check && cd src-tauri && cargo test`
2. `pnpm tauri:dev`. Confirm the design showcase, then Light, Dark, and System. Quit and reopen. The choice is `weivgraph.theme` in `localStorage`.
3. `pnpm tauri:build`. Confirm `src-tauri/target/release/bundle/` contains a `.app` and a DMG. Launch the `.app` outside the dev server.
4. After the secrets PR: set a Gemini key, confirm Keychain shows it, confirm the renderer only receives `{ configured: true, provider: "gemini" }`, and confirm the key is absent from the app bundle and from SQLite.
5. After the dialog PR: open and save through the native panels and reject a path outside the user selection.
6. Sign with Developer ID, notarize, staple, and publish the DMG on a GitHub Release. Credentials stay in CI secrets or the developer’s keychain. Never commit `.p12`, notary passwords, or API keys.

`docs/RELEASE_PROCESS.md` is the release checklist. This file is only the gap Linux leaves open.

## GitHub Release

`.github/workflows/release.yml` builds a universal macOS app (Apple Silicon and Intel) on tags `v*` and uploads the `.dmg` to that tag's GitHub Release. The owner has no Apple Developer account, so the build that ships is ad-hoc signed with `codesign -s -` and is not notarized.

Developer ID signing and notarization run only when these repository secrets are all set: `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_ID`, `APPLE_TEAM_ID`, and `APPLE_PASSWORD` (Tauri's name for the app-specific password; `APPLE_APP_SPECIFIC_PASSWORD` is accepted as well). If any of them are absent, the workflow does not import a certificate. It still uploads the ad-hoc DMG.

The same workflow runs `cargo test --locked --lib secrets::` on macOS for pull requests and for tags. That test does not need a keychain item to exist.
