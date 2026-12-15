#!/usr/bin/env bash
# latest.json must send every system and processor to its own update file, and must not be
# written when one is missing. Uses empty files with made-up signatures.
set -euo pipefail
cd "$(dirname "$0")/.."
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT

for file in hankomail_9.9.9_amd64.AppImage hankomail_9.9.9_aarch64.AppImage \
  HankoMail_9.9.9_x64-setup.exe HankoMail_9.9.9_arm64-setup.exe HankoMail_9.9.9_universal.app.tar.gz; do
  touch "$dir/$file"
  echo "signature of $file" > "$dir/$file.sig"
done

scripts/make-update-manifest.sh 9.9.9 "$dir" "$dir/latest.json"
diff - <(jq -r '.platforms | to_entries[] | "\(.key) \(.value.url | split("/") | last) \(.value.signature)"' "$dir/latest.json") <<'EXPECTED'
linux-x86_64 hankomail_9.9.9_amd64.AppImage signature of hankomail_9.9.9_amd64.AppImage
linux-aarch64 hankomail_9.9.9_aarch64.AppImage signature of hankomail_9.9.9_aarch64.AppImage
windows-x86_64 HankoMail_9.9.9_x64-setup.exe signature of HankoMail_9.9.9_x64-setup.exe
windows-aarch64 HankoMail_9.9.9_arm64-setup.exe signature of HankoMail_9.9.9_arm64-setup.exe
darwin-aarch64 HankoMail_9.9.9_universal.app.tar.gz signature of HankoMail_9.9.9_universal.app.tar.gz
darwin-x86_64 HankoMail_9.9.9_universal.app.tar.gz signature of HankoMail_9.9.9_universal.app.tar.gz
EXPECTED

rm "$dir/HankoMail_9.9.9_arm64-setup.exe"
if scripts/make-update-manifest.sh 9.9.9 "$dir" "$dir/latest.json" 2> /dev/null; then
  echo "a release without the Arm64 Windows installer was accepted" >&2
  exit 1
fi
echo "update manifest: ok"
