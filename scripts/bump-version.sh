#!/usr/bin/env bash
# 统一升级 Qraft 版本号 —— 唯一升级入口
# 用法: scripts/bump-version.sh 0.2.0
#
# 版本唯一数据源: apps/desktop-tauri/package.json 的 version 字段
# - 前端(SettingsPanel / WelcomePage)在构建时经 Vite define 自动注入
#   __APP_VERSION__,无需手动修改任何前端源码
# - 本脚本同步其余后端配置:
#   根 Cargo.toml [workspace.package]（qraft-core / qraft-runtime / qraft-tauri 继承）
#   apps/desktop-tauri/src-tauri/Cargo.toml 与 tauri.conf.json
#   apps/desktop-gpui/Cargo.toml / apps/desktop-rune/Cargo.toml / apps/desktop-nsh/nsh.json
# - Rust 端 app_version 命令使用编译期 CARGO_PKG_VERSION,随 Cargo.toml 自动同步
set -euo pipefail

if [ "$#" -ne 1 ]; then
  echo "Usage: $0 <new-version>"
  echo "Example: $0 0.2.0"
  exit 1
fi

NEW_VERSION="$1"

# 校验 SemVer 格式 (MAJOR.MINOR.PATCH,可选 - prerelease)
if ! echo "$NEW_VERSION" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$'; then
  echo "ERROR: invalid SemVer: $NEW_VERSION"
  echo "Expected format: MAJOR.MINOR.PATCH (e.g. 0.2.0 or 1.0.0-rc.1)"
  exit 1
fi

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

# 使用 Node 同步 package.json 与 tauri.conf.json(保证 JSON 语法正确)。
# 多行内联 node -e 在 Windows Git Bash 下会静默失效(退出码 0 但不执行,
# 见 windows-shell-quirks 记忆),改写临时 .cjs 脚本执行后清理。
BUMP_TMP="$(mktemp bump-XXXXXX.cjs)"
trap 'rm -f "$BUMP_TMP"' EXIT
cat > "$BUMP_TMP" << 'EOF'
const fs = require('fs');
const v = process.argv[2];
const pkgPath = 'apps/desktop-tauri/package.json';
const tcPath = 'apps/desktop-tauri/src-tauri/tauri.conf.json';
const pkg = JSON.parse(fs.readFileSync(pkgPath, 'utf8'));
const oldPkg = pkg.version;
pkg.version = v;
fs.writeFileSync(pkgPath, JSON.stringify(pkg, null, 2) + '\n');
const tc = JSON.parse(fs.readFileSync(tcPath, 'utf8'));
const oldTc = tc.version;
tc.version = v;
fs.writeFileSync(tcPath, JSON.stringify(tc, null, 2) + '\n');
console.log('apps/desktop-tauri/package.json:', oldPkg, '->', v);
console.log('apps/desktop-tauri/src-tauri/tauri.conf.json:', oldTc, '->', v);
const nshPath = 'apps/desktop-nsh/nsh.json';
const nsh = JSON.parse(fs.readFileSync(nshPath, 'utf8'));
const oldNsh = nsh.version;
nsh.version = v;
fs.writeFileSync(nshPath, JSON.stringify(nsh, null, 2) + '\n');
console.log('apps/desktop-nsh/nsh.json:', oldNsh, '->', v);
EOF
node "$BUMP_TMP" "$NEW_VERSION"

# JSON.stringify 会把短数组逐元素换行展开,和 prettier 的「能放一行就放一行」
# 冲突;每次升版本都因此把整个 tauri.conf.json 重排一遍(数十行无关 diff)。
# 写完立刻交回 prettier 收敛,让 bump 只留下 version 那一行改动。
pnpm --dir apps/desktop-tauri exec prettier --write package.json src-tauri/tauri.conf.json >/dev/null

