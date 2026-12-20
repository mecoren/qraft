#!/usr/bin/env bash
# 常态化对标报告：汇总目录一致性、能力矩阵、单测规模、UI 依赖约束与发版状态。
# 用法：bash scripts/parity-report.sh [--check] [--output <file>]
# 默认写入 docs/PARITY_REPORT.md；--check 只校验已生成报告与当前状态一致。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

OUTPUT="$ROOT/docs/PARITY_REPORT.md"
CHECK=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --check) CHECK=1; shift ;;
    --output) OUTPUT="${2:-}"; shift 2 ;;
    *) echo "未知参数: $1" >&2; exit 1 ;;
  esac
done

VERSION="$(grep '^versionName=' version.properties | cut -d= -f2)"
CODE="$(grep '^versionCode=' version.properties | cut -d= -f2)"
MOBILE_TOOLS="composeApp/src/commonMain/kotlin/cn/wait/qraft/mobile/core/Tools.kt"
DESKTOP_CATALOG="../../apps/desktop-tauri/src/lib/tool-catalog.ts"
PARITY_DOC="docs/PARITY.md"
VERSIONS_TOML="gradle/libs.versions.toml"
BUILD_FILE="composeApp/build.gradle.kts"

extract_mobile_ids() {
  awk '/val TOOL_CATALOG: List<ToolSpec> = listOf\(/{inside=1; next} /val TOOL_ONLY_CATALOG/{inside=0} inside' "$MOBILE_TOOLS" \
    | sed -nE 's/.*id = "([a-z0-9_]+)".*/\1/p' | sort -u
}

extract_desktop_ids() {
  awk '/const RAW_TOOL_CATALOG.*= \[/{inside=1; next} /export const TOOL_CATALOG/{inside=0} inside' "$DESKTOP_CATALOG" \
    | sed -nE "s/^[[:space:]]+id: '([a-z0-9_]+)',.*/\1/p" | sort -u
}

MOBILE_IDS="$(extract_mobile_ids)"
DESKTOP_IDS="$(extract_desktop_ids)"
MOBILE_COUNT="$(printf '%s\n' "$MOBILE_IDS" | sed '/^$/d' | wc -l | tr -d ' ')"
DESKTOP_COUNT="$(printf '%s\n' "$DESKTOP_IDS" | sed '/^$/d' | wc -l | tr -d ' ')"
if diff -q <(printf '%s\n' "$DESKTOP_IDS") <(printf '%s\n' "$MOBILE_IDS") >/dev/null 2>&1; then
  CATALOG_STATUS="✅ 一致"
else
  CATALOG_STATUS="❌ 不一致"
fi

if [[ -f "$PARITY_DOC" ]]; then
  MATRIX_TOTAL="$(grep -cE '^\| [a-z0-9_]+.*\| (✅|◐) \|' "$PARITY_DOC" || true)"
  MATRIX_DONE="$(grep -cE '^\| [a-z0-9_]+.*\| ✅ \|' "$PARITY_DOC" || true)"
  MATRIX_PARTIAL="$(grep -cE '^\| [a-z0-9_]+.*\| ◐ \|' "$PARITY_DOC" || true)"
  PARTIAL_LIST="$(grep -E '^\| [a-z0-9_]+.*\| ◐ \|' "$PARITY_DOC" | sed -E 's/^\| ([a-z0-9_]+).*/\1/' || true)"
  MATRIX_VERSION_LINE="$(grep -m1 '^> 版本：' "$PARITY_DOC" || true)"
else
  MATRIX_TOTAL=0
  MATRIX_DONE=0
  MATRIX_PARTIAL=0
  PARTIAL_LIST=""
  MATRIX_VERSION_LINE=""
fi

TEST_COUNT="$(grep -rh --include='*.kt' '@Test' composeApp/src/androidUnitTest | wc -l | tr -d ' ')"
if bash scripts/changelog-section.sh "$VERSION" >/dev/null 2>&1; then
  CHANGELOG_STATUS="✅ 已包含 [${VERSION}]"
else
  CHANGELOG_STATUS="❌ 缺失 [${VERSION}]"
fi

