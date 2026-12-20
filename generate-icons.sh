#!/bin/bash
# Regenerates all app icons (src-tauri/icons) from the 1024px source artwork.
set -e
npx tauri icon assets/icons/png/1024x1024.png
rm -rf src-tauri/icons/android src-tauri/icons/ios   # mobile targets are not used