# Cargo.toml 用 awk 在目标版本段内替换 version 字段,不影响 [dependencies] 中的版本。
# 根 manifest 改 [workspace.package](三个后端 crate 继承),三个 app shell 改 [package]。
replace_cargo_version() {
  local manifest="$1"
  awk -v new="\"$NEW_VERSION\"" '
    /^\[workspace\.package\]/ {in_pkg=1; print; next}
    /^\[package\]/ {in_pkg=1; print; next}
    /^\[/ {in_pkg=0; print; next}
    in_pkg && /^version[[:space:]]*=/ {print "version = " new; next}
    {print}
  ' "$manifest" > "$manifest.tmp" && mv "$manifest.tmp" "$manifest"
}

for manifest in \
  Cargo.toml \
  apps/desktop-tauri/src-tauri/Cargo.toml \
  apps/desktop-gpui/Cargo.toml \
  apps/desktop-rune/Cargo.toml; do
  replace_cargo_version "$manifest"
done
echo "Cargo manifests -> $NEW_VERSION"

# 验证七处一致
PKG_VER=$(node -e "console.log(require('./apps/desktop-tauri/package.json').version)")
TC_VER=$(node -e "console.log(JSON.parse(require('fs').readFileSync('apps/desktop-tauri/src-tauri/tauri.conf.json','utf8')).version)")
WS_VER=$(grep -E '^version\s*=' Cargo.toml | head -n 1 | sed -E 's/^version\s*=\s*"([^"]+)".*/\1/')
APP_VER=$(grep -E '^version\s*=' apps/desktop-tauri/src-tauri/Cargo.toml | head -n 1 | sed -E 's/^version\s*=\s*"([^"]+)".*/\1/')
GPUI_VER=$(grep -E '^version\s*=' apps/desktop-gpui/Cargo.toml | head -n 1 | sed -E 's/^version\s*=\s*"([^"]+)".*/\1/')
RUNE_VER=$(grep -E '^version\s*=' apps/desktop-rune/Cargo.toml | head -n 1 | sed -E 's/^version\s*=\s*"([^"]+)".*/\1/');
NSH_VER=$(node -e "console.log(JSON.parse(require('fs').readFileSync('apps/desktop-nsh/nsh.json','utf8')).version)")

if [ "$PKG_VER" = "$NEW_VERSION" ] && [ "$TC_VER" = "$NEW_VERSION" ] && [ "$WS_VER" = "$NEW_VERSION" ] \
  && [ "$APP_VER" = "$NEW_VERSION" ] && [ "$GPUI_VER" = "$NEW_VERSION" ] \
  && [ "$RUNE_VER" = "$NEW_VERSION" ] && [ "$NSH_VER" = "$NEW_VERSION" ]; then
  echo "VERSION_SYNC_OK: $NEW_VERSION"
else
  echo "VERSION_MISMATCH: pkg=$PKG_VER tc=$TC_VER workspace=$WS_VER app=$APP_VER gpui=$GPUI_VER rune=$RUNE_VER nsh=$NSH_VER"
  exit 1
fi

echo ""
echo "Next steps:"
echo "  1. cargo update -p qraft-core -p qraft-runtime -p qraft-tauri"
echo "     (cd apps/desktop-tauri/src-tauri && cargo update -p qraft -p qraft-tauri)"
echo "     (cd apps/desktop-gpui && cargo update -p qraft-gpui -p qraft-core -p qraft-runtime)"
echo "     (cd apps/desktop-rune && cargo update -p desktop-rune -p qraft-core)"
echo "     (cd apps/desktop-nsh && cargo update -p qraft-nsh -p qraft-core -p qraft-runtime)"
echo "  2. 写两份更新日志(同一次提交):"
echo "     - CHANGELOG.md:新增 ## [X.Y.Z] 段 + 尾部 compare 链接"
echo "     - apps/desktop-tauri/src/lib/changelog.ts:CHANGELOG_VERSIONS 头部插入 VersionInfo(双语)"
echo "     提炼口径: git log v<prev>..HEAD 按功能合并,忽略 docs/style/chore"
echo "  3. 跑 CI 等价检查(prettier/lint/typecheck/test + fmt/clippy/cargo test)"
echo "  4. git commit -m \"chore(build): bump version to $NEW_VERSION\""
echo "  5. git tag v$NEW_VERSION && git push origin main --tags"
echo ""
echo "Note: 前端版本号无需修改 —— SettingsPanel / WelcomePage 在构建时"
echo "      由 Vite 从 apps/desktop-tauri/package.json 自动注入 __APP_VERSION__。"
