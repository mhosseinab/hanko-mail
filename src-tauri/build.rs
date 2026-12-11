fn main() {
    // Rebuild cached binaries when a maintainer adds or changes the desktop clients.
    for key in [
        "HANKOMAIL_GOOGLE_CLIENT_ID",
        "HANKOMAIL_GOOGLE_CLIENT_SECRET",
        "HANKOMAIL_MICROSOFT_CLIENT_ID",
    ] {
        println!("cargo:rerun-if-env-changed={key}");
    }
    tauri_build::build()
}
