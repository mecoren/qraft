# 第二十三轮实施计划：发版流水线与对齐度校验机制

> 2026-12-12 · 基线 `main` @ `38eb992`（desktop-rune 0.3.8）
> 口径沿用 `00-implementation-plan.md`：布局 / 信息架构以 Qraft GPUI/Tauri 版为准，
> 工艺 / 动效 / 性能以 `C:\Develop\project\00_AI\Argus` 为质量基准。
> 技术栈：rune + rune-kit（本机快照 `C:\Develop\project\00_AI\rune-dev`），不引入其它 UI 框架。

## 0. 开工审计（T+0 实测）

| 项 | 结论 |
| --- | --- |
| 基线门禁 | `bash scripts/check.sh` 退出码 0：fmt / clippy `-D warnings` / **240 passed / 0 failed / 1 ignored** |
| 工具面 | 46/46 目录（直接复用 GPUI `generated.rs`），工具页、编辑器工作区、文档三件套已交付 |
| CI | `.github/workflows/ci.yml` 有 lint / test / gpui-windows / gpui-linux / gpui-macos / audit，**无 rune 作业** |
| 发版 | `.github/workflows/release.yml` 只构建 Tauri 三平台产物，**无 rune 资产**；`scripts/` 无 rune 打包脚本 |
| 对齐度校验 | GPUI 有 `check-gpui-tools.mjs` / `check-gpui-ledger.mjs`，**rune 无可重复校验脚本**，只有人工审计与验收文档 |
| 依赖边界 | rune 为预发布框架，`Cargo.toml` 指向本机兄弟目录快照（约 185 MB）；干净 checkout 无法解析 path 依赖，因此 GitHub CI 不能编译本壳 |
| 遗留 UI 边界 | 编辑器标签条仍为横向滚动，无「全部标签」下拉（`01-acceptance.md` §10 登记） |

## 1. 完成条件（Oracle，全部可客观检查）

1. `cd apps/desktop-rune && bash scripts/check.sh` 退出码 0（fmt / clippy / test）。
2. `node scripts/check-rune-parity.mjs` 退出码 0，且 `prd/rune-migration/parity-report.md` 与实测一致：
   - 目录 46 项 = rune 执行分发 + 前端专属工具并集，无缺失 / 无多余；
   - 版本号在 `package.json`、根 `Cargo.toml`、`desktop-rune` / `desktop-gpui` / `tauri.conf.json` 五处一致；
   - README 快捷键表逐条能在源码中找到处理点；
   - 发版脚本、发版流程文档、CI 静态作业、验收边界章节均存在。
3. `node apps/desktop-rune/scripts/package.mjs` 产出
   `dist/Qraft-<ver>-Windows-Amd64-Rune-Portable.zip` + `.sha256`，zip 内含 exe / README / VERSION，
   文件名与 `release-asset-map.sh` 的规范化命名同构。
4. 编辑器标签数 ≥ 6 时显示「全部标签」下拉；下拉列出全部标签、点击切换、可关闭当前项；
   纯逻辑单测覆盖阈值与列表快照；headless 截图 `r23-editor-tabs.png` 非空。
5. 46 工具 headless 冒烟连续两遍 FAIL 0。
6. release 构建通过；同机性能不低于第二十二轮基线（可见 94–141 ms 热跑 / RSS ≤ 100 MB / 空闲 CPU ≤ 1%）。
7. `grep -rn "TODO\|FIXME\|placeholder" apps/desktop-rune/src` 无未登记占位。
8. 每阶段一笔 Conventional Commit（中文），最终合并 `main`，工作区干净。

## 2. 阶段与节点（时间为相对工时段，T+0 起）

### P0 基线与计划（T+0 – T+0.3h）— 完成

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P0-1 | 分支 `rune/round23-parity-release`；基线门禁读数 | `check.sh` 退出码 0（240 passed） |
| P0-2 | 本计划落盘 | 文档提交 |

### P1 对齐度校验机制（T+0.3 – T+1.8h）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P1-1 | `scripts/check-rune-parity.mjs`：五组静态校验（工具覆盖 / 版本同步 / 快捷键文档 / 发版接线 / 边界章节），`--write` 生成报告 | 本地退出码 0；故意改坏一处能非 0 |
| P1-2 | 修正校验发现的漂移（如有） | 退出码 0，报告 0 mismatch |
| P1-3 | CI 增加 `rune-static` 作业（ubuntu，Node only） | 本地等价命令通过；YAML 语法自检 |
| P1-4 | `prd/rune-migration/parity-report.md` 入库；`01-acceptance.md` 增补本轮机制说明 | 报告与实测一致 |

