//! Knowing when a newer HankoMail exists, and installing it where the app can.
//!
//! Each GitHub Release carries one small file, `latest.json`, with the newest
//! version. The app downloads it at most a few times a day. The request carries
//! nothing about the user: no identifier, no version, no settings.
//!
//! What happens next depends on how HankoMail was installed:
//! - AppImage, Windows, macOS: the app can download and install the update itself.
//!   The update must carry a signature made with the HankoMail update key, whose
//!   public half is built into the app (tauri.conf.json), or it is refused.
//! - .deb: apt installs it from the flat repository on GitHub Releases; the app only says so.
//! - anything else (.rpm, run from a build folder): a link to the releases page.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

pub const MANIFEST: &str =
    "https://github.com/mhosseinab/hanko-mail/releases/latest/download/latest.json";

/// What the interface shows when a newer version exists.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(
    test,
    derive(ts_rs::TS),
    ts(export, export_to = "generated.ts", rename = "UpdateAvailable")
)]
#[serde(rename_all = "camelCase")]
pub struct Available {
    pub version: String,
    /// One line about the release, or empty.
    pub notes: String,
    /// "system" (apt installs it), "install" (the app can) or "download" (the releases page).
    #[cfg_attr(test, ts(type = "\"system\" | \"install\" | \"download\""))]
    pub how: &'static str,
    /// How it was installed: "deb", "rpm", "appimage", "dmg", "exe", "store" or "other".
    pub package: String,
}

#[derive(Deserialize)]
struct Manifest {
    version: String,
    #[serde(default)]
    notes: String,
}

/// The three numbers of a version such as "0.1.4"; None for anything else.
fn numbers(version: &str) -> Option<(u32, u32, u32)> {
    let mut parts = version
        .trim()
        .trim_start_matches('v')
        .split('.')
        .map(|p| p.parse::<u32>().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}

/// True when `latest` is a later version than `current`.
pub fn newer(latest: &str, current: &str) -> bool {
    matches!((numbers(latest), numbers(current)), (Some(l), Some(c)) if l > c)
}

/// How an installation of this kind gets a new version.
pub fn how(package: &str) -> &'static str {
    match package {
        "appimage" | "dmg" | "exe" => "install",
        "deb" => "system",
        _ => "download",
    }
}

pub fn method() -> &'static str {
    let package = package_kind();
    if checks_for_updates(&package) { how(&package) } else { "store" }
}

/// A recheck must still offer the version the user saw, from this project's release.
pub fn allowed_download(offered: &str, version: &str, url: &str) -> bool {
    offered == version && numbers(version).is_some() && url.starts_with(&format!(
        "https://github.com/mhosseinab/hanko-mail/releases/download/v{version}/"
    ))
}

/// Read the version file. The text comes from the internet, so it is cut to what is shown.
fn read(body: &str, current: &str, package: &str) -> Option<Available> {
    let manifest: Manifest = serde_json::from_str(body).ok()?;
    if !newer(&manifest.version, current) {
        return None;
    }
    let notes: String = manifest
        .notes
        .chars()
        .filter(|c| !c.is_control())
        .take(300)
        .collect();
    Some(Available {
        version: manifest.version.trim().trim_start_matches('v').to_string(),
        notes,
        how: how(package),
        package: package.to_string(),
    })
}

/// Ask whether a newer version exists. None when this one is current.
pub async fn check(current: &str) -> Result<Option<Available>> {
    let package = package_kind();
    if !checks_for_updates(&package) {
        return Ok(None);
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent("HankoMail")
        // GitHub answers the "latest" address with a redirect to the file itself.
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()?;
    let response = client.get(MANIFEST).send().await?;
    if !response.status().is_success() {
        return Err(Error(format!(
            "The update check answered {}.",
            response.status()
        )));
    }
    let body = response.text().await?;
    if body.len() > 64 * 1024 {
        return Err(Error("The update check returned too much.".into()));
    }
    Ok(read(&body, current, &package))
}

/// False for a copy whose store updates it, so the app neither offers nor installs one.
fn checks_for_updates(package: &str) -> bool {
    package != "store"
}

/// A Microsoft Store copy runs from the protected WindowsApps folder.
fn windows_kind(exe: &str) -> &'static str {
    if exe.to_lowercase().contains("\\windowsapps\\") {
        "store"
    } else {
        "exe"
    }
}

