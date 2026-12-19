#!/usr/bin/env bash
# Build and smoke-test rpi inside the official Termux Docker image.
# The source checkout is mounted read-only and copied into the container home.
set -euo pipefail

BUILD_ONLY=0
for arg in "$@"; do
  case "$arg" in
    --build-only) BUILD_ONLY=1 ;;
    -h|--help)
      echo "Usage: $0 [--build-only]"
      exit 0
      ;;
    *) echo "Unknown argument: $arg" >&2; exit 2 ;;
  esac
done

if ! command -v docker >/dev/null 2>&1; then
  echo "SKIP: Docker is not installed; skipping Termux container checks."
  exit 0
fi
if ! docker info >/dev/null 2>&1; then
  echo "FAIL: Docker is installed but the daemon is not reachable." >&2
  exit 1
fi

ROOT=$(cd "$(dirname "$0")/.." && pwd)
case "$(uname -m)" in
  x86_64|amd64) TERMUX_ARCH=x86_64 ;;
  aarch64|arm64) TERMUX_ARCH=aarch64 ;;
  *) echo "SKIP: unsupported host architecture $(uname -m)"; exit 0 ;;
esac

BASE_IMAGE=${TERMUX_DOCKER_IMAGE:-termux/termux-docker:${TERMUX_ARCH}}
IMAGE="rpi-termux-check:${TERMUX_ARCH}"
BUILD_DIR=$(mktemp -d)
trap 'rm -rf "$BUILD_DIR"' EXIT
cat >"$BUILD_DIR/Dockerfile" <<EOF
FROM ${BASE_IMAGE}
USER root
RUN mkdir -p /data/data/com.termux/files/usr/tmp /usr /tmp && \
    chmod 1777 /tmp && \
    ln -s /data/data/com.termux/files/usr/bin /bin && \
    ln -s /data/data/com.termux/files/usr/bin /usr/bin
USER system
RUN pkg update -y && pkg install -y rust clang make sqlite openssl util-linux
EOF

echo "Preparing ${BASE_IMAGE} with the Termux build tools..."
docker build -q -t "$IMAGE" "$BUILD_DIR" >/dev/null

CARGO_CACHE=${RPI_TERMUX_CARGO_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/rpi-termux-docker/cargo}
mkdir -p "$CARGO_CACHE"
chmod -R g+rwX "$CARGO_CACHE"

if grep -nE 'Command::new\("/bin/(bash|sh)"\)|tempdir_in\("/tmp"\)|PathBuf::from\("/tmp"\)|Command::new\("/usr/bin/' \
  "$ROOT/crates/rpi-tools/src/lib.rs" "$ROOT/crates/rpi-tools/src/os_env.rs" \
  "$ROOT/crates/rpi-cli/src/config.rs" "$ROOT/crates/rpi-cli/src/host/area.rs" \
  "$ROOT/crates/rpi-cli/src/local_host.rs" "$ROOT/crates/rpi-cli/src/install.rs" \
  "$ROOT/crates/rpi-cli/src/resource_management.rs" "$ROOT/crates/rpi-cli/src/prebuilt_extensions.rs"; then
  echo "FAIL: a runtime shell or temp path is hardcoded to a Linux system directory" >&2
  exit 1
fi
echo "PASS: runtime shell/temp path source check"

