#!/usr/bin/env bash
# 发布产物完整性校验：版本对齐、多 ABI 分包、签名、校验和、体积预算与本地优先权限约束。
# 用法：bash scripts/verify-release.sh [release-dir]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

VERSION="$(grep '^versionName=' version.properties | cut -d= -f2)"
CODE="$(grep '^versionCode=' version.properties | cut -d= -f2)"
OUT="${1:-$ROOT/release/v${VERSION}}"
APK="$OUT/Qraft-${VERSION}-universal.apk"
AAB="$OUT/Qraft-${VERSION}.aab"
ABIS=(armeabi-v7a arm64-v8a x86 x86_64)

fail() { echo "verify-release: $*" >&2; exit 1; }

[[ -f "$APK" ]] || fail "缺少通用 APK: $APK"
[[ -f "$AAB" ]] || fail "缺少 AAB: $AAB"
[[ -f "$OUT/SHA256SUMS" ]] || fail "缺少 SHA256SUMS"
for abi in "${ABIS[@]}"; do
  [[ -f "$OUT/Qraft-${VERSION}-${abi}.apk" ]] || fail "缺少分 ABI APK: Qraft-${VERSION}-${abi}.apk"
done

echo "== 版本对齐"
grep -q "const val VERSION_NAME = \"$VERSION\"" \
  composeApp/src/commonMain/kotlin/cn/wait/qraft/mobile/core/AppInfo.kt \
  || fail "AppInfo.VERSION_NAME 与 version.properties 不一致"
grep -q "const val VERSION_CODE = $CODE" \
  composeApp/src/commonMain/kotlin/cn/wait/qraft/mobile/core/AppInfo.kt \
  || fail "AppInfo.VERSION_CODE 与 version.properties 不一致"
bash "$ROOT/scripts/changelog-section.sh" "$VERSION" > /dev/null \
  || fail "CHANGELOG.md 缺少版本 $VERSION 的条目"

echo "== 本地优先网络白名单"
NETWORK_SECURITY="composeApp/src/androidMain/res/xml/network_security_config.xml"
[[ -f "$NETWORK_SECURITY" ]] || fail "缺少 network_security_config.xml"
WHITELIST_DOMAINS="$(grep -oE '<domain[^>]*>[^<]+</domain>' "$NETWORK_SECURITY" \
  | sed -E 's/.*>([^<]+)<.*/\1/' | sed '/^$/d' | sort -u | paste -sd, -)"
[[ "$WHITELIST_DOMAINS" == "ip-api.com" ]] \
  || fail "network_security_config 明文白名单必须且只能是 ip-api.com（当前：${WHITELIST_DOMAINS:-空}）"
grep -q '<domain-config cleartextTrafficPermitted="true">' "$NETWORK_SECURITY" \
  || fail "network_security_config 缺少 ip-api.com 明文 domain-config"
grep -q '<base-config cleartextTrafficPermitted="false" />' "$NETWORK_SECURITY" \
  || fail "network_security_config 必须保持 base-config 禁止明文流量"

echo "== 校验和"
(cd "$OUT" && sha256sum -c SHA256SUMS) || fail "SHA256SUMS 校验失败"
for abi in "${ABIS[@]}"; do
  grep -q "Qraft-${VERSION}-${abi}.apk" "$OUT/SHA256SUMS" || fail "SHA256SUMS 缺少 ${abi} 条目"
done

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
APKSIGNER="$BUILD_TOOLS_DIR/apksigner"
if [[ ! -f "$APKSIGNER" && -f "$BUILD_TOOLS_DIR/apksigner.bat" ]]; then APKSIGNER="$BUILD_TOOLS_DIR/apksigner.bat"; fi

