# Installing HankoMail

All downloads are on the [latest release](https://github.com/mhosseinab/hanko-mail/releases/latest).
Checksums: [SHA256SUMS](https://github.com/mhosseinab/hanko-mail/releases/latest/download/SHA256SUMS).

## Linux

**Debian / Ubuntu** (apt source, updates arrive with system updates; only the latest release is served):

```bash
curl -fsSL https://github.com/mhosseinab/hanko-mail/releases/latest/download/hankomail.gpg | sudo tee /usr/share/keyrings/hankomail.gpg > /dev/null
```

```bash
echo "deb [signed-by=/usr/share/keyrings/hankomail.gpg] https://github.com/mhosseinab/hanko-mail/releases/latest/download/ ./" | sudo tee /etc/apt/sources.list.d/hankomail.list
```

```bash
sudo apt update && sudo apt install hankomail
```

**Fedora / dnf**: download `hankomail-<version>-1.x86_64.rpm` (on Arm, `.aarch64.rpm`), then run the command below. To update, install the newer rpm the same way.

```bash
sudo dnf install ./hankomail-*.rpm
```

**AppImage** (self-updating): download `hankomail_<version>_amd64.AppImage` (on Arm, `_aarch64.AppImage`) from the [latest release](https://github.com/mhosseinab/hanko-mail/releases/latest), `chmod +x`, run.

**Arch**: [hankomail-bin](https://aur.archlinux.org/packages/hankomail-bin) on the AUR (community-maintained).

## Windows

Windows 10/11, x64 or Arm64; tested on 11 with x64. Installs per user, no admin needed.

Get it from the [Microsoft Store](https://apps.microsoft.com/detail/9n8nfhf1g42v). The Store checks the app, so Windows shows no warning.

Or run `HankoMail_<version>_x64-setup.exe` (on Arm, `_arm64-setup.exe`) from the [latest release](https://github.com/mhosseinab/hanko-mail/releases/latest). The installer is unsigned, so SmartScreen may block it: **More info → Run anyway**.

## macOS

macOS 11+, universal binary; tested on Intel with macOS 14.

Open `HankoMail_<version>_universal.dmg` from the [latest release](https://github.com/mhosseinab/hanko-mail/releases/latest) and drag HankoMail to Applications. The app is signed, so it opens without a warning.

Windows and macOS builds update themselves.

## Uninstalling (Linux)

```bash
sudo apt remove hankomail    # or: sudo dnf remove hankomail
```

That leaves your data. To remove everything, quit HankoMail (tray → Quit) and run:

```bash
rm -rf ~/.local/share/org.hankomail.app            # encrypted database
rm -f ~/.config/autostart/hankomail.desktop         # autostart entry
secret-tool clear service HankoMail                 # passwords and the database key
```

`secret-tool` is in `libsecret-tools` (Debian/Ubuntu) or `libsecret` (Fedora). Mail on your providers' servers is untouched. Without the keyring key, any leftover database file can't be decrypted.

If you used `scripts/install-launcher.sh` from a checkout, undo it with `sh scripts/install-launcher.sh remove`.
