#!/bin/sh
# Build the engine and pack it as its manifest names it: an archive with the executable under the name
# `engine`, its license and its readme beside it. Prints the archive's size and checksum for engine.json.
#   ./release.sh            for this Mac's processor
#   SIGN="Developer ID Application: …" ./release.sh    signed, ready to be notarized
set -eu
cd "$(dirname "$0")"
case "$(uname -m)" in arm64) arch=arm64 ;; *) arch=x86_64 ;; esac
cargo build --release
rm -rf dist/pack && mkdir -p dist/pack
cp target/release/speech-engine-tinyasr dist/pack/engine
cp LICENSE dist/pack/LICENSE
cp README.md dist/pack/README.md
if [ -n "${SIGN:-}" ]; then
    codesign --force --options runtime --timestamp --sign "$SIGN" dist/pack/engine
fi
out="dist/speech-engine-tinyasr-macos-$arch.tar.gz"
tar -czf "$out" -C dist/pack engine LICENSE README.md
echo "$out"
echo "bytes  $(stat -f%z "$out")"
echo "sha256 $(shasum -a 256 "$out" | cut -d' ' -f1)"
