#!/bin/bash
# Usage:
#   ./scripts/build-linux.sh
#
# Run as a normal user, the script will call sudo only for apt-get if needed

set -e -o pipefail

# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------
info()    { printf '\033[1;34m[build-linux]\033[0m %s\n' "$*"; }
success() { printf '\033[1;32m[build-linux]\033[0m %s\n' "$*"; }
error()   { printf '\033[1;31m[build-linux]\033[0m %s\n' "$*" >&2; }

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

# ---------------------------------------------------------------------------
# Install Tauri system dependencies (Debian/Ubuntu only)
# ---------------------------------------------------------------------------
if command -v apt-get &>/dev/null; then
    TAURI_DEPS=(
        libwebkit2gtk-4.1-dev
        libgtk-3-dev
        libayatana-appindicator3-dev
        librsvg2-dev
        libssl-dev
        libxdo-dev
        libudev-dev
        pkg-config
        build-essential
        curl
        wget
        file
        libglib2.0-dev
    )

    MISSING_DEPS=()
    for dep in "${TAURI_DEPS[@]}"; do
        if ! dpkg -s "$dep" &>/dev/null 2>&1; then
            MISSING_DEPS+=("$dep")
        fi
    done

    if [ ${#MISSING_DEPS[@]} -gt 0 ]; then
        info "Installing missing system dependencies: ${MISSING_DEPS[*]}"
        sudo apt-get update -qq
        sudo apt-get install -y "${MISSING_DEPS[@]}"
    else
        info "All system dependencies already installed."
    fi
else
    info "Not a Debian-based system — skipping apt-get dependency check."
    info "Make sure the following libraries are installed:"
    info "  webkit2gtk-4.1, gtk3, libappindicator, librsvg2, openssl, xdotool, libudev"
fi

# ---------------------------------------------------------------------------
# Build
# ---------------------------------------------------------------------------
cd "$REPO_ROOT"

info "Installing Node.js dependencies..."
npm install

info "Building razer-kit (Linux)..."
npx tauri build

# ---------------------------------------------------------------------------
# Collect artifacts
# ---------------------------------------------------------------------------
info "Collecting artifacts..."
mkdir -p "$DIST_DIR"

BUNDLE_DIR="$REPO_ROOT/src-tauri/target/release/bundle"

DEB_PATH=$(find "$BUNDLE_DIR/deb" -name "*.deb" 2>/dev/null | head -n 1)
APPIMAGE_PATH=$(find "$BUNDLE_DIR/appimage" -name "*.AppImage" 2>/dev/null | head -n 1)

FOUND=0

if [ -n "$DEB_PATH" ]; then
    cp "$DEB_PATH" "$DIST_DIR/"
    success "Package: $DIST_DIR/$(basename "$DEB_PATH")"
    FOUND=1
else
    info "No .deb found in $BUNDLE_DIR/deb (bundle target may not have been enabled)"
fi

if [ -n "$APPIMAGE_PATH" ]; then
    cp "$APPIMAGE_PATH" "$DIST_DIR/"
    success "Package: $DIST_DIR/$(basename "$APPIMAGE_PATH")"
    FOUND=1
else
    info "No .AppImage found in $BUNDLE_DIR/appimage"
fi

if [ "$FOUND" -eq 0 ]; then
    error "No artifacts found. Check the Tauri build output above."
    exit 1
fi

success "Build complete! Artifacts are in: $DIST_DIR"
