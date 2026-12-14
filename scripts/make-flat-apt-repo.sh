#!/usr/bin/env bash
# Write the index files of a flat apt repository next to the .debs in a release folder.
#
#   HANKOMAIL_GPG_KEY=<key id or fingerprint> scripts/make-flat-apt-repo.sh <release-dir>
#
# Writes Packages, Packages.gz, Release, InRelease, Release.gpg and hankomail.gpg
# (the public key) into <release-dir>. Attached to a GitHub Release, they make
#   deb [signed-by=/usr/share/keyrings/hankomail.gpg] https://github.com/mhosseinab/hanko-mail/releases/latest/download/ ./
# a working apt source: releases/latest/download/<file> redirects to the newest
# release, and apt follows the redirect. Only the newest version is offered.
# Needs: apt-ftparchive (apt-utils), gpg, gzip. The secret key must be in the gpg
# keyring and have no passphrase.
set -euo pipefail

if [ $# -ne 1 ]; then
  echo "usage: HANKOMAIL_GPG_KEY=<key> $0 <release-dir>" >&2
  exit 2
fi
: "${HANKOMAIL_GPG_KEY:?set HANKOMAIL_GPG_KEY to the id or fingerprint of the signing key}"

cd "$1"
shopt -s nullglob
debs=(*.deb)
if [ ${#debs[@]} -ne 2 ]; then
  echo "$0: expected two .debs (amd64 and arm64) in $1, found ${#debs[@]}" >&2
  exit 1
fi

# Filename entries are "./<file>.deb", relative to the source URL.
apt-ftparchive packages . > Packages
gzip -9 -n -c Packages > Packages.gz

rm -f Release InRelease Release.gpg
release=$(mktemp)
trap 'rm -f "$release"' EXIT
apt-ftparchive \
  -o "APT::FTPArchive::Release::Origin=HankoMail" \
  -o "APT::FTPArchive::Release::Label=HankoMail" \
  -o "APT::FTPArchive::Release::Architectures=amd64 arm64" \
  -o "APT::FTPArchive::Release::Description=HankoMail packages" \
  release . > "$release"
install -m 644 "$release" Release

sign=(gpg --batch --yes --local-user "$HANKOMAIL_GPG_KEY" --digest-algo SHA256)
"${sign[@]}" --clearsign --output InRelease Release
"${sign[@]}" --armor --detach-sign --output Release.gpg Release
gpg --batch --yes --export "$HANKOMAIL_GPG_KEY" > hankomail.gpg
