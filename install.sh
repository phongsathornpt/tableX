#!/bin/sh
set -eu

usage() {
  cat <<'EOF'
Install tableX from GitHub Releases.

Usage:
  install.sh [options]

Options:
  --version <tag>    Install a specific release tag (for example, v0.0.1)
  --bin-dir <dir>    Install the tableX binary/launcher to <dir> (default: ~/.local/bin)
  --uninstall        Remove tableX installed by this script
  -h, --help         Show this help message

Environment variables:
  TABLEX_REPO        GitHub repository in OWNER/REPOSITORY form (default: phongsathornpt/tableX)
  TABLEX_VERSION     Same as --version
  TABLEX_BIN_DIR     Same as --bin-dir
EOF
}

require_cmd() {
  if ! command -v "$1" >/dev/null 2>&1; then
    echo "$1 is required to install tableX" >&2
    exit 1
  fi
}

validate_repo() {
  case "$1" in
    */*) ;;
    *) echo "TABLEX_REPO must be in OWNER/REPOSITORY form" >&2; exit 1 ;;
  esac
  case "$1" in
    *[!A-Za-z0-9_./-]*) echo "Invalid TABLEX_REPO value" >&2; exit 1 ;;
  esac
}

normalize_version() {
  ver=$1
  if [ -z "$ver" ] || [ "$ver" = "latest" ]; then
    printf ''
    return
  fi
  case "$ver" in
    *[!A-Za-z0-9._+-]*)
      echo "Invalid version value: $ver" >&2
      exit 1
      ;;
  esac
  case "$ver" in
    v*) printf '%s' "$ver" ;;
    *) printf 'v%s' "$ver" ;;
  esac
}

path_contains() {
  case ":${PATH:-}:" in
    *":$1:"*) return 0 ;;
    *) return 1 ;;
  esac
}

uninstall_tablex() {
  os=$(uname -s)
  bin_dir=${TABLEX_BIN_DIR:-$HOME/.local/bin}
  data_home=${XDG_DATA_HOME:-$HOME/.local/share}
  applications_dir="$data_home/applications"

  rm -f "$bin_dir/tableX"
  if [ "$os" = "Darwin" ]; then
    rm -rf "$HOME/Applications/tableX.app"
    printf 'Removed tableX from %s and %s/Applications/tableX.app\n' "$bin_dir/tableX" "$HOME"
  else
    rm -f "$applications_dir/tablex.desktop"
    if command -v update-desktop-database >/dev/null 2>&1 && [ -d "$applications_dir" ]; then
      update-desktop-database "$applications_dir" >/dev/null 2>&1 || true
    fi
    printf 'Removed %s/tableX and %s/tablex.desktop\n' "$bin_dir" "$applications_dir"
  fi
}

version=${TABLEX_VERSION:-}
bin_dir=${TABLEX_BIN_DIR:-$HOME/.local/bin}
uninstall=0

while [ $# -gt 0 ]; do
  case "$1" in
    -h|--help)
      usage
      exit 0
      ;;
    --version)
      if [ $# -lt 2 ]; then
        echo "--version requires an argument" >&2
        exit 1
      fi
      version=$2
      shift 2
      ;;
    --version=*)
      version=${1#*=}
      shift
      ;;
    --bin-dir)
      if [ $# -lt 2 ]; then
        echo "--bin-dir requires an argument" >&2
        exit 1
      fi
      bin_dir=$2
      shift 2
      ;;
    --bin-dir=*)
      bin_dir=${1#*=}
      shift
      ;;
    --uninstall)
      uninstall=1
      shift
      ;;
    *)
      echo "Unknown option: $1" >&2
      usage >&2
      exit 1
      ;;
  esac
done

if [ "$uninstall" -eq 1 ]; then
  TABLEX_BIN_DIR="$bin_dir"
  uninstall_tablex
  exit 0
fi

# Set TABLEX_REPO when installing from a fork or a different release repository.
repository=${TABLEX_REPO:-phongsathornpt/tableX}
validate_repo "$repository"
version=$(normalize_version "$version")

os=$(uname -s)
machine=$(uname -m)
case "$os:$machine" in
  Darwin:arm64|Darwin:aarch64) asset=tablex-macos-aarch64.tar.gz; platform=macos ;;
  Darwin:x86_64) asset=tablex-macos-x86_64.tar.gz; platform=macos ;;
  Linux:x86_64|Linux:amd64) asset=tablex-linux-x86_64.tar.gz; platform=linux ;;
  Linux:aarch64|Linux:arm64) asset=tablex-linux-aarch64.tar.gz; platform=linux ;;
  *) echo "tableX installer does not support $os ($machine) yet" >&2; exit 1 ;;
esac

require_cmd curl
require_cmd tar
require_cmd awk
if [ "$platform" = macos ]; then
  require_cmd find
  require_cmd ditto
else
  require_cmd install
fi

temporary_dir=$(mktemp -d "${TMPDIR:-/tmp}/tablex-install.XXXXXX")
trap 'rm -rf "$temporary_dir"' EXIT HUP INT TERM

if [ -n "$version" ]; then
  release_url="https://github.com/$repository/releases/download/$version"
else
  release_url="https://github.com/$repository/releases/latest/download"
fi

curl --proto '=https' --tlsv1.2 --fail --location --retry 3 --silent --show-error \
  "$release_url/$asset" -o "$temporary_dir/$asset"
curl --proto '=https' --tlsv1.2 --fail --location --retry 3 --silent --show-error \
  "$release_url/SHA256SUMS" -o "$temporary_dir/SHA256SUMS"

expected_hash=$(awk -v name="$asset" '$2 == name { print $1 }' "$temporary_dir/SHA256SUMS")
if [ -z "$expected_hash" ]; then
  echo "No checksum found for $asset in the release" >&2
  exit 1
fi
if command -v sha256sum >/dev/null 2>&1; then
  actual_hash=$(sha256sum "$temporary_dir/$asset" | awk '{ print $1 }')
elif command -v shasum >/dev/null 2>&1; then
  actual_hash=$(shasum -a 256 "$temporary_dir/$asset" | awk '{ print $1 }')
else
  echo "sha256sum or shasum is required to verify the download" >&2
  exit 1
fi
if [ "$expected_hash" != "$actual_hash" ]; then
  echo "Checksum verification failed for $asset" >&2
  exit 1
fi

mkdir "$temporary_dir/extracted"
tar -xzf "$temporary_dir/$asset" -C "$temporary_dir/extracted"

if [ "$platform" = macos ]; then
  app_path=$(find "$temporary_dir/extracted" -maxdepth 2 -type d -name '*.app' -print -quit)
  if [ -z "$app_path" ]; then
    echo "The release archive does not contain a macOS app bundle" >&2
    exit 1
  fi
  applications_dir="$HOME/Applications"
  mkdir -p "$applications_dir" "$bin_dir"
  app_name=$(basename "$app_path")
  rm -rf "${applications_dir:?}/${app_name:?}"
  ditto "$app_path" "$applications_dir/$app_name"
  cat > "$bin_dir/tableX" <<EOF
#!/bin/sh
set -eu
app_path="\${TABLEX_APP_PATH:-\$HOME/Applications/$app_name}"
exec open -a "\$app_path" --args "\$@"
EOF
  chmod 0755 "$bin_dir/tableX"
  printf 'Installed %s to %s\n' "$app_name" "$applications_dir"
  printf 'Installed the tableX launcher to %s/tableX\n' "$bin_dir"
else
  binary_path="$temporary_dir/extracted/tableX"
  if [ ! -f "$binary_path" ]; then
    echo "The release archive does not contain the tableX executable" >&2
    exit 1
  fi
  data_home=${XDG_DATA_HOME:-$HOME/.local/share}
  applications_dir="$data_home/applications"
  mkdir -p "$bin_dir" "$applications_dir"
  install -m 0755 "$binary_path" "$bin_dir/tableX"
  cat > "$applications_dir/tablex.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=tableX
Comment=PostgreSQL database management
Exec="$bin_dir/tableX"
Terminal=false
Categories=Development;Database;
EOF
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$applications_dir" >/dev/null 2>&1 || true
  fi
  printf 'Installed tableX to %s/tableX\n' "$bin_dir"
  printf 'Installed desktop entry to %s/tablex.desktop\n' "$applications_dir"
fi

if ! path_contains "$bin_dir"; then
  printf 'Make sure %s is in your PATH to launch it from a terminal.\n' "$bin_dir"
fi
