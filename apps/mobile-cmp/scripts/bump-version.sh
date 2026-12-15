#!/usr/bin/env bash
# 版本号统一入口：version.properties 是 Gradle 与 AppInfo 的共同来源。
# 用法：bash scripts/bump-version.sh 1.2.3
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="${1:-}"

if [[ ! "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "用法: bash scripts/bump-version.sh X.Y.Z" >&2
  exit 1
fi

CURRENT_CODE="$(grep '^versionCode=' "$ROOT/version.properties" | cut -d= -f2)"
NEXT_CODE=$((CURRENT_CODE + 1))

cat > "$ROOT/version.properties" <<EOF
versionName=$VERSION
versionCode=$NEXT_CODE
EOF

sed -i "s/const val VERSION_NAME = \"[0-9.]*\"/const val VERSION_NAME = \"$VERSION\"/" \
  "$ROOT/composeApp/src/commonMain/kotlin/cn/wait/qraft/mobile/core/AppInfo.kt"
sed -i "s/const val VERSION_CODE = [0-9]*/const val VERSION_CODE = $NEXT_CODE/" \
  "$ROOT/composeApp/src/commonMain/kotlin/cn/wait/qraft/mobile/core/AppInfo.kt"

echo "versionName=$VERSION versionCode=$NEXT_CODE"
echo "记得同步 apps/mobile-cmp/CHANGELOG.md 与 docs/PARITY.md 的版本证据。"
