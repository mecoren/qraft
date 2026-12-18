#!/usr/bin/env bash
# 本地发布门禁：单测 → Debug → Release APK/AAB → 校验和与体积报告。
# 前置：JDK 21、Android SDK（compileSdk 37.2）、keystore.properties（见 docs/RELEASE.md）。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
source "$ROOT/scripts/gradle-env.sh"

VERSION="$(grep '^versionName=' version.properties | cut -d= -f2)"
CODE="$(grep '^versionCode=' version.properties | cut -d= -f2)"
OUT="$ROOT/release/v${VERSION}"

if [[ ! -f keystore.properties ]]; then
  echo "缺少 keystore.properties；先按 docs/RELEASE.md 配置签名。" >&2
  exit 1
fi

echo "== 单元测试"
"$GRADLE" :composeApp:testDebugUnitTest --console=plain

echo "== Debug APK"
"$GRADLE" :composeApp:assembleDebug --console=plain

echo "== Release APK / AAB"
"$GRADLE" :composeApp:assembleRelease :composeApp:bundleRelease --console=plain

mkdir -p "$OUT"
cp "composeApp/build/outputs/apk/release/composeApp-release.apk" "$OUT/Qraft-${VERSION}-universal.apk"
cp "composeApp/build/outputs/bundle/release/composeApp-release.aab" "$OUT/Qraft-${VERSION}.aab"

(
  cd "$OUT"
  sha256sum "Qraft-${VERSION}-universal.apk" "Qraft-${VERSION}.aab" > SHA256SUMS
)

echo
echo "== 产物校验"
bash "$ROOT/scripts/verify-release.sh" "$OUT"

echo
echo "versionName=${VERSION} versionCode=${CODE}"

echo
echo "== 产物"
ls -lh "$OUT"
echo "校验和：" && cat "$OUT/SHA256SUMS"
