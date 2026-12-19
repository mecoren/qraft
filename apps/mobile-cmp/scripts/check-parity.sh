#!/usr/bin/env bash
# 常态化对标门禁：移动端目录 id / 分类与桌面端 tool-catalog.ts 对齐，并确认每个 id 都有实现入口。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REPO_ROOT="$(cd "$ROOT/../.." && pwd)"
MOBILE_TOOLS="$ROOT/composeApp/src/commonMain/kotlin/cn/wait/qraft/mobile/core/Tools.kt"
DESKTOP_CATALOG="$REPO_ROOT/apps/desktop-tauri/src/lib/tool-catalog.ts"
TOOL_SCREEN="$ROOT/composeApp/src/commonMain/kotlin/cn/wait/qraft/mobile/ui/tools/ToolScreen.kt"
PLATFORM_HOST="$ROOT/composeApp/src/androidMain/kotlin/cn/wait/qraft/mobile/ui/tools/PlatformToolHost.android.kt"

[[ -f "$MOBILE_TOOLS" ]] || { echo "缺少移动端目录: $MOBILE_TOOLS" >&2; exit 1; }
[[ -f "$DESKTOP_CATALOG" ]] || { echo "缺少桌面端目录: $DESKTOP_CATALOG" >&2; exit 1; }

extract_mobile_ids() {
  awk '/val TOOL_CATALOG: List<ToolSpec> = listOf\(/{inside=1; next} /val TOOL_ONLY_CATALOG/{inside=0} inside' "$MOBILE_TOOLS" \
    | sed -nE 's/.*id = "([a-z0-9_]+)".*/\1/p' | sort -u
}

extract_desktop_ids() {
  awk '/const RAW_TOOL_CATALOG.*= \[/{inside=1; next} /export const TOOL_CATALOG/{inside=0} inside' "$DESKTOP_CATALOG" \
    | sed -nE "s/^[[:space:]]+id: '([a-z0-9_]+)',.*/\1/p" | sort -u
}

MOBILE_LIST="$(extract_mobile_ids)"
DESKTOP_LIST="$(extract_desktop_ids)"
MOBILE_COUNT="$(printf '%s\n' "$MOBILE_LIST" | sed '/^$/d' | wc -l | tr -d ' ')"
DESKTOP_COUNT="$(printf '%s\n' "$DESKTOP_LIST" | sed '/^$/d' | wc -l | tr -d ' ')"

if [[ "$MOBILE_COUNT" != "$DESKTOP_COUNT" ]]; then
  echo "目录数量不一致: mobile=$MOBILE_COUNT desktop=$DESKTOP_COUNT" >&2
  diff <(printf '%s\n' "$DESKTOP_LIST") <(printf '%s\n' "$MOBILE_LIST") >&2 || true
  exit 1
fi

if ! diff -u <(printf '%s\n' "$DESKTOP_LIST") <(printf '%s\n' "$MOBILE_LIST") >/tmp/qraft-mobile-parity.diff; then
  echo "移动端目录 id 与桌面端不一致：" >&2
  cat /tmp/qraft-mobile-parity.diff >&2
  exit 1
fi

# 每个目录 id 必须有 UI 入口；设置/扩展是应用内特殊页面，不进入工具宿主。
MAPPED="$(
  {
    sed -nE 's/.*"([a-z0-9_]+)" ->.*/\1/p' "$TOOL_SCREEN"
    sed -nE 's/.*"([a-z0-9_]+)" ->.*/\1/p' "$PLATFORM_HOST"
    printf 'settings\nextensions\n'
  } | sort -u
)"
UNMAPPED="$(comm -23 <(printf '%s\n' "$MOBILE_LIST") <(printf '%s\n' "$MAPPED"))"
if [[ -n "$UNMAPPED" ]]; then
  echo "以下工具没有 UI 实现入口：" >&2
  printf '%s\n' "$UNMAPPED" >&2
  exit 1
fi

# 能力矩阵文档必须覆盖全部非特殊工具，且版本头与 version.properties 对齐。
PARITY_DOC="$ROOT/docs/PARITY.md"
[[ -f "$PARITY_DOC" ]] || { echo "缺少能力矩阵文档: $PARITY_DOC" >&2; exit 1; }
VERSION="$(grep '^versionName=' "$ROOT/version.properties" | cut -d= -f2)"
grep -q "^> 版本：${VERSION}" "$PARITY_DOC" \
  || { echo "docs/PARITY.md 版本头与 version.properties (${VERSION}) 不一致" >&2; exit 1; }
MISSING_DOC=""
while IFS= read -r id; do
  [[ -z "$id" ]] && continue
  [[ "$id" == "settings" || "$id" == "extensions" ]] && continue
  if ! grep -qE "^\| ${id}(（[^）]*）)? \| (✅|◐) \|" "$PARITY_DOC"; then
    MISSING_DOC="${MISSING_DOC} ${id}"
  fi
done <<< "$MOBILE_LIST"
if [[ -n "$MISSING_DOC" ]]; then
  echo "docs/PARITY.md 缺少或格式错误的工具行:${MISSING_DOC}" >&2
  exit 1
fi

echo "parity 通过: $MOBILE_COUNT 个 id 与桌面端一致，全部有实现入口；能力矩阵覆盖全部工具"
