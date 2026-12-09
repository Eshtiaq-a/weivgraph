#!/usr/bin/env bash
# Verified macOS installer for WeivGraph.
# Downloads the Universal DMG and its SHA-256 checksum from GitHub Releases,
# verifies integrity before mounting, installs WeivGraph.app into /Applications,
# and clears the macOS download quarantine attribute so it opens cleanly.
set -euo pipefail

REPO="Eshtiaq-a/weivgraph"
VERSION="${1:-0.4.2}"
VERSION="${VERSION#v}"
DMG_NAME="WeivGraph_${VERSION}_universal.dmg"
BASE_URL="https://github.com/${REPO}/releases/download/v${VERSION}"

TMP_DIR="$(mktemp -d)"
MOUNT_DIR="$(mktemp -d)"
cleanup() {
  hdiutil detach "$MOUNT_DIR" >/dev/null 2>&1 || true
  rm -rf "$TMP_DIR" "$MOUNT_DIR"
}
trap cleanup EXIT

echo "==> Downloading WeivGraph v${VERSION} (${DMG_NAME})..."
curl -fsSL --progress-bar "${BASE_URL}/${DMG_NAME}" -o "${TMP_DIR}/${DMG_NAME}"
curl -fsSL "${BASE_URL}/${DMG_NAME}.sha256" -o "${TMP_DIR}/${DMG_NAME}.sha256"

echo "==> Verifying SHA-256 checksum..."
(cd "$TMP_DIR" && shasum -a 256 -c "${DMG_NAME}.sha256")

echo "==> Mounting disk image..."
hdiutil attach "${TMP_DIR}/${DMG_NAME}" -mountpoint "$MOUNT_DIR" -nobrowse -quiet

echo "==> Installing WeivGraph.app to /Applications..."
rm -rf "/Applications/WeivGraph.app"
ditto "${MOUNT_DIR}/WeivGraph.app" "/Applications/WeivGraph.app"

echo "==> Clearing macOS download quarantine attribute..."
xattr -dr com.apple.quarantine "/Applications/WeivGraph.app" 2>/dev/null || true

echo ""
echo "WeivGraph v${VERSION} installed to /Applications/WeivGraph.app"
echo "Open it from Spotlight, Applications, or run: open -a WeivGraph"