UI_LIBS="$(grep -E '^[a-zA-Z0-9_-]+ = \{ module = "top\.yukonga\.miuix\.kmp:.*' "$VERSIONS_TOML" || true)"
UI_LIB_COUNT="$(printf '%s\n' "$UI_LIBS" | sed '/^$/d' | wc -l | tr -d ' ')"
FORBIDDEN_UI="$(grep -nE 'androidx\.compose\.material|com\.google\.android\.material|material3|salt-ui|saltui|moriafly' "$BUILD_FILE" "$VERSIONS_TOML" || true)"
FORBIDDEN_UI_SRC="$(grep -rnE '^import (androidx\.compose\.material|com\.google\.android\.material|com\.moriafly|io\.github\.moriafly|androidx\.compose\.foundation\.text\.BasicText|androidx\.compose\.foundation\.text\.BasicTextField|androidx\.compose\.ui\.viewinterop|android\.widget\.)|androidx\.compose\.material\.|com\.google\.android\.material\.|com\.moriafly\.|io\.github\.moriafly\.|AndroidView[[:space:]]*\(|BasicText(Field)?[[:space:]]*\(|androidx\.compose\.ui\.viewinterop\.|android\.widget\.[A-Za-z0-9_]+[[:space:]]*\(' \
  composeApp/src --include='*.kt' || true)"
if [[ -n "$FORBIDDEN_UI" || -n "$FORBIDDEN_UI_SRC" ]]; then
  echo "发现被禁止的 UI 依赖或源码引用（仅允许 Miuix）：" >&2
  [[ -n "$FORBIDDEN_UI" ]] && printf '%s\n' "$FORBIDDEN_UI" >&2
  [[ -n "$FORBIDDEN_UI_SRC" ]] && printf '%s\n' "$FORBIDDEN_UI_SRC" >&2
  exit 1
fi

RELEASE_ROW="由 \`scripts/release.sh\` 生成于 \`release/v<version>/\`（git 忽略，不入库），\`verify-release.sh\` 校验"

REPORT="$(cat <<EOF
# Qraft Mobile 对标报告

> 自动生成，请勿手改；运行 \`bash scripts/parity-report.sh\` 更新，\`--check\` 校验与当前状态一致。
> 当前版本：${VERSION} (${CODE})

## 目录与能力矩阵

| 项目 | 值 |
| --- | --- |
| 移动端目录 id | ${MOBILE_COUNT} |
| 桌面端目录 id（tool-catalog.ts） | ${DESKTOP_COUNT} |
| 目录一致性 | ${CATALOG_STATUS} |
| 能力矩阵版本头 | ${MATRIX_VERSION_LINE:-（缺失）} |
| 能力矩阵工具行 | ${MATRIX_TOTAL} |
| ✅ 完整 | ${MATRIX_DONE} |
| ◐ 可用（有明确差异） | ${MATRIX_PARTIAL} |

### 保留差异工具

$(if [[ -n "$PARTIAL_LIST" ]]; then printf '%s\n' "$PARTIAL_LIST" | sed 's/^/- /'; else echo "（无）"; fi)

## 质量门禁

| 项目 | 值 |
| --- | --- |
| 单元测试方法数 (@Test) | ${TEST_COUNT} |
| 当前版本更新日志条目 | ${CHANGELOG_STATUS} |
| 发布产物 | ${RELEASE_ROW} |

## UI 依赖约束（仅 Miuix）

| 依赖声明 | 模块 | 版本引用 |
| --- | --- | --- |
$(printf '%s\n' "$UI_LIBS" | sed '/^$/d' | sed -E 's/^([a-zA-Z0-9_-]+) = \{ module = "([^"]+)", version\.ref = "([^"]+)" \}/| \1 | \2 | \3 |/')

- 允许的 UI 库仅 Miuix（top.yukonga.miuix.kmp）。
- Material/第三方 UI 依赖声明扫描：$(if [[ -n "$FORBIDDEN_UI" ]]; then echo "❌ 发现：" ; printf '%s\n' "$FORBIDDEN_UI"; else echo "✅ 未发现"; fi)
- Material/SaltUI/原生 BasicTextField/AndroidView 源码扫描：$(if [[ -n "$FORBIDDEN_UI_SRC" ]]; then echo "❌ 发现：" ; printf '%s\n' "$FORBIDDEN_UI_SRC"; else echo "✅ 未发现"; fi)
- UI 库声明数：${UI_LIB_COUNT}
EOF
)"

if [[ "$CHECK" == 1 ]]; then
  if [[ ! -f "$OUTPUT" ]]; then
    echo "缺少对标报告: $OUTPUT；先运行 bash scripts/parity-report.sh" >&2
    exit 1
  fi
  if ! diff -u "$OUTPUT" <(printf '%s\n' "$REPORT") > /tmp/qraft-parity-report.diff; then
    echo "对标报告已过期，请运行 bash scripts/parity-report.sh 更新：" >&2
    cat /tmp/qraft-parity-report.diff >&2
    exit 1
  fi
  echo "parity-report --check 通过: $OUTPUT 与当前状态一致"
else
  printf '%s\n' "$REPORT" > "$OUTPUT"
  echo "parity-report 已生成: $OUTPUT"
fi
