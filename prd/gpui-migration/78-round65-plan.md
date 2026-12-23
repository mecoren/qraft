# GPUI 第 65 轮：端到端三阶段交付计划（2026-12-23）

> 目标：在 `apps/desktop-gpui` 中按「功能对齐 → UI 优化 → 性能优化」三阶段完成与 Tauri 参考壳的
> 功能/交互对齐与生产级交付，保持 `main` 始终可运行，每个大步骤提交后合并并推送 `origin/main`。
>
> Oracle：`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test --locked`
> 全绿；`check-gpui-parity --release`、`check-gpui-capability-ledger`、`check-gpui-i18n` 通过；
> 视觉/性能/长会话/冒烟/可访问性有实测证据；提交均已合并推送。

## 0. 基线核对（已完成）

| 项 | 结果 |
| --- | --- |
| 主分支 | `git pull --ff-only` 已是最新；远端 3 个 feature 分支（`mobile-cmp-v1.7` / `rune-round52-parity-exceed` / `rune-round59-fullscore`）均已合入 `main`，无待合并提交 |
| gpui / gpui-kit 版本 | crates.io 最新：`gpui-kit 1.1.0`（2026-12-21）、`gpui 0.3.0`（2026-12-09），无更新预发布；`gpui-kit` GitHub main 的 `crates/kit/Cargo.toml` 版本仍为 `1.1.0`。当前 `apps/desktop-gpui/Cargo.toml` 锁 `gpui-kit = "=1.1.0"`，`Cargo.lock` 中 `gpui 0.3.0`，满足「最新版本（含测试版）」要求，不降级 |
| 基线测试 | `cargo test --locked`：**690 passed / 0 failed**（22.49s） |
| 基线评分 | 四壳评分卡 GPUI **95.15**（U3 9.5 / U5 8.5 / F4 8.0 / F7 8.5 / P1 8.0 / P4 8.0，其余 10） |
| 能力台账 | 106 行 = 已实现 102 / 降级 4 / 砍掉 0（3.8%） |
| 实测基线 | release 启动 trace：平台建窗 165ms + D3D 初始 164ms、应用壳约 8ms，first-frame 347ms（负载窗口 external 573ms） |
| 差距审计 | 壳层 15 条、工具批 A 25 条、工具批 B 22 条（只读对照 Tauri 源码，已排除已登记降级） |

## 1. 阶段一 · 功能对齐（功能第一）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| F1.1 DOCX 导出保真 | `office_edit::rewrite_docx_paragraphs` 跳过文本未变的段落（保留多 run/超链接/样式），`office_editor` 仅提交变更行 | 新增单测：未修改段落 XML 原样保留、修改段落重写；全量测试绿 | 25 min |
| F1.2 Markdown 编码保真 | 复用 `qraft_runtime::media::text_encoding` 探测/解码/按原编码写回；UTF-16 BOM 不误判二进制；状态栏显示真实编码 | 新增单测：GB18030/UTF-8 BOM/UTF-16 往返；全量测试绿 | 30 min |
| F1.3 Markdown 外部修改冲突 | 冲突条四选：覆盖保存 / 重新加载 / 磁盘快照对比 Tab / 取消；不再二次保存静默覆盖 | 新增 UI 回归：首次保存拦截、覆盖写盘、重载还原、快照 Tab 生成 | 35 min |
| F1.4 壳层语言切换保留态 | `set_language` 不再清空全部工具视图；文档/编辑器工具 relocalize 保留内容与 Tab；其余工具维持重建 | 新增测试：Markdown 输入与文本编辑器 Tab 切换语言后保留；文档工具新语言生效 | 35 min |
| F1.5 Popout Toast | 每个窗口（主窗 / popout）登记 Toast 接收方，`notify` 按活动窗口投递；popout 复制/错误反馈本窗可见 | 新增测试：popout 壳登记后 `toast_bus::notify` 路由到 popout | 20 min |
| F1.6 壳层交互修复 | 快捷键录制点击外部取消/再次点击关闭；搜索替换框隔离方向键/Enter；标题栏最大化图标实时刷新；设置搜索跳转自动切工具子标签 | 定向单测 + 全量测试绿 | 35 min |
| F1.7 搜索与快捷键补强 | 全局搜索功能模式模糊匹配 + 相关度排序；核对 Tauri `useToolShortcutActions.execute` 实际仅注册 Base64/Hash/JsonFormatter/Nanoid/Ulid/Uuid 6 个工具（GPUI 已覆盖），补充 Regex 单元测试页签 Ctrl+Enter；更新检查按平台/架构取资产 + 安装方式标签 | 定向单测（模糊排序、setting tab 锚点、更新资产选择）+ 全量测试绿 | 45 min |
| F1.8 JSON/Regex 对齐 | JSON 树视图与 JSONPath/JMESPath 使用智能解析输入；Tab 栏横向滚动并跟随活动 Tab；Regex 用例多行输入、会话持久化 mode、编译错误点击定位选中列 | 新增单测/UI 回归 + 全量测试绿 | 40 min |
| F1.9 工具逻辑批 A | Base64 切方向清空输出并自动重算；Hash handoff 切文本模式/切模式清旧结果；Gzip Ctrl+L 清文件结果；QR 粘贴切扫描+大预览；HTML 希腊实体与 NBSP；XML 单根严格校验；Basic Auth 头大小写/空白；JWT nbf 有效态与浮点时间；XSD 输入上限 10MiB | 每项纯逻辑/路由单测 + 全量测试绿 | 45 min |
| F1.10 Markdown 编辑增强 | Markdown 文件与格式快捷键（Ctrl+S/O/N/Shift+S/W、Ctrl+B/I/E、Ctrl+Alt+1/2）；粘贴/拖入图片保存到共享 `markdown_assets` 并插入引用 + `mdasset:` 预览解析；二进制文件「仍要打开」 | 新增单测/UI 回归（快捷键、图片落盘与解析、强制打开）+ 全量测试绿 | 45 min |

