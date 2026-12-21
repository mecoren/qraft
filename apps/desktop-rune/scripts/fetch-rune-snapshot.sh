#!/usr/bin/env bash
# 拉取 / 校验 desktop-rune 依赖的 rune 快照。
#
# rune 尚未发布到 crates.io，`apps/desktop-rune/Cargo.toml` 通过 path 依赖
# 仓库兄弟目录的 `.refs/rune`。自托管 runner 预置该快照；托管 runner 用本脚本
# 按固定 commit 浅克隆，使编译门禁可在干净 checkout 上复现。
#
# 用法：
#   bash scripts/fetch-rune-snapshot.sh --check          # 只校验现有快照
#   bash scripts/fetch-rune-snapshot.sh                  # 缺失时克隆固定 commit
#   QRAFT_RUNE_SNAPSHOT=/tmp/rune bash scripts/... --fetch
#   RUNE_SNAPSHOT_REPO=https://gh-proxy.com/https://github.com/anomalyco/rune.git \
#     bash scripts/fetch-rune-snapshot.sh --fetch
set -euo pipefail
cd "$(dirname "$0")/.."

# 与 2026-12-22 第 58 轮升级记录一致（上游 dev HEAD）；升级 rune 快照时同步改这里并重跑全量门禁。
RUNE_SNAPSHOT_COMMIT="${RUNE_SNAPSHOT_COMMIT:-9c801146bf1fea6c7742718566d84a1931efaecf}"
RUNE_SNAPSHOT_REPO="${RUNE_SNAPSHOT_REPO:-https://github.com/anomalyco/rune.git}"

snapshot_rel="$(sed -n 's/^rune = { path = "\(.*\)\/crates\/rune".*/\1/p' Cargo.toml)"
if [ -z "$snapshot_rel" ]; then
  echo "无法从 Cargo.toml 解析 rune 快照路径" >&2
  exit 1
fi
snapshot="${QRAFT_RUNE_SNAPSHOT:-$snapshot_rel}"
# 只做展示用的绝对化；目录不存在也必须成功（CI 首次拉取前 .refs 父目录可能不存在）。
if command -v realpath >/dev/null 2>&1; then
  snapshot="$(realpath -m "$snapshot")"
fi

lock_sha() {
  node -e "const c=require('node:crypto'),f=require('node:fs');console.log(c.createHash('sha256').update(f.readFileSync(process.argv[1])).digest('hex'))" "$1"
}

check_snapshot() {
  if [ ! -f "$snapshot/crates/rune/Cargo.toml" ] || [ ! -f "$snapshot/Cargo.lock" ]; then
    echo "✗ rune 快照缺失：$snapshot（期望 crates/rune/Cargo.toml 与 Cargo.lock）" >&2
    return 1
  fi
  local head="unknown"
  if git -C "$snapshot" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    head="$(git -C "$snapshot" rev-parse HEAD)"
  fi
  echo "✓ rune 快照：$snapshot"
  echo "  commit: $head"
  echo "  lock sha256: $(lock_sha "$snapshot/Cargo.lock")"
}

if [ -f "$snapshot/crates/rune/Cargo.toml" ] && [ -f "$snapshot/Cargo.lock" ]; then
  check_snapshot
  exit 0
fi

if [ "${1:-}" = "--check" ]; then
  check_snapshot
  exit 1
fi

mkdir -p "$(dirname "$snapshot")"
if [ -e "$snapshot" ]; then
  echo "快照目录存在但内容不完整：$snapshot；请手动检查或删除后重试" >&2
  exit 1
fi

echo "克隆 rune 快照 $RUNE_SNAPSHOT_COMMIT → $snapshot"
git init -q "$snapshot"
git -C "$snapshot" remote add origin "$RUNE_SNAPSHOT_REPO"
git -C "$snapshot" fetch --depth 1 origin "$RUNE_SNAPSHOT_COMMIT" -q
git -C "$snapshot" checkout -q FETCH_HEAD

head="$(git -C "$snapshot" rev-parse HEAD)"
if [ "$head" != "$RUNE_SNAPSHOT_COMMIT" ]; then
  echo "✗ 快照 commit 不符：$head（期望 $RUNE_SNAPSHOT_COMMIT）" >&2
  exit 1
fi
check_snapshot
