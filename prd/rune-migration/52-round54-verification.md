# Rune 第 54 轮验收记录（N5/N6 收口、界面细节、偏好导入与 GPUI 对齐）

> 2026-12-21 · 基线 `main @ 56c5dab`（N1–N4 + N5 + S2 界面细节 + 偏好导入；GPUI 自定义强调色已合并）
> 计划：`prd/rune-migration/51-round54-ui-polish-plan.md`
> 范围：`apps/desktop-rune`、`apps/desktop-gpui` 设置页、四壳评分报告、性能基线、账本。

## 1. 结论

| 项 | 结果 |
| --- | --- |
| Rune N5 | 全局快捷键连发过滤；错误横幅 `role=alert + live assertive`；侧栏 `navigation/current`、分类 `expanded`、标签 `tablist/selected`、输入 label、分页按钮可读 label；关于更新日志卡片 Enter 展开/折叠；JSON/比较/PDF/Office/Markdown 标签补齐 tablist/checked/press_on_return；设置新增偏好导出 JSON 与导入 JSON（版本校验 + 立即应用主题/字体/快捷键）；更新下载/安装期间禁止关闭模态 |
| Rune 界面细节 | 侧栏分类工具计数、分组发丝线、当前项 2px 强调边；欢迎页命令面板/全局搜索快捷动作 + 反馈按钮 key；设置头部副标题、导航当前项强调边；工具拖放区虚线框 + 卡片底、打开的编辑器/历史/编辑器历史选中强调边；Office 工作表斑马纹与单元格 hover；JSON/比较标签激活下划线；搜索选中态统一；Toast 左侧语义色条 |
| Rune 门禁 | `bash scripts/check.sh` ×2 全绿：**589 passed / 0 failed / 2 ignored**（15.73s / 13.35s）；`check-rune-parity --release --write` 23/23 |
| Rune 截图 | 59 场景 ×1200×800：**59/59 非空**；窄宽 24 张（900×640 / 800×600 ×12）：**24/24 非空**；视觉矩阵 6/6 通过（更新基线后 welcome/pdf 0%，editor 1.37–1.56% ≤2.5%） |
| Rune release | `cargo build --release --locked --no-default-features` 51m07s；exe **77,379,584 B（73.79 MiB）**；便携 zip **30,862,883 B（29.43 MiB）**；`verify-portable --require-clean` **5/5 OK**；SBOM 526 组件 |
| Rune 性能 | 3 轮中位 **60ms external / 31.7ms firstFrame / 72.15MB RSS / 0% idle CPU**（首轮 2935ms 为 Defender 首扫；采样负载 29%→74% 超 60% 阈值，仅作趋势参考；后两轮 58/60ms、31.7/31ms） |
| GPUI | 设置页主题模式新增 Custom + ColorPicker + HEX 输入/校验/aria；设置菜单当前项强调边、头部副标题、关键输入/下拉 aria；`cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` 通过；**652 tests passed**；parity **18/18** |
| 评分刷新 | Tauri 89.00 / GPUI 82.70 / Rune 86.70 / NSH 77.75（UI：GPUI 23.25、Rune 25.20） |

## 2. 已知边界（未冒充完成）

- Rune 仍无编辑器补全/hover/吸顶/LSP、完整 TipTap WYSIWYG 与 Office 版式还原；仅移除长尾与可访问性接线缺口。
- Rune 与 GPUI 签名/公证、更新真机、macOS/Linux 真机、NVDA/IME 真机仍为外部 BLOCKED。
- 性能采样后半段系统负载升至 74%，不宣称空载定稿；最终趋势与历史 Round 52 同档。
- Rune 本地 `.refs/rune` 快照沿用现有依赖指纹（Cargo.lock sha256 `f22fd419…`），release 构建成功并通过便携校验。
