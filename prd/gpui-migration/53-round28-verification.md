# 第二十八轮验收记录（PDF/Office 写路径、Argus 工艺、发版物料闭环）

> 2026-12-14 · 基线 `main` @ `f38da93`（`qraft-gpui` 0.3.8）
> 计划：`52-round28-completion-plan.md`
> 环境：Windows 11 x64 · Rust 1.100 · Node 24 · NSIS 3（Tauri 自带 `makensis`）
> 口径沿用 `00-master-plan.md`：布局/信息架构以 Tauri 为基准，组件工艺/动效/性能以 Argus（GPUI Kit 0.12.0）为基准。

## 1. 本轮交付

### 1.1 PDF 提取与合并

- `logic/pdf_edit.rs`：`parse_page_range`（`1-3,5,8-`，空=全部）、`extract_pages`（去重、保序、越界报错）、`merge_documents`（按文档顺序复制页面对象图）；加密文档返回可读错误，不 panic。
- `pdf_editor.rs`：工具栏下新增「页面操作」行——页码范围输入、提取为新 PDF、合并 PDF 文件；后台读取/重组，另存对话框默认 `<原名>-pages.pdf` / `<原名>-merged.pdf`，状态栏回填页数。
- 文案：`pdf_editor` 增加 `merge_files` 中英 key，修正 `readonly_title`（页面可预览与提取/合并）。
- 测试：页数/顺序/去重/越界/空选择/范围解析共 4 条（移除未使用的页面尺寸读取，保持交付面最小）。

### 1.2 Office xlsx 导出

- `logic/office_export.rs`：从共享模型生成最小 OOXML（多工作表、inlineStr、列字母），`workbook_to_xlsx`；zip + deflate。
- `office_editor.rs`：工作表工具栏新增「导出为 xlsx」，默认 `<原名>.xlsx`，失败走错误横幅；修复表格数据行因横向滚动包装层内容高度 auto 而塌为 0 的整片空白（给表格内容确定高度，保留横向滚动）。
- 测试：xlsx 经 `calamine` 回读后工作表名/单元格一致；列字母 A/Z/AA/AB。

### 1.3 Argus 工艺

- 窗口显示淡入：按 Argus `Fade` 采样与临时 `WS_EX_LAYERED` 实现并验证（alpha 44ms 65 → 135ms 233，结束后移除样式），但 A/B 实测 layered 路径把首帧中位从 **462ms** 拉到 **1805ms**（+1.34s），违反 550ms 预算，按性能优先**移除**；`evidence/r28-fade-probe.md` 记录全过程。
- 滚动条：`ScrollbarMode::Always`、enter/exit/expand 归零；track 10px、thumb 4px/inset 3/radius 2、hover/active 6px/inset 2/radius 3、最短 17px，颜色仍取 `--scrollbar-slider-*`。
- 侧栏：工具行/分类标题/底部行补 `active` 按压底色；右键菜单补 external-link / star / arrow 图标。
- 工具栏：`header_action(_disabled)` 补 `active` 按压底色。
- Tooltip：12px、行高 4/3、无投影、420px 换行。
- 证据：`prd/gpui-migration/evidence/r28-*.png`（本地，不入库）。

### 1.4 发版物料与 parity 13

- `release.yml`：GPUI job 增加 `cargo-cyclonedx` SBOM（`qraft-gpui-sbom-<platform>-<arch>.cdx.json`），随归档上传；`publish-extras` 校验和覆盖 SBOM。
- 新增 `scripts/check-gpui-release-assets.mjs`：重算 `SHA256SUMS` 每个文件哈希，拒绝缺失/未登记/清单自身；发布步骤执行。
- `ci.yml`：生成物检查补 `gen-gpui-about --check`。
- `verify-release-tag.mjs`：追加 GPUI About 版本与 CHANGELOG 日期一致校验。
- 新增 `prd/gpui-migration/05-release-process.md`：版本、构建、多平台打包、验收、rc 灰度、正式发布、回滚；parity 第 13 项守护。
- `check-gpui-parity.mjs` 升为 **13/13**；台账更新后分布 **647 / 403 / 217**。

### 1.5 台账与文档

- 13 行逐行复核：11 行降级/砍掉 → 已实现（json/regex×2/qrcode/markdown/text_compare/folder/text_editor×3/office），2 行调整为降级（pdf_editor-022 从「已实现」纠正、office_editor-008 从砍掉改为降级）。
- `04-capability-decision-table.md` 更新 CAP-02/03/07/09/10；`PORTABLE-README.md`、`42-parity-report.md`、`00-master-plan.md` 同步能力与 13/13。

## 2. 质量门禁

| 项 | 结果 |
| -- | ---- |
| `cargo fmt --all -- --check`（GPUI） | 退出码 0 |
| `cargo clippy --all-targets -- -D warnings`（GPUI） | 退出码 0 |
| `cargo test --locked`（GPUI） | **592 passed / 0 failed**（第二十八轮收口批次；移除 3 项死代码测试，第二十九轮新增 4 例后为 596） |
| 根 workspace `cargo fmt --all --check` / `cargo test --workspace --locked` | fmt 0；**458 passed / 0 failed / 1 ignored**（core 261 / runtime 83 / tauri 85 + 集成 29） |
| `node scripts/check-gpui-parity.mjs` | **13/13**（第二十九轮新增第 14 项后为 14/14） |
| `check-gpui-release-assets.mjs` 正/负向 | 正向 0；翻转字节后 1 |
| `check-gpui-installer.mjs` | 40 扩展名一致、安装/卸载对称、流水线接线 |
| `check-gpui-tools.mjs` / `check-gpui-ledger --strict` | 46/46；1267 行、647·403·217 |
| `gen-gpui-{theme,i18n,catalog,about}.mjs --check` | 全部一致（2339 keys / 48 entries / 20 versions） |
| `check-gpui-budgets.mjs` | exe **82.44MB** / 便携 zip **29.04MB** / 安装器 **20.81MB**，全部通过（90 / 32 / 24MB 预算） |
| `verify-release-tag.mjs v0.3.8 --skip-git` | 退出码 0（含 About 日期） |
| `pnpm typecheck` / `pnpm lint` / `pnpm prettier --check` | 0 error（159 warnings）/ 全部符合 |
| `pnpm test`（前端全量） | **191/191 文件、2222/2222 用例通过**（负载清空复跑；首轮并发构建下 4 文件 7 例超时，SearchDialog 单文件 27/27 佐证为负载） |

