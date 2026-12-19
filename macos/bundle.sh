#!/usr/bin/env bash
# Builds target/macos/Dictator.app for Apple silicon and Intel, and zips it into target/macos/Dictator-macos.zip.
set -euo pipefail

cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
targets=(aarch64-apple-darwin x86_64-apple-darwin)
out=target/macos
app=$out/Dictator.app

export MACOSX_DEPLOYMENT_TARGET=13.0
binaries=()
for target in "${targets[@]}"; do
  cargo build --release --locked --target "$target"
  binaries+=("target/$target/release/dictator")
done

rm -rf "$out"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create -output "$app/Contents/MacOS/dictator" "${binaries[@]}"
sed "s/@VERSION@/$version/g" macos/Info.plist > "$app/Contents/Info.plist"
cp macos/Dictator.icns "$app/Contents/Resources/"
codesign --force --sign - --identifier dev.dictator.Dictator "$app"
ditto -c -k --keepParent "$app" "$out/Dictator-macos.zip"
echo "$out/Dictator-macos.zip"
