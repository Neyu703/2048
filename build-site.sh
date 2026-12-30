#!/bin/sh
# Puts the start page and the three built versions beside each other in `dist/`.
set -eu
cd "$(dirname "$0")"
build=$(git rev-parse HEAD)
files="['./', 'compare/', 'manifest.webmanifest', 'icon-180.png', 'icon-192.png', 'rust/icon-512.png', 'blood/icon-512.png', 'react/icon-512.png']"
rm -rf dist
cp -r site dist
for version in rust blood react; do cp -r "$version/dist" "dist/$version"; done
sed -e "s/__NAME__/2048-start/" -e "s/__BUILD__/$build/" -e "s|__FILES__|$files|" shared/sw.js > dist/sw.js
