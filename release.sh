#!/bin/sh
# Build the engine and pack it as its manifest names it: an archive with the executable under the name
# `engine`, its license and its readme beside it. One executable for both kinds of Mac, Apple Silicon and Intel:
# macOS runs the half it can. Prints the archive's size and checksum for engine.json.
#   ./release.sh
#   SIGN="Developer ID Application: …" ./release.sh    signed, ready to be notarized
set -eu
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
export MACOSX_DEPLOYMENT_TARGET=12.0
# What is handed out does not carry the paths of the Mac it was built on
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=~ --remap-path-prefix=$PWD=speech-engine-tinyasr"
for target in aarch64-apple-darwin x86_64-apple-darwin; do
    rustup target list --installed | grep -qx "$target" || rustup target add "$target"
    cargo build --release --locked --target "$target"
done
rm -rf dist/pack && mkdir -p dist/pack
name=release/speech-engine-tinyasr
lipo -create "target/aarch64-apple-darwin/$name" "target/x86_64-apple-darwin/$name" -output dist/pack/engine
for arch in arm64 x86_64; do
    lipo -archs dist/pack/engine | grep -qw "$arch" || { echo "the engine has no half for $arch" >&2; exit 1; }
done
cp LICENSE dist/pack/LICENSE
cp README.md dist/pack/README.md
if [ -n "${SIGN:-}" ]; then
    codesign --force --options runtime --timestamp --sign "$SIGN" dist/pack/engine
fi
out="dist/speech-engine-tinyasr-macos-universal.tar.gz"
tar -czf "$out" -C dist/pack engine LICENSE README.md
echo "$out"
echo "bytes  $(stat -f%z "$out")"
echo "sha256 $(shasum -a 256 "$out" | cut -d' ' -f1)"