/// How this copy was installed: "deb", "rpm", "appimage", "flatpak", "dmg", "exe", "store"
/// or "other".
pub fn package_kind() -> String {
    if cfg!(target_os = "macos") {
        return "dmg".into();
    }
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    if cfg!(target_os = "windows") {
        return windows_kind(&exe).into();
    }
    let release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    describe(
        &release,
        &exe,
        std::env::var_os("APPIMAGE").is_some(),
        std::path::Path::new("/.flatpak-info").exists(),
    )
}

fn describe(os_release: &str, exe: &str, appimage: bool, flatpak: bool) -> String {
    let field = |name: &str| {
        os_release
            .lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
            .map(|value| value.trim().trim_matches('"').to_lowercase())
            .unwrap_or_default()
    };
    let family = format!("{} {}", field("ID"), field("ID_LIKE"));
    let pkg = if appimage {
        "appimage"
    } else if flatpak {
        "flatpak"
    } else if !exe.starts_with("/usr/") {
        "other" // run from a build folder or unpacked by hand
    } else if ["debian", "ubuntu"].iter().any(|f| family.contains(f)) {
        "deb"
    } else if ["fedora", "rhel", "suse", "centos"]
        .iter()
        .any(|f| family.contains(f))
    {
        "rpm"
    } else {
        "other"
    };
    pkg.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_how_this_copy_was_installed() {
        let ubuntu = "ID=ubuntu\nID_LIKE=debian\nVERSION_ID=\"24.04\"\n";
        assert_eq!(describe(ubuntu, "/usr/bin/hankomail", false, false), "deb");
        assert_eq!(
            describe(ubuntu, "/home/someone/build/hankomail", false, false),
            "other"
        );
        assert_eq!(
            describe(ubuntu, "/tmp/.mount_x/usr/bin/hankomail", true, false),
            "appimage"
        );
        assert_eq!(
            describe("ID=fedora\n", "/usr/bin/hankomail", false, false),
            "rpm"
        );
        assert_eq!(
            describe("ID=arch\n", "/usr/bin/hankomail", false, false),
            "other"
        );
        assert_eq!(describe("", "/usr/bin/hankomail", false, true), "flatpak");
    }

    #[test]
    fn download_requires_the_offered_version_and_our_github_release() {
        let url = "https://github.com/mhosseinab/hanko-mail/releases/download/v1.2.3/setup.exe";
        assert!(allowed_download("1.2.3", "1.2.3", url));
        assert!(!allowed_download("1.2.4", "1.2.3", url));
        assert!(!allowed_download("1.2.3", "1.2.3", &url.replace("github.com", "example.org")));
        assert!(!allowed_download("1.2.3", "1.2.3", &url.replace("v1.2.3", "v1.2.2")));
    }

    #[test]
    fn compares_versions_by_number() {
        assert!(newer("0.1.4", "0.1.3"));
        assert!(newer("0.2.0", "0.1.99"));
        assert!(newer("v1.0.0", "0.9.9"));
        assert!(newer("0.1.10", "0.1.9"), "not as text");
        for (latest, current) in [
            ("0.1.3", "0.1.3"),
            ("0.1.2", "0.1.3"),
            ("", "0.1.3"),
            ("latest", "0.1.3"),
            ("0.1", "0.1.3"),
            ("0.1.4.1", "0.1.3"),
            ("0.1.4-beta", "0.1.3"),
        ] {
            assert!(!newer(latest, current), "{latest} vs {current}");
        }
    }

    #[test]
    fn each_kind_of_installation_updates_its_own_way() {
        assert_eq!(how("deb"), "system");
        assert_eq!(how("rpm"), "download");
        assert_eq!(how("appimage"), "install");
        assert_eq!(how("exe"), "install");
        assert_eq!(how("dmg"), "install");
        assert_eq!(how("other"), "download");
    }

    #[test]
    fn a_store_copy_is_told_apart_and_never_checks() {
        let store = r"C:\Program Files\WindowsApps\HosseinA.HankoMail_0.3.99.0_x64__j03f1snbhqfxm\hankomail.exe";
        assert_eq!(windows_kind(store), "store");
        assert_eq!(windows_kind(r"C:\Program Files\HankoMail\hankomail.exe"), "exe");
        assert!(!checks_for_updates("store"), "the Store updates it");
        assert_eq!(how("store"), "download", "and it never installs one itself");
        for package in ["exe", "dmg", "deb", "appimage", "other"] {
            assert!(checks_for_updates(package), "{package}");
        }
    }

    /// Against the real server: `cargo test --lib updates -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn the_published_version_file_is_readable() {
        // The app chooses its encryption provider when it starts (lib.rs); a test must do the same.
        let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
        let found = check("0.0.1")
            .await
            .unwrap()
            .expect("a version newer than 0.0.1 is published");
        assert!(newer(&found.version, "0.0.1"));
    }

    /// Against the real server: every update file named in latest.json must carry a
    /// signature that the key built into the app accepts, exactly as the updater checks
    /// before installing. Run after a release: `cargo test --lib updates -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn published_updates_are_signed_with_the_key_in_the_app() {
        use base64::Engine;
        let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
        let text = |encoded: &str| {
            String::from_utf8(
                base64::engine::general_purpose::STANDARD
                    .decode(encoded.trim())
                    .unwrap(),
            )
            .unwrap()
        };
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let key = minisign_verify::PublicKey::decode(&text(
            config["plugins"]["updater"]["pubkey"].as_str().unwrap(),
        ))
        .unwrap();

        let client = reqwest::Client::new();
        let manifest: serde_json::Value = client
            .get(MANIFEST)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let platforms = manifest["platforms"].as_object().unwrap();
        for os in ["linux", "windows", "darwin"] {
            for arch in ["x86_64", "aarch64"] {
                let target = format!("{os}-{arch}");
                assert!(platforms.contains_key(&target), "missing {target}");
            }
        }
        assert_eq!(platforms["darwin-x86_64"], platforms["darwin-aarch64"], "one universal Mac update");
        let mut checked = std::collections::BTreeSet::new();
        for (platform, entry) in platforms {
            let url = entry["url"].as_str().unwrap();
            assert!(
                url.starts_with("https://github.com/mhosseinab/hanko-mail/releases/download/"),
                "{platform}: {url}"
            );
            if !checked.insert(url.to_string()) {
                continue; // the macOS file serves both processors
            }
            let file = client
                .get(url)
                .send()
                .await
                .unwrap()
                .error_for_status()
                .unwrap()
                .bytes()
                .await
                .unwrap();
            let signature =
                minisign_verify::Signature::decode(&text(entry["signature"].as_str().unwrap()))
                    .unwrap();
            key.verify(&file, &signature, true).unwrap_or_else(|e| {
                panic!("{platform}: {url} is not signed with the update key: {e}")
            });
            println!(
                "verified {platform}: {} ({} bytes)",
                url.rsplit('/').next().unwrap(),
                file.len()
            );
        }
        assert_eq!(
            checked.len(),
            5,
            "two AppImages, two Windows installers and one universal macOS archive"
        );
    }

    #[test]
    fn reads_the_version_file() {
        let found = read(
            r#"{"version":"0.2.0","notes":"Faster search.\nMore.","platforms":{}}"#,
            "0.1.3",
            "deb",
        )
        .unwrap();
        assert_eq!(
            found,
            Available {
                version: "0.2.0".into(),
                notes: "Faster search.More.".into(),
                how: "system",
                package: "deb".into()
            }
        );
        assert!(
            read(r#"{"version":"0.1.3"}"#, "0.1.3", "deb").is_none(),
            "already current"
        );
        assert!(read("not json", "0.1.3", "deb").is_none());
        assert_eq!(
            read(
                &format!(r#"{{"version":"9.0.0","notes":"{}"}}"#, "x".repeat(900)),
                "0.1.3",
                "exe"
            )
            .unwrap()
            .notes
            .len(),
            300
        );
    }
}
