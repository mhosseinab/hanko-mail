# Packaging and releases

A tag such as `v0.3.0` runs [.github/workflows/release.yml](../.github/workflows/release.yml). It builds
HankoMail for Linux and Windows (x64 and Arm64) and macOS (universal) and publishes one GitHub Release with:

- the installers and `SHA256SUMS`;
- the signed update files and `latest.json`, which the in-app updater reads from the latest release;
- a flat apt repository (`Packages`, `Release`, `InRelease`, `hankomail.gpg`), which apt reads from
  `releases/latest/download/`.

The Microsoft Store package is not a release asset: it is kept as an artifact of the workflow run.

Started by hand (Actions → Release → Run workflow), it builds the installers and publishes nothing.

## Making a release

1. Bump the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`, and
   refresh `src-tauri/Cargo.lock` (any `cargo` command does).
2. Add the release to `CHANGELOG.md`.
3. Commit, push `main`, then push the tag: `git tag v0.3.0 && git push origin v0.3.0`.
4. For the Store: download `store-msix-x86_64` and `store-msix-aarch64` from the workflow run and submit both in Partner Center.

## Repository settings

Names only; the values live in GitHub (Settings → Secrets and variables → Actions).

| Name | Kind | What it is | Without it |
| --- | --- | --- | --- |
| `GOOGLE_CLIENT_ID` | variable | Gmail desktop OAuth client ([oauth-setup.md](oauth-setup.md)) | Gmail sign-in needs a client entered in Settings |
| `GOOGLE_CLIENT_SECRET` | secret | Its desktop "secret", shipped in the app | as above |
| `MICROSOFT_CLIENT_ID` | variable | Outlook app registration | Outlook sign-in needs a client entered in Settings |
| `TAURI_SIGNING_PRIVATE_KEY` | secret | Signs the update files (no password) | the release fails |
| `GPG_PRIVATE_KEY` | secret | Signs the apt repository | the release fails |
| `GPG_KEY_ID` | variable | That key's fingerprint | the release fails |
| `MSIX_IDENTITY_NAME` | variable | Partner Center → Product identity → Package/Identity/Name | no Store package |
| `MSIX_PUBLISHER` | variable | Package/Identity/Publisher (`CN=…`) | no Store package |
| `MSIX_PUBLISHER_DISPLAY_NAME` | variable | Package/Properties/PublisherDisplayName | no Store package |
| `MACOS_CERT_P12_BASE64` | secret | Developer ID Application certificate, `.p12`, base64 | the Mac app is ad-hoc signed |
| `MACOS_CERT_PASSWORD` | secret | The `.p12` password | as above |
| `APPLE_API_KEY_P8_BASE64` | secret | App Store Connect API key (`AuthKey_….p8`), base64 | as above |
| `APPLE_API_KEY_ID` | secret | That key's ID | as above |
| `APPLE_API_ISSUER_ID` | secret | Issuer ID, above the keys table in App Store Connect → Integrations | as above |
| `SIGNPATH_POLICY` | variable | SignPath signing policy (optional) | the Windows installer is unsigned |
| `SIGNPATH_API_TOKEN` | secret | SignPath API token (optional) | as above |

## Keys

- **Updater key.** The public half is `plugins.updater.pubkey` in `src-tauri/tauri.conf.json`. An
  installed copy accepts only updates signed with the matching private key, so losing it means every
  installed copy has to be reinstalled by hand. Keep a backup of it outside GitHub.
- **apt key.** Users import its public half (`hankomail.gpg`, published with every release). A new key
  means every apt user has to import it again.
- **Apple certificate.** A `.p12` with a forgotten password cannot be opened; make a new Developer ID
  Application certificate instead and update both secrets.

## Per platform

- **Linux**: `.deb`, `.rpm` and an AppImage. apt users update with the system; the AppImage updates
  itself; rpm users install the newer file.
- **Windows**: an NSIS installer on the release (unsigned unless SignPath is set up) and an unsigned
  MSIX for the Microsoft Store, which signs it after certification. A Store copy never checks for
  updates itself: the Store updates it.
- **macOS**: one universal `.dmg`. With the Apple secrets Tauri signs, notarizes and staples it;
  without them it gets an ad-hoc signature and Gatekeeper asks the user to allow it once.
