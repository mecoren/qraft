#!/usr/bin/env bash
# GPUI Linux/macOS 图形冒烟：逐个工具启动真实二进制，确认进程在超时内不退出。
#
# 与 Windows 的 scripts/gpui-smoke.ps1 同口径，但 Linux/macOS 没有
# MainWindowHandle；用「进程存活」判定窗口初始化没有崩溃。Linux CI 由
# xvfb-run 提供显示；macOS 需要已登录的 GUI 会话。
#
# 用法：bash scripts/gpui-smoke.sh apps/desktop-gpui/target/debug/qraft-gpui [超时秒数]
set -u

BIN="${1:-apps/desktop-gpui/target/debug/qraft-gpui}"
TIMEOUT="${2:-3}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if [[ "$BIN" != /* ]]; then
  BIN="$ROOT/$BIN"
fi
if [[ ! -x "$BIN" ]]; then
  echo "missing executable: $BIN" >&2
  exit 1
fi

CATALOG="$ROOT/apps/desktop-gpui/src/catalog/generated.rs"
IDS="$(grep -o 'id: "[a-z0-9_]*"' "$CATALOG" | sed 's/id: "//; s/"//' | sort -u | grep -vE '^(extensions|settings)$')"
if [[ -z "$IDS" ]]; then
  echo "no tool ids found in $CATALOG" >&2
  exit 1
fi

PREFS_DIR="$(mktemp -d)"
trap 'rm -rf "$PREFS_DIR"; pkill -f "$BIN" 2>/dev/null || true' EXIT
export QRAFT_GPUI_PREFS="$PREFS_DIR/prefs.json"

FAIL=0
TOTAL=0
for ID in $IDS; do
  TOTAL=$((TOTAL + 1))
  pkill -f "$BIN" 2>/dev/null || true
  sleep 0.3
  QRAFT_GPUI_TOOL="$ID" "$BIN" >/dev/null 2>&1 &
  PID=$!
  OK=1
  i=0
  while [[ "$i" -lt "$TIMEOUT" ]]; do
    sleep 1
    if ! kill -0 "$PID" 2>/dev/null; then
      OK=0
      break
    fi
    i=$((i + 1))
  done
  if [[ "$OK" == 1 ]]; then
    echo "PASS $ID"
    kill "$PID" 2>/dev/null || true
    wait "$PID" 2>/dev/null || true
  else
    echo "FAIL $ID (exited early)"
    FAIL=$((FAIL + 1))
  fi
done

echo "TOTAL $TOTAL FAIL $FAIL"
[[ "$FAIL" -eq 0 ]]
