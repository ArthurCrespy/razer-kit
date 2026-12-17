#!/bin/bash
# Usage:
#   ./scripts/build-macos.sh
#
# Code signing and notarization:
#   The build is unsigned unless one of these is set:
#     APPLE_SIGNING_IDENTITY       — "Developer ID Application: Your Name (TEAMID)", from the keychain
#     APPLE_CERTIFICATE            — Base64-encoded .p12 Developer ID certificate,
#                                    with its password in APPLE_CERTIFICATE_PASSWORD
#   A signed build is always notarized and also requires:
#     APPLE_API_ISSUER             — Issuer ID of the App Store Connect API key
#     APPLE_API_KEY                — Key ID
#     APPLE_API_KEY_PATH           — Path to the AuthKey_<key id>.p8 file

set -e -o pipefail

# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------
info()    { printf '\033[1;34m[build-macos]\033[0m %s\n' "$*"; }
success() { printf '\033[1;32m[build-macos]\033[0m %s\n' "$*"; }
error()   { printf '\033[1;31m[build-macos]\033[0m %s\n' "$*" >&2; }

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_DIR="$REPO_ROOT/dist"

# ---------------------------------------------------------------------------
# Check prerequisites
# ---------------------------------------------------------------------------
info "Checking prerequisites..."

SIGNED=0
if [ -n "$APPLE_SIGNING_IDENTITY" ] || [ -n "$APPLE_CERTIFICATE" ]; then
    SIGNED=1
    for name in APPLE_API_ISSUER APPLE_API_KEY APPLE_API_KEY_PATH; do
        if [ -z "${!name}" ]; then
            error "$name is required to notarize a signed build"
            exit 1
        fi
    done
else
    info "No signing identity set, the build will be neither signed nor notarized"
fi

if ! command -v rustup &>/dev/null; then
    error "rustup not found. Install from https://rustup.rs"
    exit 1
fi

if ! command -v node &>/dev/null; then
    error "Node.js not found. Install from https://nodejs.org (v18+)"
    exit 1
fi

NODE_MAJOR=$(node --version | sed 's/v\([0-9]*\).*/\1/')
if [ "$NODE_MAJOR" -lt 18 ]; then
    error "Node.js v18+ required (found $(node --version))"
    exit 1
fi

if ! command -v cargo &>/dev/null; then
    error "Cargo not found. Make sure Rust is installed via rustup."
    exit 1
fi

if ! npx tauri --version &>/dev/null 2>&1 && ! command -v cargo-tauri &>/dev/null; then
    error "Tauri CLI not found. Run: npm install (it is listed as a devDependency)"
    exit 1
fi

info "Ensuring Rust targets for universal binary..."
rustup target add x86_64-apple-darwin aarch64-apple-darwin

if ! command -v create-dmg &>/dev/null; then
    info "create-dmg not found — installing via Homebrew..."
    if ! command -v brew &>/dev/null; then
        error "Homebrew not found. Install from https://brew.sh or install create-dmg manually."
        exit 1
    fi
    brew install create-dmg
fi

# ---------------------------------------------------------------------------
# Build
# ---------------------------------------------------------------------------
cd "$REPO_ROOT"

info "Installing Node.js dependencies..."
npm install

info "Building razer-kit (universal-apple-darwin)..."
npx tauri build --target universal-apple-darwin

# ---------------------------------------------------------------------------
# Collect artifacts
# ---------------------------------------------------------------------------
info "Collecting artifacts..."
mkdir -p "$DIST_DIR"

BUNDLE_DIR="$REPO_ROOT/target/universal-apple-darwin/release/bundle"

# The newest one, since the .dmg of previous versions stay in the folder
DMG_PATH=$(ls -t "$BUNDLE_DIR"/dmg/*.dmg 2>/dev/null | head -n 1 || true)
if [ -z "$DMG_PATH" ]; then
    error "No .dmg found in $BUNDLE_DIR/dmg"
    exit 1
fi

if [ "$SIGNED" -eq 1 ]; then
    bash "$REPO_ROOT/scripts/notarize-macos.sh" "$BUNDLE_DIR/macos/razer-kit.app" "$DMG_PATH"
fi

cp "$DMG_PATH" "$DIST_DIR/"
FINAL_DMG="$DIST_DIR/$(basename "$DMG_PATH")"

success "Build complete!"
success "Output: $FINAL_DMG"
