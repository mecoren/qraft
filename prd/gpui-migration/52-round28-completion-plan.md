# 第二十八轮实施计划（PDF/Office 写路径、Argus 窗口动效、发版物料闭环）

> 基线：`main` @ `f38da93`（GPUI 586 tests / 46 工具 / parity 12/12 / 台账 637·409·221）· 日期：2026-12-14
> 口径（沿用第十九轮并再次确认）：
> - **布局与信息架构**：Qraft Tauri+React 为基准。
> - **组件工艺、交互细节、动效、运行时性能**：Argus（GPUI Kit 0.12.0）为唯一基准。
> - Argus 的任务管理器业务页面、顶部页签导航、48px 标题栏、22px 状态栏不复刻。
> - 不升级 `gpui-kit`：Argus `src-gpui/Cargo.toml:21` 仍钉 `=0.12.0` + vendor
>   `gpui-pre 0.3.15` 补丁；crates.io 当日发布的 1.0.0 已切换到官方 GPUI 0.3.0
>   crate，升级会同时丢失 Argus 补丁基线与 1:1 工艺参照，故本轮保持 0.12.0。

## 0. 本轮真实差距

| # | 差距 | Tauri 基准 | GPUI 现状 |
| - | ---- | ---------- | --------- |
| G1 | PDF 缺少写路径 | `PdfEditor.tsx` 支持按范围提取页、合并多文档、表单填写与标注叠加 | `pdf_editor.rs` 只有元数据/逐页文本/位图预览/导出文本，不能产出新 PDF |
| G2 | Office 缺 xlsx 导出 | `OfficeEditor.tsx:216` 编辑工作表后「导出为 xlsx」另存新文件 | `office_editor.rs` 只有 Word 段落写回与纯文本导出，xlsx 只读 |
| G3 | 窗口显示无动效 | — | Argus `window_motion.rs` 显示时 180ms 淡入；GPUI 壳直接呈现，无过渡 |
| G4 | 工具栏按钮缺按压态 | — | `config::header_action` / `header_action_disabled` 只有 hover 底色；Argus 按钮 `active` 有独立 press 底色 |
| G5 | GPUI 发布物料无 SBOM | `release.yml` Tauri 构建生成 CycloneDX SBOM 并随 Release 发布 | GPUI job 只产出归档/安装器；`publish-extras` 的校验和不覆盖 SBOM |
| G6 | 台账 PDF/Office 行落后于代码 | — | 第 26–27 轮恢复 PDF 位图、Office docx 写回后，相关「降级/砍掉」行未逐行复核 |

## 1. 范围决策

- **PDF**：本轮补齐「提取页（范围输入）+ 合并多文件」写路径，复用 Rune 已验证的
  `pdf_edit::{extract_pages, merge_documents}` 纯函数（Rune 通过 `#[path]` 复用
  GPUI `logic/pdf.rs`，反向回灌不引入新依赖）。表单/标注写入登记为下一批：
  需要表单域面板与页面坐标交互，单批做不完不硬塞。
- **Office**：复用 Rune `logic/office_export.rs`（其 `use super::office` 正是
  GPUI 的 `logic/office.rs`），补「导出为 xlsx」；Word 继续走保留格式的
  `office_edit`，不替换。
- **窗口动效**：只做显示淡入（lazy layered 样式，结束即移除），不做隐藏到托盘/
  最小化的整套 motion；后者需要托盘生命周期，与 Argus 业务形态强绑定。
- **发版**：GPUI job 生成 CycloneDX SBOM，随归档一起上传、纳入校验和；
  parity 增加第 13 项固定该契约。签名/公证仍无证书，不进入。
- 不改已发布数据契约；不新增第三方 Rust 依赖（PDF 用现有 lopdf，xlsx 用现有 zip）。
- 版本号仍以 `apps/desktop-tauri/package.json` 为准，本轮不发版、不打 tag。

## 2. 阶段与节点

### P0 基线与计划（T+0.5h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P0-1 | 记录基线 | GPUI 586 passed；fmt/clippy 0；parity 12/12 | 实测输出 |
| P0-2 | 本计划 + 账本登记 | 计划可复核 | `git status` |
| P0-3 | 提交计划 | `docs(gpui): 第二十八轮 PDF/Office/动效/发版计划` | `git log -1` |

