#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
./scripts/build.sh
(cd ../orvion-desktop && npm run mac)

mkdir -p build
stage=$(mktemp -d "$PWD/build/stage.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
bundle="$stage/Orvion Simulator"
mkdir -p "$bundle/apps"
cp target/release/orvion-simulator scripts/Start.command scripts/Web.command scripts/Cloud.command scripts/Storage.command scripts/Inference.command "$bundle/"
cp ../orvion-web/dist/orvion-demo.html ../orvion-desktop/dist/orvion-desktop.html ../orvion-operator/dist/orvion-operator.html "$bundle/apps/"
cp scripts/Start-RU.txt "$bundle/"
ditto "../orvion-desktop/src-tauri/target/release/bundle/macos/Orvion Desktop.app" "$bundle/Orvion Desktop.app"
codesign --force --sign - "$bundle/orvion-simulator"
codesign --verify --strict "$bundle/orvion-simulator"
codesign --verify --strict --deep "$bundle/Orvion Desktop.app"
archive="$PWD/build/Orvion-Simulator-0.5-Web-0.5-macOS-$(uname -m).zip"
ditto -c -k --keepParent --norsrc "$bundle" "$archive"
echo "$archive"
