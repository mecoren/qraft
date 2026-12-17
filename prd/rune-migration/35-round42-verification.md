# Rune 第四十二轮验收：上游最新快照续升与收尾交付

> 2026-12-17 · `desktop-rune` 0.3.8 · 基线 `main` @ `70bc3b8`（含第 40/41 轮未提交改动）
> 快照：`anomalyco/rune` `dev` @ `1482c1f0689b120057af28abb2aba28d8bb1e77b`（2026-12-17 10:01 +1100；接续第 41 轮 `bd587424`）
> 快照 `Cargo.lock` SHA-256：`64f6da8ab3239739bff6af799850df9fa905e9f5aa53dc9e4683120bd6070dab`
> 本包 `Cargo.lock` SHA-256：`1a2ad62f921786e55d422b22bd0d4f3d4b4db9ae0634d025be72b6ff409dc4e8`（4979 行）

## 1. 结论

| 项 | 结果 |
| --- | --- |
| 技术栈版本 | 快照续升到 `1482c1f`（上游 `dev` 2026-12-17 最新；距 `bd587424` 189 个提交：依赖瘦身 lock 4958→3457 行、`rune-el` 抽取与 shell hooks 重构、`rune-json`/`rune-edit` 新 API、字体 COLR 位图、`uber-shaders` 可选特性等） |
| 构建与测试 | `cargo check --all-targets` 通过（适配零改动）；`cargo fmt --check` 通过；`cargo test --locked` **483 passed / 0 failed / 2 ignored**；`cargo clippy --all-targets -- -D warnings` 通过 |
| 视觉抽查 | 新快照 headless 复拍 `welcome`（565 布局节点 / 528 字形）与 `settings` 正常，无阴影/字形回归；本轮未启用 `uber-shaders`（保持 lean flat-core 渲染路径，避免体积超预算） |
| 静态门禁 | `check-rune-parity --release` 23/23；`check-gpui-parity` 18/18；`fetch-rune-snapshot --check` commit/lock 一致 |
| 交付处理 | 工作区按逻辑分组提交并推送 `origin/main`；核对分支（仅 `main`，无待合并分支）与远端 `main` 同步 |

## 2. 变更

- `apps/desktop-rune/scripts/fetch-rune-snapshot.sh`：`RUNE_SNAPSHOT_COMMIT` 固定为 `1482c1f0689b120057af28abb2aba28d8bb1e77b`。
- `apps/desktop-rune/Cargo.toml`：快照版本注释同步 `1482c1f`（特性列表沿用 `retained-paint` / `partial-damage` / `text-full` 等；`rune-kit` 仍只启用 `syntax` / `code-editor` / `markdown` / `mermaid` / `math`）。
- `apps/desktop-rune/Cargo.lock`：按新快照重新解析（4979 行，sha256 `1a2ad62f…`）。
- `apps/desktop-rune/README.md`：构建节快照 commit、`Cargo.lock` 行数与指纹同步。

## 3. 复现

```bash
cd apps/desktop-rune
bash scripts/check.sh          # fmt --check + clippy -D warnings + test
bash scripts/fetch-rune-snapshot.sh --check
cd ../.. && node scripts/check-rune-parity.mjs --release && node scripts/check-gpui-parity.mjs
```

## 4. 边界

- 第 40/41 轮既有能力边界不变（Office 版式还原、Markdown WYSIWYG/完整 HTML、编辑器 LSP/Minimap/吸顶/缩进参考线、macOS/Linux 发布、Authenticode、NVDA/IME 真机、空载性能最终定稿）。
- 本轮 release 二进制仍为第 41 轮产物（同一份源码树除快照 patch 级升级外未改业务逻辑）；如需基于 `1482c1f` 的新发行包，按 `04-release-process.md` 重新执行 `cargo build --release --locked --no-default-features` 与打包脚本即可。
