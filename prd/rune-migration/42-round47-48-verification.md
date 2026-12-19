# Rune 第 47 轮收尾与第 48 轮最新 dev 快照升级验收（2026-12-20）

> `desktop-rune` 0.3.8 · 基线 `main @ 092a2fc`（执行期间并行会话把 mobile-cmp 1.4.0 与 NSH N10 合并进主分支，
> 本分支每步同步 `main`）
> 快照：`anomalyco/rune` `dev @ 30689d802e2873342302161fa08f8f18938f2abb`（2026-12-20 01:43 +1100，
> 相对上轮 `e3e36f92` 共 +297 提交；会话内上游最新）
> 快照 `Cargo.lock` SHA-256：`f22fd419ae0cf82734c787b08db1ad4b57bd1bdef18aa52d02711b894753c574`；
> 应用 `Cargo.lock` 5228 行（sha256 `e6e548a27d2d2d675cdf31f04776bed9befdaf201552a677b86d5f3ff0c1a341`）

## 1. 结论

| 项 | 结果 |
| --- | --- |
| 技术栈版本 | rune / rune-kit 升级到 `refproj/rune`（上游 dev 镜像）最新 `30689d802e`（较上轮 `e3e36f92` +297 提交）；保持裁剪特性并显式启用 `aat` / `autohint` / `tt-hinting` 维持上游默认文本塑形与 hinting 质量 |
| 构建与测试 | `bash scripts/check.sh` 连续两轮退出 0：**529 passed / 0 failed / 2 ignored**（较第 46 轮 +5 用例）；`cargo check --release --locked --no-default-features` 退出 0（2m39s）；`fetch-rune-snapshot.sh --check` commit 与 lock sha 一致 |
| 静态门禁 | `node scripts/check-rune-parity.mjs --release` **23/23** 通过（tools 46/46 · versions 0.3.8 · shortcuts 42/42 · todo 0）；`parity-report.md` 已由 `--write` 刷新 |
| 无头与视觉 | `1200×800` 全量 52/52 场景截图非空（135,720–592,098 B）；窄宽矩阵 24/24（900×640 / 800×600 × 12 场景，含新增 `editor-large`）非空（126,552–406,289 B）；关键场景 `welcome` / `settings-tools` / `extensions` / `update` / `editor-large` 逐张核对 |
| 布局修复 | 900×640 下编辑器卡片不再横向溢出（由右缘 990.55 收敛到 888，卡片宽 472）；长路径面包屑截断、头部动作与底部跳转/编码/行数/大小全部留在视口内；新增 `editor_narrow_width_keeps_card_and_actions_inside_viewport` 回归测试 |
| 测试稳定性 | 修复并行测试全局 `TEST_DATA_DIR` 互相覆盖导致 `editor_tabs_switch_stash_and_close` 偶发读到他测草稿的竞态：改为按测试线程隔离（`thread_local!`），新增 `test_data_dir_is_isolated_per_thread` 回归测试；修复后 `check.sh` 连续两轮全绿 |
| 性能采样 | 新快照 debug 无头：`welcome` 3 轮 first frame 280.40 / 326.48 / 280.32 ms（中位 **280.40 ms**）、frame cpu 中位 **334.28 ms**、layout 503 nodes / 558 glyphs；`editor-large` first frame **207.46 ms**（旧快照 239.43 ms，-13.4%）、frame cpu **337.57 ms**（旧快照 397.11 ms，-15.0%），1883 instances / 422 nodes / 1795 glyphs |
| 生产交付 | 最终源码 release 构建（`cargo build --release --locked --no-default-features`，24m33s）退出 0：exe **75,438,080 B（71.94 MiB）** sha256 `2e57dd21…`；`node scripts/package.mjs` 产出便携 zip **30,271,382 B（28.87 MiB）** sha256 `0fcfabbc…`、SBOM **526 组件**；`verify-portable --require-clean` **5/5 OK**；真窗性能 3 轮（`three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10`，系统负载 13%→33%）：external 3142/342/83 ms、firstFrame 297.9/48.4/73.1 ms（中位 **73.1 ms**）、RSS 71.6/70.73/70.41 MB（中位 **70.73 MB**）、idle CPU **0%**、进程数 1，门禁（firstFrame ≤550ms / RSS ≤100MB / idle ≤1%）全部满足 |