### P1 Office xlsx 导出（T+2h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P1-1 | `logic/office_export.rs`：从 Rune 回灌 `workbook_to_xlsx`（最小 OOXML，含 sharedStrings/列宽/行号），补模块声明与 3 条往返测试 | 导出的 xlsx 可被 `calamine` 重新解析，单元格文本/列数一致 | `cargo test logic::office_export` |
| P1-2 | `office_editor.rs` 工具栏：Sheet 文档显示「导出为 xlsx」；保存对话框默认 `<原名>.xlsx`；失败走错误横幅 | 按钮仅在 Sheet 文档可用；导出后状态栏提示 | 无头 UI 测试 + 手工导出 |
| P1-3 | 提交 | `feat(gpui): Office 工作表导出 xlsx` | `git log -1` |

### P2 PDF 提取与合并（T+3h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P2-1 | `logic/pdf_edit.rs`：从 Rune 回灌 `extract_pages` / `merge_documents` / `page_sizes`（只保留写路径所需函数），补 3 条页数/内容测试 | 单页提取、跨文档合并后页数与顺序正确；加密/损坏输入返回可读错误 | `cargo test logic::pdf_edit` |
| P2-2 | `pdf_editor.rs` 工具栏：页码范围输入（`1-3,5,8-`，空=全部）+「提取为新 PDF」；「合并 PDF…」多选文件，与当前文档按选择顺序合并；保存对话框与错误横幅 | 提取/合并成功后状态栏显示页数；无文档时按钮禁用 | 无头 UI 测试 + 手工产物核对 |
| P2-3 | 提交 | `feat(gpui): PDF 提取页与合并写路径` | `git log -1` |

### P3 Argus 窗口动效与交互工艺（T+3h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P3-1 | `platform` 窗口显示淡入（临时 `WS_EX_LAYERED`、180ms 三次缓出、结束后移除样式）实现并做 A/B：有淡入首帧中位 1805ms、无淡入 462ms，按 550ms 预算**移除**，证据 `evidence/r28-fade-probe.md` | 运行时 alpha 采样；A/B 性能对照；移除后首帧恢复 | API 采样 + 两次 perf |
| P3-2 | 滚动条主题对齐 Argus：`ScrollbarMode::Always`、enter/exit/expand 全 0、thumb 4px/inset 3/radius 2、hover 6px、最短 17px；历史页裸 `Scrollbar` 同步 | 滚动条常显、无淡出，尺寸与 Argus 一致 | 截图 + 主题单测 |
| P3-3 | 侧栏 `tool_row` / `category_header` / `footer_row` 补 `active` 按压底色；右键菜单补图标、危险色（删除）与快捷键提示；工具栏 `header_action` 补 press 态 | hover / press / 选中三态可区分 | 无头 hover/press 测试 + 截图 |
| P3-4 | Tooltip 对齐 Argus：`.shadow_none()`、行高 4/3、系统字体 fallback；菜单打开时隐藏的互斥守卫 | Tooltip 12px、无投影；菜单打开不弹 | 截图 + 单测 |
| P3-5 | 提交 | `feat(gpui): 交互工艺对齐 Argus（窗口淡入经 A/B 移除）` | `git log -1` |

### P4 发布物料与 parity 第 13 项（T+3h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P4-1 | `release.yml` GPUI job：`cargo-cyclonedx` 生成 `qraft-gpui-sbom-<platform>-<arch>.cdx.json` 并随 artifact 上传；`publish-extras` 校验和纳入 GPUI SBOM | 归档 + 安装器 + SBOM 同批发布 | YAML 解析 + 负向删除接线退出 1 |
| P4-2 | 新增 `scripts/check-gpui-release-assets.mjs`：解析 `Qraft-GPUI-<ver>-SHA256SUMS.txt`，重算每个文件哈希、拒绝缺失/未登记文件/清单自身；接入 release.yml 校验和步骤与 parity | 本机临时目录产物正向 0；翻转一个字节负向 1 | 脚本实测 |
| P4-3 | `ci.yml` 生成物检查补 `gen-gpui-about --check`；`verify-release-tag` 追加 GPUI About 版本/日期与双日志一致；46 工具验收由已有无头用例 `restored_catalog_tools_open_and_render` 承担（CI Windows runner 无交互桌面，GUI 冒烟只留本地 release 门禁） | CI YAML 解析 0；`verify-release-tag --skip-git` 0；无头用例通过 | 脚本实测 |
| P4-4 | 新增 `prd/gpui-migration/05-release-process.md`：rc 灰度 → soak → stable、近两稳定版资产保留、撤包与用户数据安全回滚；parity 增加文档锚点检查 | 文档覆盖六个环节；parity 检查能发现删除 | 文档 + 负向自测 |
| P4-5 | `check-gpui-parity.mjs` 第 13 项「发布物料与 SBOM」；报告脚本与 `42-parity-report.md` 升为 13/13 | parity 13/13 | 实测输出 |
| P4-6 | 提交 | `ci(gpui): 发布 SBOM、校验和与灰度文档纳入 parity` | `git log -1` |

