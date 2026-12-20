#!/usr/bin/env bash
# CI 等价门禁：本地提交前跑这一条。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
source "$ROOT/scripts/gradle-env.sh"

"$GRADLE" :composeApp:testDebugUnitTest :composeApp:assembleDebug :composeApp:lintDebug --console=plain

if grep -R "TODO\|FIXME" composeApp/src/commonMain composeApp/src/androidMain --include='*.kt' >/dev/null; then
  echo "发现 TODO/FIXME/占位标记，请清理后再提交：" >&2
  grep -R "TODO\|FIXME" composeApp/src/commonMain composeApp/src/androidMain --include='*.kt' >&2
  exit 1
fi

bash "$ROOT/scripts/check-parity.sh"
bash "$ROOT/scripts/parity-report.sh" --check

for script in "$ROOT"/scripts/*.sh; do
  bash -n "$script"
done

echo "check 通过"
