#!/bin/sh
# Add HankoMail, with its logo, to the applications menu and dock of the current
# user. It starts the release build in this folder (`pnpm tauri build` first).
# Installing the .deb package does the same for all users; this needs no sudo.
# Run with "remove" to undo.
set -e
root=$(cd "$(dirname "$0")/.." && pwd)
data="${XDG_DATA_HOME:-$HOME/.local/share}"
entry="$data/applications/hankomail.desktop"

if [ "$1" = "remove" ]; then
  rm -f "$entry" "$data"/icons/hicolor/*/apps/hankomail.png
  # Refresh the indexes too: a stale one keeps pointing the desktop at the removed
  # icons, which hides the icon of a packaged HankoMail installed later.
  update-desktop-database "$data/applications" 2>/dev/null || true
  gtk-update-icon-cache -q -f -t "$data/icons/hicolor" 2>/dev/null || true
  echo "Launcher removed."
  exit 0
fi

binary="$root/src-tauri/target/release/hankomail"
[ -x "$binary" ] || { echo "Build the app first: pnpm tauri build --bundles deb" >&2; exit 1; }

install -Dm644 "$root/src-tauri/icons/32x32.png" "$data/icons/hicolor/32x32/apps/hankomail.png"
install -Dm644 "$root/src-tauri/icons/128x128.png" "$data/icons/hicolor/128x128/apps/hankomail.png"
install -Dm644 "$root/src-tauri/icons/128x128@2x.png" "$data/icons/hicolor/256x256/apps/hankomail.png"
install -Dm644 "$root/src-tauri/icons/icon.png" "$data/icons/hicolor/512x512/apps/hankomail.png"

mkdir -p "$data/applications"
cat > "$entry" <<EOF
[Desktop Entry]
Type=Application
Name=HankoMail
Comment=An open-source desktop mail client
Exec=$binary
Icon=hankomail
StartupWMClass=hankomail
Categories=Office;Network;Email;
Terminal=false
EOF
update-desktop-database "$data/applications" 2>/dev/null || true
gtk-update-icon-cache -q -t "$data/icons/hicolor" 2>/dev/null || true
echo "HankoMail is now in your applications menu."
