#!/usr/bin/env bash
# Build rpi inside a Termux Docker image and run cheap smoke tests.
# Usage: ./scripts/test-termux-docker.sh --build-only
# Exits 0 with a SKIP message when Docker is not installed.
set -euo pipefail

BUILD_ONLY=0
for arg in "$@"; do
  case "$arg" in
    --build-only) BUILD_ONLY=1 ;;
    -h|--help)
      echo "Usage: $0 [--build-only]"
      exit 0
      ;;
    *)
      echo "Unknown argument: $arg" >&2
      exit 2
      ;;
  esac
done
: "$BUILD_ONLY"

if ! command -v docker >/dev/null 2>&1; then
  echo "SKIP: Docker is not installed; skipping Termux container build."
  exit 0
fi
if ! docker info >/dev/null 2>&1; then
  echo "FAIL: Docker is installed but the Docker daemon is not reachable." >&2
  exit 1
fi

ROOT=$(cd "$(dirname "$0")/.." && pwd)
HOST_ARCH=$(uname -m)
case "$HOST_ARCH" in
  x86_64|amd64) TERMUX_ARCH="x86_64" ;;
  aarch64|arm64) TERMUX_ARCH="aarch64" ;;
  *)
    echo "SKIP: unsupported host architecture for termux-docker: $HOST_ARCH"
    exit 0
    ;;
esac

BASE_IMAGE="${TERMUX_DOCKER_IMAGE:-termux/termux-docker:${TERMUX_ARCH}}"
IMAGE="rpi-termux-precheck:${TERMUX_ARCH}"

BUILD_DIR=$(mktemp -d)
trap 'rm -rf "$BUILD_DIR"' EXIT
cat > "${BUILD_DIR}/Dockerfile" <<EOF
FROM ${BASE_IMAGE}
USER system
RUN pkg update -y && pkg install -y rust clang make sqlite openssl && rustc --version && cargo --version
EOF

echo "Preparing Termux toolchain image ${IMAGE} from ${BASE_IMAGE}..."
docker build -q -t "$IMAGE" "$BUILD_DIR" >/dev/null

CARGO_CACHE="${RPI_TERMUX_CARGO_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/rpi-precheck/cargo-termux}"
mkdir -p "$CARGO_CACHE" "$ROOT/target/termux-docker"

echo "Building rpi inside Termux container (cargo build --release --locked)..."
docker run --rm \
  -v "$ROOT:/work" \
  -v "$CARGO_CACHE:/data/data/com.termux/files/home/.cargo" \
  -w /work \
  -e TERMUX_VERSION="${TERMUX_VERSION:-0.119.0}" \
  -e CARGO_TARGET_DIR=target/termux-docker \
  "$IMAGE" sh -c 'cargo build --release --locked'

echo "Running Termux smoke tests inside the container..."
docker run --rm \
  -v "$ROOT:/work:ro" \
  -w /work \
  -e TERMUX_VERSION="${TERMUX_VERSION:-0.119.0}" \
  -e ANTHROPIC_API_KEY=sk-precheck-dummy \
  -e RPI_OFFLINE=1 \
  "$IMAGE" sh -eu -c '
    BIN=/work/target/termux-docker/release/rpi
    test -x "$BIN" || { echo "FAIL: missing Termux binary $BIN" >&2; exit 1; }
    echo "PASS: rpi --version"
    "$BIN" --version

    export HOME="$TMPDIR/rpi-precheck-home"
    mkdir -p "$HOME" "$TMPDIR/rpi-precheck-run"
    cd "$TMPDIR/rpi-precheck-run"
    OUT="$TMPDIR/rpi-mouse-pty.out"
    rm -f "$OUT"

    set +e
    ( sleep 3; printf "\003"; sleep 0.4; printf "\003"; sleep 2 ) | \
      timeout 15 script -q -e -c "$BIN --tui-mode fullscreen" "$OUT" >/dev/null 2>&1
    rc=$?
    set -e
    if [ ! -s "$OUT" ]; then
      echo "FAIL: PTY smoke test produced no output (rc=$rc)" >&2
      exit 1
    fi
    if ! grep -aF "$(printf "\033[?1049h")" "$OUT" >/dev/null 2>&1; then
      echo "FAIL: TUI did not enter the alternate screen (rc=$rc)" >&2
      tail -c 500 "$OUT" | cat -v >&2 || true
      exit 1
    fi
    for seq in 1000h 1002h 1006h 1003h; do
      if grep -aF "$(printf "\033[?%s" "$seq")" "$OUT" >/dev/null 2>&1; then
        echo "FAIL: PTY check found mouse-enable sequence ESC[?${seq}" >&2
        exit 1
      fi
    done
    echo "PASS: PTY mouse check (TERMUX_VERSION set, no mouse capture enabled)"
  '
