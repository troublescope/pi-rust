#!/usr/bin/env bash
# Symlink .git/hooks/pre-push to scripts/precheck.sh.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
HOOKS_DIR="${GIT_DIR:-$ROOT/.git}/hooks"
mkdir -p "$HOOKS_DIR"
TARGET="$ROOT/scripts/precheck.sh"
test -x "$TARGET" || chmod +x "$TARGET"
ln -sfn "../../scripts/precheck.sh" "$HOOKS_DIR/pre-push"
echo "Installed pre-push hook: $HOOKS_DIR/pre-push -> scripts/precheck.sh"
