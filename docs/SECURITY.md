# Security — WeivGraph

## Threat model (summary)

WeivGraph runs as a local desktop app. Primary risks: path traversal via open/import, malicious project files, accidental leakage of graph data to AI providers, and supply-chain compromise of dependencies.

## Trust boundaries

| Zone | Trust |
|------|-------|
| Rust host | Trusted; validates all inputs |
| Webview UI | Semi-trusted; no raw FS/SQLite |
| Project files | Untrusted until parsed/validated |
| AI providers | Untrusted third parties; opt-in only |

## Requirements

1. **IPC:** validate all command payloads; reject invalid UUIDs, NaN coordinates, oversized props blobs.
2. **Filesystem:** open/save/import only via user-mediated dialogs or allowlisted app data dirs; canonicalize paths; block `..` escapes.
3. **SQLite:** parameterized queries only; migrations reviewed for destructive ops.
4. **Secrets:** provider API keys in OS secure storage / keychain — never in project JSON or git.
5. **AI:** explicit consent for outbound context; show/redact payload; no telemetry of graph contents by default.
6. **Dependencies:** pin versions; review new native crates; keep Tauri and Rust toolchain current for security patches.
7. **Updates:** signed macOS builds; document release signing in `RELEASE_PROCESS.md`.

## Privacy

- Local-first: user data stays on disk unless the user exports or enables AI.
- Crash reports (if added later) must scrub node labels and props by default.

## Reporting

Security issues should be reported privately to the maintainers (contact in `README.md` / GitHub security advisories when enabled).
