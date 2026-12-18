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

mkdir -p "$OUT"
if ! bash "$ROOT/scripts/changelog-section.sh" "$VERSION" > "$OUT/RELEASE_NOTES.md"; then
  echo "CHANGELOG.md 缺少版本 $VERSION 的条目，先补更新日志再发布。" >&2
  exit 1
fi
if [[ ! -s "$OUT/RELEASE_NOTES.md" ]]; then
  echo "RELEASE_NOTES.md 为空。" >&2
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

APK_FILE="Qraft-${VERSION}-universal.apk"
AAB_FILE="Qraft-${VERSION}.aab"
APK_BYTES="$(wc -c < "$OUT/$APK_FILE" | tr -d ' ')"
AAB_BYTES="$(wc -c < "$OUT/$AAB_FILE" | tr -d ' ')"
APK_SHA256="$(cd "$OUT" && sha256sum "$APK_FILE" | cut -d' ' -f1)"
AAB_SHA256="$(cd "$OUT" && sha256sum "$AAB_FILE" | cut -d' ' -f1)"
COMMIT="$(git -C "$ROOT" rev-parse HEAD 2>/dev/null || echo unknown)"
CREATED_AT="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
cat > "$OUT/release-manifest.json" <<EOF
{
  "schemaVersion": 1,
  "applicationId": "cn.wait.qraft.mobile",
  "versionName": "$VERSION",
  "versionCode": $CODE,
  "commit": "$COMMIT",
  "createdAt": "$CREATED_AT",
  "artifacts": {
    "apk": {
      "file": "$APK_FILE",
      "bytes": $APK_BYTES,
      "sha256": "$APK_SHA256"
    },
    "aab": {
      "file": "$AAB_FILE",
      "bytes": $AAB_BYTES,
      "sha256": "$AAB_SHA256"
    }
  },
  "minSdk": 24,
  "targetSdk": 37
}
EOF

echo
echo "== 产物校验"
bash "$ROOT/scripts/verify-release.sh" "$OUT"

echo
echo "versionName=${VERSION} versionCode=${CODE}"

echo
echo "== 产物"
ls -lh "$OUT"
echo "校验和：" && cat "$OUT/SHA256SUMS"
