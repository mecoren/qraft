# 03 · desktop-nsh 验证日志

> 版本 `0.3.8` · 分支合并顺序 `N0 → N1 → N2 → N3+N4 → N5 → N6`（每步 `--no-ff` 回 `main`）。
> 本日志只记录可复跑的验证命令与实测读数；截图留在本地 `gui-test-screenshots/`（已忽略）。

## 1. N0 基线

| 检查 | 结果 |
| --- | --- |
| `cargo fmt -- --check` / `cargo clippy --all-targets -- -D warnings` | 通过 |
| `cargo test` | 21 passed |
| `cargo build` + 启动 3s | 进程存活 |
| `--smoke` | `ok=true version=0.3.8 catalog=48 tools=46 backend=10` |
| `--list-tools` | 46 行 |

## 2. N1 壳层

| 检查 | 结果 |
| --- | --- |
| `cargo test` | 35 passed |
| 视觉走查（本地截图） | welcome / settings / palette / about / tool 五路由；修复 175% DPI 下列表被 1.75 倍放大与浮层偏移，根视口按 `window()/pixel_ratio` 约束 |
| 关键几何 | 标题栏 32、侧栏 224/56、KPI 4 列（宽 ≥1024）、工具卡 4 列（1200 逻辑宽） |

## 3. N2 工具引擎

| 检查 | 结果 |
| --- | --- |
| `cargo test` | 186 passed |
| `cargo clippy --all-targets -- -D warnings` | 0 |
| `--smoke-tools` | 45/46 PASS（video_to_gif 待样例，N3 关闭） |
| UI 样例执行（`QRAFT_NSH_SAMPLE=1`） | Base64 → `UXJhZnQ=`；JSON 美化；密码生成器输出；状态耗时 / 复制按钮渲染 |

## 4. N3+N4 全工具与平台

| 检查 | 结果 |
| --- | --- |
| `cargo test --locked` | 199 passed |
| `--smoke-tools` ×2 | `TOTAL 46 PASS 46 FAIL 0`（两轮均退出 0） |
| 深色 + en-US（隔离 prefs） | 设置 4 分节、7 主题卡片、英文侧栏/工具名、Obsidian 选中正常 |
| 窗口态还原 | 写入 1400×800 物理后启动，客户端 1400×840（高度按 480 逻辑点下限夹取） |
| 单实例 | 第二实例 `HasExited=True`，仅保留 1 个进程 |
| 更新源 | `curl latest.json` HTTP 200（version 0.3.8） |
| 偏好持久化 | `prefs.json` 复用 GPUI `PrefsStore`；`config.json.tool_prefs.nsh_ui` 保存 accent/animations；写入保留其它字段 |

## 5. N5 发版链路

| 检查 | 结果 |
| --- | --- |
| `node scripts/check-nsh-parity.mjs` | 9/9 PASS |
| `node scripts/verify-release-tag.mjs v0.3.8 --skip-git` | ✓ 7 处版本一致，双更新日志齐全 |
| `node scripts/check-gpui-parity.mjs` | 18/18（未破坏既有壳门禁） |
| `package-nsh-installer.ps1 -DryRun` | 参数契约通过（本机无 makensis，安装器在 CI 构建） |
| 工作流 YAML | `ci-nsh.yml`（1 job）/ `release-nsh.yml`（audit/build-windows/publish）解析通过 |

## 6. N6 最终验证

（release 构建、打包、资产校验、性能采样、全量门禁结果在完成时回填。）

| 检查 | 结果 |
| --- | --- |
| `cargo build --release --locked` | 待回填 |
| `node apps/desktop-nsh/scripts/package-windows.mjs --skip-build --out-dir dist/nsh` | 待回填 |
| `node scripts/check-nsh-release-assets.mjs --dir dist/nsh` | 待回填 |
| `scripts/nsh-perf.ps1 -Rounds 3` | 待回填 |
| 根 workspace `cargo fmt --check` / `clippy` / `test` | 待回填 |
| 前端 `pnpm prettier --check` / `lint` / `typecheck` / `test` | 待回填 |
