#!/bin/sh
# Install the rpi CLI from GitHub Releases on aarch64 Termux.
# Usage: curl -fsSL https://raw.githubusercontent.com/troublescope/pi-rust/main/install.sh | sh
set -eu

REPO="troublescope/pi-rust"
PREFIX=${PREFIX:-/data/data/com.termux/files/usr}

fail() {
  printf 'rpi install: %s\n' "$*" >&2
  exit 1
}

if [ -z "${TERMUX_VERSION:-}" ] && [ "$PREFIX" != /data/data/com.termux/files/usr ]; then
  fail "this installer supports Termux on Android only; install Termux from F-Droid or GitHub, then retry"
fi
[ "$(uname -m)" = aarch64 ] || fail "only aarch64 Termux is supported (found $(uname -m))"
for command in curl tar awk; do
  command -v "$command" >/dev/null 2>&1 || fail "required command not found: $command (install it with pkg install $command)"
done

TAG=${RPI_VERSION:-}
if [ -z "$TAG" ]; then
  TAG=$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1) || true
fi
[ -n "$TAG" ] || fail "could not determine the latest release tag; set RPI_VERSION=vX.Y.Z"
case "$TAG" in v*) ;; *) TAG="v$TAG" ;; esac
case "$TAG" in *[!0-9A-Za-z.+~-]*|'') fail "invalid release tag: $TAG" ;; esac

ASSET="rpi-${TAG}-aarch64-linux-android.tar.gz"
BASE_URL="https://github.com/${REPO}/releases/download/${TAG}"
tmp=$(mktemp -d "${TMPDIR:-$PREFIX/tmp}/rpi-install.XXXXXX") || fail "could not create a temporary directory"
trap 'rm -rf "$tmp"' 0 1 2 15
curl -fsSL -o "$tmp/$ASSET" "$BASE_URL/$ASSET" || fail "could not download $ASSET"
curl -fsSL -o "$tmp/SHA256SUMS" "$BASE_URL/SHA256SUMS" || fail "could not download SHA256SUMS"
expected=$(awk -v file="$ASSET" '$2 == file { print $1; exit }' "$tmp/SHA256SUMS")
[ -n "$expected" ] || fail "SHA256SUMS has no entry for $ASSET"
if command -v sha256sum >/dev/null 2>&1; then
  actual=$(sha256sum "$tmp/$ASSET" | awk '{ print $1 }')
elif command -v shasum >/dev/null 2>&1; then
  actual=$(shasum -a 256 "$tmp/$ASSET" | awk '{ print $1 }')
else
  fail "install sha256sum or shasum with pkg before installing"
fi
[ "$actual" = "$expected" ] || fail "checksum mismatch for $ASSET"
mkdir "$tmp/extract"
tar -xzf "$tmp/$ASSET" -C "$tmp/extract" rpi || fail "archive does not contain rpi"
install_dir="$PREFIX/bin"
mkdir -p "$install_dir" || fail "cannot create $install_dir; check Termux storage permissions"
install -m 755 "$tmp/extract/rpi" "$install_dir/rpi.new.$$" || fail "cannot write to $install_dir; install the .deb with apt instead"
mv -f "$install_dir/rpi.new.$$" "$install_dir/rpi" || fail "cannot replace $install_dir/rpi; install the .deb with apt instead"
printf 'Installed rpi %s to %s/rpi\n' "$TAG" "$install_dir"
