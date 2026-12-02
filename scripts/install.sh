#!/usr/bin/env bash
# Builds Tenant Toolkit and installs it, or updates it, on Linux.
#
# For testing local changes; normal installs and updates come from GitHub
# releases. It builds the current version (--bump to increase it), then installs it:
#   - Debian/Ubuntu: builds a .deb and installs it with apt (asks for sudo)
#   - anything else: builds an AppImage into ~/.local/bin with a menu entry
# The packages are also copied to ./dist to share. Settings, saved sign-ins
# and the activity log are kept across updates.
#
# Usage: scripts/install.sh [--no-bump] [--version 1.2.3] [--build-only] [--appimage]
set -euo pipefail

cd "$(dirname "$0")/.."
root="$(pwd)"
bump=0; version=""; build_only=0; force_appimage=0
while [ $# -gt 0 ]; do
  case "$1" in
    --bump) bump=1 ;;
    --no-bump) bump=0 ;;
    --version) version="$2"; shift ;;
    --build-only) build_only=1 ;;
    --appimage) force_appimage=1 ;;
    -h|--help) sed -n '2,13p' "$0"; exit 0 ;;
    *) echo "Unknown option: $1" >&2; exit 1 ;;
  esac
  shift
done

step() { printf '\n\033[36m==> %s\033[0m\n' "$1"; }

command -v cargo >/dev/null || { echo "Rust is not installed. Install it from https://rustup.rs" >&2; exit 1; }
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/tenant-toolkit-target}"

if ! cargo tauri --version >/dev/null 2>&1; then
  step "Installing the Tauri CLI (one-off, takes a few minutes)"
  cargo install tauri-cli --version '^2' --locked
fi

# --- version
current="$(grep -m1 -E '^version *= *"[0-9]+\.[0-9]+\.[0-9]+"' Cargo.toml | sed -E 's/.*"(.*)".*/\1/')"
if [ -n "$version" ]; then
  [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Version must look like 1.2.3" >&2; exit 1; }
  new="$version"
elif [ "$bump" = 1 ]; then
  IFS=. read -r a b c <<<"$current"; new="$a.$b.$((c + 1))"
else
  new="$current"
fi
cp Cargo.toml /tmp/tenant-toolkit-Cargo.toml.bak
if [ "$new" != "$current" ]; then
  # Replace only the first version line ([package]).
  sed -i -E "0,/^version *= *\"[0-9.]+\"/s//version = \"$new\"/" Cargo.toml
fi
echo "Version: $current -> $new"

use_deb=0
if [ "$force_appimage" = 0 ] && command -v apt >/dev/null && command -v dpkg >/dev/null; then use_deb=1; fi

step "Building the release (first build takes several minutes)"
bundles="appimage"; [ "$use_deb" = 1 ] && bundles="deb"
extra=()
if [ -z "${TAURI_SIGNING_PRIVATE_KEY:-}" ]; then
  if [ -f "$HOME/.tauri/tenant-toolkit.key" ]; then
    export TAURI_SIGNING_PRIVATE_KEY="$(cat "$HOME/.tauri/tenant-toolkit.key")" TAURI_SIGNING_PRIVATE_KEY_PASSWORD=""
  else
    extra=(--config '{"bundle":{"createUpdaterArtifacts":false}}')
  fi
fi
if ! cargo tauri build --bundles "$bundles" "${extra[@]}"; then
  cp /tmp/tenant-toolkit-Cargo.toml.bak Cargo.toml
  echo "The build failed; the version number was left unchanged." >&2
  exit 1
fi

mkdir -p dist
bundle="$CARGO_TARGET_DIR/release/bundle"
if [ "$use_deb" = 1 ]; then
  pkg="$(ls -t "$bundle"/deb/*_"$new"_*.deb | head -n1)"
else
  pkg="$(ls -t "$bundle"/appimage/*_"$new"_*.AppImage | head -n1)"
fi
rm -f dist/*.deb dist/*.AppImage
cp "$pkg" dist/
echo "Package: $root/dist/$(basename "$pkg")"
[ "$build_only" = 1 ] && { echo "Done."; exit 0; }

step "Installing"
pkill -f tenant-toolkit 2>/dev/null || true
if [ "$use_deb" = 1 ]; then
  sudo apt install -y --reinstall "$root/dist/$(basename "$pkg")"
  echo "Installed Tenant Toolkit $new. Start it from your app menu."
else
  mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/512x512/apps"
  install -m 755 "$pkg" "$HOME/.local/bin/tenant-toolkit.AppImage"
  cp icons/icon.png "$HOME/.local/share/icons/hicolor/512x512/apps/tenant-toolkit.png"
  cat > "$HOME/.local/share/applications/tenant-toolkit.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Tenant Toolkit
Comment=Microsoft Graph admin utility
Exec=$HOME/.local/bin/tenant-toolkit.AppImage
Icon=tenant-toolkit
Categories=Utility;
Terminal=false
EOF
  echo "Installed Tenant Toolkit $new to ~/.local/bin. Start it from your app menu."
fi
echo "Run this script again any time to update."