### P2 发版流水线（T+1.8 – T+3.6h）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P2-1 | `apps/desktop-rune/scripts/package.mjs`：release exe + README + VERSION + LICENSE → 版本化 zip + SHA256，Defender 占用重试 | 本地产出 zip，重新解压 exe 可启动 |
| P2-2 | `prd/rune-migration/04-release-process.md`：版本规则、构建校验、打包、验收、灰度（rc → stable）、正式发布、回滚预案 | 文档覆盖 Tauri `docs/release-checklist.md` 全阶段映射 |
| P2-3 | `docs/release-checklist.md` 增加 rune 便携版章节；根 `README`/`desktop-rune README` 接线 | 文档命令可复制执行 |
| P2-4 | 版本/资产命名与 `scripts/release-asset-map.sh` 同构约定写入文档 | 命名逐字一致 |

### P3 编辑器标签溢出下拉（T+3.6 – T+5.2h）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P3-1 | 纯逻辑：`tab_overflow_visible(count)` 阈值（≥6）+ 标签摘要快照 | 单测 ≥4 条（0/5/6/12） |
| P3-2 | 标签条右侧「全部标签」按钮 + 下拉面板：全部标签、脏点、当前项高亮、点击切换、关闭按钮 | headless 渲染断言 + 截图 |
| P3-3 | 键盘可达（role/label/focusable/press_on_return）与 Esc 关闭 | 代码审查 + 渲染断言 |

### P4 终门禁与交付（T+5.2 – T+7.2h）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P4-1 | 46 工具冒烟 ×2 | FAIL 0 ×2 |
| P4-2 | release 构建 + 性能三轮 | Oracle 6 达标 |
| P4-3 | 全量门禁 + parity 校验 + 打包复跑 | Oracle 1/2/3 达标 |
| P4-4 | `01-acceptance.md` §11、README、账本回填；合并 `main` | Oracle 8 达标 |

## 3. 风险与对策

| 风险 | 对策 |
| --- | --- |
| rune-dev 快照不在仓库内，GitHub CI 无法编译 | CI 只跑静态对齐校验（真实、可重复）；编译门禁由 `scripts/check.sh` 作为本地/发版前置强制执行，并在 README/发版文档登记为书面边界 |
| 校验脚本误报（源码正则脆） | 以目录为真相源；只在启动/分发文件中匹配带引号的 toolId；提供 `--write` 报告与逐项明细，误报即修脚本而非放宽断言 |
| 打包时 Defender 锁定新 exe | 复用 GPUI 便携脚本的 4 轮重试 + zip 内容校验 |
| 标签宽度无法在声明式布局中测量 | 用标签数量阈值（≥6）作为确定性判据；下拉是追加入口，不替代横向滚动 |
| 下拉与标签点击抢事件 | 下拉项独立 `on_press`；容器 `on_press` 与外层滚动分离；Esc 只关下拉 |

## 4. 执行结果

| 节点 | 状态 | 证据 |
| --- | --- | --- |
| P0 基线与计划 | 完成 | `check.sh` 240 passed / 0 failed / 1 ignored；本文件 |
| P1 对齐度校验机制 | 完成 | `check-rune-parity.mjs` 退出码 0（tools 46/46 · versions 0.3.8 · shortcuts 29/29 · todo 0）；改坏版本号负测退出码 1；CI `rune-static`；`parity-report.md` |
| P2 发版流水线 | 完成 | `package.mjs` 产出 27.4 MB zip（exe/README/VERSION）+ SHA256，`sha256sum -c` OK；`--release` 6/6；`04-release-process.md`、清单 §8、release.yml `rune-parity` 前置 |
| P3 标签溢出下拉 | 完成 | 阈值 ≥6；`editor_all_tabs_menu_appears_with_six_tabs` 通过；截图 `r23-editor-tabs.png`（7 标签 + 关闭项） |
| P4 终门禁与交付 | 完成 | 242 passed；46 冒烟 ×2 FAIL 0；release 构建 9m11s；热启动 64/81 ms、RSS 84.7–84.9 MB、空闲 0%；zip 27.4 MB + SHA256 |

### P4 收口读数

- 门禁：`cargo fmt --check` / `cargo clippy --all-targets -D warnings` / `cargo test` 242 passed。
- 冒烟：`every_tool_opens_and_renders` 连续两遍 `1 passed / 242 filtered`，FAIL 0。
- 对齐：`check-rune-parity --release` tools 46/46 · versions 0.3.8 · shortcuts 29/29 · todo 0 · release 6/6。
- 审计：`cargo audit` 豁免两条已知 quick-xml 告警后退出码 0。
- 性能：进程可见 2780 ms（Defender 首扫）/ 64 / 81 ms；RSS 84.7–84.9 MB；空闲 CPU 0%；
  应用内首帧 331–379 ms；release 68.4 MiB（71,729,152 B）。
- 制品：`Qraft-0.3.8-Windows-Amd64-Rune-Portable.zip`（28,731,190 B）+ `.sha256`，校验通过。