### P5 台账回填与文档（T+2h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P5-1 | `01-ui-parity-inventory.md` 逐行复核（审计已定位 8 条陈旧行）：office_editor-009 / markdown_editor-006 / text_editor-010/011 / text_compare-013 / json_formatter-014 / qrcode_tool-013 → 已实现；pdf_editor-022 从「已实现」纠正为「降级」；office_editor-008 从砍掉(CAP-03) → 降级；folder_analyzer-018、regex_tester-014/015、text_editor-023 一并复核 | `check-gpui-ledger --strict` 通过，状态分布更新 | 脚本输出 |
| P5-2 | `04-capability-decision-table.md`：CAP-07 视频解码、CAP-09 图片 Ctrl+V 的过期表述改为已实现；PDF/Office 写路径本轮的降级边界写入 | 决策表与代码一致 | 逐条对照 |
| P5-3 | `PORTABLE-README.md` / `42-parity-report.md` / `00-master-plan.md` 更新本轮能力与 13/13 口径 | 文档不再出现相反表述 | 逐条对照代码 |
| P5-4 | 提交 | `docs(gpui): 第二十八轮能力台账与发布口径` | `git log -1` |

### P6 全量门禁与交付（T+3h）

| 节点 | 任务 | 交付标准 |
| ---- | ---- | -------- |
| P6-1 | GPUI `fmt` / `clippy -D warnings` / `cargo test --locked` ×2 | 全绿，≥592 tests |
| P6-2 | 根 workspace 测试、`src-tauri` fmt/clippy/check、前端 prettier/lint/typecheck/全量 vitest | 全部退出码 0 |
| P6-3 | parity / tools / ledger / installer / budgets / 生成物 `--check` | 全部退出码 0，parity 13/13 |
| P6-4 | release 构建、46 工具冒烟 ×2、性能三轮、安装器复建 | `TOTAL 46 FAIL 0` ×2；首帧 ≤550ms、RSS ≤100MB、空闲 CPU ≤1% |
| P6-5 | `53-round28-verification.md` + 账本回填 + 最终提交 | 证据可复核，工作区干净 |

## 3. 验收 Oracle

1. `cargo test --locked`（`apps/desktop-gpui`）连续两轮全绿，测试数 ≥592。
2. `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` 退出码 0。
3. PDF：提取单页/范围、合并两份文档的产物页数正确；加密/损坏输入不 panic。
4. Office：xlsx 导出后可被重新解析，工作表名/单元格文本与视图一致。
5. 窗口淡入完成运行时 alpha 采样与 A/B（有淡入 1805ms / 无淡入 462ms），按 550ms 首帧预算移除并记录证据；其余 Argus 工艺保留。
6. parity **13/13**；删除 GPUI SBOM 接线或校验和条目可复现退出 1。
7. 46 工具 release 冒烟连续两轮 `TOTAL 46 FAIL 0`；性能三轮均达预算。
8. 每阶段独立提交；截图/录屏/产物留在本地，不进入版本库。

## 4. 风险与对策

| 风险 | 对策 |
| ---- | ---- |
| PDF 合并夹带原文档书签/表单导致页数错乱 | 只复制页面对象与必要资源，测试断言页数/顺序；加密文档直接返回错误 |
| xlsx 导出丢失列宽/空单元格 | 以 `calamine` 回读断言单元格坐标；空单元格不写、列宽按字符数估算 |
| 临时 layered 样式破坏 Mica 或窗口尺寸 | 只在新窗口首次显示时加样式，动画结束立即移除；最大/还原前确保样式已清 |
| 窗口动画线程与 GPUI 主线程竞争 | 只投递 PostMessage/SetLayeredWindowAttributes，不跨线程碰 GPUI 状态 |
| SBOM 生成失败拖垮发布 | `cargo install ... || true` 与生成失败降级为告警；parity 检查接线而非本机产物 |
| 测试写入真实用户目录 | PDF/Office 导出测试全部走临时目录与内存字节 |

