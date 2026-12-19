#!/usr/bin/env bash
# Android 性能采样：冷启动 TotalTime（am start -W）与首页 TOTAL PSS。
# 用法：bash scripts/perf-sample.sh [--serial <adb-serial>] [--rounds N] [--output file.md]
# 需已连接设备/模拟器并安装 release 包；结果以 Markdown 输出到 stdout（或 --output）。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PACKAGE="cn.wait.qraft.mobile"
ADB="${ADB:-adb}"
SERIAL=""
ROUNDS="${PERF_ROUNDS:-3}"
WAIT_SECONDS="${PERF_WAIT_SECONDS:-10}"
OUTPUT=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --serial)
      SERIAL="${2:-}"
      shift 2
      ;;
    --rounds)
      ROUNDS="${2:-3}"
      shift 2
      ;;
    --output)
      OUTPUT="${2:-}"
      shift 2
      ;;
    *)
      echo "未知参数: $1" >&2
      exit 1
      ;;
  esac
done

if ! command -v "$ADB" >/dev/null 2>&1; then
  echo "未找到 adb，请设置 ADB 或安装 Android platform-tools。" >&2
  exit 1
fi
ADB_ARGS=()
if [[ -n "$SERIAL" ]]; then
  ADB_ARGS=(-s "$SERIAL")
fi
if ! "$ADB" "${ADB_ARGS[@]}" get-state >/dev/null 2>&1; then
  echo "没有可用的 Android 设备/模拟器；先启动模拟器或连接真机（可用 --serial 指定）。" >&2
  exit 1
fi

VERSION="$(grep '^versionName=' "$ROOT/version.properties" | cut -d= -f2)"
APK="$ROOT/release/v${VERSION}/Qraft-${VERSION}-universal.apk"
ADB_SERIAL="$("$ADB" "${ADB_ARGS[@]}" get-serialno)"
MODEL="$("$ADB" "${ADB_ARGS[@]}" shell getprop ro.product.model | tr -d '\r')"
SDK="$("$ADB" "${ADB_ARGS[@]}" shell getprop ro.build.version.sdk | tr -d '\r')"
STAMP="$(date -u +%Y-%m-%dT%H:%M:%SZ)"

collect() {
  echo "# Qraft Mobile 性能采样"
  echo
  echo "- 时间（UTC）：$STAMP"
  echo "- 设备：$MODEL / Android API $SDK / serial $ADB_SERIAL"
  echo "- 版本：$VERSION（$(grep '^versionCode=' "$ROOT/version.properties" | cut -d= -f2)）"
  echo "- 冷启动口径：force-stop 后 \`am start -W\` 的 TotalTime，共 $ROUNDS 轮"
  echo "- 内存口径：启动后停留 ${WAIT_SECONDS}s 的 \`dumpsys meminfo\` TOTAL PSS"
  echo
  echo "| 指标 | 值 |"
  echo "| --- | --- |"
  local total_times=()
  local round
  for ((round = 1; round <= ROUNDS; round++)); do
    "$ADB" "${ADB_ARGS[@]}" shell am force-stop "$PACKAGE" >/dev/null 2>&1 || true
    sleep 1
    local output
    output="$("$ADB" "${ADB_ARGS[@]}" shell am start -W -n "$PACKAGE/.MainActivity" 2>&1 || true)"
    local total
    total="$(sed -nE 's/.*TotalTime:[[:space:]]*([0-9]+).*/\1/p' <<<"$output" | head -1)"
    total_times+=("${total:-N/A}")
  done
  echo "| 冷启动 TotalTime（ms，$ROUNDS 轮） | ${total_times[*]} |"
  local sorted median
  sorted="$(printf '%s\n' "${total_times[@]}" | grep -E '^[0-9]+$' | sort -n || true)"
  if [[ -n "$sorted" ]]; then
    local count
    count="$(printf '%s\n' "$sorted" | wc -l | tr -d ' ')"
    median="$(printf '%s\n' "$sorted" | sed -n "$(( (count + 1) / 2 ))p")"
    echo "| 冷启动中位数（ms） | $median |"
  fi
  local warm_times=()
  for ((round = 1; round <= ROUNDS; round++)); do
    "$ADB" "${ADB_ARGS[@]}" shell input keyevent 3 >/dev/null 2>&1 || true
    sleep 1
    local output
    output="$("$ADB" "${ADB_ARGS[@]}" shell am start -W -n "$PACKAGE/.MainActivity" 2>&1 || true)"
    local total
    total="$(sed -nE 's/.*TotalTime:[[:space:]]*([0-9]+).*/\1/p' <<<"$output" | head -1)"
    warm_times+=("${total:-N/A}")
  done
  echo "| 温启动 TotalTime（ms，$ROUNDS 轮） | ${warm_times[*]} |"
  sleep "$WAIT_SECONDS"
  local pss
  pss="$("$ADB" "${ADB_ARGS[@]}" shell dumpsys meminfo "$PACKAGE" 2>/dev/null \
    | sed -nE 's/.*TOTAL PSS:[[:space:]]*([0-9,]+).*/\1/p' | head -1 | tr -d ',')"
  echo "| 首页 TOTAL PSS（KB） | ${pss:-N/A} |"
  if [[ -f "$APK" ]]; then
    local apk_bytes
    apk_bytes="$(wc -c < "$APK" | tr -d ' ')"
    echo "| Release APK（B） | $apk_bytes |"
  else
    echo "| Release APK（B） | 未找到（先运行 scripts/release.sh） |"
  fi
  echo
  echo "> 复跑命令：\`bash scripts/perf-sample.sh --serial $ADB_SERIAL --rounds $ROUNDS\`"
}

if [[ -n "$OUTPUT" ]]; then
  collect | tee "$OUTPUT"
else
  collect
fi