## 2. 第 47 轮批次 4/5

### 2.1 批次 4：大文件只读视图与编辑器细节（`dd4a8f5` → merge `8f5c016`）

- `apps/desktop-rune/src/ui/editor_large.rs`
  - 动作按钮（复制当前行 / 搜索 / 搜索提交 / 转到）统一稳定 key、disabled 态（`disabled(true)` + 0.45 透明度、
    不挂 `on_press`、退出焦点）、hover/press/hover_motion 反馈；空查询/运行中禁用搜索提交；无有效行号禁用跳转。
  - 搜索区分大小写 `Aa` 补齐 hover/press/hover_motion；命中列表接入统一 `ui::scroll_style` 滚动条，命中行
    补齐 press/hover_motion 与预览截断提示（`help_when_truncated`）。
  - 底部跳转输入 + 「转到」按钮收拢为同一行组（gap 4），与元数据保持同中心线；大文件行 hover/press 改用
    主题 token（`ui::hover_fill` / `ui::press_fill`）；视图各区块补 key 消除动态子节点重排警告。
- 新增 `large_file_actions_feedback_and_footer_alignment`：禁用态、按钮/输入 20px 同中心线、Aa 切换、悬停过渡
  进度 > 0、点击搜索挂载命中面板、点击命中行跳转选中。

### 2.2 批次 5：收尾验证与文档

- 全量 `check.sh` ×2、parity `--release`、`--write` 刷新报告、52 场景 + 24 窄宽截图、release 配置编译与
  性能采样见上表；本验收文档与 README / 计划 / 账本同步。

### 2.3 窄宽编辑器布局修复（`b7c3c9c` → merge `092a2fc`）

- `text_editor_panel` / `editor_card` 的卡片与面包屑行补 `min_w(0.0)`，面包屑文本 `grow(1.0) + min_w(0.0)`
  并补稳定 key `editor-breadcrumb`；修复长路径撑大卡片 min-content 导致的 900×640 横向裁切。
- 截图 `narrow-900x640-editor-large.png` 核对：头部「复制当前行 / 搜索」、搜索栏、行内容省略号、底部
  「第 120 / 120 / 转到 / UTF-8 / LF / 300 行 / 17.44 KB」全部可见。

## 3. 第 48 轮最新 dev 快照升级（`61a9b2c` → merge `1d3548f`）

- `apps/desktop-rune/Cargo.toml`：快照注释改为 `30689d802e`；rune 特性新增 `aat` / `autohint` / `tt-hinting`
  （新快照把这些文本能力改为 default-only，显式开启保持与升级前一致的原生文本质量）；继续关闭
  `embedded-fonts` / 媒体 / PDF 预览 / 拼写 / `web-browser` 与未使用的 studio 控件。
- `apps/desktop-rune/Cargo.lock`：随新快照依赖图更新（去除 `rune-brotli`，补 `rune-sha` / `rune-dbus`，
  `rune-wgsl` → `rune-wgsl-gpu`），5228 行。
- `scripts/fetch-rune-snapshot.sh`：固定 commit 更新为 `30689d802e2873342302161fa08f8f18938f2abb`。
- `README.md`：更新快照 commit、特性说明、headless welcome 实测（503 布局节点 / 558 字形）、快照 lock sha。
- 本轮升级自动获得上游 297 提交中的渲染/滚动/输入/文本/Markdown 性能改进：逐 chunk 持久化 GPU 上传切片、
  `spatial_id` 逆向命中测试、纯滚动零 `shift_instances`、Markdown keyed root memo / ChunkIndex / 单遍 hints、
  虚拟列表默认 overscan 0.75 + 自适应填充、内部映射表 FxHash、文本 shaping 缓存等。

