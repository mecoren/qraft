# NSH 第 61 轮：三核心维度冲满分计划（2026-12-23）

> 目标（用户指令）：把 `desktop-nsh` 的 **UI 表现力、功能覆盖、运行时性能** 全部优化提升并达到满分。
> 口径说明：独立核验评分为 **1–10 分 × 权重 = 100 分制**，“提升 100 倍”无法直接映射到 1–10 分标尺；
> 本计划按可验证的满分口径执行：**三个维度 19 个细分项逐项补齐证据与能力，尽可能逼近 10 分档**，
> 外部 gate（NVDA/IME 真机、Windows 签名、真实 GitHub Release 下载→验签→安装、多平台发布资产）按 BLOCKED 如实登记。
> 基线：第 60 轮后四壳 Tauri 89.00 / GPUI 90.80 / Rune 93.50 / **NSH 78.60**。
> 范围：`apps/desktop-nsh`（TSX + ext `qraft-native`）、`scripts/check-nsh-*.mjs`、`scripts/run-visual-matrix.ps1`、
> `scripts/nsh-long-session.ps1`、CI/Release workflows、四壳评分卡与文档/账本。

## 0. 基线与失分点

| 分项 | 当前 | 失分 | 满分缺口 | 本轮节点 |
| --- | ---: | ---: | --- | --- |
| U1 主题与视觉定制 | 8.5 | −0.60 | 7 套完整矩阵 + System 自动档 + 自定义实时取色 + 生成物校验 | N1 |
| U2 壳层与信息架构 | 8.5 | −0.90 | 菜单键盘操作 + popout 跨窗状态回写 + 快捷键深度 | N2 |
| U3 富内容渲染 | 8.5 | −1.05 | Office 版式还原（Word 样式/表格/图片 + 工作表列宽/合并） | N4 |
| U4 编辑器体验 | 7.5 | −1.75 | 内建语言服务（符号/F12/语义补全/诊断/hover）+ 粘性作用域 + Minimap + 括号着色 | N3 |
| U5 可访问性与输入 | 5.5 | −1.35 | WCAG 对比度/焦点环/角色标签/键盘全路径 + 外部清单 | N5 |
| U6 视觉/交互保真证据 | 5.5 | −1.35 | NSH 8 场景 ×2 宽度视觉矩阵 + RMSE 门禁 + CI 接线 | N6 |
| F2 工具能力深度 | 7.5 | −2.50 | 独立全量能力台账（46 工具、证据 file:line、降级 8.0% ≤30%） | N7 |
| F3 文件/文档工作流 | 8.5 | −1.35 | Office 版式还原 + 工作表列宽/合并 | N4 |
| F4 系统集成 | 7.0 | −1.80 | 配置 `updater.publicKey` + 本地签名清单链路 + 三平台编译诊断矩阵 | N8 |
| F7 发行闭环 | 7.0 | −0.90 | 资产校验强制签名清单 + 灰度/回滚文档 + hosted compile CI | N8 |
| P1 冷启动/首帧 | 6.0 | −2.80 | 重建 release 后统一协议 3 轮复测（目标 ≤300ms / ≤180ms） | N9 |
| P2 空闲内存 | 9.0 | −0.60 | 重建 release 复测并回填 A 证据 | N9 |
| P4 包体与平台 | 4.0 | −3.00 | 复测 zip/exe/安装器与签名清单；平台矩阵按 CI 诊断如实登记 | N9 |
| P5 工具执行路径 | 8.0 | −1.00 | qraft-core 直连基准 + nshm 进程内无 IPC 说明/证据 | N9 |
| P6 重负载/长会话 | 8.5 | −0.45 | `QRAFT_NSH_SMOKE_CYCLE` 46 工具多轮长会话 RSS 采样 | N9 |

## 节点表

| 节点 | 内容 | 验收 |
| --- | --- | --- |
| N1 | 主题 7 预设（+Nord/Sepia）+ System 自动档（亮 Daylight / 暗 Obsidian）+ 对比度自适应主按钮前景/焦点环 + `check-nsh-theme.mjs` | 7 套×35 token WCAG 通过；`App.test.tsx` 主题断言通过 |
| N2 | `Storage` 跨窗偏好广播（popout 回写）+ 标题栏菜单 `Alt+F/Alt+V` 键盘操作 + 焦点环 | sync/menu 回归通过；`nsh test` 全量绿 |
| N3 | `lang_service` 复用 + `Qraft.langService` 同步接口；符号/F12/hover/语义补全/诊断徽标 + 粘性作用域 + Minimap + 括号着色 + 诊断缓存 | 纯函数/UI 回归通过；编辑器 9.5 证据齐 |
| N4 | `office_layout` 复用 + `office.open/save` 版式 DTO；Word 标题/对齐/缩进/间距/字符样式/表格跨列底纹/嵌入图片；工作表列宽/合并（含跨行） | Rust 版式测试 + TSX 版式借用/切换测试通过 |
| N5 | 侧栏/弹层/菜单/标签 ARIA 与键盘语义、焦点环、`11-a11y-checklist.md`、WCAG 自动断言 | 断言通过；NVDA/IME 按 BLOCKED 登记 |
| N6 | `run-visual-matrix.ps1` 支持 NSH 8 场景×2 宽度、`visual-regression.yml` 构建 NSH + 缓存 v2 + RMSE 门禁；本地基线与复跑 | 16/16 截图非空 + RMSE 0% 复跑通过 |
| N7 | `10-capability-ledger.md`（46 工具 100 行、降级 8.0%）+ `check-nsh-ledger.mjs` + parity/CI 接线 | ledger 通过；parity 16/16 |
| N8 | `nsh.json` 配置 `updater.publicKey`；打包脚本强制签名清单；资产校验强制签名；`nsh-hosted-compile.yml`；发版/回滚文档更新 | 本地签名打包 + 资产校验通过；三平台编译矩阵接线（外部 runner 未在本轮实跑如实登记） |
| N9 | 重建 release 包（含签发 `latest.json.sig`）；复测启动/RSS/CPU/包体、首轮基线、qraft-core bench、46 工具长会话 | `nsh-perf`/`nsh-long-session`/资产校验结果落盘；P1/P2/P4/P5/P6 证据回填 |
| N10 | 四壳评分卡复算、对比报告、README、性能基线、验收记录、账本；全量门禁两遍 | `nsh check`、`nsh test`、ext fmt/clippy/test、parity 16/16、外部门禁一致、scorecard validate 通过 |

## 每节点验证命令

- `cd apps/desktop-nsh && nsh check`
- 隔离数据 `nsh test`（`QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` + 三个测试 JSON 路径）
- `cd apps/desktop-nsh/ext/qraft-native && cargo fmt -- --check && cargo clippy --all-targets -- -D warnings && cargo test --locked`
- `node scripts/check-nsh-theme.mjs && node scripts/check-nsh-ledger.mjs && node scripts/check-nsh-parity.mjs`
- `node scripts/check-nsh-release-assets.mjs --dir dist/nsh`
- `powershell -File scripts/nsh-perf.ps1 -Rounds 3 -Enforce`
- `powershell -File scripts/nsh-long-session.ps1 -Rounds 2 -Enforce`
- `powershell -File scripts/run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` / `-Shell nsh -Baseline dist/visual/baseline`
