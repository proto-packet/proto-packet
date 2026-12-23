#!/usr/bin/env bash
set -euo pipefail

# Folders
PLUGIN_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$PLUGIN_DIR"

# Copies: the TextMate bundle and the license, which the extension ships
rm -rf textmate
mkdir textmate
cp -R ../textmate/language-configuration.json ../textmate/syntaxes textmate/
cp ../../LICENSE LICENSE

# Check, Bundle and Package: the extension is written to `build/proto-packet.vsix`
npm ci
npm run check
npm run bundle
mkdir -p build
npm run package
