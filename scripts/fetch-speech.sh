#!/usr/bin/env bash
# Fetches libspeech (speech.cpp) for macOS into vendor/speech, for developing on a Mac.
set -euo pipefail
cd "$(dirname "$0")/.."
version="0.20.3"
sha256="$(curl -fsSL "https://github.com/nyosegawa/speech.cpp/releases/download/v${version}/SHA256SUMS" | awk '/macos-arm64-metal/ {print $1}')"
zip="vendor/speech-${version}-macos.zip"
mkdir -p vendor
curl -fL -o "$zip" "https://github.com/nyosegawa/speech.cpp/releases/download/v${version}/speech-${version}-macos-arm64-metal.zip"
echo "$sha256  $zip" | shasum -a 256 -c -
rm -rf vendor/speech && unzip -q -o "$zip" -d vendor/speech
echo "vendor/speech ready"
