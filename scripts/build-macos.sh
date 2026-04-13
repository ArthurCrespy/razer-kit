#!/bin/bash
# Usage:
#   ./scripts/build-macos.sh
#
# Code signing (CI):
#   Set the following environment variables before running this script:
#     APPLE_CERTIFICATE            — Base64-encoded .p12 Developer ID certificate
#     APPLE_CERTIFICATE_PASSWORD   — Password for the .p12
#     APPLE_SIGNING_IDENTITY       — "Developer ID Application: Your Name (TEAMID)"
#     APPLE_ID                     — Apple ID used for notarization
#     APPLE_PASSWORD               — App-specific password for notarization
#     APPLE_TEAM_ID                — Apple Developer Team ID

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

BUNDLE_DIR="$REPO_ROOT/src-tauri/target/universal-apple-darwin/release/bundle"

DMG_PATH=$(find "$BUNDLE_DIR/dmg" -name "*.dmg" 2>/dev/null | head -n 1)
if [ -z "$DMG_PATH" ]; then
    error "No .dmg found in $BUNDLE_DIR/dmg"
    exit 1
fi

cp "$DMG_PATH" "$DIST_DIR/"
FINAL_DMG="$DIST_DIR/$(basename "$DMG_PATH")"

success "Build complete!"
success "Output: $FINAL_DMG"
