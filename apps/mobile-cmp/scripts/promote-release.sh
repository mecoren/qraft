#!/usr/bin/env bash
# 灰度/正式发布推进与回滚记录：校验产物后按 internal -> closed -> staged -> production 顺序推进，
# 并把每个阶段写入 release/v<version>/rollout.json 作为可追溯证据。
# 用法：
#   bash scripts/promote-release.sh --version 1.5.0 --stage internal
#   bash scripts/promote-release.sh --version 1.5.0 --stage closed|staged|production
#   bash scripts/promote-release.sh --version 1.5.0 --rollback --reason "崩溃率升高"
#   bash scripts/promote-release.sh --version 1.5.0 --status
#   （可选 --dir <release-dir> 指向预发副本做流程演练）
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

VERSION=""
STAGE=""
DIR=""
ROLLBACK=0
STATUS=0
REASON=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --version) VERSION="${2:-}"; shift 2 ;;
    --stage) STAGE="${2:-}"; shift 2 ;;
    --dir) DIR="${2:-}"; shift 2 ;;
    --rollback) ROLLBACK=1; shift ;;
    --reason) REASON="${2:-}"; shift 2 ;;
    --status) STATUS=1; shift ;;
    *) echo "未知参数: $1" >&2; exit 1 ;;
  esac
done

[[ -n "$VERSION" ]] || { echo "缺少 --version" >&2; exit 1; }
if [[ -n "$DIR" ]]; then
  OUT="$DIR"
else
  OUT="$ROOT/release/v${VERSION}"
fi
RECORD="$OUT/rollout.json"
MANIFEST="$OUT/release-manifest.json"

PYTHON_BIN=""
for candidate in python3 python; do
  if command -v "$candidate" >/dev/null 2>&1 && "$candidate" -c 'import sys' >/dev/null 2>&1; then
    PYTHON_BIN="$candidate"
    break
  fi
done
[[ -n "$PYTHON_BIN" ]] || { echo "需要 Python 3 读写 rollout.json" >&2; exit 1; }

if [[ "$STATUS" == 1 ]]; then
  if [[ -f "$RECORD" ]]; then
    cat "$RECORD"
  else
    echo "版本 $VERSION 尚无灰度记录（$RECORD）"
  fi
  exit 0
fi

if [[ "$ROLLBACK" == 1 ]]; then
  [[ -f "$RECORD" ]] || { echo "没有可回滚的发布记录：$RECORD" >&2; exit 1; }
  [[ -n "$REASON" ]] || { echo "回滚需要 --reason 说明原因" >&2; exit 1; }
  "$PYTHON_BIN" - "$RECORD" "$REASON" <<'PY'
import datetime
import json
import sys

path, reason = sys.argv[1], sys.argv[2]
with open(path, encoding="utf-8") as fh:
    data = json.load(fh)
now = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
data["status"] = "rolled-back"
data["events"].append({"at": now, "action": "rollback", "reason": reason})
with open(path, "w", encoding="utf-8") as fh:
    json.dump(data, fh, ensure_ascii=False, indent=2)
    fh.write("\n")
print(f"已记录回滚：{data['versionName']}，原因：{reason}")
print("Play Console 手动动作：Release → Halt rollout / Roll back to previous release（见 docs/RELEASE.md）。")
PY
  exit 0
fi

[[ -n "$STAGE" ]] || { echo "缺少 --stage（internal / closed / staged / production）" >&2; exit 1; }
STAGES=(internal closed staged production)
STAGE_INDEX=-1
for i in "${!STAGES[@]}"; do
  if [[ "${STAGES[$i]}" == "$STAGE" ]]; then STAGE_INDEX="$i"; fi
done
[[ "$STAGE_INDEX" -ge 0 ]] || { echo "未知阶段: $STAGE（可选：${STAGES[*]}）" >&2; exit 1; }

echo "== 校验发布产物"
bash "$ROOT/scripts/verify-release.sh" "$OUT" >/dev/null

OPERATOR="$(git -C "$ROOT" config user.name 2>/dev/null || echo unknown)"
"$PYTHON_BIN" - "$RECORD" "$MANIFEST" "$VERSION" "$STAGE" "$STAGE_INDEX" "$OPERATOR" <<'PY'
import datetime
import json
import sys

record_path, manifest_path, version, stage, index, operator = sys.argv[1:7]
index = int(index)
stages = ["internal", "closed", "staged", "production"]
percents = {"internal": "团队内测", "closed": "5%", "staged": "20%", "production": "100%"}
with open(manifest_path, encoding="utf-8") as fh:
    manifest = json.load(fh)
if manifest.get("versionName") != version:
    sys.exit(f"release-manifest versionName={manifest.get('versionName')} 与 --version={version} 不一致")
now = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

if index == 0:
    data = {
        "schemaVersion": 1,
        "versionName": version,
        "versionCode": manifest.get("versionCode"),
        "commit": manifest.get("commit"),
        "status": "in-progress",
        "events": [],
    }
else:
    try:
        with open(record_path, encoding="utf-8") as fh:
            data = json.load(fh)
    except FileNotFoundError:
        sys.exit(f"请先推进 internal 阶段：缺少 {record_path}")
    if data.get("status") == "rolled-back":
        sys.exit("该版本已记录回滚；如需继续发布，请先按 docs/RELEASE.md 处理事故并创建新版本。")
    completed = [e.get("stage") for e in data["events"] if e.get("action") == "promote"]
    previous = stages[index - 1]
    if previous not in completed:
        sys.exit(f"阶段顺序不正确：需先完成 {previous}，当前已完成 {completed}")
    if stage in completed:
        sys.exit(f"阶段 {stage} 已推进过；禁止重复推进")

data["events"].append(
    {
        "at": now,
        "action": "promote",
        "stage": stage,
        "rollout": percents[stage],
        "commit": manifest.get("commit"),
        "apkSha256": manifest.get("artifacts", {}).get("apk", {}).get("sha256"),
        "operator": operator,
    }
)
data["currentStage"] = stage
if stage == "production":
    data["status"] = "released"
with open(record_path, "w", encoding="utf-8") as fh:
    json.dump(data, fh, ensure_ascii=False, indent=2)
    fh.write("\n")
print(f"已记录推进：{version} -> {stage}（{percents[stage]}）")
print("灰度渠道对应 Play Console 步骤与回滚预案见 docs/RELEASE.md。")
if stage != "production":
    nxt = stages[index + 1]
    print(f"下一阶段（观察窗口通过后）：bash scripts/promote-release.sh --version {version} --stage {nxt}")
PY
