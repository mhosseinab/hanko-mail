#!/usr/bin/env bash
# Debian Codex Cloud. Run without sudo from any directory. All tools live in this checkout.
set -euo pipefail
cd "$(dirname "$0")/.."
base=$PWD/.cloud
usr=$base/sysroot/usr
arch=$(gcc -print-multiarch)
lib=$usr/lib/$arch
export CARGO_HOME=$base/cargo RUSTUP_HOME=$base/rustup
export CARGO_TARGET_DIR=$PWD/src-tauri/target
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4}
export CARGO_NET_RETRY=${CARGO_NET_RETRY:-6}
RUSTUP_TOOLCHAIN=$(sed -n 's/^rust-version = "\([^"]*\)"/\1/p' src-tauri/Cargo.toml)
export RUSTUP_TOOLCHAIN
binary=$base/bin/hankomail

install_libraries() {
  local cache=$base/apt link target deb
  local packages=(libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev
    librsvg2-dev libssl-dev libxdo-dev libdbus-1-dev pkg-config
    xvfb xauth dbus-daemon gnome-keyring proot libjemalloc2)
  local options=(-o "Dir::State::lists=$cache/lists" -o "Dir::Cache=$cache"
    -o "Dir::Cache::archives=$cache/archives" -o "Dir::Log=$cache"
    -o "Dir::State::extended_states=$cache/extended_states" -o Acquire::Languages=none -o Debug::NoLocking=true)
  # APT verifies signed indexes and package hashes. Never run package maintainer scripts.
  local stamp
  stamp=$(printf '%s\n' "$arch" "${packages[@]}" | sha256sum | cut -d' ' -f1)
  if [[ -f $base/sysroot/.ready-$stamp ]]; then return; fi
  mkdir -p "$cache"/{lists,archives}/partial "$base/sysroot"
  apt-get "${options[@]}" update
  apt-get "${options[@]}" --download-only --no-install-recommends --no-remove -y install "${packages[@]}"
  for deb in "$cache"/archives/*.deb; do
    [[ -f $deb ]] && dpkg-deb -x "$deb" "$base/sysroot"
  done
  # The -dev symlinks sometimes point to a runtime already supplied by the host.
  for link in "$lib"/*.so; do
    if [[ -L $link && ! -e $link ]]; then
      target=$(readlink "$link")
      if [[ -f /usr/lib/$arch/$target ]]; then ln -sfn "/usr/lib/$arch/$target" "$link"; fi
    fi
  done
  touch "$base/sysroot/.ready-$stamp"
}

install_rust() {
  if [[ ! -x $CARGO_HOME/bin/rustup ]]; then
    curl -fsSL --retry 3 https://sh.rustup.rs -o "$base/rustup.sh"
    sh "$base/rustup.sh" -y --no-modify-path --profile minimal --default-toolchain "$RUSTUP_TOOLCHAIN"
  elif ! "$CARGO_HOME/bin/rustup" which --toolchain "$RUSTUP_TOOLCHAIN" rustc >/dev/null 2>&1; then
    "$CARGO_HOME/bin/rustup" toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal --no-self-update
  fi
  # Keep the development build small enough for a four-core cloud worker.
  cat > "$CARGO_HOME/config.toml" <<'TOML'
[profile.dev]
debug = 0
[profile.dev.package."*"]
opt-level = 0
TOML
}

activate() {
  export HOME=$base/home
  export PATH="$CARGO_HOME/bin:$usr/bin:$PATH"
  export PKG_CONFIG_PATH="$lib/pkgconfig:$usr/share/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
  export LD_LIBRARY_PATH="$lib:$usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
  export LIBRARY_PATH="$lib:$usr/lib${LIBRARY_PATH:+:$LIBRARY_PATH}"
  export CPATH="$usr/include:$usr/include/$arch${CPATH:+:$CPATH}"
  export XDG_DATA_DIRS="$usr/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
}

setup() {
  for tool in node pnpm curl gcc g++ make perl openssl apt-get dpkg-deb; do
    command -v "$tool" >/dev/null || { echo "Missing cloud prerequisite: $tool" >&2; exit 1; }
  done
  node -e 'if (+process.versions.node.split(".")[0] < 22) throw Error("Node 22 or newer required")'
  mkdir -p "$base/home"
  install_libraries
  activate
  install_rust
  rustc --version
  pkg-config --modversion webkit2gtk-4.1 gtk+-3.0 ayatana-appindicator3-0.1 dbus-1
  CI=true pnpm install --frozen-lockfile
  cargo fetch --locked --manifest-path src-tauri/Cargo.toml --target "$(rustc -vV | sed -n 's/^host: //p')"
}

build() {
  pnpm tauri build --debug --no-bundle --ci -- --locked
  # cargo test may replace target/debug/hankomail with a build expecting Vite.
  mkdir -p "$base/bin"
  install -m 700 "$CARGO_TARGET_DIR/debug/hankomail" "$binary"
  "$binary" --version
}

case ${1:-init} in
  init) setup; build; scripts/cloud-desktop.sh smoke ;;
  setup) setup ;;
  build) activate; build ;;
  test)
    activate
    # The attachment permission test checks that its parent keeps its original mode.
    # Give fixtures a distinct parent mode inside a private directory.
    export TMPDIR=$base/test-tmp
    mkdir -p -m 700 "$TMPDIR"
    umask 0027
    shift
    exec cargo test --locked --manifest-path src-tauri/Cargo.toml "$@"
    ;;
  exec) shift; activate; exec "$@" ;;
  run|smoke) activate; exec scripts/cloud-desktop.sh "$1" ;;
  *) echo "Usage: $0 [init|setup|build|run|smoke|test [ARGS]|exec COMMAND ...]" >&2; exit 2 ;;
esac
