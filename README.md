# tableX

tableX is a Rust desktop database management application for PostgreSQL built with
GPUI. It provides saved connections with OS keychain password storage and TLS
controls, database and schema/table browsing, an inline-editable data grid with
sorting and column filters, and a docked SQL console.

## Install

After a tagged release is published, download the macOS `.dmg` or Linux `.deb`
from the [Releases page](https://github.com/phongsathornpt/tableX/releases).
Each release also includes checksummed archives for the one-line installer.

The installer supports Apple Silicon and Intel Macs, plus x86_64 and ARM64 Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/phongsathornpt/tableX/main/install.sh | sh
```

To pin a specific release tag (for example `v0.0.2`), pass `--version` or
`TABLEX_VERSION` (you can also download `install.sh` directly from a GitHub
Release's assets, customize `--bin-dir` / `TABLEX_BIN_DIR`, override the source
repository with `TABLEX_REPO`, view options with `--help`, or remove an install
with `--uninstall`):

```sh
curl -fsSL https://github.com/phongsathornpt/tableX/releases/download/v0.0.2/install.sh | sh -s -- --version v0.0.2
```

The script checks the downloaded archive against the release's `SHA256SUMS`
before installing. macOS apps are installed to `~/Applications`, with a
`tableX` terminal launcher under `~/.local/bin` (or `TABLEX_BIN_DIR`). Linux
installs the executable under `~/.local/bin` (or `TABLEX_BIN_DIR`) and adds a
desktop entry under `${XDG_DATA_HOME:-~/.local/share}/applications`. On macOS
and Linux, ensure the install directory is on your `PATH` to launch tableX from
a terminal.

Linux password storage uses the system Secret Service. A compatible keyring
service, such as GNOME Keyring or KDE Wallet, should be available in the
desktop session. The Linux desktop also needs working X11 or Wayland and GPU
drivers.

## Build from source

Install Rust using [rustup](https://rustup.rs/), then run the project checks and
build commands:

```sh
make verify
make build-release
```

On Linux, install the GPUI build dependencies used by the release workflow
before building. Run the app with `cargo run` or use `make run`.

## Releases

Push a version tag matching `Cargo.toml` (for example `v0.0.2`, via `make tag`
and `make push-tag`) to run `.github/workflows/release.yml`. Pushes to `main`
and pull requests also run `.github/workflows/ci.yml`. The release workflow runs
formatting, checking, Clippy, unit tests, and installer checks, then packages
macOS Apple Silicon, macOS Intel, Linux x86_64, and Linux ARM64 builds. It
publishes `.dmg`, `.deb`, installer archives, `install.sh`, and `SHA256SUMS` to
a GitHub Release.

The current workflow does not sign or notarize the macOS app. Until Apple
Developer ID signing and notarization are added, Gatekeeper may require users
to approve the downloaded app manually. Do not describe those artifacts as
notarized.
