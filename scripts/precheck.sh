#!/usr/bin/env bash
# Local pre-push gate. Runs fast checks in order and stops at the first failure.
# Tests are compiled (--no-run) but not executed locally; CI runs them.
set -uo pipefail

if [ "${SKIP_PRECHECK:-0}" = "1" ]; then
  echo "SKIP: SKIP_PRECHECK=1 set; bypassing local precheck."
  exit 0
fi

ROOT=$(git rev-parse --show-toplevel 2>/dev/null || true)
if [ -z "$ROOT" ]; then
  SELF=$0
  if command -v readlink >/dev/null 2>&1; then
    LINK=$(readlink "$0" 2>/dev/null || true)
    if [ -n "$LINK" ]; then
      case "$LINK" in
        /*) SELF=$LINK ;;
        *) SELF="$(dirname "$0")/$LINK" ;;
      esac
    fi
  fi
  ROOT=$(cd "$(dirname "$SELF")/.." && pwd)
fi
cd "$ROOT"

# Keep local check artifacts small enough for the workspace disk; CI uses its
# own defaults.
export CARGO_PROFILE_DEV_DEBUG=0
export CARGO_PROFILE_TEST_DEBUG=0
export CARGO_INCREMENTAL=0

PASSED=()
SKIPPED=()

run_step() {
  local num="$1" name="$2"
  shift 2
  echo
  echo "==> [${num}/7] ${name}"
  if "$@"; then
    echo "PASS [${num}/7] ${name}"
    PASSED+=("[${num}/7] ${name}")
  else
    local rc=$?
    echo "FAIL [${num}/7] ${name} (exit ${rc})" >&2
    exit "$rc"
  fi
}

skip_step() {
  local num="$1" name="$2" reason="$3"
  echo
  echo "SKIP [${num}/7] ${name}: ${reason}"
  SKIPPED+=("[${num}/7] ${name}: ${reason}")
}

run_step 1 "cargo fmt --all -- --check" cargo fmt --all -- --check
run_step 2 "cargo check --workspace --all-targets --locked" cargo check --workspace --all-targets --locked
run_step 3 "cargo test --workspace --no-run --locked" cargo test --workspace --no-run --locked
run_step 4 "cargo build --release --locked -p rpi-cli" cargo build --release --locked -p rpi-cli

if ! command -v docker >/dev/null 2>&1; then
  skip_step 5 "Termux docker build + smoke" "Docker is not installed"
else
  run_step 5 "Termux docker build + smoke" ./scripts/test-termux-docker.sh --build-only
fi

if ! command -v cargo-ndk >/dev/null 2>&1; then
  skip_step 6 "Android aarch64 cargo ndk check" "cargo-ndk is not installed"
else
  NDK="${ANDROID_NDK_HOME:-${ANDROID_NDK_LATEST_HOME:-}}"
  if [ -z "$NDK" ] || [ ! -d "$NDK" ]; then
    NDK=$(ls -d "${ANDROID_SDK_ROOT:-/usr/local/lib/android/sdk}"/ndk/* 2>/dev/null | sort -V | tail -n1 || true)
  fi
  if [ -z "$NDK" ] || [ ! -d "$NDK" ]; then
    skip_step 6 "Android aarch64 cargo ndk check" "Android NDK is not installed"
  else
    run_step 6 "Android aarch64 cargo ndk check" env ANDROID_NDK_HOME="$NDK" cargo ndk -t arm64-v8a check --workspace --locked
  fi
fi

if command -v actionlint >/dev/null 2>&1; then
  run_step 7 "Workflow lint (actionlint)" bash -c 'actionlint -ignore '\''label "macos-15-intel" is unknown'\'' .github/workflows/*.yml'
elif [ -f /tmp/actionlint ]; then
  run_step 7 "Workflow lint (actionlint)" bash -c '/tmp/actionlint -ignore '\''label "macos-15-intel" is unknown'\'' .github/workflows/*.yml'
elif command -v go >/dev/null 2>&1; then
  run_step 7 "Workflow lint (actionlint)" bash -c 'go run github.com/rhysd/actionlint/cmd/actionlint@v1.7.7 -ignore '\''label "macos-15-intel" is unknown'\'' .github/workflows/*.yml'
else
  skip_step 7 "Workflow lint (actionlint)" "actionlint/go is not installed"
fi

echo
echo "Precheck summary:"
for item in "${PASSED[@]}"; do
  echo "  PASS ${item}"
done
for item in "${SKIPPED[@]}"; do
  echo "  SKIP ${item}"
done
echo "Precheck passed."
