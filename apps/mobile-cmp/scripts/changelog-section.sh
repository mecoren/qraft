#!/usr/bin/env bash
# 从 CHANGELOG.md 提取指定版本的条目，供发布说明与门禁复用。
# 用法：bash scripts/changelog-section.sh 1.2.0
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="${1:-}"
VERSION="${VERSION#v}"

if [[ -z "$VERSION" ]]; then
  echo "用法: bash scripts/changelog-section.sh X.Y.Z" >&2
  exit 1
fi

if ! awk -v ver="$VERSION" '
  BEGIN { found = 0 }
  index($0, "## [" ver "]") == 1 { found = 1; print; next }
  found && index($0, "## [") == 1 { exit }
  found { print }
  END { if (!found) exit 2 }
' "$ROOT/CHANGELOG.md"; then
  echo "CHANGELOG.md 缺少版本 $VERSION 的条目（需要 ## [$VERSION]）" >&2
  exit 1
fi
