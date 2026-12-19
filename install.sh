#!/bin/sh
# Install the rpi CLI from GitHub Releases (Termux/Android and Linux).
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/troublescope/pi-rust/main/install.sh | sh
#   RPI_VERSION=v1.3.0 sh install.sh
set -eu

REPO="troublescope/pi-rust"

fail() {
  printf 'rpi install: %s\n' "$*" >&2
  exit 1
}

need() {
  command -v "$1" >/dev/null 2>&1 || fail "required command not found: $1"
}

need uname
need curl
need tar
need awk

IS_TERMUX=0
TARGET=""
if [ -n "${TERMUX_VERSION:-}" ] || [ "${PREFIX:-}" = /data/data/com.termux/files/usr ]; then
  IS_TERMUX=1
  PREFIX=${PREFIX:-/data/data/com.termux/files/usr}
  arch=$(uname -m)
  case "$arch" in
    aarch64|arm64) TARGET="aarch64-linux-android" ;;
    *) fail "unsupported Termux architecture: $arch (only aarch64/arm64 is supported)" ;;
  esac
else
  os=$(uname -s)
  [ "$os" = "Linux" ] || fail "unsupported platform: $os (Termux/Android and Linux are supported)"
  arch=$(uname -m)
  case "$arch" in
    x86_64|amd64) TARGET="x86_64-unknown-linux-gnu" ;;
    aarch64|arm64) TARGET="aarch64-unknown-linux-gnu" ;;
    *) fail "unsupported Linux architecture: $arch (x86_64 and aarch64 are supported)" ;;
  esac
fi

TAG="${RPI_VERSION:-}"
if [ -z "$TAG" ]; then
  latest_url=$(curl -fsSLI -o /dev/null -w '%{url_effective}' \
    "https://github.com/${REPO}/releases/latest" 2>/dev/null || true)
  case "$latest_url" in
    */tag/*) TAG="${latest_url##*/tag/}" ;;
  esac
fi
if [ -z "$TAG" ]; then
  latest_url=$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" 2>/dev/null | \
    sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1 || true)
  [ -n "$latest_url" ] && TAG="$latest_url"
fi
[ -n "$TAG" ] || fail "could not determine the latest release tag; set RPI_VERSION=vX.Y.Z"
case "$TAG" in
  v*) ;;
  *) TAG="v${TAG}" ;;
esac
case "$TAG" in
  *[!0-9A-Za-z.+~-]*|'') fail "invalid release tag: $TAG" ;;
esac

ASSET="rpi-${TAG}-${TARGET}.tar.gz"
BASE_URL="https://github.com/${REPO}/releases/download/${TAG}"
TMPBASE="${TMPDIR:-${PREFIX:-/}/tmp}"
tmp=$(mktemp -d "${TMPBASE%/}/rpi-install.XXXXXX") || fail "could not create a temporary directory"
trap 'rm -rf "$tmp"' 0 1 2 15

printf 'Downloading %s %s...\n' "$ASSET" "$TAG"
curl -fsSL -o "${tmp}/${ASSET}" "${BASE_URL}/${ASSET}" || fail "failed to download ${BASE_URL}/${ASSET}"
curl -fsSL -o "${tmp}/SHA256SUMS" "${BASE_URL}/SHA256SUMS" || fail "failed to download ${BASE_URL}/SHA256SUMS"

expected=$(awk -v file="$ASSET" '$2 == file { print $1; exit }' "${tmp}/SHA256SUMS")
[ -n "$expected" ] || fail "no checksum entry for ${ASSET} in SHA256SUMS"
if command -v sha256sum >/dev/null 2>&1; then
  actual=$(sha256sum "${tmp}/${ASSET}" | awk '{ print $1 }')
elif command -v shasum >/dev/null 2>&1; then
  actual=$(shasum -a 256 "${tmp}/${ASSET}" | awk '{ print $1 }')
else
  fail "no sha256sum or shasum command available to verify the download"
fi
[ "$actual" = "$expected" ] || fail "checksum mismatch for ${ASSET} (expected ${expected}, got ${actual})"

mkdir -p "${tmp}/extract"
tar -xzf "${tmp}/${ASSET}" -C "${tmp}/extract" || fail "failed to extract ${ASSET}"
[ -f "${tmp}/extract/rpi" ] || fail "extracted archive did not contain the rpi binary"

if [ "$IS_TERMUX" = "1" ]; then
  install_dir="${PREFIX}/bin"
else
  install_dir="${HOME:-}/.local/bin"
  [ -n "${HOME:-}" ] || fail "HOME is not set; cannot choose ~/.local/bin"
fi

mkdir -p "$install_dir" || fail "could not create ${install_dir}"
cp "${tmp}/extract/rpi" "${install_dir}/rpi.new.$$" || fail "could not copy rpi into ${install_dir}"
chmod 755 "${install_dir}/rpi.new.$$"
mv -f "${install_dir}/rpi.new.$$" "${install_dir}/rpi" || fail "could not install ${install_dir}/rpi"

case ":${PATH:-}:" in
  *":${install_dir}:"*) ;;
  *) printf 'Warning: %s is not in PATH. Add it to your shell profile.\n' "$install_dir" >&2 ;;
esac

installed_version=$("${install_dir}/rpi" --version) || fail "installed binary could not run"
printf 'Installed %s to %s\n' "$installed_version" "${install_dir}/rpi"
