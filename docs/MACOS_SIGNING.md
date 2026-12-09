# Eliminating the macOS “Apple could not verify WeivGraph” Gatekeeper Warning

## Why macOS Shows This Warning

When a user downloads a `.dmg` from the internet on macOS 13–26 (Ventura, Sonoma, Sequoia, Tahoe), macOS attaches the `com.apple.quarantine` extended attribute. On launch, **Apple Gatekeeper** checks two cryptographic proofs:

1. A valid **Apple Developer ID Application** code signature (`codesign` with Hardened Runtime + Apple timestamp).
2. A valid **Apple Notarization ticket** issued by Apple's notarization service (`xcrun notarytool`) and stapled onto the `.dmg` (`xcrun stapler`).

Without both proofs (for example, on an ad-hoc signed build), macOS will **always** display:
> *"Apple could not verify 'WeivGraph' is free of malware that may harm your Mac or compromise your privacy."*

No local code change or self-signed certificate can bypass Apple Gatekeeper on another user's Mac—only an Apple Developer ID signature + Apple Notarization eliminates the dialog completely.

---

## What Is Already Configured in WeivGraph

Everything inside the repository is ready for zero-warning signed & notarized releases:

- **Hardened Runtime & Entitlements:** [`src-tauri/entitlements.plist`](../src-tauri/entitlements.plist) and `"hardenedRuntime": true` in [`src-tauri/tauri.conf.json`](../src-tauri/tauri.conf.json).
- **Automated Signing, Notarization, Stapling & Gatekeeper Verification:** [`.github/workflows/release.yml`](../.github/workflows/release.yml) automatically detects your Apple GitHub Secrets, signs the Universal (`arm64` + `x86_64`) bundle, submits it to Apple Notarization, staples the ticket onto the `.dmg`, and runs `xcrun stapler validate` + `spctl --assess` before publishing to GitHub Releases.

---

## 5-Minute Setup to Enable Verified Releases

### Step 1 — Enroll in the Apple Developer Program
Enroll at [developer.apple.com/programs](https://developer.apple.com/programs/) (\$99/year).

### Step 2 — Create & Export a “Developer ID Application” Certificate
1. Open **Xcode → Settings → Accounts → Manage Certificates… → `+` → Developer ID Application**.
2. Open **Keychain Access → My Certificates**, right-click **Developer ID Application: Your Name (TEAMID)** → **Export…** as `WeivGraph-DevID.p12` with a strong export password.
3. Base64-encode the `.p12` certificate into your clipboard:
   ```bash
   base64 -i WeivGraph-DevID.p12 | pbcopy
   ```

### Step 3 — Generate an App-Specific Password (or App Store Connect API Key)
- **Option A (Apple ID):** Visit [account.apple.com](https://account.apple.com/) → **Sign-In and Security → App-Specific Passwords → Generate**.
- **Option B (App Store Connect API Key):** Create an API key in App Store Connect and note its Key ID, Issuer ID, and `.p8` key contents.

### Step 4 — Add GitHub Repository Secrets
Open **GitHub → Repository → Settings → Secrets and variables → Actions → New repository secret** and add:

| Secret Name | Value |
|---|---|
| `APPLE_CERTIFICATE` | Base64 output from Step 2 |
| `APPLE_CERTIFICATE_PASSWORD` | Password you set when exporting the `.p12` |
| `APPLE_SIGNING_IDENTITY` | Optional exact name, e.g. `Developer ID Application: Your Name (TEAMID)` |
| `APPLE_ID` | Your Apple Developer email address |
| `APPLE_TEAM_ID` | Your 10-character Apple Team ID (from developer.apple.com → Membership) |
| `APPLE_APP_SPECIFIC_PASSWORD` | App-Specific Password from Step 3 |

*(Alternatively, replace `APPLE_ID` / `APPLE_TEAM_ID` / `APPLE_APP_SPECIFIC_PASSWORD` with `APPLE_API_KEY`, `APPLE_API_ISSUER`, and `APPLE_API_KEY_ID`.)*

### Step 5 — Push a Version Tag
```bash
git tag -a v0.3.1 -m "WeivGraph v0.3.1"
git push origin v0.3.1
```

GitHub Actions will automatically switch from ad-hoc signing to **Developer ID signing + Apple Notarization + Stapling**, verify `spctl --assess` passes, and publish a 100% Apple-verified Universal `.dmg` that opens cleanly on any Mac with **zero Gatekeeper warning**.
