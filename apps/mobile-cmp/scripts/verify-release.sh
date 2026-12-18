#!/usr/bin/env bash
# 发布产物完整性校验：版本对齐、签名、校验和、体积预算与本地优先权限约束。
# 用法：bash scripts/verify-release.sh [release-dir]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

VERSION="$(grep '^versionName=' version.properties | cut -d= -f2)"
CODE="$(grep '^versionCode=' version.properties | cut -d= -f2)"
OUT="${1:-$ROOT/release/v${VERSION}}"
APK="$OUT/Qraft-${VERSION}-universal.apk"
AAB="$OUT/Qraft-${VERSION}.aab"

fail() { echo "verify-release: $*" >&2; exit 1; }

[[ -f "$APK" ]] || fail "缺少 APK: $APK"
[[ -f "$AAB" ]] || fail "缺少 AAB: $AAB"
[[ -f "$OUT/SHA256SUMS" ]] || fail "缺少 SHA256SUMS"

echo "== 版本对齐"
grep -q "const val VERSION_NAME = \"$VERSION\"" \
  composeApp/src/commonMain/kotlin/cn/wait/qraft/mobile/core/AppInfo.kt \
  || fail "AppInfo.VERSION_NAME 与 version.properties 不一致"
grep -q "const val VERSION_CODE = $CODE" \
  composeApp/src/commonMain/kotlin/cn/wait/qraft/mobile/core/AppInfo.kt \
  || fail "AppInfo.VERSION_CODE 与 version.properties 不一致"
bash "$ROOT/scripts/changelog-section.sh" "$VERSION" > /dev/null \
  || fail "CHANGELOG.md 缺少版本 $VERSION 的条目"

echo "== 校验和"
(cd "$OUT" && sha256sum -c SHA256SUMS) || fail "SHA256SUMS 校验失败"

echo "== APK 元数据"
SDK_DIR="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
if [[ -z "$SDK_DIR" && -f local.properties ]]; then
  SDK_DIR="$(sed -n 's/^sdk.dir=//p' local.properties | sed 's/\\\\/\//g; s/\\:/:/g')"
fi
[[ -n "$SDK_DIR" ]] || fail "未找到 Android SDK（ANDROID_HOME / local.properties）"
SDK_DIR_WIN="$(cygpath -u "$SDK_DIR" 2>/dev/null || printf '%s' "$SDK_DIR")"
BUILD_TOOLS_DIR="$(find "$SDK_DIR_WIN/build-tools" -maxdepth 1 -mindepth 1 -type d 2>/dev/null | sort -V | tail -1)"
[[ -n "$BUILD_TOOLS_DIR" ]] || fail "未找到 build-tools"

AAPT2="$BUILD_TOOLS_DIR/aapt2"
if [[ ! -x "$AAPT2" && -f "$BUILD_TOOLS_DIR/aapt2.exe" ]]; then AAPT2="$BUILD_TOOLS_DIR/aapt2.exe"; fi
BADGING="$("$AAPT2" dump badging "$APK")" || fail "aapt2 dump badging 失败"
grep -q "^package: name='cn.wait.qraft.mobile' versionCode='$CODE' versionName='$VERSION'" <<<"$BADGING" \
  || fail "APK 包名/versionCode/versionName 与 version.properties 不一致"
if grep -q "application-debuggable" <<<"$BADGING"; then
  fail "Release APK 标记为 debuggable"
fi
if grep "uses-permission:" <<<"$BADGING" \
  | grep -vq "cn.wait.qraft.mobile.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION"; then
  fail "出现未登记的权限声明（本地优先约束）"
fi

echo "== APK 签名"
APKSIGNER="$BUILD_TOOLS_DIR/apksigner"
if [[ ! -f "$APKSIGNER" && -f "$BUILD_TOOLS_DIR/apksigner.bat" ]]; then APKSIGNER="$BUILD_TOOLS_DIR/apksigner.bat"; fi
"$APKSIGNER" verify --verbose "$APK" >/tmp/qraft-apksigner.log 2>&1 \
  || { cat /tmp/qraft-apksigner.log >&2; fail "apksigner 校验失败"; }