阶段一门禁：fmt / clippy / `cargo test --locked` ×2 / parity / i18n / ledger；提交 → 合并 `main` → 推送。

## 2. 阶段二 · UI 优化（保持 Linear 设计语言）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| U2.1 设置通用页溢出 | 「从 Rune 导入偏好」/「剪贴板智能检测」卡片文本列 `min_w_0 flex_1`，按钮不再裁切；核对 1200/960 两档 | 960×640 截图按钮完整可见；定向测试 | 15 min |
| U2.2 JSON 工具栏溢出 | 输入区次要动作收敛进「更多」下拉（排序/转换为/时间戳等保留可达），主操作固定可见；960 宽不截断 | 1200/960 截图无截断；定向测试 | 30 min |
| U2.3 Regex 窄窗三栏 | 调整三栏比例与参考列表语法/说明列宽，消除 960 宽下说明逐字换行 | 960×640 截图目检 + 测试 | 20 min |
| U2.4 能力文案校正 | 更新 Office footer、Markdown/PDF 提示与「关于→能力边界」zh/en 文案（含版式还原、表格/HTML 内联编辑、编码、快捷键等），重建 i18n 生成物 | `check-gpui-i18n` 通过；截图目检 | 20 min |
| U2.5 视觉走查与瑕疵修复 | 1200×800 + 960×640 覆盖欢迎/设置/关于/浮层/代表工具；修发现的裁切/对齐/空态问题；PDF 空态工具栏补可读标签 | 截图矩阵证据；parity/release-assets 相关检查通过 | 40 min |

阶段二门禁：同上 + 截图矩阵 + `run-visual-matrix`（如基线可用）；提交 → 合并 `main` → 推送。

## 3. 阶段三 · 性能优化（动效/视觉/交互/运行时）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| P3.1 渲染热路径 | 消除渲染期大文本克隆（Markdown 状态栏等）；JSON 树解析/统计按输出与折叠状态缓存；正则/Shell 渲染期重复分配收敛 | 全量测试绿；release 性能脚本读数不劣于基线 | 40 min |
| P3.2 内存与长会话 | 复核工具视图缓存上限与淘汰策略、大缓存边界（Mermaid/公式/图片）；重跑 3 轮长会话 | `gpui-long-session.ps1` 稳态增长 ≤20% | 30 min |
| P3.3 启动与交互 | release 启动 trace 复核（应用侧 ≤10ms）；动效 reduced-motion 覆盖与关键交互反馈检查 | trace 与性能脚本落盘 JSON | 30 min |
| P3.4 生产构建验证 | release 重建（后台）+ 便携包 + Windows 安装器重打 + SBOM/SHA256 + 预算门禁；全量冒烟、UIA、性能、长会话 | `check-gpui-budgets --strict`、`check-gpui-release-assets`、`gpui-smoke.ps1` FAIL 0、a11y 0 未命名 | 60 min |

阶段三门禁：fmt / clippy / 全量测试 ×2 / parity / i18n / ledger / budgets / assets / 性能与长会话；
提交 → 合并 `main` → 推送；落盘 `prd/gpui-migration/79-round65-verification.md` 与账本行。

## 4. 边界声明（不伪装完成）

- 仍为能力降级（外部 gate / 架构边界）：外部 LSP、加密 PDF、Base64 音视频内嵌播放、非 Windows 视频转 GIF、完整 TipTap 级 WYSIWYG、NVDA/真机输入法走查、Authenticode/公证、非 Windows 真机发布资产。
- Linux/macOS 仅由源码/测试与 CI 覆盖；本轮不新增多平台发布资产。