## 3. 冒烟与性能

### 3.1 46 工具 release 冒烟

```text
TOTAL 46 FAIL 0
TOTAL 46 FAIL 0
```

前两轮在最终 release 源码的等价二进制副本上执行（差异仅为已删除的未使用代码与注释）；最终二进制重建后由第二十九轮以 `TOTAL 46 FAIL 0` 再次复验。

### 3.2 性能

A/B 中「无淡入」配置的两轮 release 采样（`dist/gpui-perf-nofade.json`）：

| 轮次 | 外部可见 | 首帧 | RSS | 空闲 CPU |
| ---- | -------- | ---- | --- | -------- |
| 1 | 3301ms（首轮 Defender 冷扫） | 473ms | 64.5MB | 0% |
| 2 | 501ms | 452ms | 64.4MB | 0% |
| 中位 | 1901ms（含冷扫） | **462.5ms** | **64.45MB** | **0%** |

### 3.3 发布物料

- 便携包：`dist/gpui-r28-test/Qraft-GPUI-0.3.8-Windows-Amd64.zip` **29.04MB**（exe + README + VERSION，平铺）。
- 安装器：`dist/gpui-installer-r28-test/Qraft-GPUI-0.3.8-Windows-Amd64-Setup.exe` **20.81MB**（未签名 NSIS）。
- 预算：exe 82.44MB / zip 29.04MB / installer 20.81MB，全部在 90 / 32 / 24MB 门禁内。

### 3.4 UI 实测

- `r28-pdf-pageops.png`：3 页样例 PDF 打开后显示页面位图、逐页文本，以及「页面操作」行（范围输入、提取为新 PDF、合并 PDF 文件…）。
- `r28-office-fixed.png`：2×2 xlsx 打开后表头 A/B 与数据行 `name/value`、`Qraft/42` 正常显示；工具栏含「导出为 xlsx」。修复前同一文件只有表头、数据行整片空白。
- `evidence/r28-fade-probe.md`：release 进程运行时采样 `WS_EX_LAYERED` 与 alpha（44ms 65 → 135ms 233，180ms 后样式移除）；`PrintWindow` 不反映 layered alpha，故不用截图作证。

## 4. 未覆盖 / 已知边界

- PDF 表单/批注编辑、页面坐标叠加未做（需要表单面板与页面命中层）；PDF 仍单文档。
- Office 版式渲染与 xlsx 单元格编辑未做；导出的是解析模型，不保留原文件样式。
- 菜单快捷键提示（标签右键菜单 `Ctrl+S`）与「菜单打开时隐藏 Tooltip」（菜单期间拉长 Tooltip 显示延迟）已由第二十九轮关闭；侧栏 Up/Down/Home/End/PageUp/PageDown 亦在第二十九轮实现。窗口显示淡入经 A/B 后因首帧 +1.34s 移除（`evidence/r28-fade-probe.md`）。
- macOS/Linux 仍只有 CI 真编与 `cargo test`；安装器未签名，代码签名/公证未进入。
- CI Windows runner 无交互桌面，46 工具 GUI 冒烟只留本地 release 门禁；CI 以无头用例 `restored_catalog_tools_open_and_render` 承担覆盖。
- `gpui-kit` 保持 0.12.0：Argus 钉同版 + vendor `gpui-pre 0.3.15` 补丁；1.0.0 切换到官方 GPUI 0.3.0，会脱离 1:1 工艺基线。

## 5. 结论

本轮计划内交付全部落地，Oracle 各项均有实测输出：

1. **写路径补齐**：PDF 可按范围提取页、按顺序合并多文件，Office 工作表可导出 xlsx；两套逻辑均为纯函数并有往返/越界/顺序测试，产物可由 `lopdf` / `calamine` 回读。
2. **Argus 工艺**：滚动条常显与尺寸、侧栏行按压态、菜单图标、Tooltip 无投影落地；窗口淡入完成实现与运行时验证，但 A/B 证明 layered 路径首帧 +1.34s，按性能预算回退并登记。
3. **发版链路**：GPUI SBOM 进入发布矩阵，校验和由脚本重算并覆盖归档/安装器/SBOM；About 生成物与 CHANGELOG 日期纳入 tag 门禁；灰度/回滚从一段说明升级为可执行流程；parity 13/13。
4. **台账与代码一致**：13 行复核后 647 已实现 / 403 降级 / 217 砍掉，CAP-02/03/07/09/10 与 README、关于页能力边界同步。
5. **边界如实登记**：PDF 表单/批注、Office 版式与单元格编辑、Markdown WYSIWYG、签名/公证、macOS/Linux 真机未做；菜单快捷键提示与菜单期间 Tooltip 抑制已在第二十九轮关闭，均已写入 §4 与决策表。
