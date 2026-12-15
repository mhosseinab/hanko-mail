#!/usr/bin/env bash
# Write latest.json: the small file, attached to each GitHub Release, that every HankoMail downloads to learn
# whether a newer version exists (src-tauri/src/updates.rs), and that the in-app
# updater reads to find the signed update for its system.
#
#   scripts/make-update-manifest.sh <version> <dir-with-release-files> <output-file>
#
# The directory must hold the AppImage and the Windows setup .exe for x64 and Arm64, and the
# macOS .app.tar.gz, each with its <file>.sig next to it (made by `tauri signer sign`).
# Needs: jq.
set -euo pipefail

if [ $# -ne 3 ]; then
  echo "usage: $0 <version> <dir-with-release-files> <output-file>" >&2
  exit 2
fi
version=$1
dir=$(cd "$2" && pwd)
out=$3
base="https://github.com/mhosseinab/hanko-mail/releases/download/v$version"
root=$(cd "$(dirname "$0")/.." && pwd)

one() { # the single file matching a pattern, with its signature
  local pattern=$1 found
  shopt -s nullglob
  found=("$dir"/$pattern)
  [ ${#found[@]} -eq 1 ] || { echo "$0: expected exactly one $pattern in $dir, found ${#found[@]}" >&2; exit 1; }
  [ -s "${found[0]}.sig" ] || { echo "$0: ${found[0]} has no signature" >&2; exit 1; }
  basename "${found[0]}"
}
appimage=$(one '*_amd64.AppImage')
appimage_arm=$(one '*_aarch64.AppImage')
windows=$(one '*_x64-setup.exe')
windows_arm=$(one '*_arm64-setup.exe')
macos=$(one '*.app.tar.gz')

# One line about the release: the bullet points of its CHANGELOG section.
notes=$(awk -v v="## $version" '$0 == v {on = 1; next} /^## / {on = 0} on && /^- / {sub(/^- /, ""); printf "%s ", $0}' "$root/CHANGELOG.md" | sed 's/`//g; s/ *$//' | cut -c1-280)

jq -n \
  --arg version "$version" \
  --arg notes "$notes" \
  --arg date "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
  --arg base "$base" \
  --arg appimage "$appimage" --arg appimage_sig "$(cat "$dir/$appimage.sig")" \
  --arg appimage_arm "$appimage_arm" --arg appimage_arm_sig "$(cat "$dir/$appimage_arm.sig")" \
  --arg windows "$windows" --arg windows_sig "$(cat "$dir/$windows.sig")" \
  --arg windows_arm "$windows_arm" --arg windows_arm_sig "$(cat "$dir/$windows_arm.sig")" \
  --arg macos "$macos" --arg macos_sig "$(cat "$dir/$macos.sig")" \
  '{
    version: $version,
    notes: $notes,
    pub_date: $date,
    platforms: {
      "linux-x86_64":   { url: "\($base)/\($appimage)", signature: $appimage_sig },
      "linux-aarch64":  { url: "\($base)/\($appimage_arm)", signature: $appimage_arm_sig },
      "windows-x86_64": { url: "\($base)/\($windows)",  signature: $windows_sig },
      "windows-aarch64": { url: "\($base)/\($windows_arm)", signature: $windows_arm_sig },
      "darwin-aarch64": { url: "\($base)/\($macos)",    signature: $macos_sig },
      "darwin-x86_64":  { url: "\($base)/\($macos)",    signature: $macos_sig }
    }
  }' > "$out"
echo "wrote $out for version $version"