check_apk() {
  local apk="$1" expected="$2" badging native_line
  badging="$("$AAPT2" dump badging "$apk")" || fail "aapt2 dump badging 失败: $(basename "$apk")"
  grep -q "^package: name='cn.wait.qraft.mobile' versionCode='$CODE' versionName='$VERSION'" <<<"$badging" \
    || fail "$(basename "$apk") 包名/versionCode/versionName 与 version.properties 不一致"
  if grep -q "application-debuggable" <<<"$badging"; then
    fail "$(basename "$apk") 标记为 debuggable"
  fi
  if grep "uses-permission:" <<<"$badging" \
    | grep -vqE "cn\.wait\.qraft\.mobile\.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION|android\.permission\.INTERNET|android\.permission\.VIBRATE"; then
    fail "$(basename "$apk") 出现未登记的权限声明（本地优先约束仅允许 DYNAMIC_RECEIVER_NOT_EXPORTED、ip_parser 归属地查询所需的 INTERNET 与自定义触感所需的 VIBRATE）"
  fi
  # INTERNET 仅允许白名单域名 ip-api.com：要求 Manifest 声明 networkSecurityConfig（release 资源压缩会重命名 XML 文件）。
  if ! "$AAPT2" dump xmltree "$apk" --file AndroidManifest.xml 2>/dev/null | grep -q "networkSecurityConfig"; then
    fail "$(basename "$apk") 缺少 networkSecurityConfig（ip-api.com 白名单约束）"
  fi
  native_line="$(grep '^native-code:' <<<"$badging" || true)"
  if [[ "$expected" == "universal" ]]; then
    for abi in "${ABIS[@]}"; do
      grep -q "'$abi'" <<<"$native_line" || fail "通用 APK 缺少 $abi 原生库"
    done
  else
    grep -q "'$expected'" <<<"$native_line" || fail "$(basename "$apk") 未包含 $expected 原生库"
  fi
  "$APKSIGNER" verify --verbose "$apk" >/tmp/qraft-apksigner.log 2>&1 \
    || { cat /tmp/qraft-apksigner.log >&2; fail "apksigner 校验失败: $(basename "$apk")"; }
  grep -q "Verified using v2 scheme (APK Signature Scheme v2): true" /tmp/qraft-apksigner.log \
    || fail "$(basename "$apk") 未使用 v2 签名"
}

echo "== APK 元数据与签名"
check_apk "$APK" universal
for abi in "${ABIS[@]}"; do
  check_apk "$OUT/Qraft-${VERSION}-${abi}.apk" "$abi"
done

echo "== 体积预算"
APK_BYTES=$(wc -c < "$APK" | tr -d ' ')
AAB_BYTES=$(wc -c < "$AAB" | tr -d ' ')
APK_LIMIT=$((10 * 1024 * 1024))
ABI_APK_LIMIT=$((8 * 1024 * 1024))
AAB_LIMIT=$((12 * 1024 * 1024))
[[ "$APK_BYTES" -le "$APK_LIMIT" ]] || fail "通用 APK 超出 10 MiB 预算: $APK_BYTES"
[[ "$AAB_BYTES" -le "$AAB_LIMIT" ]] || fail "AAB 超出 12 MiB 预算: $AAB_BYTES"
for abi in "${ABIS[@]}"; do
  bytes="$(wc -c < "$OUT/Qraft-${VERSION}-${abi}.apk" | tr -d ' ')"
  [[ "$bytes" -le "$ABI_APK_LIMIT" ]] || fail "${abi} APK 超出 8 MiB 预算: $bytes"
done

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
  for abi in "${ABIS[@]}"; do
    file="Qraft-${VERSION}-${abi}.apk"
    sha="$(sha256sum "$OUT/$file" | cut -d' ' -f1)"
    bytes="$(wc -c < "$OUT/$file" | tr -d ' ')"
    grep -q "\"abi\": \"$abi\"" "$OUT/release-manifest.json" || fail "发布清单缺少 ${abi} 条目"
    grep -q "\"file\": \"$file\"" "$OUT/release-manifest.json" || fail "发布清单缺少 ${file}"
    grep -q "\"sha256\": \"$sha\"" "$OUT/release-manifest.json" || fail "发布清单 ${abi} sha256 不一致"
    grep -q "\"bytes\": $bytes" "$OUT/release-manifest.json" || fail "发布清单 ${abi} 体积不一致"
  done
fi

echo "verify-release 通过: version=$VERSION ($CODE) universal=${APK_BYTES}B abi×${#ABIS[@]} aab=${AAB_BYTES}B"
