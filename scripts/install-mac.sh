#!/usr/bin/env bash
# Build Dreamwarp and install the VST3 + CLAP bundles for the current user.
set -euo pipefail
cd "$(dirname "$0")/.."

export PATH="$HOME/.cargo/bin:$PATH"

cargo test --release
# Universal binary: runs on Apple Silicon and Intel Macs (and FL Studio under Rosetta).
rustup target add x86_64-apple-darwin aarch64-apple-darwin >/dev/null
cargo xtask bundle-universal dreamwarp --release

VST3_DIR="$HOME/Library/Audio/Plug-Ins/VST3"
CLAP_DIR="$HOME/Library/Audio/Plug-Ins/CLAP"
mkdir -p "$VST3_DIR" "$CLAP_DIR"

for b in Dreamwarp.vst3 Dreamwarp.clap; do
  # Apple Silicon hosts refuse to load unsigned code: sign ad-hoc.
  codesign --force --deep --sign - "target/bundled/$b"
done

rm -rf "$VST3_DIR/Dreamwarp.vst3" "$CLAP_DIR/Dreamwarp.clap"
cp -R target/bundled/Dreamwarp.vst3 "$VST3_DIR/"
cp -R target/bundled/Dreamwarp.clap "$CLAP_DIR/"

echo "Installed:"
echo "  $VST3_DIR/Dreamwarp.vst3"
echo "  $CLAP_DIR/Dreamwarp.clap"
echo "In FL Studio: Options > Manage plugins > Find more plugins, then add Dreamwarp to a mixer slot."