echo "Building and checking rpi in the Termux container..."
docker run --rm \
  --group-add "$(id -g)" \
  -v "$ROOT:/source:ro" \
  -v "$CARGO_CACHE:/cargo-cache" \
  -e CARGO_HOME=/cargo-cache \
  -e TERMUX_VERSION="${TERMUX_VERSION:-0.119.0}" \
  -e BUILD_ONLY="$BUILD_ONLY" \
  "$IMAGE" sh -eu -c '
    umask 0002
    PREFIX=${PREFIX:-/data/data/com.termux/files/usr}
    export PATH="$PREFIX/bin"
    export CARGO_HOME=/cargo-cache
    export CARGO_PROFILE_DEV_DEBUG=0
    export CARGO_PROFILE_TEST_DEBUG=0
    export CARGO_INCREMENTAL=0
    export TMPDIR=/tmp
    SRC="$HOME/pi-rust"
    mkdir -p "$SRC"
    tar -C /source --exclude=./target --exclude=./.git -cf - . | tar -C "$SRC" -xf -
    cd "$SRC"
    echo "==> cargo build --release --locked"
    CARGO_TARGET_DIR="$SRC/target" cargo build --release --locked
    if [ "${BUILD_ONLY:-0}" != 1 ]; then
      echo "==> cargo test -p rpi-tui -p rpi-cli --lib --locked"
      env -u CARGO_TARGET_DIR cargo test -p rpi-tui -p rpi-cli --lib --locked
    fi

    BIN="$SRC/target/release/rpi"
    test -x "$BIN"
    echo "==> rpi --version (PATH contains only $PREFIX/bin)"
    env -u NO_MOUSE TERMUX_VERSION="${TERMUX_VERSION:-0.119.0}" PATH="$PREFIX/bin" "$BIN" --version

    export HOME="$TMPDIR/rpi-termux-home"
    mkdir -p "$HOME" "$TMPDIR/rpi-termux-run"
    cd "$TMPDIR/rpi-termux-run"
    export TERM=xterm-256color
    export TERMUX_VERSION="${TERMUX_VERSION:-0.119.0}"
    unset NO_MOUSE
    OUT="$TMPDIR/rpi-termux-pty.log"
    KEYLOG="$TMPDIR/rpi-keys.log"
    rm -f "$OUT" "$KEYLOG"
    echo "==> PTY input, mouse setup/cleanup, and key decoding"
    set +e
    if [ "$BUILD_ONLY" = 1 ]; then
      (sleep 2; printf "\003"; sleep 0.2; printf "\003") |
        env -u NO_MOUSE TERMUX_VERSION="$TERMUX_VERSION" \
          ANTHROPIC_API_KEY=sk-termux-smoke RPI_OFFLINE=1 PATH="$PREFIX/bin" \
          timeout 18 script -q -e -c "$BIN --tui-mode fullscreen" "$OUT" >/dev/null 2>&1
    else
      (sleep 2; printf "\033[F\033[4~\033OF\033[1;5F"; sleep 0.4; printf "\003"; sleep 0.2; printf "\003") |
        env -u NO_MOUSE TERMUX_VERSION="$TERMUX_VERSION" RPI_KEYDEBUG="$KEYLOG" \
          ANTHROPIC_API_KEY=sk-termux-smoke RPI_OFFLINE=1 PATH="$PREFIX/bin" \
          timeout 18 script -q -e -c "$BIN --tui-mode fullscreen" "$OUT" >/dev/null 2>&1
    fi
    PTY_STATUS=$?
    set -e
    if [ ! -s "$OUT" ]; then
      echo "FAIL: PTY session produced no terminal output (status $PTY_STATUS)" >&2
      exit 1
    fi
    if grep -aE "$(printf "\033\\[\\?(1000|1002|1003|1006)h")" "$OUT" >/dev/null; then
      echo "FAIL: mouse tracking was enabled at startup under Termux" >&2
      exit 1
    fi
    for mode in 1000 1002 1006; do
      grep -aF "$(printf "\033[?%sl" "$mode")" "$OUT" >/dev/null || {
        echo "FAIL: mouse tracking mode ?${mode} was not disabled on exit" >&2
        exit 1
      }
    done
    if [ "$BUILD_ONLY" != 1 ]; then
      test -s "$KEYLOG" || { echo "FAIL: key debug log is missing" >&2; exit 1; }
      end_count=$(grep -F "code=End mods=NONE kind=Press" "$KEYLOG" | grep -vc " raw\$" || true)
      [ "$end_count" -eq 3 ] || {
        echo "FAIL: expected 3 End variants, decoded $end_count" >&2; cat "$KEYLOG" >&2; exit 1;
      }
      grep -F "code=End mods=CONTROL kind=Press" "$KEYLOG" >/dev/null || {
        echo "FAIL: Ctrl+End was not decoded" >&2; cat "$KEYLOG" >&2; exit 1;
      }
    fi
    echo "PASS: PTY mouse is off at startup and reset on exit"
    if [ "$BUILD_ONLY" != 1 ]; then
      echo "PASS: End and Ctrl+End sequences decoded (RPI_KEYDEBUG=$KEYLOG)"
    fi
  '

echo "PASS: Termux Docker checks"
