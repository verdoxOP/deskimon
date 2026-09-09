#!/usr/bin/env bash
# CyberPet setup helper: checks dependencies and prints the manual steps
# that require privileges this script won't take on its own (group
# membership, editing your Hyprland config).
set -euo pipefail

echo "== CyberPet setup =="

missing=()
for bin in playerctl pactl node npm cargo; do
  if ! command -v "$bin" >/dev/null 2>&1; then
    missing+=("$bin")
  fi
done

if [ ${#missing[@]} -gt 0 ]; then
  echo "Missing required tools: ${missing[*]}"
  echo "On Arch/CachyOS:"
  echo "  sudo pacman -S --needed playerctl pipewire-pulse nodejs npm rustup"
  exit 1
fi
echo "[ok] playerctl, pactl, node, npm, cargo found"

if command -v hyprctl >/dev/null 2>&1; then
  echo "[ok] hyprctl found — fullscreen auto-hide and window rules will work"
else
  echo "[warn] hyprctl not found — fullscreen auto-hide disabled, and the"
  echo "       window-rule snippet in hypr/cyberpet.conf won't apply. The"
  echo "       rest of the app (typing/music/VC reactions) still works on"
  echo "       any Wayland compositor."
fi

if groups "$USER" | grep -qw input; then
  echo "[ok] $USER is already in the 'input' group (evdev typing detection will work)"
else
  echo "[action required] $USER is NOT in the 'input' group."
  echo "  Typing detection reads /dev/input/event*, which requires this group."
  echo "  Run:"
  echo "    sudo usermod -aG input \$USER"
  echo "  then log out and back in (group membership only applies to new sessions)."
fi

echo
echo "Installing JS dependencies..."
cd "$(dirname "$0")/.."
npm install

echo
echo "Setup checks done. Next steps:"
echo "  1. Dev run:   npm run tauri dev"
echo "  2. Release:   npm run tauri build   (binary lands in src-tauri/target/release/cyberpet)"
echo "  3. Add 'source = $(pwd)/hypr/cyberpet.conf' to ~/.config/hypr/hyprland.conf"
echo "  4. Add an exec-once line for the built binary to autostart it (see hypr/cyberpet.conf)"
