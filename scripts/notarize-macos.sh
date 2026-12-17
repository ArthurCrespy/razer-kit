#!/bin/bash
# Usage:
#   ./scripts/notarize-macos.sh <path/to/app> <path/to/dmg>
#
# Tauri notarizes the .app but only signs the .dmg, and it merely warns when it skips the notarization
# This checks the .app, then notarizes and staples the .dmg
#
# Required environment variables:
#     APPLE_API_ISSUER     — Issuer ID of the App Store Connect API key
#     APPLE_API_KEY        — Key ID
#     APPLE_API_KEY_PATH   — Path to the AuthKey_<key id>.p8 file

set -e -o pipefail

info()    { printf '\033[1;34m[notarize-macos]\033[0m %s\n' "$*"; }
success() { printf '\033[1;32m[notarize-macos]\033[0m %s\n' "$*"; }
error()   { printf '\033[1;31m[notarize-macos]\033[0m %s\n' "$*" >&2; }

APP_PATH="$1"
DMG_PATH="$2"

if [ ! -d "$APP_PATH" ] || [ ! -f "$DMG_PATH" ]; then
    error "Usage: $0 <path/to/app> <path/to/dmg>"
    exit 1
fi

for name in APPLE_API_ISSUER APPLE_API_KEY APPLE_API_KEY_PATH; do
    if [ -z "${!name}" ]; then
        error "$name is not set"
        exit 1
    fi
done

info "Checking the .app..."
if ! xcrun stapler validate "$APP_PATH"; then
    error "The .app has no notarization ticket. Check the Tauri build output."
    exit 1
fi
spctl --assess --type execute --verbose=2 "$APP_PATH"

info "Notarizing $(basename "$DMG_PATH")..."
xcrun notarytool submit "$DMG_PATH" --wait \
    --issuer "$APPLE_API_ISSUER" --key-id "$APPLE_API_KEY" --key "$APPLE_API_KEY_PATH"
xcrun stapler staple "$DMG_PATH"
spctl --assess --type open --context context:primary-signature --verbose=2 "$DMG_PATH"

success "The .app and the .dmg are notarized"