## 4. 参考项目审计（CodeNomad / darkline / opencode / refproj/rune）

| 参考 | 观察 | 本壳对齐结论 |
| --- | --- | --- |
| `refproj/rune`（dev HEAD `30689d802e`） | 第一方 GPU/窗口/布局/文本栈；逐轮性能提交；新特性门控 `aat` / `autohint` / `tt-hinting`、`modal_exempt`、`PopupItem badge`、MarkdownStyle hooks | 快照已升级到该 commit；显式开启三项文本特性保持默认质量；未引入未使用特性 |
| `CodeNomad`（rev `1c56d3fd`，较旧） | `is_headless()` 绕过单实例与后台轮询；按需特性裁剪；虚拟化树/消息窗口；禁用项保持可发现；`Cx::web_focus` 等 Web 路径 | 本壳已具备 `is_headless()` 绕单实例、特性裁剪、`virtual_rows`、`role`/`label`/`press_on_return` 键盘可达；Web 专用路径不适用 |
| `darkline`（rev `d525746`，较旧） | `CpuFirst::Only`（CPU first 启动）、`is_reduced_motion` 贯穿展示与动效、第一方纯 Rust 图像/文本管线 | 本壳已使用 `CpuFirst::Only`（规避 AMD DX12 驱动空转）与 `reduced_motion` 记录；快照升级后无需额外改动 |
| `opencode`（workspace rune） | 桌面壳按 crate 拆分 `rune-kit`（markdown/mermaid/math）、本机/Web 特性分叉 | 本壳按实际使用裁剪 `rune-kit` 特性（syntax/code-editor/markdown/mermaid/math/menu/shell-layout/extra-widgets），口径一致 |

审计未发现需要额外抽象或新增依赖的项；本轮只落地快照升级、文本特性显式对齐与上述测试/布局修复。

## 5. 复现命令

```bash
cd apps/desktop-rune
bash scripts/fetch-rune-snapshot.sh --check              # commit 30689d802e + lock sha f22fd419…
bash scripts/check.sh                                   # fmt + clippy -D warnings + test（529 passed / 2 ignored）×2
cargo check --release --locked --no-default-features    # release 特性门控编译
cargo build --locked                                    # debug 无头矩阵仍带 tooling
# 无头矩阵：QRAFT_RUNE_DATA_DIR=<tmp> target/debug/qraft-rune.exe --snap <out>.png --scene <scene>
#   （52 场景；markdown-math 加 --realtime；pdf/office 设 QRAFT_RUNE_PDF_SAMPLE / QRAFT_RUNE_OFFICE_SAMPLE）
#   窄宽：QRAFT_RUNE_SNAP_SIZE=900x640 / 800x600，12 场景
cd ../.. && node scripts/check-rune-parity.mjs --release
```

## 6. 边界与遗留（如实登记）

- 本轮未改 Tauri 参考壳（冻结）；GPUI / NSH / mobile-cmp 由并行会话维护，未越界修改。
- 既有书面边界不变：上游 `CodeEditor` 绘制钩子（Minimap / 吸顶 / 参考线 / 补全）与 LSP、Office 版式还原、
  Markdown WYSIWYG、PDF CMap/CJK、仅 Windows x64、签名/公证、NVDA/IME 真机等外部阻断项未在本轮伪装完成。
- 性能读数为真窗 release（3 轮中位 external 342ms / firstFrame 73.1ms / RSS 70.73MB / idle 0%）与 debug 无头采样两组口径；便携 zip 28.87 MiB 超出历史 28 MiB 软预算约 0.87 MiB（`package.mjs` / `release.mjs` 无 zip 硬门禁，未再裁剪功能换体积，与第 40 轮 NSIS 软目标超出登记同口径）；NSIS 安装器未在本轮重建，`dist/` 中的 Setup 仍是旧快照产物。
