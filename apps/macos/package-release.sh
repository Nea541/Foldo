#!/bin/bash
# Build a Finder-visible Foldo bundle and a compatibility archive for older updaters.
set -euo pipefail
cd "$(dirname "$0")/../.."
app=apps/macos/build/Kite.app
version=$(plutil -extract KiteBuildVersion raw "$app/Contents/Info.plist")
tag="v$version"
[[ "$tag" == "${KITE_RELEASE_TAG:-$tag}" && "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] || exit 1
mkdir -p dist
temp=$(mktemp -d)
trap 'rm -rf "$temp"' EXIT
ditto "$app" "$temp/Foldo.app"
codesign --verify --deep --strict "$temp/Foldo.app"
ditto -c -k --sequesterRsrc --keepParent "$temp/Foldo.app" "dist/Foldo-$tag-macOS-arm64.zip"
ditto -c -k --sequesterRsrc --keepParent "$app" "dist/Kite-$tag-macOS-arm64.zip"
(cd dist && shasum -a 256 "Foldo-$tag-macOS-arm64.zip" "Kite-$tag-macOS-arm64.zip") > dist/SHA256SUMS-macos.txt
