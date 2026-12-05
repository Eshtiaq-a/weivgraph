# Security — MindFlow

## Threat model (summary)

MindFlow is a local desktop app that may send **user-selected source text** to a third-party AI provider. Main risks:

- API key theft (exfiltration from disk, logs, or frontend bundles)
- Path traversal / malicious project or document files
- Unexpected upload of sensitive document content to AI vendors
- Supply-chain compromise of npm/crates
- Prompt/JSON injection producing corrupt graph state (availability / integrity of local data)

## Trust boundaries

| Zone | Trust level | Notes |
|------|-------------|-------|
| Rust host | Trusted | Validates IPC; owns secrets, FS, SQLite, AI HTTP |
| Webview renderer | Semi-trusted | No raw FS, SQLite, or API keys |
| Project files & imports | Untrusted until validated | Size limits; parse safely |
| AI provider | Untrusted third party | Opt-in per analyze; minimize context |

## Credentials

1. **Never** put AI API keys in frontend code, `.env` committed to git, SQLite project data, or crash reports.
2. Store keys in **macOS Keychain** through Rust (`secrets` module).
3. Renderer may only query `ai_credentials_status` → `{ configured: boolean }` (and provider id once chosen).
4. AI HTTP calls originate **only** from Rust.

## IPC & validation

- Validate every command payload (types, UUID form, string lengths, blob sizes).
- Cap extract and analyze payload sizes.
- Validate **all** AI graph proposals before apply (`AI_PIPELINE.md`).

## Filesystem

- Open/save/import via user-mediated dialogs or allowlisted app data directories.
- Canonicalize paths; reject `..` escapes.
- Do not execute embedded macros from DOCX; extract text only with safe libraries.

## Privacy

- Local-first: projects stay on disk unless the user exports or runs Analyze.
- Analyze sends bounded extracted text — not necessarily whole binaries — per packer rules.
- Show clear UI copy when content will leave the device.
- Future telemetry must scrub source text and node labels by default (telemetry is not MVP).

## Dependencies & updates

- Prefer maintained parsers for PDF/DOCX; track advisories.
- Signed and notarized macOS releases when distributing outside debug builds (`RELEASE_PROCESS.md`).

## Reporting

Report security issues privately to the repository owner. Prefer GitHub Security Advisories once enabled.