grep -q "Verified using v2 scheme (APK Signature Scheme v2): true" /tmp/qraft-apksigner.log \
  || fail "APK 未使用 v2 签名"

echo "== 体积预算"
APK_BYTES=$(wc -c < "$APK" | tr -d ' ')
AAB_BYTES=$(wc -c < "$AAB" | tr -d ' ')
APK_LIMIT=$((10 * 1024 * 1024))
AAB_LIMIT=$((12 * 1024 * 1024))
[[ "$APK_BYTES" -le "$APK_LIMIT" ]] || fail "APK 超出 10 MiB 预算: $APK_BYTES"
[[ "$AAB_BYTES" -le "$AAB_LIMIT" ]] || fail "AAB 超出 12 MiB 预算: $AAB_BYTES"

echo "== 发布说明与清单"
CURRENT_OUT="$(cd "$ROOT/release/v${VERSION}" 2>/dev/null && pwd || printf '%s' "$ROOT/release/v${VERSION}")"
OUT_ABS="$(cd "$OUT" && pwd)"
if [[ "$OUT_ABS" == "$CURRENT_OUT" ]]; then
  [[ -f "$OUT/RELEASE_NOTES.md" && -s "$OUT/RELEASE_NOTES.md" ]] || fail "缺少 RELEASE_NOTES.md 或为空"
  [[ -f "$OUT/release-manifest.json" ]] || fail "缺少 release-manifest.json"
  grep -q "\[$VERSION\]" "$OUT/RELEASE_NOTES.md" || fail "RELEASE_NOTES.md 未包含版本 $VERSION"
fi
if [[ -f "$OUT/release-manifest.json" ]]; then
  PYTHON_BIN=""
  for candidate in python3 python; do
    if command -v "$candidate" >/dev/null 2>&1 && "$candidate" -c 'import sys' >/dev/null 2>&1; then
      PYTHON_BIN="$candidate"
      break
    fi
  done
  if [[ -n "$PYTHON_BIN" ]]; then
    "$PYTHON_BIN" -c 'import json,sys; json.load(sys.stdin)' < "$OUT/release-manifest.json" \
      || fail "release-manifest.json 不是合法 JSON"
  fi
  APK_SHA="$(sha256sum "$APK" | cut -d' ' -f1)"
  AAB_SHA="$(sha256sum "$AAB" | cut -d' ' -f1)"
  grep -q "\"versionName\": \"$VERSION\"" "$OUT/release-manifest.json" || fail "发布清单 versionName 不一致"
  grep -q "\"versionCode\": $CODE," "$OUT/release-manifest.json" || fail "发布清单 versionCode 不一致"
  grep -q "\"file\": \"Qraft-${VERSION}-universal.apk\"" "$OUT/release-manifest.json" || fail "发布清单缺少 APK 条目"
  grep -q "\"file\": \"Qraft-${VERSION}.aab\"" "$OUT/release-manifest.json" || fail "发布清单缺少 AAB 条目"
  grep -q "\"sha256\": \"$APK_SHA\"" "$OUT/release-manifest.json" || fail "发布清单 APK sha256 不一致"
  grep -q "\"sha256\": \"$AAB_SHA\"" "$OUT/release-manifest.json" || fail "发布清单 AAB sha256 不一致"
  grep -q "\"bytes\": $APK_BYTES" "$OUT/release-manifest.json" || fail "发布清单 APK 体积不一致"
  grep -q "\"bytes\": $AAB_BYTES" "$OUT/release-manifest.json" || fail "发布清单 AAB 体积不一致"
fi

echo "verify-release 通过: version=$VERSION ($CODE) apk=${APK_BYTES}B aab=${AAB_BYTES}B"
