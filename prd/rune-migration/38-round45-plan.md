# Rune 第四十五轮实施计划：最新 dev 快照、Tauri 能力差距收口与生产交付

> 2026-12-19 · 基线 `main` @ `a2b2283`（`origin/main` 已同步，`feat/rune-round44` / `feat/mobile-cmp-v1.1` / `feat/mobile-cmp-v1.2` 均已合并）
> 目标：将 `apps/desktop-rune` 升级到互联网最新 rune / rune-kit `dev` 快照（收尾固定上游 `e3e36f92`，相对上轮 `774adeac` +58 提交），
> 按 Tauri 实现为唯一功能基准收口第 44 轮登记的剩余可落地差距，完成全量回归、性能验证与生产级 release 交付。
> 完成条件（Oracle）：
> 1. `fetch-rune-snapshot --check` 与快照 commit `e3e36f92` 一致，`Cargo.lock` 指纹入档。
> 2. `apps/desktop-rune/scripts/check.sh`（fmt / clippy / test）连续两次退出码 0。
> 3. 46 工具 headless 冒烟 ×2；全部无头场景与关键窄宽场景退出码 0 且 PNG 非空。
> 4. 新增能力均有单元/无头回归测试覆盖；静态门禁（parity `--release`、GPUI、三壳报告、external、i18n）通过。
> 5. release 构建 + 便携包 + NSIS 安装器 + 复验 + 性能门禁（首帧 ≤550ms / RSS ≤100MB / idle CPU ≤1%）通过。
> 6. 每个大步骤独立提交并合并进 `main`，主分支始终可运行；验收文档 / README / 账本同步。

## 0. 基线勘察

| 项 | 结论 |
| --- | --- |
| 主分支 | `main` @ `a2b2283` 干净；`origin/main` 无新提交；所有特性分支已合并，无需额外合并 |
| rune 快照 | `.refs/rune` 上轮 `774adeac`；上游 `dev` 最新 `e3e36f92e`（2026-12-19 09:40 +1100，+58 提交：FxHash/分配池/文本换行/Markdown/ButtonSkin/FindBar 等性能与控件修复） |
| 上轮遗留差距 | 文本比较多文档与交换两侧；重复检测结果表/统计/TSV 导出；文件夹分析结构化报告区；编辑器本地文件历史；全局搜索字段索引/逐文件替换/分页；图片工具剪贴板图片粘贴；单实例文件转发 |
| 参考实现 | Tauri：`apps/desktop-tauri/src/tools/TextCompare.tsx`、`DuplicateDetector.tsx`、`folder-analyzer/`、`code-editor-workspace/FileHistoryDialog.tsx`；GPUI `text_editor` 复用 `FileHistoryStore` |

## 1. 分阶段原子节点

### P0 基线与计划（0.25h）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| P0-1 | 建分支 `feat/rune-round45`；核对主分支/特性分支合并状态与上游快照 | 分支基于最新 `main`；快照 commit 记录 | 5 min |
| P0-2 | 本计划文档 + `.goal-loop-ledger.md` 追加第 45 轮段 | 文档落档；账本含目标/Oracle/轮次表 | 10 min |

### P1 最新 rune / rune-kit 快照升级（0.5h + 编译）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| P1-1 | `.refs/rune` 升到上游 `dev` 最新 `e3e36f92`；同步 `fetch-rune-snapshot.sh` 固定 commit、`Cargo.toml` / README 快照说明 | `bash scripts/fetch-rune-snapshot.sh --check` 输出 commit 一致与 lock sha；`Cargo.lock` 一致 | 10 min |
| P1-2 | 适配新快照编译并跑质量门禁 | `bash scripts/check.sh` 退出 0（fmt/clippy/test） | 20 min |

### P2 Tauri 能力差距收口（按原子提交）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| P2-A | 文本比较：多文档标签（新建/切换/关闭/固定/重命名/持久化到 prefs）与交换 A/B 两侧 | 新增行为测试通过；无头场景渲染正常；prefs 往返测试 | 40 min |
| P2-B | 重复检测：值/数量结果表、总计/不重复/重复汇总、`统计不重复项` 开关、复制表格、TSV 导出、按策略去重写回输入 | 结果表/统计/去重用例通过；TSV 含表头与计数；无头场景 | 35 min |
| P2-C | 文件夹分析：扫描报告结构化区（概览卡片 + 按扩展名/分类/文本指标/最大文件表格 + 截断提示）与搜索按文件分组摘要 | 结构化视图与聚合逻辑单测通过；无头场景 | 35 min |
| P2-D | 编辑器：本地文件历史（覆盖保存前快照、列表/恢复/对比/清空）、标签多选对比与补丁导出 | 快照写入/读取/恢复/清空测试通过；对比与补丁导出测试通过 | 45 min |
| P2-E | 全局搜索：字段索引/锚点高亮/逐文件替换/分页 | 搜索结果与替换行为测试通过；无头场景 | 30 min |
| P2-F | 图片工具 Ctrl+V 剪贴板图片粘贴；单实例第二次启动文件参数转发（`on_open_files`） | 剪贴板图片路径测试；转发/打开文件测试通过 | 25 min |

### P3 全量验证（0.75h）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| P3-1 | `check.sh` ×2、46 工具冒烟 ×2 | 两次退出码 0、通过数一致 | 20 min |
| P3-2 | 全场景无头矩阵（1200×800 + 900×640/800×600 关键页，含新增场景） | 全部退出 0、PNG 非空 | 15 min |
| P3-3 | 静态门禁（`check-rune-parity --release`、`check-gpui-parity`、三壳报告、external、i18n、`git diff --check`） | 全部退出 0 | 10 min |

### P4 生产交付（构建等待）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| P4-1 | `cargo build --release --locked --no-default-features`（fat LTO，后台） | release exe 生成、体积预算内 | 35–40 min |
| P4-2 | 便携包 + SHA256 + SBOM + `verify-portable`；NSIS 安装器 + 契约校验 | zip ≤28MiB、Setup ≤24MB；校验通过 | 15 min |
| P4-3 | 性能采样 `three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10` | 中位 firstFrame ≤550ms、RSS ≤100MB、idle CPU ≤1% | 5 min |

### P5 文档、验收与交付（0.5h）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| P5-1 | `prd/rune-migration/38-round45-verification.md` 验收记录（测试/场景/性能/包体读数） | 内容与实际输出一致 | 15 min |
| P5-2 | README / parity-report / 三壳文档 / 性能基线 / `.goal-loop-ledger.md` 同步 | `check-rune-parity --release` / `three-shell-parity-report --check` 通过 | 15 min |
| P5-3 | 每阶段提交并合并 `main`；最终状态检查 | `git status` 干净；`main` 含本轮全部提交 | 10 min |

## 2. 风险与边界

- 既有书面边界继续如实登记：Office 版式还原、Markdown WYSIWYG/完整 HTML、编辑器 LSP/Minimap/吸顶、PDF CMap/CJK、仅 Windows x64、
  Authenticode/公证/NVDA/IME 真机外部阻塞。
- 设置 7 主题/自定义强调色在 Linear 重构后有意收为「跟随系统/亮色/暗色 + 固定 indigo」，不恢复为多主题网格，README 已校正。
- 性能采样受同机负载影响时如实记录负载与读数，不伪造空载定稿。
- 本轮只提交 `apps/desktop-rune`、`prd/rune-migration`、`docs`、`.goal-loop-ledger.md` 相关文件，不触碰其它壳与前端。
